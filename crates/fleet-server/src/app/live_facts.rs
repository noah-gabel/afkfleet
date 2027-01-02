//! The bots' live facts on the server: who watches which bot, what the
//! agents are asked for, and what they said (Plan.md P18.7; ADR-0063, F1,
//! F6, F8).
//!
//! Nothing here is stored: it all lives in memory, for as long as somebody
//! watches.
//!
//! - **A lease a session** ([`LiveFactsService::watch`]): the bots it
//!   watches, each with its parts, for [`LEASE`]. Each request replaces it.
//!   It ends with an empty request, by its time, or soon after its session:
//!   [`LiveFactsSweep`] asks after every commit, for every new lease and
//!   for one that names more than before, whether the session still counts.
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
//! # What a message says
//! Each is taken as what it says, whenever it comes, and never as the answer
//! to the last watch (F8): `forgotten` forgets, and a value replaces. An
//! answer forgets nothing that it then tells, so telling everything anew for
//! a second viewer changes nothing for the first: each is owed only what
//! differs from what was known before.
//!
//! # Who may have what
//! `vitals` and `inventory` need View on the bot, `place` needs Manage (F6).
//! - A request is judged by its handler, whole, before it comes here.
//! - What a session watches is judged again by each of its sockets, after
//!   every commit ([`FactsFeed::judge`]) and for every frame
//!   ([`FactsFeed::take`]), and by the sweep, for a session without a socket.
//! - A part its user may not have any more leaves the watch, and the agent is
//!   asked for it no more unless another viewer may have it. Every socket of
//!   the session says at once that it's forgotten. A bot they may not see at
//!   all leaves without a word: its `bot_removed` says so.
//!
//! # Bounds
//! - [`LEASES_PER_USER`] leases a user: one more is refused, never made room
//!   for.
//! - An agent's facts of one bot are taken at most one every
//!   [`TOLD_EVERY`], [`TOLD_BURST`] at once, by the server's own count. What
//!   comes faster is lost, and said so: its parts are forgotten and asked
//!   for again, at most once in [`ASK_AGAIN`]. After the first one lost, the
//!   rest of a flood does nothing, and copies nothing under the lock.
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
use fleet_core::live::{LiveFacts, LivePart, LiveParts, LiveUpdate};
use fleet_core::system::Clock;
use fleet_core::time::{add, elapsed};
use fleet_proto::control::FACTS_LEVEL;
use tokio::sync::Notify;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::auth::{SocketCheckError, SocketSession, TokenService};
use super::events::LiveRights;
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

/// The shortest gap between a watch and the same one sent again because
/// facts were lost.
pub const ASK_AGAIN: Duration = Duration::from_secs(5);

/// How long one sweep waits for all of its sessions' checks together, so a
/// database that doesn't answer holds the next one up by no more. A check
/// reads one row by its ID, so the time is enough for thousands.
pub const CHECKS_TIMEOUT: Duration = Duration::from_secs(2);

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
    /// What's known now of the parts the request names, whole; the ones
    /// nothing is known of are named as forgotten.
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
    /// How many pages were opened so far.
    pages: u64,
}

/// A bot's page that a session has open. The same bot's, opened again, is
/// another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// Whose page it is.
    pub bot: BotId,
    /// Which opening, over every session.
    opening: u64,
}

/// One session's watch.
struct Lease {
    session: SocketSession,
    bots: BTreeMap<BotId, LiveParts>,
    /// The bot whose page it is: the one it names with its place or its
    /// inventory, of which a watch names one at most.
    page: Option<Page>,
    ends_at: DateTime<Utc>,
    /// The commit count at which `session` was last found to count, `None`
    /// until it was.
    checked: Option<u64>,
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

    /// The facts as they are once `update` is taken in, as what it says.
    fn take_in(&self, update: &LiveUpdate) -> LiveFacts {
        let mut newer = self.facts.clone();
        newer.apply(update);
        if newer.held().is_none() {
            // Slots told without the held one aren't known (F2), and no
            // viewer is told of them. Kept, they'd count as told once it
            // comes. The first piece of an answer was lost, say, and the
            // whole of it is asked for again.
            newer.apply(&LiveUpdate::forgetting(LiveParts::of([
                LivePart::Inventory,
            ])));
        }
        newer
    }
}

/// The watch a stream was sent last.
#[derive(Clone, Copy)]
struct Asked {
    source: FactsSource,
    parts: LiveParts,
    at: DateTime<Utc>,
}

impl Asked {
    /// Whether it went out at least `gap` before `now`, or after it: then
    /// the clock was set back, and the gap would last until it caught up.
    fn is_over(&self, gap: Duration, now: DateTime<Utc>) -> bool {
        now < self.at || elapsed(self.at, now) >= gap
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

    /// Only `of` each bot is owed from now on, of what waits already.
    fn limit(&mut self, of: impl Fn(BotId) -> LiveParts) {
        self.owed.retain(|bot, owed| {
            let parts = of(*bot);
            if !both(named(owed), all_but(parts)).is_empty() {
                *owed = limited(owed, parts);
            }
            !owed.is_empty()
        });
    }
}

impl State {
    /// Forgets what's known of `parts` of `bot`, and says so to every viewer
    /// who watches them. Copies nothing, and is nothing when nothing of them
    /// is known.
    fn forget(&mut self, bot: BotId, parts: LiveParts) {
        let Some(entry) = self.bots.get_mut(&bot) else {
            return;
        };
        let gone = both(known(&entry.facts), parts);
        if gone.is_empty() {
            return;
        }
        entry.facts.apply(&LiveUpdate::forgetting(gone));
        for feed in self.feeds.values_mut() {
            if let Some(watched) = entry.watchers.get(&feed.session) {
                feed.owe(bot, LiveUpdate::forgetting(both(gone, *watched)));
            }
        }
    }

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
        let before = self.leases.remove(&id);
        let checked = before
            .as_ref()
            .filter(|lease| lease.session == session)
            .and_then(|lease| lease.checked);
        let open = before.as_ref().and_then(|lease| lease.page);
        let before = before.map_or_default(|lease| lease.bots);
        let page = bots
            .iter()
            .find(|(_, parts)| is_a_page(**parts))
            .map(|(bot, _)| self.page(*bot, open));
        let part_of = |bots: &BTreeMap<BotId, LiveParts>, bot: BotId| {
            bots.get(&bot).copied().unwrap_or(LiveParts::NONE)
        };
        // What wasn't watched before was judged by the request alone, on
        // rights a commit may have outrun: it's checked like a new lease.
        let more = bots
            .iter()
            .any(|(bot, parts)| !both(*parts, all_but(part_of(&before, *bot))).is_empty());
        let checked = checked.filter(|_| !more);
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
            // The answer tells whole what wasn't watched before: what still
            // waits of it, that it was forgotten when its viewer lost it,
            // would undo that.
            feed.limit(|bot| both(part_of(&before, bot), part_of(&bots, bot)));
        }
        let touched = before.keys().chain(bots.keys()).copied();
        let touched: BTreeSet<BotId> = touched.collect();
        if !bots.is_empty() {
            let lease = Lease {
                session,
                bots,
                page,
                ends_at,
                checked,
            };
            self.leases.insert(id, lease);
        }
        touched.into_iter().collect()
    }

    /// `bot`'s page: the one that's `open`, if it's that, or else a new one.
    fn page(&mut self, bot: BotId, open: Option<Page>) -> Page {
        open.filter(|open| open.bot == bot).unwrap_or_else(|| {
            self.pages = self.pages.saturating_add(1);
            Page {
                bot,
                opening: self.pages,
            }
        })
    }

    /// Takes from `session`'s watch every part that `may` doesn't allow of its
    /// bot, and names the bots this changed. Each socket of the session owes
    /// its viewer a frame that says so, at once; of a bot they may have
    /// nothing of any more, it owes nothing. Copies nothing when nothing is
    /// lost.
    fn narrow(&mut self, session: SessionId, may: impl Fn(BotId) -> LiveParts) -> Vec<BotId> {
        let Some(lease) = self.leases.get(&session) else {
            return Vec::new();
        };
        let lost: Vec<(BotId, LiveParts)> = lease
            .bots
            .iter()
            .map(|(bot, parts)| (*bot, both(*parts, all_but(may(*bot)))))
            .filter(|(_, lost)| !lost.is_empty())
            .collect();
        if lost.is_empty() {
            return Vec::new();
        }
        let (holder, ends_at) = (lease.session, lease.ends_at);
        let kept = lease.bots.iter().filter_map(|(bot, parts)| {
            let kept = both(*parts, may(*bot));
            (!kept.is_empty()).then_some((*bot, kept))
        });
        let touched = self.set_watch(holder, kept.collect(), ends_at);
        for feed in self
            .feeds
            .values_mut()
            .filter(|feed| feed.session == session)
        {
            for (bot, lost) in &lost {
                if !may(*bot).is_empty() {
                    feed.owe(*bot, LiveUpdate::forgetting(*lost));
                    // Whenever the bot's last frame was.
                    feed.sent.remove(bot);
                }
            }
        }
        touched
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

    /// [`State::narrow`], and the agents are asked for what's still watched.
    fn narrow(
        &self,
        state: &mut State,
        session: SessionId,
        may: impl Fn(BotId) -> LiveParts,
        now: DateTime<Utc>,
    ) {
        let touched = state.narrow(session, may);
        if !touched.is_empty() {
            self.ask(state, &touched, now);
        }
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
            entry.lost = false;
            state.forget(bot, LiveParts::ALL);
        }
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        // What nobody watches any more is forgotten, and there's nobody to
        // tell. Nothing is copied: every sweep and every renewal come here.
        let unwatched = both(known(&entry.facts), all_but(wanted));
        if !unwatched.is_empty() {
            entry.facts.apply(&LiveUpdate::forgetting(unwatched));
        }
        let due = match entry.asked {
            None => !wanted.is_empty(),
            Some(asked) => asked.parts != wanted || (entry.lost && asked.is_over(ASK_AGAIN, now)),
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
                    state.forget(bot, LiveParts::ALL);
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
        let parts = both(asked.parts, entry.wanted());
        if entry.pace.admit(now) {
            let newer = entry.take_in(&limited(update, parts));
            state.change(bot, newer);
            return;
        }
        // Too fast, so it isn't believed, and must cost next to nothing
        // however often it comes: this runs under the one lock. Only the
        // first one since the last believed one or the last watch gets past
        // here, and nothing of it, or of what's kept, is copied.
        let lost = both(named(update), parts);
        if lost.is_empty() || (entry.lost && both(known(&entry.facts), lost).is_empty()) {
            return;
        }
        debug!(
            bot_id = %bot,
            agent_id = %source.agent,
            "an agent told a bot's live facts too fast: these are lost and asked for again"
        );
        entry.lost = true;
        state.forget(bot, lost);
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
    /// The caller has checked that the session's user may have every part it
    /// names of its bot.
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
                facts: state.bots.get(&bot).map_or_else(
                    || LiveUpdate::forgetting(parts),
                    |entry| entry.facts.whole(parts),
                ),
            })
            .collect())
    }

    /// The bot's page `session` has open.
    #[must_use]
    pub fn page_of(&self, session: SessionId) -> Option<Page> {
        self.inner.state().leases.get(&session)?.page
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

    /// Looks everything over: ends the leases that are over, and asks every
    /// stream whatever it isn't asked yet.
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
        self.inner.ask(&mut state, &bots, now);
    }

    /// The sessions that watch and weren't found to count at `commits` yet,
    /// the ones checked the longest ago first.
    fn unchecked(&self, commits: u64) -> Vec<SocketSession> {
        let state = self.inner.state();
        let mut due: Vec<_> = state
            .leases
            .values()
            .filter(|lease| lease.checked != Some(commits))
            .map(|lease| (lease.checked, lease.session))
            .collect();
        drop(state);
        due.sort_unstable_by_key(|(checked, session)| (*checked, session.session_id));
        due.into_iter().map(|(_, session)| session).collect()
    }

    /// Notes that `session`, if its lease still is the one it was checked
    /// for, counted at `commits`, and that its user may have of each bot
    /// what `may` says.
    fn note_checked(
        &self,
        session: &SocketSession,
        commits: u64,
        may: impl Fn(BotId) -> LiveParts,
    ) {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        if let Some(lease) = state
            .leases
            .get_mut(&session.session_id)
            .filter(|lease| lease.session == *session)
        {
            lease.checked = Some(commits);
            self.inner.narrow(&mut state, session.session_id, may, now);
        }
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
                    feed.owe(*bot, entry.facts.whole(*parts));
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
    /// The rest stays owed. `may` says what its viewer may have of a bot now;
    /// whatever they may not any more is in no frame, and leaves their watch
    /// as [`judge`](Self::judge) says. `None` too when that leaves nothing of
    /// the bot.
    pub fn take(
        &mut self,
        now: Instant,
        may: impl Fn(BotId) -> LiveParts,
    ) -> Option<(BotId, LiveUpdate)> {
        let clock_now = self.inner.clock.now();
        let mut state = self.inner.state();
        let feed = state.feeds.get(&self.id)?;
        let session = feed.session;
        let bot = feed
            .owed
            .keys()
            .copied()
            .map(|bot| (self.ready(feed, bot), bot))
            .filter(|(ready, _)| ready.is_none_or(|at| at <= now))
            .min()?
            .1;
        let parts = may(bot);
        let this_bot = |of| if of == bot { parts } else { LiveParts::ALL };
        self.inner.narrow(&mut state, session, this_bot, clock_now);
        let State { leases, feeds, .. } = &mut *state;
        let feed = feeds.get_mut(&self.id)?;
        let owed = feed.owed.remove(&bot)?;
        if parts.is_empty() {
            // Not watched any more, and what waited said that a part is
            // forgotten: they don't even see the bot now.
            return None;
        }
        let mut pieces = owed.split_at(FACTS_EVENT_MAX_WEIGHT).into_iter();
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

    /// The viewer may have of each bot only what `may` says now. Whatever
    /// else their session watches leaves its watch, whatever its lease says,
    /// and comes back only with a new one. A part they lost of a bot they
    /// still see is owed as forgotten, on every socket of the session and due
    /// at once.
    pub fn judge(&mut self, may: impl Fn(BotId) -> LiveParts) {
        let now = self.inner.clock.now();
        let mut state = self.inner.state();
        let Some(session) = state.feeds.get(&self.id).map(|feed| feed.session) else {
            return;
        };
        self.inner.narrow(&mut state, session, may, now);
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

/// Looks the watches over every [`SWEEP_INTERVAL`], ends those of sessions
/// that no longer count, and takes from the others what their users may not
/// have any more. `serve` owns its one task.
#[derive(Debug)]
pub struct LiveFactsSweep {
    facts: LiveFactsService,
    tokens: TokenService,
    rights: LiveRights,
    /// The most all checks of one run take together.
    checks_timeout: Duration,
}

impl LiveFactsSweep {
    /// The sweep of `facts`, asking `tokens` whether a session still counts,
    /// and `rights` what its user may still have.
    #[must_use]
    pub const fn new(facts: LiveFactsService, tokens: TokenService, rights: LiveRights) -> Self {
        Self {
            facts,
            tokens,
            rights,
            checks_timeout: CHECKS_TIMEOUT,
        }
    }

    /// The same, waiting for its checks at most `checks_timeout` in place of
    /// [`CHECKS_TIMEOUT`]: for tests.
    #[must_use]
    pub fn with_checks_timeout(self, checks_timeout: Duration) -> Self {
        Self {
            checks_timeout,
            ..self
        }
    }

    /// Runs every [`SWEEP_INTERVAL`] until `stop` is cancelled.
    pub async fn run(self, stop: CancellationToken) {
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

    /// One run: the sweep, and then the check of every session that watches
    /// and wasn't checked since the last commit, whether that commit landed
    /// before its lease was made or after: whether it still counts, and what
    /// its user may have of each bot. A socket judges the same, and sooner; a
    /// session may watch without one. All checks together take at most
    /// [`CHECKS_TIMEOUT`], so while the database doesn't answer the sweeps go
    /// on, and leases end by their own time. A check that fails, or that the
    /// time didn't reach, is made at the next run, ahead of the others.
    pub async fn run_once(&self) {
        self.facts.sweep();
        // Read before the checks: a commit that lands meanwhile makes them
        // due again.
        let commits = *self.tokens.socket_commits().borrow();
        let due = self.facts.unchecked(commits);
        if due.is_empty() {
            return;
        }
        // Dropping a check that waits only drops a read, and each one that
        // answered was noted at once.
        let checks = self.check(&due, commits);
        if tokio::time::timeout(self.checks_timeout, checks)
            .await
            .is_err()
        {
            debug!("the sessions that watch live facts couldn't all be checked in time");
        }
    }

    /// Checks each of `sessions` in turn, noting the ones that count at
    /// `commits` and ending the watches of the ones that don't any more. None
    /// is noted once the rights couldn't be read, so each is due again.
    async fn check(&self, sessions: &[SocketSession], commits: u64) {
        let mut readable = true;
        for session in sessions {
            match self.tokens.check_socket(session).await {
                // Read behind the check, which can take a while: what they
                // watch by now may be judged on newer rights than those from
                // before it. One read a commit serves every session here and
                // every socket.
                Ok(()) if readable => match self.rights.at_least(self.rights.count()).await {
                    Ok(rights) => {
                        let may = |bot| rights.facts(&session.actor, bot);
                        self.facts.note_checked(session, commits, may);
                    }
                    Err(error) => {
                        debug!(%error, "the rights of who watches live facts couldn't be read");
                        readable = false;
                    }
                },
                Ok(()) => {}
                Err(SocketCheckError::Refused(reason)) => {
                    debug!(
                        session_id = %session.session_id,
                        reason,
                        "a watch of live facts ended with its session"
                    );
                    self.facts.end(session);
                }
                Err(SocketCheckError::Store(error)) => {
                    debug!(%error, "a session that watches live facts couldn't be checked");
                }
            }
        }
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

/// Whether a watch of `parts` of a bot is its page's.
pub(crate) fn is_a_page(parts: LiveParts) -> bool {
    parts.contains(LivePart::Place) || parts.contains(LivePart::Inventory)
}

/// Every part but `parts`.
fn all_but(parts: LiveParts) -> LiveParts {
    LiveParts::of(
        LivePart::ALL
            .into_iter()
            .filter(|part| !parts.contains(*part)),
    )
}

/// The parts that are in `a` and in `b`.
fn both(a: LiveParts, b: LiveParts) -> LiveParts {
    LiveParts::of(a.iter().filter(|part| b.contains(*part)))
}

/// The parts of which anything is known.
fn known(facts: &LiveFacts) -> LiveParts {
    let known = [
        (LivePart::Vitals, facts.vitals().is_some()),
        (LivePart::Place, facts.place().is_some()),
        (LivePart::Inventory, facts.held().is_some()),
    ];
    let known = known
        .into_iter()
        .filter_map(|(part, known)| known.then_some(part));
    LiveParts::of(known)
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
    let mut limited = LiveUpdate::forgetting(both(update.forgotten(), parts));
    if let Some(vitals) = update.vitals().filter(|_| parts.contains(LivePart::Vitals)) {
        limited = limited.with_vitals(vitals);
    }
    if let Some(place) = update.place().filter(|_| parts.contains(LivePart::Place)) {
        limited = limited.with_place(place.clone());
    }
    if parts.contains(LivePart::Inventory) {
        if let Some(held) = update.held() {
            limited = limited.with_held(held);
        }
        for (slot, value) in update.slots() {
            limited = limited.with_slot(slot, value.clone());
        }
    }
    limited
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use fleet_core::auth::SessionTimes;
    use fleet_core::authz::{Actor, Role};
    use fleet_core::bot::Lifecycle;
    use fleet_core::chat::ChatMessage;
    use fleet_core::id::{AgentId, ChatRequestId};
    use fleet_core::live::{Food, LiveItem, LiveSlot, Place, SlotValue, Vitals};
    use fleet_core::mode::HotbarSlot;
    use fleet_core::placement::Runs;
    use fleet_core::script::Position;
    use fleet_core::script::menu::{Item, ItemData};
    use fleet_testkit::system::ManualClock;

    use super::*;
    use crate::ports::live_agents::{
        AnswerRefused, CommandRefused, HeldBot, LatestReport, LiveStream, PermissionEnd,
        ScreenRefused, ScreenWait, SessionAnswer,
    };

    fn at() -> DateTime<Utc> {
        "2027-01-15T08:00:00Z".parse().unwrap()
    }

    fn bot() -> BotId {
        BotId::new_v7(at(), [1; 10]).unwrap()
    }

    fn session(n: u8) -> SocketSession {
        SocketSession {
            actor: Actor {
                id: UserId::new_v7(at(), [n; 10]).unwrap(),
                role: Role::Member,
            },
            session_id: SessionId::new_v7(at(), [n; 10]).unwrap(),
            times: SessionTimes {
                created_at: at(),
                refreshed_at: at(),
            },
        }
    }

    /// The one stream there is: it holds every bot, and takes every watch.
    #[derive(Debug)]
    struct OneStream;

    impl OneStream {
        fn source() -> FactsSource {
            FactsSource {
                agent: AgentId::new_v7(at(), [1; 10]).unwrap(),
                generation: 1,
                placement: 1,
                level: FACTS_LEVEL,
            }
        }
    }

    impl LiveAgents for OneStream {
        fn facts_sources(&self, bots: &[BotId]) -> HashMap<BotId, FactsSource> {
            bots.iter().map(|bot| (*bot, Self::source())).collect()
        }

        fn watch_facts(
            &self,
            _: AgentId,
            _: u64,
            _: BotId,
            _: LiveParts,
        ) -> Result<(), WatchRefused> {
            Ok(())
        }

        fn end(&self, _: AgentId, _: PermissionEnd) -> bool {
            false
        }

        fn live(&self, _: AgentId) -> Option<LiveStream> {
            None
        }

        fn live_runs(&self) -> Vec<Runs> {
            Vec::new()
        }

        fn held(&self, _: AgentId, _: BotId) -> Option<HeldBot> {
            None
        }

        fn latest(&self, _: BotId) -> Option<LatestReport> {
            None
        }

        fn take_latest(&self, _: BotId) -> Option<LatestReport> {
            None
        }

        fn put_back_latest(&self, _: LatestReport) {}

        fn command(
            &self,
            _: AgentId,
            _: u64,
            _: BotId,
            _: Lifecycle,
        ) -> Result<(), CommandRefused> {
            Err(CommandRefused::NotHeld)
        }

        fn send_chat(
            &self,
            _: AgentId,
            _: u64,
            _: BotId,
            _: ChatRequestId,
            _: &ChatMessage,
        ) -> Result<(), CommandRefused> {
            Err(CommandRefused::NotHeld)
        }

        fn answer_session(
            &self,
            _: AgentId,
            _: u64,
            _: SessionAnswer,
        ) -> Result<(), AnswerRefused> {
            Err(AnswerRefused::NotConnected)
        }

        fn read_screen(&self, _: AgentId, _: u64, _: BotId) -> Result<ScreenWait, ScreenRefused> {
            Err(ScreenRefused::NotHeld)
        }
    }

    fn healthy(food: u8) -> LiveUpdate {
        LiveUpdate::default().with_vitals(Vitals {
            health: None,
            max_health: None,
            food: Some(Food::try_new(food).unwrap()),
        })
    }

    /// A bot of which everything is known, watched whole by session 1, on a
    /// clock that stands still.
    fn all_known() -> (ManualClock, LiveFactsService) {
        let clock = ManualClock::new(at());
        let service = LiveFactsService::new(Arc::new(clock.clone()), Arc::new(OneStream));
        service
            .watch(session(1), &[(bot(), LiveParts::ALL)])
            .unwrap();
        let place = Place::try_new(
            Position::try_new(1.0, 64.0, 1.0).unwrap(),
            0.0,
            0.0,
            "minecraft:overworld".parse().unwrap(),
        )
        .unwrap();
        let item = LiveItem::new(
            Item::new(
                "minecraft:dirt".parse().unwrap(),
                NonZeroU32::MIN,
                ItemData::new(Vec::new()),
            ),
            None,
        );
        let whole = LiveSlot::all().fold(
            healthy(20)
                .with_place(place)
                .with_held(HotbarSlot::try_from(0).unwrap()),
            |whole, slot| whole.with_slot(slot, SlotValue::Item(item.clone())),
        );
        tell(&service, whole);
        assert_eq!(items_at(&service).len(), LiveSlot::all().count());
        (clock, service)
    }

    fn tell(service: &LiveFactsService, update: LiveUpdate) {
        service.keeper().told(OneStream::source(), bot(), update);
    }

    fn item_at(value: &SlotValue) -> Option<*const LiveItem> {
        match value {
            SlotValue::Item(item) => Some(core::ptr::from_ref(item)),
            SlotValue::Empty | SlotValue::NotKnown => None,
        }
    }

    /// Where in memory each item kept of the bot is. Copying the facts puts
    /// the copy elsewhere, since the first ones still stand meanwhile.
    fn items_at(service: &LiveFactsService) -> Vec<*const LiveItem> {
        let state = service.inner.state();
        let facts = &state.bots.get(&bot()).unwrap().facts;
        LiveSlot::all()
            .filter_map(|slot| item_at(facts.slot(slot)))
            .collect()
    }

    // How much is copied is what an agent or a viewer could make the server
    // do for nothing, under the one lock. fleet-script counts allocations
    // with an allocator of its own, which only that crate may take in
    // (ADR-0040); here the kept items' places in memory say it.

    #[test]
    fn facts_told_too_fast_copy_nothing_of_what_is_kept() {
        let (_clock, service) = all_known();
        // The burst's last message that's believed.
        for food in 1..16 {
            tell(&service, healthy(food));
        }
        let before = items_at(&service);

        for food in 1..=20 {
            tell(&service, healthy(food));

            assert_eq!(items_at(&service), before, "message {food}");
        }

        let state = service.inner.state();
        let entry = state.bots.get(&bot()).unwrap();
        assert!(
            entry.lost && entry.facts.vitals().is_none(),
            "none too fast"
        );
    }

    #[test]
    fn a_sweep_and_a_renewal_copy_nothing_of_what_is_kept() {
        let (_clock, service) = all_known();
        let before = items_at(&service);

        for turn in 0..5 {
            service.sweep();
            assert_eq!(items_at(&service), before, "sweep {turn}");
            service
                .watch(session(1), &[(bot(), LiveParts::ALL)])
                .unwrap();
            assert_eq!(items_at(&service), before, "renewal {turn}");
        }
    }

    /// A session is checked once a commit, and one whose anchors moved since,
    /// as a refresh moves them, is another one to check. When a round's time
    /// is over before its end, the next begins with those it left out.
    #[test]
    fn the_sessions_checked_the_longest_ago_are_checked_first_and_each_once_a_commit() {
        let service = LiveFactsService::new(Arc::new(ManualClock::new(at())), Arc::new(OneStream));
        let vitals = LiveParts::of([LivePart::Vitals]);
        let watch = |session| service.watch(session, &[(bot(), vitals)]).unwrap();
        for n in [1, 2, 3] {
            watch(session(n));
        }
        let note = |of, commits| service.note_checked(&of, commits, |_| LiveParts::ALL);
        note(session(1), 6);
        note(session(2), 5);
        // Of nobody who watches, or not any more: no lease comes of it.
        note(session(4), 6);

        let after_a_commit = service.unchecked(7);
        let at_6 = service.unchecked(6);
        watch(session(1));
        let renewed = service.unchecked(6);
        let mut refreshed = session(1);
        refreshed.times.refreshed_at += chrono::TimeDelta::minutes(5);
        watch(refreshed);
        note(session(1), 6);
        let anchors_moved = service.unchecked(6);

        assert_eq!(after_a_commit, [session(3), session(2), session(1)]);
        assert_eq!(at_6, [session(3), session(2)]);
        assert_eq!(renewed, [session(3), session(2)]);
        assert_eq!(anchors_moved.len(), 3);
        assert!(anchors_moved.contains(&refreshed));
    }

    /// A watch judged on the rights before a commit can be set after the
    /// sweep checked its session at that commit. What it asks for beyond the
    /// watch before it was never judged there, so it is again.
    #[test]
    fn a_renewal_that_asks_for_more_is_checked_again() {
        let service = LiveFactsService::new(Arc::new(ManualClock::new(at())), Arc::new(OneStream));
        let vitals = LiveParts::of([LivePart::Vitals]);
        let wide = LiveParts::of([LivePart::Vitals, LivePart::Place]);
        let watch = |parts| service.watch(session(1), &[(bot(), parts)]).unwrap();
        watch(vitals);
        service.note_checked(&session(1), 6, |_| LiveParts::ALL);

        watch(wide);
        let wider = service.unchecked(6);
        service.note_checked(&session(1), 6, |_| LiveParts::ALL);
        watch(vitals);
        let narrower = service.unchecked(6);

        assert_eq!(wider, [session(1)]);
        assert_eq!(narrower, []);
    }

    /// What's owed to a viewer who reads slowly can be a whole inventory.
    #[test]
    fn a_renewal_copies_nothing_of_what_is_owed() {
        let (_clock, service) = all_known();
        let feed = service.feed(session(1).session_id, Duration::ZERO);
        let owed_at = || {
            let state = service.inner.state();
            let owed = state.feeds.get(&feed.id).unwrap().owed.get(&bot()).unwrap();
            owed.slots()
                .filter_map(|(_, value)| item_at(value))
                .collect::<Vec<_>>()
        };
        let before = owed_at();

        for turn in 0..5 {
            service
                .watch(session(1), &[(bot(), LiveParts::ALL)])
                .unwrap();
            assert_eq!(owed_at(), before, "renewal {turn}");
        }

        assert_eq!(before.len(), LiveSlot::all().count());
    }
}
