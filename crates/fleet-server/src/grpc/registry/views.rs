//! The registry's half of the live view (Plan.md P18.9; ADR-0081): which
//! stream a bot's view comes from, telling that stream who watches, and how
//! many of its bytes were taken ([`TakenBytes`]).
//!
//! - **A stream whose hello named no level of the view is sent nothing of it:**
//!   its agent would end the stream at it, with every bot's. So both messages
//!   ask the level, [`ViewAgents::watch_view`] right before it queues one, and
//!   the count where a part comes in.
//! - **A watch leaves room in the stream's queue,** as one of facts does: what
//!   people do can't fill it, which would end the stream.
//! - **The count waits in a place of its own,** never in the queue: the newest
//!   says all that the ones before it said, so there's one at most.

use core::task::{Context, Poll, Waker};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use fleet_core::id::{AgentId, BotId};
use fleet_proto::control::{
    AgentMessage, ServerMessage, VIEWS_LEVEL, ViewAsk, ViewPart, ViewTaken, WatchView,
};

use super::{AgentRegistry, Live, Phase, SendError, Verdict, queue};
use crate::ports::live_agents::WatchRefused;
use crate::ports::live_view::{ViewAgents, ViewKeeper, ViewSource};

/// How many bytes of views were taken from one stream, and whether its agent
/// was told. The registry counts, and the stream's answers tell it; clones
/// share it.
#[derive(Debug, Clone, Default)]
pub struct TakenBytes(Arc<Mutex<Count>>);

#[derive(Debug, Default)]
struct Count {
    taken: ViewTaken,
    told: ViewTaken,
    /// Whoever waits for a newer count.
    waits: Option<Waker>,
}

impl TakenBytes {
    /// `bytes` more were taken.
    pub(crate) fn count(&self, bytes: usize) {
        let mut count = self.lock();
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        count.taken.bytes = count.taken.bytes.saturating_add(bytes);
        let waits = count.waits.take();
        drop(count);
        if let Some(waits) = waits {
            waits.wake();
        }
    }

    /// The count, once it's newer than the last one this returned.
    pub(crate) fn poll_newer(&self, cx: &Context<'_>) -> Poll<ViewTaken> {
        let mut count = self.lock();
        if count.taken > count.told {
            count.told = count.taken;
            return Poll::Ready(count.taken);
        }
        count.waits = Some(cx.waker().clone());
        Poll::Pending
    }

    /// Every change is whole before anything can panic, so a poisoned lock is
    /// used as it is.
    fn lock(&self) -> MutexGuard<'_, Count> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Live {
    /// Judges `part`. It counts as taken from here on, whatever becomes of it:
    /// one that didn't would be missing from what the agent may send for good
    /// (ADR-0081, W3).
    pub(super) fn judge_part(&self, agent: AgentId, generation: u64, part: &ViewPart) -> Verdict {
        if self.views.level >= VIEWS_LEVEL {
            self.taken.count(part.data.len());
        }
        self.judge_view(agent, generation, part.bot_id)
    }

    /// Judges what's told of `bot`'s view. Like a bot's facts, it's never
    /// counted against the agent. It goes nowhere while another stream holds
    /// the bot, nor from an agent whose hello says it has no views: nobody can
    /// have asked it for one.
    pub(super) fn judge_view(&self, agent: AgentId, generation: u64, bot: BotId) -> Verdict {
        self.view_source(agent, generation, bot)
            .filter(|source| source.support.level >= VIEWS_LEVEL)
            .map_or(Verdict::Pass, Verdict::View)
    }

    /// Where `bot`'s view comes from, when this is the stream of `agent` at
    /// `generation` that holds it assigned and isn't ended.
    pub(super) fn view_source(
        &self,
        agent: AgentId,
        generation: u64,
        bot: BotId,
    ) -> Option<ViewSource> {
        if self.halt.is_halted() {
            return None;
        }
        self.placed.get(&bot).map(|placement| ViewSource {
            agent,
            generation,
            placement: *placement,
            support: self.views,
        })
    }
}

impl AgentRegistry {
    /// Tells `keeper` from now on where the bots' live views come from and
    /// what the streams send of them. Held weakly: the keeper holds this
    /// registry. Only the first one counts.
    pub fn keep_views_in(&self, keeper: &Arc<dyn ViewKeeper>) {
        // Set once, where the app is wired, as the facts' keeper.
        let _ = self.shared.views.set(Arc::downgrade(keeper));
    }

    /// Hands `message`, a part of a view or how one stands, which
    /// [`admit`](Self::admit) judged to come from `source`, to whoever keeps
    /// the views.
    pub fn tell_view(&self, source: ViewSource, message: AgentMessage) {
        let Some(keeper) = self.shared.views.get().and_then(Weak::upgrade) else {
            return;
        };
        match message {
            AgentMessage::ViewPart(part) => keeper.part(source, part),
            AgentMessage::ViewStatus(status) => keeper.status(source, status),
            _ => {}
        }
    }
}

impl ViewAgents for AgentRegistry {
    fn view_sources(&self, bots: &[BotId]) -> HashMap<BotId, ViewSource> {
        let state = self.state();
        let mut sources = HashMap::new();
        for (agent, slot) in &state.slots {
            let Phase::Live(live) = &slot.phase else {
                continue;
            };
            // At most one stream holds a bot assigned (S28).
            sources.extend(bots.iter().filter_map(|bot| {
                let source = live.view_source(*agent, slot.generation, *bot)?;
                Some((*bot, source))
            }));
        }
        sources
    }

    fn watch_view(
        &self,
        source: &ViewSource,
        bot: BotId,
        ask: Option<ViewAsk>,
    ) -> Result<(), WatchRefused> {
        let unsendable = |error| match error {
            SendError::NotConnected => WatchRefused::NotConnected,
            SendError::QueueFull => WatchRefused::Busy,
            SendError::TooLarge
            | SendError::Unwritable
            | SendError::AgentTooOld
            | SendError::NoTranslator => WatchRefused::Unsendable,
        };
        let message = self
            .wire(ServerMessage::WatchView(WatchView { bot_id: bot, ask }))
            .map_err(unsendable)?;
        // One critical section, as a watch of facts: the stream found holding
        // the bot, still live, not ended and holding it there, gets it.
        let mut state = self.state();
        let Some(slot) = state
            .slots
            .get_mut(&source.agent)
            .filter(|slot| slot.generation == source.generation)
        else {
            return Err(WatchRefused::NotConnected);
        };
        let Phase::Live(live) = &slot.phase else {
            return Err(WatchRefused::NotConnected);
        };
        if live.halt.is_halted() {
            return Err(WatchRefused::NotConnected);
        }
        if live.placed.get(&bot) != Some(&source.placement) {
            return Err(WatchRefused::NotHeld);
        }
        if live.views.level < VIEWS_LEVEL {
            return Err(WatchRefused::AgentTooOld);
        }
        if live.queue.capacity() <= live.queue.max_capacity() / 2 {
            return Err(WatchRefused::Busy);
        }
        queue(slot, message).map_err(unsendable)
    }
}
