//! fleet-proto's tests (Plan.md P10.1; ADR-0019):
//!
//! - `round_trip`: every valid core value survives the wire unchanged, and
//!   every value of each enum the wire maps.
//! - `decode`: random and mutated bytes, received chat and modes in any form
//!   are refused or read as a valid value that reads back the same.
//! - `rejects`: one case per rule that refuses a message, with its error.
//! - `renewal`: a certificate renewal's messages: the wire, the answer's
//!   refusals and the shared limits.
//! - `enrollment`: the enrollment's messages: the wire, their refusals, the
//!   token's redaction and the shared limits.
//! - `hello`: a stream's first message, read with its protocol version first.
//! - `java_bots`: a Java bot's messages keep the bytes they always had
//!   (ADR-0082).
//! - `limits`: the largest legitimate messages fit the shared size limits.
//! - `peers`: what a peer of an older or a later release makes of a message,
//!   and what this one makes of its (ADR-0067).
//! - `redaction`: a secret never prints, and every field named like a secret
//!   belongs to a redacted message.
//! - `schema`: the pinned wire schema.
//! - `strategies`: the proptest strategies the files share.
//! - `views`: the live view's messages: their bytes, what a peer of another
//!   release makes of them, and their place in the limits (ADR-0081).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions would count as library code.
#![cfg(test)]

mod decode;
mod enrollment;
mod hello;
mod java_bots;
mod limits;
mod peers;
mod redaction;
mod rejects;
mod renewal;
mod round_trip;
mod schema;
mod screen;
mod script;
mod strategies;
mod views;

use fleet_core::mc::{BedrockLogin, GrantedSession, SessionCredentials};
use fleet_proto::control::{RejectReason, ServerMessage, SessionGrant};
use prost::Message;
use secrecy::ExposeSecret;

/// Every reason the server gives for refusing a hello or ending a stream.
const REJECT_REASONS: [RejectReason; 7] = [
    RejectReason::IncompatibleProtocol,
    RejectReason::AgentDisabled,
    RejectReason::NameMismatch,
    RejectReason::InvalidHello,
    RejectReason::AlreadyConnected,
    RejectReason::CertificateRevoked,
    RejectReason::CertificateExpired,
];

/// The wire schema the build script rendered from the .proto files.
const WIRE_SCHEMA: &str = include_str!(concat!(env!("OUT_DIR"), "/wire-schema.txt"));

/// Sends a validated message over the wire and reads it back: into its
/// generated envelope, into protobuf bytes, and back.
fn over_the_wire<T, W>(value: T) -> Result<T, fleet_proto::ConvertError>
where
    W: Message + Default + TryFrom<T, Error = fleet_proto::ConvertError>,
    T: TryFrom<W, Error = fleet_proto::ConvertError>,
{
    let bytes = W::try_from(value)?.encode_to_vec();
    T::try_from(W::decode(bytes.as_slice()).unwrap())
}

/// Whether two sets of credentials are the same, their secrets included. Only
/// tests compare secrets this way; the code never compares one outside
/// constant time.
fn same_credentials(a: &GrantedSession, b: &GrantedSession) -> bool {
    match (a, b) {
        (GrantedSession::Bedrock(a), GrantedSession::Bedrock(b)) => same_login(a, b),
        (
            GrantedSession::Java(SessionCredentials::Offline { username: a }),
            GrantedSession::Java(SessionCredentials::Offline { username: b }),
        ) => a == b,
        (
            GrantedSession::Java(SessionCredentials::Online {
                username,
                uuid,
                access_token,
                expires_at,
            }),
            GrantedSession::Java(SessionCredentials::Online {
                username: other_username,
                uuid: other_uuid,
                access_token: other_token,
                expires_at: other_expiry,
            }),
        ) => {
            username == other_username
                && uuid == other_uuid
                && access_token.expose_secret() == other_token.expose_secret()
                && expires_at == other_expiry
        }
        _ => false,
    }
}

/// Whether two Bedrock logins are the same, their secrets included.
fn same_login(a: &BedrockLogin, b: &BedrockLogin) -> bool {
    a.token.secret().expose_secret() == b.token.secret().expose_secret()
        && a.key.secret().expose_secret() == b.key.secret().expose_secret()
        && a.device_id == b.device_id
        && a.gamertag == b.gamertag
        && a.expires_at == b.expires_at
}

fn same_grant(a: &SessionGrant, b: &SessionGrant) -> bool {
    a.id == b.id && a.bot_id == b.bot_id && same_credentials(&a.credentials, &b.credentials)
}

/// Whether two server messages are the same. `ServerMessage` has no
/// `PartialEq`, since a grant holds a secret.
fn same_server_message(a: &ServerMessage, b: &ServerMessage) -> bool {
    match (a, b) {
        (ServerMessage::Welcome(a), ServerMessage::Welcome(b)) => a == b,
        (ServerMessage::Reconcile(a), ServerMessage::Reconcile(b)) => a == b,
        (ServerMessage::Assign(a), ServerMessage::Assign(b)) => a == b,
        (ServerMessage::Unassign(a), ServerMessage::Unassign(b)) => a == b,
        (ServerMessage::Update(a), ServerMessage::Update(b)) => a == b,
        (ServerMessage::SendChat(a), ServerMessage::SendChat(b)) => a == b,
        (ServerMessage::SessionGrant(a), ServerMessage::SessionGrant(b)) => same_grant(a, b),
        (ServerMessage::SessionDenied(a), ServerMessage::SessionDenied(b)) => a == b,
        (ServerMessage::Reject(a), ServerMessage::Reject(b)) => a == b,
        (ServerMessage::Lifecycle(a), ServerMessage::Lifecycle(b)) => a == b,
        (ServerMessage::ReadScreen(a), ServerMessage::ReadScreen(b)) => a == b,
        (ServerMessage::WatchFacts(a), ServerMessage::WatchFacts(b)) => a == b,
        (ServerMessage::WatchView(a), ServerMessage::WatchView(b)) => a == b,
        (ServerMessage::ViewTaken(a), ServerMessage::ViewTaken(b)) => a == b,
        _ => false,
    }
}
