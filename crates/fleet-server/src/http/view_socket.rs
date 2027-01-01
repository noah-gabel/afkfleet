//! One live view's socket (Plan.md P18.9; ADR-0081): what it sends its viewer,
//! and the checks before each frame. Its timings, its pings, its gaps and its
//! owner are the live events' ([`super::ws`]).
//!
//! - **What it sends** is its seat's ([`LiveViewSeat`]): one frame a turn, each
//!   taken when the one before it went out. Nothing waits here, so a slow
//!   viewer holds up nobody; one frame that takes longer than the send timeout
//!   ends it (4002).
//! - **The gate before each frame** ([`Judge::passes`]): the frame is taken
//!   first, and then judged on the viewer's session and rights, both as new as
//!   the commits counted by then. The commit count moves before a write's
//!   request is answered, so **whatever took the viewer's right away was
//!   answered after every frame they're still sent was made.** A commit that
//!   comes while the two are read doesn't start that again: on a server where
//!   somebody always writes, a frame would wait for ever. It only bounds how
//!   old they may be: reading them for longer than the check gap (250 ms) while
//!   commits came is done again, [`TRIES`] times at most. Then the frame isn't
//!   sent, and the socket closes as busy (1013): the app opens the view again,
//!   which begins a new picture.
//! - **Without a frame** the same is judged once the commit count moved, at most
//!   once a check gap, also while a send is stuck. So a view ends with its
//!   viewer's right in any case, and its place is free from then on.
//! - **What its client may send:** a [`LiveViewAsk`], a pong that answers a
//!   ping, and a close. Anything else closes it with 1008.
//!
//! One `info` line says when it opened and one when and why it ended, with the
//! IDs of its user, session and bot. Nothing it sends is logged.

use core::future::{self, Future};
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use fleet_api_types::live_view::{
    LIVE_VIEW_ASK_MAX_BYTES, LIVE_VIEW_MESSAGE_MAX_BYTES, LiveViewAsk, LiveViewClose,
    LiveViewLacks, LiveViewStatus,
};
use fleet_proto::control::ViewLacks;
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep, sleep_until, timeout};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

use super::ws::{CHECK_TIMEOUT, Gap, Inbound, MAX_CLIENT_FRAME, Pings, SocketTimings, classify};
use crate::app::auth::{SocketCheckError, SocketSession, TokenService};
use crate::app::events::{LiveRights, Rights};
use crate::app::live_view::{Frame, LiveViewSeat, Standing};

/// The most bytes a view's socket buffers for its client: one message, and the
/// control frames beside it. tungstenite refuses a frame past it.
pub(crate) const MAX_WRITE_BUFFER: usize = LIVE_VIEW_MESSAGE_MAX_BYTES + 4 * 1024;

/// How often the session and the rights are read for one frame at most.
pub(crate) const TRIES: usize = 3;

// What the client may say is read through the same bound on both sockets.
const _: () = assert!(LIVE_VIEW_ASK_MAX_BYTES == MAX_CLIENT_FRAME);

/// What one open view's socket needs.
#[derive(Debug)]
pub(crate) struct OpenView {
    /// The session it was opened by, as its connect found it.
    pub(crate) session: SocketSession,
    /// The view, and its place.
    pub(crate) seat: LiveViewSeat,
    /// The commit count its checks follow, subscribed before the connect's own
    /// check, so a commit after that check is never missed.
    pub(crate) commits: watch::Receiver<u64>,
    /// When it closes at the latest: when the access token it opened with
    /// expires.
    pub(crate) deadline: Instant,
    /// The rights each frame is judged on.
    pub(crate) rights: LiveRights,
    /// The session check.
    pub(crate) tokens: TokenService,
    /// Cancelled at the shutdown.
    pub(crate) stop: CancellationToken,
    /// The live events sockets' timings.
    pub(crate) timings: SocketTimings,
}

/// How a view's socket ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// The server closes it, with this code and reason; `why` says what for.
    Closed {
        close: LiveViewClose,
        why: &'static str,
    },
    /// The client closed it.
    ClientClosed,
    /// The connection is gone.
    Lost,
    /// At the shutdown, a send didn't go out within the close bound.
    Abandoned,
}

/// At the shutdown.
const STOPPED: Ended = Ended::closed(LiveViewClose::ShuttingDown, "the server is shutting down");

/// The store is gone, which only happens at the shutdown.
const COUNT_GONE: Ended = Ended::closed(LiveViewClose::Busy, "the commit count is gone");

impl Ended {
    /// The server closes with `close` for `why`.
    const fn closed(close: LiveViewClose, why: &'static str) -> Self {
        Self::Closed { close, why }
    }

    /// The service ended the view.
    const fn by_the_service(close: LiveViewClose) -> Self {
        Self::closed(
            close,
            match close {
                LiveViewClose::TakenOver => "its person opened another view",
                LiveViewClose::MachineFull => "the bot's agent has no room for its view",
                LiveViewClose::AgentTooOld => "the bot's agent can't send a view",
                LiveViewClose::TooSlow => "its viewer was overtaken too often",
                _ => "the view ended",
            },
        )
    }

    /// Whether the app opens the view again by itself, so that whoever watched
    /// is a moment away and no more.
    const fn comes_back(self) -> bool {
        match self {
            Self::Closed { close, .. } => matches!(
                close,
                LiveViewClose::ShuttingDown
                    | LiveViewClose::Busy
                    | LiveViewClose::Idle
                    | LiveViewClose::Unauthenticated
            ),
            Self::Lost | Self::Abandoned => true,
            Self::ClientClosed => false,
        }
    }
}

/// Runs one live view's socket until it ends; see the [module docs](self). Its
/// place is free before the close's handshake.
pub(crate) async fn run(socket: WebSocket, open: OpenView) {
    let started = Instant::now();
    let timings = open.timings;
    let mut running = Running {
        socket,
        judge: Judge::new(open),
    };
    info!("a live view's socket opened");
    let ended = running.serve().await;
    let Running { socket, judge } = running;
    let mut seat = judge.view.seat;
    if !ended.comes_back() {
        seat.gone();
    }
    drop(seat);
    goodbye(socket, ended, timings).await;
    let (why, code) = match ended {
        Ended::Closed { close, why } => (why, Some(close.code())),
        Ended::ClientClosed => ("the client closed it", None),
        Ended::Lost => ("the connection was lost", None),
        Ended::Abandoned => ("a send was stuck when the server stopped", None),
    };
    info!(
        why,
        code,
        lasted_secs = started.elapsed().as_secs(),
        "a live view's socket closed"
    );
}

/// Says the close, if the server closes, and reads until the client's or the
/// end, within one close bound: so the connection doesn't end with a reset.
async fn goodbye(mut socket: WebSocket, ended: Ended, timings: SocketTimings) {
    let frame = match ended {
        Ended::Closed { close, .. } => Some(CloseFrame {
            code: close.code(),
            reason: close.reason().into(),
        }),
        Ended::ClientClosed => None,
        Ended::Lost | Ended::Abandoned => return,
    };
    let closing = async {
        if let Some(frame) = frame
            && socket.send(Message::Close(Some(frame))).await.is_err()
        {
            return;
        }
        // A read writes what's queued, the reply to a client's close among it.
        while let Some(Ok(_)) = socket.recv().await {}
    };
    // Past the bound the socket is dropped; nothing waits for it.
    let _ = timeout(timings.close_timeout, closing).await;
}

/// One view's socket while it runs.
struct Running {
    socket: WebSocket,
    judge: Judge,
}

impl Running {
    /// The socket's loop.
    async fn serve(&mut self) -> Ended {
        let timings = self.judge.view.timings;
        let stop = self.judge.view.stop.clone();
        let deadline = self.judge.view.deadline;
        let mut pings = Pings::default();
        let mut ticker = interval_at(
            Instant::now() + timings.ping_interval,
            timings.ping_interval,
        );
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let idle = sleep(timings.idle_timeout);
        let expiry = sleep_until(deadline);
        tokio::pin!(idle, expiry);
        // Whether the seat may have a frame: until it says it has none, and
        // again once it wakes.
        let mut waits = true;
        loop {
            // Read at every turn, whichever branch woke it, so no busy branch
            // can hide a commit or put a check off.
            let now = Instant::now();
            let check_at = match self.judge.due(now) {
                Ok(at) => at,
                Err(ended) => return ended,
            };
            if check_at.is_some_and(|at| at <= now) {
                match self.judge.check().await {
                    Ok(()) => continue,
                    Err(ended) => return ended,
                }
            }
            let Judge { view, checks, .. } = &mut self.judge;
            tokio::select! {
                biased;
                // Every branch is cancel-safe: `cancelled`, `ended`, the
                // sleeps, `recv`, `tick`, `changed` and `woken` lose nothing
                // when another wins, and every send and check runs in a
                // branch's body, never as a branch.
                () = stop.cancelled() => return STOPPED,
                close = view.seat.ended() => return Ended::by_the_service(close),
                () = &mut expiry => return Ended::closed(LiveViewClose::Unauthenticated, "its access token expired"),
                received = self.socket.recv() => match received {
                    // There's one thing to ask for.
                    Some(Ok(Message::Text(text))) if serde_json::from_str::<LiveViewAsk>(&text).is_ok() => view.seat.ask(),
                    received => match classify(received) {
                        Inbound::Pong(number) if pings.answered(number) => {
                            idle.as_mut().reset(Instant::now() + timings.idle_timeout);
                        }
                        Inbound::Pong(_) | Inbound::Refused => {
                            return Ended::closed(LiveViewClose::RefusedFrame, "the client sent a frame the server doesn't take");
                        }
                        Inbound::Close => return Ended::ClientClosed,
                        Inbound::Lost => return Ended::Lost,
                    },
                },
                () = &mut idle => return Ended::closed(LiveViewClose::Idle, "no pong came in time"),
                _ = ticker.tick() => {
                    if let Some(payload) = pings.send()
                        && let Err(ended) = self
                            .send(Message::Ping(Bytes::copy_from_slice(&payload)))
                            .await
                    {
                        return ended;
                    }
                }
                () = future::ready(()), if waits => match self.step().await {
                    Ok(sent) => waits = sent,
                    Err(ended) => return ended,
                },
                () = view.seat.woken() => waits = true,
                // Only wakes the loop: its top does the check.
                () = sleep_until(check_at.unwrap_or(deadline)), if check_at.is_some() => {}
                changed = view.commits.changed() => {
                    if changed.is_err() {
                        return COUNT_GONE;
                    }
                    // Returning marks the count seen.
                    checks.owe();
                }
            }
        }
    }

    /// Sends the seat's next frame, if it has one that passes: whether it had
    /// one.
    async fn step(&mut self) -> Result<bool, Ended> {
        let frame = match self.judge.view.seat.make() {
            Ok(Some(frame)) => frame,
            Ok(None) => return Ok(false),
            Err(close) => return Err(Ended::by_the_service(close)),
        };
        // Behind the frame, so that it's judged on whatever was answered before
        // it was made; and nothing waits from here to the send.
        self.judge.passes().await?;
        let frame = match frame {
            Frame::Stands(standing) => status_frame(standing)?,
            Frame::Message(bytes) => {
                self.judge.view.seat.shows();
                Message::Binary(Bytes::from_owner(bytes))
            }
        };
        self.send(frame).await?;
        Ok(true)
    }

    /// Sends `frame` within the send timeout. A view that ends meanwhile gives
    /// it up, so a stuck connection holds neither its place nor the shutdown.
    async fn send(&mut self, frame: Message) -> Result<(), Ended> {
        let Self { socket, judge } = self;
        let timings = judge.view.timings;
        let stop = judge.view.stop.clone();
        let limit = sleep(timings.send_timeout);
        let sending = socket.send(frame);
        tokio::pin!(limit, sending);
        tokio::select! {
            biased;
            // The send isn't cancel-safe: it's dropped only where the socket
            // ends.
            sent = &mut sending => sent.map_err(|_| Ended::Lost),
            () = stop.cancelled() => match timeout(timings.close_timeout, &mut sending).await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(_)) => Err(Ended::Lost),
                Err(_) => Err(Ended::Abandoned),
            },
            () = &mut limit => {
                Err(Ended::closed(LiveViewClose::TooSlow, "the client didn't read in time"))
            }
            // Cancel-safe, as it says. It also ends with the seat.
            ended = judge.ends() => Err(ended),
        }
    }
}

/// Whether the view may go on: its session, its viewer's rights, and its seat.
struct Judge {
    view: OpenView,
    /// What it was last judged on.
    judged: Option<Judged>,
    /// Its checks beside the frames'.
    checks: Gap,
}

/// A session that counted, and the rights, both read behind the same commits.
#[derive(Debug, Clone)]
struct Judged {
    /// Every commit up to this one was there when the reads began.
    at: u64,
    /// When they began.
    since: Instant,
    rights: Arc<Rights>,
}

impl Judge {
    /// Nothing judged yet.
    const fn new(view: OpenView) -> Self {
        let checks = Gap::new(view.timings.check_gap);
        Self {
            view,
            judged: None,
            checks,
        }
    }

    /// When the next check is due, if one is owed: one is once a commit came.
    fn due(&mut self, now: Instant) -> Result<Option<Instant>, Ended> {
        if self.view.commits.has_changed().map_err(|_| COUNT_GONE)? {
            self.view.commits.borrow_and_update();
            self.checks.owe();
        }
        Ok(self.checks.due(now))
    }

    /// Judges whether the view may go on. Cancel-safe: a check that's given up
    /// is still owed.
    async fn check(&mut self) -> Result<(), Ended> {
        self.passes().await?;
        self.checks.done(Instant::now());
        Ok(())
    }

    /// Makes every check as it's due, and waits until the view may not go on.
    /// Cancel-safe, as [`check`](Self::check) is.
    async fn ends(&mut self) -> Ended {
        loop {
            let now = Instant::now();
            let due = match self.due(now) {
                Ok(due) => due,
                Err(ended) => return ended,
            };
            if due.is_some_and(|at| at <= now) {
                match self.check().await {
                    Ok(()) => continue,
                    Err(ended) => return ended,
                }
            }
            tokio::select! {
                biased;
                // All cancel-safe; the last two only wake the loop.
                close = self.view.seat.ended() => return Ended::by_the_service(close),
                () = sleep_until(due.unwrap_or(now)), if due.is_some() => {}
                changed = self.view.commits.changed() => {
                    if changed.is_err() {
                        return COUNT_GONE;
                    }
                    self.checks.owe();
                }
            }
        }
    }

    /// The gate: whether the viewer may be sent a frame that was made before
    /// this was asked; see the [module docs](self).
    async fn passes(&mut self) -> Result<(), Ended> {
        let gap = self.view.timings.check_gap;
        let count = self.view.rights.count();
        for _ in 0..TRIES {
            let judged = match &self.judged {
                Some(judged) if judged.at >= count => judged.clone(),
                _ => self.read(count).await?,
            };
            // What no commit outran is as good as new, however long ago it was
            // read.
            if self.view.rights.count() > judged.at && judged.since.elapsed() > gap {
                self.judged = None;
                continue;
            }
            return self.judge(&judged.rights);
        }
        Err(Ended::closed(
            LiveViewClose::Busy,
            "its session and rights were outrun too often",
        ))
    }

    /// Checks the session and reads the rights, with the first `count` commits
    /// and every other one so far.
    async fn read(&mut self, count: u64) -> Result<Judged, Ended> {
        let since = Instant::now();
        // Before both reads: a commit counted by now is in what they see.
        let at = count.max(self.view.rights.count());
        let session = self.view.tokens.check_socket(&self.view.session);
        self.raced(session).await?.map_err(|error| match error {
            SocketCheckError::Refused(_) => Ended::closed(
                LiveViewClose::Unauthenticated,
                "its session no longer counts",
            ),
            SocketCheckError::Store(_) => {
                Ended::closed(LiveViewClose::Busy, "its session couldn't be checked")
            }
        })?;
        let rights = self.raced(self.view.rights.at_least(at)).await?;
        let rights = rights.map_err(|error| {
            debug!(%error, "a live view's socket couldn't read its rights");
            Ended::closed(LiveViewClose::Busy, "its rights couldn't be read")
        })?;
        let judged = Judged { at, since, rights };
        self.judged = Some(judged.clone());
        Ok(judged)
    }

    /// Whether `rights` let the viewer watch on.
    fn judge(&self, rights: &Rights) -> Result<(), Ended> {
        let viewer = self.view.session.actor;
        if !rights.stands(&viewer) {
            return Err(Ended::closed(
                LiveViewClose::Unauthenticated,
                "its user isn't who they were",
            ));
        }
        rights
            .may_watch_view(&viewer, self.view.seat.holder().bot)
            .map_err(|_| {
                Ended::closed(
                    LiveViewClose::NotAllowed,
                    "its user may not watch the bot any more",
                )
            })
    }

    /// What `read` answers within [`CHECK_TIMEOUT`]. The shutdown and a view
    /// that ends meanwhile give it up.
    async fn raced<T>(&self, read: impl Future<Output = T>) -> Result<T, Ended> {
        tokio::select! {
            biased;
            // All are cancel-safe: whatever is given up here only reads.
            () = self.view.stop.cancelled() => Err(STOPPED),
            close = self.view.seat.ended() => Err(Ended::by_the_service(close)),
            read = timeout(CHECK_TIMEOUT, read) => read.map_err(|_| {
                Ended::closed(LiveViewClose::Busy, "the database didn't answer in time")
            }),
        }
    }
}

/// The text frame that says `standing`.
fn status_frame(standing: Standing) -> Result<Message, Ended> {
    let lacks = match standing.lacks {
        ViewLacks::Nothing => LiveViewLacks::Nothing,
        ViewLacks::Unreadable => LiveViewLacks::Unreadable,
    };
    let status = LiveViewStatus {
        no_picture: standing.no_picture,
        lacks: lacks.into(),
    };
    let text = serde_json::to_string(&status)
        .map_err(|_| Ended::closed(LiveViewClose::Busy, "a status didn't serialize"))?;
    Ok(Message::Text(text.into()))
}
