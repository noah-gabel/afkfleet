//! A bot's live view (Plan.md P18.9; ADR-0081): what the bot sees and the map
//! around it, as moving pictures in the app. This module is the contract that the
//! app and the server are built to. **No agent of a release sends a view yet,**
//! so every request ends in `agent_too_old`.
//!
//! # Opening one
//! 1. `POST /api/v1/bots/{id}/view` ([`LiveViewRequest`]) answers a
//!    [`LiveViewResponse`]: a ticket for one socket, or why there's none. It
//!    needs Manage on the bot, as its coordinates do: a picture tells where a
//!    base is. Below Manage it's 403, and a bot the caller can't see is 404. A
//!    bot that isn't in a world is no refusal: the view waits for it.
//! 2. `GET /api/v1/bots/{id}/view?ticket=…` ([`LiveViewQuery`]), with the same
//!    session's `Authorization: Bearer …` header, upgrades to the socket. The
//!    ticket is a secret, lives [`LIVE_VIEW_TICKET_MAX_SECS`] seconds, opens one
//!    socket, and belongs to the session and the bot it was asked for. Any
//!    other gets the same 404, a live events socket's included, and no live
//!    view's ticket opens that one.
//!
//! **The open socket is the lease:** nothing renews it. A person has one view
//! at a time over all their sessions. Another is refused as `elsewhere`, and
//! asked again with `take_over` it ends the first, which is told so
//! ([`LiveViewClose::TakenOver`]). **A request by the session that holds the
//! place is never `elsewhere`:** it ends that session's own older socket. So a
//! client whose connection broke gets its place back at once, though the server
//! hasn't noticed yet, and never has to ask with `take_over` for it.
//!
//! # Frames
//! - **The server sends a binary frame for each message** of the form
//!   fleet-core's [`live_view`](fleet_core::live_view) describes, whole and
//!   still deflated: at most [`LIVE_VIEW_MESSAGE_MAX_BYTES`]. It's a zlib
//!   stream (RFC 1950), each message its own, with nothing behind its end.
//!   Whoever inflates one stops at [`LIVE_VIEW_INFLATED_MAX_BYTES`]. One that
//!   goes on past it, that's cut short, that has bytes behind its end, whose
//!   checksum is wrong, or that's a raw deflate stream is broken, and none of
//!   it is used.
//! - **Every picture begins with the message that begins it.** What a viewer
//!   was too slow for is left out whole, up to the beginning of the next
//!   picture: so the frames that come always belong together.
//! - **Its text frames are JSON, a [`LiveViewStatus`] each:** how the view
//!   stands. The first frame is one, and another comes at each change.
//! - **The client says one thing,** a text frame with a [`LiveViewAsk`]: "I need
//!   a picture", because it couldn't draw on. At most
//!   [`LIVE_VIEW_ASKS_A_MINUTE`] a minute are heard, and one more does nothing.
//!   Besides, it answers the server's pings and closes. Anything else closes
//!   the socket with 1008.
//! - **Pings, and the socket's life,** are the live events': a ping every 15 s,
//!   no pong for 45 s ends it, and so does the end of the access token it
//!   opened with. [`LiveViewClose`] lists every code it's closed with, and what
//!   the client does then.
//!
//! # Why there's no picture
//! A [`LiveViewStatus`] tells two things apart that look the same:
//! - **Still coming:** `no_picture`, or a picture that isn't whole yet, with
//!   `lacks` `nothing`.
//! - **Something the Minecraft server sent couldn't be read:** `lacks`
//!   `unreadable`. What's missing comes back only when that server sends it
//!   again, which for a bot that stands still is when it connects the next
//!   time (ADR-0080, R3). It can be so while a picture runs.
//!
//! What the bot itself is doing (connecting, paused, stopped) its status says,
//! never this.
//!
//! # Who learns of it
//! The owner of the bot's account, and nobody else, while it happens: the
//! [`events`](crate::events) module's `bot_watchers`.

use fleet_core::live_view::caps;
use garde::Validate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::openapi::path::{Parameter, ParameterBuilder, ParameterIn};
use utoipa::openapi::schema::{ArrayBuilder, Schema};
use utoipa::openapi::{RefOr, Required};
use utoipa::{IntoParams, PartialSchema as _, ToSchema};

use crate::auth::USERNAME_MAX_CHARS;
use crate::int::integer_schema;
use crate::mfa::TOKEN_MAX_CHARS;
use crate::open::{Open, OpenEnum};
use crate::secret::SecretText;
use crate::text::BoundedText;

/// The longest a ticket lives, in seconds, as a live events socket's.
pub const LIVE_VIEW_TICKET_MAX_SECS: u32 = crate::events::EVENT_TICKET_MAX_SECS;
/// The largest binary frame of the socket: a message of the form, deflated.
pub const LIVE_VIEW_MESSAGE_MAX_BYTES: usize = caps::MAX_MESSAGE;
/// The largest message after it's inflated. Whoever inflates one stops there
/// and takes the message for broken.
pub const LIVE_VIEW_INFLATED_MAX_BYTES: usize = caps::MAX_INFLATED;
/// The largest text frame the server reads from a client.
pub const LIVE_VIEW_ASK_MAX_BYTES: usize = 125;
/// How many [`LiveViewAsk`]s a minute a socket is heard with. The next ones do
/// nothing, and never end the view.
pub const LIVE_VIEW_ASKS_A_MINUTE: u32 = 6;
/// The most people who watch one bot at the same time.
pub const LIVE_VIEW_MAX_VIEWERS: usize = 8;

/// `POST /bots/{id}/view`: a ticket for a bot's live view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LiveViewRequest {
    /// Whether to end the view this person has open elsewhere, if any. Ask
    /// without it first: `elsewhere` says that there is one.
    #[garde(skip)]
    pub take_over: bool,
}

/// `POST /bots/{id}/view`'s answer: a ticket with its `expires_in`, or else
/// `refused`.
#[derive(Debug, Serialize, Deserialize, TS, ToSchema)]
pub struct LiveViewResponse {
    /// The ticket, for `GET /api/v1/bots/{id}/view?ticket=…` with the same
    /// session's access token, once, within `expires_in` seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = SecretText::<TOKEN_MAX_CHARS>::schema, nullable = false)]
    pub ticket: Option<SecretText<TOKEN_MAX_CHARS>>,
    /// How many seconds the ticket has left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = integer_schema::<0, LIVE_VIEW_TICKET_MAX_SECS>, nullable = false)]
    pub expires_in: Option<u32>,
    /// Why there's no ticket. A reason this version doesn't know means "not
    /// now".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<LiveViewRefusal>", optional)]
    #[schema(value_type = Option<LiveViewRefusal>, nullable = false)]
    pub refused: Option<Open<LiveViewRefusal>>,
}

impl LiveViewResponse {
    /// The answer with `ticket`, which has `expires_in` seconds left.
    #[must_use]
    pub const fn ticket(ticket: SecretText<TOKEN_MAX_CHARS>, expires_in: u32) -> Self {
        Self {
            ticket: Some(ticket),
            expires_in: Some(expires_in),
            refused: None,
        }
    }

    /// The answer without a ticket, for `why`.
    #[must_use]
    pub fn refused(why: LiveViewRefusal) -> Self {
        Self {
            ticket: None,
            expires_in: None,
            refused: Some(why.into()),
        }
    }
}

/// Why a bot's live view can't be opened now.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on one always keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveViewRefusal {
    /// The bot's agent runs a version that can't send a view: it needs the
    /// next release.
    AgentTooOld,
    /// As many views run as fit: on the bot's machine, on the server, or of
    /// this bot. It doesn't say which, since whoever asks can only wait.
    MachineFull,
    /// This person has a view open already, of any bot and on any PC. Asked
    /// again with `take_over`, that one ends.
    Elsewhere,
    /// A Bedrock bot has no live view in this version.
    Bedrock,
}

impl OpenEnum for LiveViewRefusal {
    const ALL: &'static [Self] = &[
        Self::AgentTooOld,
        Self::MachineFull,
        Self::Elsewhere,
        Self::Bedrock,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::AgentTooOld => "agent_too_old",
            Self::MachineFull => "machine_full",
            Self::Elsewhere => "elsewhere",
            Self::Bedrock => "bedrock",
        }
    }
}

/// `GET /bots/{id}/view?ticket=…`: which ticket opens the socket. A parameter
/// that isn't this one, or one given twice, is refused (400).
#[derive(Debug, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct LiveViewQuery {
    /// The ticket from `POST /bots/{id}/view`. It has no rule of its own: any
    /// value that isn't a live ticket of the session for this bot gets the same
    /// 404, one too long included.
    #[garde(skip)]
    pub ticket: SecretText<TOKEN_MAX_CHARS>,
}

impl IntoParams for LiveViewQuery {
    fn into_params(_parameter_in_provider: impl Fn() -> Option<ParameterIn>) -> Vec<Parameter> {
        vec![
            ParameterBuilder::new()
                .name("ticket")
                .parameter_in(ParameterIn::Query)
                .required(Required::True)
                .description(Some(
                    "A ticket from `POST /api/v1/bots/{id}/view` for this bot, issued to the same session within 30 s, and never used before.",
                ))
                .schema(Some(SecretText::<TOKEN_MAX_CHARS>::schema()))
                .build(),
        ]
    }
}

/// How a live view stands: a text frame of its socket. The frame holds the
/// whole state, and the newest one counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct LiveViewStatus {
    /// What was shown before no longer holds, and nothing takes its place yet:
    /// the bot isn't in a world, or its picture has still to begin. The next
    /// binary frame ends it.
    pub no_picture: bool,
    /// What the picture lacks and no new one brings back.
    #[ts(as = "LiveViewLacks")]
    #[schema(value_type = LiveViewLacks)]
    pub lacks: Open<LiveViewLacks>,
}

/// What a live view lacks that no new picture brings back.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on one always keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveViewLacks {
    /// Nothing: what isn't there yet is still coming.
    Nothing,
    /// Something the Minecraft server sent couldn't be read. It comes back when
    /// that server sends it again: for a bot that stands still, when it
    /// connects the next time.
    Unreadable,
}

impl OpenEnum for LiveViewLacks {
    const ALL: &'static [Self] = &[Self::Nothing, Self::Unreadable];

    fn as_str(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Unreadable => "unreadable",
        }
    }
}

/// The one thing a client may say on a live view's socket, as a text frame:
/// `{"ask":"picture"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LiveViewAsk {
    /// What it asks for.
    #[garde(skip)]
    pub ask: LiveViewAskKind,
}

/// What a client may ask for on a live view's socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveViewAskKind {
    /// A new picture from its beginning: the client couldn't read or draw what
    /// came. It comes as soon as the view's own pace allows one.
    Picture,
}

/// Why the server closed a live view's socket: its close code and reason. The
/// codes are the contract, and a code the live events' socket has too means the
/// same there ([`SocketClose`](crate::events::SocketClose)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LiveViewClose {
    /// The server is shutting down (1001): open it again, with the live events'
    /// waiting times.
    ShuttingDown,
    /// The client sent a frame the server doesn't take (1008): the app has a
    /// fault, and the view stays closed.
    RefusedFrame,
    /// A read the socket needed failed (1013): open it again, with the waiting
    /// times.
    Busy,
    /// No pong for the idle timeout (4000): open it again, with the waiting
    /// times.
    Idle,
    /// The session ended, or the access token the socket opened with expired
    /// (4001): open it again at once. The refresh decides whether the session
    /// lives.
    Unauthenticated,
    /// The client read so slowly that it cost everyone else pictures (4002):
    /// the view stays closed until the person asks for it.
    TooSlow,
    /// The same person opened a view elsewhere and ended this one (4003): it
    /// stays closed.
    TakenOver,
    /// The person may no longer watch this bot, or it's gone (4004). It doesn't
    /// say which, and it stays closed.
    NotAllowed,
    /// The bot moved to a machine that has no room for another view (4005).
    MachineFull,
    /// The bot moved to a machine whose agent can't send a view (4006).
    AgentTooOld,
}

impl LiveViewClose {
    /// Every close, each exactly once.
    pub const ALL: [Self; 10] = [
        Self::ShuttingDown,
        Self::RefusedFrame,
        Self::Busy,
        Self::Idle,
        Self::Unauthenticated,
        Self::TooSlow,
        Self::TakenOver,
        Self::NotAllowed,
        Self::MachineFull,
        Self::AgentTooOld,
    ];

    /// Its close code.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::ShuttingDown => 1001,
            Self::RefusedFrame => 1008,
            Self::Busy => 1013,
            Self::Idle => 4000,
            Self::Unauthenticated => 4001,
            Self::TooSlow => 4002,
            Self::TakenOver => 4003,
            Self::NotAllowed => 4004,
            Self::MachineFull => 4005,
            Self::AgentTooOld => 4006,
        }
    }

    /// Its reason: a fixed sentence, never runtime data, at most 123 bytes as a
    /// close frame allows.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::ShuttingDown => "The server is shutting down.",
            Self::RefusedFrame => "Only an ask for a picture, pongs and a close are accepted.",
            // `busy`'s text.
            Self::Busy => "The server is busy. Try again shortly.",
            Self::Idle => "The app stopped answering the server's pings.",
            // `unauthorized`'s text, as the uniform 401.
            Self::Unauthenticated => "Authentication is required.",
            Self::TooSlow => "The app read the live view too slowly.",
            Self::TakenOver => "The live view was opened somewhere else.",
            Self::NotAllowed => "This live view can't be watched any more.",
            Self::MachineFull => "The bot's new machine has no room for a live view.",
            Self::AgentTooOld => "The bot's new machine can't send a live view yet.",
        }
    }

    /// The close with `code`, if the server closes a view with it.
    #[must_use]
    pub fn of_code(code: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|close| close.code() == code)
    }

    /// The refusal that says the same before a socket opens, if there's one:
    /// the person reads one sentence for both.
    #[must_use]
    pub const fn refusal(self) -> Option<LiveViewRefusal> {
        match self {
            Self::MachineFull => Some(LiveViewRefusal::MachineFull),
            Self::AgentTooOld => Some(LiveViewRefusal::AgentTooOld),
            Self::ShuttingDown
            | Self::RefusedFrame
            | Self::Busy
            | Self::Idle
            | Self::Unauthenticated
            | Self::TooSlow
            | Self::TakenOver
            | Self::NotAllowed => None,
        }
    }
}

/// The usernames of a bot's watchers.
pub(crate) fn watchers_schema() -> RefOr<Schema> {
    ArrayBuilder::new()
        .items(BoundedText::<USERNAME_MAX_CHARS>::schema())
        .into()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;
    use crate::events::SocketClose;

    fn refusal_of(answer: &LiveViewResponse) -> Option<&str> {
        answer.refused.as_ref().map(Open::as_str)
    }

    #[test]
    fn a_request_says_whether_it_takes_over_and_nothing_else() {
        for take_over in [false, true] {
            let request = LiveViewRequest { take_over };
            let json = serde_json::to_value(request).unwrap();

            assert_eq!(json, json!({ "take_over": take_over }));
            assert!(request.validate().is_ok());
            let read: LiveViewRequest = serde_json::from_value(json).unwrap();
            assert_eq!(read, request);
        }
        for refused in [
            json!({}),
            json!({ "take_over": null }),
            json!({ "take_over": "yes" }),
            json!({ "take_over": true, "since": 1 }),
        ] {
            assert!(
                serde_json::from_value::<LiveViewRequest>(refused.clone()).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn an_answer_is_a_ticket_or_a_reason() {
        let ticket = LiveViewResponse::ticket(SecretText::new("a-ticket".to_owned()), 30);
        let refused = LiveViewResponse::refused(LiveViewRefusal::MachineFull);

        assert_eq!(
            serde_json::to_value(&ticket).unwrap(),
            json!({ "ticket": "a-ticket", "expires_in": 30 })
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap(),
            json!({ "refused": "machine_full" })
        );
    }

    #[test]
    fn an_answer_reads_back_and_a_newer_servers_parts_dont_break_it() {
        let ticket: LiveViewResponse = serde_json::from_value(json!({
            "ticket": "a-ticket", "expires_in": 30, "until": 7
        }))
        .unwrap();
        let refused: LiveViewResponse =
            serde_json::from_value(json!({ "refused": "the_moon_is_full" })).unwrap();

        assert_eq!(ticket.ticket.unwrap().expose(), "a-ticket");
        assert_eq!(ticket.expires_in, Some(30));
        assert!(ticket.refused.is_none());
        assert!(refused.ticket.is_none());
        assert_eq!(refusal_of(&refused), Some("the_moon_is_full"));
        assert_eq!(refused.refused.unwrap().known(), None);
    }

    #[test]
    fn a_ticket_never_prints() {
        let answer = LiveViewResponse::ticket(SecretText::new("a-ticket".to_owned()), 30);
        let query: LiveViewQuery = serde_json::from_value(json!({ "ticket": "a-ticket" })).unwrap();

        assert!(query.validate().is_ok());
        assert_eq!(query.ticket.expose(), "a-ticket");
        for shown in [format!("{answer:?}"), format!("{query:?}")] {
            assert!(!shown.contains("a-ticket"), "{shown}");
        }
    }

    #[test]
    fn the_query_takes_its_ticket_alone() {
        let more = json!({ "ticket": "a-ticket", "bot": "1" });

        assert!(serde_json::from_value::<LiveViewQuery>(more).is_err());
        assert!(serde_json::from_value::<LiveViewQuery>(json!({})).is_err());
    }

    #[test]
    fn the_wire_names_are_the_serde_names() {
        fn names<E: OpenEnum + Serialize>() -> Vec<&'static str> {
            for value in E::ALL {
                assert_eq!(serde_json::to_value(value).unwrap(), json!(value.as_str()));
            }
            E::ALL.iter().map(|value| value.as_str()).collect()
        }

        assert_eq!(
            names::<LiveViewRefusal>(),
            ["agent_too_old", "machine_full", "elsewhere", "bedrock"]
        );
        assert_eq!(names::<LiveViewLacks>(), ["nothing", "unreadable"]);
    }

    /// "Still coming" and "couldn't be read" are two frames, with a picture and
    /// without.
    #[rstest]
    #[case::still_coming(true, LiveViewLacks::Nothing, json!({ "no_picture": true, "lacks": "nothing" }))]
    #[case::unreadable(true, LiveViewLacks::Unreadable, json!({ "no_picture": true, "lacks": "unreadable" }))]
    #[case::a_picture(false, LiveViewLacks::Nothing, json!({ "no_picture": false, "lacks": "nothing" }))]
    #[case::a_picture_that_lacks_something(false, LiveViewLacks::Unreadable, json!({ "no_picture": false, "lacks": "unreadable" }))]
    fn a_status_says_both_things_apart(
        #[case] no_picture: bool,
        #[case] lacks: LiveViewLacks,
        #[case] frame: Value,
    ) {
        let status = LiveViewStatus {
            no_picture,
            lacks: lacks.into(),
        };

        assert_eq!(serde_json::to_value(&status).unwrap(), frame);
        assert_eq!(
            serde_json::from_value::<LiveViewStatus>(frame).unwrap(),
            status
        );
    }

    #[test]
    fn a_newer_servers_status_still_reads() {
        let status: LiveViewStatus = serde_json::from_value(json!({
            "no_picture": false, "lacks": "a_dimension", "since": 4
        }))
        .unwrap();

        assert!(!status.no_picture);
        assert_eq!(status.lacks.known(), None);
        assert_eq!(status.lacks.as_str(), "a_dimension");
    }

    #[test]
    fn the_client_says_one_thing_and_it_fits_its_frame() {
        let ask = LiveViewAsk {
            ask: LiveViewAskKind::Picture,
        };
        let frame = serde_json::to_string(&ask).unwrap();

        assert_eq!(frame, r#"{"ask":"picture"}"#);
        assert!(frame.len() <= LIVE_VIEW_ASK_MAX_BYTES);
        assert!(ask.validate().is_ok());
        assert_eq!(serde_json::from_str::<LiveViewAsk>(&frame).unwrap(), ask);
    }

    #[rstest]
    #[case::nothing("")]
    #[case::no_ask("{}")]
    #[case::another(r#"{"ask":"place"}"#)]
    #[case::more(r#"{"ask":"picture","of":"AfkBot1"}"#)]
    #[case::no_object(r#""picture""#)]
    fn anything_else_a_client_says_doesnt_read(#[case] frame: &str) {
        assert!(serde_json::from_str::<LiveViewAsk>(frame).is_err());
    }

    /// The app that's out and the server that's out agree on these for good.
    #[rstest]
    #[case::shutting_down(LiveViewClose::ShuttingDown, 1001)]
    #[case::refused_frame(LiveViewClose::RefusedFrame, 1008)]
    #[case::busy(LiveViewClose::Busy, 1013)]
    #[case::idle(LiveViewClose::Idle, 4000)]
    #[case::unauthenticated(LiveViewClose::Unauthenticated, 4001)]
    #[case::too_slow(LiveViewClose::TooSlow, 4002)]
    #[case::taken_over(LiveViewClose::TakenOver, 4003)]
    #[case::not_allowed(LiveViewClose::NotAllowed, 4004)]
    #[case::machine_full(LiveViewClose::MachineFull, 4005)]
    #[case::agent_too_old(LiveViewClose::AgentTooOld, 4006)]
    fn each_close_has_its_code(#[case] close: LiveViewClose, #[case] code: u16) {
        assert_eq!(close.code(), code);
        assert_eq!(LiveViewClose::of_code(code), Some(close));
    }

    #[test]
    fn a_code_no_view_is_closed_with_is_none_of_them() {
        for code in [1000, 1006, 4007] {
            assert_eq!(LiveViewClose::of_code(code), None);
        }
    }

    #[test]
    fn every_reason_fits_a_close_frame_and_reads_as_written() {
        for close in LiveViewClose::ALL {
            assert!(close.reason().len() <= 123, "{close:?}");
            assert_eq!(
                BoundedText::<123>::new(close.reason()).as_str(),
                close.reason(),
                "{close:?}"
            );
        }
    }

    /// A code both sockets use means one thing, so that a reader of a log or of
    /// the app's code never has to ask which socket it was.
    #[test]
    fn a_code_the_events_socket_has_too_means_the_same() {
        let shared: Vec<(SocketClose, LiveViewClose)> = SocketClose::ALL
            .into_iter()
            .filter_map(|events| Some((events, LiveViewClose::of_code(events.code())?)))
            .collect();

        assert_eq!(shared.len(), SocketClose::ALL.len());
        for (events, view) in shared {
            assert_eq!(format!("{events:?}"), format!("{view:?}"));
        }
    }

    #[test]
    fn a_close_that_a_refusal_says_too_has_its_name() {
        let same: Vec<LiveViewRefusal> = LiveViewClose::ALL
            .into_iter()
            .filter_map(LiveViewClose::refusal)
            .collect();

        assert_eq!(
            same,
            [LiveViewRefusal::MachineFull, LiveViewRefusal::AgentTooOld]
        );
    }

    /// The two caps the client holds are the form's own: fleet-client reads
    /// them here, since it doesn't know fleet-core.
    #[test]
    fn the_sizes_are_the_forms_own() {
        assert_eq!(LIVE_VIEW_MESSAGE_MAX_BYTES, 256 * 1024);
        assert_eq!(LIVE_VIEW_INFLATED_MAX_BYTES, 255 * 1024);
        assert_eq!(LIVE_VIEW_TICKET_MAX_SECS, 30);
        assert_eq!(LIVE_VIEW_ASKS_A_MINUTE, 6);
    }
}
