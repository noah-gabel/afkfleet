//! A bot's live view (Plan.md P18.9; ADR-0081): its ticket, its socket, and who
//! is told of it, through the real routes and over real sockets. The agent is
//! made up: a test says what its stream sends.
//!
//! - [`tickets`]: who gets one, why there's none, and what each opens.
//! - [`frames`]: what goes out and what a client may say, and every close that
//!   isn't about rights.
//! - [`rights`]: what ends a view, and that no frame made after the answer to
//!   the request that took the right away goes out.
//! - [`slow`]: a client that doesn't read costs nobody else anything.
//! - [`bounds`]: each bound, and one past it.
//! - [`names`]: what the bot's owner reads of who watches.

mod bounds;
mod frames;
mod names;
mod rights;
mod slow;
mod tickets;

use core::time::Duration;

use fleet_api_types::live_view::LiveViewClose;
use fleet_core::id::BotId;
use fleet_proto::control::{
    AgentMessage, ServerMessage, VIEWS_LEVEL, ViewLacks, ViewMessage, ViewStatus, ViewSupport,
    WatchView,
};
use fleet_server::grpc::registry::Verdict;
use secrecy::{ExposeSecret as _, SecretString};
use serde_json::{Value, json};
use tokio::time::timeout;
use tokio_stream::StreamExt as _;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

use super::super::bots::Stream;
use super::super::support::{Person, Seen, Setup};
use super::{PATIENCE, Refused, Served, Socket, connect};

/// What an agent says that sends the views of two bots at once.
const VIEWS: ViewSupport = ViewSupport {
    level: VIEWS_LEVEL,
    at_once: 2,
};

/// A view's route.
fn path(bot: BotId) -> String {
    format!("/api/v1/bots/{bot}/view")
}

impl Setup {
    /// `by`'s session asks for a ticket for `bot`'s view.
    async fn ask_view(&self, by: &Person, bot: BotId, take_over: bool) -> Seen {
        self.post(
            &path(bot),
            Some(&by.token),
            Some(json!({ "take_over": take_over })),
        )
        .await
    }

    /// A ticket for `by`'s session and `bot`, which must be given.
    async fn view_ticket(&self, by: &Person, bot: BotId) -> SecretString {
        let seen = self.ask_view(by, bot, false).await;
        assert_eq!(seen.status, 200, "{}", seen.text);
        let Some(ticket) = seen.body["ticket"].as_str() else {
            panic!("no ticket: {}", seen.text);
        };
        SecretString::from(ticket)
    }

    /// Why `by`'s session gets no ticket for `bot` now; `None` when it does.
    async fn view_refused(&self, by: &Person, bot: BotId) -> Option<String> {
        let seen = self.ask_view(by, bot, false).await;
        assert_eq!(seen.status, 200, "{}", seen.text);
        seen.body["refused"].as_str().map(ToOwned::to_owned)
    }

    /// `stream` says how `bot`'s view stands, as a message on the wire does.
    fn view_stands(&self, stream: &Stream, bot: BotId, no_picture: bool, lacks: ViewLacks) {
        let status = ViewStatus {
            bot_id: bot,
            no_picture,
            lacks,
        };
        self.view_says(stream, AgentMessage::ViewStatus(status));
    }

    /// `stream` sends a message of `bot`'s view, in the wire's parts.
    fn view_sends(&self, stream: &Stream, bot: BotId, data: &[u8], begins_picture: bool) {
        let message = ViewMessage::try_new(data.to_vec(), begins_picture).unwrap();
        for part in message.parts(bot) {
            self.view_says(stream, AgentMessage::ViewPart(part));
        }
    }

    /// `stream`'s first word on `bot`'s view, and a picture that is `data`.
    fn view_begins(&self, stream: &Stream, bot: BotId, data: &[u8]) {
        self.view_stands(stream, bot, false, ViewLacks::Nothing);
        self.view_sends(stream, bot, data, true);
    }

    fn view_says(&self, stream: &Stream, message: AgentMessage) {
        let (verdict, _) = self.registry.admit(&stream.lease, &message);
        let Verdict::View(source) = verdict else {
            panic!("it didn't pass: {verdict:?}");
        };
        self.registry.tell_view(source, message);
    }
}

/// What `stream` was asked of views since the last look, and nothing else: of
/// which bot, and the ask's number, or that nobody watches any more.
fn asks(stream: &mut Stream) -> Vec<(BotId, Option<u64>)> {
    core::iter::from_fn(|| stream.next())
        .map(|message| match message {
            ServerMessage::WatchView(WatchView { bot_id, ask }) => {
                (bot_id, ask.map(|ask| ask.get().get()))
            }
            other => panic!("not a watch: {other:?}"),
        })
        .collect()
}

/// Opens `bot`'s view at `served` with `by`'s session and `ticket`.
async fn open(
    served: &Served,
    by: &Person,
    bot: BotId,
    ticket: &SecretString,
) -> Result<Socket, Refused> {
    let target = format!("{}?ticket={}", path(bot), ticket.expose_secret());
    connect(served, Some(&by.token), &target).await
}

/// `by`'s open view of `bot`, whose first frame was read: no picture yet.
async fn watching(setup: &Setup, served: &Served, by: &Person, bot: BotId) -> Socket {
    let ticket = setup.view_ticket(by, bot).await;
    let mut socket = open(served, by, bot, &ticket).await.unwrap();
    assert_eq!(next(&mut socket).await, WAITS);
    socket
}

/// A frame of a view, as its client reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Frame {
    /// How the view stands: whether there's no picture, and what it lacks.
    Stands(bool, String),
    /// A message, as its agent sent it.
    Message(Vec<u8>),
    /// The server's close.
    Closed(u16, String),
    /// The connection ended without one.
    Ended,
}

/// The first frame: nothing is shown yet, and nothing is missing.
const WAITS: Waits = Waits;

/// See [`WAITS`].
#[derive(Debug, PartialEq, Eq)]
struct Waits;

impl PartialEq<Waits> for Frame {
    fn eq(&self, _: &Waits) -> bool {
        *self == stands(true, "nothing")
    }
}

fn stands(no_picture: bool, lacks: &str) -> Frame {
    Frame::Stands(no_picture, lacks.to_owned())
}

fn message(data: &[u8]) -> Frame {
    Frame::Message(data.to_vec())
}

/// `close`, as its client reads it.
fn closed(close: LiveViewClose) -> Frame {
    Frame::Closed(close.code(), close.reason().to_owned())
}

/// The next frame past the pings, within [`PATIENCE`].
async fn next<S>(socket: &mut WebSocketStream<S>) -> Frame
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let reading = async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Ping(_))) => {}
                Some(Ok(Message::Binary(data))) => return Frame::Message(data.to_vec()),
                Some(Ok(Message::Text(text))) => {
                    let status: Value = serde_json::from_str(&text).unwrap();
                    assert_eq!(status.as_object().unwrap().len(), 2, "{text}");
                    return Frame::Stands(
                        status["no_picture"].as_bool().unwrap(),
                        status["lacks"].as_str().unwrap().to_owned(),
                    );
                }
                Some(Ok(Message::Close(Some(CloseFrame { code, reason })))) => {
                    return Frame::Closed(code.into(), reason.to_string());
                }
                None | Some(Err(_)) => return Frame::Ended,
                other => panic!("not a frame of a view: {other:?}"),
            }
        }
    };
    timeout(PATIENCE, reading).await.expect("a frame in time")
}

/// Waits, within [`PATIENCE`], until `so` holds. Something another task does
/// has nothing to wait on here.
async fn until(mut so: impl AsyncFnMut() -> bool) {
    let waiting = async {
        while !so().await {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(PATIENCE, waiting).await.expect("so in time");
}
