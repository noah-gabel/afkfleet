//! What the live view asks the agents' live streams, and what they tell it
//! (Plan.md P18.9; ADR-0081).
//!
//! `grpc::registry` implements [`ViewAgents`] and `app::live_view`
//! [`ViewKeeper`], so the registry knows no viewer and the app no stream. No
//! call waits. **The registry calls the keeper with none of its own locks
//! held:** the keeper asks the registry back while it holds its own.

use core::fmt;
use std::collections::HashMap;

use fleet_core::id::{AgentId, BotId};
use fleet_proto::control::{ViewAsk, ViewPart, ViewStatus, ViewSupport};

use super::live_agents::WatchRefused;

/// Where a bot's view comes from: the live stream that holds it assigned, and
/// which of the bot's placements there it is. What another stream sends, or the
/// same one from before the bot was let go and given back, has another source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSource {
    /// The stream's agent.
    pub agent: AgentId,
    /// The stream's generation.
    pub generation: u64,
    /// The number of this placement, never given twice.
    pub placement: u64,
    /// What the stream's hello said of the live view.
    pub support: ViewSupport,
}

impl ViewSource {
    /// Whether `other` is a bot of the same stream.
    #[must_use]
    pub fn shares_its_stream(&self, other: &Self) -> bool {
        (self.agent, self.generation) == (other.agent, other.generation)
    }
}

/// What the live view asks of the agents' live streams.
pub trait ViewAgents: Send + Sync + fmt::Debug {
    /// Where the view of each of `bots` comes from now, for those a live stream
    /// holds assigned.
    fn view_sources(&self, bots: &[BotId]) -> HashMap<BotId, ViewSource>;

    /// Tells the stream `source` names that `bot`'s view is watched, with the
    /// newest `ask` for a picture, or without one that nobody watches it any
    /// more.
    ///
    /// # Errors
    /// [`WatchRefused`], and the stream goes on: `NotConnected` when it ended,
    /// `NotHeld` when it doesn't hold the bot in this placement any more,
    /// `AgentTooOld` when its hello named no level of the view, and `Busy`
    /// while half its queue waits.
    fn watch_view(
        &self,
        source: &ViewSource,
        bot: BotId,
        ask: Option<ViewAsk>,
    ) -> Result<(), WatchRefused>;
}

/// Keeps the watched bots' views; see the [module docs](self).
pub trait ViewKeeper: Send + Sync + fmt::Debug {
    /// These bots' views may have another source now, or none. A hint: the
    /// keeper reads where each comes from, so one too many changes nothing.
    fn moved(&self, bots: &[BotId]);

    /// `source`, which held the part's bot assigned then, sent `part`. The
    /// keeper drops what it didn't ask that source for.
    fn part(&self, source: ViewSource, part: ViewPart);

    /// The same for `status`.
    fn status(&self, source: ViewSource, status: ViewStatus);
}
