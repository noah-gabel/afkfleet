//! `s6-timeline.html`: every case in every variant, in one file that opens from disk.

use core::fmt::Write as _;

use crate::arbiter::{Leases, Role, Rules, Style, Timers};
use crate::scenarios::{Run, Scenario, play, variants};

const TEMPLATE: &str = include_str!("timeline.html");

/// The page, with the data of every run in it.
#[must_use]
pub fn page() -> String {
    let mut scenarios = Vec::new();
    let mut runs = Vec::new();
    for scenario in Scenario::ALL {
        scenarios.push(format!(
            "{{\"title\":{},\"about\":{}}}",
            text(scenario.title()),
            text(scenario.about())
        ));
        for rules in variants() {
            runs.push(run(&play(scenario, rules)));
        }
        if scenario == Scenario::PersonPlays {
            for leases in [Leases::One, Leases::Two] {
                let rules = Rules {
                    timers: Timers::AllAtOnce,
                    ..Rules::new(Style::Hooks, leases)
                };
                runs.push(run(&play(scenario, rules)));
            }
        }
    }
    let data = format!(
        "{{\"scenarios\":[{}],\n\"runs\":[{}]}}",
        scenarios.join(","),
        runs.join(",\n")
    );
    // Nothing in the data may end the script element it stands in.
    TEMPLATE.replace("/*DATA*/null", &data.replace("</", "<\\/"))
}

fn run(run: &Run) -> String {
    let arbiter = &run.sim.arbiter;
    let trace = &arbiter.trace;
    let person = trace.lanes.len() - 1;
    let lanes = trace.lanes.iter().enumerate().map(|(lane, name)| {
        let role = if lane == person {
            "person"
        } else {
            match arbiter.role(lane) {
                Role::Main => "main",
                Role::Task => "task",
                Role::Action => "action",
            }
        };
        format!("[{},\"{role}\"]", text(name))
    });
    let spans = trace.spans.iter().map(|span| {
        format!(
            "[{},\"{}\",{},{}]",
            span.lane,
            span.needs.name(),
            span.from,
            span.to
        )
    });
    let marks = trace.marks.iter().map(|mark| {
        format!(
            "[{},{},\"{}\",{}]",
            mark.lane,
            mark.at,
            mark.kind.name(),
            text(&mark.text)
        )
    });
    let button = trace
        .button
        .iter()
        .map(|(from, to)| format!("[{from},{to}]"));
    let join = |parts: &mut dyn Iterator<Item = String>| parts.collect::<Vec<_>>().join(",");
    let waits = arbiter
        .stats
        .turns
        .iter()
        .map(|turn| turn.started - turn.asked);
    format!(
        "{{\"scenario\":{},\"style\":{},\"leases\":{},\"atOnce\":{},\"end\":{},\"focus\":[{},{}],\
         \"farming\":{},\"wait\":{},\"lanes\":[{}],\"spans\":[{}],\"button\":[{}],\"marks\":[{}]}}",
        run.scenario.number(),
        if run.rules.style == Style::Hooks {
            2
        } else {
            1
        },
        if run.rules.leases == Leases::Two {
            2
        } else {
            1
        },
        run.rules.timers == Timers::AllAtOnce,
        run.sim.world.now,
        run.focus.0,
        run.focus.1,
        run.sim.world.counts.farming,
        waits.max().unwrap_or(0),
        join(&mut lanes.into_iter()),
        join(&mut spans.into_iter()),
        join(&mut button.into_iter()),
        join(&mut marks.into_iter()),
    )
}

/// `raw` as a JSON text.
fn text(raw: &str) -> String {
    let mut out = String::from("\"");
    for letter in raw.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            letter if letter < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(letter));
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}
