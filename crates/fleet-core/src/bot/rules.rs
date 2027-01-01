//! [`BotRules`]: the per-bot rules that [`transition`](super::transition)
//! applies.

use core::time::Duration;

use crate::account::Edition;
use crate::disconnect::{
    ConflictTexts, ConnectFailure, DisconnectClass, DisconnectReason, PermanentKind,
};
use crate::resilience::RetryPolicy;

/// The rules [`transition`](super::transition) applies to one bot (ADR-0013).
///
/// The retry policy comes from the runtime's config and is the same for every
/// bot of one edition; the edition and the conflict texts come from the bot's
/// [`BotSpec`](super::BotSpec).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotRules {
    edition: Edition,
    retry: RetryPolicy,
    conflict_texts: ConflictTexts,
}

impl BotRules {
    /// The shortest wait before a Bedrock bot connects again (ADR-0082). Its
    /// server may still hold the session that was lost, and would take the
    /// bot's next login for somebody else's: the bot would pause, as if a human
    /// played on its account.
    ///
    /// **Two cases are open.** The wait is one between two attempts of one
    /// run, so nothing waits yet when the agent itself died and starts again,
    /// nor when a person stops the bot in its wait and starts it. The bot then
    /// connects at once, and may pause as above. fleet-agent's part of P18.57
    /// closes both, before any release carries a Bedrock bot.
    pub const BEDROCK_WAIT: Duration = Duration::from_secs(45);

    /// The rules of a bot of this `edition`. A Java bot backs off as `retry`
    /// says, a Bedrock bot never shorter than
    /// [`BEDROCK_WAIT`](Self::BEDROCK_WAIT).
    #[must_use]
    pub fn new(edition: Edition, retry: RetryPolicy, conflict_texts: ConflictTexts) -> Self {
        let retry = match edition {
            Edition::Java => retry,
            Edition::Bedrock => retry.at_least(Self::BEDROCK_WAIT),
        };
        Self {
            edition,
            retry,
            conflict_texts,
        }
    }

    /// Which of Minecraft's two games the bot plays.
    #[must_use]
    pub const fn edition(&self) -> Edition {
        self.edition
    }

    /// How long to back off, and when an online session counts as stable.
    #[must_use]
    pub const fn retry(&self) -> &RetryPolicy {
        &self.retry
    }

    /// Kick texts that count as a duplicate login.
    #[must_use]
    pub const fn conflict_texts(&self) -> &ConflictTexts {
        &self.conflict_texts
    }

    /// What `reason` means for the bot.
    ///
    /// A Java bot's rules are [`ConflictTexts::classify`]'s, unchanged. For a
    /// Bedrock bot (ADR-0082; the user's decisions in ADR-0067, part F):
    /// - what stops or pauses a Java bot, and a session that hung, mean the
    ///   same;
    /// - any other kick stops it at the first, one that couldn't be read too:
    ///   the server said no, and asking again isn't the bot's to decide;
    /// - a server that sent it to another address stops it as well, and nothing
    ///   follows the address;
    /// - a server that's known to ban such accounts stops it before it joins;
    /// - only a server that shuts down gets it back ([`Restarts`]);
    /// - what nobody at the server decided is retried as ever: a lost
    ///   connection, and a login that never got as far as the server. An
    ///   attempt that ended on the bot's own machine is no try at a server
    ///   that's restarting.
    ///
    /// [`Restarts`]: super::Restarts
    #[must_use]
    pub fn classify(&self, reason: &DisconnectReason) -> DisconnectClass {
        let class = self.conflict_texts.classify(reason);
        match self.edition {
            Edition::Java => class,
            Edition::Bedrock => bedrock_class(reason, class),
        }
    }

    /// Takes on the conflict texts of the bot's new spec. Nothing else of the
    /// rules can change while the bot exists.
    pub fn set_conflict_texts(&mut self, conflict_texts: &ConflictTexts) {
        self.conflict_texts.clone_from(conflict_texts);
    }
}

/// What `reason` means for a Bedrock bot, when it's `class` to a Java one.
fn bedrock_class(reason: &DisconnectReason, class: DisconnectClass) -> DisconnectClass {
    // Every reason is named here, so a new one has to be placed.
    match reason {
        DisconnectReason::Kicked(kick) => match class {
            DisconnectClass::Permanent { .. } | DisconnectClass::Conflict { .. } => class,
            _ if kick.is_a_shutdown() => DisconnectClass::Restarting,
            _ => DisconnectClass::Kicked,
        },
        DisconnectReason::KickUnread | DisconnectReason::Transferred(_) => DisconnectClass::Kicked,
        DisconnectReason::ServerBansTranslators => DisconnectClass::Permanent {
            kind: PermanentKind::ServerBansTranslators,
        },
        DisconnectReason::ConnectFailed {
            failure: ConnectFailure::TranslatorUnavailable | ConnectFailure::HostUnavailable,
        } => DisconnectClass::ServerNotAsked,
        DisconnectReason::ConnectionClosed
        | DisconnectReason::ConnectFailed {
            failure:
                ConnectFailure::Refused
                | ConnectFailure::TimedOut
                | ConnectFailure::Unresolvable
                | ConnectFailure::Other
                | ConnectFailure::Blocked,
        }
        | DisconnectReason::AuthRejected
        | DisconnectReason::AccountRestricted { .. }
        | DisconnectReason::SessionServerFailed { .. }
        | DisconnectReason::SessionCrashed
        | DisconnectReason::WatchdogTimeout
        | DisconnectReason::LivenessTimeout
        | DisconnectReason::RespawnFailed => class,
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::disconnect::{AccountRestriction, ConflictKind, SessionServerFailure, Transfer};

    const fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn policy(base: u64, max: u64) -> RetryPolicy {
        RetryPolicy::try_new(secs(base), secs(max), secs(300)).unwrap()
    }

    fn rules(edition: Edition, retry: RetryPolicy) -> BotRules {
        BotRules::new(edition, retry, ConflictTexts::default())
    }

    /// The numbers the maintainer's servers were planned with.
    #[test]
    fn a_bedrock_bot_waits_at_least_45_seconds() {
        assert_eq!(BotRules::BEDROCK_WAIT, secs(45));
    }

    #[rstest]
    #[case::the_defaults(policy(5, 300), policy(45, 300))]
    #[case::a_short_maximum_grows_with_it(policy(5, 10), policy(45, 90))]
    #[case::a_longer_wait_stays(policy(60, 300), policy(60, 300))]
    fn only_a_bedrock_bots_waits_grow(#[case] config: RetryPolicy, #[case] bedrock: RetryPolicy) {
        assert_eq!(rules(Edition::Java, config).retry(), &config);
        assert_eq!(rules(Edition::Bedrock, config).retry(), &bedrock);
    }

    #[test]
    fn the_conflict_texts_follow_the_bots_spec_and_nothing_else_changes() {
        let texts = ConflictTexts::try_new(&["Somebody else is here"]).unwrap();
        let mut rules = rules(Edition::Bedrock, policy(5, 300));

        rules.set_conflict_texts(&texts);

        assert_eq!(
            rules,
            BotRules::new(Edition::Bedrock, policy(5, 300), texts.clone())
        );
        assert_eq!(rules.conflict_texts(), &texts);
        assert_eq!(rules.edition(), Edition::Bedrock);
    }

    /// A text this bot's owner listed as somebody else's login.
    const LISTED: &str = "Somebody else is here";

    fn kick(key: &str) -> DisconnectReason {
        DisconnectReason::kicked(Some(key), "bye")
    }

    const fn permanent(kind: PermanentKind) -> DisconnectClass {
        DisconnectClass::Permanent { kind }
    }

    const DUPLICATE_LOGIN: DisconnectClass = DisconnectClass::Conflict {
        kind: ConflictKind::DuplicateLogin,
    };

    /// What each reason means to a bot of either edition. The first column is
    /// what it has always meant.
    #[rstest]
    #[case::banned(
        kick("multiplayer.disconnect.banned"),
        permanent(PermanentKind::Banned),
        permanent(PermanentKind::Banned)
    )]
    #[case::not_whitelisted(
        kick("multiplayer.disconnect.not_whitelisted"),
        permanent(PermanentKind::NotWhitelisted),
        permanent(PermanentKind::NotWhitelisted)
    )]
    #[case::wrong_version(
        kick("multiplayer.disconnect.incompatible"),
        permanent(PermanentKind::WrongVersion),
        permanent(PermanentKind::WrongVersion)
    )]
    #[case::duplicate_login(
        kick("multiplayer.disconnect.duplicate_login"),
        DUPLICATE_LOGIN,
        DUPLICATE_LOGIN
    )]
    #[case::a_listed_text(
        DisconnectReason::kicked(None, LISTED),
        DUPLICATE_LOGIN,
        DUPLICATE_LOGIN
    )]
    #[case::server_shutdown(
        kick("multiplayer.disconnect.server_shutdown"),
        DisconnectClass::Transient,
        DisconnectClass::Restarting
    )]
    #[case::not_authenticated(
        kick("multiplayer.disconnect.unverified_username"),
        DisconnectClass::AuthInvalid,
        DisconnectClass::Kicked
    )]
    #[case::server_full(
        kick("multiplayer.disconnect.server_full"),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::idling(
        kick("multiplayer.disconnect.idling"),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::kicked_by_an_operator(
        kick("multiplayer.disconnect.kicked"),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::an_unknown_key(
        kick("multiplayer.disconnect.something_new"),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::a_plain_text(
        DisconnectReason::kicked(None, "Server closed"),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::no_text(
        DisconnectReason::kicked(None, ""),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::kick_unread(
        DisconnectReason::KickUnread,
        DisconnectClass::KickUnread,
        DisconnectClass::Kicked
    )]
    #[case::transferred(
        DisconnectReason::Transferred(Transfer::read("mc.example.com", "19132")),
        DisconnectClass::Transient,
        DisconnectClass::Kicked
    )]
    #[case::auth_rejected(
        DisconnectReason::AuthRejected,
        DisconnectClass::AuthInvalid,
        DisconnectClass::AuthInvalid
    )]
    #[case::account_banned(
        DisconnectReason::AccountRestricted { restriction: AccountRestriction::Banned },
        permanent(PermanentKind::AccountBanned),
        permanent(PermanentKind::AccountBanned)
    )]
    #[case::session_server_failed(
        DisconnectReason::SessionServerFailed { failure: SessionServerFailure::Unreachable },
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::connection_closed(
        DisconnectReason::ConnectionClosed,
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::refused(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Refused },
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::blocked(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::Blocked },
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::translator_unavailable(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::TranslatorUnavailable },
        DisconnectClass::Transient,
        DisconnectClass::ServerNotAsked
    )]
    #[case::host_unavailable(
        DisconnectReason::ConnectFailed { failure: ConnectFailure::HostUnavailable },
        DisconnectClass::Transient,
        DisconnectClass::ServerNotAsked
    )]
    #[case::server_bans_translators(
        DisconnectReason::ServerBansTranslators,
        DisconnectClass::Transient,
        permanent(PermanentKind::ServerBansTranslators)
    )]
    #[case::session_crashed(
        DisconnectReason::SessionCrashed,
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::liveness_timeout(
        DisconnectReason::LivenessTimeout,
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::respawn_failed(
        DisconnectReason::RespawnFailed,
        DisconnectClass::Transient,
        DisconnectClass::Transient
    )]
    #[case::watchdog_timeout(
        DisconnectReason::WatchdogTimeout,
        DisconnectClass::Hung,
        DisconnectClass::Hung
    )]
    fn a_reason_means_to_each_edition(
        #[case] reason: DisconnectReason,
        #[case] java: DisconnectClass,
        #[case] bedrock: DisconnectClass,
    ) {
        let texts = ConflictTexts::try_new(&[LISTED]).unwrap();
        let rules = |edition| BotRules::new(edition, policy(5, 300), texts.clone());

        assert_eq!(rules(Edition::Java).classify(&reason), java);
        assert_eq!(rules(Edition::Bedrock).classify(&reason), bedrock);
    }

    proptest! {
        /// Whatever a server writes, a Java bot's rules are the ones it always
        /// had, and a Bedrock bot is never sent back by a kick but for a
        /// shutdown.
        #[test]
        fn a_kick_means_what_it_did_to_a_java_bot_and_never_a_retry_to_a_bedrock_one(
            key in proptest::option::of("(multiplayer\\.disconnect\\.)?[a-z_]{0,20}"),
            message in any::<String>(),
        ) {
            let reason = DisconnectReason::kicked(key.as_deref(), &message);

            let java = rules(Edition::Java, policy(5, 300)).classify(&reason);
            let bedrock = rules(Edition::Bedrock, policy(5, 300)).classify(&reason);

            prop_assert_eq!(java, reason.classify());
            prop_assert!(matches!(
                bedrock,
                DisconnectClass::Kicked
                    | DisconnectClass::Restarting
                    | DisconnectClass::Permanent { .. }
                    | DisconnectClass::Conflict { .. }
            ), "{bedrock:?}");
        }

        /// Whatever a config sets, and however often the bot has tried.
        #[test]
        fn no_wait_of_a_bedrock_bot_is_shorter(
            base in 1..=600_u64,
            extra in 0..=600_u64,
            attempt in 1..=u32::MAX,
            seed in any::<u64>(),
        ) {
            let config = policy(base, base * 2 + extra);

            let delay = rules(Edition::Bedrock, config)
                .retry()
                .seeded_delay(NonZeroU32::new(attempt).unwrap(), seed);

            prop_assert!(delay >= secs(45), "{delay:?}");
        }
    }
}
