//! The rules the nine cases need, each with what goes wrong without it, and what the spike
//! learned beside them.

use s6_jobs::arbiter::{Clicked, Ending, Leases, MAIN, Role, Rules, Style, Timers};
use s6_jobs::scenarios::{Scenario, due, play, variants};
use s6_jobs::scripts::{self, Schedule, Spec};
use s6_jobs::sim::Sim;
use s6_jobs::trace::{Kind, Needs};
use s6_jobs::{HOUR, MINUTE, SECOND};

const V1: Rules = Rules::new(Style::LikeADisconnect, Leases::One);
const V2: Rules = Rules::new(Style::Hooks, Leases::One);
const V2_TWO: Rules = Rules::new(Style::Hooks, Leases::Two);

/// A task from one of the files in `scripts/extra/`, due every `ms`.
fn extra(name: &'static str, source: &str, needs: Needs, ms: i64) -> Spec {
    let when = Schedule::Every { ms, first: ms };
    scripts::task(name, source, needs, when, 30 * SECOND)
}

fn endings(sim: &Sim, unit: &str) -> Vec<Ending> {
    let unit = sim.arbiter.unit(unit);
    let turns = sim.arbiter.stats.turns.iter();
    turns
        .filter(|turn| turn.unit == unit)
        .map(|turn| turn.ending.clone())
        .collect()
}

// --- A hand-over waits until the bot's limits have run out ---

/// The farm is back for a tenth of a second when someone asks for the balance. Its button
/// went down 0.1 s ago and may go down again 0.5 s after that, and the answer is there sooner.
fn asked_right_after_a_resume(rules: Rules) -> Sim {
    let style = rules.style;
    let mut sim = Sim::new(
        vec![scripts::farm(style), scripts::check_balance(style)],
        rules,
    );
    let checks = sim.arbiter.unit("Check balance");
    sim.run_to(20 * SECOND);
    for _ in 0..2 {
        assert_eq!(sim.arbiter.click(checks, sim.world.now), Clicked::Next);
        sim.settle();
        sim.run_until("the answer", MINUTE, |sim| sim.arbiter.is_calm());
        sim.run_for(100);
    }
    sim.run_for(MINUTE);
    sim
}

#[test]
fn a_farm_resumed_too_soon_after_its_last_press_presses_again() {
    for style in [Style::LikeADisconnect, Style::Hooks] {
        let rules = Rules::new(style, Leases::One);
        let sim = asked_right_after_a_resume(rules);
        assert!(sim.world.farming());

        let without = Rules {
            settle: false,
            ..rules
        };
        let sim = asked_right_after_a_resume(without);
        assert!(
            !sim.world.farming(),
            "a minute later its button is still up"
        );
        let refused = &sim.arbiter.stats.refused;
        assert_eq!(refused.get(&(MAIN, "press", "too_soon")), Some(&1));
    }
}

// --- A screen nobody asked for is a short pause ---

#[test]
fn a_menu_that_opens_right_after_a_resume_doesnt_leave_the_button_up() {
    for style in [Style::LikeADisconnect, Style::Hooks] {
        let farming_after = |rules: Rules| {
            let mut sim = Sim::new(
                vec![scripts::farm(style), scripts::check_balance(style)],
                rules,
            );
            sim.run_to(20 * SECOND);
            sim.arbiter.click(1, sim.world.now);
            sim.settle();
            sim.run_until("the resume", SECOND, |sim| sim.arbiter.is_calm());
            // The farm's button went down this moment, and the menu is there 40 ms later.
            sim.world.open_unasked();
            sim.run_for(MINUTE);
            assert!(!sim.world.screen_open());
            sim.world.farming()
        };
        let rules = Rules::new(style, Leases::One);
        assert!(farming_after(rules));
        // Today's engine closes the menu and presses again at once, 40 ms after the last press:
        // that's too soon, and it doesn't try once more.
        assert!(!farming_after(Rules {
            screens_pause: false,
            ..rules
        }));
    }
}

// --- A task that waits for nothing any more ends at once ---

#[test]
fn a_task_whose_command_is_never_answered_costs_five_seconds_and_not_thirty() {
    let lost = |rules: Rules| {
        let mut sim = Sim::new(
            vec![
                scripts::farm(Style::Hooks),
                due(scripts::pay_out(Style::Hooks), MINUTE, HOUR),
            ],
            rules,
        );
        sim.world.silent = vec!["/balance"];
        sim.run_to(3 * MINUTE);
        assert!(sim.world.farming());
        let turn = sim.arbiter.stats.turns[0].clone();
        (turn.ending, turn.ended - turn.started)
    };

    let (ending, took) = lost(V2);
    assert_eq!(
        ending,
        Ending::Failed("the server didn't answer /balance in time".into())
    );
    assert_eq!(took, 5_001);

    let (ending, took) = lost(Rules {
        end_when_stuck: false,
        ..V2
    });
    assert_eq!(
        ending,
        Ending::Stopped("stopped after 30 s: the server didn't answer /balance in time".into())
    );
    assert_eq!(took, 30_000);
}

// --- V1: "finished" is guessed from "waits for nothing" ---

#[test]
fn v1_ends_a_sale_before_its_menu_opens_if_the_script_keeps_no_timer() {
    let source = include_str!("../scripts/extra/sell_that_trusts.rhai");
    let mut sim = Sim::new(
        vec![
            scripts::farm(Style::LikeADisconnect),
            extra("Sell", source, Needs::ALL, MINUTE),
        ],
        V1,
    );
    sim.run_to(10 * MINUTE + SECOND);

    // It "finished" ten times and sold nothing: each menu opened in the farm's time, and was
    // closed for the farm, which has no hook for screens.
    assert_eq!(endings(&sim, "Sell"), vec![Ending::Finished; 10]);
    assert_eq!(sim.world.counts.sales, 0);
    let opened = sim.arbiter.trace.said(MAIN, Kind::ScreenOpened).len();
    assert_eq!(opened, 10);
    assert!(sim.world.farming());
}

#[test]
fn v1_runs_everything_a_job_does_at_a_join_at_every_resume_too() {
    let homes = |rules: Rules| {
        let source = include_str!("../scripts/extra/farm_from_home.rhai");
        let main = scripts::main_job("Farm", source, Needs::ALL);
        let mut sim = Sim::new(vec![main, scripts::sell(rules.style)], rules);
        sim.run_to(HOUR + MINUTE);
        assert_eq!(sim.world.counts.sales, 12);
        assert!(sim.world.farming());
        sim.world.counts.commands["/home"]
    };
    assert_eq!(
        homes(V1),
        13,
        "once for the join, and once for each of 12 pauses"
    );
    assert_eq!(homes(V2), 1);
}

// --- V2: a job that says nothing about pauses ---

#[test]
fn v2_puts_back_what_a_job_held_if_it_says_nothing_about_pauses() {
    // V1's farm, word for word: it has no line about pauses.
    let plain = scripts::main_job("Berry farm", scripts::FARM[0], Needs::BODY);
    let style = Style::Hooks;
    let mut specs = vec![plain, scripts::sell(style), scripts::pay_out(style)];
    specs.push(scripts::eat(style));
    assert!(!specs[MAIN].knows_pauses);
    let mut sim = Sim::new(specs, V2);
    sim.run_to(2 * HOUR + MINUTE);

    let with_hooks = play(Scenario::TwoHours, V2);
    assert_eq!(
        sim.world.counts.farming,
        with_hooks.sim.world.counts.farming
    );
    assert_eq!(sim.world.counts.sales, 24);
    assert_eq!(sim.arbiter.stats.pauses, 26);
    assert!(sim.world.farming());
}

// --- What a job's timers do at the return ---

/// How often the farm looked at each of its rows in the ten minutes after a ten-minute pause,
/// and how many looks it was refused.
fn looks_after_a_long_pause(rules: Rules) -> (u32, u32, u32) {
    let mut sim = Sim::new(vec![scripts::farm(rules.style)], rules);
    sim.run_to(4 * MINUTE + 10 * SECOND);
    sim.arbiter.take_over(10 * MINUTE, sim.world.now);
    sim.settle();
    sim.run_until("the return", 11 * MINUTE, |sim| {
        sim.arbiter.is_calm() && !sim.world.person
    });
    let before = sim.world.counts.clone();
    sim.run_for(10 * MINUTE);
    let refused = sim.arbiter.stats.refused.get(&(MAIN, "look", "too_soon"));
    (
        sim.world.counts.looks_west - before.looks_west,
        sim.world.counts.looks_east - before.looks_east,
        refused.copied().unwrap_or_default(),
    )
}

#[test]
fn timers_that_all_fire_at_the_return_never_come_apart_again() {
    // V1's start over, V2's stand still: each row gets its look every minute.
    assert_eq!(looks_after_a_long_pause(V1), (10, 10, 0));
    assert_eq!(looks_after_a_long_pause(V2), (10, 10, 0));
    // All at once: from the return on, both timers are due in the same moment every minute, and
    // the second look comes too soon after the first. The east row is never looked at again. The
    // eleven refusals are the one at the return and the ten in the ten minutes after it.
    let at_once = Rules {
        timers: Timers::AllAtOnce,
        ..V2
    };
    assert_eq!(looks_after_a_long_pause(at_once), (10, 0, 11));
}

// --- The safe point, and a main job that never comes to one ---

#[test]
fn a_main_job_that_lives_in_a_menu_keeps_a_task_waiting_for_thirty_seconds_at_most() {
    let source = include_str!("../scripts/extra/shop.rhai");
    let main = scripts::main_job("Shop", source, Needs::ALL);
    let payout = due(scripts::pay_out(Style::Hooks), MINUTE, 5 * MINUTE);
    let mut sim = Sim::new(vec![main, payout], V2);
    sim.run_to(20 * MINUTE);

    assert_eq!(endings(&sim, "Pay out"), vec![Ending::Finished; 4]);
    let turns = &sim.arbiter.stats.turns;
    let longest = turns
        .iter()
        .map(|turn| turn.started - turn.asked)
        .max()
        .unwrap();
    assert!(
        (30_000..=30_500).contains(&longest),
        "it waited {longest} ms"
    );
    assert!(sim.world.screen_open(), "the shop is back in its menu");
}

// --- Two leases ---

#[test]
fn a_script_that_uses_what_it_did_not_say_it_needs_is_left_without_it() {
    let source = include_str!("../scripts/extra/reaches_too_far.rhai");
    let sneaky = scripts::action("Sneaky", source, Needs::CHAT, 30 * SECOND);
    let mut sim = Sim::new(vec![scripts::farm(Style::Hooks), sneaky], V2_TWO);
    sim.run_to(10 * SECOND);
    let unit = sim.arbiter.unit("Sneaky");
    assert_eq!(sim.arbiter.click(unit, sim.world.now), Clicked::Next);
    sim.settle();
    sim.run_for(SECOND);

    assert_eq!(
        sim.arbiter.stats.foreign, 2,
        "the slot and the click were counted"
    );
    assert_eq!(sim.world.selected(), 0, "and neither reached the bot");
    assert!(sim.world.farming());
}

#[test]
fn v1_with_two_leases_begins_every_chat_turn_by_letting_go_of_everything() {
    // The engine puts a `ReleaseAll` before every `on_join`. From a script that has only the
    // chat line, it's dropped: it holds nothing. That's the one action of a non-owner a rule
    // allows, and only V1 needs the rule.
    for rules in variants() {
        let run = play(Scenario::UnaskedScreen, rules);
        let v1_two = rules.style == Style::LikeADisconnect && rules.leases == Leases::Two;
        assert_eq!(run.sim.arbiter.stats.foreign_releases, u32::from(v1_two));
    }
}

#[test]
fn a_balance_check_doesnt_touch_the_farm_with_two_leases() {
    for rules in variants() {
        let mut sim = Sim::new(
            vec![
                scripts::farm(rules.style),
                scripts::check_balance(rules.style),
            ],
            rules,
        );
        sim.run_to(20 * SECOND);
        sim.arbiter.click(1, sim.world.now);
        sim.settle();
        sim.run_for(10 * SECOND);
        assert_eq!(endings(&sim, "Check balance"), [Ending::Finished]);
        assert_eq!(
            sim.arbiter.stats.pauses,
            u32::from(rules.leases == Leases::One)
        );
    }
}

// --- What's cut off runs again, and asks the server first ---

#[test]
fn a_payout_cut_off_after_it_paid_pays_once() {
    for rules in variants() {
        let style = rules.style;
        let payout = due(scripts::pay_out(style), MINUTE, HOUR);
        let mut sim = Sim::new(vec![scripts::farm(style), payout], rules);
        sim.world.balance = 500_000;
        sim.run_until("the payment", 2 * MINUTE, |sim| {
            sim.world.counts.payouts == 1
        });
        // The server has paid; the bot is kicked before it hears so.
        sim.world.kick();
        sim.run_for(2 * MINUTE);

        assert_eq!(sim.world.counts.paid_out, 400_000);
        assert_eq!(sim.world.balance, 100_000);
        assert_eq!(sim.world.counts.commands["/balance"], 2, "it asked again");
        let cut = Ending::Cut("the server kicked the bot".into());
        assert_eq!(endings(&sim, "Pay out"), [cut, Ending::Finished]);
    }
}

#[test]
fn a_person_who_takes_over_in_the_middle_of_a_sale_waits_five_seconds_at_most() {
    for rules in variants() {
        let style = rules.style;
        let mut sim = Sim::new(vec![scripts::farm(style), scripts::sell(style)], rules);
        sim.run_until("a sale with its menu open", 6 * MINUTE, |sim| {
            sim.world.counts.clicks == 1
        });
        let asked = sim.world.now;
        sim.arbiter.take_over(MINUTE, asked);
        sim.run_until("the takeover", 6 * SECOND, |sim| sim.world.person);
        assert!(sim.world.now - asked <= 5_100);
        assert!(
            !sim.world.screen_open(),
            "they get the bot without a menu in the way"
        );
        sim.run_for(2 * MINUTE);
        // Finished in time or cut off and run again: the berries are sold either way, once.
        assert_eq!(sim.world.counts.sales, 1);
        assert_eq!(
            sim.world.counts.sold + sim.world.berries(),
            sim.world.counts.berries
        );
        assert!(sim.world.farming());
    }
}

// --- What comes late, and what breaks ---

#[test]
fn a_menu_that_opens_long_after_its_task_was_ended_is_closed_for_the_farm() {
    let style = Style::Hooks;
    let sale = due(scripts::sell(style), MINUTE, HOUR);
    let mut sim = Sim::new(vec![scripts::farm(style), sale], V2);
    sim.world.silent = vec!["/sell"];
    sim.run_to(3 * MINUTE);
    assert!(matches!(
        endings(&sim, "Sell").as_slice(),
        [Ending::Stopped(_)]
    ));

    sim.world.open_unasked();
    sim.run_for(10 * SECOND);
    assert!(!sim.world.screen_open());
    assert!(sim.world.farming(), "and its button is down again");
}

#[test]
fn a_task_whose_script_breaks_says_where_and_the_farm_goes_on() {
    let source = include_str!("../scripts/extra/broken.rhai");
    let broken = extra("Broken", source, Needs::ALL, MINUTE);
    let mut sim = Sim::new(vec![scripts::farm(Style::Hooks), broken], V2);
    sim.run_to(MINUTE + SECOND);

    let ended = endings(&sim, "Broken");
    let [Ending::Failed(why)] = ended.as_slice() else {
        panic!("it didn't fail");
    };
    assert!(why.starts_with("its script stopped: "), "{why}");
    assert!(why.contains("hodl") && why.contains('3'), "{why}");
    assert!(sim.world.farming());
}

// --- What no rule here prevents ---

#[test]
fn two_tasks_that_are_always_due_leave_the_farm_nothing() {
    let style = Style::Hooks;
    let bread = |name| Spec {
        name,
        ..due(scripts::eat(style), 10 * SECOND, SECOND)
    };
    let mut sim = Sim::new(vec![scripts::farm(style), bread("One"), bread("Other")], V2);
    sim.run_to(2 * MINUTE);
    assert_eq!(sim.arbiter.role(1), Role::Task);
    // The two take turns, and the farm has had nothing since the first: the smallest interval
    // a person may set has to keep this from happening.
    assert!(sim.world.counts.farming <= 10 * SECOND);
    assert_eq!(sim.arbiter.stats.pauses, 1);
}
