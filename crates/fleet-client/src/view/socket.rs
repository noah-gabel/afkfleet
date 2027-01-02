//! The socket of a live view over any transport: its states and one connect.
//! Its rules are on [`LiveView`](super::LiveView).

use core::fmt;
use core::future::{Future, poll_fn};
use core::pin::{Pin, pin};
use core::task::{Context, Poll};
use core::time::Duration;
use std::sync::Arc;

use fleet_api_types::live_view::{
    LIVE_VIEW_ASKS_A_MINUTE, LIVE_VIEW_MESSAGE_MAX_BYTES, LiveViewAsk, LiveViewAskKind,
    LiveViewRefusal, LiveViewStatus,
};
use fleet_api_types::{BotId, Open as OpenValue};
use futures_util::future::{Either, select};
use futures_util::{SinkExt as _, StreamExt as _};
use secrecy::{ExposeSecret as _, SecretString};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;
use tokio::time::error::Elapsed;
use tokio::time::{Instant, sleep_until, timeout_at};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tracing::{Level, debug, info, warn};

use super::inflate::inflate;
use super::policy::over;
use super::{ViewEnd, ViewMessage, ViewUpdate};
use crate::error::ClientError;
use crate::events::closing::{Close, SEND, Shutting};
use crate::events::policy::{Action, Backoff, End, READY_TIMEOUT, SILENCE_TIMEOUT, level, repeats};
use crate::events::upgrade::{self, NotOpened};
use crate::session::{Core, ViewTicket};
use crate::store::SessionStore;
use crate::transport::Transport;

/// How far apart two asks for a picture go out. So no minute holds more of
/// them than the server hears, even where two of them come closer together
/// than they left, and none it was sent is lost.
pub(crate) const ASK_EVERY: Duration = Duration::from_secs(12);
// As many gaps as lie between the asks of a minute fill one.
const _: () = assert!(ASK_EVERY.as_secs() * (LIVE_VIEW_ASKS_A_MINUTE as u64 - 1) >= 60);

/// How long a socket has to go on after a pause of the consumer's that
/// outlasted its deadline: nobody listened, so that was no silence of the
/// server's.
pub(crate) const CATCH_UP: Duration = Duration::from_secs(5);

/// A live view: [`LiveView`](super::LiveView) over reqwest, the unit tests'
/// over in-memory pipes.
pub(crate) struct View<S, T: Transport> {
    core: Arc<Core<S, T>>,
    bot: BotId,
    backoff: Backoff,
    state: State<T::Socket>,
    /// An update that a step decided, for the next `recv`.
    queued: Option<ViewUpdate>,
    /// The last end logged, so a cause that repeats goes to `debug`.
    last_logged: Option<End>,
    /// The session's epoch as every end moves it, and the one this view
    /// belongs to.
    epochs: watch::Receiver<u64>,
    epoch: u64,
}

/// What the socket is doing.
enum State<X> {
    /// Waiting until `until` before the next connect.
    Waiting { until: Instant },
    /// A connect: a new ticket if there's none yet, the upgrade, the 101's
    /// checks.
    Connecting(Connecting<X>),
    /// A socket open, live once its first frame came.
    Open(Box<Open<X>>),
    /// An open socket closing after an end already decided.
    Closing(Box<Closing<X>>),
    /// Over.
    Over(ViewEnd),
}

type Connecting<X> = Pin<Box<dyn Future<Output = Result<WebSocketStream<X>, Failed>> + Send>>;

/// A socket closing: what follows is decided and kept here, so a `recv`
/// dropped during the close loses neither it nor the close.
struct Closing<X> {
    socket: Shutting<X>,
    then: After,
}

/// What follows a socket's close.
enum After {
    /// The reconnect after this end, and how long the socket had been live.
    Retry(End, Option<Duration>),
    /// The view's own end.
    Over(ViewEnd),
}

/// Why a connect didn't open a socket.
enum Failed {
    /// The view is over.
    Over(ViewEnd),
    /// The policy decides what follows.
    Retry(NotOpened),
}

impl<X> State<X> {
    /// The state's name, for `Debug`.
    const fn name(&self) -> &'static str {
        match self {
            Self::Waiting { .. } => "waiting",
            Self::Connecting(_) => "connecting",
            Self::Open(open) if open.live.is_none() => "opening",
            Self::Open(_) => "live",
            Self::Closing(_) => "closing",
            Self::Over(_) => "over",
        }
    }
}

impl<S: SessionStore, T: Transport> View<S, T> {
    /// Asks for `bot`'s live view: its first ticket, or why there's none.
    pub(crate) async fn open(
        core: Arc<Core<S, T>>,
        bot: BotId,
        take_over: bool,
    ) -> Result<Result<Self, OpenValue<LiveViewRefusal>>, ClientError> {
        // Before the request: a session that ends while it's under way takes
        // the view with it, whatever the answer says.
        let (mut epochs, epoch) = (core.epochs(), core.epoch());
        let ticket = {
            let asking = pin!(core.view_ticket(bot, take_over));
            let ended = pin!(epochs.wait_for(|now| *now != epoch));
            // Both may be dropped: the wait only looks, and a dropped request
            // stops no save (the session's docs).
            match select(ended, asking).await {
                Either::Left(_) => return Err(ClientError::NoSession),
                Either::Right((ticket, _)) => ticket.map_err(|failure| failure.error)?,
            }
        };
        let (ticket, bearer) = match ticket {
            ViewTicket::Opens { ticket, bearer } => (ticket, bearer),
            ViewTicket::Refused(why) => return Ok(Err(why)),
        };
        // The session ended just as it came, and the person may have logged
        // in again: this ticket opens nothing.
        if *epochs.borrow() != epoch {
            return Err(ClientError::NoSession);
        }
        let connecting = Box::pin(upgrade(Arc::clone(&core), bot, ticket, bearer));
        Ok(Ok(Self {
            core,
            bot,
            backoff: Backoff::seeded(),
            state: State::Connecting(connecting),
            queued: None,
            last_logged: None,
            epochs,
            epoch,
        }))
    }

    pub(crate) async fn recv(&mut self) -> Result<ViewUpdate, ViewEnd> {
        loop {
            if let Some(update) = self.queued.take() {
                return Ok(update);
            }
            if let State::Over(end) = &self.state {
                return Err(end.clone());
            }
            // Marked seen at every turn, so `changed` below waits for a new
            // change; an end once decided stands.
            if *self.epochs.borrow_and_update() != self.epoch {
                self.finish(ViewEnd::NoSession);
            }
            if matches!(self.state, State::Over(_)) {
                continue;
            }
            // Both are cancel-safe: `changed` loses no change, and a step
            // keeps its progress in the state.
            let mut epochs = self.epochs.clone();
            let gone = {
                let changed = pin!(epochs.changed());
                let step = pin!(self.step());
                matches!(select(changed, step).await, Either::Left((Err(_), _)))
            };
            if gone {
                // Not reached: the epoch's sender lives in the session that
                // `core` holds. Were it gone, no step could run any more.
                self.state = State::Over(ViewEnd::NoSession);
            }
        }
    }

    pub(crate) fn ask_for_picture(&mut self) {
        if let State::Open(open) = &mut self.state {
            open.ask.wanted = true;
        }
    }

    pub(crate) async fn session_ended(&mut self) {
        let epoch = self.epoch;
        // It fails only if the session is gone altogether.
        let _ = self.epochs.wait_for(|now| *now != epoch).await;
    }

    pub(crate) async fn close(mut self) -> ViewEnd {
        self.finish(ViewEnd::Closed);
        loop {
            if let State::Over(end) = self.state {
                return end;
            }
            // Only a close is left: its step ends within its deadline.
            self.step().await;
        }
    }

    pub(crate) fn describe(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveView")
            .field("server", &self.core.server().as_str())
            .field("state", &self.state.name())
            .finish()
    }

    /// One step of the state: a wait ends, a connect ends, or a frame comes.
    /// Cancel-safe: the state changes only once a step's await is done.
    async fn step(&mut self) {
        match &mut self.state {
            State::Over(_) => core::future::pending().await,
            State::Waiting { until } => {
                sleep_until(*until).await;
                let connecting = connect(Arc::clone(&self.core), self.bot);
                self.state = State::Connecting(Box::pin(connecting));
            }
            State::Connecting(connecting) => match connecting.as_mut().await {
                Ok(socket) => self.state = State::Open(Box::new(Open::new(socket))),
                Err(Failed::Over(end)) => self.end(end),
                Err(Failed::Retry(NotOpened { end, error })) => {
                    debug!(%error, "a live view's socket didn't open");
                    self.ended(end, None);
                }
            },
            State::Open(open) => {
                open.catch_up();
                let wake = open.wake();
                let read = timeout_at(wake, poll_fn(|cx| open.poll(cx))).await;
                match open.judge(read) {
                    Next::Nothing => {}
                    Next::Update(update) => {
                        self.last_logged = None;
                        self.queued = Some(update);
                    }
                    Next::Ended(end) => {
                        let live = open.live_for();
                        self.ended(end, live);
                    }
                    Next::Close(after, how) => self.close_then(after, how),
                }
            }
            State::Closing(closing) => {
                closing.socket.close().await;
                let old = core::mem::replace(&mut self.state, State::Over(ViewEnd::Failed));
                if let State::Closing(closing) = old {
                    match closing.then {
                        After::Retry(end, live) => self.ended(end, live),
                        After::Over(end) => self.end(end),
                    }
                }
            }
        }
    }

    /// Closes the open socket as `how` says, then does what `after` says:
    /// both decided now, before the close's first await.
    fn close_then(&mut self, after: After, how: Close) {
        let old = core::mem::replace(&mut self.state, State::Over(ViewEnd::Failed));
        if let State::Open(open) = old {
            self.state = State::Closing(Box::new(Closing {
                socket: Shutting::new(open.socket, how),
                then: after,
            }));
        }
    }

    /// The socket is gone after `end`, live for `live` if it was: the view
    /// is over, or waits for its next connect.
    fn ended(&mut self, end: End, live: Option<Duration>) {
        if let Some(over) = over(end) {
            debug!(cause = ?end, "what ended a live view's socket");
            self.end(over);
            return;
        }
        let (action, wait) = self.backoff.next(end, live);
        // The policy gives up only where the view is over already.
        let Some(wait) = wait else {
            self.end(ViewEnd::Failed);
            return;
        };
        self.log(end, action, wait);
        self.state = State::Waiting {
            until: Instant::now() + wait,
        };
        self.queued = Some(ViewUpdate::Reconnecting { retry_in: wait });
    }

    /// The view is over.
    fn end(&mut self, end: ViewEnd) {
        if end == ViewEnd::Failed {
            warn!("a live view is over: it failed");
        } else {
            info!(why = ?end, "a live view is over");
        }
        self.state = State::Over(end);
    }

    /// One line for `end`, which `action` follows, at the level the live
    /// events' policy gives it.
    fn log(&mut self, end: End, action: Action, wait: Duration) {
        let wait_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        let repeat = repeats(self.last_logged, end);
        self.last_logged = Some(end);
        match level(end, action, repeat) {
            Level::WARN => warn!(cause = ?end, wait_ms, "a live view is down: it reconnects"),
            Level::INFO => info!(cause = ?end, wait_ms, "a live view is down: it reconnects"),
            _ => debug!(cause = ?end, wait_ms, "a live view is down again: it reconnects"),
        }
    }

    /// Decides that the view is over as `end`, unless that's decided already:
    /// an open socket closes first, as a step of its own, and a closing one
    /// closes for the end instead of its reconnect.
    fn finish(&mut self, end: ViewEnd) {
        if self.is_ending() {
            return;
        }
        match &mut self.state {
            State::Open(_) => self.close_then(After::Over(end), SEND),
            State::Closing(closing) => closing.then = After::Over(end),
            State::Waiting { .. } | State::Connecting(_) | State::Over(_) => self.end(end),
        }
    }

    /// Whether the view's end is decided: over, or closing for it.
    fn is_ending(&self) -> bool {
        match &self.state {
            State::Over(_) => true,
            State::Closing(closing) => matches!(closing.then, After::Over(_)),
            State::Waiting { .. } | State::Connecting(_) | State::Open(_) => false,
        }
    }
}

#[cfg(test)]
impl<S: SessionStore, T: Transport> View<S, T> {
    /// The state's name.
    pub(crate) const fn state(&self) -> &'static str {
        self.state.name()
    }
}

/// An open socket.
struct Open<X> {
    socket: WebSocketStream<X>,
    /// When its first frame came: the server says at once how the view
    /// stands.
    live: Option<Instant>,
    /// When it's taken for gone: [`READY_TIMEOUT`] after the 101 until its
    /// first frame, then [`SILENCE_TIMEOUT`] after the last.
    deadline: Instant,
    ask: Ask,
}

/// The ask for a new picture, on its way out.
struct Ask {
    /// It's still to be sent.
    wanted: bool,
    /// It was handed to the socket, which hasn't sent all of it.
    flushing: bool,
    /// When the next may go.
    next: Instant,
}

/// What a read of the open socket brought: a frame, its end, or its deadline.
type Read = Result<Option<Result<Message, WsError>>, Elapsed>;

/// What a read of the open socket asks for.
enum Next {
    /// Nothing for the consumer: a ping, a pong, a text this version can't
    /// read, or an ask's turn.
    Nothing,
    /// This, for the consumer.
    Update(ViewUpdate),
    /// The socket is gone, after this end.
    Ended(End),
    /// Close the socket as `Close` says, then do what `After` says.
    Close(After, Close),
}

impl<X> Open<X> {
    fn new(socket: WebSocketStream<X>) -> Self {
        let now = Instant::now();
        Self {
            socket,
            live: None,
            deadline: now + READY_TIMEOUT,
            ask: Ask {
                wanted: false,
                flushing: false,
                next: now,
            },
        }
    }

    /// How long it has been live, if it is.
    fn live_for(&self) -> Option<Duration> {
        self.live.map(|live| live.elapsed())
    }

    /// Before a read: a deadline that passed while none was under way gets
    /// [`CATCH_UP`] instead.
    fn catch_up(&mut self) {
        let now = Instant::now();
        if self.deadline <= now {
            self.deadline = now + CATCH_UP;
        }
    }

    /// Until when a read may wait: the deadline, or an ask's turn before it.
    fn wake(&self) -> Instant {
        if self.ask.wanted && self.ask.next > Instant::now() {
            self.deadline.min(self.ask.next)
        } else {
            self.deadline
        }
    }

    /// A close with `after` behind it, or the reconnect this end asks for.
    fn after(&self, end: End) -> After {
        over(end).map_or_else(|| After::Retry(end, self.live_for()), After::Over)
    }

    /// What `read` asks for.
    fn judge(&mut self, read: Read) -> Next {
        let now = Instant::now();
        let message = match read {
            Err(_elapsed) if now < self.deadline => return Next::Nothing,
            Err(_elapsed) => {
                let end = if self.live.is_some() {
                    End::Silent
                } else {
                    End::NoReady
                };
                return Next::Close(self.after(end), SEND);
            }
            Ok(Some(Err(WsError::Capacity(_)))) => {
                return Next::Close(self.after(End::TooLarge), SEND);
            }
            Ok(None | Some(Err(_))) => return Next::Ended(End::Lost),
            Ok(Some(Ok(message))) => message,
        };
        let update = match message {
            Message::Binary(deflated) => match inflate(&deflated) {
                Ok(message) => Some(ViewUpdate::Message(ViewMessage(message))),
                Err(broken) => {
                    warn!(
                        ?broken,
                        bytes = deflated.len(),
                        "a live view's message is broken"
                    );
                    return Next::Close(After::Over(ViewEnd::Failed), SEND);
                }
            },
            Message::Text(text) => {
                let status = serde_json::from_str::<LiveViewStatus>(&text).ok();
                if status.is_none() {
                    debug!(bytes = text.len(), "a live view's text frame doesn't read");
                }
                status.map(ViewUpdate::Status)
            }
            Message::Close(frame) => {
                let end = End::Closed(frame.map(|frame| u16::from(frame.code)));
                // tungstenite queued the close's answer: read on, briefly, so
                // it goes out.
                return Next::Close(self.after(end), Close::Drain);
            }
            // tungstenite answers each ping itself; a pong or a raw frame
            // only shows the server is there.
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => None,
        };
        if update.is_some() && self.live.is_none() {
            debug!("a live view's socket is live");
            self.live = Some(now);
        }
        if self.live.is_some() {
            self.deadline = now + SILENCE_TIMEOUT;
        }
        update.map_or(Next::Nothing, Next::Update)
    }
}

impl<X> Open<X>
where
    X: AsyncRead + AsyncWrite + Unpin,
{
    /// The next frame, while an ask whose turn it is goes out beside it: so
    /// neither waits for the other. Cancel-safe, as what it did is kept.
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<Message, WsError>>> {
        self.send_ask(cx);
        self.socket.poll_next_unpin(cx)
    }

    /// Moves an ask on. A socket that doesn't take it is the read's to
    /// report, which may still find the server's close.
    fn send_ask(&mut self, cx: &mut Context<'_>) {
        let now = Instant::now();
        if self.ask.wanted && now >= self.ask.next {
            match self.socket.poll_ready_unpin(cx) {
                Poll::Pending => return,
                Poll::Ready(ready) => {
                    self.ask.wanted = false;
                    self.ask.next = now + ASK_EVERY;
                    self.ask.flushing =
                        ready.is_ok() && self.socket.start_send_unpin(ask()).is_ok();
                }
            }
        }
        if self.ask.flushing && self.socket.poll_flush_unpin(cx).is_ready() {
            self.ask.flushing = false;
        }
    }
}

/// The one frame the client says.
fn ask() -> Message {
    let ask = LiveViewAsk {
        ask: LiveViewAskKind::Picture,
    };
    // An enum and its field's name, which `serde_json` always writes.
    Message::text(serde_json::to_string(&ask).unwrap_or_default())
}

/// A connect with a new ticket, which never takes over: somebody who opened a
/// view elsewhere meanwhile meant it.
async fn connect<S, T>(
    core: Arc<Core<S, T>>,
    bot: BotId,
) -> Result<WebSocketStream<T::Socket>, Failed>
where
    S: SessionStore,
    T: Transport,
{
    let ticket = core
        .view_ticket(bot, false)
        .await
        .map_err(|failure| match failure.error {
            ClientError::NoSession => Failed::Over(ViewEnd::NoSession),
            _ => Failed::Retry(NotOpened::ticket(*failure)),
        })?;
    match ticket {
        ViewTicket::Opens { ticket, bearer } => upgrade(core, bot, ticket, bearer).await,
        ViewTicket::Refused(why) => Err(Failed::Over(ViewEnd::Refused(why))),
    }
}

/// The upgrade that spends `ticket`.
async fn upgrade<S, T>(
    core: Arc<Core<S, T>>,
    bot: BotId,
    ticket: SecretString,
    bearer: SecretString,
) -> Result<WebSocketStream<T::Socket>, Failed>
where
    S: SessionStore,
    T: Transport,
{
    let url = core.server().view(bot, ticket.expose_secret());
    upgrade::open(&core, url, bearer, LIVE_VIEW_MESSAGE_MAX_BYTES)
        .await
        .map_err(Failed::Retry)
}
