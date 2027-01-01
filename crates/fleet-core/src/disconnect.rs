//! Why a Minecraft session ended, and what that means for the bot.
//!
//! The adapter reports a [`DisconnectReason`]; [`DisconnectReason::classify`]
//! decides whether the bot retries, stops for good, or pauses because a human
//! logged in (ADR-0008 §5, §6 and §9; ADR-0010). Kick reasons are classified by
//! their translation key, never by their text: the text depends on the server's
//! language and plugins. Which key of a text is the kick's is the adapter's to
//! say, by one rule (ADR-0066): the one at its root, or the only one a proxy's
//! sentence was put around. The session server's answers to a join come from the
//! account's `join()` hook and are split by what they mean for the account
//! (ADR-0011).
//!
//! A proxy or a plugin can report a duplicate login in words of its own. A
//! bot's [`ConflictTexts`] list those texts, and [`ConflictTexts::classify`]
//! applies them on top of [`DisconnectReason::classify`] (ADR-0013).
//!
//! Those two are a Java bot's rules. What a reason means for one bot, of
//! either edition, is [`BotRules::classify`](crate::bot::BotRules::classify)'s
//! to say.
//!
//! A Bedrock server can send a player on to another address. That ends the
//! session too, as a [`Transfer`]: nothing here follows it (ADR-0082).

use core::fmt;
use std::collections::BTreeSet;

use crate::text::{self, LineBreaks};
use crate::value::ServerAddress;

/// A kick's translation key, e.g. `multiplayer.disconnect.banned`.
///
/// Keys are 1–128 characters of `a`–`z`, `0`–`9`, `.`, `_` and `-`. A server
/// can send anything, so a reason with any other key counts as having none.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TranslationKey(String);

impl TranslationKey {
    /// The longest key accepted.
    pub const MAX_LEN: usize = 128;

    /// Returns the key.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Accepts `raw` if it looks like a translation key.
    fn parse(raw: &str) -> Option<Self> {
        let valid = (1..=Self::MAX_LEN).contains(&raw.len())
            && raw.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            });
        valid.then(|| Self(raw.to_owned()))
    }
}

/// A kick sent by the server.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Kick {
    key: Option<TranslationKey>,
    message: String,
}

impl Kick {
    /// The longest kick message kept, in characters.
    pub const MAX_MESSAGE_LEN: usize = 1024;

    /// Returns the translation key, if the reason had a valid one. A plain text
    /// reason (a custom kick message, one from a plugin, or a proxy's own
    /// refusal) has none.
    #[must_use]
    pub const fn key(&self) -> Option<&TranslationKey> {
        self.key.as_ref()
    }

    /// Returns the sanitized kick message, for display only.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Whether the server said it's shutting down.
    pub(crate) fn is_a_shutdown(&self) -> bool {
        self.key
            .as_ref()
            .is_some_and(|key| key.as_str() == "multiplayer.disconnect.server_shutdown")
    }
}

/// A server that sent the bot to another address (ADR-0082).
///
/// The address is the server's word, so it's checked like one a person types,
/// and one that isn't valid counts as not named. It's never dialled: it's kept
/// for the Owner and Admins, who may want to set it themselves. Nobody else
/// reads it, so it's in no `Debug` output, and with that in no log line that
/// prints a reason or a snapshot; whoever shows it asks
/// [`address`](Self::address) for it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Transfer {
    address: Option<ServerAddress>,
}

impl Transfer {
    /// A transfer to `address`, if the server named a valid one.
    #[must_use]
    pub const fn new(address: Option<ServerAddress>) -> Self {
        Self { address }
    }

    /// Reads a transfer from the two texts the server sent: the host, without
    /// brackets when it's an IPv6 address, and the port.
    #[must_use]
    pub fn read(raw_host: &str, raw_port: &str) -> Self {
        let text = if raw_host.contains(':') {
            format!("[{raw_host}]:{raw_port}")
        } else {
            format!("{raw_host}:{raw_port}")
        };
        Self::new(ServerAddress::try_from(text.as_str()).ok())
    }

    /// Where the server sent the bot, if it named a valid address. Only for
    /// the Owner and Admins
    /// ([`Permission::ViewBotTransfer`](crate::authz::Permission::ViewBotTransfer)).
    #[must_use]
    pub const fn address(&self) -> Option<&ServerAddress> {
        self.address.as_ref()
    }
}

/// Says whether there's an address, never which.
impl fmt::Debug for Transfer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transfer")
            .field("has_address", &self.address.is_some())
            .finish()
    }
}

/// Why connecting failed before the bot reached the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectFailure {
    /// The server refused the connection.
    Refused,
    /// Connecting timed out.
    TimedOut,
    /// The host name couldn't be resolved.
    Unresolvable,
    /// No session could be started locally, e.g. because too many host threads
    /// hung (ADR-0008 §5).
    HostUnavailable,
    /// Any other network error.
    Other,
    /// The managed agent's target check refused the resolved address before
    /// dialling it: a never-dialled address, a private one outside
    /// `[control_plane] private_targets`, or a public one while
    /// `[control_plane] public_targets` is false (ADR-0019, S46, S69;
    /// ADR-0020, U50).
    Blocked,
    /// The translator on the bot's machine isn't ready: it gave no answer, or
    /// it's of another version than the agent. The server was never asked.
    /// Only a Bedrock bot joins through one (ADR-0067, ADR-0082).
    TranslatorUnavailable,
}

/// Why the session server refused the account for good (ADR-0011). Retrying
/// can't change it; only the account's owner can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountRestriction {
    /// Mojang banned the account from multiplayer.
    Banned,
    /// The account's settings don't allow multiplayer, e.g. parental controls.
    MultiplayerDisabled,
}

/// Why the session server couldn't confirm a join this time (ADR-0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionServerFailure {
    /// It couldn't be reached, or it said it's unavailable.
    Unreachable,
    /// It turned the join down for now: too many requests.
    RateLimited,
    /// It didn't answer within the adapter's session-join timeout.
    TimedOut,
    /// It answered with something the adapter doesn't know.
    Unexpected,
}

/// Why a Minecraft session ended.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DisconnectReason {
    /// The server kicked the bot.
    Kicked(Kick),
    /// The server kicked the bot, and the adapter couldn't read what it said
    /// (ADR-0062): only that it was a kick is known.
    KickUnread,
    /// The server sent the bot to another address, and the bot left instead
    /// (ADR-0082). Only a Bedrock bot's session ends this way.
    Transferred(Transfer),
    /// The translator knows the server as one that bans the accounts that play
    /// through it, so the bot didn't join (ADR-0082). The server was never
    /// asked, so this is no kick. Only a Bedrock bot's session ends this way.
    ServerBansTranslators,
    /// The connection closed without a reason.
    ConnectionClosed,
    /// Connecting failed.
    ConnectFailed {
        /// What went wrong.
        failure: ConnectFailure,
    },
    /// The session server rejected the bot's Minecraft token. The adapter learns
    /// this from the account's `join()` hook, since azalea raises no event for it
    /// (ADR-0008 §9).
    AuthRejected,
    /// The session server refused the account for a reason that won't heal.
    /// Like [`AuthRejected`](Self::AuthRejected), the adapter learns this from
    /// the account's `join()` hook (ADR-0011).
    AccountRestricted {
        /// Why.
        restriction: AccountRestriction,
    },
    /// The session server couldn't confirm the join this time: an outage, an
    /// HTTP error, rate limiting, an answer the adapter doesn't know, or the
    /// adapter's own timeout. The adapter learns this from the account's
    /// `join()` hook (ADR-0011).
    SessionServerFailed {
        /// What went wrong.
        failure: SessionServerFailure,
    },
    /// The session's ECS runner died, e.g. after a panic (ADR-0008 §5).
    SessionCrashed,
    /// No game tick for the watchdog timeout: the session hung.
    WatchdogTimeout,
    /// No packet from the server for the liveness timeout: the server froze or
    /// the link died. Also a server that kept the bot in no world for the
    /// watchdog timeout, whatever else it sent.
    LivenessTimeout,
    /// The bot died and couldn't be respawned: the runtime's respawn calls
    /// kept failing, so the session ends and the bot respawns when it joins
    /// again (ADR-0013).
    RespawnFailed,
}

/// What a disconnect means for the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisconnectClass {
    /// Worth retrying after a backoff.
    Transient,
    /// Retrying won't help until something changes; the user has to reset the bot.
    Permanent {
        /// Why.
        kind: PermanentKind,
    },
    /// Someone else logged in to the account. The bot must not fight them.
    Conflict {
        /// Why.
        kind: ConflictKind,
    },
    /// The Minecraft session isn't valid.
    AuthInvalid,
    /// The session hung. Worth retrying after a backoff, but not for ever
    /// ([`Hangs`](crate::bot::Hangs)).
    Hung,
    /// A kick that couldn't be read: it may heal, or it may be someone who
    /// logged in to the account. Worth a few retries, each after a long wait
    /// ([`UnreadKicks`](crate::bot::UnreadKicks), ADR-0062).
    KickUnread,
    /// The server put a Bedrock bot off, and only a person starts it again
    /// (ADR-0082). No end of a Java bot's session is one.
    Kicked,
    /// A Bedrock bot's server is shutting down: worth a few tries, each after
    /// a long wait ([`Restarts`](crate::bot::Restarts), ADR-0082). No end of a
    /// Java bot's session is one.
    Restarting,
    /// A Bedrock bot's attempt ended on its own machine, before its server was
    /// asked: worth retrying after a backoff, and no try at a server that's
    /// restarting (ADR-0082). No end of a Java bot's session is one.
    ServerNotAsked,
}

/// Why a disconnect is permanent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermanentKind {
    /// The server banned the account or its IP address.
    Banned,
    /// The account isn't on the whitelist.
    NotWhitelisted,
    /// The server runs a different Minecraft version.
    WrongVersion,
    /// Mojang banned the account from multiplayer, on every server. The
    /// session server said so (ADR-0011).
    AccountBanned,
    /// The account's settings don't allow multiplayer. The session server
    /// said so (ADR-0011).
    MultiplayerDisabled,
    /// The server is known to ban the accounts that play as a Bedrock bot
    /// does, through a translator. The translator said so, and the bot didn't
    /// join (ADR-0082).
    ServerBansTranslators,
}

/// Why a disconnect is a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictKind {
    /// The account logged in from somewhere else: a human is playing.
    DuplicateLogin,
}

impl DisconnectReason {
    /// Builds a kick reason from what the server sent. The key is checked and the
    /// message sanitized, since both come from the server.
    #[must_use]
    pub fn kicked(raw_key: Option<&str>, raw_message: &str) -> Self {
        Self::Kicked(Kick {
            key: raw_key.and_then(TranslationKey::parse),
            message: text::sanitize(raw_message, Kick::MAX_MESSAGE_LEN, LineBreaks::Keep).text,
        })
    }

    /// Classifies the reason (ADR-0008 §6, ADR-0011).
    ///
    /// Kicks are classified by translation key; a kick without a known key
    /// (plain text, or a key this version doesn't know) is transient. A
    /// rejected session is [`DisconnectClass::AuthInvalid`], and an account
    /// the session server restricts is permanent. A kick that couldn't be
    /// read is a class of its own, and so is a session that hung
    /// ([`WatchdogTimeout`](Self::WatchdogTimeout)). Every other reason is
    /// transient, including a session server that couldn't confirm the join,
    /// and a server that went silent ([`LivenessTimeout`](Self::LivenessTimeout)):
    /// that says nothing about the bot's own session.
    ///
    /// These are a Java bot's rules, and a Java session never ends in a
    /// [`Transfer`] or for a translator. What a reason means for a Bedrock bot
    /// is for its [`BotRules`](crate::bot::BotRules) to say (ADR-0082).
    #[must_use]
    pub fn classify(&self) -> DisconnectClass {
        match self {
            Self::Kicked(kick) => kick
                .key
                .as_ref()
                .map_or(DisconnectClass::Transient, |key| classify_key(key.as_str())),
            Self::AuthRejected => DisconnectClass::AuthInvalid,
            Self::AccountRestricted { restriction } => DisconnectClass::Permanent {
                kind: match restriction {
                    AccountRestriction::Banned => PermanentKind::AccountBanned,
                    AccountRestriction::MultiplayerDisabled => PermanentKind::MultiplayerDisabled,
                },
            },
            Self::KickUnread => DisconnectClass::KickUnread,
            Self::WatchdogTimeout => DisconnectClass::Hung,
            Self::ConnectionClosed
            | Self::ConnectFailed { .. }
            | Self::SessionServerFailed { .. }
            | Self::SessionCrashed
            | Self::LivenessTimeout
            | Self::RespawnFailed
            | Self::Transferred(_)
            | Self::ServerBansTranslators => DisconnectClass::Transient,
        }
    }
}

/// Why config entries can't form [`ConflictTexts`].
///
/// `index` is the entry's position in the list, counting from 0. The entry's
/// text is never included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ConflictTextsError {
    /// The list has more than [`ConflictTexts::MAX_ENTRIES`] entries.
    #[error("the list has {count} conflict texts; the limit is {max}", max = ConflictTexts::MAX_ENTRIES)]
    TooMany {
        /// How many entries it has.
        count: usize,
    },
    /// The entry is empty.
    #[error("conflict text {index} is empty")]
    Empty {
        /// The entry's position, from 0.
        index: usize,
    },
    /// The entry contains a character that a kick message never has: `§`, a
    /// control character other than `\n`, a bidirectional control or an
    /// invisible character. Kick messages are sanitized, so the entry could
    /// never match.
    #[error(
        "conflict text {index} contains a character kick messages never have, at position {position}"
    )]
    ForbiddenChar {
        /// The entry's position, from 0.
        index: usize,
        /// The character's position in the entry, counted in characters.
        position: usize,
    },
    /// The entry is longer than [`ConflictTexts::MAX_LEN`] characters.
    #[error("conflict text {index} is {chars} characters long; the limit is {max}", max = ConflictTexts::MAX_LEN)]
    TooLong {
        /// The entry's position, from 0.
        index: usize,
        /// The entry's length in characters.
        chars: usize,
    },
}

/// Kick messages that count as a duplicate login: someone else logged in to
/// the bot's account (Plan.md P4.1; ADR-0010, ADR-0013).
///
/// Vanilla servers send a duplicate login with its translation key, which
/// [`DisconnectReason::classify`] knows, behind a proxy's sentence too
/// (ADR-0066). A network can word one itself instead, so a bot's spec can list
/// those texts. [`ConflictTexts::classify`] then compares a
/// kick's sanitized message against them, exactly and case-sensitively, but
/// only when [`DisconnectReason::classify`] calls the kick transient: a key
/// that means something else always wins.
///
/// The default list is empty, which changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictTexts {
    texts: BTreeSet<String>,
}

impl ConflictTexts {
    /// The most entries a list may have.
    pub const MAX_ENTRIES: usize = 16;

    /// The longest entry, in characters: the longest kick message kept.
    pub const MAX_LEN: usize = Kick::MAX_MESSAGE_LEN;

    /// Builds the list from config entries.
    ///
    /// Entries are compared exactly, so they're taken as written, without
    /// trimming. Duplicates count once.
    ///
    /// # Errors
    /// - [`ConflictTextsError::TooMany`] for more than
    ///   [`ConflictTexts::MAX_ENTRIES`] entries.
    /// - [`ConflictTextsError::Empty`] for an empty entry.
    /// - [`ConflictTextsError::ForbiddenChar`] for an entry with a character
    ///   that sanitizing would strip.
    /// - [`ConflictTextsError::TooLong`] for an entry longer than
    ///   [`ConflictTexts::MAX_LEN`] characters.
    ///
    /// The first invalid entry decides the error.
    pub fn try_new<S: AsRef<str>>(entries: &[S]) -> Result<Self, ConflictTextsError> {
        if entries.len() > Self::MAX_ENTRIES {
            return Err(ConflictTextsError::TooMany {
                count: entries.len(),
            });
        }
        let texts = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| conflict_text(index, entry.as_ref()))
            .collect::<Result<_, _>>()?;
        Ok(Self { texts })
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    /// Returns the texts, in sorted order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.texts.iter().map(String::as_str)
    }

    /// Classifies `reason` like [`DisconnectReason::classify`], except that a
    /// kick it calls transient whose message is on this list is a duplicate
    /// login.
    #[must_use]
    pub fn classify(&self, reason: &DisconnectReason) -> DisconnectClass {
        match (reason.classify(), reason) {
            (DisconnectClass::Transient, DisconnectReason::Kicked(kick))
                if self.texts.contains(kick.message()) =>
            {
                DisconnectClass::Conflict {
                    kind: ConflictKind::DuplicateLogin,
                }
            }
            (class, _) => class,
        }
    }
}

/// Checks one config entry of [`ConflictTexts`] at `index`.
fn conflict_text(index: usize, entry: &str) -> Result<String, ConflictTextsError> {
    if entry.is_empty() {
        return Err(ConflictTextsError::Empty { index });
    }
    if let Some(position) = text::first_stripped(entry, LineBreaks::Keep) {
        return Err(ConflictTextsError::ForbiddenChar { index, position });
    }
    let chars = entry.chars().count();
    if chars > ConflictTexts::MAX_LEN {
        return Err(ConflictTextsError::TooLong { index, chars });
    }
    Ok(entry.to_owned())
}

/// The kick keys of ADR-0008 §6. Every other key is transient.
fn classify_key(key: &str) -> DisconnectClass {
    match key {
        "multiplayer.disconnect.banned"
        | "multiplayer.disconnect.banned.reason"
        | "multiplayer.disconnect.ip_banned"
        | "multiplayer.disconnect.banned_ip.reason" => DisconnectClass::Permanent {
            kind: PermanentKind::Banned,
        },
        "multiplayer.disconnect.not_whitelisted" => DisconnectClass::Permanent {
            kind: PermanentKind::NotWhitelisted,
        },
        "multiplayer.disconnect.incompatible" => DisconnectClass::Permanent {
            kind: PermanentKind::WrongVersion,
        },
        // Sent to the session that was already online: a human logging in kicks
        // the bot, and a bot reconnecting would kick the human.
        "multiplayer.disconnect.duplicate_login" => DisconnectClass::Conflict {
            kind: ConflictKind::DuplicateLogin,
        },
        "multiplayer.disconnect.unverified_username" => DisconnectClass::AuthInvalid,
        // Including slow_login, server_full, server_shutdown, kicked, idling
        // and rejected.
        _ => DisconnectClass::Transient,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    #[test]
    fn only_a_list_without_texts_is_empty() {
        assert!(ConflictTexts::try_new::<&str>(&[]).unwrap().is_empty());
        assert!(
            !ConflictTexts::try_new(&["You logged in from another location"])
                .unwrap()
                .is_empty()
        );
    }

    const BANNED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::Banned,
    };
    const NOT_WHITELISTED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::NotWhitelisted,
    };
    const WRONG_VERSION: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::WrongVersion,
    };
    const DUPLICATE_LOGIN: DisconnectClass = DisconnectClass::Conflict {
        kind: ConflictKind::DuplicateLogin,
    };
    const ACCOUNT_BANNED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::AccountBanned,
    };
    const MULTIPLAYER_DISABLED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::MultiplayerDisabled,
    };

    /// The kick rows of ADR-0008 §6, with the keys and texts the spike saw
    /// (spikes/azalea/FINDINGS.md, P1.3 and P1.8).
    #[rstest]
    #[case::banned(
        "multiplayer.disconnect.banned",
        "You are banned from this server",
        BANNED
    )]
    #[case::banned_with_reason(
        "multiplayer.disconnect.banned.reason",
        "You are banned from this server.\nReason: Banned by an operator.",
        BANNED
    )]
    #[case::ip_banned(
        "multiplayer.disconnect.ip_banned",
        "You have been IP banned from this server",
        BANNED
    )]
    #[case::ip_banned_with_reason(
        "multiplayer.disconnect.banned_ip.reason",
        "Your IP address is banned from this server.\nReason: Banned by an operator.",
        BANNED
    )]
    #[case::not_whitelisted(
        "multiplayer.disconnect.not_whitelisted",
        "You are not white-listed on this server!",
        NOT_WHITELISTED
    )]
    #[case::newer_server(
        "multiplayer.disconnect.incompatible",
        "Incompatible client! Please use 26.3",
        WRONG_VERSION
    )]
    #[case::older_server(
        "multiplayer.disconnect.incompatible",
        "Incompatible client! Please use 1.21.11",
        WRONG_VERSION
    )]
    #[case::duplicate_login(
        "multiplayer.disconnect.duplicate_login",
        "You logged in from another location",
        DUPLICATE_LOGIN
    )]
    #[case::unverified_username(
        "multiplayer.disconnect.unverified_username",
        "Failed to verify username!",
        DisconnectClass::AuthInvalid
    )]
    #[case::slow_login(
        "multiplayer.disconnect.slow_login",
        "Took too long to log in",
        DisconnectClass::Transient
    )]
    #[case::server_full(
        "multiplayer.disconnect.server_full",
        "The server is full!",
        DisconnectClass::Transient
    )]
    #[case::server_shutdown(
        "multiplayer.disconnect.server_shutdown",
        "Server closed",
        DisconnectClass::Transient
    )]
    #[case::kicked(
        "multiplayer.disconnect.kicked",
        "Kicked by an operator",
        DisconnectClass::Transient
    )]
    #[case::idling(
        "multiplayer.disconnect.idling",
        "You have been idle for too long!",
        DisconnectClass::Transient
    )]
    #[case::rejected(
        "multiplayer.disconnect.rejected",
        "Connection rejected by server",
        DisconnectClass::Transient
    )]
    fn classifies_kicks_by_key(
        #[case] key: &str,
        #[case] message: &str,
        #[case] expected: DisconnectClass,
    ) {
        let reason = DisconnectReason::kicked(Some(key), message);

        assert_eq!(reason.classify(), expected);
        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        assert_eq!(kick.key().map(TranslationKey::as_str), Some(key));
        assert_eq!(kick.message(), message);
    }

    #[rstest]
    #[case::connection_closed(DisconnectReason::ConnectionClosed, DisconnectClass::Transient)]
    #[case::refused(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Refused },
        DisconnectClass::Transient
    )]
    #[case::timed_out(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::TimedOut },
        DisconnectClass::Transient
    )]
    #[case::unresolvable(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Unresolvable },
        DisconnectClass::Transient
    )]
    #[case::other_network_error(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Other },
        DisconnectClass::Transient
    )]
    #[case::host_unavailable(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::HostUnavailable },
        DisconnectClass::Transient
    )]
    #[case::blocked(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Blocked },
        DisconnectClass::Transient
    )]
    #[case::translator_unavailable(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::TranslatorUnavailable },
        DisconnectClass::Transient
    )]
    #[case::auth_rejected(DisconnectReason::AuthRejected, DisconnectClass::AuthInvalid)]
    #[case::account_banned(
        DisconnectReason::AccountRestricted { restriction: AccountRestriction::Banned },
        ACCOUNT_BANNED
    )]
    #[case::multiplayer_disabled(
        DisconnectReason::AccountRestricted {
            restriction: AccountRestriction::MultiplayerDisabled,
        },
        MULTIPLAYER_DISABLED
    )]
    #[case::session_server_unreachable(
        DisconnectReason::SessionServerFailed { failure: SessionServerFailure::Unreachable },
        DisconnectClass::Transient
    )]
    #[case::session_server_rate_limited(
        DisconnectReason::SessionServerFailed { failure: SessionServerFailure::RateLimited },
        DisconnectClass::Transient
    )]
    #[case::session_server_timed_out(
        DisconnectReason::SessionServerFailed { failure: SessionServerFailure::TimedOut },
        DisconnectClass::Transient
    )]
    #[case::session_server_unexpected(
        DisconnectReason::SessionServerFailed { failure: SessionServerFailure::Unexpected },
        DisconnectClass::Transient
    )]
    #[case::session_crashed(DisconnectReason::SessionCrashed, DisconnectClass::Transient)]
    #[case::watchdog_timeout(DisconnectReason::WatchdogTimeout, DisconnectClass::Hung)]
    #[case::liveness_timeout(DisconnectReason::LivenessTimeout, DisconnectClass::Transient)]
    #[case::respawn_failed(DisconnectReason::RespawnFailed, DisconnectClass::Transient)]
    #[case::kick_unread(DisconnectReason::KickUnread, DisconnectClass::KickUnread)]
    #[case::transferred(
        DisconnectReason::Transferred(Transfer::new(None)),
        DisconnectClass::Transient
    )]
    #[case::server_bans_translators(
        DisconnectReason::ServerBansTranslators,
        DisconnectClass::Transient
    )]
    fn classifies_other_reasons(
        #[case] reason: DisconnectReason,
        #[case] expected: DisconnectClass,
    ) {
        assert_eq!(reason.classify(), expected);
    }

    #[rstest]
    #[case::plain_text_reason(None)]
    #[case::unknown_key(Some("multiplayer.disconnect.something_new"))]
    #[case::uppercase_key(Some("MULTIPLAYER.DISCONNECT.BANNED"))]
    #[case::key_with_a_space(Some("multiplayer.disconnect.banned "))]
    #[case::empty_key(Some(""))]
    fn kicks_without_a_known_key_are_transient(#[case] key: Option<&str>) {
        let reason = DisconnectReason::kicked(key, "You are banned from this server");
        assert_eq!(reason.classify(), DisconnectClass::Transient);
    }

    #[rstest]
    #[case::uppercase("MULTIPLAYER.DISCONNECT.BANNED")]
    #[case::control_char("multiplayer.disconnect.banned\n")]
    #[case::empty("")]
    #[case::too_long(&"a".repeat(129))]
    fn invalid_keys_are_dropped(#[case] key: &str) {
        let DisconnectReason::Kicked(kick) = DisconnectReason::kicked(Some(key), "bye") else {
            panic!("expected a kick");
        };
        assert_eq!(kick.key(), None);
    }

    #[test]
    fn accepts_a_key_of_128_chars() {
        let key = "a".repeat(128);
        let DisconnectReason::Kicked(kick) = DisconnectReason::kicked(Some(&key), "bye") else {
            panic!("expected a kick");
        };
        assert_eq!(kick.key().map(TranslationKey::as_str), Some(key.as_str()));
    }

    #[test]
    fn kick_messages_are_sanitized_and_capped() {
        let raw = format!("§cBanned\u{202E}\u{200B}\n{}", "x".repeat(2000));
        let DisconnectReason::Kicked(kick) = DisconnectReason::kicked(None, &raw) else {
            panic!("expected a kick");
        };

        assert!(kick.message().starts_with("Banned\nxxx"));
        assert_eq!(kick.message().chars().count(), Kick::MAX_MESSAGE_LEN);
    }

    proptest! {
        #[test]
        fn never_panics(key in proptest::option::of(any::<String>()), message in any::<String>()) {
            let reason = DisconnectReason::kicked(key.as_deref(), &message);
            let _ = reason.classify();
        }
    }

    // Transfers.

    #[rstest]
    #[case::a_name("mc.example.com", "19132", Some("mc.example.com:19132"))]
    #[case::a_name_in_capitals("MC.Example.com", "19133", Some("mc.example.com:19133"))]
    #[case::ipv4("192.0.2.10", "19132", Some("192.0.2.10:19132"))]
    #[case::ipv6("2001:db8::1", "19132", Some("[2001:db8::1]:19132"))]
    #[case::no_host("", "19132", None)]
    #[case::no_port("mc.example.com", "", None)]
    #[case::port_zero("mc.example.com", "0", None)]
    #[case::a_port_too_high("mc.example.com", "65536", None)]
    #[case::a_port_in_the_host("mc.example.com:19133", "19132", None)]
    #[case::a_scheme("https://mc.example.com", "19132", None)]
    #[case::user_info("user@mc.example.com", "19132", None)]
    #[case::a_line_break("mc.example.com\n", "19132", None)]
    #[case::far_too_long(&"a".repeat(100_000), "19132", None)]
    fn a_transfer_keeps_a_valid_address_and_no_other(
        #[case] host: &str,
        #[case] port: &str,
        #[case] expected: Option<&str>,
    ) {
        let transfer = Transfer::read(host, port);

        assert_eq!(
            transfer.address().map(ToString::to_string).as_deref(),
            expected
        );
    }

    /// Only the Owner and Admins may read it, and a log line that prints a
    /// reason or a snapshot doesn't ask who reads it.
    #[test]
    fn a_transfers_address_is_in_no_debug_output() {
        let named = DisconnectReason::Transferred(Transfer::read("mc.example.com", "19133"));
        let unnamed = DisconnectReason::Transferred(Transfer::new(None));

        assert_eq!(
            format!("{named:?}"),
            "Transferred(Transfer { has_address: true })"
        );
        assert_eq!(
            format!("{unnamed:?}"),
            "Transferred(Transfer { has_address: false })"
        );
    }

    proptest! {
        #[test]
        fn reading_a_transfer_never_panics(host in any::<String>(), port in any::<String>()) {
            let _ = Transfer::read(&host, &port);
        }
    }

    // Conflict texts.

    /// A proxy's plain-text duplicate-login kick (a placeholder text).
    const PROXY_TEXT: &str = "You are already connected to this proxy!";

    fn texts(entries: &[&str]) -> ConflictTexts {
        ConflictTexts::try_new(entries).unwrap()
    }

    #[test]
    fn an_empty_list_is_the_default() {
        let list = ConflictTexts::try_new::<&str>(&[]).unwrap();

        assert!(list.is_empty());
        assert_eq!(list, ConflictTexts::default());
    }

    #[test]
    fn keeps_entries_exactly_as_written() {
        let list = texts(&[" Spaced out ", "Line one\nline two", "Ünïcödé 😀"]);

        assert_eq!(
            list.iter().collect::<Vec<_>>(),
            [" Spaced out ", "Line one\nline two", "Ünïcödé 😀"]
        );
    }

    #[test]
    fn duplicates_count_once() {
        let list = texts(&[PROXY_TEXT, PROXY_TEXT]);

        assert_eq!(list.iter().collect::<Vec<_>>(), [PROXY_TEXT]);
    }

    #[test]
    fn accepts_the_most_entries_and_the_longest_entry() {
        let entries: Vec<String> = (0..ConflictTexts::MAX_ENTRIES)
            .map(|i| format!("{i}{}", "x".repeat(ConflictTexts::MAX_LEN - 2)))
            .collect();

        let list = ConflictTexts::try_new(&entries).unwrap();

        assert_eq!(list.iter().count(), ConflictTexts::MAX_ENTRIES);
    }

    #[test]
    fn rejects_too_many_entries() {
        let entries = vec!["text"; ConflictTexts::MAX_ENTRIES + 1];

        assert_eq!(
            ConflictTexts::try_new(&entries),
            Err(ConflictTextsError::TooMany { count: 17 })
        );
    }

    #[rstest]
    #[case::empty("", ConflictTextsError::Empty { index: 1 })]
    #[case::section_sign("§cKicked", ConflictTextsError::ForbiddenChar { index: 1, position: 0 })]
    #[case::control_char("Kicked\t!", ConflictTextsError::ForbiddenChar { index: 1, position: 6 })]
    #[case::carriage_return("Line\r\nbreak", ConflictTextsError::ForbiddenChar { index: 1, position: 4 })]
    #[case::bidi_control("Kick\u{202E}ed", ConflictTextsError::ForbiddenChar { index: 1, position: 4 })]
    #[case::invisible("Kick\u{200B}ed", ConflictTextsError::ForbiddenChar { index: 1, position: 4 })]
    #[case::too_long(
        &"x".repeat(1025),
        ConflictTextsError::TooLong { index: 1, chars: 1025 }
    )]
    #[case::too_long_in_chars(
        &"😀".repeat(1025),
        ConflictTextsError::TooLong { index: 1, chars: 1025 }
    )]
    fn rejects_an_invalid_entry_by_its_index(
        #[case] entry: &str,
        #[case] expected: ConflictTextsError,
    ) {
        assert_eq!(ConflictTexts::try_new(&["fine", entry]), Err(expected));
    }

    #[test]
    fn the_first_invalid_entry_decides_the_error() {
        assert_eq!(
            ConflictTexts::try_new(&["ok", "§bad", ""]),
            Err(ConflictTextsError::ForbiddenChar {
                index: 1,
                position: 0
            })
        );
    }

    #[test]
    fn errors_never_include_the_entry() {
        let error = ConflictTexts::try_new(&["§secret text"]).unwrap_err();

        assert!(!error.to_string().contains("secret"), "{error}");
        assert!(!format!("{error:?}").contains("secret"), "{error:?}");
    }

    #[rstest]
    #[case::too_many(
        ConflictTextsError::TooMany { count: 17 },
        "the list has 17 conflict texts; the limit is 16"
    )]
    #[case::empty(ConflictTextsError::Empty { index: 2 }, "conflict text 2 is empty")]
    #[case::forbidden_char(
        ConflictTextsError::ForbiddenChar { index: 0, position: 3 },
        "conflict text 0 contains a character kick messages never have, at position 3"
    )]
    #[case::too_long(
        ConflictTextsError::TooLong { index: 1, chars: 1025 },
        "conflict text 1 is 1025 characters long; the limit is 1024"
    )]
    fn errors_have_fixed_messages(#[case] error: ConflictTextsError, #[case] message: &str) {
        assert_eq!(error.to_string(), message);
    }

    #[rstest]
    #[case::plain_text(None)]
    #[case::unknown_key(Some("proxy.disconnect.already_connected"))]
    #[case::invalid_key(Some("Not A Key"))]
    #[case::known_transient_key(Some("multiplayer.disconnect.kicked"))]
    fn a_listed_transient_kick_is_a_duplicate_login(#[case] key: Option<&str>) {
        let reason = DisconnectReason::kicked(key, PROXY_TEXT);

        assert_eq!(texts(&[PROXY_TEXT]).classify(&reason), DUPLICATE_LOGIN);
    }

    #[test]
    fn the_sanitized_message_is_compared() {
        let reason = DisconnectReason::kicked(None, &format!("§c{PROXY_TEXT}\u{200B}"));

        assert_eq!(texts(&[PROXY_TEXT]).classify(&reason), DUPLICATE_LOGIN);
    }

    #[rstest]
    #[case::different_case("you are already connected to this proxy!")]
    #[case::prefix("You are already connected")]
    #[case::longer("You are already connected to this proxy! Try again.")]
    #[case::trailing_space("You are already connected to this proxy! ")]
    fn only_an_exact_match_counts(#[case] message: &str) {
        let reason = DisconnectReason::kicked(None, message);

        assert_eq!(
            texts(&[PROXY_TEXT]).classify(&reason),
            DisconnectClass::Transient
        );
    }

    #[rstest]
    #[case::banned("multiplayer.disconnect.banned", BANNED)]
    #[case::not_whitelisted("multiplayer.disconnect.not_whitelisted", NOT_WHITELISTED)]
    #[case::wrong_version("multiplayer.disconnect.incompatible", WRONG_VERSION)]
    #[case::unverified_username(
        "multiplayer.disconnect.unverified_username",
        DisconnectClass::AuthInvalid
    )]
    #[case::duplicate_login("multiplayer.disconnect.duplicate_login", DUPLICATE_LOGIN)]
    fn a_key_that_isnt_transient_wins_over_the_list(
        #[case] key: &str,
        #[case] expected: DisconnectClass,
    ) {
        let reason = DisconnectReason::kicked(Some(key), PROXY_TEXT);

        assert_eq!(texts(&[PROXY_TEXT]).classify(&reason), expected);
    }

    #[rstest]
    #[case::connection_closed(DisconnectReason::ConnectionClosed)]
    #[case::auth_rejected(DisconnectReason::AuthRejected)]
    #[case::session_crashed(DisconnectReason::SessionCrashed)]
    #[case::liveness_timeout(DisconnectReason::LivenessTimeout)]
    #[case::respawn_failed(DisconnectReason::RespawnFailed)]
    #[case::kick_unread(DisconnectReason::KickUnread)]
    fn reasons_other_than_kicks_are_never_compared(#[case] reason: DisconnectReason) {
        assert_eq!(texts(&[PROXY_TEXT]).classify(&reason), reason.classify());
    }

    proptest! {
        #[test]
        fn an_empty_list_classifies_like_classify(
            key in proptest::option::of(any::<String>()),
            message in any::<String>(),
        ) {
            let reason = DisconnectReason::kicked(key.as_deref(), &message);
            prop_assert_eq!(ConflictTexts::default().classify(&reason), reason.classify());
        }

        #[test]
        fn a_list_only_turns_transient_kicks_into_conflicts(
            key in proptest::option::of(any::<String>()),
            message in any::<String>(),
            listed in any::<bool>(),
        ) {
            let reason = DisconnectReason::kicked(key.as_deref(), &message);
            let DisconnectReason::Kicked(kick) = &reason else {
                panic!("expected a kick");
            };
            let entries: Vec<&str> = if listed && !kick.message().is_empty() {
                vec![kick.message()]
            } else {
                vec![PROXY_TEXT]
            };
            let list = ConflictTexts::try_new(&entries).unwrap();

            let class = list.classify(&reason);

            let expected = match reason.classify() {
                DisconnectClass::Transient if entries.contains(&kick.message()) => DUPLICATE_LOGIN,
                other => other,
            };
            prop_assert_eq!(class, expected);
        }
    }
}
