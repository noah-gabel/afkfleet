//! What a Bedrock bot's translator says of its server on its channel inside the
//! bot's connection (ADR-0075, L7 and L14; `translator/protocol/README.md`, E).
//!
//! It's read on every connection: a Java server that says so itself only has the
//! bot trust its replies less, as if it never answered, and may take that back.

use azalea::protocol::packets::common::c_custom_payload::ClientboundCustomPayload;

const CHANNEL: &str = "afkfleet:translator";
/// The message on whether the server answers the question behind a click.
const SERVER_ANSWERS: u8 = 2;

/// Whether the server answers, if `told` says so. While the translator doesn't
/// know it yet, it makes up no reply, so each that comes is the server's.
pub(super) fn server_answers(told: &ClientboundCustomPayload) -> Option<bool> {
    if told.identifier.to_string() != CHANNEL {
        return None;
    }
    match *told.data {
        [SERVER_ANSWERS, 0 | 1] => Some(true),
        [SERVER_ANSWERS, 2] => Some(false),
        _ => None,
    }
}
