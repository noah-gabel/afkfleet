//! The bots' live facts on the server: who watches which bot, what the
//! agents are asked for, and what they said (Plan.md P18.7; ADR-0063, F1,
//! F6, F8).
//!
//! Nothing here is stored: it all lives in memory, for as long as somebody
//! watches.
//!
//! - **A lease a session** ([`LiveFactsService::watch`]): the bots it
//!   watches, each with its parts, for [`LEASE`]. Each request replaces it.
//!   It ends with an empty request, by its time, or with its session.
//! - **What an agent is asked for** is the union of every live lease's parts
//!   for a bot. A watch goes out when that union changes, when the bot is
//!   placed anew or its agent comes back, and with no part once no lease
//!   names the bot. Only the stream that holds the bot is asked
//!   ([`LiveAgents::watch_facts`]). One whose queue has no room for a watch
//!   goes on with the watch it had, and is asked at the next sweep.
//! - **The latest facts of each watched bot** are kept, so whoever watches
//!   second, and every renewal, is answered without the bot being asked.
//!   They're forgotten when the stream that said them ends, when the bot is
//!   let go or placed elsewhere, and when nobody watches a part any more.
//! - **What a socket still owes its viewer** ([`FactsFeed`]) is one merged
//!   update a bot, never a queue: it can't grow past what the facts
//!   themselves weigh, and nothing in it is dropped unsaid.
//!
//! # An answer in pieces
//! The first facts after a watch name its parts as forgotten and hold them
//! whole (F8), and a heavy inventory comes in several messages with the
//! forgetting in the first. Taken word for word, a second viewer's watch
//! would make the first one's inventory disappear for a few seconds. So
//! within [`RETELLING`] of a watch, a message that forgets the inventory
//! **and** tells some of it is read as the start of that answer: what was
//! known stays until it's told anew, and what isn't told anew by then is
//! forgotten.
//!
//! # Bounds
//! - [`LEASES_PER_USER`] leases a user: one more is refused, never made room
//!   for.
//! - An agent's facts of one bot are taken at most one every
//!   [`TOLD_EVERY`], [`TOLD_BURST`] at once, by the server's own count. What
//!   comes faster is lost, and said so: its parts are forgotten and asked
//!   for again, at most once in [`ASK_AGAIN`].
//! - **Memory:** the heaviest inventory weighs 0.55 MB (41 slots of at most
//!   13.3 kB; fleet-core bounds every text of an item), and vitals and a
//!   place 0.3 kB. A lease names one bot at most with its inventory, so the
//!   facts kept weigh at most 0.55 MB a lease, and what a socket owes as
//!   much again: with [`LEASES_PER_USER`] leases and the most sockets the
//!   configuration allows (10), 11 MB for one user, of texts a hostile
//!   Minecraft server made up. A plain inventory weighs a few kB.
//!
//! # Locks
//! One lock holds it all. It's never held across an await, and always taken
//! before the registry's: the registry tells the service what happened
//! ([`FactsKeeper`]) only once it let go of its own.
//!
//! No line here holds a fact: the types' `Debug` counts, and a coordinate or
//! an item's text is in none.

use core::fmt;
use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Utc};
use fleet_api_types::facts::{FACTS_EVENT_MAX_WEIGHT, WATCH_LEASE_SECS};
use fleet_core::id::{BotId, SessionId, UserId};
use fleet_core::live::{LiveFacts, LivePart, LiveParts, LiveSlot, LiveUpdate};
use fleet_core::system::Clock;
use fleet_core::time::{add, elapsed};
use fleet_proto::control::FACTS_LEVEL;
use tokio::sync::Notify;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::auth::{SocketCheckError, SocketSession, TokenService};
use crate::ports::live_agents::{FactsSource, LiveAgents, WatchRefused};
use crate::ports::live_facts::FactsKeeper;

/// How long a watch lasts without being sent again.
pub const LEASE: Duration = Duration::from_secs(WATCH_LEASE_SECS as u64);

/// The most leases one user holds at once, over all their sessions: as many
/// as the most live events sockets the configuration allows a user.
pub const LEASES_PER_USER: usize = 10;

/// How often the leases, the facts and the sessions are looked over.
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(1);

/// How often an agent may tell facts of one bot, in the long run: twice as
/// often as an honest one does (`fleet_core::live::FASTEST`).
pub const TOLD_EVERY: Duration = Duration::from_millis(125);

/// How many messages about one bot may come at once: 4 s of an honest
/// agent's, which a slow connection can hold back and deliver together.
pub const TOLD_BURST: u32 = 16;

/// How long after a watch an inventory may still be told in pieces: the
/// heaviest takes 14 messages, one every 250 ms, so under 4 s.
pub const RETELLING: Duration = Duration::from_secs(10);

/// The shortest gap between a watch and the same one sent again because
/// facts were lost.
pub const ASK_AGAIN: Duration = Duration::from_secs(5);

/// How long one sweep waits for one session's check.
const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a watch was refused; the one before it runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WatchError {
    /// The user has [`LEASES_PER_USER`] sessions that watch already.
    #[error("the user's sessions that watch are too many")]
    TooManyWatches {
        /// When the first of them ends unless it's renewed.
        retry_after: Duration,
    },
}

/// One bot of a watch's answer.
#[derive(Clone, PartialEq)]
pub struct WatchedFacts {
    /// The bot.
    pub bot: BotId,
    /// Whether the agent that holds the bot now is from before live facts,
    /// so nothing comes.
    pub agent_too_old: bool,
    /// What's known now of the parts the request names, whole.
    pub facts: LiveUpdate,
}

/// Without the facts.
impl fmt::Debug for WatchedFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WatchedFacts")
            .field("bot", &self.bot)
            .field("agent_too_old", &self.agent_too_old)
            .finish_non_exhaustive()
    }
}

/// The watches and the facts kept; clones share them. See the
/// [module docs](self).
#[derive(Clone)]
pub struct LiveFactsService {
    inner: Arc<Inner>,
}

/// Counts alone.
impl fmt::Debug for LiveFactsService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

/// What the clones share, and what the registry tells.
struct Inner {
    clock: Arc<dyn Clock>,
    agents: Arc<dyn LiveAgents>,
    state: Mutex<State>,
}

/// Counts alone.
impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state();
        f.debug_struct("LiveFactsService")
            .field("leases", &state.leases.len())
            .field("bots", &state.bots.len())
            .field("feeds", &state.feeds.len())
            .finish_non_exhaustive()
    }
}

/// Everything behind the one lock.
#[derive(Default)]
struct State {
    leases: HashMap<SessionId, Lease>,
    /// The bots a live lease names, and those whose agent had no room yet to
    /// hear that none does any more.
    bots: HashMap<BotId, Bot>,
    /// What each open socket is owed, by the number its feed was given.
    feeds: BTreeMap<u64, Feed>,
    next_feed: u64,
}

/// One session's watch.
struct Lease {
    session: SocketSession,
    bots: BTreeMap<BotId, LiveParts>,
    ends_at: DateTime<Utc>,
}

impl Lease {
    /// Whether it's over at `now`: past its end, or so far before it that
    /// the clock was set back.
    fn is_over(&self, now: DateTime<Utc>) -> bool {
        now >= self.ends_at || elapsed(now, self.ends_at) > LEASE.saturating_mul(2)
    }
}

/// One watched bot.
#[derive(Default)]
struct Bot {
    /// Who watches which of its parts.
    watchers: BTreeMap<SessionId, LiveParts>,
    /// The watch its stream has, while one holds the bot.
    asked: Option<Asked>,
    /// What's known of it: only ever from the stream that was asked, and
    /// only parts it was asked for.
    facts: LiveFacts,
    /// What an answer that comes in pieces hasn't told anew yet.
    untold: Option<Untold>,
    /// Whether facts were lost since the watch, or may have been, so it goes
    /// out again.
    lost: bool,
    pace: Pace,
}

impl Bot {
    /// Every part somebody watches.
    fn wanted(&self) -> LiveParts {
        self.watchers
            .values()
            .copied()
            .fold(LiveParts::NONE, LiveParts::union)
    }

    /// The facts as they are once `update` is taken in at `now`.
    fn take_in(&mut self, update: &LiveUpdate, now: DateTime<Utc>) -> LiveFacts {
        let mut newer = self.facts.clone();
        let tells_inventory = update.held().is_some() || update.slots().next().is_some();
        if update.forgotten().contains(LivePart::Inventory) {
            let answers = self
                .asked
                .is_some_and(|asked| elapsed(asked.at, now) < RETELLING);
            self.untold = (tells_inventory && answers).then(|| Untold {
                held: self.facts.held().is_some(),
                slots: LiveSlot::all()
                    .filter(|slot| self.facts.slot(*slot).is_some())
                    .collect(),
                ends_at: add(now, RETELLING),
            });
        }
        if self.untold.is_some() {
            let inventory = LiveParts::of([LivePart::Inventory]);
            let others = limited(update, all_but(inventory)).forgotten();
            newer.apply(&retold(update, others, LiveParts::ALL));
        } else {
            newer.apply(update);
        }
        if let Some(untold) = &mut self.untold {
            untold.told(update);
            if untold.is_empty() {
                self.untold = None;
            }
        }
        newer
    }

    /// The facts without what an answer in pieces left untold, once its
    /// time is over at `now`.
    fn settle(&mut self, now: DateTime<Utc>) -> Option<LiveFacts> {
        let untold = self.untold.take_if(|untold| now >= untold.ends_at)?;
        let held = self.facts.held().filter(|_| !untold.held);
        let known: Vec<_> = LiveSlot::all()
            .filter(|slot| !untold.slots.contains(slot))
            .filter_map(|slot| Some((slot, self.facts.slot(slot)?.cloned())))
            .collect();
        Some(self.facts.clone().with_known_slots(held, known))
    }
}

/// The watch a stream was sent last.
#[derive(Clone, Copy)]
struct Asked {
    source: FactsSource,
    parts: LiveParts,
    at: DateTime<Utc>,
}

/// What an answer that comes in pieces hasn't told anew yet.
struct Untold {
    held: bool,
    slots: BTreeSet<LiveSlot>,
    ends_at: DateTime<Utc>,
}

impl Untold {
    /// `update` told some of it.
    fn told(&mut self, update: &LiveUpdate) {
        self.held &= update.held().is_none();
        for (slot, _) in update.slots() {
            self.slots.remove(&slot);
        }
    }

    fn is_empty(&self) -> bool {
        !self.held && self.slots.is_empty()
    }
}

/// How fast an agent tells facts of one bot: the generic cell rate, by the
/// time the next message would have come at the steady pace.
#[derive(Default)]
struct Pace {
    next: Option<DateTime<Utc>>,
}

impl Pace {
    /// Whether one more may be taken at `now`.
    fn admit(&mut self, now: DateTime<Utc>) -> bool {
        let burst = TOLD_EVERY.saturating_mul(TOLD_BURST);
        let from = self
            .next
            // Further ahead than a full burst: the clock was set back.
            .filter(|next| elapsed(now, *next) <= burst)
            .map_or(now, |next| next.max(now));
        let taken = add(from, TOLD_EVERY);
        if elapsed(now, taken) > burst {
            return false;
        }
        self.next = Some(taken);
        true
    }
}

/// What one open socket is owed.
struct Feed {
    session: SessionId,
    /// What each bot's viewer hasn't been sent yet, merged into one update.
    owed: BTreeMap<BotId, LiveUpdate>,
    /// When each bot's last frame was taken.
    sent: BTreeMap<BotId, Instant>,
    wake: Arc<Notify>,
}

impl Feed {
    /// Owes `update` of `bot` too.
    fn owe(&mut self, bot: BotId, update: LiveUpdate) {
        if update.is_empty() {
            return;
        }
        self.owed.entry(bot).or_default().merge(update);
        self.wake.notify_one();
    }

    /// Only what `bots` names is owed from now on.
    fn limit(&mut self, bots: &BTreeMap<BotId, LiveParts>) {
        self.owed.retain(|bot, owed| {
            let Some(parts) = bots.get(bot) else {
                return false;
            };
            *owed = limited(owed, *parts);
            !owed.is_empty()
        });
    }
}

impl State {
    /// Makes `newer` the facts of `bot`, and owes every viewer what differs
    /// of the parts they watch.
    fn change(&mut self, bot: BotId, newer: LiveFacts) {
        let Some(entry) = self.bots.get_mut(&bot) else {
            return;
        };
        let changed = entry.facts.diff(&newer, LiveParts::ALL);
        entry.facts = newer;
        if changed.is_empty() {
            return;
        }
        for feed in self.feeds.values_mut() {
            if let Some(parts) = entry.watchers.get(&feed.session) {
                feed.owe(bot, limited(&changed, *parts));
            }
        }
    }

    /// Makes `bots` what `session` watches, and names every bot whose
    /// watchers this changed or may have.
    fn set_watch(
        &mut self,
        session: SocketSession,
        bots: BTreeMap<BotId, LiveParts>,
        ends_at: DateTime<Utc>,
    ) -> Vec<BotId> {
        let id = session.session_id;
        let before = self.leases.remove(&id).map_or_default(|lease| lease.bots);
        for bot in before.keys().filter(|bot| !bots.contains_key(bot)) {
            if let Some(entry) = self.bots.get_mut(bot) {
                entry.watchers.remove(&id);
            }
        }
        for (bot, parts) in &bots {
            self.bots
                .entry(*bot)
                .or_default()
                .watchers
                .insert(id, *parts);
        }
        for feed in self.feeds.values_mut().filter(|feed| feed.session == id) {
            feed.limit(&bots);
        }
        let touched = before.keys().chain(bots.keys()).copied();
        let touched: BTreeSet<BotId> = touched.collect();
        if !bots.is_empty() {
            let lease = Lease {
                session,
                bots,
                ends_at,
            };
            self.leases.insert(id, lease);
        }
        touched.into_iter().collect()
    }

    /// Ends `session`'s watch, and names the bots it watched.
    fn end_watch(&mut self, session: SessionId) -> Vec<BotId> {
        let Some(lease) = self.leases.get(&session) else {
            return Vec::new();
        };
        let (session, ends_at) = (lease.session, lease.ends_at);
        self.set_watch(session, BTreeMap::new(), ends_at)
    }
}

impl Inner {
    /// Locks the state. Each change to it is whole before anything can
    /// panic, so a poisoned lock is used as it is.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends every lease that is over at `now`, and names the bots they
    /// watched.
    fn end_over(state: &mut State, now: DateTime<Utc>) -> Vec<BotId> {
        let over: Vec<SessionId> = state
            .leases
            .values()
            .filter(|lease| lease.is_over(now))
            .map(|lease| lease.session.session_id)
            .collect();
        over.into_iter()
            .flat_map(|session| state.end_watch(session))
            .collect()
    }

    /// Brings what the agents are asked for in line with who watches `bots`
    /// and where they run now; see the [module docs](self).
    fn ask(&self, state: &mut State, bots: &[BotId], now: DateTime<Utc>) {
        let sources = self.agents.facts_sources(bots);
        for &bot in bots {
            let source = sources
                .get(&bot)
                .copied()
                .filter(|source| source.level >= FACTS_LEVEL);
            self.ask_one(state, bot, source, now);
        }
    }

    /// [`ask`](Self::ask) for `bot`, whose facts come from `source` now.
    fn ask_one(
        &self,
        state: &mut State,
        bot: BotId,
        source: Option<FactsSource>,
        now: DateTime<Utc>,
    ) {
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        let wanted = entry.wanted();
        // The stream that said them ended, or let the bot go: nothing it
        // said counts any more.
        let moved = entry
            .asked
            .is_some_and(|asked| Some(asked.source) != source);
        if moved {
            entry.asked = None;
            entry.untold = None;
            entry.lost = false;
            state.change(bot, LiveFacts::new());
        }
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        // What nobody watches any more is forgotten, and there's nobody to
        // tell.
        entry.facts = entry.facts.only(wanted);
        if !wanted.contains(LivePart::Inventory) {
            entry.untold = None;
        }
        let due = match entry.asked {
            None => !wanted.is_empty(),
            Some(asked) => {
                asked.parts != wanted || (entry.lost && elapsed(asked.at, now) >= ASK_AGAIN)
            }
        };
        if let (Some(source), true) = (source, due) {
            match self
                .agents
                .watch_facts(source.agent, source.generation, bot, wanted)
            {
                Ok(()) => {
                    entry.lost = false;
                    entry.asked = Some(Asked {
                        source,
                        parts: wanted,
                        at: now,
                    });
                }
                // The stream has no room now, and goes on with the watch it
                // had: asked again at the next sweep. What nobody watched
                // meanwhile was forgotten here and not there, so the same
                // watch goes out anew too.
                Err(WatchRefused::Busy) => entry.lost = true,
                Err(refused) => {
                    debug!(
                        bot_id = %bot,
                        agent_id = %source.agent,
                        reason = %refused,
                        "a watch of a bot's live facts wasn't sent"
                    );
                    entry.asked = None;
                    entry.untold = None;
                    state.change(bot, LiveFacts::new());
                }
            }
        }
        // Kept while its agent still has a watch of it to end.
        let done = state.bots.get(&bot).is_some_and(|entry| {
            wanted.is_empty() && entry.asked.is_none_or(|asked| asked.parts.is_empty())
        });
        if done {
            state.bots.remove(&bot);
        }
    }

    /// Takes what `source` said of `bot`; see [`FactsKeeper::told`].
    fn told(&self, source: FactsSource, bot: BotId, update: &LiveUpdate) {
        let now = self.clock.now();
        let mut state = self.state();
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        // One can be on its way when a watch ends or changes.
        let Some(asked) = entry.asked.filter(|asked| asked.source == source) else {
            return;
        };
        // What the stream was asked for and somebody still watches: it may
        // not have heard yet that a part isn't watched any more.
        let update = limited(&limited(update, asked.parts), entry.wanted());
        if entry.pace.admit(now) {
            let newer = entry.take_in(&update, now);
            state.change(bot, newer);
            return;
        }
        debug!(
            bot_id = %bot,
            agent_id = %source.agent,
            "an agent told a bot's live facts too fast: these are lost and asked for again"
        );
        let lost = named(&update);
        if lost.contains(LivePart::Inventory) {
            entry.untold = None;
        }
        entry.lost = true;
        let newer = entry.facts.only(all_but(lost));
        state.change(bot, newer);
        self.ask_one(&mut state, bot, Some(source), now);
    }
}

impl FactsKeeper for Inner {
    fn moved(&self, bots: &[BotId]) {
        let now = self.clock.now();
        let mut state = self.state();
        let watched: Vec<BotId> = bots
            .iter()
            .copied()
            .filter(|bot| state.bots.contains_key(bot))
            .collect();
        if !watched.is_empty() {
            self.ask(&mut state, &watched, now);
        }
    }

    fn told(&self, source: FactsSource, bot: BotId, update: LiveUpdate) {
        Self::told(self, source, bot, &update);
    }
}

impl LiveFactsService {
    /// No watches yet; timed on `clock`, asking the bots' streams through
    /// `agents`, which must tell [`keeper`](Self::keeper) what happens.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>, agents: Arc<dyn LiveAgents>) -> Self {
        Self {
            inner: Arc::new(Inner {
                clock,
                agents,
                state: Mutex::default(),
            }),
        }
    }

    /// Whom the registry tells what the streams said, and where a bot went.
    #[must_use]
    pub fn keeper(&self) -> Arc<dyn FactsKeeper> {
        Arc::clone(&self.inner) as Arc<dyn FactsKeeper>
    }

    /// Makes `bots` what `session` watches for the next [`LEASE`], in place
    /// of what it watched before; none ends the watch. Answers each bot in
    /// the order given, with what's known of the parts given.
    ///
    /// The caller has checked that the session's user may see every one.
    ///
    /// # Errors
    /// [`WatchError::TooManyWatches`] for a session that doesn't watch yet,
    /// of a user with [`LEASES_PER_USER`] that do. Nothing changes then.
    pub fn watch(
        &self,
        session: SocketSession,
        bots: &[(BotId, LiveParts)],
    ) -> Result<Vec<WatchedFacts>, WatchError> {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        let mut touched = Inner::end_over(&mut state, now);
        let refused = (!bots.is_empty() && !state.leases.contains_key(&session.session_id))
            .then(|| first_end(&state, session.actor.id))
            .flatten();
        if refused.is_none() {
            touched.extend(state.set_watch(
                session,
                bots.iter().copied().collect(),
                add(now, LEASE),
            ));
        }
        self.inner.ask(&mut state, &touched, now);
        if let Some(ends_at) = refused {
            return Err(WatchError::TooManyWatches {
                retry_after: elapsed(now, ends_at),
            });
        }
        let named: Vec<BotId> = bots.iter().map(|(bot, _)| *bot).collect();
        let sources = self.inner.agents.facts_sources(&named);
        Ok(bots
            .iter()
            .map(|&(bot, parts)| WatchedFacts {
                bot,
                agent_too_old: sources
                    .get(&bot)
                    .is_some_and(|source| source.level < FACTS_LEVEL),
                facts: state
                    .bots
                    .get(&bot)
                    .map_or_default(|entry| entry.facts.whole(parts)),
            })
            .collect())
    }

    /// Ends `session`'s watch, if it's still the one that `session`'s own
    /// request made.
    fn end(&self, session: &SocketSession) {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        let same = state
            .leases
            .get(&session.session_id)
            .is_some_and(|lease| lease.session == *session);
        if same {
            let touched = state.end_watch(session.session_id);
            self.inner.ask(&mut state, &touched, now);
        }
    }

    /// Looks everything over: ends the leases that are over, forgets what an
    /// answer in pieces left untold, and asks every stream whatever it isn't
    /// asked yet.
    pub fn sweep(&self) {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        // Named again below, unless nobody watches it any more: then asking
        // is what ends the agent's watch.
        Inner::end_over(&mut state, now);
        let bots: Vec<BotId> = state.bots.keys().copied().collect();
        if bots.is_empty() {
            return;
        }
        for &bot in &bots {
            if let Some(newer) = state.bots.get_mut(&bot).and_then(|entry| entry.settle(now)) {
                state.change(bot, newer);
            }
        }
        self.inner.ask(&mut state, &bots, now);
    }

    /// The sessions that watch.
    fn sessions(&self) -> Vec<SocketSession> {
        let state = self.inner.state();
        state.leases.values().map(|lease| lease.session).collect()
    }

    /// What `session`'s viewer on one more socket is owed, from now on: first
    /// everything known of what the session watches, then every change. A
    /// frame for one bot is taken at most once in `gap`.
    #[must_use]
    pub fn feed(&self, session: SessionId, gap: Duration) -> FactsFeed {
        let wake = Arc::new(Notify::new());
        let mut state = self.inner.state();
        let mut feed = Feed {
            session,
            owed: BTreeMap::new(),
            sent: BTreeMap::new(),
            wake: Arc::clone(&wake),
        };
        if let Some(lease) = state.leases.get(&session) {
            for (bot, parts) in &lease.bots {
                if let Some(entry) = state.bots.get(bot) {
                    feed.owe(*bot, stated(&entry.facts, *parts));
                }
            }
        }
        let id = state.next_feed;
        state.next_feed = state.next_feed.wrapping_add(1);
        state.feeds.insert(id, feed);
        drop(state);
        FactsFeed {
            inner: Arc::clone(&self.inner),
            id,
            gap,
            wake,
        }
    }
}

/// What one socket is owed of its session's watch. Dropping it ends that,
/// never the watch.
pub struct FactsFeed {
    inner: Arc<Inner>,
    id: u64,
    gap: Duration,
    wake: Arc<Notify>,
}

/// Without what's owed.
impl fmt::Debug for FactsFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactsFeed")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl FactsFeed {
    /// When the next frame may be taken: `now` when one is due, `None` while
    /// nothing is owed.
    #[must_use]
    pub fn due(&self, now: Instant) -> Option<Instant> {
        let state = self.inner.state();
        let feed = state.feeds.get(&self.id)?;
        feed.owed
            .keys()
            .map(|bot| self.ready(feed, *bot).map_or(now, |at| at.max(now)))
            .min()
    }

    /// When `bot`'s next frame may be taken; `None` when it has had none.
    fn ready(&self, feed: &Feed, bot: BotId) -> Option<Instant> {
        let sent = feed.sent.get(&bot)?;
        sent.checked_add(self.gap)
    }

    /// Takes the next frame due at `now`: the bot whose last one is the
    /// longest ago, and as much of what's owed of it as one frame carries.
    /// The rest stays owed.
    pub fn take(&mut self, now: Instant) -> Option<(BotId, LiveUpdate)> {
        let mut state = self.inner.state();
        let State { leases, feeds, .. } = &mut *state;
        let feed = feeds.get_mut(&self.id)?;
        let bot = feed
            .owed
            .keys()
            .copied()
            .map(|bot| (self.ready(feed, bot), bot))
            .filter(|(ready, _)| ready.is_none_or(|at| at <= now))
            .min()?
            .1;
        let mut pieces = feed
            .owed
            .remove(&bot)?
            .split_at(FACTS_EVENT_MAX_WEIGHT)
            .into_iter();
        let first = pieces.next()?;
        let rest = pieces.reduce(|mut rest, piece| {
            rest.merge(piece);
            rest
        });
        if let Some(rest) = rest {
            feed.owed.insert(bot, rest);
        }
        feed.sent.insert(bot, now);
        // Kept for every bot still watched, so the turns stay fair, and for
        // the others until their gap is over.
        let lease = leases.get(&feed.session);
        feed.sent.retain(|bot, at| {
            lease.is_some_and(|lease| lease.bots.contains_key(bot))
                || at.checked_add(self.gap).is_some_and(|ready| ready > now)
        });
        Some((bot, first))
    }

    /// The viewer may no longer see `bot`: the session doesn't watch it any
    /// more, whatever its lease says.
    pub fn unseen(&mut self, bot: BotId) {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        let Some(session) = state.feeds.get(&self.id).map(|feed| feed.session) else {
            return;
        };
        let Some(lease) = state.leases.get(&session) else {
            return;
        };
        let (holder, ends_at) = (lease.session, lease.ends_at);
        let mut bots = lease.bots.clone();
        if bots.remove(&bot).is_some() {
            let touched = state.set_watch(holder, bots, ends_at);
            self.inner.ask(&mut state, &touched, now);
        }
    }

    /// Waits until something new is owed. Cancel-safe: what was owed while
    /// nobody waited ends the next wait at once.
    pub async fn woken(&self) {
        self.wake.notified().await;
    }
}

impl Drop for FactsFeed {
    fn drop(&mut self) {
        self.inner.state().feeds.remove(&self.id);
    }
}

/// Looks the watches over every [`SWEEP_INTERVAL`], and ends those of
/// sessions that no longer count. `serve` owns its one task.
#[derive(Debug)]
pub struct LiveFactsSweep {
    facts: LiveFactsService,
    tokens: TokenService,
    /// The commit count the sessions were last checked at.
    checked: Option<u64>,
}

impl LiveFactsSweep {
    /// The sweep of `facts`, asking `tokens` whether a session still counts.
    #[must_use]
    pub const fn new(facts: LiveFactsService, tokens: TokenService) -> Self {
        Self {
            facts,
            tokens,
            checked: None,
        }
    }

    /// Runs every [`SWEEP_INTERVAL`] until `stop` is cancelled.
    pub async fn run(mut self, stop: CancellationToken) {
        let mut ticks = tokio::time::interval(SWEEP_INTERVAL);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                // Cancel-safe: waiting for the token loses nothing.
                () = stop.cancelled() => return,
                // Cancel-safe, as tokio documents `Interval::tick`.
                _ = ticks.tick() => {}
            }
            tokio::select! {
                biased;
                () = stop.cancelled() => return,
                // Dropping a run only drops reads: each change it makes is
                // made at once.
                () = self.run_once() => {}
            }
        }
    }

    /// One run: the sweep, and once a commit landed since the last one, the
    /// check of every session that watches. A check that fails is made again
    /// at the next run, and the lease ends by its own time.
    pub async fn run_once(&mut self) {
        self.facts.sweep();
        let sessions = self.facts.sessions();
        if sessions.is_empty() {
            return;
        }
        let commits = *self.tokens.socket_commits().borrow();
        if self.checked == Some(commits) {
            return;
        }
        let mut failed = false;
        for session in sessions {
            match tokio::time::timeout(CHECK_TIMEOUT, self.tokens.check_socket(&session)).await {
                Ok(Ok(())) => {}
                Ok(Err(SocketCheckError::Refused(reason))) => {
                    debug!(
                        session_id = %session.session_id,
                        reason,
                        "a watch of live facts ended with its session"
                    );
                    self.facts.end(&session);
                }
                Ok(Err(SocketCheckError::Store(_))) | Err(_) => failed = true,
            }
        }
        self.checked = (!failed).then_some(commits);
    }
}

/// When the first of `user`'s leases ends, if they hold as many as they may.
fn first_end(state: &State, user: UserId) -> Option<DateTime<Utc>> {
    let theirs = state
        .leases
        .values()
        .filter(|lease| lease.session.actor.id == user)
        .map(|lease| lease.ends_at);
    (theirs.clone().count() >= LEASES_PER_USER)
        .then(|| theirs.min())
        .flatten()
}

/// Every part but `parts`.
fn all_but(parts: LiveParts) -> LiveParts {
    LiveParts::of(
        LivePart::ALL
            .into_iter()
            .filter(|part| !parts.contains(*part)),
    )
}

/// Every part `update` says something of.
fn named(update: &LiveUpdate) -> LiveParts {
    let said = [
        (LivePart::Vitals, update.vitals().is_some()),
        (LivePart::Place, update.place().is_some()),
        (
            LivePart::Inventory,
            update.held().is_some() || update.slots().next().is_some(),
        ),
    ];
    let said = said
        .into_iter()
        .filter_map(|(part, said)| said.then_some(part));
    LiveParts::of(said).union(update.forgotten())
}

/// What `update` says of `parts`.
fn limited(update: &LiveUpdate, parts: LiveParts) -> LiveUpdate {
    let forgotten = LiveParts::of(
        update
            .forgotten()
            .iter()
            .filter(|part| parts.contains(*part)),
    );
    retold(update, forgotten, parts)
}

/// `forgotten`, and then what `update` holds of `parts`.
fn retold(update: &LiveUpdate, forgotten: LiveParts, parts: LiveParts) -> LiveUpdate {
    let mut retold = LiveUpdate::forgetting(forgotten);
    if let Some(vitals) = update.vitals().filter(|_| parts.contains(LivePart::Vitals)) {
        retold = retold.with_vitals(vitals);
    }
    if let Some(place) = update.place().filter(|_| parts.contains(LivePart::Place)) {
        retold = retold.with_place(place.clone());
    }
    if parts.contains(LivePart::Inventory) {
        if let Some(held) = update.held() {
            retold = retold.with_held(held);
        }
        for (slot, item) in update.slots() {
            retold = retold.with_slot(slot, item.cloned());
        }
    }
    retold
}

/// Everything there is to say of `parts` to a viewer who may hold older
/// facts: the values known, and which parts aren't, or not whole.
fn stated(facts: &LiveFacts, parts: LiveParts) -> LiveUpdate {
    let unknown = [
        (LivePart::Vitals, facts.vitals().is_none()),
        (LivePart::Place, facts.place().is_none()),
        (LivePart::Inventory, !facts.inventory_is_whole()),
    ];
    let unknown = unknown
        .into_iter()
        .filter_map(|(part, unknown)| (unknown && parts.contains(part)).then_some(part));
    let mut stated = LiveUpdate::forgetting(LiveParts::of(unknown));
    stated.merge(facts.whole(parts));
    stated
}
