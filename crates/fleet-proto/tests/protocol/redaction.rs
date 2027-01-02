//! A secret on the wire never prints: not in a generated message's `Debug`, not
//! in an envelope or a request around it, and not in a conversion's error. Any
//! field named like a secret belongs to a redacted message (ADR-0019). Nor does
//! a byte of a bot's live view print, which says where the bot stands
//! (ADR-0081).

use std::collections::BTreeSet;

use chrono::DateTime;
use fleet_core::bot::{BotSnapshot, BotState};
use fleet_core::disconnect::{DisconnectReason, Transfer};
use fleet_core::id::BotId;
use fleet_proto::control::{AgentMessage, ServerMessage, ViewMessage, ViewPart, ViewParts};
use fleet_proto::generated as wire;

use crate::WIRE_SCHEMA;

const TOKEN: &str = "eyJhbGciOi.secret-token-value";
const NAME: &str = "AfkBot1";
const PROFILE: [u8; 16] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0x4d, 0xef, 0x81, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
];
/// The private key of a Bedrock login: one byte over and over, so that its
/// form in any output is easy to look for.
const KEY: [u8; 48] = [0x5A; 48];
const BOT: [u8; 16] = [
    0x01, 0x8b, 0xcf, 0xe5, 0x68, 0x00, 0x7b, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab,
];

fn online(token: &str) -> wire::OnlineSession {
    wire::OnlineSession {
        username: NAME.to_owned(),
        uuid: PROFILE.to_vec(),
        access_token: token.to_owned(),
        expires_at_unix_ms: Some(1_790_000_000_000),
    }
}

/// A Bedrock login whose name and device are the Java session's.
fn bedrock(token: &str) -> wire::BedrockSession {
    wire::BedrockSession {
        multiplayer_token: token.to_owned(),
        login_key: KEY.to_vec(),
        device_id: PROFILE.to_vec(),
        gamertag: NAME.to_owned(),
        expires_at_unix_ms: Some(1_790_000_000_000),
    }
}

fn grant_of(session: wire::session_grant::Session) -> wire::ServerMessage {
    wire::ServerMessage {
        msg: Some(wire::server_message::Msg::SessionGrant(
            wire::SessionGrant {
                id: 1,
                bot_id: BOT.to_vec(),
                session: Some(session),
            },
        )),
    }
}

fn grant(token: &str) -> wire::ServerMessage {
    grant_of(wire::session_grant::Session::Online(online(token)))
}

fn bedrock_grant(token: &str) -> wire::ServerMessage {
    grant_of(wire::session_grant::Session::Bedrock(bedrock(token)))
}

/// The ways the profile's UUID could show up in a `Debug` output: prost's byte
/// list, and the UUID's text.
fn profile_forms() -> [String; 3] {
    [
        format!("{:?}", PROFILE.to_vec()),
        uuid::Uuid::from_bytes(PROFILE).hyphenated().to_string(),
        uuid::Uuid::from_bytes(PROFILE).simple().to_string(),
    ]
}

fn assert_hides_the_session(output: &str) {
    assert!(!output.contains(TOKEN), "the token printed: {output}");
    assert!(!output.contains(NAME), "the name printed: {output}");
    for form in profile_forms() {
        assert!(!output.contains(&form), "the profile printed: {output}");
    }
    for form in ["90, 90", "5a5a", "5A5A"] {
        assert!(!output.contains(form), "the key printed: {output}");
    }
}

#[test]
fn an_online_session_prints_its_expiry_only() {
    assert_eq!(
        format!("{:?}", online(TOKEN)),
        "OnlineSession { expires_at_unix_ms: Some(1790000000000), .. }"
    );
    assert_eq!(
        format!("{:#?}", online(TOKEN)),
        "OnlineSession {\n    expires_at_unix_ms: Some(\n        1790000000000,\n    ),\n    ..\n}"
    );
}

#[test]
fn a_bedrock_session_prints_its_end_only() {
    assert_eq!(
        format!("{:?}", bedrock(TOKEN)),
        "BedrockSession { expires_at_unix_ms: Some(1790000000000), .. }"
    );
    assert_eq!(
        format!("{:#?}", bedrock(TOKEN)),
        "BedrockSession {\n    expires_at_unix_ms: Some(\n        1790000000000,\n    ),\n    ..\n}"
    );
}

#[rstest::rstest]
#[case::online(grant(TOKEN))]
#[case::bedrock(bedrock_grant(TOKEN))]
fn a_grant_and_everything_around_it_hide_the_session(#[case] message: wire::ServerMessage) {
    let wire::server_message::Msg::SessionGrant(inner) = message.msg.clone().unwrap() else {
        unreachable!("a grant");
    };
    for output in [
        format!("{inner:?}"),
        format!("{:?}", inner.session),
        format!("{message:?}"),
        format!("{message:#?}"),
        format!("{:?}", tonic::Request::new(message.clone())),
    ] {
        assert_hides_the_session(&output);
    }
}

#[test]
fn the_validated_grant_keeps_its_token_secret() {
    let message = ServerMessage::try_from(grant(TOKEN)).unwrap();
    for output in [format!("{message:?}"), format!("{message:#?}")] {
        assert!(!output.contains(TOKEN), "the token printed: {output}");
    }
}

fn offline_grant() -> wire::ServerMessage {
    wire::ServerMessage {
        msg: Some(wire::server_message::Msg::SessionGrant(
            wire::SessionGrant {
                id: 1,
                bot_id: BOT.to_vec(),
                session: Some(wire::session_grant::Session::Offline(
                    wire::OfflineSession {
                        username: NAME.to_owned(),
                    },
                )),
            },
        )),
    }
}

/// The validated grant, and the message around it, print the session's
/// kind and expiry: never the name or the UUID (the threat model), like
/// the wire's `OnlineSession`.
#[rstest::rstest]
#[case::online(
    grant(TOKEN),
    "credentials: Online { expires_at: 2026-09-21T14:13:20Z, .. }"
)]
#[case::offline(offline_grant(), "credentials: Offline { .. }")]
#[case::bedrock(
    bedrock_grant(TOKEN),
    "credentials: Bedrock { expires_at: 2026-09-21T14:13:20Z, .. }"
)]
fn the_validated_grant_shows_its_kind_and_expiry_never_the_name_or_the_uuid(
    #[case] message: wire::ServerMessage,
    #[case] kind: &str,
) {
    let ServerMessage::SessionGrant(grant) = ServerMessage::try_from(message).unwrap() else {
        unreachable!("a grant");
    };
    let message = ServerMessage::SessionGrant(grant.clone());

    for output in [
        format!("{grant:?}"),
        format!("{grant:#?}"),
        format!("{message:?}"),
        format!("{message:#?}"),
    ] {
        assert_hides_the_session(&output);
    }
    assert!(format!("{grant:?}").contains(kind), "{grant:?}");
}

#[test]
fn a_refused_token_never_shows_in_the_error() {
    let refused = format!("{TOKEN} with a space");
    let error = ServerMessage::try_from(grant(&refused)).unwrap_err();
    for output in [error.to_string(), format!("{error:?}")] {
        assert!(
            !output.contains("secret-token"),
            "the token printed: {output}"
        );
    }
}

/// Whichever field of a Bedrock login is refused, the error names the field
/// and never what stood in it, or in another one.
#[rstest::rstest]
#[case::the_token(|s: &mut wire::BedrockSession| s.multiplayer_token.push(' '), "multiplayer_token")]
#[case::the_keys_length(|s: &mut wire::BedrockSession| s.login_key.push(0x5A), "login_key")]
#[case::the_keys_number(|s: &mut wire::BedrockSession| s.login_key = vec![0xFF; 48], "login_key")]
#[case::the_device(|s: &mut wire::BedrockSession| s.device_id.push(1), "device_id")]
#[case::the_end(|s: &mut wire::BedrockSession| s.expires_at_unix_ms = None, "expires_at_unix_ms")]
fn a_refused_bedrock_login_never_shows_in_the_error(
    #[case] change: fn(&mut wire::BedrockSession),
    #[case] field: &str,
) {
    let mut session = bedrock(TOKEN);
    change(&mut session);
    let message = grant_of(wire::session_grant::Session::Bedrock(session));

    let error = ServerMessage::try_from(message).unwrap_err();

    assert_eq!(error.field, format!("BedrockSession.{field}"));
    for output in [error.to_string(), format!("{error:?}")] {
        assert_hides_the_session(&output);
        assert!(!output.contains("255, 255"), "the key printed: {output}");
    }
}

/// Fields named like a secret that aren't one, each with its reason.
const NOT_SECRETS: [(&str, &str, &str); 4] = [
    (
        "fleet.v1.Kick",
        "key",
        "a kick's translation key, such as multiplayer.disconnect.banned",
    ),
    (
        "fleet.v1.DeclaredMessage",
        "key",
        "the name a script sends a declared message by, such as balance",
    ),
    (
        "fleet.v1.ChatPattern",
        "key",
        "the name a script knows a chat pattern by, such as balance",
    ),
    (
        "fleet.v1.DeclaredSign",
        "key",
        "the name a script writes a declared sign by, such as price",
    ),
];

/// The bytes of a view print in no form: not as the list of numbers a derived
/// `Debug` writes, and not in the error of one that's too long.
#[test]
fn a_live_views_bytes_never_print() {
    let part = wire::ViewPart {
        bot_id: BOT.to_vec(),
        data: vec![0xC7; 7],
        begins_picture: true,
        ends_message: false,
    };
    let envelope = wire::AgentMessage {
        msg: Some(wire::agent_message::Msg::ViewPart(part.clone())),
    };
    let read = AgentMessage::try_from(envelope.clone()).unwrap();
    let message = ViewMessage::try_new(vec![0xC7; 7], true).unwrap();
    let mut parts = ViewParts::default();
    let AgentMessage::ViewPart(first) = read.clone() else {
        panic!("a part");
    };
    assert_eq!(parts.take(first), Ok(None), "the message goes on");
    let too_long = ViewPart::try_from(wire::ViewPart {
        data: vec![0xC7; 1 << 15],
        ..part.clone()
    })
    .unwrap_err();

    // Each says how many there are, by the field's name: the bot's ID has a 7
    // of its own.
    for (shown, count) in [
        (format!("{part:?}"), "bytes: 7"),
        (format!("{envelope:?}"), "bytes: 7"),
        (format!("{read:?}"), "bytes: 7"),
        (format!("{message:?}"), "bytes: 7"),
        (format!("{parts:?}"), "bytes: 7"),
        (format!("{too_long:?}"), "len: 32768"),
        (too_long.to_string(), "32768 bytes"),
    ] {
        for form in ["199", "c7", "C7"] {
            assert!(!shown.contains(form), "{form} in {shown}");
        }
        assert!(shown.contains(count), "no {count} in {shown}");
    }
}

/// Only the Owner and Admins read where a server sent a bot (ADR-0082), and a
/// server that prints a message it got doesn't ask who reads its log.
#[test]
fn where_a_server_sent_a_bot_never_prints() {
    let transfer = || wire::Transfer {
        address: Some("mc.example.com:19133".to_owned()),
    };
    let reason = DisconnectReason::Transferred(Transfer::read("mc.example.com", "19133"));
    let snapshot = BotSnapshot {
        bot_id: BotId::try_from(uuid::Uuid::from_bytes(BOT)).unwrap(),
        state: BotState::Stopped,
        since: DateTime::from_timestamp_millis(1_790_000_000_000).unwrap(),
        last_disconnect: Some(reason.clone()),
    };
    let message = AgentMessage::Status(snapshot);
    let on_the_wire = wire::AgentMessage::try_from(message.clone()).unwrap();

    for shown in [
        format!("{:?}", transfer()),
        format!("{:?}", wire::DisconnectReason::from(reason.clone())),
        format!("{reason:?}"),
        format!("{on_the_wire:?}"),
        format!("{message:?}"),
    ] {
        assert!(!shown.contains("example"), "{shown}");
        assert!(!shown.contains("19133"), "{shown}");
        assert!(shown.contains("has_address: true"), "{shown}");
    }
}

/// Words that make a field name look like a secret's.
const SECRET_WORDS: [&str; 4] = ["token", "secret", "password", "key"];

#[test]
fn every_field_named_like_a_secret_is_in_a_redacted_message() {
    let redacted: BTreeSet<&str> = WIRE_SCHEMA
        .lines()
        .filter_map(|line| line.strip_prefix("redacted "))
        .collect();
    let messages: BTreeSet<&str> = WIRE_SCHEMA
        .lines()
        .filter_map(|line| line.strip_prefix("message "))
        .collect();
    assert!(!redacted.is_empty());
    assert!(
        redacted.is_subset(&messages),
        "a redacted message doesn't exist"
    );

    let mut message = "";
    let mut seen = Vec::new();
    let mut flagged = Vec::new();
    for line in WIRE_SCHEMA.lines() {
        if let Some(name) = line.strip_prefix("message ") {
            message = name;
        } else if line.starts_with("enum ") || line.starts_with("service ") {
            message = "";
        } else if let Some(field) = line.strip_prefix("  ").filter(|_| !message.is_empty()) {
            let Some((_, rest)) = field.split_once(' ') else {
                continue;
            };
            let Some((name, _)) = rest.split_once(':') else {
                continue;
            };
            if !SECRET_WORDS.iter().any(|word| name.contains(word)) {
                continue;
            }
            seen.push(format!("{message}.{name}"));
            let allowed = redacted.contains(message)
                || NOT_SECRETS
                    .iter()
                    .any(|(owner, field, _)| *owner == message && *field == name);
            if !allowed {
                flagged.push(format!("{message}.{name}"));
            }
        }
    }
    // The guard really reads the schema's fields: it finds the token and the
    // kick's key.
    assert!(
        seen.contains(&"fleet.v1.OnlineSession.access_token".to_owned()),
        "{seen:?}"
    );
    assert!(seen.contains(&"fleet.v1.Kick.key".to_owned()), "{seen:?}");
    assert!(
        seen.contains(&"fleet.v1.BedrockSession.login_key".to_owned()),
        "{seen:?}"
    );
    assert!(
        seen.contains(&"fleet.v1.EnrollRequest.token".to_owned()),
        "{seen:?}"
    );
    assert!(
        flagged.is_empty(),
        "fields named like a secret outside a redacted message: {flagged:?}"
    );
}
