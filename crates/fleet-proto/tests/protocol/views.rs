//! A bot's live view on the wire (Plan.md P18.9; ADR-0081): each message's
//! bytes, written out, what a peer of an older release makes of them, and how
//! little a part adds to what it carries.

use fleet_core::id::BotId;
use fleet_proto::control::{
    AgentMessage, MAX_AGENT_MESSAGE_BYTES, ServerMessage, VIEW_MESSAGE_MAX_BYTES,
    VIEW_PART_MAX_BYTES, VIEW_UNTAKEN_MAX_BYTES, ViewAsk, ViewLacks, ViewMessage, ViewParts,
    ViewStatus, ViewTaken, WatchView,
};
use fleet_proto::generated as wire;
use fleet_proto::{ConvertError, Problem};
use prost::Message;
use rstest::rstest;

use crate::same_server_message;

const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";

fn bot() -> BotId {
    BOT.parse().unwrap()
}

/// Bytes written as pairs of hexadecimal digits, with the bot's ID as `id`.
fn hex(text: &str) -> Vec<u8> {
    text.replace("id", "01 8b cf e5 68 00 7b ab ab ab ab ab ab ab ab ab")
        .split_whitespace()
        .map(|pair| u8::from_str_radix(pair, 16).unwrap())
        .collect()
}

/// What the agent sends, byte for byte. Once an agent says level 1, no number
/// here ever means something else.
#[rstest]
#[case::a_whole_small_picture(
    AgentMessage::ViewPart(small_part(true)),
    "42 1b 0a 10 id 12 03 aa bb cc 18 01 20 01"
)]
#[case::a_message_of_a_running_picture(
    AgentMessage::ViewPart(small_part(false)),
    "42 19 0a 10 id 12 03 aa bb cc 20 01"
)]
#[case::still_coming(status(true, ViewLacks::Nothing), "4a 16 0a 10 id 10 01 18 01")]
#[case::unreadable(status(true, ViewLacks::Unreadable), "4a 16 0a 10 id 10 01 18 02")]
#[case::a_picture_with_something_missing(
    status(false, ViewLacks::Unreadable),
    "4a 14 0a 10 id 18 02"
)]
fn what_an_agent_sends_of_a_view_has_these_bytes(
    #[case] message: AgentMessage,
    #[case] bytes: &str,
) {
    let written = wire::AgentMessage::try_from(message.clone()).unwrap();
    let read = wire::AgentMessage::decode(hex(bytes).as_slice()).unwrap();

    assert_eq!(written.encode_to_vec(), hex(bytes));
    assert_eq!(AgentMessage::try_from(read), Ok(message));
}

/// What the server sends, byte for byte.
#[rstest]
#[case::the_first_ask(watch(Some(ViewAsk::FIRST)), "6a 14 0a 10 id 10 01")]
#[case::the_next_ask(watch(Some(ViewAsk::FIRST.next())), "6a 14 0a 10 id 10 02")]
#[case::nobody_watches(watch(None), "6a 12 0a 10 id")]
#[case::taken(ServerMessage::ViewTaken(ViewTaken { bytes: 65_536 }), "72 04 08 80 80 04")]
fn what_the_server_sends_of_a_view_has_these_bytes(
    #[case] message: ServerMessage,
    #[case] bytes: &str,
) {
    let written = wire::ServerMessage::try_from(message.clone()).unwrap();
    let read = wire::ServerMessage::decode(hex(bytes).as_slice()).unwrap();

    assert_eq!(written.encode_to_vec(), hex(bytes));
    let read = ServerMessage::try_from(read).unwrap();
    assert!(same_server_message(&read, &message), "{read:?}");
}

fn small_part(begins_picture: bool) -> fleet_proto::control::ViewPart {
    let message = ViewMessage::try_new(vec![0xAA, 0xBB, 0xCC], begins_picture).unwrap();
    message.parts(bot()).next().unwrap()
}

fn status(no_picture: bool, lacks: ViewLacks) -> AgentMessage {
    AgentMessage::ViewStatus(ViewStatus {
        bot_id: bot(),
        no_picture,
        lacks,
    })
}

fn watch(ask: Option<ViewAsk>) -> ServerMessage {
    ServerMessage::WatchView(WatchView { bot_id: bot(), ask })
}

// --- A peer from before the live view --------------------------------------------

/// Both envelopes as a peer from before the live view reads them: it knows none
/// of the cases it's sent here. One that it knows stands for the others.
mod before {
    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct ServerMessage {
        #[prost(oneof = "FromServer", tags = "4")]
        pub(super) msg: Option<FromServer>,
    }

    #[derive(Clone, PartialEq, Eq, prost::Oneof)]
    pub(super) enum FromServer {
        #[prost(message, tag = "4")]
        Unassign(fleet_proto::generated::UnassignBot),
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct AgentMessage {
        #[prost(oneof = "FromAgent", tags = "2")]
        pub(super) msg: Option<FromAgent>,
    }

    #[derive(Clone, PartialEq, Eq, prost::Oneof)]
    pub(super) enum FromAgent {
        #[prost(message, tag = "2")]
        Heartbeat(fleet_proto::generated::Heartbeat),
    }
}

/// Why the server asks the hello's `views` level first: an agent from before
/// the live view finds no message in one of its. That's a message it can't
/// read, and an agent ends its stream at one, with every bot's (fleet-agent's
/// `link::an_unreadable_first_message_is_said_at_error`).
#[rstest]
#[case::a_watch(watch(Some(ViewAsk::FIRST)))]
#[case::the_end_of_one(watch(None))]
#[case::a_count(ServerMessage::ViewTaken(ViewTaken { bytes: 1 }))]
fn an_older_agent_finds_no_message_in_a_live_views(#[case] message: ServerMessage) {
    let bytes = wire::ServerMessage::try_from(message)
        .unwrap()
        .encode_to_vec();

    let read = before::ServerMessage::decode(bytes.as_slice()).unwrap();

    assert_eq!(read.msg, None);
    assert_eq!(
        ServerMessage::try_from(wire::ServerMessage { msg: None }).err(),
        Some(ConvertError::new("ServerMessage.msg", Problem::Missing)),
        "what it makes of no message"
    );
}

/// Why an agent waits for a `WatchView` first: a server from before the live
/// view finds no message in one of its. It drops that one and the stream goes
/// on (fleet-server's
/// `grpc_control::session::a_message_that_doesnt_convert_is_dropped_and_the_stream_stays`),
/// so the view would go nowhere, and no `ViewTaken` would ever come.
#[rstest]
#[case::a_part(AgentMessage::ViewPart(small_part(true)))]
#[case::a_status(status(false, ViewLacks::Nothing))]
fn an_older_server_finds_no_message_in_a_live_views(#[case] message: AgentMessage) {
    let bytes = wire::AgentMessage::try_from(message)
        .unwrap()
        .encode_to_vec();

    let read = before::AgentMessage::decode(bytes.as_slice()).unwrap();

    assert_eq!(read.msg, None);
    assert_eq!(
        AgentMessage::try_from(wire::AgentMessage { msg: None }),
        Err(ConvertError::new("AgentMessage.msg", Problem::Missing)),
        "what it makes of no message"
    );
}

/// A later agent's reason for what a view lacks doesn't convert, so this server
/// drops the whole status, `no_picture` too, and the agent never learns of it:
/// it needs the server's word first that it reads one.
#[test]
fn a_reason_this_version_doesnt_know_is_refused() {
    let later = wire::AgentMessage {
        msg: Some(wire::agent_message::Msg::ViewStatus(wire::ViewStatus {
            bot_id: bot().as_uuid().as_bytes().to_vec(),
            no_picture: false,
            lacks: 3,
        })),
    };

    assert_eq!(
        AgentMessage::try_from(later),
        Err(ConvertError::new("ViewStatus.lacks", Problem::Unknown))
    );
}

// --- The sizes -------------------------------------------------------------------

/// The largest message of a view over the wire and back. What its parts add is
/// next to nothing, and none of them comes near a message's limit.
#[test]
fn the_largest_message_crosses_in_parts_that_add_next_to_nothing() {
    let data: Vec<u8> = (0..VIEW_MESSAGE_MAX_BYTES)
        .map(|n| u8::try_from(n % 251).unwrap())
        .collect();
    let message = ViewMessage::try_new(data, true).unwrap();
    let mut parts = ViewParts::default();
    let mut came = Vec::new();
    let mut largest = 0;

    for part in message.parts(bot()) {
        let sent = wire::AgentMessage::try_from(AgentMessage::ViewPart(part)).unwrap();
        largest = largest.max(sent.encoded_len());
        let read = wire::AgentMessage::decode(sent.encode_to_vec().as_slice()).unwrap();
        let AgentMessage::ViewPart(part) = AgentMessage::try_from(read).unwrap() else {
            panic!("a part");
        };
        came.extend(parts.take(part).unwrap());
    }

    assert_eq!(came, [message]);
    assert!(largest <= VIEW_PART_MAX_BYTES + 32, "{largest} bytes");
    assert!(largest < MAX_AGENT_MESSAGE_BYTES / 100);
    assert_eq!(
        VIEW_MESSAGE_MAX_BYTES,
        fleet_core::live_view::caps::MAX_MESSAGE
    );
    assert_eq!(
        VIEW_UNTAKEN_MAX_BYTES / VIEW_PART_MAX_BYTES,
        4,
        "so the line is never idle while the server's word is on its way"
    );
}
