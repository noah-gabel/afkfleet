//! How often and how much, for a bot's live view: the service's own time
//! ([`Timeline`]), an agent's bytes ([`Bytes`]), and "at most so many in so
//! long" ([`Window`]).

use core::time::Duration;
use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use fleet_core::time::elapsed;

/// A point in the service's own time: how long it had run by then. It never
/// goes back, which the wall clock may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(super) struct Moment(Duration);

impl Moment {
    /// `wait` after this one.
    pub(super) const fn after(self, wait: Duration) -> Self {
        Self(self.0.saturating_add(wait))
    }

    /// How long ago `earlier` was at this one; nothing when it's later.
    pub(super) const fn since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

/// The server's clock, read as time that never goes back: while it's set back,
/// no time passes, and then it goes on from there. So nothing here waits until
/// the clock has caught up.
#[derive(Debug, Default)]
pub(super) struct Timeline {
    read: Option<DateTime<Utc>>,
    now: Moment,
}

impl Timeline {
    /// The moment at which the clock reads `clock`.
    pub(super) fn read(&mut self, clock: DateTime<Utc>) -> Moment {
        if let Some(last) = self.read.replace(clock) {
            self.now = self.now.after(elapsed(last, clock));
        }
        self.now
    }
}

/// How many bytes an agent may tell of one bot: [`Bytes::A_SECOND`] in the
/// long run, and [`Bytes::AT_ONCE`] at once. It's the generic cell rate, by
/// the moment at which everything taken so far would be over at the steady
/// pace.
#[derive(Debug, Default)]
pub(super) struct Bytes {
    over: Moment,
}

impl Bytes {
    /// The steady pace: twice what an honest agent sends (ADR-0076, F7).
    pub(super) const A_SECOND: u64 = 128 * 1024;
    /// What may come at once, after a while of silence: twice an honest
    /// agent's too.
    pub(super) const AT_ONCE: u64 = 1024 * 1024;

    /// Whether `bytes` more are taken at `now`. Refused ones cost nothing.
    pub(super) fn admit(&mut self, bytes: usize, now: Moment) -> bool {
        let over = self.over.max(now).after(Self::lasts(bytes));
        if over.since(now) > Self::ahead() {
            return false;
        }
        self.over = over;
        true
    }

    /// How long `bytes` take at the steady pace.
    fn lasts(bytes: usize) -> Duration {
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        Duration::from_nanos(bytes.saturating_mul(1_000_000_000) / Self::A_SECOND)
    }

    /// How far ahead of the steady pace everything taken may be.
    const fn ahead() -> Duration {
        Duration::from_nanos(Self::AT_ONCE * 1_000_000_000 / Self::A_SECOND)
    }
}

/// At most `most` of something within any `span`.
#[derive(Debug)]
pub(super) struct Window {
    most: usize,
    span: Duration,
    /// When the last ones were, at most `most`, in order.
    times: VecDeque<Moment>,
}

impl Window {
    /// At most `most` within any `span`.
    pub(super) const fn new(most: usize, span: Duration) -> Self {
        Self {
            most,
            span,
            times: VecDeque::new(),
        }
    }

    /// Whether one more fits at `now`. Only one that does counts.
    pub(super) fn admit(&mut self, now: Moment) -> bool {
        while self
            .times
            .front()
            .is_some_and(|at| now.since(*at) >= self.span)
        {
            self.times.pop_front();
        }
        if self.times.len() >= self.most {
            return false;
        }
        self.times.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use fleet_core::time::{add, sub};
    use rstest::rstest;

    use super::*;

    const fn at(millis: u64) -> Moment {
        Moment(Duration::from_millis(millis))
    }

    #[test]
    fn a_clock_set_back_holds_nothing_up() {
        let clock = DateTime::from_timestamp_millis(1_800_000_000_000).unwrap();
        let mut time = Timeline::default();

        let first = time.read(clock);
        let later = time.read(add(clock, Duration::from_secs(3)));
        let back = time.read(sub(clock, Duration::from_hours(1)));
        let on = time.read(add(
            sub(clock, Duration::from_hours(1)),
            Duration::from_secs(2),
        ));

        assert_eq!(first, at(0));
        assert_eq!(later, at(3_000));
        assert_eq!(back, later, "no time passed");
        assert_eq!(on, at(5_000), "and it goes on from there");
    }

    #[test]
    fn a_full_burst_is_taken_and_not_one_byte_more() {
        let mut pace = Bytes::default();
        let all = usize::try_from(Bytes::AT_ONCE).unwrap();

        assert!(pace.admit(all, at(0)));
        assert!(!pace.admit(1, at(0)));
        // One byte's time at the steady pace is under 8 µs.
        assert!(pace.admit(1, at(1)));
    }

    #[test]
    fn the_steady_pace_goes_on_for_ever_and_a_little_more_runs_out() {
        let second = usize::try_from(Bytes::A_SECOND).unwrap();
        let mut steady = Bytes::default();
        let mut faster = Bytes::default();

        assert!((0..600).all(|n| steady.admit(second, at(n * 1_000))));
        let taken = (0..600)
            .filter(|n| faster.admit(second + second / 4, at(n * 1_000)))
            .count();
        // Four fifths fit, and the burst once more.
        assert!((480..=490).contains(&taken), "{taken}");
    }

    #[test]
    fn what_was_refused_costs_nothing() {
        let mut pace = Bytes::default();
        let all = usize::try_from(Bytes::AT_ONCE).unwrap();
        assert!(pace.admit(all, at(0)));

        for _ in 0..10_000 {
            assert!(!pace.admit(16 * 1024, at(0)));
        }

        // An eighth of a second pays for 16 KiB.
        assert!(pace.admit(16 * 1024, at(125)));
        assert!(!pace.admit(16 * 1024, at(125)));
    }

    #[test]
    fn a_count_that_cant_be_is_refused_without_a_panic() {
        assert!(!Bytes::default().admit(usize::MAX, at(0)));
    }

    #[rstest]
    #[case::at_the_end_of_the_span(60_000, true)]
    #[case::just_before(59_999, false)]
    fn a_window_takes_its_most_and_one_more_once_the_first_is_over(
        #[case] then: u64,
        #[case] fits: bool,
    ) {
        let mut window = Window::new(6, Duration::from_mins(1));

        assert!((0..6).all(|n| window.admit(at(n))));
        assert!(!window.admit(at(6)));
        assert_eq!(window.admit(at(then)), fits);
    }

    #[test]
    fn a_refused_one_doesnt_count_in_a_window() {
        let mut window = Window::new(1, Duration::from_mins(1));
        assert!(window.admit(at(0)));

        for n in 1..60 {
            assert!(!window.admit(at(n * 1_000)));
        }

        assert!(window.admit(at(60_000)));
    }
}
