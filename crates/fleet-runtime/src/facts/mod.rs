//! A bot's live facts while someone watches it (Plan.md P18.7; ADR-0063).
//!
//! - [`Fleet::watch_facts`](crate::Fleet::watch_facts) names the parts of one
//!   bot to watch and hands out its [`FactsWatch`]: whoever holds it takes
//!   the updates from it, and dropping it ends the watch. A later watch of
//!   the same bot takes its place.
//! - **Each bot has a [`FactsSlot`],** which the supervisor keeps, as it
//!   keeps the bot's chat bucket: the current watch, what that watch has been
//!   told, and the one update that waits for it. So a watch outlives a
//!   session and an actor, and ends with the bot's removal.
//! - **A session's reader looks at the bot** every [`FACTS_PACE`], on a task
//!   of the bot's actor that ends with the session's token, and tells the slot
//!   what it saw. The slot keeps what differs. While nobody watches, the
//!   reader reads nothing.
//! - **Nothing waits for a viewer, and nothing is dropped:** an update that
//!   isn't taken yet takes the next one in (`LiveUpdate::merge`), so what
//!   waits is never more than one bot's facts, whatever its server does.
//! - **A part is forgotten only while nothing of it is known:** a slot that
//!   stops being known is told alone, and a part that's known again before
//!   its loss was told is told whole instead (`Told::tell`).
//! - **A bot that can't be read has no facts,** never old ones: without a
//!   session, after a look that failed, and [`FACTS_PATIENCE`] into one that
//!   doesn't answer, every part that was known is forgotten, until a look answers.
//!
//! No line of the log and no `Debug` output here holds a fact: only parts and
//! errors.

mod reader;
mod told;
mod watch;

use core::fmt;
use core::time::Duration;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fleet_core::live::{LiveFacts, LivePart, LiveParts};
use tokio::sync::watch as changes;
use tokio::time::Instant;

pub(crate) use self::reader::FactsReader;
use self::told::Told;
pub use self::watch::FactsWatch;

/// How long a reader rests between a look's answer and the next look.
///
/// With [`FACTS_PATIENCE`] it stays under a second, so whatever changed is on
/// its way within one, or said to be not known.
pub const FACTS_PACE: Duration = Duration::from_millis(400);

/// How long a look may take before the bot's facts count as not known. The
/// look itself runs on, one at a time a bot, until the session answers it.
pub const FACTS_PATIENCE: Duration = Duration::from_millis(500);

/// One bot's watch and what it's told (ADR-0063, F8): see the module's docs.
/// Clones share it.
///
/// The supervisor keeps a bot's slot and hands a clone to each of its actors.
#[derive(Clone, Default)]
pub struct FactsSlot {
    shared: Arc<Shared>,
}

/// What a slot's clones, its watch and its reader share.
#[derive(Default)]
struct Shared {
    slot: Mutex<Slot>,
    /// Told when a watch begins or ends, so the reader neither misses it nor
    /// asks for it.
    changed: changes::Sender<()>,
}

/// The state of a [`FactsSlot`]. Every step on it is short and synchronous.
#[derive(Default)]
struct Slot {
    /// How many watches there have been: the last one's number.
    watches: u64,
    /// The last watch, while it's held.
    watched: Option<Told>,
    /// How many readers there have been.
    readers: u64,
    /// The reader whose session is the bot's, while one runs.
    reader: Option<u64>,
    /// When the bot's next message may go, over all its watches (F3).
    next_message: Option<Instant>,
}

impl Shared {
    /// Locks the state. Every step leaves it consistent, so a poisoned lock
    /// is used as it is.
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Slot {
    /// What the watch `number` is told, if it's still the bot's.
    fn told(&mut self, number: u64) -> Option<&mut Told> {
        self.watched.as_mut().filter(|_| number == self.watches)
    }

    /// Tells whoever watches that nothing of the bot is known.
    fn unknown(&mut self) {
        if let Some(told) = &mut self.watched {
            told.tell(LiveFacts::new());
        }
    }
}

impl FactsSlot {
    /// A slot nobody watches.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Watches `parts` of the bot from now on, in place of the watch before
    /// it, which ends. No part watches nothing: the watch it returns has
    /// ended.
    ///
    /// Its first update is the watch's answer: `parts` whole
    /// (`LiveFacts::whole`), as forgotten where nothing is known. Without a
    /// session it comes at once.
    #[must_use]
    pub fn watch(&self, parts: LiveParts) -> FactsWatch {
        let (number, before) = {
            let mut slot = self.shared.lock();
            slot.watches = slot.watches.saturating_add(1);
            let watched = (!parts.is_empty()).then(|| Told::new(parts));
            let before = core::mem::replace(&mut slot.watched, watched);
            // No session: nothing is known, and nobody else would say so. A
            // reader says it with what it sees, in one update.
            if slot.reader.is_none() {
                slot.unknown();
            }
            (slot.watches, before)
        };
        // Outside the lock: whoever holds it hears that it ended.
        drop(before);
        self.shared.changed.send_replace(());
        FactsWatch::new(Arc::clone(&self.shared), number, parts)
    }

    /// Ends the bot's watch: the bot is gone, and its watch is told nothing
    /// more.
    pub(crate) fn end(&self) {
        let before = self.shared.lock().watched.take();
        drop(before);
        self.shared.changed.send_replace(());
    }

    /// The reader of a new session of the bot's, in place of the last one's:
    /// what that one saw is of a world the bot has left.
    pub(crate) fn reader(&self) -> FactsReader {
        let mut slot = self.shared.lock();
        let number = slot.readers.saturating_add(1);
        slot.readers = number;
        if slot.reader.replace(number).is_some() {
            slot.unknown();
        }
        FactsReader::new(Arc::clone(&self.shared), number)
    }
}

/// Never a fact: whether someone watches, and which parts.
impl fmt::Debug for FactsSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slot = self.shared.lock();
        f.debug_struct("FactsSlot")
            .field(
                "watched",
                &slot.watched.as_ref().map(|told| named(told.parts())),
            )
            .finish_non_exhaustive()
    }
}

/// `parts` by their names, for the `Debug` output here.
fn named(parts: LiveParts) -> Vec<LivePart> {
    parts.iter().collect()
}
