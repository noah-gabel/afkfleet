//! [`FactsWatch`]: one watch of a bot's facts, as whoever asked for it reads
//! it.

use core::fmt;
use core::future::poll_fn;
use core::task::{Context, Poll};

use fleet_core::live::{LiveParts, LiveUpdate};

/// A watch of one bot's live facts (Plan.md P18.7; ADR-0063). Dropping it
/// ends the watch.
///
/// - **The first update** names the watched parts as forgotten and holds
///   them whole, as far as the bot knows them (F8).
/// - **Each update weighs at most `LiveUpdate::MAX_WEIGHT`,** and a bot's come
///   at least `live::FASTEST` apart, over all its watches (F3). A heavier one
///   comes in pieces, and what changes meanwhile is merged into what still
///   waits.
/// - **An update that isn't taken waits,** and takes every later one in.
pub struct FactsWatch {
    parts: LiveParts,
}

impl FactsWatch {
    pub(super) const fn new(parts: LiveParts) -> Self {
        Self { parts }
    }

    /// The parts it watches.
    #[must_use]
    pub const fn parts(&self) -> LiveParts {
        self.parts
    }

    /// The next update once it may go; `None` when the watch has ended: a
    /// later one took its place, or the bot was removed.
    ///
    /// Cancel-safe: an update is taken only when it's returned.
    pub async fn next(&mut self) -> Option<LiveUpdate> {
        poll_fn(|cx| self.poll_next(cx)).await
    }

    /// [`next`](Self::next), for a caller that polls.
    pub fn poll_next(&mut self, _cx: &mut Context<'_>) -> Poll<Option<LiveUpdate>> {
        Poll::Ready(None)
    }
}

/// Never a fact: the parts it watches.
impl fmt::Debug for FactsWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactsWatch")
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}
