//! The brief's nine cases, each in every variant, with what must be true of it.

use s6_jobs::arbiter::{Clicked, Ending, Leases, MAIN, Style};
use s6_jobs::scenarios::{Run, Scenario, name, play, variants};
use s6_jobs::trace::Kind;
use s6_jobs::world::PRICE;
use s6_jobs::{MINUTE, Ms, SECOND, clock};

/// The longest the farm may take after its resume until its button is down again.
const AT_ONCE: Ms = 50;

/// Plays `scenario` in all four variants and checks what holds for every run.
fn in_every_variant(scenario: Scenario, check: impl Fn(&Run)) {
    for rules in variants() {
        println!("--- {}", name(rules));
        let run = play(scenario, rules);
        nothing_overlaps(&run);
        check(&run);
    }
}

/// Read from the trace alone: no two had the same thing at the same time, nobody tried
/// something with a thing it didn't have, and the farm never ate its own berries.
fn nothing_overlaps(run: &Run) {
    let arbiter = &run.sim.arbiter;
    assert_eq!(
        arbiter.trace.overlaps(),
        [],
        "two had the same thing at once"
    );
    assert_eq!(
        arbiter.stats.foreign,
        0,
        "someone tried what wasn't theirs: {:?}",
        arbiter
            .trace
            .marks
            .iter()
            .filter(|mark| mark.kind == Kind::Problem)
            .collect::<Vec<_>>(),
    );
    assert_eq!(run.sim.world.counts.eaten_by_mistake, 0);
}

/// Every time the farm had the bot, its button was down, but for `lost` at the most.
fn the_button_is_held_after_every_turn(run: &Run, lost: Ms) {
    let trace = &run.sim.arbiter.trace;
    for span in trace.spans.iter().filter(|span| span.lane == MAIN) {
        let down: Ms = trace
            .button
            .iter()
            .map(|(from, to)| (*to.min(&span.to) - *from.max(&span.from)).max(0))
            .sum();
        let missing = span.to - span.from - down;
        assert!(
            missing <= lost,
            "from {} to {} the farm had the bot, and its button was up for {missing} ms",
            clock(span.from),
            clock(span.to),
        );
    }
    assert!(run.sim.world.farming(), "the farm isn't at work at the end");
}

/// How the turns of the unit called `unit` ended.
fn endings(run: &Run, unit: &str) -> Vec<Ending> {
    let unit = run.sim.arbiter.unit(unit);
    let turns = run.sim.arbiter.stats.turns.iter();
    turns
        .filter(|turn| turn.unit == unit)
        .map(|turn| turn.ending.clone())
        .collect()
}

/// The longest wait of a turn from its asking to its start.
fn longest_wait(run: &Run) -> Ms {
    let turns = run.sim.arbiter.stats.turns.iter();
    turns.map(|turn| turn.started - turn.asked).max().unwrap()
}

#[test]
fn s1_two_hours_of_everything_and_nothing_overlaps() {
    in_every_variant(Scenario::TwoHours, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        let counts = &run.sim.world.counts;
        assert_eq!(counts.sales, 24, "one every 5 minutes");
        assert_eq!(endings(run, "Sell"), vec![Ending::Finished; 24]);
        assert_eq!(counts.payouts, 4, "one every 30 minutes");
        assert_eq!(endings(run, "Pay out"), vec![Ending::Finished; 4]);
        assert!(counts.bread_eaten >= 4);
        assert!(
            endings(run, "Eat")
                .iter()
                .all(|ending| *ending == Ending::Finished)
        );
        assert_eq!(counts.berries_lost, 0);
        assert_eq!(
            run.sim.world.balance + counts.paid_out,
            i64::from(counts.sold) * PRICE
        );
        println!(
            "farming {} of {}, longest wait {} ms, {} pauses",
            clock(counts.farming),
            clock(run.sim.world.now),
            longest_wait(run),
            run.sim.arbiter.stats.pauses,
        );
    });
}

#[test]
fn s1_a_timer_of_the_farms_longer_than_the_gap_between_two_pauses() {
    for rules in variants() {
        let run = play(Scenario::TwoHours, rules);
        let reports = run.sim.arbiter.trace.said(MAIN, Kind::Note).len();
        // V1 sets the ten-minute timer anew at each resume, every five minutes: it never runs.
        let expected = match rules.style {
            Style::LikeADisconnect => 0..=0,
            Style::Hooks => 11..=12,
        };
        assert!(
            expected.contains(&reports),
            "{}: {reports} reports",
            name(rules)
        );
    }
}

#[test]
fn s2_a_task_that_comes_due_waits_for_the_safe_point() {
    in_every_variant(Scenario::SafePoint, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        let turns = &run.sim.arbiter.stats.turns;
        let [sale, payout] = turns.as_slice() else {
            panic!("two turns, not {turns:?}");
        };
        assert_eq!(payout.asked, 5 * MINUTE + SECOND);
        assert!(
            payout.started >= sale.ended,
            "it began before the sale was over"
        );
        // One goes straight on to the other: the farm isn't woken in between.
        assert!(payout.started - sale.ended <= 500);
        println!("it waited {} ms", payout.started - payout.asked);
    });
}

#[test]
fn s3_a_hanging_task_ends_with_a_reason_and_the_farm_goes_on() {
    in_every_variant(Scenario::Hangs, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        let payout = endings(run, "Pay out");
        assert_eq!(
            payout,
            [Ending::Failed(
                "the server didn't answer /balance in time".to_owned()
            )]
        );
        let expected = match run.rules.style {
            // V1 can't tell a sale from a sale that never happened.
            Style::LikeADisconnect => Ending::Finished,
            Style::Hooks => {
                Ending::Stopped("stopped after 60 s: it typed /sell and nothing came back".into())
            }
        };
        assert_eq!(endings(run, "Sell"), [expected]);
        assert_eq!(run.sim.world.counts.sales, 0);
    });
}

#[test]
fn s4_a_kick_in_the_middle_of_a_sale() {
    in_every_variant(Scenario::Kicked, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        assert_eq!(
            endings(run, "Sell"),
            [
                Ending::Cut("the server kicked the bot".to_owned()),
                Ending::Finished
            ]
        );
        assert_eq!(run.sim.world.counts.sales, 1, "it ran again, once");
        let looks = (
            run.sim.world.counts.looks_east,
            run.sim.world.counts.looks_west,
        );
        assert!(
            looks.0 >= 6 && looks.1 >= 6,
            "the farm's timers run again: {looks:?}"
        );
    });
}

#[test]
fn s5_a_death_in_the_middle_of_a_sale() {
    in_every_variant(Scenario::Dies, |run| {
        // Two seconds dead, in which the farm has the bot and can do nothing.
        the_button_is_held_after_every_turn(run, 2 * SECOND + AT_ONCE);
        assert_eq!(
            endings(run, "Sell"),
            [Ending::Cut("the bot died".to_owned()), Ending::Finished]
        );
        assert_eq!(run.sim.world.counts.sales, 1);
        // Eight minutes, a look every 30 s: the farm's timers still run after the death.
        let looks = (
            run.sim.world.counts.looks_east,
            run.sim.world.counts.looks_west,
        );
        assert!(
            looks.0 >= 7 && looks.1 >= 7,
            "the farm's timers run again: {looks:?}"
        );
    });
}

#[test]
fn s6_sell_now_clicked_again_and_again() {
    in_every_variant(Scenario::Clicks, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        assert_eq!(
            run.answers,
            [
                Clicked::WaitsFor("Pay out"),
                Clicked::WaitsFor("Sell now"),
                Clicked::AlreadyWaiting
            ]
        );
        let order: Vec<&str> = run
            .sim
            .arbiter
            .stats
            .turns
            .iter()
            .map(|turn| run.sim.arbiter.unit_name(turn.unit))
            .collect();
        assert_eq!(order, ["Pay out", "Sell now", "Sell now"]);
    });
}

#[test]
fn s7_a_screen_nobody_asked_for() {
    in_every_variant(Scenario::UnaskedScreen, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        assert_eq!(endings(run, "Check balance"), [Ending::Finished]);
        let trace = &run.sim.arbiter.trace;
        let opened: Vec<usize> = trace
            .marks
            .iter()
            .filter(|mark| mark.kind == Kind::ScreenOpened)
            .map(|mark| mark.lane)
            .collect();
        let checks = run.sim.arbiter.unit("Check balance");
        // Whoever has the body is told, and the engine closes it: neither script says a word
        // about screens. With one lease that's Check balance, with two the farm.
        let second = match run.rules.leases {
            Leases::One => checks,
            Leases::Two => MAIN,
        };
        assert_eq!(opened, [MAIN, second]);
        assert!(!run.sim.world.screen_open());
        let balance = trace.said(checks, Kind::Note);
        assert_eq!(balance, ["The balance is 0.0."]);
    });
}

#[test]
fn s8_two_tasks_that_always_come_due_together() {
    in_every_variant(Scenario::DueTogether, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        assert_eq!(endings(run, "Sell"), vec![Ending::Finished; 60]);
        assert_eq!(endings(run, "Pay out"), vec![Ending::Finished; 60]);
        let units: Vec<usize> = run
            .sim
            .arbiter
            .stats
            .turns
            .iter()
            .map(|turn| turn.unit)
            .collect();
        assert!(
            units.chunks(2).all(|pair| pair == [1, 2]),
            "a fixed order: {units:?}"
        );
        println!("longest wait {} ms", longest_wait(run));
    });
}

#[test]
fn s9_a_person_plays_for_ten_minutes() {
    in_every_variant(Scenario::PersonPlays, |run| {
        the_button_is_held_after_every_turn(run, AT_ONCE);
        let trace = &run.sim.arbiter.trace;
        let person = trace.lanes.len() - 1;
        let played: Vec<_> = trace
            .spans
            .iter()
            .filter(|span| span.lane == person)
            .collect();
        assert_eq!(played.len(), 1);
        assert_eq!(played[0].to - played[0].from, 10 * MINUTE);
        // Everything stood still meanwhile, and what came due ran once each afterwards.
        assert!(
            run.sim
                .arbiter
                .stats
                .turns
                .iter()
                .all(|turn| turn.started >= played[0].to)
        );
        assert_eq!(endings(run, "Pay out"), [Ending::Finished]);
        assert_eq!(
            endings(run, "Sell").len(),
            4,
            "14 (due at 5), 15, 20 and 25 minutes"
        );
    });
}
