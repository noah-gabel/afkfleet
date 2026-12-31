//! What a bot asks of the agent that runs it, and what an agent offers
//! (ADR-0036, D13; ADR-0071): one rule for the placement, for the server's
//! last look before it sends an agent something, and for what a waiting bot
//! says.
//!
//! An agent ends its stream at a message it can't read, so what it lacks
//! must be known before anything of the bot goes there: the script API level
//! of its mode, and for a bot of a Bedrock account the translator its agent
//! has beside it. An agent says both in its hello, on every stream anew.

use crate::account::Edition;
use crate::script::ScriptApiLevel;

/// What a bot, or a message about some, asks of the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Needs {
    /// The script API level its mode needs: `None` for a step mode, which
    /// every agent runs.
    pub script_api: Option<ScriptApiLevel>,
    /// Whether it plays a Bedrock account, which only an agent with a
    /// translator can read and run.
    pub translator: bool,
}

impl Needs {
    /// What a bot of an account of this `edition` needs, whose mode needs
    /// `script_api`.
    #[must_use]
    pub const fn of(edition: Edition, script_api: Option<ScriptApiLevel>) -> Self {
        Self {
            script_api,
            translator: matches!(edition, Edition::Bedrock),
        }
    }

    /// What this and `other` need together.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            script_api: self.script_api.max(other.script_api),
            translator: self.translator || other.translator,
        }
    }

    /// Whether an agent that `runs` that much has everything this needs.
    ///
    /// # Errors
    /// The first thing it lacks, [`Missing::Translator`] before
    /// [`Missing::ScriptApi`]: an update alone gives an agent the second,
    /// not the first.
    pub fn fits(self, runs: Runs) -> Result<(), Missing> {
        if self.translator && !runs.translator {
            return Err(Missing::Translator);
        }
        if self
            .script_api
            .is_some_and(|level| !level.runs_on(runs.script_api))
        {
            return Err(Missing::ScriptApi);
        }
        Ok(())
    }
}

/// What an agent offers, as the hello of its stream says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Runs {
    /// The script API level it runs: 0 for an agent from before scripts,
    /// which runs none.
    pub script_api: u32,
    /// Whether it has a translator, and so runs bots of Bedrock accounts.
    pub translator: bool,
}

/// What an agent lacks for a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Missing {
    /// The translator a Bedrock account's bot needs.
    Translator,
    /// The script API level its mode needs.
    ScriptApi,
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    const V1: Option<ScriptApiLevel> = Some(ScriptApiLevel::V1);
    const V2: Option<ScriptApiLevel> = Some(ScriptApiLevel::V2);

    const fn agent(script_api: u32, translator: bool) -> Runs {
        Runs {
            script_api,
            translator,
        }
    }

    #[rstest]
    #[case::java_step_mode_anywhere(Edition::Java, None, agent(0, false), Ok(()))]
    #[case::java_script_at_its_level(Edition::Java, V1, agent(1, false), Ok(()))]
    #[case::java_script_below_its_level(Edition::Java, V1, agent(0, true), Err(Missing::ScriptApi))]
    #[case::bedrock_beside_a_translator(Edition::Bedrock, None, agent(0, true), Ok(()))]
    #[case::bedrock_without_one(Edition::Bedrock, None, agent(9, false), Err(Missing::Translator))]
    #[case::bedrock_script_with_both(Edition::Bedrock, V2, agent(2, true), Ok(()))]
    #[case::bedrock_script_on_an_older_agent_with_one(
        Edition::Bedrock,
        V2,
        agent(1, true),
        Err(Missing::ScriptApi)
    )]
    #[case::bedrock_script_with_neither(
        Edition::Bedrock,
        V2,
        agent(1, false),
        Err(Missing::Translator)
    )]
    fn an_agent_fits_a_bot_when_it_has_all_it_needs(
        #[case] edition: Edition,
        #[case] script_api: Option<ScriptApiLevel>,
        #[case] runs: Runs,
        #[case] fits: Result<(), Missing>,
    ) {
        assert_eq!(Needs::of(edition, script_api).fits(runs), fits);
    }

    #[test]
    fn nothing_is_what_a_java_accounts_step_mode_needs() {
        assert_eq!(Needs::default(), Needs::of(Edition::Java, None));
    }

    fn needs() -> impl Strategy<Value = Needs> {
        let level = proptest::option::of(proptest::sample::select(vec![
            ScriptApiLevel::V1,
            ScriptApiLevel::V2,
            ScriptApiLevel::V3,
        ]));
        (level, any::<bool>()).prop_map(|(script_api, translator)| Needs {
            script_api,
            translator,
        })
    }

    proptest! {
        #[test]
        fn an_agent_fits_two_together_exactly_when_it_fits_each(
            one in needs(),
            other in needs(),
            script_api in 0_u32..5,
            translator in any::<bool>(),
        ) {
            let runs = Runs { script_api, translator };

            prop_assert_eq!(
                one.and(other).fits(runs).is_ok(),
                one.fits(runs).is_ok() && other.fits(runs).is_ok()
            );
            prop_assert_eq!(one.and(other), other.and(one));
        }
    }
}
