//! [`Hangs`]: how often a bot's sessions hung within the last hour, and when
//! that's enough to stop it; and [`HangNote`], what of it outlives the agent
//! (Plan.md P18.49).

use core::num::NonZeroU32;
use core::time::Duration;

use chrono::{DateTime, Utc};

use super::{
    BotNotification, BotState, DesiredRunState, Effect, FailReason, Transition, UnreadKicks,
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
/// **A clock that jumps:** a hang that lies in the future, because the clock
/// went back, counts from the next hang on as if it had been then. One that
/// jumps ahead lets earlier hangs age sooner.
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
        let mut times: Vec<_> = times.into_iter().collect();
        times.sort_unstable();
        let mut newest = times.into_iter().rev();
        Self {
            times: core::array::from_fn(|_| newest.next()),
        }
    }

    /// The hangs with one more at `now`, or `None` when that's the last the
    /// bot takes.
    #[must_use]
    pub fn one_more(self, now: DateTime<Utc>) -> Option<Self> {
        let still_counts = self
            .times()
            .map(|hang| hang.min(now))
            .filter(|&hang| time::elapsed(hang, now) <= Self::WINDOW);
        let mut hangs = core::iter::once(now).chain(still_counts).fuse();
        let times = core::array::from_fn(|_| hangs.next());
        hangs.next().is_none().then_some(Self { times })
    }
}

/// What of a bot's hangs outlives the agent that runs it: a session that hung
/// can end the agent, so an agent that starts again goes on from its notes
/// (Plan.md P18.49).
///
/// A bot's actor notes it at every change of its state, before anything is
/// told or done about the change. So a hang is noted before the session it
/// ended is torn down, and before the bot connects again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HangNote {
    /// The bot goes on without any: nothing to keep.
    #[default]
    Nothing,
    /// The bot goes on after these.
    GoesOn(Hangs),
    /// The bot stopped at its last hang, until someone resets it.
    Stopped,
}

impl HangNote {
    /// What to note of a bot in `state`, or `None` where what was noted
    /// stays: a bot that stopped, paused or failed for another reason counts
    /// none, and only a new run says that the earlier ones are over. An agent
    /// that shuts down stops its bots, so that must change nothing.
    #[must_use]
    pub const fn of(state: &BotState) -> Option<Self> {
        match *state {
            BotState::AwaitingSession { hangs, .. }
            | BotState::Connecting { hangs, .. }
            | BotState::Online { hangs, .. }
            | BotState::Backoff { hangs, .. } => Some(if hangs.times[0].is_none() {
                Self::Nothing
            } else {
                Self::GoesOn(hangs)
            }),
            BotState::Failed {
                reason: FailReason::ConnectionHung,
            } => Some(Self::Stopped),
            BotState::Stopped
            | BotState::Stopping { .. }
            | BotState::Paused { .. }
            | BotState::Failed { .. } => None,
        }
    }

    /// Where a bot with this note starts, when an agent takes it on again and
    /// nothing else is known of it. The caller then applies the bot's desired
    /// state.
    pub fn starts_at(self, desired: DesiredRunState) -> Transition {
        match (self, desired) {
            (Self::GoesOn(hangs), DesiredRunState::Running) => Transition {
                state: BotState::AwaitingSession {
                    attempt: NonZeroU32::MIN,
                    fresh: false,
                    unread_kicks: UnreadKicks::NONE,
                    hangs,
                },
                effects: vec![Effect::RequestSession { fresh: false }],
            },
            (Self::Stopped, _) => {
                let reason = FailReason::ConnectionHung;
                Transition {
                    state: BotState::Failed { reason },
                    effects: vec![Effect::Notify(BotNotification::Failed { reason })],
                }
            }
            (Self::Nothing | Self::GoesOn(_), _) => Transition {
                state: BotState::Stopped,
                effects: Vec::new(),
            },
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

    /// The hangs the state counts, if it's one that does.
    pub(crate) fn hangs(self) -> Option<Hangs> {
        match self {
            Self::AwaitingSession { hangs, .. }
            | Self::Connecting { hangs, .. }
            | Self::Online { hangs, .. }
            | Self::Backoff { hangs, .. } => Some(hangs),
            _ => None,
        }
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
                hangs,
            },
            BotState::Connecting {
                attempt: N1,
                auth_retried: false,
                unread_kicks: UnreadKicks::NONE,
                hangs,
            },
            BotState::Online {
                since: at(0),
                attempt: N1,
                unread_kicks: UnreadKicks::NONE,
                hangs,
            },
            BotState::Backoff {
                attempt: N1,
                fresh: false,
                unread_kicks: UnreadKicks::NONE,
                hangs,
            },
        ]
    }

    #[rstest]
    #[case::none(Hangs::NONE, HangNote::Nothing)]
    #[case::one(hangs_at(&[100]), HangNote::GoesOn(hangs_at(&[100])))]
    #[case::two(hangs_at(&[100, 200]), HangNote::GoesOn(hangs_at(&[100, 200])))]
    fn a_running_bots_hangs_are_noted(#[case] hangs: Hangs, #[case] expected: HangNote) {
        for state in running(hangs) {
            assert_eq!(HangNote::of(&state), Some(expected), "{state:?}");
        }
    }

    const KEPT_HANGING: BotState = BotState::Failed {
        reason: FailReason::ConnectionHung,
    };

    #[test]
    fn a_bot_that_stopped_at_its_last_hang_is_noted_so() {
        assert_eq!(HangNote::of(&KEPT_HANGING), Some(HangNote::Stopped));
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
        assert_eq!(HangNote::of(&state), None);
    }

    #[rstest]
    #[case::nothing(HangNote::Nothing, DesiredRunState::Running)]
    #[case::nothing_and_not_to_run(HangNote::Nothing, DesiredRunState::Stopped)]
    #[case::hangs_and_not_to_run(HangNote::GoesOn(hangs_at(&[100])), DesiredRunState::Stopped)]
    fn a_bot_starts_stopped_where_there_is_nothing_to_go_on_from(
        #[case] note: HangNote,
        #[case] desired: DesiredRunState,
    ) {
        let start = note.starts_at(desired);

        assert_eq!(start.state, BotState::Stopped);
        assert_eq!(start.effects, []);
    }

    /// It connects at once, as a bot does that an agent takes on, and its
    /// next hangs go on from the noted ones.
    #[test]
    fn a_bot_goes_on_from_its_noted_hangs() {
        let hangs = hangs_at(&[100, 200]);

        let start = HangNote::GoesOn(hangs).starts_at(DesiredRunState::Running);

        assert_eq!(start.state, running(hangs)[0]);
        assert_eq!(start.effects, [Effect::RequestSession { fresh: false }]);
        // The Start of its desired state changes nothing of it.
        let rules = BotRules {
            retry: RetryPolicy::try_new(
                Duration::from_secs(5),
                Duration::from_secs(300),
                Duration::from_secs(300),
            )
            .unwrap(),
            conflict_texts: ConflictTexts::default(),
        };
        let started = transition(&start.state, BotEvent::Start, at(300), &rules);
        assert_eq!(started.state, start.state);
        assert_eq!(started.effects, []);
    }

    /// Whoever gave the bot knows nothing of its end, so it's told again.
    #[rstest]
    #[case(DesiredRunState::Running)]
    #[case(DesiredRunState::Stopped)]
    fn a_bot_that_stopped_at_its_last_hang_stays_stopped(#[case] desired: DesiredRunState) {
        let start = HangNote::Stopped.starts_at(desired);

        assert_eq!(start.state, KEPT_HANGING);
        let reason = FailReason::ConnectionHung;
        assert_eq!(
            start.effects,
            [Effect::Notify(BotNotification::Failed { reason })]
        );
    }

    #[test]
    fn the_times_are_the_newest_first() {
        assert!(Hangs::NONE.times().next().is_none());
        assert!(hangs_at(&[100, 200]).times().eq([at(200), at(100)]));
    }
}
