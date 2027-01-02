//! A bot's live view while someone watches it (Plan.md P18.9; ADR-0076), in the style of its live
//! facts ([`facts`](crate::FactsSlot), ADR-0063).
//!
//! - [`Fleet::watch_view`](crate::Fleet::watch_view) hands out a bot's [`ViewWatch`]: whoever
//!   holds it takes the picture's messages from it, says what became of each, and ends the watch
//!   by dropping it. A later watch of the same bot takes its place.
//! - **Each bot has a [`ViewSlot`],** which the supervisor keeps: a watch outlives a session and
//!   an actor, and the bot's byte budget all its watches, so that opening a page again and again
//!   costs no more than keeping it open.
//! - **A session's reader asks for the next message** every [`VIEW_PACE`], and at once behind one
//!   that was taken. While nobody watches it asks nothing, and the session keeps nothing.
//! - **Nothing piles up:** one message waits to be taken, and while it does nothing is asked for.
//!   What changes meanwhile is in the next one.
//! - **What became of a message is never guessed.** Those of a watch that ended are lost. Where
//!   nobody can say (a look that failed, a session that ended, a pause longer than the session
//!   keeps its encoder), the next look carries another number and the picture begins anew
//!   ([`ViewAsk::watch`]).
//! - **What a look makes while a message is lost is lost with it.** The session didn't know yet, so
//!   it stands behind the lost one, where a viewer would stand still. Only what begins a picture
//!   stands behind nothing.
//! - **A bot that can't be read has no picture,** never an old one: without a session and after a
//!   look that failed, whoever watches is told [`ViewNews::Nothing`].
//!
//! No line of the log and no `Debug` output here holds anything of a picture.

mod reader;
mod watch;

use core::fmt;
use core::task::Waker;
use core::time::Duration;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Utc};
use fleet_core::live_view::{ByteBudget, Draft, Fate, Radius, Ticket, ViewAsk};
use rand::rngs::StdRng;
use rand::{RngExt as _, SeedableRng as _};
use tokio::sync::watch as changes;
use tokio::time::Instant;

pub(crate) use self::reader::ViewReader;
pub use self::watch::ViewWatch;

/// How long a reader rests behind a look that brought nothing: a game tick.
pub const VIEW_PACE: Duration = Duration::from_millis(50);

/// After how long without a look the session's encoder counts as gone: fleet-mc keeps it for
/// fifteen seconds. The byte budget never holds a look back for more than four, so that's for a
/// watch that ended, or whose messages nobody took for so long.
const KEPT: Duration = Duration::from_secs(10);

/// One bot's view: who watches it, and what it may send. Clones share it.
///
/// The supervisor keeps a bot's slot and hands a clone to each of its actors.
#[derive(Clone)]
pub struct ViewSlot {
    shared: Arc<Shared>,
}

/// What a slot's clones, its watch and its reader share.
struct Shared {
    slot: Mutex<Slot>,
    /// Told when a watch begins or ends, and when a message is taken, so the reader neither
    /// misses it nor asks for it.
    changed: changes::Sender<()>,
}

/// The state of a [`ViewSlot`]. Every step on it is short and synchronous.
struct Slot {
    /// How many watches there have been: the last one's number.
    watches: u64,
    /// The last watch, while it's held.
    watched: Option<Watched>,
    /// How many readers there have been.
    readers: u64,
    /// The reader whose session is the bot's, while one runs.
    reader: Option<u64>,
    /// The number the session's encoder goes by, and when it was asked last.
    encoder: u64,
    asked: Option<Instant>,
    /// How often a message was lost, and all behind it.
    losses: u64,
    /// The messages nobody has said yet what became of, each with its size, oldest first. The
    /// encoder makes no more than [`MAX_IN_FLIGHT`](fleet_core::live_view::caps::MAX_IN_FLIGHT).
    out: Vec<(Ticket, usize)>,
    /// What became of the others, for the next look.
    fates: Vec<(Ticket, Fate)>,
    /// Whether the next look asks for a picture from its beginning.
    anew: bool,
    budget: ByteBudget,
    /// What the budget's time counts from.
    began: Instant,
    rng: StdRng,
}

/// What a [`ViewWatch`] tells.
#[derive(Debug)]
pub enum ViewNews {
    /// The picture's next message. The first of a watch, and the first behind a
    /// [`Nothing`](Self::Nothing), begins a picture.
    Message(Draft),
    /// Nothing is known of what's around the bot: a picture that was told before is void.
    Nothing,
}

/// What the watch of a slot was told last.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing at all yet.
    Silence,
    /// [`ViewNews::Nothing`].
    Nothing,
    /// A picture that has begun.
    Picture,
}

/// The watch of a slot.
struct Watched {
    radius: Radius,
    last: Last,
    /// What waits to be taken.
    waiting: Option<ViewNews>,
    waker: Option<Waker>,
}

impl Watched {
    fn put(&mut self, news: ViewNews) {
        self.last = match news {
            ViewNews::Message(_) => Last::Picture,
            ViewNews::Nothing => Last::Nothing,
        };
        self.waiting = Some(news);
        self.wake();
    }

    fn wake(&mut self) {
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

impl Drop for Watched {
    /// Whoever holds the watch hears that it ended.
    fn drop(&mut self) {
        self.wake();
    }
}

/// For whom a look asked, and what was lost by then.
#[derive(Clone, Copy)]
struct Asker {
    watch: u64,
    losses: u64,
}

/// What the reader does next.
enum Turn {
    /// Nothing, until something changes.
    Rest,
    /// Nothing for now: the bot has sent what it may.
    Wait,
    Ask(ViewAsk),
}

impl Shared {
    /// Locks the state. Every step leaves it consistent, so a poisoned lock is used as it is.
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Slot {
    /// The watch `number`, if it's still the bot's.
    fn of(&mut self, number: u64) -> Option<&mut Watched> {
        self.watched.as_mut().filter(|_| number == self.watches)
    }

    /// Who asks now.
    const fn asker(&self) -> Asker {
        Asker {
            watch: self.watches,
            losses: self.losses,
        }
    }

    /// The time the budget goes by.
    fn now(&self) -> DateTime<Utc> {
        fleet_core::time::add(DateTime::<Utc>::UNIX_EPOCH, self.began.elapsed())
    }

    /// Nobody can say any more what the session's encoder told whom: the next look is for
    /// another one, and the picture it told is void.
    fn renew(&mut self) {
        self.encoder = self.rng.random();
        self.out.clear();
        self.fates.clear();
        self.anew = false;
        if let Some(watched) = &mut self.watched
            && watched.last == Last::Picture
        {
            watched.put(ViewNews::Nothing);
        }
    }

    /// Nothing is known of what's around the bot.
    fn unknown(&mut self) {
        self.renew();
        if let Some(watched) = &mut self.watched
            && watched.last == Last::Silence
        {
            watched.put(ViewNews::Nothing);
        }
    }

    /// Every message of the watch before is lost, whatever it still says of them, and the next
    /// one begins anew.
    fn hand_over(&mut self) {
        self.drop_waiting();
        let lost = self.out.drain(..).map(|(ticket, _)| (ticket, Fate::Lost));
        self.fates.extend(lost);
        self.anew = true;
    }

    fn turn(&mut self) -> Turn {
        let now = self.now();
        if self.asked.is_some_and(|asked| asked.elapsed() > KEPT) {
            self.renew();
        }
        let Some(watched) = self.watched.as_ref().filter(|one| one.waiting.is_none()) else {
            return Turn::Rest;
        };
        if !self.budget.wait(now).is_zero() {
            return Turn::Wait;
        }
        self.asked = Some(Instant::now());
        Turn::Ask(ViewAsk {
            watch: self.encoder,
            radius: watched.radius,
            anew: core::mem::take(&mut self.anew),
            fates: core::mem::take(&mut self.fates),
        })
    }

    /// What waits is never taken.
    fn drop_waiting(&mut self) {
        let waiting = self.watched.as_mut().and_then(|one| one.waiting.take());
        if let Some(ViewNews::Message(draft)) = waiting {
            self.nobody_gets(draft.bytes().len());
        }
    }

    /// A message of `size` bytes goes nowhere, so it costs next to nothing.
    fn nobody_gets(&mut self, size: usize) {
        self.budget.deflated(size, 0);
    }

    /// A message was made for `asker`.
    fn made(&mut self, asker: Asker, draft: Draft) {
        let size = draft.bytes().len();
        let now = self.now();
        self.budget.spend(size, now);
        let ticket = draft.ticket();
        let begins = draft.place() == 0;
        let is_void = asker.losses != self.losses && !begins;
        match self.of(asker.watch) {
            Some(_) if is_void => {
                self.nobody_gets(size);
                self.fates.push((ticket, Fate::Lost));
            }
            Some(watched) if begins || watched.last == Last::Picture => {
                watched.put(ViewNews::Message(draft));
                self.out.push((ticket, size));
            }
            // The rest of a picture this watch never saw the beginning of: its own begins once
            // that one has been told.
            Some(_) => {
                self.nobody_gets(size);
                self.fates.push((ticket, Fate::Sent));
            }
            // Another watch took its place meanwhile, or nobody watches.
            None => {
                self.nobody_gets(size);
                self.fates.push((ticket, Fate::Lost));
            }
        }
    }

    /// The message `ticket` went out, `deflated` to so many bytes.
    fn sent(&mut self, ticket: Ticket, deflated: usize) {
        if let Some(at) = self.out.iter().position(|(one, _)| *one == ticket) {
            let (_, made) = self.out.remove(at);
            self.budget.deflated(made, deflated);
            self.fates.push((ticket, Fate::Sent));
        }
    }

    /// The message `ticket` never goes out, and so neither does what was made behind it.
    fn lost(&mut self, ticket: Ticket) {
        let Some(at) = self.out.iter().position(|(one, _)| *one == ticket) else {
            return;
        };
        let lost = (self.out.drain(at..)).map(|(ticket, _)| (ticket, Fate::Lost));
        self.fates.extend(lost);
        self.losses = self.losses.saturating_add(1);
        self.drop_waiting();
    }
}

impl ViewSlot {
    /// A slot nobody watches. `seed` draws the numbers its encoders begin with
    /// ([`ViewAsk::watch`]).
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        Self {
            shared: Arc::new(Shared {
                slot: Mutex::new(Slot {
                    watches: 0,
                    watched: None,
                    readers: 0,
                    reader: None,
                    encoder: rng.random(),
                    asked: None,
                    losses: 0,
                    out: Vec::new(),
                    fates: Vec::new(),
                    anew: false,
                    budget: ByteBudget::new(),
                    began: Instant::now(),
                    rng,
                }),
                changed: changes::Sender::new(()),
            }),
        }
    }

    /// Watches the bot from now on, `radius` chunks to every side, in place of the watch before
    /// it, which ends.
    #[must_use]
    pub fn watch(&self, radius: Radius) -> ViewWatch {
        let (number, before) = {
            let mut slot = self.shared.lock();
            slot.watches = slot.watches.saturating_add(1);
            slot.hand_over();
            let before = slot.watched.replace(Watched {
                radius,
                last: Last::Silence,
                waiting: None,
                waker: None,
            });
            // No session: nothing is known, and nobody else would say so.
            if slot.reader.is_none() {
                slot.unknown();
            }
            (slot.watches, before)
        };
        // Outside the lock: whoever holds it hears that it ended.
        drop(before);
        self.shared.changed.send_replace(());
        ViewWatch::new(Arc::clone(&self.shared), number)
    }

    /// Ends the bot's watch: the bot is gone.
    pub(crate) fn end(&self) {
        let before = self.shared.lock().watched.take();
        drop(before);
        self.shared.changed.send_replace(());
    }

    /// The reader of a new session of the bot's, in place of the last one's.
    pub(crate) fn reader(&self) -> ViewReader {
        let mut slot = self.shared.lock();
        slot.readers = slot.readers.saturating_add(1);
        let number = slot.readers;
        slot.reader = Some(number);
        slot.renew();
        ViewReader::new(Arc::clone(&self.shared), number)
    }
}

/// Never anything of a picture: whether someone watches.
impl fmt::Debug for ViewSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewSlot")
            .field("watched", &self.shared.lock().watched.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use fleet_core::live_view::caps::LEAST_COST;
    use fleet_core::live_view::{Dimension, Encoder};
    use fleet_testkit::mc::FakeWorld;
    use rstest::rstest;

    use super::*;

    /// A picture's beginning and a message behind it that costs more than the least.
    fn a_beginning_and_a_large_one() -> (Draft, Draft) {
        let mut encoder = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(1));
        encoder.enter(Dimension::new("overworld".parse().unwrap(), -4, 24).unwrap());
        encoder.settle();
        let world = FakeWorld::default();
        let mut drafts = (0..100).filter_map(|tick| {
            let now = DateTime::<Utc>::UNIX_EPOCH + tick * VIEW_PACE;
            let draft = encoder.next(now, &world)?;
            encoder.sent(draft.ticket());
            Some(draft)
        });
        let least = usize::try_from(2 * LEAST_COST).unwrap();
        let first = drafts.next().unwrap();
        (first, drafts.find(|one| one.bytes().len() > least).unwrap())
    }

    /// How many messages of the least cost the bot may still send.
    fn left(slot: &Slot) -> usize {
        let (mut budget, now) = (slot.budget.clone(), slot.now());
        core::iter::from_fn(|| budget.wait(now).is_zero().then(|| budget.spend(0, now))).count()
    }

    /// What keeps a message from whoever watches.
    #[derive(Debug, Clone, Copy)]
    enum Meanwhile {
        /// The one before it is lost while the look runs.
        LostBefore,
        /// It waited already.
        LostWhileItWaits,
        /// Another watch begins while the look runs.
        AnotherWatch,
        AnotherWatchWhileItWaits,
    }

    #[rstest]
    #[tokio::test(start_paused = true)]
    async fn what_nobody_gets_costs_next_to_nothing(
        #[values(
            Meanwhile::LostBefore,
            Meanwhile::LostWhileItWaits,
            Meanwhile::AnotherWatch,
            Meanwhile::AnotherWatchWhileItWaits
        )]
        meanwhile: Meanwhile,
    ) {
        let (first, large) = a_beginning_and_a_large_one();
        let slot = ViewSlot::new(1);
        let _reader = slot.reader();
        let mut watch = slot.watch(Radius::One);
        let asked = || slot.shared.lock().asker();
        let made = |asker, draft| slot.shared.lock().made(asker, draft);
        let before = asked();
        let lost = first.ticket();
        made(before, first);
        let taken = watch.next().await;
        let full = left(&slot.shared.lock());

        let _other = match meanwhile {
            Meanwhile::LostBefore => {
                watch.lost(lost);
                made(before, large);
                None
            }
            Meanwhile::LostWhileItWaits => {
                made(before, large);
                watch.lost(lost);
                None
            }
            Meanwhile::AnotherWatch => {
                let other = slot.watch(Radius::One);
                made(before, large);
                Some(other)
            }
            Meanwhile::AnotherWatchWhileItWaits => {
                made(before, large);
                Some(slot.watch(Radius::One))
            }
        };

        assert!(matches!(taken, Some(ViewNews::Message(_))));
        assert_eq!(left(&slot.shared.lock()), full - 1);
        let waits = |slot: &Slot| {
            slot.watched
                .as_ref()
                .is_some_and(|one| one.waiting.is_some())
        };
        assert!(!waits(&slot.shared.lock()));
    }

    /// The last session's reader may still run when the next one's begins: what it ends with is
    /// no word about the new one.
    #[tokio::test]
    async fn a_new_reader_takes_over_from_one_that_still_runs() {
        let slot = ViewSlot::new(1);
        let _watch = slot.watch(Radius::One);
        let number = || slot.shared.lock().encoder;

        let last = slot.reader();
        let before = number();
        let _next = slot.reader();
        let after = number();
        drop(last);

        assert_ne!(before, after);
        assert_eq!(number(), after);
        assert!(slot.shared.lock().reader.is_some());
    }
}
