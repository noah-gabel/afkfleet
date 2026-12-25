//! The outbox's lane for bots' live facts (Plan.md P18.7; ADR-0063, F3,
//! F8): the watches the server asked for on this stream, and whose turn it
//! is.
//!
//! - **It holds watches, never facts.** What waits for a bot is the one
//!   update its [`FactsWatch`] merges into, at most one bot's facts, whatever
//!   its Minecraft server does; and there are at most as many watches as bots
//!   the server gave.
//! - **The bots take turns,** so on a slow link one whose facts always wait
//!   holds up no other's.
//! - **A bot's messages keep [`FASTEST`] between them** over its watches too:
//!   a new watch may come from a slot that sent nothing yet.

use core::ops::Bound;
use core::task::{Context, Poll};
use std::collections::BTreeMap;

use fleet_core::id::BotId;
use fleet_core::live::FASTEST;
use fleet_proto::control::BotFacts;
use fleet_runtime::FactsWatch;
use tokio::time::Instant;

/// The lane; see the [module docs](self).
#[derive(Debug, Default)]
pub(super) struct FactsLane {
    watches: BTreeMap<BotId, FactsWatch>,
    /// The bot whose update went last: the turn is the next one's.
    after: Option<BotId>,
    /// When each bot's last update went, for a watch that takes its watch's
    /// place. Swept with every new watch, so it's no longer than the lane and
    /// the watches that ended in the last [`FASTEST`].
    sent: BTreeMap<BotId, Instant>,
}

impl FactsLane {
    /// How many bots are watched.
    pub(super) fn len(&self) -> usize {
        self.watches.len()
    }

    /// Takes `bot`'s facts from `watch` from now on: the watch before it, for
    /// the caller to drop.
    pub(super) fn watch(&mut self, bot: BotId, mut watch: FactsWatch) -> Option<FactsWatch> {
        let now = Instant::now();
        self.sent.retain(|_, at| *at + FASTEST > now);
        if let Some(at) = self.sent.get(&bot) {
            watch.rest_until(*at + FASTEST);
        }
        self.watches.insert(bot, watch)
    }

    /// Ends `bot`'s watch: it, for the caller to drop.
    pub(super) fn unwatch(&mut self, bot: BotId) -> Option<FactsWatch> {
        self.watches.remove(&bot)
    }

    /// Ends every watch, as a stream's end does: them, for the caller to
    /// drop.
    pub(super) fn clear(&mut self) -> BTreeMap<BotId, FactsWatch> {
        core::mem::take(&mut self.watches)
    }

    /// The next update that may go, of the next bot in turn. None when
    /// nothing may: then `cx` is woken once something does. A watch the fleet
    /// ended leaves the lane.
    pub(super) fn poll_next(&mut self, cx: &mut Context<'_>) -> Option<BotFacts> {
        let mut ended = Vec::new();
        let mut next = None;
        // Every bot after the last one, then the rest of the round.
        let rounds = [
            (
                self.after.map_or(Bound::Unbounded, Bound::Excluded),
                Bound::Unbounded,
            ),
            (
                Bound::Unbounded,
                self.after.map_or(Bound::Unbounded, Bound::Included),
            ),
        ];
        'rounds: for round in rounds {
            for (bot, watch) in self.watches.range_mut(round) {
                match watch.poll_next(cx) {
                    Poll::Ready(Some(update)) => {
                        next = Some(BotFacts {
                            bot_id: *bot,
                            update,
                        });
                        break 'rounds;
                    }
                    Poll::Ready(None) => ended.push(*bot),
                    Poll::Pending => {}
                }
            }
        }
        for bot in ended {
            self.watches.remove(&bot);
        }
        if let Some(facts) = &next {
            self.after = Some(facts.bot_id);
            self.sent.insert(facts.bot_id, Instant::now());
        }
        next
    }
}
