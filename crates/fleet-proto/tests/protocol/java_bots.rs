//! What a Java bot's messages look like on the wire, byte for byte: as they
//! were before a Bedrock bot had ends of its own (ADR-0082). The file was
//! written by the release before, so a change that moves one of its bytes is a
//! change for every agent and server that's out there.

use core::num::NonZeroU64;
use core::time::Duration;
use std::fmt::Write as _;

use chrono::DateTime;
use fleet_core::bot::{
    BotAccount, BotNotification, BotSnapshot, BotSpec, BotState, DesiredRunState, FailReason,
    PauseReason, StickyState,
};
use fleet_core::disconnect::{
    AccountRestriction, ConflictKind, ConnectFailure, DisconnectReason, PermanentKind,
    SessionServerFailure,
};
use fleet_core::mc::SessionCredentials;
use fleet_core::mode::ModeDefinition;
use fleet_proto::control::{
    AgentMessage, Assignment, BotEvent, BotEventKind, ServerMessage, SessionDenied, SessionGrant,
    SessionRequest, SessionRequestId,
};
use fleet_proto::generated as wire;
use prost::Message;
use wire::bot_state::{self, State};

/// A message a line: what it is, and its bytes.
const BEFORE: &str = include_str!("golden/java-bots.hex");

const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";
const ACCOUNT: &str = "018bcfe5-6800-7ddd-8ddd-dddddddddddd";
const SINCE: i64 = 1_790_000_000_000;

const FAIL_REASONS: [FailReason; 10] = [
    FailReason::Permanent {
        kind: PermanentKind::Banned,
    },
    FailReason::Permanent {
        kind: PermanentKind::NotWhitelisted,
    },
    FailReason::Permanent {
        kind: PermanentKind::WrongVersion,
    },
    FailReason::Permanent {
        kind: PermanentKind::AccountBanned,
    },
    FailReason::Permanent {
        kind: PermanentKind::MultiplayerDisabled,
    },
    FailReason::Auth,
    FailReason::SessionDenied,
    FailReason::CrashLoop,
    FailReason::KickUnread,
    FailReason::ConnectionHung,
];

const PAUSED: PauseReason = PauseReason::Conflict {
    kind: ConflictKind::DuplicateLogin,
};

/// The listing of every message, as the file has it.
#[derive(Default)]
struct Listing(String);

impl Listing {
    fn line(&mut self, name: &str, message: &impl Message) {
        write!(self.0, "{name}: ").unwrap();
        for byte in message.encode_to_vec() {
            write!(self.0, "{byte:02x}").unwrap();
        }
        self.0.push('\n');
    }

    fn agent(&mut self, name: &str, message: AgentMessage) {
        self.line(name, &wire::AgentMessage::try_from(message).unwrap());
    }

    fn server(&mut self, name: &str, message: ServerMessage) {
        self.line(name, &wire::ServerMessage::try_from(message).unwrap());
    }
}

fn spec(account: BotAccount, server: &str) -> BotSpec {
    BotSpec {
        id: BOT.parse().unwrap(),
        account,
        server: server.parse().unwrap(),
        mode: ModeDefinition::afk(),
        desired: DesiredRunState::Running,
        conflict_texts: fleet_core::disconnect::ConflictTexts::try_new(&["Somebody else is here"])
            .unwrap(),
        chat_rate: fleet_core::chat::ChatRate::default(),
        chat_formats: fleet_core::chat::ChatFormats::default(),
    }
}

/// A state as an agent reports it: read from the wire, which doesn't carry
/// what a running state counts.
fn running(state: State) -> BotState {
    wire::BotState {
        state: Some(state),
        ..Default::default()
    }
    .try_into()
    .unwrap()
}

/// Every state a Java bot can be in, and every reason its sessions can end
/// for.
fn states() -> Vec<BotState> {
    let attempt = 2;
    let mut states = vec![BotState::Stopped];
    for again in [false, true] {
        states.extend([
            running(State::AwaitingSession(bot_state::AwaitingSession {
                attempt,
                fresh: again,
            })),
            running(State::Connecting(bot_state::Connecting {
                attempt,
                auth_retried: again,
            })),
            running(State::Backoff(bot_state::Backoff {
                attempt,
                fresh: again,
            })),
            BotState::Stopping { restart: again },
        ]);
    }
    states.push(running(State::Online(bot_state::Online {
        since_unix_ms: Some(SINCE),
        attempt,
    })));
    states.push(BotState::Paused { reason: PAUSED });
    states.extend(FAIL_REASONS.map(|reason| BotState::Failed { reason }));
    states
}

fn ends() -> Vec<DisconnectReason> {
    let mut ends = vec![
        DisconnectReason::kicked(Some("multiplayer.disconnect.server_shutdown"), "Closing"),
        DisconnectReason::kicked(Some("multiplayer.disconnect.kicked"), ""),
        DisconnectReason::kicked(None, "Come back tomorrow"),
        DisconnectReason::KickUnread,
        DisconnectReason::ConnectionClosed,
        DisconnectReason::AuthRejected,
        DisconnectReason::SessionCrashed,
        DisconnectReason::WatchdogTimeout,
        DisconnectReason::LivenessTimeout,
        DisconnectReason::RespawnFailed,
    ];
    ends.extend(
        [
            ConnectFailure::Refused,
            ConnectFailure::TimedOut,
            ConnectFailure::Unresolvable,
            ConnectFailure::HostUnavailable,
            ConnectFailure::Other,
            ConnectFailure::Blocked,
        ]
        .map(|failure| DisconnectReason::ConnectFailed { failure }),
    );
    ends.extend(
        [
            AccountRestriction::Banned,
            AccountRestriction::MultiplayerDisabled,
        ]
        .map(|restriction| DisconnectReason::AccountRestricted { restriction }),
    );
    ends.extend(
        [
            SessionServerFailure::Unreachable,
            SessionServerFailure::RateLimited,
            SessionServerFailure::TimedOut,
            SessionServerFailure::Unexpected,
        ]
        .map(|failure| DisconnectReason::SessionServerFailed { failure }),
    );
    ends
}

fn event(kind: BotEventKind) -> AgentMessage {
    AgentMessage::Event(BotEvent {
        bot_id: BOT.parse().unwrap(),
        at: DateTime::from_timestamp_millis(SINCE).unwrap(),
        kind,
    })
}

fn listing() -> String {
    let mut all = Listing::default();
    let id = SessionRequestId::new(NonZeroU64::new(7).unwrap());
    let bot_id = BOT.parse().unwrap();

    for (state, number) in states().into_iter().zip(1..) {
        let snapshot = BotSnapshot {
            bot_id,
            state,
            since: DateTime::from_timestamp_millis(SINCE).unwrap(),
            last_disconnect: None,
        };
        all.agent(&format!("state {number}"), AgentMessage::Status(snapshot));
    }
    for (end, number) in ends().into_iter().zip(1..) {
        let snapshot = BotSnapshot {
            bot_id,
            state: BotState::Stopped,
            since: DateTime::from_timestamp_millis(SINCE).unwrap(),
            last_disconnect: Some(end),
        };
        all.agent(&format!("end {number}"), AgentMessage::Status(snapshot));
    }
    let paused = BotNotification::Paused { reason: PAUSED };
    all.agent("alert paused", event(BotEventKind::Alert(paused)));
    for (reason, number) in FAIL_REASONS.into_iter().zip(1..) {
        let failed = BotNotification::Failed { reason };
        let name = format!("alert failed {number}");
        all.agent(&name, event(BotEventKind::Alert(failed)));
    }
    for fresh in [false, true] {
        let request = SessionRequest { id, bot_id, fresh };
        all.agent(
            &format!("session request, fresh {fresh}"),
            AgentMessage::SessionRequest(request),
        );
    }

    let offline = || BotAccount::Offline("AfkBot1".parse().unwrap());
    let online = || BotAccount::Online(ACCOUNT.parse().unwrap());
    let restores = core::iter::once(None)
        .chain([Some(StickyState::Paused(PAUSED))])
        .chain(FAIL_REASONS.map(|reason| Some(StickyState::Failed(reason))));
    for (restore, number) in restores.zip(1..) {
        let spec = spec(online(), "mc.example.com");
        all.server(
            &format!("assign {number}"),
            ServerMessage::Assign(Assignment { spec, restore }),
        );
    }
    for (name, account) in [("offline", offline()), ("online", online())] {
        all.server(
            &format!("update, {name}"),
            ServerMessage::Update(spec(account, "mc.example.com:25570")),
        );
    }
    for (name, credentials) in [
        (
            "offline",
            SessionCredentials::Offline {
                username: "AfkBot1".parse().unwrap(),
            },
        ),
        (
            "online",
            SessionCredentials::Online {
                username: "AfkBot1".parse().unwrap(),
                uuid: ACCOUNT.parse().unwrap(),
                access_token: "not-a-real-token".into(),
                expires_at: DateTime::from_timestamp_millis(SINCE).unwrap()
                    + Duration::from_hours(1),
            },
        ),
    ] {
        all.server(
            &format!("session grant, {name}"),
            ServerMessage::SessionGrant(SessionGrant {
                id,
                bot_id,
                credentials: credentials.into(),
            }),
        );
    }
    for retryable in [false, true] {
        all.server(
            &format!("session denied, retryable {retryable}"),
            ServerMessage::SessionDenied(SessionDenied {
                id,
                bot_id,
                retryable,
            }),
        );
    }
    all.0
}

#[test]
fn a_java_bots_messages_have_the_bytes_they_always_had() {
    let now = listing();

    assert_eq!(now.lines().count(), 74, "every message is in the listing");
    for (now, before) in now.lines().zip(BEFORE.lines()) {
        assert_eq!(now, before);
    }
    assert_eq!(now, BEFORE);
}
