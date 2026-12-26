//! What azalea wrote and the log holds back, as counts (Plan.md P18.33).
//!
//! azalea's own lines can carry a server's text, a kick's text and the bot's
//! own chat or command, of any length, and nothing bounds how many it writes.
//! So the log's filter holds back each one the operator didn't name
//! (`filter`), and the log says only that there were some: where, how loud
//! and how many, never what.
//!
//! - **The layer** ([`HeldLines::layer`]) stands beside the log's and gets
//!   azalea's events at `warn` and up that the log doesn't write
//!   ([`HeldBack`]). It counts each by its place: the target, the level and
//!   the line of azalea's source, all fixed when azalea was built. **It never
//!   looks at an event's fields,** so nothing of them is formatted.
//! - **The places are bounded** ([`MOST_PLACES`]); what comes from any more is
//!   counted together, as other places.
//! - **The lines** are written by a task beside the agent's work
//!   ([`HeldLines::report_during`]), never by the layer: a line from inside a
//!   layer would go through every layer again. A place's first line comes at
//!   once and the next no sooner than [`BETWEEN_LINES`] later, with the count
//!   since. So a server that makes azalea write thousands a second makes at
//!   most one line a minute a place.
//! - **What's left at the end** is written with [`HeldLines::write_left`].

use core::future::Future;
use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;
use tracing::{Event, Instrument as _, Level, Metadata, Span, Subscriber, info};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{LevelFilter, filter_fn};
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;

use super::filter::{HeldBack, is_azaleas};
use crate::config::LogFilter;

/// The most places counted on their own: more than azalea has.
const MOST_PLACES: usize = 256;

/// How long after a line about a place the next one about it waits.
const BETWEEN_LINES: Duration = Duration::from_secs(60);

/// Azalea's lines the log holds back, counted by place. Clones share the
/// counts.
#[derive(Debug, Clone, Default)]
pub struct HeldLines(Arc<Held>);

#[derive(Debug, Default)]
struct Held {
    places: Mutex<Places>,
    /// A place without a line due got one.
    news: Notify,
}

#[derive(Debug, Default)]
struct Places {
    known: BTreeMap<Place, Count>,
    /// What comes from a place past [`MOST_PLACES`], or from none.
    others: Count,
}

/// Where azalea writes a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    target: &'static str,
    level: Level,
    /// The line of azalea's source.
    line: Option<u32>,
}

impl Place {
    /// The place of an event of azalea's; `None` for one whose callsite isn't
    /// azalea's, as that of a record of the `log` crate's, which says where it
    /// came from only in its fields.
    fn of(metadata: &'static Metadata<'static>) -> Option<Self> {
        is_azaleas(metadata.target()).then(|| Self {
            target: metadata.target(),
            level: *metadata.level(),
            line: metadata.line(),
        })
    }
}

/// The lines of one place.
#[derive(Debug, Clone, Copy, Default)]
struct Count {
    /// How many since the last line about it.
    since: u64,
    /// When that was.
    written: Option<Instant>,
}

impl Count {
    /// When a line about the place is due, `now` for its first; `None` while
    /// there's nothing to say.
    fn due(&self, now: Instant) -> Option<Instant> {
        (self.since > 0).then(|| self.written.map_or(now, |written| written + BETWEEN_LINES))
    }
}

impl Places {
    /// The count of `place`: its own, or the others' for `None` and for one
    /// too many.
    fn of(&mut self, place: Option<Place>) -> &mut Count {
        let room = self.known.len() < MOST_PLACES;
        match place {
            Some(place) if room || self.known.contains_key(&place) => {
                self.known.entry(place).or_default()
            }
            _ => &mut self.others,
        }
    }

    /// Every place with its count, the others last.
    fn all(&mut self) -> impl Iterator<Item = (Option<Place>, &mut Count)> {
        let known = self.known.iter_mut();
        known
            .map(|(place, count)| (Some(*place), count))
            .chain([(None, &mut self.others)])
    }

    /// The lines to write at `now`: about every place that has some, if
    /// `which` takes the time its line is due. Their counts start again.
    fn take(&mut self, now: Instant, which: impl Fn(Instant) -> bool) -> Vec<Report> {
        self.all()
            .filter(|(_, count)| count.due(now).is_some_and(&which))
            .map(|(place, count)| {
                count.written = Some(now);
                Report {
                    place,
                    count: core::mem::take(&mut count.since),
                }
            })
            .collect()
    }

    /// When the next line is due.
    fn next(&mut self, now: Instant) -> Option<Instant> {
        self.all().filter_map(|(_, count)| count.due(now)).min()
    }
}

/// A line to write: the place, `None` for the other places, and how many.
#[derive(Debug, Clone, Copy)]
struct Report {
    place: Option<Place>,
    count: u64,
}

impl Report {
    /// Writes it. Never with the counts locked: the line goes through the
    /// layer too.
    fn write(self) {
        let Self { place, count } = self;
        info!(
            place = place.map_or("other places", |place| place.target),
            place_level = place.map(|place| tracing::field::display(place.level)),
            place_line = place.and_then(|place| place.line),
            count,
            "azalea wrote lines the log holds back"
        );
    }
}

impl HeldLines {
    /// The layer that counts what the log with `filter` holds back, to stand
    /// beside the log's own.
    #[must_use]
    pub fn layer<S>(&self, filter: &LogFilter) -> impl Layer<S> + Send + Sync + use<S>
    where
        S: Subscriber + for<'a> LookupSpan<'a>,
    {
        let held_back = HeldBack::by(filter);
        Counting(self.clone()).with_filter(
            filter_fn(move |metadata| held_back.counts(metadata))
                .with_max_level_hint(LevelFilter::WARN),
        )
    }

    /// Runs `work` with a task beside it that writes the lines, in `span`. The
    /// task ends with `work`, once it wrote what's left, or when this is
    /// dropped.
    pub async fn report_during<T>(&self, span: &Span, work: impl Future<Output = T>) -> T {
        let stop = CancellationToken::new();
        let mut reporting = JoinSet::new();
        reporting.spawn(
            self.clone()
                .report_until(stop.clone())
                .instrument(span.clone()),
        );
        let output = work.await;
        stop.cancel();
        // No timeout: from here on the task waits for nothing.
        while reporting.join_next().await.is_some() {}
        output
    }

    /// Writes a line about every place that has some left, however long ago
    /// its last one was: for the agent's end.
    pub fn write_left(&self) {
        let left = self.lock().take(Instant::now(), |_| true);
        left.into_iter().for_each(Report::write);
    }

    /// Writes each line as it's due until `stop`, then what's left.
    async fn report_until(self, stop: CancellationToken) {
        loop {
            let next = self.write_due(Instant::now());
            let due = async {
                match next {
                    Some(at) => sleep_until(at).await,
                    None => core::future::pending().await,
                }
            };
            // Each branch is cancel-safe: the token stays cancelled, a notice
            // nobody took is there at the next turn, and the timer is made
            // again from the counts.
            tokio::select! {
                () = stop.cancelled() => break,
                () = self.0.news.notified() => {}
                () = due => {}
            }
        }
        self.write_left();
    }

    /// Writes a line about every place that is due one at `now`, and returns
    /// when the next is due, if one with lines left is waiting for it.
    fn write_due(&self, now: Instant) -> Option<Instant> {
        let (due, next) = {
            let mut places = self.lock();
            let due = places.take(now, |at| at <= now);
            (due, places.next(now))
        };
        due.into_iter().for_each(Report::write);
        next
    }

    /// Counts a line from `place`.
    fn count(&self, place: Option<Place>) {
        let first = {
            let mut places = self.lock();
            let count = places.of(place);
            count.since = count.since.saturating_add(1);
            count.since == 1
        };
        // The task looks again only when a place gets its first: so a flood
        // wakes it once.
        if first {
            self.0.news.notify_one();
        }
    }

    /// Locks the counts, poison-tolerantly: they stay counts if a holder
    /// panicked.
    fn lock(&self) -> MutexGuard<'_, Places> {
        self.0.places.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// See [`HeldLines::layer`].
struct Counting(HeldLines);

impl<S: Subscriber> Layer<S> for Counting {
    /// Only where the event comes from, which its callsite says: never its
    /// fields.
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        self.0.count(Place::of(event.metadata()));
    }
}

#[cfg(test)]
mod tests;
