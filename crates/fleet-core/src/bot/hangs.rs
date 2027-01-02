//! [`Hangs`]: how often a bot's sessions hung within the last hour, and when
//! that's enough to stop it; and [`HangNote`], what of it outlives the agent
//! (Plan.md P18.49).

use core::num::NonZeroU32;
use core::time::Duration;

use chrono::{DateTime, Utc};

use super::{
    BotNotification, BotState, DesiredRunState, Effect, FailReason, Restarts, Transition,
    UnreadKicks,
};
use crate::time;

/// When the bot's last sessions hung: the ones the watchdog gave up because
/// no game tick came any more ([`DisconnectReason::WatchdogTimeout`]).
///
/// The bot connects again after a hang as after any lost connection, but at
/// the [`MOST`](Self::MOST)th within [`WINDOW`](Self::WINDOW) it fails, and
/// stays so until someone starts it.
///
/// It keeps when each of them was and not only how many, so the hour is the
/// one that ends now, wherever the first of them lies: a hang counts while
/// it's at most [`WINDOW`](Self::WINDOW) old.
///
/// It's part of the bot's running states, so
/// [`transition`](super::transition) alone changes it, and
/// [`restore`](super::restore) keeps it when the actor crashes:
/// - It starts at none with every deliberate start. An agent that starts again
///   is none: it goes on from what it noted ([`HangNote`]).
/// - A hang adds one, also after a session that lasted the stable period.
/// - Nothing else changes it: no kick, no lost connection, and no session
///   that ended because the server had gone silent
///   ([`DisconnectReason::LivenessTimeout`]).
///
/// **A clock that jumps** between two runs of the agent: a hang that lies in
/// the future, because the clock went back, counts as if it was when the next
/// run started ([`HangNote::as_of`]). One that jumps ahead lets earlier hangs
/// age sooner.
///
/// [`DisconnectReason::WatchdogTimeout`]: crate::disconnect::DisconnectReason::WatchdogTimeout
/// [`DisconnectReason::LivenessTimeout`]: crate::disconnect::DisconnectReason::LivenessTimeout
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Hangs {
    /// The last ones, the newest first, with the empty places at the end.
    times: [Option<DateTime<Utc>>; Self::KEPT],
}

impl Hangs {
    /// None since the bot was started.
    pub const NONE: Self = Self {
        times: [None; Self::KEPT],
    };

    /// The hang within [`WINDOW`](Self::WINDOW) that fails the bot.
    pub const MOST: usize = 3;

    /// How long a hang counts.
    pub const WINDOW: Duration = Duration::from_hours(1);

    /// How many a bot goes on with.
    const KEPT: usize = Self::MOST - 1;

    /// When each of them was, the newest first. The ones that have aged out
    /// since are only dropped by the next [`one_more`](Self::one_more).
    pub fn times(self) -> impl Iterator<Item = DateTime<Utc>> {
        self.times.into_iter().flatten()
    }

    /// The hangs at `times`, in any order: of more than a bot goes on with,
    /// the newest.
    #[must_use]
    pub fn at(times: impl IntoIterator<Item = DateTime<Utc>>) -> Self {
        Self {
            times: newest(times),
        }
    }

    /// The hangs with one more at `now`, or `None` when that's the last the
    /// bot takes.
    #[must_use]
    pub fn one_more(self, now: DateTime<Utc>) -> Option<Self> {
        let so_far = still_counting(self.times(), now);
        let mut hangs = core::iter::once(now).chain(so_far).fuse();
        let times = core::array::from_fn(|_| hangs.next());
        hangs.next().is_none().then_some(Self { times })
    }
}

/// What of a bot's hangs outlives the agent that runs it: when the last ones
/// were, the one that stopped the bot included (Plan.md P18.49). A session
/// that hung can end the agent, so an agent that starts again goes on from its
/// notes.
///
/// It says when and never what became of the bot: whether that is enough to
/// stop it is worked out where a bot starts ([`starts_at`](Self::starts_at)),
/// as of then. So a note that is older than [`Hangs::WINDOW`] says nothing any
/// more, whatever came between.
///
/// A bot's actor notes it at every change of its state, before anything is
/// told or done about the change. So a hang is noted before the session it
/// ended is torn down, and before the bot connects again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HangNote {
    /// The newest first, with the empty places at the end.
    times: [Option<DateTime<Utc>>; Hangs::MOST],
}

impl HangNote {
    /// The bot goes on without any: nothing to keep.
    pub const NOTHING: Self = Self {
        times: [None; Hangs::MOST],
    };

    /// The hangs at `times`, in any order: of more than stop a bot, the
    /// newest.
    #[must_use]
    pub fn at(times: impl IntoIterator<Item = DateTime<Utc>>) -> Self {
        Self {
            times: newest(times),
        }
    }

    /// When each of them was, the newest first.
    pub fn times(self) -> impl Iterator<Item = DateTime<Utc>> {
        self.times.into_iter().flatten()
    }

    /// What to note of a bot whose state went from `old` to `new` at `now`,
    /// or `None` where what was noted stays: a bot that stopped, paused or
    /// failed for another reason counts no hangs, and only a new run says that
    /// the earlier ones are over. An agent that shuts down stops its bots, so
    /// that must change nothing.
    #[must_use]
    pub fn of(old: &BotState, new: &BotState, now: DateTime<Utc>) -> Option<Self> {
        if let Some(hangs) = new.hangs() {
            return Some(Self::at(hangs.times()));
        }
        let stopped_at_its_last = matches!(
            new,
            BotState::Failed {
                reason: FailReason::ConnectionHung
            }
        );
        old.hangs()
            .filter(|_| stopped_at_its_last)
            .map(|so_far| Self::at(so_far.times().chain([now])))
    }

    /// What the note says at `now`: without the hangs that are over, and one
    /// in the future, because the clock went back, as if it was now. A run
    /// takes the last one's notes on this way, so a hang counts for an hour
    /// more at most, whatever the clock did in between.
    #[must_use]
    pub fn as_of(self, now: DateTime<Utc>) -> Self {
        Self::at(still_counting(self.times(), now))
    }

    /// Where a bot with this note starts at `now`, when an agent takes it on
    /// again and nothing else is known of it: failed after as many hangs as
    /// stop a bot, and otherwise with the ones that still count. The caller
    /// then applies the bot's desired state.
    pub fn starts_at(self, desired: DesiredRunState, now: DateTime<Utc>) -> Transition {
        let note = self.as_of(now);
        if note.times().count() >= Hangs::MOST {
            let reason = FailReason::ConnectionHung;
            return Transition {
                state: BotState::Failed { reason },
                effects: vec![Effect::Notify(BotNotification::Failed { reason })],
            };
        }
        if note == Self::NOTHING || desired == DesiredRunState::Stopped {
            return Transition {
                state: BotState::Stopped,
                effects: Vec::new(),
            };
        }
        Transition {
            state: BotState::AwaitingSession {
                attempt: NonZeroU32::MIN,
                fresh: false,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::at(note.times()),
            },
            effects: vec![Effect::RequestSession { fresh: false }],
        }
    }
}

/// Which of the hangs at `times` count at `now`: a hang does for
/// [`Hangs::WINDOW`], and one in the future as if it was now.
fn still_counting(
    times: impl Iterator<Item = DateTime<Utc>>,
    now: DateTime<Utc>,
) -> impl Iterator<Item = DateTime<Utc>> {
    times
        .map(move |hang| hang.min(now))
        .filter(move |&hang| time::elapsed(hang, now) <= Hangs::WINDOW)
}

/// The newest of `times`, the newest first, with the empty places at the end.
fn newest<const N: usize>(
    times: impl IntoIterator<Item = DateTime<Utc>>,
) -> [Option<DateTime<Utc>>; N] {
    let mut times: Vec<_> = times.into_iter().collect();
    times.sort_unstable();
    let mut newest = times.into_iter().rev();
    core::array::from_fn(|_| newest.next())
}

impl BotState {
    /// The hangs the state counts, if it's one that does.
    pub(crate) const fn hangs(&self) -> Option<Hangs> {
        match *self {
            Self::AwaitingSession { hangs, .. }
            | Self::Connecting { hangs, .. }
            | Self::Online { hangs, .. }
            | Self::Backoff { hangs, .. } => Some(hangs),
            Self::Stopped | Self::Stopping { .. } | Self::Paused { .. } | Self::Failed { .. } => {
                None
            }
        }
    }
}

#[cfg(test)]
impl super::BotState {
    /// This state after `so_far`, if it's one that counts them.
    pub(crate) fn hung(mut self, so_far: Hangs) -> Self {
        if let Self::AwaitingSession { hangs, .. }
        | Self::Connecting { hangs, .. }
        | Self::Online { hangs, .. }
        | Self::Backoff { hangs, .. } = &mut self
        {
            *hangs = so_far;
        }
        self
    }
}

/// Hangs at the given seconds, the oldest first, each one the bot went on
/// after.
#[cfg(test)]
pub(crate) fn hangs_at(seconds: &[i64]) -> Hangs {
    let mut times: Vec<_> = seconds
        .iter()
        .map(|&second| DateTime::from_timestamp(second, 0).unwrap())
        .collect();
    times.reverse();
    let mut times = times.into_iter();
    let hangs = Hangs {
        times: core::array::from_fn(|_| times.next()),
    };
    assert_eq!(times.next(), None, "a bot doesn't go on after so many");
    hangs
}

/// Any hangs a bot goes on with.
#[cfg(test)]
pub(crate) fn hangs_strategy() -> impl proptest::strategy::Strategy<Value = Hangs> {
    use proptest::strategy::Strategy as _;

    proptest::collection::vec(0..=100_000_i64, 0..Hangs::MOST).prop_map(|mut seconds| {
        seconds.sort_unstable();
        hangs_at(&seconds)
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::account::Edition;
    use crate::bot::{BotEvent, BotRules, PauseReason, transition};
    use crate::disconnect::{ConflictKind, ConflictTexts};
    use crate::resilience::RetryPolicy;

    const HOUR: i64 = 3_600;

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(secs, 0).unwrap()
    }

    /// The user's numbers, 2026-12-30.
    #[test]
    fn the_bot_stops_at_three_within_an_hour() {
        assert_eq!(Hangs::MOST, 3);
        assert_eq!(Hangs::WINDOW, Duration::from_secs(3_600));
    }

    #[rstest]
    #[case::the_first(&[], 100, Some(hangs_at(&[100])))]
    #[case::the_second(&[100], 200, Some(hangs_at(&[100, 200])))]
    #[case::the_third(&[100, 200], 300, None)]
    #[case::the_third_at_the_same_moment(&[100, 100], 100, None)]
    // An hour old still counts, a second more doesn't.
    #[case::the_third_exactly_an_hour_after_the_first(&[0, 200], HOUR, None)]
    #[case::the_third_after_the_first_ones_hour(&[0, 200], HOUR + 1, Some(hangs_at(&[200, HOUR + 1])))]
    #[case::the_third_after_both_ones_hours(&[0, 200], HOUR + 201, Some(hangs_at(&[HOUR + 201])))]
    #[case::the_second_after_the_hour(&[0], HOUR + 1, Some(hangs_at(&[HOUR + 1])))]
    // The hour that ends now, not the one that began with the first.
    #[case::three_within_an_hour_that_began_with_the_second(
        &[HOUR - 1, HOUR + 1],
        HOUR + 2,
        None
    )]
    fn a_hang_counts_for_an_hour(
        #[case] so_far: &[i64],
        #[case] now: i64,
        #[case] expected: Option<Hangs>,
    ) {
        assert_eq!(
            hangs_at(so_far).one_more(at(now)),
            expected,
            "{so_far:?} and one at {now}"
        );
    }

    /// The clock went back between two hangs: the earlier one counts as if
    /// it had been now, so it ages an hour from here at the latest.
    #[test]
    fn a_hang_in_the_future_ages_from_the_next_one_on() {
        let day = 24 * HOUR;

        let second = hangs_at(&[day]).one_more(at(100));

        assert_eq!(second, Some(hangs_at(&[100, 100])));
        let later = hangs_at(&[100, 100]).one_more(at(HOUR + 101));
        assert_eq!(later, Some(hangs_at(&[HOUR + 101])));
        assert_eq!(hangs_at(&[day, day + 1]).one_more(at(100)), None);
    }

    #[test]
    fn a_clock_that_jumped_ahead_lets_the_earlier_ones_age() {
        assert_eq!(
            hangs_at(&[100, 200]).one_more(at(24 * HOUR)),
            Some(hangs_at(&[24 * HOUR]))
        );
    }

    #[rstest]
    #[case::none(&[], &[])]
    #[case::one(&[100], &[100])]
    #[case::the_oldest_first(&[100, 200], &[100, 200])]
    #[case::the_newest_first(&[200, 100], &[100, 200])]
    #[case::more_than_a_bot_goes_on_with(&[300, 100, 200], &[200, 300])]
    fn hangs_are_read_back_from_their_times(#[case] times: &[i64], #[case] expected: &[i64]) {
        let times = times.iter().map(|&time| at(time));

        assert_eq!(Hangs::at(times), hangs_at(expected));
    }

    const N1: NonZeroU32 = NonZeroU32::MIN;

    /// Every running state after `hangs`.
    fn running(hangs: Hangs) -> [BotState; 4] {
        [
            BotState::AwaitingSession {
                attempt: N1,
                fresh: false,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs,
            },
            BotState::Connecting {
                attempt: N1,
                auth_retried: false,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs,
            },
            BotState::Online {
                since: at(0),
                attempt: N1,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs,
            },
            BotState::Backoff {
                attempt: N1,
                fresh: false,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs,
            },
        ]
    }

    fn note(seconds: &[i64]) -> HangNote {
        HangNote::at(seconds.iter().map(|&second| at(second)))
    }

    #[rstest]
    #[case::none(&[])]
    #[case::one(&[100])]
    #[case::two(&[100, 200])]
    fn a_running_bots_hangs_are_noted(#[case] hangs: &[i64]) {
        for state in running(hangs_at(hangs)) {
            for old in [state, BotState::Stopped, KEPT_HANGING] {
                let noted = HangNote::of(&old, &state, at(300));
                assert_eq!(noted, Some(note(hangs)), "{old:?} to {state:?}");
            }
        }
    }

    const KEPT_HANGING: BotState = BotState::Failed {
        reason: FailReason::ConnectionHung,
    };

    /// The note says when, and nothing of what became of the bot.
    #[test]
    fn the_hang_that_stopped_the_bot_is_noted_with_the_others() {
        for state in running(hangs_at(&[100, 200])) {
            assert_eq!(
                HangNote::of(&state, &KEPT_HANGING, at(300)),
                Some(note(&[100, 200, 300])),
                "{state:?}"
            );
        }
    }

    /// It starts failed, by its note or the server's word: no hang came to
    /// the noted ones.
    #[test]
    fn a_bot_that_starts_failed_leaves_its_note() {
        assert_eq!(
            HangNote::of(&BotState::Stopped, &KEPT_HANGING, at(300)),
            None
        );
    }

    /// An agent that shuts down stops its bots, and none of them starts
    /// anew by that.
    #[rstest]
    #[case::stopping(BotState::Stopping { restart: false })]
    #[case::stopping_to_restart(BotState::Stopping { restart: true })]
    #[case::stopped(BotState::Stopped)]
    #[case::paused(BotState::Paused {
        reason: PauseReason::Conflict { kind: ConflictKind::DuplicateLogin }
    })]
    #[case::failed_otherwise(BotState::Failed { reason: FailReason::CrashLoop })]
    fn a_bot_that_isnt_running_leaves_its_note(#[case] state: BotState) {
        let [online, ..] = running(hangs_at(&[100, 200]));

        assert_eq!(HangNote::of(&online, &state, at(300)), None);
    }

    /// Three hangs stop a bot only within the hour, and an old one says
    /// nothing any more.
    #[rstest]
    #[case::nothing(&[], &[])]
    #[case::young(&[100, 200, 300], &[100, 200, 300])]
    #[case::exactly_an_hour_old(&[0], &[0])]
    #[case::older(&[-1], &[])]
    #[case::the_oldest_is_over(&[-1, 200, 300], &[200, 300])]
    #[case::all_are_over(&[-3_000, -2_000, -1], &[])]
    #[case::in_the_future(&[24 * HOUR, 24 * HOUR + 60], &[HOUR, HOUR])]
    #[case::one_of_each(&[-1, 200, 24 * HOUR], &[200, HOUR])]
    fn a_note_is_read_as_of_now(#[case] noted: &[i64], #[case] expected: &[i64]) {
        assert_eq!(note(noted).as_of(at(HOUR)), note(expected));
    }

    #[rstest]
    #[case::nothing(&[], DesiredRunState::Running)]
    #[case::nothing_and_not_to_run(&[], DesiredRunState::Stopped)]
    #[case::hangs_and_not_to_run(&[100], DesiredRunState::Stopped)]
    #[case::hangs_that_are_over(&[-3_000, -2_000, -1], DesiredRunState::Running)]
    fn a_bot_starts_stopped_where_there_is_nothing_to_go_on_from(
        #[case] noted: &[i64],
        #[case] desired: DesiredRunState,
    ) {
        let start = note(noted).starts_at(desired, at(HOUR));

        assert_eq!(start.state, BotState::Stopped);
        assert_eq!(start.effects, []);
    }

    /// It connects at once, as a bot does that an agent takes on, and its
    /// next hangs go on from the noted ones that still count.
    #[rstest]
    #[case::young(&[100, 200], &[100, 200])]
    #[case::one_is_over(&[-1, 200], &[200])]
    #[case::it_had_stopped_and_one_is_over(&[-1, 100, 200], &[100, 200])]
    #[case::the_clock_went_back(&[24 * HOUR, 24 * HOUR], &[HOUR, HOUR])]
    fn a_bot_goes_on_from_its_noted_hangs(#[case] noted: &[i64], #[case] expected: &[i64]) {
        let start = note(noted).starts_at(DesiredRunState::Running, at(HOUR));

        assert_eq!(start.state, running(hangs_at(expected))[0]);
        assert_eq!(start.effects, [Effect::RequestSession { fresh: false }]);
        // The Start of its desired state changes nothing of it.
        let retry = RetryPolicy::try_new(
            Duration::from_secs(5),
            Duration::from_secs(300),
            Duration::from_secs(300),
        );
        let rules = BotRules::new(Edition::Java, retry.unwrap(), ConflictTexts::default());
        let started = transition(&start.state, BotEvent::Start, at(HOUR), &rules);
        assert_eq!(started.state, start.state);
        assert_eq!(started.effects, []);
    }

    /// Whoever gave the bot knows nothing of its end, so it's told again.
    #[rstest]
    #[case::to_run(DesiredRunState::Running)]
    #[case::not_to_run(DesiredRunState::Stopped)]
    fn a_bot_noted_with_three_hangs_within_the_hour_starts_failed(
        #[case] desired: DesiredRunState,
    ) {
        let start = note(&[0, 100, 200]).starts_at(desired, at(HOUR));

        assert_eq!(start.state, KEPT_HANGING);
        let reason = FailReason::ConnectionHung;
        assert_eq!(
            start.effects,
            [Effect::Notify(BotNotification::Failed { reason })]
        );
    }

    #[test]
    fn a_note_holds_the_newest_as_many_as_stop_a_bot() {
        assert_eq!(note(&[300, 100, 400, 200]), note(&[200, 300, 400]));
        assert!(note(&[100, 200]).times().eq([at(200), at(100)]));
        assert_eq!(note(&[]), HangNote::NOTHING);
        assert_eq!(HangNote::default(), HangNote::NOTHING);
    }

    #[test]
    fn the_times_are_the_newest_first() {
        assert!(Hangs::NONE.times().next().is_none());
        assert!(hangs_at(&[100, 200]).times().eq([at(200), at(100)]));
    }
}
