//! Every valid core value survives the wire unchanged: core, the generated
//! message, protobuf bytes, the generated message, core.

use chrono::{DateTime, Utc};
use fleet_core::bot::{BotNotification, BotSnapshot, BotSpec, BotState, StickyState};
use fleet_core::chat::IncomingChat;
use fleet_core::disconnect::DisconnectReason;
use fleet_core::mode::ModeDefinition;
use fleet_proto::control::{AgentMessage, BotEvent, BotEventKind, ServerMessage};
use fleet_proto::generated as wire;
use proptest::prelude::*;

use crate::strategies::*;
use crate::{over_the_wire, same_server_message};

/// Every value of each enum the wire maps, so a mapping that swaps two of them
/// fails here, not only when a random case happens to reach it.
mod every_value {
    use core::time::Duration;

    use fleet_core::bot::Lifecycle;
    use fleet_core::bot::{FailReason, PauseReason};
    use fleet_core::chat::{IncomingChat, PlayerChatKind};
    use fleet_core::disconnect::{
        AccountRestriction, ConflictKind, ConnectFailure, DisconnectReason, PermanentKind,
        SessionServerFailure, Transfer,
    };
    use fleet_proto::control::{
        AgentMessage, BotEvent, BotEventKind, ChatFailedReason, LifecycleCommand, RejectReason,
        ServerMessage,
    };
    use fleet_proto::generated as wire;

    use super::{infallible, over_the_wire};
    use crate::{REJECT_REASONS, same_server_message};

    const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";
    const AGENT: &str = "018bcfe5-6800-7ccc-8ccc-cccccccccccc";
    const REQUEST: &str = "018bcfe5-6800-7aaa-9aaa-aaaaaaaaaaaa";

    fn event(kind: BotEventKind) -> AgentMessage {
        AgentMessage::Event(BotEvent {
            bot_id: BOT.parse().unwrap(),
            at: chrono::DateTime::from_timestamp_millis(1_790_000_000_000).unwrap(),
            kind,
        })
    }

    #[test]
    fn every_chat_failure_reason_round_trips() {
        for reason in [
            ChatFailedReason::Disconnected,
            ChatFailedReason::ChatUnavailable,
            ChatFailedReason::TimedOut,
            ChatFailedReason::SessionBusy,
            ChatFailedReason::NotInWorld,
            ChatFailedReason::NotOnline,
            ChatFailedReason::QueueFull,
            ChatFailedReason::RateLimited,
            ChatFailedReason::UnknownBot,
            ChatFailedReason::AgentBusy,
            ChatFailedReason::ShuttingDown,
        ] {
            let message = event(BotEventKind::ChatFailed {
                request: REQUEST.parse().unwrap(),
                reason,
            });
            assert_eq!(
                over_the_wire::<AgentMessage, wire::AgentMessage>(message.clone()),
                Ok(message)
            );
        }
    }

    #[test]
    fn every_pause_and_fail_reason_round_trips() {
        let pause = PauseReason::Conflict {
            kind: ConflictKind::DuplicateLogin,
        };
        let fails = [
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
            FailReason::Permanent {
                kind: PermanentKind::ServerBansTranslators,
            },
            FailReason::Auth,
            FailReason::SessionDenied,
            FailReason::CrashLoop,
            FailReason::KickUnread,
            FailReason::ConnectionHung,
            FailReason::Kicked,
        ];
        let sticky = std::iter::once(fleet_core::bot::StickyState::Paused(pause))
            .chain(fails.map(fleet_core::bot::StickyState::Failed));
        for state in sticky {
            assert_eq!(
                infallible::<_, wire::StickyState>(state),
                Ok(state),
                "{state:?}"
            );
            let bot_state = fleet_core::bot::BotState::from(state);
            assert_eq!(over_the_wire::<_, wire::BotState>(bot_state), Ok(bot_state));
        }
    }

    /// Whoever doesn't know the field `kick_unread` must still read the
    /// message: a server or an agent of an older release then has a closed
    /// connection, and a bot that stays stopped (ADR-0062).
    #[test]
    fn an_older_peer_reads_an_unread_kick_as_what_stands_beside_it() {
        use fleet_core::bot::{BotNotification, BotState, StickyState};
        let reason = FailReason::KickUnread;
        let mut disconnect = wire::DisconnectReason::from(DisconnectReason::KickUnread);
        let mut state = wire::BotState::try_from(BotState::Failed { reason }).unwrap();
        let mut sticky = wire::StickyState::from(StickyState::Failed(reason));
        let mut alert = wire::BotNotification::from(BotNotification::Failed { reason });
        let marks = [
            &mut disconnect.kick_unread,
            &mut state.kick_unread,
            &mut sticky.kick_unread,
            &mut alert.kick_unread,
        ];

        // An older peer's decoder skips the field.
        let marked = marks.map(std::mem::take);

        assert_eq!(marked, [true; 4]);
        let reason = FailReason::CrashLoop;
        assert_eq!(
            disconnect.try_into(),
            Ok(DisconnectReason::ConnectionClosed)
        );
        assert_eq!(state.try_into(), Ok(BotState::Failed { reason }));
        assert_eq!(sticky.try_into(), Ok(StickyState::Failed(reason)));
        assert_eq!(alert.try_into(), Ok(BotNotification::Failed { reason }));
    }

    /// Whoever doesn't know the field `transferred` must still read the
    /// message: a server of an older release then has a kick without a text,
    /// which is also what a Member reads (ADR-0082).
    #[test]
    fn an_older_peer_reads_a_transfer_as_a_kick_without_a_text() {
        let transfer = Transfer::read("mc.example.com", "19133");
        let mut disconnect = wire::DisconnectReason::from(DisconnectReason::Transferred(transfer));

        // An older peer's decoder skips the field.
        let marked = disconnect.transferred.take();

        assert_eq!(
            marked.unwrap().address.as_deref(),
            Some("mc.example.com:19133")
        );
        assert_eq!(
            disconnect.try_into(),
            Ok(DisconnectReason::kicked(None, ""))
        );
    }

    /// Whoever doesn't know the field `connection_hung` must still read the
    /// message: a server or an agent of an older release then has a bot that
    /// stays stopped.
    #[test]
    fn an_older_peer_reads_a_hung_connection_as_what_stands_beside_it() {
        use fleet_core::bot::{BotNotification, BotState, StickyState};
        let reason = FailReason::ConnectionHung;
        let mut state = wire::BotState::try_from(BotState::Failed { reason }).unwrap();
        let mut sticky = wire::StickyState::from(StickyState::Failed(reason));
        let mut alert = wire::BotNotification::from(BotNotification::Failed { reason });
        let marks = [
            &mut state.connection_hung,
            &mut sticky.connection_hung,
            &mut alert.connection_hung,
        ];

        // An older peer's decoder skips the field.
        let marked = marks.map(std::mem::take);

        assert_eq!(marked, [true; 3]);
        let reason = FailReason::CrashLoop;
        assert_eq!(state.try_into(), Ok(BotState::Failed { reason }));
        assert_eq!(sticky.try_into(), Ok(StickyState::Failed(reason)));
        assert_eq!(alert.try_into(), Ok(BotNotification::Failed { reason }));
    }

    /// Whoever doesn't know the field `kicked` must still read the message: a
    /// server or an agent of an older release then has a bot that stays
    /// stopped (ADR-0082).
    #[test]
    fn an_older_peer_reads_a_kicked_bedrock_bot_as_what_stands_beside_it() {
        use fleet_core::bot::{BotNotification, BotState, StickyState};
        let reason = FailReason::Kicked;
        let mut state = wire::BotState::try_from(BotState::Failed { reason }).unwrap();
        let mut sticky = wire::StickyState::from(StickyState::Failed(reason));
        let mut alert = wire::BotNotification::from(BotNotification::Failed { reason });
        let marks = [&mut state.kicked, &mut sticky.kicked, &mut alert.kicked];

        // An older peer's decoder skips the field.
        let marked = marks.map(std::mem::take);

        assert_eq!(marked, [true; 3]);
        let reason = FailReason::CrashLoop;
        assert_eq!(state.try_into(), Ok(BotState::Failed { reason }));
        assert_eq!(sticky.try_into(), Ok(StickyState::Failed(reason)));
        assert_eq!(alert.try_into(), Ok(BotNotification::Failed { reason }));
    }

    /// Whoever doesn't know the field `server_bans_translators` must still read
    /// the message, and never a kick: the bot wasn't there (ADR-0082).
    #[test]
    fn an_older_peer_reads_a_refused_server_as_what_stands_beside_it() {
        use fleet_core::bot::{BotNotification, BotState, StickyState};
        let reason = FailReason::Permanent {
            kind: PermanentKind::ServerBansTranslators,
        };
        let mut disconnect = wire::DisconnectReason::from(DisconnectReason::ServerBansTranslators);
        let mut state = wire::BotState::try_from(BotState::Failed { reason }).unwrap();
        let mut sticky = wire::StickyState::from(StickyState::Failed(reason));
        let mut alert = wire::BotNotification::from(BotNotification::Failed { reason });
        let marks = [
            &mut disconnect.server_bans_translators,
            &mut state.server_bans_translators,
            &mut sticky.server_bans_translators,
            &mut alert.server_bans_translators,
        ];

        // An older peer's decoder skips the field.
        let marked = marks.map(std::mem::take);

        assert_eq!(marked, [true; 4]);
        let failure = ConnectFailure::Other;
        assert_eq!(
            disconnect.try_into(),
            Ok(DisconnectReason::ConnectFailed { failure })
        );
        let reason = FailReason::CrashLoop;
        assert_eq!(state.try_into(), Ok(BotState::Failed { reason }));
        assert_eq!(sticky.try_into(), Ok(StickyState::Failed(reason)));
        assert_eq!(alert.try_into(), Ok(BotNotification::Failed { reason }));
    }

    /// The same for the field `translator_unavailable`.
    #[test]
    fn an_older_peer_reads_a_missing_translator_as_another_network_error() {
        let ended = |failure| DisconnectReason::ConnectFailed { failure };
        let mut disconnect =
            wire::DisconnectReason::from(ended(ConnectFailure::TranslatorUnavailable));

        // An older peer's decoder skips the field.
        let marked = std::mem::take(&mut disconnect.translator_unavailable);

        assert!(marked);
        assert_eq!(disconnect.try_into(), Ok(ended(ConnectFailure::Other)));
    }

    #[test]
    fn every_disconnect_reason_round_trips() {
        let reasons = [
            DisconnectReason::ConnectionClosed,
            DisconnectReason::AuthRejected,
            DisconnectReason::SessionCrashed,
            DisconnectReason::WatchdogTimeout,
            DisconnectReason::LivenessTimeout,
            DisconnectReason::RespawnFailed,
            DisconnectReason::KickUnread,
            DisconnectReason::ServerBansTranslators,
            DisconnectReason::Transferred(Transfer::new(None)),
            DisconnectReason::Transferred(Transfer::read("2001:db8::1", "19132")),
        ]
        .into_iter()
        .chain(
            [
                ConnectFailure::Refused,
                ConnectFailure::TimedOut,
                ConnectFailure::Unresolvable,
                ConnectFailure::HostUnavailable,
                ConnectFailure::Other,
                ConnectFailure::Blocked,
                ConnectFailure::TranslatorUnavailable,
            ]
            .map(|failure| DisconnectReason::ConnectFailed { failure }),
        )
        .chain(
            [
                AccountRestriction::Banned,
                AccountRestriction::MultiplayerDisabled,
            ]
            .map(|restriction| DisconnectReason::AccountRestricted { restriction }),
        )
        .chain(
            [
                SessionServerFailure::Unreachable,
                SessionServerFailure::RateLimited,
                SessionServerFailure::TimedOut,
                SessionServerFailure::Unexpected,
            ]
            .map(|failure| DisconnectReason::SessionServerFailed { failure }),
        );
        for reason in reasons {
            assert_eq!(
                infallible::<_, wire::DisconnectReason>(reason.clone()),
                Ok(reason)
            );
        }
    }

    /// Each kind of account crosses as a wire case of its own: an account
    /// that came back as another kind would be another player's.
    #[test]
    fn every_kind_of_account_crosses_as_its_own_wire_case_and_back() {
        use fleet_core::bot::{BotAccount, BotSpec};
        use wire::bot_account::Account;
        let id = || uuid::Uuid::parse_str(REQUEST).unwrap().as_bytes().to_vec();
        for (account, expected) in [
            (
                BotAccount::Offline("AfkBot1".parse().unwrap()),
                Account::OfflineUsername("AfkBot1".to_owned()),
            ),
            (
                BotAccount::Online(REQUEST.parse().unwrap()),
                Account::OnlineAccountId(id()),
            ),
            (
                BotAccount::Bedrock(REQUEST.parse().unwrap()),
                Account::BedrockAccountId(id()),
            ),
        ] {
            let spec = BotSpec {
                id: BOT.parse().unwrap(),
                account,
                server: "mc.example.com".parse().unwrap(),
                mode: fleet_core::mode::ModeDefinition::afk(),
                desired: fleet_core::bot::DesiredRunState::Running,
                conflict_texts: fleet_core::disconnect::ConflictTexts::default(),
                chat_rate: fleet_core::chat::ChatRate::default(),
                chat_formats: fleet_core::chat::ChatFormats::default(),
            };

            let written = wire::BotSpec::from(spec.clone());

            assert_eq!(written.account.unwrap().account, Some(expected));
            assert_eq!(infallible::<_, wire::BotSpec>(spec.clone()), Ok(spec));
        }
    }

    #[test]
    fn every_chat_kind_round_trips() {
        let mut chats = vec![IncomingChat::system("hello")];
        chats.extend(
            [
                PlayerChatKind::Chat,
                PlayerChatKind::Emote,
                PlayerChatKind::Whisper,
                PlayerChatKind::Announcement,
            ]
            .map(|kind| IncomingChat::player(kind, "AfkBot2", None, "hello")),
        );
        for chat in chats {
            assert_eq!(infallible::<_, wire::IncomingChat>(chat.clone()), Ok(chat));
        }
    }

    #[test]
    fn every_reject_reason_crosses_as_its_own_wire_value() {
        for reason in REJECT_REASONS {
            let expected = match reason {
                RejectReason::IncompatibleProtocol => wire::RejectReason::IncompatibleProtocol,
                RejectReason::AgentDisabled => wire::RejectReason::AgentDisabled,
                RejectReason::NameMismatch => wire::RejectReason::NameMismatch,
                RejectReason::InvalidHello => wire::RejectReason::InvalidHello,
                RejectReason::AlreadyConnected => wire::RejectReason::AlreadyConnected,
                RejectReason::CertificateRevoked => wire::RejectReason::CertificateRevoked,
                RejectReason::CertificateExpired => wire::RejectReason::CertificateExpired,
            };

            let written = wire::ServerMessage::try_from(ServerMessage::Reject(reason)).unwrap();

            assert_eq!(
                written.msg,
                Some(wire::server_message::Msg::Reject(wire::Reject {
                    reason: expected.into()
                })),
                "{reason:?}"
            );
        }
    }

    #[test]
    fn every_lifecycle_command_crosses_as_its_own_wire_value_and_back() {
        for command in Lifecycle::ALL {
            let expected = match command {
                Lifecycle::Restart => wire::Lifecycle::Restart,
                Lifecycle::Reset => wire::Lifecycle::Reset,
                Lifecycle::Resume => wire::Lifecycle::Resume,
            };
            let message = ServerMessage::Lifecycle(LifecycleCommand {
                bot_id: BOT.parse().unwrap(),
                command,
            });

            let written = wire::ServerMessage::try_from(message.clone()).unwrap();
            let back = over_the_wire::<_, wire::ServerMessage>(message.clone()).unwrap();

            assert_eq!(
                written.msg,
                Some(wire::server_message::Msg::Lifecycle(
                    wire::LifecycleCommand {
                        bot_id: uuid::Uuid::parse_str(BOT).unwrap().as_bytes().to_vec(),
                        command: expected.into(),
                    }
                )),
                "{command:?}"
            );
            assert!(same_server_message(&back, &message), "{command:?}");
        }
    }

    #[test]
    fn every_reject_reason_and_run_state_round_trips() {
        for reason in REJECT_REASONS {
            let message = ServerMessage::Reject(reason);
            let back = over_the_wire::<_, wire::ServerMessage>(message.clone()).unwrap();
            assert!(same_server_message(&back, &message));
        }
        for desired in [
            fleet_core::bot::DesiredRunState::Running,
            fleet_core::bot::DesiredRunState::Stopped,
        ] {
            let spec = fleet_core::bot::BotSpec {
                id: BOT.parse().unwrap(),
                account: fleet_core::bot::BotAccount::Offline("AfkBot1".parse().unwrap()),
                server: "localhost:25565".parse().unwrap(),
                mode: fleet_core::mode::ModeDefinition::afk(),
                desired,
                conflict_texts: fleet_core::disconnect::ConflictTexts::default(),
                chat_rate: fleet_core::chat::ChatRate::default(),
                chat_formats: fleet_core::chat::ChatFormats::default(),
            };
            assert_eq!(infallible::<_, wire::BotSpec>(spec.clone()), Ok(spec));
        }
        let welcome = ServerMessage::Welcome(fleet_proto::control::Welcome {
            heartbeat_interval: Duration::from_secs(10),
            agent_id: AGENT.parse().unwrap(),
        });
        let back = over_the_wire::<_, wire::ServerMessage>(welcome.clone()).unwrap();
        assert!(same_server_message(&back, &welcome));
    }
}

/// The core-to-wire conversions that can't fail, sent over the wire.
fn infallible<T, W>(value: T) -> Result<T, fleet_proto::ConvertError>
where
    W: prost::Message + Default + From<T>,
    T: TryFrom<W, Error = fleet_proto::ConvertError>,
{
    let bytes = W::from(value).encode_to_vec();
    T::try_from(W::decode(bytes.as_slice()).unwrap())
}

proptest! {
    #[test]
    fn a_bot_spec_round_trips(spec in bot_spec()) {
        prop_assert_eq!(infallible::<BotSpec, wire::BotSpec>(spec.clone()), Ok(spec));
    }

    #[test]
    fn a_mode_round_trips(mode in mode()) {
        prop_assert_eq!(infallible::<ModeDefinition, wire::ModeDefinition>(mode.clone()), Ok(mode));
    }

    #[test]
    fn a_bot_state_round_trips(state in bot_state()) {
        prop_assert_eq!(over_the_wire::<BotState, wire::BotState>(state), Ok(state));
    }

    #[test]
    fn a_sticky_state_round_trips(sticky in sticky_state()) {
        prop_assert_eq!(infallible::<StickyState, wire::StickyState>(sticky), Ok(sticky));
    }

    #[test]
    fn an_alert_round_trips(notification in bot_notification()) {
        prop_assert_eq!(
            infallible::<BotNotification, wire::BotNotification>(notification),
            Ok(notification)
        );
    }

    #[test]
    fn a_disconnect_reason_round_trips(reason in disconnect_reason()) {
        prop_assert_eq!(
            infallible::<DisconnectReason, wire::DisconnectReason>(reason.clone()),
            Ok(reason)
        );
    }

    #[test]
    fn received_chat_round_trips(chat in incoming_chat()) {
        prop_assert_eq!(infallible::<IncomingChat, wire::IncomingChat>(chat.clone()), Ok(chat));
    }

    #[test]
    fn a_snapshot_round_trips(snapshot in snapshot()) {
        prop_assert_eq!(
            over_the_wire::<BotSnapshot, wire::BotSnapshot>(snapshot.clone()),
            Ok(snapshot)
        );
    }

    #[test]
    fn every_agent_message_round_trips(message in agent_message()) {
        prop_assert_eq!(
            over_the_wire::<AgentMessage, wire::AgentMessage>(message.clone()),
            Ok(message)
        );
    }

    #[test]
    fn every_server_message_round_trips(message in server_message()) {
        let back = over_the_wire::<ServerMessage, wire::ServerMessage>(message.clone()).unwrap();
        prop_assert!(same_server_message(&back, &message), "{back:?} != {message:?}");
    }

    #[test]
    fn a_time_finer_than_a_millisecond_arrives_truncated(
        millis in 0..4_000_000_000_000_i64,
        nanos in 0..1_000_000_u32,
        bot_id in bot_id(),
    ) {
        let at = DateTime::<Utc>::from_timestamp_millis(millis).unwrap()
            + chrono::TimeDelta::nanoseconds(i64::from(nanos));
        let event = AgentMessage::Event(BotEvent { bot_id, at, kind: BotEventKind::Died });
        let back = over_the_wire::<AgentMessage, wire::AgentMessage>(event).unwrap();
        let AgentMessage::Event(back) = back else {
            return Err(TestCaseError::fail("not an event"));
        };
        prop_assert_eq!(back.at, DateTime::<Utc>::from_timestamp_millis(millis).unwrap());
    }
}
