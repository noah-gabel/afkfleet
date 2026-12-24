//! What the agents' live streams tell whoever keeps the bots' live facts
//! (Plan.md P18.7; ADR-0063, F8): that a bot's stream changed, and what a bot
//! said of itself.
//!
//! `app::live_facts` implements it, and the gRPC port's registry calls it, so
//! the registry knows no watch and the app no stream. Neither call waits.
//! **The registry calls it with none of its own locks held:** the keeper asks
//! the registry back ([`LiveAgents::facts_sources`], then
//! [`LiveAgents::watch_facts`]) while it holds its own.
//!
//! [`LiveAgents::facts_sources`]: super::live_agents::LiveAgents::facts_sources
//! [`LiveAgents::watch_facts`]: super::live_agents::LiveAgents::watch_facts

use core::fmt;

use fleet_core::id::BotId;
use fleet_core::live::LiveUpdate;

use super::live_agents::FactsSource;

/// Keeps the watched bots' live facts; see the [module docs](self).
pub trait FactsKeeper: Send + Sync + fmt::Debug {
    /// These bots may have another source of facts now, or none: one was
    /// assigned anew or let go, or the stream that held them ended. A hint
    /// without facts: the keeper reads where each comes from now, so one
    /// too many, or two in another order, change nothing.
    fn moved(&self, bots: &[BotId]);

    /// `source` said `update` of `bot`, which it held assigned then. The
    /// keeper drops what it didn't ask that source for.
    fn told(&self, source: FactsSource, bot: BotId, update: LiveUpdate);
}
