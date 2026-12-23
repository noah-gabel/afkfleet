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
//! - **A bot that can't be read has no facts,** never old ones: without a
//!   session, after a look that failed, and [`FACTS_PATIENCE`] into one that
//!   doesn't answer, what was told is forgotten, until a look answers.
//!
//! No line of the log and no `Debug` output here holds a fact: only parts and
//! errors.

mod watch;

use core::fmt;
use core::time::Duration;

use fleet_core::live::LiveParts;

pub use watch::FactsWatch;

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
pub struct FactsSlot;

impl FactsSlot {
    /// A slot nobody watches.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Watches `parts` of the bot from now on, in place of the watch before
    /// it, which ends. No part watches nothing: the watch it returns has
    /// ended.
    ///
    /// Its first update names `parts` as forgotten and holds them whole, as
    /// far as the bot knows them; without a session it comes at once.
    #[must_use]
    pub fn watch(&self, parts: LiveParts) -> FactsWatch {
        FactsWatch::new(parts)
    }
}

/// Never a fact: whether someone watches, and which parts.
impl fmt::Debug for FactsSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactsSlot").finish_non_exhaustive()
    }
}
