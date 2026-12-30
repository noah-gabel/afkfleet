//! [`HangNotes`]: what the fleet notes of its bots' hangs, and how an agent
//! keeps it over its own restarts (Plan.md P18.49).
//!
//! A session that hung can end the whole agent: its thread can't be stopped,
//! and an agent with too many of those exits and is started again. The bots'
//! counts would be lost with it, so every hang is noted outside the actors,
//! and an agent that starts again hands its fleet the notes of its last run.
//!
//! 1. **An actor notes** what [`HangNote::of`] says of its bot's new state,
//!    before anything is told or done about the change. Where someone keeps
//!    the notes, it waits until this one is kept, at most [`KEEP_TIMEOUT`]:
//!    after that the bot goes on all the same.
//! 2. **A run takes the last one's notes on** as of its start
//!    ([`HangNote::as_of`]), and has them kept so.
//! 3. **The supervisor reads** a bot's note when the bot is given to it and
//!    nothing else says where it starts, and forgets it once the bot is
//!    removed.
//! 4. **A [`HangKeeper`]** is whoever writes the notes down, one at a time:
//!    the managed agent, into a file. Without one the notes last as long as
//!    the fleet, and nobody waits.

use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use fleet_core::bot::HangNote;
use fleet_core::id::BotId;
use tokio::sync::watch;
use tracing::warn;

/// How long an actor waits for its note to be kept. A write to a disk takes
/// milliseconds; a bot whose agent's disk hangs still goes on.
const KEEP_TIMEOUT: Duration = Duration::from_secs(2);

/// What's noted of the bots' hangs, by bot. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct HangNotes(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    book: watch::Sender<Book>,
    /// The last version its keeper is done with; `None` while there's none.
    kept: watch::Sender<Option<u64>>,
}

/// The notes at one version: every change makes the next.
#[derive(Debug, Clone, Default)]
struct Book {
    version: u64,
    notes: BTreeMap<BotId, HangNote>,
}

impl HangNotes {
    /// The notes of an earlier run, taken on at `now`. What that changes of
    /// them is to be kept: a hang set back from the future would otherwise
    /// be set back again by every run, and never be over.
    #[must_use]
    pub fn new(earlier: &BTreeMap<BotId, HangNote>, now: DateTime<Utc>) -> Self {
        let notes: BTreeMap<_, _> = earlier
            .iter()
            .map(|(&bot, note)| (bot, note.as_of(now)))
            .filter(|&(_, note)| note != HangNote::NOTHING)
            .collect();
        // Version 0 is what is kept already.
        let version = u64::from(notes != *earlier);
        Self(Arc::new(Shared {
            book: watch::Sender::new(Book { version, notes }),
            kept: watch::Sender::new(None),
        }))
    }

    /// What's noted of `bot`.
    #[must_use]
    pub fn of(&self, bot: BotId) -> HangNote {
        let book = self.0.book.borrow();
        book.notes.get(&bot).copied().unwrap_or_default()
    }

    /// Notes `note` of `bot`, and waits until that is kept; see the
    /// [module docs](self).
    pub(crate) async fn note(&self, bot: BotId, note: HangNote) {
        let Some(version) = self.change(|notes| {
            if note == HangNote::NOTHING {
                notes.remove(&bot).is_some()
            } else {
                notes.insert(bot, note) != Some(note)
            }
        }) else {
            return;
        };
        let mut kept = self.0.kept.subscribe();
        let kept = kept.wait_for(|kept| kept.is_none_or(|kept| kept >= version));
        if tokio::time::timeout(KEEP_TIMEOUT, kept).await.is_err() {
            warn!(
                bot_id = %bot,
                "the note of the bot's hangs wasn't kept in time; the bot goes on, and an agent that starts again may go on from an earlier note"
            );
        }
    }

    /// Forgets `bot`, without waiting: what an earlier write still holds of
    /// it is gone with the next one.
    pub fn forget(&self, bot: BotId) {
        self.change(|notes| notes.remove(&bot).is_some());
    }

    /// Forgets every bot but `bots`, as [`forget`](Self::forget) does.
    pub fn retain(&self, bots: impl Fn(BotId) -> bool) {
        self.change(|notes| {
            let before = notes.len();
            notes.retain(|&bot, _| bots(bot));
            notes.len() != before
        });
    }

    /// Applies `change`, which says whether it changed anything: the version
    /// it made, if so.
    fn change(&self, change: impl FnOnce(&mut BTreeMap<BotId, HangNote>) -> bool) -> Option<u64> {
        let mut version = None;
        self.0.book.send_if_modified(|book| {
            let changed = change(&mut book.notes);
            if changed {
                book.version = book.version.saturating_add(1);
                version = Some(book.version);
            }
            changed
        });
        version
    }

    /// Whoever keeps the notes from now on: one at a time. The notes of the
    /// earlier run are kept already, as far as the start changed nothing of
    /// them.
    #[must_use]
    pub fn keeper(&self) -> HangKeeper {
        let done = 0;
        self.0.kept.send_replace(Some(done));
        HangKeeper {
            book: self.0.book.subscribe(),
            notes: self.clone(),
            done,
        }
    }
}

/// Keeps a fleet's notes: takes them as they change and says when they are
/// kept. Once it's dropped, nobody waits for it any more.
#[derive(Debug)]
pub struct HangKeeper {
    notes: HangNotes,
    book: watch::Receiver<Book>,
    /// The last version it's done with.
    done: u64,
}

impl HangKeeper {
    /// Waits for notes that aren't kept yet, and returns all there are.
    ///
    /// Cancel-safe: notes that weren't returned are returned by the next call.
    pub async fn changed(&mut self) -> Unkept {
        let done = self.done;
        let unkept = self.book.wait_for(|book| book.version > done).await;
        match unkept.map(|book| book.clone()) {
            Ok(Book { version, notes }) => Unkept { version, notes },
            // Never: the keeper holds the notes, and their sender with them.
            Err(_) => core::future::pending().await,
        }
    }

    /// `notes` are kept, or can't be: whoever waited for them goes on.
    pub fn done(&mut self, notes: &Unkept) {
        self.done = notes.version;
        self.notes.0.kept.send_replace(Some(notes.version));
    }
}

impl Drop for HangKeeper {
    fn drop(&mut self) {
        self.notes.0.kept.send_replace(None);
    }
}

/// The notes a [`HangKeeper`] is to keep, in place of all it kept before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unkept {
    version: u64,
    notes: BTreeMap<BotId, HangNote>,
}

impl Unkept {
    /// The bots something is noted of.
    #[must_use]
    pub const fn notes(&self) -> &BTreeMap<BotId, HangNote> {
        &self.notes
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::Instant;

    use super::*;

    fn bot(n: u8) -> BotId {
        format!("018bcfe5-6800-7bab-abab-abababababa{n:x}")
            .parse()
            .unwrap()
    }

    fn at(second: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(second, 0).unwrap()
    }

    /// Hangs at the given seconds.
    fn hangs(seconds: &[i64]) -> HangNote {
        HangNote::at(seconds.iter().map(|&second| at(second)))
    }

    fn at_100() -> HangNote {
        hangs(&[100])
    }

    /// The notes of an earlier run, taken on at second 200.
    fn earlier(notes: impl IntoIterator<Item = (BotId, HangNote)>) -> HangNotes {
        HangNotes::new(&notes.into_iter().collect(), at(200))
    }

    /// Has `note` started, and not done yet.
    async fn waits(note: &mut (impl Future<Output = ()> + Unpin)) -> bool {
        tokio::time::timeout(Duration::from_millis(1), note)
            .await
            .is_err()
    }

    #[tokio::test(start_paused = true)]
    async fn a_note_is_read_back_until_the_bot_runs_without_hangs() {
        let notes = HangNotes::default();
        assert_eq!(notes.of(bot(1)), HangNote::NOTHING);

        notes.note(bot(1), at_100()).await;
        notes.note(bot(2), hangs(&[100, 110, 120])).await;
        assert_eq!(notes.of(bot(1)), at_100());
        assert_eq!(notes.of(bot(2)), hangs(&[100, 110, 120]));

        notes.note(bot(1), HangNote::NOTHING).await;
        assert_eq!(notes.of(bot(1)), HangNote::NOTHING);
        assert_eq!(notes.of(bot(2)), hangs(&[100, 110, 120]));
    }

    #[tokio::test(start_paused = true)]
    async fn the_notes_of_an_earlier_run_are_there_from_the_start() {
        let notes = earlier([(bot(1), at_100())]);

        assert_eq!(notes.of(bot(1)), at_100());
        // They are kept already.
        assert!(
            tokio::time::timeout(Duration::from_secs(60), notes.keeper().changed())
                .await
                .is_err()
        );
    }

    /// The clock went back between two runs: from the start on the hang is
    /// one of now, for the next run too, or it would never be an hour old.
    #[tokio::test(start_paused = true)]
    async fn hangs_from_the_future_and_over_ones_are_put_right_at_the_start_and_kept_so() {
        let notes = earlier([
            (bot(1), hangs(&[100, 86_400])),
            (bot(2), hangs(&[-3_401])),
            (bot(3), at_100()),
        ]);
        let mut keeper = notes.keeper();

        let unkept = tokio::time::timeout(Duration::from_secs(60), keeper.changed()).await;

        let put_right = BTreeMap::from([(bot(1), hangs(&[100, 200])), (bot(3), at_100())]);
        assert_eq!(notes.of(bot(1)), hangs(&[100, 200]));
        assert_eq!(notes.of(bot(2)), HangNote::NOTHING);
        let unkept = unkept.expect("what the start changed is to be kept");
        assert_eq!(unkept.notes(), &put_right);
        // Once.
        keeper.done(&unkept);
        assert!(
            tokio::time::timeout(Duration::from_secs(60), keeper.changed())
                .await
                .is_err()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_note_waits_until_its_keeper_is_done_with_it() {
        let notes = HangNotes::default();
        let mut keeper = notes.keeper();
        let mut note = Box::pin(notes.note(bot(1), at_100()));
        assert!(waits(&mut note).await);

        let unkept = keeper.changed().await;
        assert_eq!(unkept.notes(), &BTreeMap::from([(bot(1), at_100())]));
        assert!(waits(&mut note).await, "it isn't kept yet");
        keeper.done(&unkept);

        assert!(!waits(&mut note).await);
    }

    /// Several bots hang at the same moment: one write takes them all, and
    /// one that came in behind it has to wait for the next.
    #[tokio::test(start_paused = true)]
    async fn notes_that_come_together_are_kept_together() {
        let notes = HangNotes::default();
        let mut keeper = notes.keeper();
        let mut first = Box::pin(notes.note(bot(1), at_100()));
        let mut second = Box::pin(notes.note(bot(2), at_100()));
        assert!(waits(&mut first).await);
        assert!(waits(&mut second).await);

        let unkept = keeper.changed().await;
        let mut third = Box::pin(notes.note(bot(3), at_100()));
        assert!(waits(&mut third).await);
        keeper.done(&unkept);

        assert_eq!(unkept.notes().len(), 2);
        assert!(!waits(&mut first).await);
        assert!(!waits(&mut second).await);
        assert!(waits(&mut third).await);
        let unkept = keeper.changed().await;
        assert_eq!(unkept.notes().len(), 3);
        keeper.done(&unkept);
        assert!(!waits(&mut third).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_bot_goes_on_when_its_note_isnt_kept_in_time() {
        let notes = HangNotes::default();
        let _keeper = notes.keeper();
        let started = Instant::now();

        notes.note(bot(1), at_100()).await;

        assert_eq!(started.elapsed(), KEEP_TIMEOUT);
        assert_eq!(notes.of(bot(1)), at_100());
    }

    /// An agent that ends, or a fleet nobody keeps the notes of.
    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_a_keeper_that_is_gone() {
        let notes = HangNotes::default();
        let keeper = notes.keeper();
        let mut note = Box::pin(notes.note(bot(1), at_100()));
        assert!(waits(&mut note).await);

        drop(keeper);

        assert!(!waits(&mut note).await);
        let started = Instant::now();
        notes.note(bot(2), at_100()).await;
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_note_that_changes_nothing_is_not_kept_again() {
        let notes = earlier([(bot(1), at_100())]);
        let mut keeper = notes.keeper();
        let started = Instant::now();

        notes.note(bot(1), at_100()).await;
        notes.note(bot(2), HangNote::NOTHING).await;
        notes.forget(bot(2));
        notes.retain(|_| true);

        assert_eq!(started.elapsed(), Duration::ZERO);
        assert_eq!(notes.of(bot(1)), at_100());
        assert!(
            tokio::time::timeout(Duration::from_secs(60), keeper.changed())
                .await
                .is_err()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_forgotten_bot_is_gone_from_what_is_kept_next() {
        let notes = earlier((1..=3).map(|n| (bot(n), at_100())));
        let mut keeper = notes.keeper();

        notes.forget(bot(1));
        notes.retain(|id| id != bot(2));

        assert_eq!(notes.of(bot(1)), HangNote::NOTHING);
        assert_eq!(notes.of(bot(2)), HangNote::NOTHING);
        assert_eq!(notes.of(bot(3)), at_100());
        let unkept = keeper.changed().await;
        assert_eq!(unkept.notes(), &BTreeMap::from([(bot(3), at_100())]));
    }
}
