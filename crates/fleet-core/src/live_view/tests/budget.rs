//! How much one watched bot may send.

use core::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use proptest::prelude::*;

use super::super::caps::{BURST, BYTES_A_SECOND, LEAST_COST, MAX_INFLATED};
use super::super::*;
use super::world::start;

const KIB: usize = 1024;

fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

#[test]
fn a_burst_goes_out_at_once_and_the_rest_at_64_kib_a_second() {
    let mut budget = ByteBudget::default();
    for _ in 0..8 {
        assert_eq!(budget.wait(start()), Duration::ZERO);
        budget.spend(64 * KIB, start());
    }

    // The burst is spent: a millisecond brings the first byte again.
    assert_eq!(budget.wait(start()), millis(1));
    budget.spend(64 * KIB, start());
    assert_eq!(budget.wait(start()), millis(1001));
    let later = start() + TimeDelta::milliseconds(1001);
    assert_eq!(budget.wait(later), Duration::ZERO);
}

/// A small message costs the agent's time as a large one does.
#[test]
fn the_smallest_message_costs_1_kib() {
    let mut budget = ByteBudget::new();
    let least = usize::try_from(LEAST_COST).unwrap();
    for _ in 0..usize::try_from(BURST).unwrap() / least {
        assert_eq!(budget.wait(start()), Duration::ZERO);
        budget.spend(1, start());
    }

    assert_eq!(budget.wait(start()), millis(1));
}

#[test]
fn what_deflating_saved_comes_back_but_never_more_than_the_burst() {
    let mut budget = ByteBudget::new();
    for _ in 0..3 {
        budget.spend(200 * KIB, start());
    }
    assert!(budget.wait(start()) > Duration::ZERO);

    budget.deflated(200 * KIB, 5 * KIB);
    assert_eq!(budget.wait(start()), Duration::ZERO);

    for _ in 0..9 {
        budget.deflated(200 * KIB, 100);
    }
    budget.spend(512 * KIB, start());
    assert_eq!(budget.wait(start()), millis(1));
}

#[test]
fn a_clock_that_went_backwards_brings_nothing() {
    let mut budget = ByteBudget::new();
    budget.spend(576 * KIB, start());
    let before = start() - TimeDelta::hours(1);

    assert_eq!(budget.wait(before), millis(1001));
    let later = before + TimeDelta::milliseconds(500);
    assert_eq!(budget.wait(later), millis(501));
}

/// Looking often doesn't lose the time between two looks.
#[test]
fn parts_of_a_millisecond_add_up() {
    let mut budget = ByteBudget::new();
    budget.spend(576 * KIB, start());

    for step in 1..=1430 {
        let _ = budget.wait(start() + TimeDelta::microseconds(step * 700));
    }

    let after = start() + TimeDelta::milliseconds(1001);
    assert_eq!(budget.wait(after), Duration::ZERO);
}

/// However long nothing was sent.
#[test]
fn a_silence_saves_up_no_more_than_the_burst() {
    let mut budget = ByteBudget::new();
    budget.spend(KIB, start());
    let later = start() + TimeDelta::hours(1);

    budget.spend(512 * KIB, later);

    assert_eq!(budget.wait(later), millis(1));
}

proptest! {
    /// Whoever waits as long as they're told never sends more than the burst, the time's bytes
    /// and one message, from whichever message on one counts.
    #[test]
    fn no_time_sees_more_than_its_bytes(
        messages in prop::collection::vec((1..=MAX_INFLATED, 1..=100_usize, 0..9000_i64), 1..60),
    ) {
        let mut budget = ByteBudget::new();
        let mut now = start();
        let mut sent: Vec<(DateTime<Utc>, usize)> = Vec::new();
        for (made, part, pause) in messages {
            now += TimeDelta::milliseconds(pause);
            let wait = budget.wait(now);
            now += TimeDelta::from_std(wait).unwrap();
            prop_assert_eq!(budget.wait(now), Duration::ZERO);
            let deflated = (made * part / 100).max(1);
            budget.spend(made, now);
            budget.deflated(made, deflated);
            sent.push((now, deflated));

            let mut bytes = 0;
            for (since, deflated) in sent.iter().rev() {
                bytes += deflated;
                let passed = u64::try_from((now - since).num_milliseconds()).unwrap();
                let most = u64::from(BURST) + passed * u64::from(BYTES_A_SECOND) / 1000;
                prop_assert!(bytes <= usize::try_from(most).unwrap() + MAX_INFLATED);
            }
        }
    }
}
