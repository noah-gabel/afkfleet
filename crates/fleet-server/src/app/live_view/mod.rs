//! The bots' live views on the server: who watches, what the agents are asked
//! for, and what they sent, on its way to the viewers (Plan.md P18.9;
//! ADR-0081).
//!
//! Nothing here is stored or read: a message goes out as it came in, still
//! deflated. It all lives in memory, for as long as somebody watches.
//!
//! - **A place** (`places.rs`) is what somebody needs to watch: one a person,
//!   and no more of them than the bounds allow. [`LiveViewService::reserve`]
//!   gives one with its ticket, and [`LiveViewService::open`] opens it once.
//! - **A seat** ([`LiveViewSeat`]) is an open view, which its socket holds.
//!   Dropping it frees the place, and with a bot's last seat its agent hears
//!   that nobody watches. The service can end a seat too: when its person
//!   opens another view, or the bot moves to an agent that can't send one or
//!   has no room. Its place is free then, whatever its socket still does.
//! - **The agent** (`bot.rs`) is asked for a view once somebody's socket is
//!   open, and for a new picture whenever a viewer can't go on without one:
//!   at most every [`ASK_EVERY`], with a number that rises over all bots and
//!   streams. What can't be asked now is asked by the sweep (`sweep.rs`).
//! - **The messages** (`ring.rs`) wait for nobody. A viewer who was overtaken
//!   goes on where a picture begins, and holds up neither another one nor the
//!   agent's stream.
//! - **The owner's line** (`names.rs`) says who watches, and [`OwnersLine`]
//!   tells it on the owner's own sockets.
//!
//! # Bounds
//! - 1 view a person, [`LIVE_VIEW_MAX_VIEWERS`] a bot, and as many watched
//!   bots at once on an agent as its hello names.
//! - As many watched bots and viewers on the server as `[live_view]` says: 16
//!   and 32 by default.
//! - **Memory, with the defaults: 36 MB at the worst.** A bot has 1 MiB of
//!   messages and a quarter that isn't whole yet (20 MiB for 16 bots). A
//!   viewer has one message on its way out and one in the socket's buffer, a
//!   quarter each (16 MiB for 32).
//! - What an agent sends of one bot is taken at twice an honest one's pace.
//!   What comes faster is lost, and its viewers wait for a new picture.
//!
//! # Locks
//! One lock holds it all. It's never held across an await, no frame is sent
//! under it, and it's always taken before the registry's: the registry tells
//! the service what happened ([`ViewKeeper`]) only once it let go of its own.
//!
//! No line here holds a byte of a message, a name or a place.
//!
//! [`LIVE_VIEW_MAX_VIEWERS`]: fleet_api_types::live_view::LIVE_VIEW_MAX_VIEWERS

use core::fmt;
use core::time::Duration;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fleet_api_types::live_view::{LIVE_VIEW_TICKET_MAX_SECS, LiveViewClose, LiveViewRefusal};
use fleet_core::account::Edition;
use fleet_core::id::{BotId, UserId};
use fleet_core::system::Clock;
use fleet_proto::control::{VIEWS_LEVEL, ViewAsk, ViewPart, ViewStatus};
use secrecy::SecretString;
use tracing::debug;

use self::bot::{Signal, Taken, Watched};
use self::names::{LINGERS, Names};
use self::pace::{Moment, Timeline};
use self::places::{NoPlace, Places};
use super::events::EventBus;
use crate::config::LiveViewConfig;
use crate::ports::live_agents::WatchRefused;
use crate::ports::live_view::{ViewAgents, ViewKeeper, ViewSource};
use crate::ports::tokens::{MintTokenError, TokenKind, Tokens};

mod bot;
mod names;
mod owners_line;
mod pace;
mod places;
mod ring;
mod sweep;

pub use self::bot::{Frame, Standing};
pub use self::owners_line::OwnersLine;
pub use self::places::{Holder, ViewTicketRefusal};
pub use self::ring::ViewBytes;
pub use self::sweep::{LiveViewSweep, SWEEP_INTERVAL};

/// The shortest gap between two asks for a picture of one bot on one stream.
/// The agent paces its beginnings itself; this keeps what the server sends it
/// few.
pub const ASK_EVERY: Duration = Duration::from_secs(5);

/// A place with its ticket.
#[derive(Debug)]
pub struct Reserved {
    /// The ticket's text, for the client only.
    pub ticket: SecretString,
    /// Its seconds left.
    pub expires_in: u32,
}

/// Why there's no ticket.
#[derive(Debug, thiserror::Error)]
pub enum ReserveError {
    /// The bot can't be watched now, for this reason.
    #[error("the live view was refused: {0:?}")]
    Refused(LiveViewRefusal),
    /// The ticket couldn't be minted.
    #[error("the live view's ticket couldn't be minted")]
    Mint(#[from] MintTokenError),
}

/// The live views; clones share them. See the [module docs](self).
#[derive(Clone)]
pub struct LiveViewService {
    inner: Arc<Inner>,
}

/// Counts alone.
impl fmt::Debug for LiveViewService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

/// What the clones share, and what the registry tells.
struct Inner {
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn Tokens>,
    agents: Arc<dyn ViewAgents>,
    bus: EventBus,
    state: Mutex<State>,
}

/// Counts alone.
impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state();
        let (reserved, open) = state.places.count();
        f.debug_struct("LiveViewService")
            .field("reserved", &reserved)
            .field("open", &open)
            .field("bots", &state.bots.len())
            .finish_non_exhaustive()
    }
}

/// Everything behind the one lock.
struct State {
    time: Timeline,
    places: Places,
    /// The bots somebody watches, those whose agent has still to hear that
    /// nobody does any more, and those asked for a picture a moment ago.
    bots: HashMap<BotId, Watched>,
    names: Names,
    /// The last ask's number, over every bot and stream.
    asks: Option<ViewAsk>,
}

/// What `state`'s lock held back until it's released: the bots whose watchers
/// changed.
#[derive(Default)]
struct News(BTreeSet<BotId>);

impl News {
    fn of(&mut self, bot: BotId, changed: bool) {
        if changed {
            self.0.insert(bot);
        }
    }
}

impl Inner {
    /// Locks the state. Each change to it is whole before anything can panic,
    /// so a poisoned lock is used as it is.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state now, and then tells the owners' sockets whose
    /// watchers changed.
    fn change<T>(&self, change: impl FnOnce(&mut State, &mut News, Moment) -> T) -> T {
        let mut news = News::default();
        let mut state = self.state();
        let now = state.time.read(self.clock.now());
        let changed = change(&mut state, &mut news, now);
        drop(state);
        for bot in news.0 {
            self.bus.watchers(bot);
        }
        changed
    }

    /// Brings what the agents are asked for in line with who watches `bots`
    /// and where they run now.
    fn align(&self, state: &mut State, news: &mut News, bots: &[BotId], now: Moment) {
        let sources = self.agents.view_sources(bots);
        for &bot in bots {
            self.align_one(state, news, bot, sources.get(&bot).copied(), now);
        }
    }

    /// [`align`](Self::align) for `bot`, whose view comes from `source` now.
    fn align_one(
        &self,
        state: &mut State,
        news: &mut News,
        bot: BotId,
        source: Option<ViewSource>,
        now: Moment,
    ) {
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        if entry.source() != source {
            // That stream ended or let the bot go, and its watch with it.
            entry.unwatched();
        }
        if !entry.is_watched() {
            if let Some(source) = entry.source()
                && self.tell(&source, bot, None) != Err(WatchRefused::Busy)
            {
                entry.unwatched();
            }
            // Kept while its agent has still to hear it, and for as long as an
            // ask holds the next one back.
            let asked = entry
                .last_asked()
                .is_some_and(|at| now.since(at) < ASK_EVERY);
            if entry.source().is_none() && !asked {
                state.bots.remove(&bot);
            }
            return;
        }
        let Some(source) = source else {
            return;
        };
        match room(&state.bots, bot, &source) {
            Ok(Room::Now) => self.ask(state, bot, source, now),
            // The sweep tells the agent first that it may let the other go.
            Ok(Room::Soon) => {}
            Err(why) => end_all(state, news, bot, why),
        }
    }

    /// Asks `source` for a picture of `bot`, if one is needed and may be asked
    /// for at `now`. What can't be sent is tried again by the sweep.
    fn ask(&self, state: &mut State, bot: BotId, source: ViewSource, now: Moment) {
        let Some(entry) = state.bots.get_mut(&bot) else {
            return;
        };
        let too_soon = entry
            .asked(source)
            .is_some_and(|at| now.since(at) < ASK_EVERY);
        if !entry.needs_picture() || too_soon {
            return;
        }
        let ask = state.asks.map_or(ViewAsk::FIRST, ViewAsk::next);
        if self.tell(&source, bot, Some(ask)).is_ok() {
            state.asks = Some(ask);
            entry.sent(source, now);
        }
    }

    /// Tells `source`'s agent about `bot`'s view, and the log why that didn't
    /// go.
    fn tell(
        &self,
        source: &ViewSource,
        bot: BotId,
        ask: Option<ViewAsk>,
    ) -> Result<(), WatchRefused> {
        let told = self.agents.watch_view(source, bot, ask);
        if let Err(refused) = told {
            debug!(
                bot_id = %bot,
                agent_id = %source.agent,
                reason = %refused,
                "a watch of a bot's live view wasn't sent"
            );
        }
        told
    }

    /// Ends viewer `number`'s view of `holder.bot`, which their socket ended:
    /// `comes_back` when it was only lost.
    fn leave(&self, holder: &Holder, number: u64, comes_back: bool) {
        self.change(|state, news, now| {
            let Some(entry) = state.bots.get_mut(&holder.bot) else {
                return;
            };
            // Gone already when the service ended it: then its place may be
            // another view's by now.
            if entry.leave(number).is_none() {
                return;
            }
            state.places.free(holder.user, number);
            let lingers = comes_back.then(|| now.after(LINGERS));
            let changed = state.names.leaves(holder.bot, holder.user, lingers);
            news.of(holder.bot, changed);
            self.align(state, news, &[holder.bot], now);
        });
    }

    /// Takes what `take` does with the bot's entry, and says once when that
    /// tore its picture.
    fn take(
        &self,
        source: ViewSource,
        bot: BotId,
        take: impl FnOnce(&mut Watched, Moment) -> Taken,
    ) {
        let taken = self.change(|state, _, now| {
            state
                .bots
                .get_mut(&bot)
                .map_or(Taken::Fine, |entry| take(entry, now))
        });
        if taken == Taken::Torn {
            debug!(
                bot_id = %bot,
                agent_id = %source.agent,
                "a part of a bot's live view came too fast, or was of no message: its viewers wait for a new picture"
            );
        }
    }
}

/// When an agent has room for a bot's view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
    Now,
    /// Once it heard that nobody watches another bot any more.
    Soon,
}

/// Whether `source` has room for `bot`'s view beside the other `bots` it was
/// asked for.
///
/// # Errors
/// What a viewer's close says where it can't send one.
fn room(
    bots: &HashMap<BotId, Watched>,
    bot: BotId,
    source: &ViewSource,
) -> Result<Room, LiveViewClose> {
    if source.support.level < VIEWS_LEVEL {
        return Err(LiveViewClose::AgentTooOld);
    }
    let asked = || {
        bots.iter()
            .filter(|(other, _)| **other != bot)
            .filter(|(_, entry)| {
                entry
                    .source()
                    .is_some_and(|other| other.shares_its_stream(source))
            })
    };
    let watched = asked().filter(|(_, entry)| entry.is_watched()).count();
    if watched >= at_once(source) {
        Err(LiveViewClose::MachineFull)
    } else if asked().count() >= at_once(source) {
        Ok(Room::Soon)
    } else {
        Ok(Room::Now)
    }
}

/// How many bots' views `source`'s agent sends at once.
fn at_once(source: &ViewSource) -> usize {
    usize::try_from(source.support.at_once).unwrap_or(usize::MAX)
}

/// Ends every view of `bot` for `why`.
fn end_all(state: &mut State, news: &mut News, bot: BotId, why: LiveViewClose) {
    let Some(entry) = state.bots.get_mut(&bot) else {
        return;
    };
    for number in entry.numbers() {
        if let Some(holder) = entry.end(number, why) {
            state.places.free(holder.user, number);
            news.of(bot, state.names.leaves(bot, holder.user, None));
        }
    }
}

impl ViewKeeper for Inner {
    fn moved(&self, bots: &[BotId]) {
        self.change(|state, news, now| {
            let watched: Vec<BotId> = bots
                .iter()
                .copied()
                .filter(|bot| state.bots.contains_key(bot))
                .collect();
            if !watched.is_empty() {
                self.align(state, news, &watched, now);
            }
        });
    }

    fn part(&self, source: ViewSource, part: ViewPart) {
        self.take(source, part.bot_id, |entry, now| {
            entry.part(source, part, now)
        });
    }

    fn status(&self, source: ViewSource, status: ViewStatus) {
        self.take(source, status.bot_id, |entry, now| {
            entry.status(source, status, now)
        });
    }
}

impl LiveViewService {
    /// Nobody watches yet. It's timed on `clock`, mints its tickets with
    /// `tokens`, asks the bots' streams through `agents`, which must tell
    /// [`keeper`](Self::keeper) what happens, and tells `bus` whose watchers
    /// changed.
    #[must_use]
    pub fn new(
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn Tokens>,
        agents: Arc<dyn ViewAgents>,
        bus: EventBus,
        bounds: LiveViewConfig,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                clock,
                tokens,
                agents,
                bus,
                state: Mutex::new(State {
                    time: Timeline::default(),
                    places: Places::new(bounds),
                    bots: HashMap::new(),
                    names: Names::default(),
                    asks: None,
                }),
            }),
        }
    }

    /// Whom the registry tells what the streams sent, and where a bot went.
    #[must_use]
    pub fn keeper(&self) -> Arc<dyn ViewKeeper> {
        Arc::clone(&self.inner) as Arc<dyn ViewKeeper>
    }

    /// Gives `holder` a place and the ticket that opens it, in place of the one
    /// they have: an open view it ends is told so, and its ticket opens nothing
    /// any more. The caller has checked that they may watch the bot, whose
    /// account plays `edition`.
    ///
    /// # Errors
    /// [`ReserveError`], and nothing changed. The first reason of these counts:
    /// a Bedrock bot; an agent that can't send a view; the person's place in
    /// another session, unless they `take_over`; and any bound that's reached.
    pub fn reserve(
        &self,
        holder: Holder,
        edition: Edition,
        take_over: bool,
    ) -> Result<Reserved, ReserveError> {
        if edition == Edition::Bedrock {
            return Err(ReserveError::Refused(LiveViewRefusal::Bedrock));
        }
        // Minted outside the lock: it reads the random source.
        let minted = self.inner.tokens.mint(TokenKind::LiveViewTicket)?;
        self.inner
            .change(|state, news, now| {
                state.places.expire(now);
                self.has_room(state, &holder, take_over)?;
                if let Some(replaced) = state.places.reserve(holder, minted.hash, now) {
                    let before = replaced.holder;
                    if let Some(entry) = state.bots.get_mut(&before.bot) {
                        entry.end(replaced.number, LiveViewClose::TakenOver);
                    }
                    // They come back to the same bot, or leave it for another.
                    let lingers = (before.bot == holder.bot).then(|| now.after(LINGERS));
                    let changed = state.names.leaves(before.bot, before.user, lingers);
                    news.of(before.bot, changed);
                    self.inner.align(state, news, &[before.bot], now);
                }
                Ok(())
            })
            .map_err(ReserveError::Refused)?;
        Ok(Reserved {
            ticket: minted.token,
            expires_in: LIVE_VIEW_TICKET_MAX_SECS,
        })
    }

    /// Whether `holder` may have a place now.
    fn has_room(
        &self,
        state: &State,
        holder: &Holder,
        take_over: bool,
    ) -> Result<(), LiveViewRefusal> {
        let mut bots = state.places.bots_beside(holder.user);
        bots.remove(&holder.bot);
        let mut asked: Vec<BotId> = bots.into_iter().collect();
        asked.push(holder.bot);
        let sources = self.inner.agents.view_sources(&asked);
        let source = sources.get(&holder.bot);
        if source.is_some_and(|source| source.support.level < VIEWS_LEVEL) {
            return Err(LiveViewRefusal::AgentTooOld);
        }
        state
            .places
            .may_have(holder, take_over)
            .map_err(|refused| match refused {
                NoPlace::Elsewhere => LiveViewRefusal::Elsewhere,
                NoPlace::Full => LiveViewRefusal::MachineFull,
            })?;
        let full = source.is_some_and(|source| {
            let others = sources
                .iter()
                .filter(|(bot, other)| **bot != holder.bot && other.shares_its_stream(source));
            others.count() >= at_once(source)
        });
        if full {
            return Err(LiveViewRefusal::MachineFull);
        }
        Ok(())
    }

    /// Opens the place the ticket `presented` was given for, if `holder` is who
    /// it's for. The ticket is gone afterwards, whatever the answer.
    ///
    /// # Errors
    /// [`ViewTicketRefusal`].
    pub fn open(&self, presented: &str, holder: Holder) -> Result<LiveViewSeat, ViewTicketRefusal> {
        let ticket = self
            .inner
            .tokens
            .hash_presented(TokenKind::LiveViewTicket, presented)
            .ok_or(ViewTicketRefusal::Malformed)?;
        self.inner.change(|state, news, now| {
            let number = state.places.open(&ticket, &holder, now)?;
            let entry = state.bots.entry(holder.bot).or_insert_with(Watched::new);
            let signal = entry.join(number, holder);
            self.inner.align(state, news, &[holder.bot], now);
            Ok(LiveViewSeat {
                inner: Arc::clone(&self.inner),
                holder,
                number,
                signal,
                shown: false,
                comes_back: true,
            })
        })
    }

    /// Who is named as watching `bot` now: first those who do, then those whose
    /// socket was lost a moment ago. What to tell whom is [`OwnersLine`]'s.
    #[must_use]
    pub fn watchers(&self, bot: BotId) -> Vec<UserId> {
        self.inner.state().names.of(bot)
    }

    /// Looks everything over: frees the places whose tickets are over, takes
    /// off the names that are, and asks every stream whatever it isn't asked
    /// yet.
    pub fn sweep(&self) {
        self.inner.change(|state, news, now| {
            state.places.expire(now);
            news.0.extend(state.names.over(now));
            let bots: Vec<BotId> = state.bots.keys().copied().collect();
            if !bots.is_empty() {
                self.inner.align(state, news, &bots, now);
            }
        });
    }
}

/// An open view: what its socket is sent, and the place it holds. Dropping it
/// frees the place.
pub struct LiveViewSeat {
    inner: Arc<Inner>,
    holder: Holder,
    number: u64,
    signal: Arc<Signal>,
    /// Whether its person was sent a picture.
    shown: bool,
    /// Whether they may come back, if the seat is dropped now.
    comes_back: bool,
}

/// Whose it is, and nothing of what it shows.
impl fmt::Debug for LiveViewSeat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveViewSeat")
            .field("holder", &self.holder)
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

impl LiveViewSeat {
    /// Whose it is, and for which bot.
    #[must_use]
    pub const fn holder(&self) -> &Holder {
        &self.holder
    }

    /// Makes the next frame, if there is one. It counts as sent, and holds
    /// nothing that came later.
    ///
    /// # Errors
    /// Why the service ends the view.
    pub fn make(&mut self) -> Result<Option<Frame>, LiveViewClose> {
        if let Some(why) = self.signal.why.get() {
            return Err(*why);
        }
        self.inner.change(|state, _, now| {
            state
                .bots
                .get_mut(&self.holder.bot)
                .map_or(Ok(None), |entry| entry.make(self.number, now))
        })
    }

    /// The person is about to be sent a message of the view: from here on
    /// they're named to the bot's owner.
    pub fn shows(&mut self) {
        if core::mem::replace(&mut self.shown, true) {
            return;
        }
        let Holder { bot, user, .. } = self.holder;
        self.inner.change(|state, news, _| {
            // Not for a view that ended meanwhile, which nobody would take off.
            let open = state
                .bots
                .get(&bot)
                .is_some_and(|entry| entry.viewer(self.number).is_some());
            news.of(bot, open && state.names.watches(bot, user));
        });
    }

    /// The viewer needs a new picture. Heard a few times a minute, and sent as
    /// soon as the bot's agent may be asked again.
    pub fn ask(&self) {
        let bot = self.holder.bot;
        self.inner.change(|state, news, now| {
            let heard = state
                .bots
                .get_mut(&bot)
                .is_some_and(|entry| entry.ask(self.number, now));
            if heard {
                self.inner.align(state, news, &[bot], now);
            }
        });
    }

    /// Waits until there may be another frame. Cancel-safe: what came while
    /// nobody waited ends the next wait at once.
    pub async fn woken(&self) {
        self.signal.woken.notified().await;
    }

    /// Waits until the service ended the view. Cancel-safe.
    pub async fn ended(&self) -> LiveViewClose {
        self.signal.over.cancelled().await;
        // Set before the token is cancelled.
        self.signal
            .why
            .get()
            .copied()
            .unwrap_or(LiveViewClose::Busy)
    }

    /// The view is over for good: its person doesn't come back by themselves,
    /// so the owner stops reading their name at once.
    pub const fn gone(&mut self) {
        self.comes_back = false;
    }
}

impl Drop for LiveViewSeat {
    fn drop(&mut self) {
        self.inner.leave(&self.holder, self.number, self.comes_back);
    }
}

#[cfg(test)]
mod tests;
