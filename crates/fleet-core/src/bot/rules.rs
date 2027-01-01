//! [`BotRules`]: the per-bot rules that [`transition`](super::transition)
//! applies.

use core::time::Duration;

use crate::account::Edition;
use crate::disconnect::ConflictTexts;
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
    /// bot's next login for somebody else's: the bot would stop, as if a human
    /// played on its account.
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

    /// Takes on the conflict texts of the bot's new spec. Nothing else of the
    /// rules can change while the bot exists.
    pub fn set_conflict_texts(&mut self, conflict_texts: &ConflictTexts) {
        self.conflict_texts.clone_from(conflict_texts);
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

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

    proptest! {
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
