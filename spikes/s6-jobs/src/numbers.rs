//! `s6-numbers.md`: what it costs, per case and variant (the brief's question 5).

use core::fmt::Write as _;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use fleet_script::Instance;
use fleet_testkit::stopwatch::ManualStopwatch;

use crate::arbiter::{Ending, HookTime, Leases, MAIN, Rules, Style, Timers};
use crate::scenarios::{Run, Scenario, due, name, play, variants};
use crate::scripts::{self, lines};
use crate::sim::Sim;
use crate::trace::Needs;
use crate::{HOUR, MINUTE, Ms, SECOND};

/// Every table, as Markdown.
#[must_use]
pub fn numbers() -> String {
    let mut out = String::from("# S6: the numbers\n\n");
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let _ = writeln!(
        out,
        "Written by `cargo run`. Everything but the hooks' times is simulated time and the same \
         on every PC; the hooks' times are this PC's, from a **{build}** build.\n"
    );
    cases(&mut out);
    by_hand(&mut out);
    polls(&mut out);
    timers(&mut out);
    hooks(&mut out);
    script_lines(&mut out);
    out
}

/// A length for a table.
fn length(ms: Ms) -> String {
    if ms < 10 * SECOND {
        format!("{ms} ms")
    } else {
        format!("{}.{} s", ms / SECOND, ms % SECOND / 100)
    }
}

fn percent(part: Ms, whole: Ms) -> String {
    format!("{:.2} %", part as f64 * 100.0 / whole as f64)
}

/// How long the main job had what it needs of the bot.
fn had(sim: &Sim) -> Ms {
    let spans = sim.arbiter.trace.spans.iter();
    spans
        .filter(|span| span.lane == MAIN)
        .map(|span| span.to - span.from)
        .sum()
}

fn cases(out: &mut String) {
    out.push_str(
        "## The nine cases\n\n\
         - **Wait:** from the moment a task or a click asked to the moment its turn began.\n\
         - **Farm without the bot:** paused, or the bot was away.\n\
         - **Not finished:** turns the watchdog or a failure ended, and turns a kick or a death cut off.\n\
         - **Not theirs:** actions a script tried with something it didn't have. It must be 0.\n\n\
         | Case | Variant | Turns | Not finished | Longest wait | Middle wait | Pauses | Farm without the bot | Its button up | Not theirs |\n\
         |---|---|---|---|---|---|---|---|---|---|\n",
    );
    for scenario in Scenario::ALL {
        for rules in variants() {
            let run = play(scenario, rules);
            let Run { sim, .. } = &run;
            let stats = &sim.arbiter.stats;
            let mut waits: Vec<Ms> = stats
                .turns
                .iter()
                .map(|turn| turn.started - turn.asked)
                .collect();
            waits.sort_unstable();
            let unfinished = stats
                .turns
                .iter()
                .filter(|turn| turn.ending != Ending::Finished);
            let total = sim.world.now;
            let _ = writeln!(
                out,
                "| {}. {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                scenario.number(),
                scenario.title(),
                name(rules),
                stats.turns.len(),
                unfinished.count(),
                length(waits.last().copied().unwrap_or_default()),
                length(waits.get(waits.len() / 2).copied().unwrap_or_default()),
                stats.pauses,
                percent(total - had(sim), total),
                percent(total - sim.world.counts.farming, total),
                stats.foreign,
            );
        }
    }
    out.push('\n');
}

/// Two hours of `sim`, and a minute so the last errand is over.
fn two_hours(mut sim: Sim) -> Sim {
    sim.run_to(2 * HOUR + MINUTE);
    let now = sim.world.now;
    sim.arbiter.trace.close(now);
    sim
}

fn by_hand(out: &mut String) {
    out.push_str(
        "## Two hours, against the one script that does it all by hand\n\n\
         | What runs | Berries | Farming | Lost to the farm alone | Sales | Payouts | Bread eaten |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let v2 = Rules::new(Style::Hooks, Leases::One);
    let alone = two_hours(Sim::new(vec![scripts::farm(Style::Hooks)], v2));
    let whole = alone.world.counts.farming;
    let mut row = |what: &str, sim: &Sim| {
        let counts = &sim.world.counts;
        let _ = writeln!(
            out,
            "| {what} | {} | {} | {} | {} | {} | {} |",
            counts.berries,
            crate::clock(counts.farming),
            length(whole - counts.farming),
            counts.sales,
            counts.payouts,
            counts.bread_eaten,
        );
    };
    row("The farm alone", &alone);
    row(
        "One script by hand",
        &two_hours(Sim::new(vec![scripts::by_hand()], v2)),
    );
    for rules in variants() {
        row(
            &format!("Jobs and tasks: {}", name(rules)),
            &play(Scenario::TwoHours, rules).sim,
        );
    }
    let plain = scripts::main_job("Berry farm", scripts::FARM[0], Needs::BODY);
    let style = Style::Hooks;
    let specs = vec![
        plain,
        scripts::sell(style),
        scripts::pay_out(style),
        scripts::eat(style),
    ];
    row(
        "Jobs and tasks: V2, one lease, a farm without the two hooks",
        &two_hours(Sim::new(specs, v2)),
    );
    out.push('\n');
}

/// What a value on the screen that's read again and again costs the farm.
fn polls(out: &mut String) {
    out.push_str(
        "## The balance asked for again and again, as for a number on the bot's page\n\n\
         An hour of farming with “Check balance” as a task.\n\n\
         | Asked every | Variant | Farm without the bot | Pauses | A check takes |\n\
         |---|---|---|---|---|\n",
    );
    for every in [MINUTE, 10 * SECOND] {
        for leases in [Leases::One, Leases::Two] {
            let rules = Rules::new(Style::Hooks, leases);
            let check = due(scripts::check_balance(rules.style), every, every);
            let mut sim = Sim::new(vec![scripts::farm(rules.style), check], rules);
            sim.run_to(HOUR + SECOND);
            let now = sim.world.now;
            sim.arbiter.trace.close(now);
            let turns = &sim.arbiter.stats.turns;
            let took = turns
                .iter()
                .map(|turn| turn.ended - turn.started)
                .max()
                .unwrap_or(0);
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                length(every),
                name(rules),
                percent(now - had(&sim), now),
                sim.arbiter.stats.pauses,
                length(took),
            );
        }
    }
    out.push('\n');
}

fn timers(out: &mut String) {
    out.push_str(
        "## What the farm's timers do when it's back\n\n\
         The farm looks at each of its two rows once a minute, half a minute apart. It's paused \
         for ten minutes; this is the ten minutes after.\n\n\
         | Its timers | Looks west | Looks east | Looks refused |\n\
         |---|---|---|---|\n",
    );
    let v2 = Rules::new(Style::Hooks, Leases::One);
    let all_at_once = Rules {
        timers: Timers::AllAtOnce,
        ..v2
    };
    for (what, rules) in [
        (
            "V1: start over",
            Rules::new(Style::LikeADisconnect, Leases::One),
        ),
        ("V2: stood still meanwhile", v2),
        ("V2: what came due runs at the return", all_at_once),
    ] {
        let mut sim = Sim::new(vec![scripts::farm(rules.style)], rules);
        sim.run_to(4 * MINUTE + 10 * SECOND);
        sim.arbiter.take_over(10 * MINUTE, sim.world.now);
        sim.settle();
        sim.run_until("the return", 11 * MINUTE, |sim| {
            sim.arbiter.is_calm() && !sim.world.person
        });
        let before = sim.world.counts.clone();
        sim.run_for(10 * MINUTE);
        let _ = writeln!(
            out,
            "| {what} | {} | {} | {} |",
            sim.world.counts.looks_west - before.looks_west,
            sim.world.counts.looks_east - before.looks_east,
            sim.arbiter
                .stats
                .refused
                .get(&(MAIN, "look", "too_soon"))
                .unwrap_or(&0),
        );
    }
    out.push('\n');
}

fn hooks(out: &mut String) {
    out.push_str(
        "## How long a hook takes\n\n\
         From the two hours in V2 with one lease, and the one script by hand. A hook may take 5 ms \
         and 10,000 operations.\n\n\
         | Script | Hook | Runs | Middle | 99 of 100 | Longest | Most operations |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let rules = Rules::new(Style::Hooks, Leases::One);
    let jobs = play(Scenario::TwoHours, rules).sim;
    let one = two_hours(Sim::new(vec![scripts::by_hand()], rules));
    for sim in [&jobs, &one] {
        let mut kinds: BTreeMap<(usize, &str), Vec<HookTime>> = BTreeMap::new();
        for time in &sim.arbiter.stats.hooks {
            kinds.entry((time.unit, time.hook)).or_default().push(*time);
        }
        for ((unit, hook), mut times) in kinds {
            times.sort_by_key(|time| time.nanos);
            let micros = |index: usize| {
                let nanos = times[index.min(times.len() - 1)].nanos;
                format!("{}.{} µs", nanos / 1000, nanos % 1000 / 100)
            };
            let _ = writeln!(
                out,
                "| {} | `{hook}` | {} | {} | {} | {} | {} |",
                sim.arbiter.unit_name(unit),
                times.len(),
                micros(times.len() / 2),
                micros(times.len() * 99 / 100),
                micros(times.len()),
                times.iter().map(|time| time.operations).max().unwrap_or(0),
            );
        }
    }
    let program = scripts::program(scripts::SELL[1]);
    let watch = Instant::now();
    let many: Vec<Instance> = (0..1000)
        .map(|seed| {
            Instance::new(
                Arc::clone(&program),
                seed,
                Arc::new(ManualStopwatch::standing()),
            )
        })
        .collect();
    let each = watch.elapsed().as_nanos() / 1000;
    let _ = writeln!(
        out,
        "\nA new instance takes {}.{} µs (the mean of {}), so a new one at every click is cheap.\n",
        each / 1000,
        each % 1000 / 100,
        many.len(),
    );
}

fn script_lines(out: &mut String) {
    out.push_str(
        "## How many lines a script is\n\n\
         Without comments and blank lines. V2's lines for the reserved names \
         (`\"s6:run\" => …`) stand for hooks the engine would have.\n\n\
         | Script | V1 | V2 |\n|---|---|---|\n",
    );
    let files = [
        ("Farm (the main job)", scripts::FARM),
        ("Sell (a task, and the action “Sell now”)", scripts::SELL),
        ("Pay out (a task)", scripts::PAY_OUT),
        ("Eat (a task)", scripts::EAT),
        ("Check balance (an action)", scripts::CHECK_BALANCE),
    ];
    for (what, [one, two]) in files {
        let _ = writeln!(out, "| {what} | {} | {} |", lines(one), lines(two));
    }
    let sum = |variant: usize| -> usize {
        files[..4]
            .iter()
            .map(|(_, files)| lines(files[variant]))
            .sum()
    };
    let _ = writeln!(
        out,
        "| **Farm, Sell, Pay out and Eat together** | {} | {} |",
        sum(0),
        sum(1)
    );
    let by_hand = lines(scripts::BY_HAND);
    let _ = writeln!(
        out,
        "| **The one script that does the four by hand** | {by_hand} | {by_hand} |"
    );
}
