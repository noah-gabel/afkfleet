//! A bot's spec, state, sticky state, alert and snapshot.

use core::num::NonZeroU32;

use fleet_core::bot::{
    BotAccount, BotNotification, BotSnapshot, BotSpec, BotState, DesiredRunState, FailReason,
    Hangs, PauseReason, Restarts, StickyState, UnreadKicks,
};
use fleet_core::chat::{ChatFormats, ChatRate, ChatRateError};
use fleet_core::disconnect::{ConflictKind, ConflictTexts, PermanentKind};
use fleet_core::value::{McUsername, ServerAddress};

use super::{enum_from_wire, id_from_wire, id_to_wire, required, time_from_wire, time_to_wire};
use crate::generated as wire;
use crate::{ConvertError, Problem};

impl From<BotSpec> for wire::BotSpec {
    fn from(spec: BotSpec) -> Self {
        Self {
            id: id_to_wire(spec.id),
            account: Some(wire::BotAccount {
                account: Some(match spec.account {
                    BotAccount::Offline(username) => {
                        wire::bot_account::Account::OfflineUsername(username.into())
                    }
                    BotAccount::Online(account) => {
                        wire::bot_account::Account::OnlineAccountId(id_to_wire(account))
                    }
                    BotAccount::Bedrock(account) => {
                        wire::bot_account::Account::BedrockAccountId(id_to_wire(account))
                    }
                }),
            }),
            server: spec.server.to_string(),
            mode: Some(spec.mode.into()),
            desired: match spec.desired {
                DesiredRunState::Running => wire::DesiredRunState::Running,
                DesiredRunState::Stopped => wire::DesiredRunState::Stopped,
            }
            .into(),
            conflict_texts: spec.conflict_texts.iter().map(str::to_owned).collect(),
            chat_rate: Some(wire::ChatRate {
                interval_secs: spec.chat_rate.interval_secs(),
                burst: spec.chat_rate.burst().get(),
            }),
            chat_formats: spec.chat_formats.iter().map(str::to_owned).collect(),
        }
    }
}

impl TryFrom<wire::BotSpec> for BotSpec {
    type Error = ConvertError;

    fn try_from(spec: wire::BotSpec) -> Result<Self, ConvertError> {
        let id = id_from_wire("BotSpec.id", &spec.id)?;
        let account = match required(
            "BotAccount.account",
            required("BotSpec.account", spec.account)?.account,
        )? {
            wire::bot_account::Account::OfflineUsername(name) => BotAccount::Offline(
                McUsername::try_from(name.as_str())
                    .map_err(|e| ConvertError::new("BotAccount.offline_username", e.into()))?,
            ),
            wire::bot_account::Account::OnlineAccountId(account) => {
                BotAccount::Online(id_from_wire("BotAccount.online_account_id", &account)?)
            }
            wire::bot_account::Account::BedrockAccountId(account) => {
                BotAccount::Bedrock(id_from_wire("BotAccount.bedrock_account_id", &account)?)
            }
        };
        let server = server_from_wire(&spec.server)?;
        let mode = required("BotSpec.mode", spec.mode)?.try_into()?;
        let desired = match enum_from_wire("BotSpec.desired", spec.desired)? {
            wire::DesiredRunState::Running => DesiredRunState::Running,
            wire::DesiredRunState::Stopped => DesiredRunState::Stopped,
            wire::DesiredRunState::Unspecified => {
                return Err(ConvertError::new("BotSpec.desired", Problem::Missing));
            }
        };
        // A set's order and duplicates are how it's written down, not what it
        // holds, so they're accepted.
        let conflict_texts = ConflictTexts::try_new(&spec.conflict_texts)
            .map_err(|e| ConvertError::new("BotSpec.conflict_texts", e.into()))?;
        Ok(Self {
            id,
            account,
            server,
            mode,
            desired,
            conflict_texts,
            chat_rate: chat_rate_from_wire(required("BotSpec.chat_rate", spec.chat_rate)?)?,
            // A list as the server keeps it: each format as written, in
            // order, checked by fleet-core again.
            chat_formats: ChatFormats::try_new(&spec.chat_formats)
                .map_err(|e| ConvertError::new("BotSpec.chat_formats", e.into()))?,
        })
    }
}

/// Reads a chat rate (ADR-0020, S3): refused outside its ranges, never
/// clamped. A 0 is missing, as for every number that counts from 1.
fn chat_rate_from_wire(rate: wire::ChatRate) -> Result<ChatRate, ConvertError> {
    ChatRate::try_new(rate.interval_secs, rate.burst).map_err(|error| match error {
        ChatRateError::Interval { secs: 0 } => {
            ConvertError::new("ChatRate.interval_secs", Problem::Missing)
        }
        ChatRateError::Interval { .. } => {
            ConvertError::new("ChatRate.interval_secs", Problem::OutOfRange)
        }
        ChatRateError::Burst { burst: 0 } => ConvertError::new("ChatRate.burst", Problem::Missing),
        ChatRateError::Burst { .. } => ConvertError::new("ChatRate.burst", Problem::OutOfRange),
    })
}

/// Reads a server address, which must arrive exactly as the type writes it:
/// lowercase, without anything the constructor would change.
fn server_from_wire(text: &str) -> Result<ServerAddress, ConvertError> {
    const FIELD: &str = "BotSpec.server";
    let server = ServerAddress::try_from(text).map_err(|e| ConvertError::new(FIELD, e.into()))?;
    if server.to_string() == text {
        Ok(server)
    } else {
        Err(ConvertError::new(FIELD, Problem::NotExact))
    }
}

/// Reads an attempt, which counts from 1.
fn attempt_from_wire(field: &'static str, attempt: u32) -> Result<NonZeroU32, ConvertError> {
    NonZeroU32::new(attempt).ok_or(ConvertError::new(field, Problem::Missing))
}

const fn pause_to_wire(reason: PauseReason) -> wire::PauseReason {
    match reason {
        PauseReason::Conflict {
            kind: ConflictKind::DuplicateLogin,
        } => wire::PauseReason::DuplicateLogin,
    }
}

fn pause_from_wire(field: &'static str, number: i32) -> Result<PauseReason, ConvertError> {
    match enum_from_wire(field, number)? {
        wire::PauseReason::DuplicateLogin => Ok(PauseReason::Conflict {
            kind: ConflictKind::DuplicateLogin,
        }),
        wire::PauseReason::Unspecified => Err(ConvertError::new(field, Problem::Missing)),
    }
}

const fn fail_to_wire(reason: FailReason) -> wire::FailReason {
    match reason {
        FailReason::Permanent { kind } => match kind {
            PermanentKind::Banned => wire::FailReason::Banned,
            PermanentKind::NotWhitelisted => wire::FailReason::NotWhitelisted,
            PermanentKind::WrongVersion => wire::FailReason::WrongVersion,
            PermanentKind::AccountBanned => wire::FailReason::AccountBanned,
            PermanentKind::MultiplayerDisabled => wire::FailReason::MultiplayerDisabled,
            // One of the newer reasons, as below.
            PermanentKind::ServerBansTranslators => wire::FailReason::CrashLoop,
        },
        FailReason::Auth => wire::FailReason::Auth,
        FailReason::SessionDenied => wire::FailReason::SessionDenied,
        // What an older peer reads the newer reasons as: a bot that stays
        // stopped until its Reset. The message's own field beside it says
        // which it is (ADR-0062).
        FailReason::CrashLoop
        | FailReason::KickUnread
        | FailReason::ConnectionHung
        | FailReason::Kicked => wire::FailReason::CrashLoop,
    }
}

/// Reads the fields beside a `reason`, if the message has one, that say which
/// newer reason its crash loop stands in for: each field by its name, with
/// whether it's set and what it says. One is only ever set with the crash
/// loop, and never two at once.
fn newer_from_wire(
    fields: [(&'static str, bool, FailReason); 4],
    mut reason: Option<&mut FailReason>,
) -> Result<(), ConvertError> {
    for (field, set, newer) in fields {
        if !set {
            continue;
        }
        match reason.as_deref_mut() {
            Some(reason @ FailReason::CrashLoop) => *reason = newer,
            _ => return Err(ConvertError::new(field, Problem::Unknown)),
        }
    }
    Ok(())
}

/// Why a Bedrock bot fails when its translator refuses the server.
const SERVER_BANS_TRANSLATORS: FailReason = FailReason::Permanent {
    kind: PermanentKind::ServerBansTranslators,
};

fn fail_from_wire(field: &'static str, number: i32) -> Result<FailReason, ConvertError> {
    let permanent = |kind| Ok(FailReason::Permanent { kind });
    match enum_from_wire(field, number)? {
        wire::FailReason::Banned => permanent(PermanentKind::Banned),
        wire::FailReason::NotWhitelisted => permanent(PermanentKind::NotWhitelisted),
        wire::FailReason::WrongVersion => permanent(PermanentKind::WrongVersion),
        wire::FailReason::AccountBanned => permanent(PermanentKind::AccountBanned),
        wire::FailReason::MultiplayerDisabled => permanent(PermanentKind::MultiplayerDisabled),
        wire::FailReason::Auth => Ok(FailReason::Auth),
        wire::FailReason::SessionDenied => Ok(FailReason::SessionDenied),
        wire::FailReason::CrashLoop => Ok(FailReason::CrashLoop),
        wire::FailReason::Unspecified => Err(ConvertError::new(field, Problem::Missing)),
    }
}

impl TryFrom<BotState> for wire::BotState {
    type Error = ConvertError;

    fn try_from(state: BotState) -> Result<Self, ConvertError> {
        use wire::bot_state::{self, State};
        let failed = |reason| state == BotState::Failed { reason };
        let kick_unread = failed(FailReason::KickUnread);
        let connection_hung = failed(FailReason::ConnectionHung);
        let kicked = failed(FailReason::Kicked);
        let server_bans_translators = failed(SERVER_BANS_TRANSLATORS);
        let state = match state {
            BotState::Stopped => State::Stopped(wire::Unit {}),
            BotState::AwaitingSession { attempt, fresh, .. } => {
                State::AwaitingSession(bot_state::AwaitingSession {
                    attempt: attempt.get(),
                    fresh,
                })
            }
            BotState::Connecting {
                attempt,
                auth_retried,
                ..
            } => State::Connecting(bot_state::Connecting {
                attempt: attempt.get(),
                auth_retried,
            }),
            BotState::Online { since, attempt, .. } => State::Online(bot_state::Online {
                since_unix_ms: Some(time_to_wire("BotState.Online.since_unix_ms", since)?),
                attempt: attempt.get(),
            }),
            BotState::Backoff { attempt, fresh, .. } => State::Backoff(bot_state::Backoff {
                attempt: attempt.get(),
                fresh,
            }),
            BotState::Paused { reason } => State::Paused(pause_to_wire(reason).into()),
            BotState::Failed { reason } => State::Failed(fail_to_wire(reason).into()),
            BotState::Stopping { restart } => State::Stopping(bot_state::Stopping { restart }),
        };
        Ok(Self {
            state: Some(state),
            kick_unread,
            connection_hung,
            kicked,
            server_bans_translators,
        })
    }
}

impl TryFrom<wire::BotState> for BotState {
    type Error = ConvertError;

    /// How many kicks in a row couldn't be read isn't on the wire, so a state
    /// that counts them says none.
    fn try_from(state: wire::BotState) -> Result<Self, ConvertError> {
        use wire::bot_state::State;
        let newer = [
            (
                "BotState.kick_unread",
                state.kick_unread,
                FailReason::KickUnread,
            ),
            (
                "BotState.connection_hung",
                state.connection_hung,
                FailReason::ConnectionHung,
            ),
            ("BotState.kicked", state.kicked, FailReason::Kicked),
            (
                "BotState.server_bans_translators",
                state.server_bans_translators,
                SERVER_BANS_TRANSLATORS,
            ),
        ];
        let mut state = match required("BotState.state", state.state)? {
            State::Stopped(wire::Unit {}) => Self::Stopped,
            State::AwaitingSession(awaiting) => Self::AwaitingSession {
                attempt: attempt_from_wire("BotState.AwaitingSession.attempt", awaiting.attempt)?,
                fresh: awaiting.fresh,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            },
            State::Connecting(connecting) => Self::Connecting {
                attempt: attempt_from_wire("BotState.Connecting.attempt", connecting.attempt)?,
                auth_retried: connecting.auth_retried,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            },
            State::Online(online) => Self::Online {
                since: time_from_wire("BotState.Online.since_unix_ms", online.since_unix_ms)?,
                attempt: attempt_from_wire("BotState.Online.attempt", online.attempt)?,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            },
            State::Backoff(backoff) => Self::Backoff {
                attempt: attempt_from_wire("BotState.Backoff.attempt", backoff.attempt)?,
                fresh: backoff.fresh,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            },
            State::Paused(reason) => Self::Paused {
                reason: pause_from_wire("BotState.paused", reason)?,
            },
            State::Failed(reason) => Self::Failed {
                reason: fail_from_wire("BotState.failed", reason)?,
            },
            State::Stopping(stopping) => Self::Stopping {
                restart: stopping.restart,
            },
        };
        let reason = match &mut state {
            Self::Failed { reason } => Some(reason),
            _ => None,
        };
        newer_from_wire(newer, reason)?;
        Ok(state)
    }
}

impl From<StickyState> for wire::StickyState {
    fn from(sticky: StickyState) -> Self {
        use wire::sticky_state::State;
        Self {
            kick_unread: sticky == StickyState::Failed(FailReason::KickUnread),
            connection_hung: sticky == StickyState::Failed(FailReason::ConnectionHung),
            kicked: sticky == StickyState::Failed(FailReason::Kicked),
            server_bans_translators: sticky == StickyState::Failed(SERVER_BANS_TRANSLATORS),
            state: Some(match sticky {
                StickyState::Paused(reason) => State::Paused(pause_to_wire(reason).into()),
                StickyState::Failed(reason) => State::Failed(fail_to_wire(reason).into()),
            }),
        }
    }
}

impl TryFrom<wire::StickyState> for StickyState {
    type Error = ConvertError;

    fn try_from(sticky: wire::StickyState) -> Result<Self, ConvertError> {
        use wire::sticky_state::State;
        let newer = [
            (
                "StickyState.kick_unread",
                sticky.kick_unread,
                FailReason::KickUnread,
            ),
            (
                "StickyState.connection_hung",
                sticky.connection_hung,
                FailReason::ConnectionHung,
            ),
            ("StickyState.kicked", sticky.kicked, FailReason::Kicked),
            (
                "StickyState.server_bans_translators",
                sticky.server_bans_translators,
                SERVER_BANS_TRANSLATORS,
            ),
        ];
        let mut sticky = match required("StickyState.state", sticky.state)? {
            State::Paused(reason) => Self::Paused(pause_from_wire("StickyState.paused", reason)?),
            State::Failed(reason) => Self::Failed(fail_from_wire("StickyState.failed", reason)?),
        };
        let reason = match &mut sticky {
            Self::Failed(reason) => Some(reason),
            Self::Paused(_) => None,
        };
        newer_from_wire(newer, reason)?;
        Ok(sticky)
    }
}

impl From<BotNotification> for wire::BotNotification {
    fn from(notification: BotNotification) -> Self {
        use wire::bot_notification::Notification;
        let failed = |reason| notification == BotNotification::Failed { reason };
        Self {
            kick_unread: failed(FailReason::KickUnread),
            connection_hung: failed(FailReason::ConnectionHung),
            kicked: failed(FailReason::Kicked),
            server_bans_translators: failed(SERVER_BANS_TRANSLATORS),
            notification: Some(match notification {
                BotNotification::Paused { reason } => {
                    Notification::Paused(pause_to_wire(reason).into())
                }
                BotNotification::Failed { reason } => {
                    Notification::Failed(fail_to_wire(reason).into())
                }
            }),
        }
    }
}

impl TryFrom<wire::BotNotification> for BotNotification {
    type Error = ConvertError;

    fn try_from(notification: wire::BotNotification) -> Result<Self, ConvertError> {
        use wire::bot_notification::Notification;
        let newer = [
            (
                "BotNotification.kick_unread",
                notification.kick_unread,
                FailReason::KickUnread,
            ),
            (
                "BotNotification.connection_hung",
                notification.connection_hung,
                FailReason::ConnectionHung,
            ),
            (
                "BotNotification.kicked",
                notification.kicked,
                FailReason::Kicked,
            ),
            (
                "BotNotification.server_bans_translators",
                notification.server_bans_translators,
                SERVER_BANS_TRANSLATORS,
            ),
        ];
        let mut notification =
            match required("BotNotification.notification", notification.notification)? {
                Notification::Paused(reason) => Self::Paused {
                    reason: pause_from_wire("BotNotification.paused", reason)?,
                },
                Notification::Failed(reason) => Self::Failed {
                    reason: fail_from_wire("BotNotification.failed", reason)?,
                },
            };
        let reason = match &mut notification {
            Self::Failed { reason } => Some(reason),
            Self::Paused { .. } => None,
        };
        newer_from_wire(newer, reason)?;
        Ok(notification)
    }
}

impl TryFrom<BotSnapshot> for wire::BotSnapshot {
    type Error = ConvertError;

    fn try_from(snapshot: BotSnapshot) -> Result<Self, ConvertError> {
        Ok(Self {
            bot_id: id_to_wire(snapshot.bot_id),
            state: Some(snapshot.state.try_into()?),
            since_unix_ms: Some(time_to_wire("BotSnapshot.since_unix_ms", snapshot.since)?),
            last_disconnect: snapshot.last_disconnect.map(Into::into),
        })
    }
}

impl TryFrom<wire::BotSnapshot> for BotSnapshot {
    type Error = ConvertError;

    fn try_from(snapshot: wire::BotSnapshot) -> Result<Self, ConvertError> {
        Ok(Self {
            bot_id: id_from_wire("BotSnapshot.bot_id", &snapshot.bot_id)?,
            state: required("BotSnapshot.state", snapshot.state)?.try_into()?,
            since: time_from_wire("BotSnapshot.since_unix_ms", snapshot.since_unix_ms)?,
            last_disconnect: snapshot
                .last_disconnect
                .map(TryInto::try_into)
                .transpose()?,
        })
    }
}
