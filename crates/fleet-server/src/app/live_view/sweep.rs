//! [`LiveViewSweep`]: what the live views owe to time alone.

use core::time::Duration;

use tokio_util::sync::CancellationToken;

use super::LiveViewService;

/// How often the live views are looked over.
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(1);

/// Looks the live views over every [`SWEEP_INTERVAL`]
/// ([`LiveViewService::sweep`]). Each open view judges its own session and its
/// person's rights, so this reads nothing and can't be held up. `serve` owns
/// its one task.
#[derive(Debug)]
pub struct LiveViewSweep {
    views: LiveViewService,
}

impl LiveViewSweep {
    /// The sweep of `views`.
    #[must_use]
    pub const fn new(views: LiveViewService) -> Self {
        Self { views }
    }

    /// Runs until `stop` is cancelled.
    pub async fn run(self, stop: CancellationToken) {
        let mut ticks = tokio::time::interval(SWEEP_INTERVAL);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                // Cancel-safe: waiting for the token loses nothing.
                () = stop.cancelled() => return,
                // Cancel-safe, as tokio documents `Interval::tick`.
                _ = ticks.tick() => self.views.sweep(),
            }
        }
    }
}
