//! [`FactsWatch`]: one watch of a bot's facts, as whoever asked for it reads
//! it.

use core::fmt;
use core::future::{Future as _, poll_fn};
use core::pin::Pin;
use core::task::{Context, Poll, ready};
use std::sync::Arc;

use fleet_core::live::{FASTEST, LiveParts, LiveUpdate};
use tokio::time::{Instant, Sleep};

use super::{Shared, named};

/// A watch of one bot's live facts (Plan.md P18.7; ADR-0063). Dropping it
/// ends the watch.
///
/// - **The first update is the watch's answer:** the watched parts whole,
///   each slot as an item, as empty or as not known, and a part nothing is
///   known of as forgotten (`LiveFacts::whole`; F8).
/// - **Each update weighs at most `LiveUpdate::MAX_WEIGHT`,** and a bot's come
///   at least `live::FASTEST` apart, over all its watches (F3). A heavier one
///   comes in pieces, and what changes meanwhile is merged into what still
///   waits.
/// - **An update that isn't taken waits,** and takes every later one in.
pub struct FactsWatch {
    shared: Arc<Shared>,
    /// Its number among the bot's watches.
    number: u64,
    parts: LiveParts,
    /// The wait for the bot's next message, while something waits for it.
    pause: Option<Pin<Box<Sleep>>>,
}

impl Drop for FactsWatch {
    fn drop(&mut self) {
        let ended = {
            let mut slot = self.shared.lock();
            if slot.watches == self.number {
                slot.watched.take()
            } else {
                None
            }
        };
        if ended.is_some() {
            self.shared.changed.send_replace(());
        }
    }
}

impl FactsWatch {
    pub(super) const fn new(shared: Arc<Shared>, number: u64, parts: LiveParts) -> Self {
        Self {
            shared,
            number,
            parts,
            pause: None,
        }
    }

    /// The parts it watches.
    #[must_use]
    pub const fn parts(&self) -> LiveParts {
        self.parts
    }

    /// Holds the bot's next message back until `due`, unless it waits longer
    /// already: for whoever sent one of the bot's from a slot before this
    /// one, since F3 counts the bot's messages and not a slot's.
    pub fn rest_until(&mut self, due: Instant) {
        let mut slot = self.shared.lock();
        if slot.told(self.number).is_some() {
            slot.next_message = slot.next_message.max(Some(due));
        }
    }

    /// The next update once it may go; `None` when the watch has ended: a
    /// later one took its place, or the bot was removed.
    ///
    /// Cancel-safe: an update is taken only when it's returned.
    pub async fn next(&mut self) -> Option<LiveUpdate> {
        // Unbounded by design: a bot nothing changes of tells nothing.
        poll_fn(|cx| self.poll_next(cx)).await
    }

    /// [`next`](Self::next), for a caller that polls.
    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<LiveUpdate>> {
        loop {
            let due = {
                let mut slot = self.shared.lock();
                let next_message = slot.next_message;
                let Some(told) = slot.told(self.number) else {
                    return Poll::Ready(None);
                };
                // Registered under the lock every step takes, so no wake is
                // lost.
                if !told.waits(cx.waker()) {
                    self.pause = None;
                    return Poll::Pending;
                }
                let now = Instant::now();
                let Some(due) = next_message.filter(|due| *due > now) else {
                    let piece = told.piece();
                    slot.next_message = Some(now + FASTEST);
                    self.pause = None;
                    return Poll::Ready(Some(piece));
                };
                due
            };
            let pause = self
                .pause
                .get_or_insert_with(|| Box::pin(tokio::time::sleep_until(due)));
            ready!(pause.as_mut().poll(cx));
            self.pause = None;
        }
    }
}

/// Never a fact: the parts it watches.
impl fmt::Debug for FactsWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactsWatch")
            .field("parts", &named(self.parts))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use super::super::FactsSlot;
    use super::*;

    /// The watch's next update, if one comes within a minute: a watch that is
    /// never answered fails its test instead of holding it.
    async fn next_of(watch: &mut FactsWatch) -> Option<LiveUpdate> {
        tokio::time::timeout(Duration::from_mins(1), watch.next())
            .await
            .expect("the watch is answered")
    }

    /// How long until the watch's first update came, after `rests`.
    async fn first_after(rests: impl IntoIterator<Item = Duration>) -> Duration {
        let begun = Instant::now();
        let mut watch = FactsSlot::new().watch(LiveParts::ALL);
        for rest in rests {
            watch.rest_until(begun + rest);
        }
        let first = next_of(&mut watch).await;
        assert_eq!(first, Some(LiveUpdate::forgetting(LiveParts::ALL)));
        begun.elapsed()
    }

    #[tokio::test(start_paused = true)]
    async fn a_watch_told_to_rest_holds_its_update_back_until_the_latest_time_named() {
        let later = Duration::from_millis(170);
        let sooner = Duration::from_millis(90);

        assert_eq!(first_after([]).await, Duration::ZERO);
        assert_eq!(first_after([later]).await, later);
        assert_eq!(first_after([later, sooner]).await, later);
    }

    /// Its slot's watch is another one now: it holds up nothing.
    #[tokio::test(start_paused = true)]
    async fn a_watch_that_was_replaced_holds_nothing_back() {
        let slot = FactsSlot::new();
        let mut before = slot.watch(LiveParts::ALL);
        let mut now = slot.watch(LiveParts::ALL);
        let begun = Instant::now();

        before.rest_until(begun + Duration::from_secs(5));
        let first = next_of(&mut now).await;

        assert_eq!(first, Some(LiveUpdate::forgetting(LiveParts::ALL)));
        assert_eq!(begun.elapsed(), Duration::ZERO);
    }
}
