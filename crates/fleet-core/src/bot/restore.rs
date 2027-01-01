//! [`restore`]: where a restarted actor picks a bot up.

use core::num::NonZeroU32;

use chrono::{DateTime, Utc};

use super::transition::back_off;
use super::{BotRules, BotState, Effect, Restarts, Transition, UnreadKicks};

/// Returns where a bot's restarted actor starts, from the last state its
/// crashed actor published at `now` (Plan.md §6 row 7; ADR-0013).
///
/// A restart never skips the backoff:
/// - `AwaitingSession`, `Connecting`, `Online` and `Backoff` come back as
///   `Backoff` for the same attempt, with `ScheduleRetry`. An `Online` bot
///   that had lasted the stable period comes back as `Backoff{1}`, and its
///   session counts as a success for the circuit breaker, as when it ends any
///   other way.
/// - A fresh request, waited for or due after a backoff, stays fresh: no
///   session arrived since the rejected one (ADR-0020, S1).
/// - The kicks in a row that couldn't be read stay counted, and the bot waits
///   their long wait again ([`UnreadKicks`]); a stable session starts them
///   again.
/// - A Bedrock bot's tries to get back to a server that shut down stay counted
///   the same way, with their own wait ([`Restarts`]).
/// - The hangs stay counted, also after a stable session ([`Hangs`](super::Hangs)).
/// - `Paused`, `Failed` and `Stopped` stay as they are.
/// - `Stopping` becomes `Stopped`: the old actor's session is gone.
///
/// A crash isn't a breaker failure, so nothing here records one. The actor
/// then applies the spec's desired state.
pub fn restore(state: &BotState, now: DateTime<Utc>, rules: &BotRules) -> Transition {
    match *state {
        BotState::Online { since, hangs, .. } if rules.retry().is_stable(since, now) => back_off(
            NonZeroU32::MIN,
            false,
            UnreadKicks::NONE,
            Restarts::NONE,
            hangs,
            vec![Effect::RecordSuccess],
        ),
        BotState::AwaitingSession {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        }
        | BotState::Backoff {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        } => back_off(attempt, fresh, unread_kicks, restarts, hangs, Vec::new()),
        BotState::Connecting {
            attempt,
            unread_kicks,
            restarts,
            hangs,
            ..
        }
        | BotState::Online {
            attempt,
            unread_kicks,
            restarts,
            hangs,
            ..
        } => back_off(attempt, false, unread_kicks, restarts, hangs, Vec::new()),
        BotState::Stopping { .. } => Transition {
            state: BotState::Stopped,
            effects: Vec::new(),
        },
        BotState::Stopped | BotState::Paused { .. } | BotState::Failed { .. } => Transition {
            state: *state,
            effects: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;
    use core::time::Duration;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::account::Edition;
    use crate::bot::hangs::{hangs_at, hangs_strategy};
    use crate::bot::{Effect, FailReason, Hangs, PauseReason};
    use crate::disconnect::{ConflictKind, ConflictTexts, PermanentKind};
    use crate::resilience::RetryPolicy;

    /// `now` in the example tests.
    const NOW: i64 = 10_000;

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(secs, 0).unwrap()
    }

    fn n(attempt: u32) -> NonZeroU32 {
        NonZeroU32::new(attempt).unwrap()
    }

    /// The defaults of Appendix A: 5 s base, 300 s maximum, stable after 300 s.
    fn rules() -> BotRules {
        let retry = RetryPolicy::try_new(
            Duration::from_secs(5),
            Duration::from_secs(300),
            Duration::from_secs(300),
        );
        BotRules::new(Edition::Java, retry.unwrap(), ConflictTexts::default())
    }

    fn backoff(attempt: u32) -> BotState {
        BotState::Backoff {
            attempt: n(attempt),
            fresh: false,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    /// A backoff whose next attempt asks for a fresh session (ADR-0020, S1).
    fn fresh_backoff(attempt: u32) -> BotState {
        BotState::Backoff {
            attempt: n(attempt),
            fresh: true,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    fn retry(attempt: u32) -> Effect {
        Effect::ScheduleRetry {
            attempt: n(attempt),
        }
    }

    fn to(state: BotState, effects: &[Effect]) -> Transition {
        Transition {
            state,
            effects: effects.to_vec(),
        }
    }

    const PAUSED: BotState = BotState::Paused {
        reason: PauseReason::Conflict {
            kind: ConflictKind::DuplicateLogin,
        },
    };

    #[rstest]
    #[case::awaiting_session(
        BotState::AwaitingSession { attempt: n(3), fresh: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(3), &[retry(3)])
    )]
    // No session arrived after the rejected one, so the next request stays
    // fresh (ADR-0020, S1).
    #[case::awaiting_a_fresh_session(
        BotState::AwaitingSession { attempt: n(3), fresh: true, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(fresh_backoff(3), &[retry(3)])
    )]
    #[case::connecting(
        BotState::Connecting { attempt: n(4), auth_retried: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(4), &[retry(4)])
    )]
    #[case::connecting_with_a_fresh_session(
        BotState::Connecting { attempt: n(4), auth_retried: true, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(4), &[retry(4)])
    )]
    #[case::online_before_the_stable_period(
        BotState::Online { since: at(NOW - 299), attempt: n(5), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(5), &[retry(5)])
    )]
    #[case::online_for_exactly_the_stable_period(
        BotState::Online { since: at(NOW - 300), attempt: n(5), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(1), &[Effect::RecordSuccess, retry(1)])
    )]
    #[case::online_when_the_clock_went_backwards(
        BotState::Online { since: at(NOW + 10), attempt: n(5), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(5), &[retry(5)])
    )]
    #[case::backoff(backoff(6), to(backoff(6), &[retry(6)]))]
    #[case::fresh_backoff(fresh_backoff(6), to(fresh_backoff(6), &[retry(6)]))]
    #[case::paused(PAUSED, to(PAUSED, &[]))]
    #[case::failed(
        BotState::Failed { reason: FailReason::Permanent { kind: PermanentKind::Banned } },
        to(BotState::Failed { reason: FailReason::Permanent { kind: PermanentKind::Banned } }, &[])
    )]
    #[case::failed_by_a_crash_loop(
        BotState::Failed { reason: FailReason::CrashLoop },
        to(BotState::Failed { reason: FailReason::CrashLoop }, &[])
    )]
    #[case::stopped(BotState::Stopped, to(BotState::Stopped, &[]))]
    #[case::stopping(BotState::Stopping { restart: false }, to(BotState::Stopped, &[]))]
    #[case::stopping_for_a_restart(
        BotState::Stopping { restart: true },
        to(BotState::Stopped, &[])
    )]
    fn a_restart_picks_the_bot_up_without_skipping_its_backoff(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        assert_eq!(restore(&state, at(NOW), &rules()), expected);
    }

    /// The wait after a kick that couldn't be read (ADR-0062).
    const LONG_WAIT: Effect = Effect::ScheduleRetryIn {
        wait: UnreadKicks::WAIT,
    };

    fn is_a_retry(effect: &Effect) -> bool {
        matches!(
            effect,
            Effect::ScheduleRetry { .. } | Effect::ScheduleRetryIn { .. }
        )
    }

    /// The actor's crash neither forgets a kick nor counts one, and the bot
    /// waits as long again.
    #[rstest]
    #[case::awaiting_session(
        BotState::AwaitingSession { attempt: n(3), fresh: true, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        fresh_backoff(3)
    )]
    #[case::connecting(
        BotState::Connecting { attempt: n(3), auth_retried: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        backoff(3)
    )]
    #[case::online_before_the_stable_period(
        BotState::Online { since: at(NOW - 299), attempt: n(3), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        backoff(3)
    )]
    #[case::backoff(backoff(3), backoff(3))]
    fn a_restart_keeps_the_unreadable_kicks(#[case] state: BotState, #[case] expected: BotState) {
        for kicks in [UnreadKicks::COUNTS[1], UnreadKicks::COUNTS[2]] {
            assert_eq!(
                restore(&state.after(kicks), at(NOW), &rules()),
                to(expected.after(kicks), &[LONG_WAIT])
            );
        }
    }

    #[test]
    fn a_restart_after_a_stable_session_starts_the_unreadable_kicks_again() {
        let online = BotState::Online {
            since: at(NOW - 300),
            attempt: n(3),
            unread_kicks: UnreadKicks::COUNTS[2],
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        };

        assert_eq!(
            restore(&online, at(NOW), &rules()),
            to(backoff(1), &[Effect::RecordSuccess, retry(1)])
        );
    }

    /// Nor does the crash forget a Bedrock bot's tries or use one up, and a
    /// stable session starts them again too.
    #[rstest]
    #[case::awaiting_session(
        BotState::AwaitingSession { attempt: n(3), fresh: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE }
    )]
    #[case::connecting(
        BotState::Connecting { attempt: n(3), auth_retried: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE }
    )]
    #[case::online_before_the_stable_period(
        BotState::Online { since: at(NOW - 299), attempt: n(3), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE }
    )]
    #[case::backoff(backoff(3))]
    fn a_restart_keeps_the_tries_to_get_back(#[case] state: BotState) {
        let wait = Effect::ScheduleRetryIn {
            wait: Restarts::WAIT,
        };
        for count in Restarts::COUNTS.into_iter().skip(1) {
            assert_eq!(
                restore(&state.on_try(count), at(NOW), &rules()),
                to(backoff(3).on_try(count), &[wait])
            );
        }
        let stable = BotState::Online {
            since: at(NOW - 300),
            attempt: n(3),
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::COUNTS[3],
            hangs: Hangs::NONE,
        };
        assert_eq!(
            restore(&stable, at(NOW), &rules()),
            to(backoff(1), &[Effect::RecordSuccess, retry(1)])
        );
    }

    /// The actor's crash neither forgets a hang nor counts one, and unlike the
    /// unreadable kicks they stay behind a session that lasted the stable
    /// period too.
    #[rstest]
    #[case::awaiting_session(
        BotState::AwaitingSession { attempt: n(3), fresh: true, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(fresh_backoff(3).hung(hangs_at(&[1, 2])), &[retry(3)])
    )]
    #[case::connecting(
        BotState::Connecting { attempt: n(3), auth_retried: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(3).hung(hangs_at(&[1, 2])), &[retry(3)])
    )]
    #[case::online_before_the_stable_period(
        BotState::Online { since: at(NOW - 299), attempt: n(3), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(3).hung(hangs_at(&[1, 2])), &[retry(3)])
    )]
    #[case::online_for_the_stable_period(
        BotState::Online { since: at(NOW - 300), attempt: n(3), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE },
        to(backoff(1).hung(hangs_at(&[1, 2])), &[Effect::RecordSuccess, retry(1)])
    )]
    #[case::backoff(backoff(3), to(backoff(3).hung(hangs_at(&[1, 2])), &[retry(3)]))]
    fn a_restart_keeps_the_hangs(#[case] state: BotState, #[case] expected: Transition) {
        assert_eq!(
            restore(&state.hung(hangs_at(&[1, 2])), at(NOW), &rules()),
            expected
        );
    }

    fn attempt_strategy() -> impl Strategy<Value = NonZeroU32> {
        (1..=u32::MAX).prop_map(n)
    }

    fn time_strategy() -> impl Strategy<Value = DateTime<Utc>> {
        (0..=100_000_i64).prop_map(at)
    }

    /// Paused, and Failed for every reason.
    fn sticky_strategy() -> impl Strategy<Value = BotState> {
        let permanent = |kind| FailReason::Permanent { kind };
        prop_oneof![
            Just(PAUSED),
            proptest::sample::select(vec![
                permanent(PermanentKind::Banned),
                permanent(PermanentKind::NotWhitelisted),
                permanent(PermanentKind::WrongVersion),
                permanent(PermanentKind::AccountBanned),
                permanent(PermanentKind::MultiplayerDisabled),
                permanent(PermanentKind::ServerBansTranslators),
                FailReason::Auth,
                FailReason::SessionDenied,
                FailReason::CrashLoop,
                FailReason::KickUnread,
                FailReason::ConnectionHung,
                FailReason::Kicked,
            ])
            .prop_map(|reason| BotState::Failed { reason }),
        ]
    }

    fn state_strategy() -> impl Strategy<Value = BotState> {
        let state = prop_oneof![
            Just(BotState::Stopped),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| {
                BotState::AwaitingSession {
                    attempt,
                    fresh,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, auth_retried)| {
                BotState::Connecting {
                    attempt,
                    auth_retried,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (time_strategy(), attempt_strategy()).prop_map(|(since, attempt)| BotState::Online {
                since,
                attempt,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| BotState::Backoff {
                attempt,
                fresh,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
            sticky_strategy(),
            any::<bool>().prop_map(|restart| BotState::Stopping { restart }),
        ];
        let kicks = proptest::sample::select(UnreadKicks::COUNTS.to_vec());
        (state, kicks, hangs_strategy())
            .prop_map(|(state, kicks, hangs)| state.after(kicks).hung(hangs))
    }

    proptest! {
        #[test]
        fn a_restart_never_connects_records_a_failure_or_alerts(
            state in state_strategy(),
            now in time_strategy(),
        ) {
            let restored = restore(&state, now, &rules());

            for effect in &restored.effects {
                prop_assert!(
                    is_a_retry(effect) || *effect == Effect::RecordSuccess,
                    "unexpected effect {:?}",
                    effect
                );
            }
            prop_assert!(
                matches!(
                    restored.state,
                    BotState::Backoff { .. }
                        | BotState::Paused { .. }
                        | BotState::Failed { .. }
                        | BotState::Stopped
                ),
                "restored into {:?}",
                restored.state
            );
        }

        #[test]
        fn a_retry_is_scheduled_exactly_when_the_bot_backs_off(
            state in state_strategy(),
            now in time_strategy(),
        ) {
            let restored = restore(&state, now, &rules());

            let retries: Vec<_> = restored
                .effects
                .iter()
                .filter(|effect| is_a_retry(effect))
                .copied()
                .collect();
            match restored.state {
                BotState::Backoff { attempt, unread_kicks, .. } => {
                    let expected = if unread_kicks == UnreadKicks::NONE {
                        Effect::ScheduleRetry { attempt }
                    } else {
                        LONG_WAIT
                    };
                    prop_assert_eq!(retries, vec![expected]);
                    prop_assert_eq!(restored.effects.last(), Some(&expected));
                }
                _ => prop_assert!(restored.effects.is_empty()),
            }
        }

        // Generated directly, not filtered out of every state: a filter that
        // rejects most cases aborts the run at CI's 1000 cases.
        #[test]
        fn sticky_states_stay_as_they_are(state in sticky_strategy(), now in time_strategy()) {
            prop_assert_eq!(restore(&state, now, &rules()), to(state, &[]));
        }

        #[test]
        fn a_restart_keeps_a_fresh_request_only_until_a_session_arrives(
            state in state_strategy(),
            now in time_strategy(),
        ) {
            let restored = restore(&state, now, &rules());

            if let BotState::Backoff { fresh, .. } = restored.state {
                let asked_fresh = matches!(
                    state,
                    BotState::AwaitingSession { fresh: true, .. }
                        | BotState::Backoff { fresh: true, .. }
                );
                prop_assert_eq!(fresh, asked_fresh, "restored {:?} from {:?}", restored.state, state);
            }
        }

        #[test]
        fn a_restart_keeps_the_hangs_of_every_running_bot(
            state in state_strategy(),
            now in time_strategy(),
        ) {
            prop_assert_eq!(restore(&state, now, &rules()).state.hangs(), state.hangs());
        }

        #[test]
        fn restoring_a_restored_state_keeps_it(state in state_strategy(), now in time_strategy()) {
            let once = restore(&state, now, &rules());
            let twice = restore(&once.state, now, &rules());

            prop_assert_eq!(twice.state, once.state);
        }
    }
}
