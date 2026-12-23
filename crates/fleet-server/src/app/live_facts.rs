//! The bots' live facts on the server (Plan.md P18.7; ADR-0063): a stub
//! that compiles and answers wrongly, for the tests to fail against.

use core::time::Duration;
use std::sync::Arc;

use fleet_core::id::{BotId, SessionId};
use fleet_core::live::{LiveParts, LiveUpdate};
use fleet_core::system::Clock;
use tokio::time::Instant;

use super::auth::SocketSession;
use crate::ports::live_agents::{FactsSource, LiveAgents};
use crate::ports::live_facts::FactsKeeper;

/// How long a watch lasts without being sent again.
pub const LEASE: Duration = Duration::from_secs(30);
/// The most leases one user holds at once.
pub const LEASES_PER_USER: usize = 10;
/// How many messages about one bot may come at once.
pub const TOLD_BURST: u32 = 16;
/// How long after a watch an inventory may still be told in pieces.
pub const RETELLING: Duration = Duration::from_secs(10);
/// The shortest gap between a watch and the same one sent again.
pub const ASK_AGAIN: Duration = Duration::from_secs(5);

/// Why a watch was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WatchError {
    /// Too many of the user's sessions watch.
    #[error("the user's sessions that watch are too many")]
    TooManyWatches {
        /// When the first of them ends.
        retry_after: Duration,
    },
}

/// One bot of a watch's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchedFacts {
    /// The bot.
    pub bot: BotId,
    /// Whether its agent is from before live facts.
    pub agent_too_old: bool,
    /// What's known now.
    pub facts: LiveUpdate,
}

/// The watches and the facts kept.
#[derive(Debug, Clone)]
pub struct LiveFactsService {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    clock: Arc<dyn Clock>,
}

impl FactsKeeper for Inner {
    fn moved(&self, _bots: &[BotId]) {}

    fn told(&self, _source: FactsSource, _bot: BotId, _update: LiveUpdate) {}
}

impl LiveFactsService {
    /// No watches yet.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>, _agents: Arc<dyn LiveAgents>) -> Self {
        Self {
            inner: Arc::new(Inner { clock }),
        }
    }

    /// Whom the registry tells.
    #[must_use]
    pub fn keeper(&self) -> Arc<dyn FactsKeeper> {
        Arc::clone(&self.inner) as Arc<dyn FactsKeeper>
    }

    /// Makes `bots` what `session` watches.
    ///
    /// # Errors
    /// Never yet.
    pub fn watch(
        &self,
        _session: SocketSession,
        bots: &[(BotId, LiveParts)],
    ) -> Result<Vec<WatchedFacts>, WatchError> {
        let _now = self.inner.clock.now();
        Ok(bots
            .iter()
            .map(|(bot, parts)| WatchedFacts {
                bot: *bot,
                agent_too_old: false,
                facts: LiveUpdate::forgetting(*parts),
            })
            .collect())
    }

    /// Looks everything over.
    pub const fn sweep(&self) {}

    /// What one more socket is owed.
    #[must_use]
    pub const fn feed(&self, session: SessionId, _gap: Duration) -> FactsFeed {
        FactsFeed { _session: session }
    }
}

/// What one socket is owed of its session's watch.
#[derive(Debug)]
pub struct FactsFeed {
    _session: SessionId,
}

impl FactsFeed {
    /// When the next frame may be taken.
    #[must_use]
    pub const fn due(&self, now: Instant) -> Option<Instant> {
        Some(now)
    }

    /// Takes the next frame due.
    pub const fn take(&mut self, _now: Instant) -> Option<(BotId, LiveUpdate)> {
        None
    }

    /// The viewer may no longer see `bot`.
    pub const fn unseen(&mut self, _bot: BotId) {}

    /// Waits until something new is owed.
    pub async fn woken(&self) {
        core::future::ready(()).await;
    }
}
