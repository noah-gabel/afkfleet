//! The server's sidebar on a real server, through `SessionHandle::sidebar`
//! (Plan.md P18.11; `docs/spikes/S5.md`).
//!
//! A vanilla server builds each line in every way it can, with the game's own
//! commands. The `MEASURE` lines say what the bot saw of each.

use std::time::Instant;

use fleet_core::hud::{Label, Sidebar, SidebarLine, Value, ValueKind, ValueRead};
use fleet_core::mc::SessionHandle as _;

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, WITHIN, within};
use crate::screens::{Bench, FEET, NAME};

/// A line, the commands that build it, and what a player reads there.
struct Way {
    /// How the line is built, for the measurements.
    how: &'static str,
    /// Whose score it is. An owner without spaces, which no command takes.
    owner: &'static str,
    commands: &'static [&'static str],
    /// What a preset would name, a colon included: the value is all behind it.
    label: &'static str,
    /// The value's text, as the server wrote it, and its amount.
    value: (&'static str, f64),
    /// The whole line, a box for its icon.
    line: &'static str,
}

/// Top first: each has one score less than the one before. The objective's
/// own format is a blank number, so a line without a format shows none.
const WAYS: [Way; 9] = [
    Way {
        how: "the owner's name, and the objective's blank number",
        owner: "Owner:1,1M",
        commands: &[],
        label: "Owner:",
        value: ("1,1M", 1.1e6),
        line: "Owner:1,1M",
    },
    Way {
        how: "the entry's display name, in two colours",
        owner: "shown",
        commands: &[
            r#"scoreboard players display name shown hud {"text":"Shown ","color":"gray","extra":[{"text":"1,2M","color":"gold"}]}"#,
        ],
        label: "Shown",
        value: ("1,2M", 1.2e6),
        line: "Shown 1,2M",
    },
    Way {
        how: "a fixed number behind the display name",
        owner: "fixed",
        commands: &[
            r#"scoreboard players display name fixed hud "Fixed""#,
            r#"scoreboard players display numberformat fixed hud fixed {"text":"1,3M","color":"aqua"}"#,
        ],
        label: "Fixed",
        value: ("1,3M", 1.3e6),
        line: "Fixed|1,3M",
    },
    Way {
        how: "a team's prefix and suffix around an owner of codes",
        owner: "§a§r",
        commands: &[
            "team add line",
            r#"team modify line prefix {"text":"Team ","color":"gray"}"#,
            r#"team modify line suffix {"text":"1,4M","color":"green"}"#,
            "team join line §a§r",
        ],
        label: "Team",
        value: ("1,4M", 1.4e6),
        line: "Team 1,4M",
    },
    // What follows in a list is a part of its first text, font and all: hence
    // the empty one in front.
    Way {
        how: "an icon in a font of the server's own in front of the label",
        owner: "glyph",
        commands: &[
            r#"scoreboard players display name glyph hud ["",{"text":"ab","font":"example:hud"}," Glyph 1,5M"]"#,
        ],
        label: "Glyph",
        value: ("1,5M", 1.5e6),
        line: "Glyph 1,5M",
    },
    Way {
        how: "a translation nobody has, with its fallback",
        owner: "translated",
        commands: &[
            r#"scoreboard players display name translated hud {"translate":"hud.example.money","fallback":"Word %s","with":["1,6M"]}"#,
        ],
        label: "Word",
        value: ("1,6M", 1.6e6),
        line: "Word 1,6M",
    },
    // The form of the server the first preset is for, by the spike's second
    // run: all of it in the prefix, with a dark shadow, and no number by the
    // objective's format, not by one of its own.
    Way {
        how: "all in the prefix: spaces, an icon, the label, the value, spaces",
        owner: "§1",
        commands: &[
            "team add money",
            "team modify money prefix {\"text\":\"  \u{E123} Money 1,23M  \",\"shadow_color\":-16777216}",
            "team join money §1",
        ],
        label: "Money",
        value: ("1,23M", 1.23e6),
        line: "Money 1,23M",
    },
    Way {
        how: "a formatting code in the text itself",
        owner: "legacy",
        commands: &[r#"scoreboard players display name legacy hud "§6Legacy §l1,7K""#],
        label: "Legacy",
        value: ("1,7K", 1.7e3),
        line: "Legacy 1,7K",
    },
    Way {
        how: "the owner's name, and a blank number of its own",
        owner: "Own:1,8M",
        commands: &["scoreboard players display numberformat Own:1,8M hud blank"],
        label: "Own:",
        value: ("1,8M", 1.8e6),
        line: "Own:1,8M",
    },
];

#[tokio::test(flavor = "multi_thread")]
async fn slow_sidebar_on_vanilla() {
    let mut bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;
    assert_eq!(sidebar(&bench).await.lines(), Some(Vec::new()));

    every_way_a_line_is_built(&bench).await;
    the_objectives_own_format(&bench).await;
    a_place_is_never_given_out(&bench).await;
    what_a_player_doesnt_read_as_written(&bench).await;
    a_value_that_changes(&bench).await;
    a_line_that_goes(&bench).await;
    the_sidebar_of_the_bots_team(&bench).await;
    another_world_keeps_it(&bench).await;
    a_line_with_an_icon_azalea_cant_read(&mut bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

async fn sidebar(bench: &Bench) -> Sidebar {
    within("the sidebar", bench.session.sidebar())
        .await
        .expect("the session answers")
}

/// Each line as it's shown, its number behind a bar; `?` for one that isn't
/// known, and `(a place)` for one that is held back.
fn lines(sidebar: &Sidebar) -> Vec<String> {
    let Some(lines) = sidebar.lines() else {
        return vec!["(not known)".to_owned()];
    };
    lines
        .iter()
        .map(|line| match line {
            SidebarLine::Shown { text, number } if number.as_str().is_empty() => {
                text.as_str().to_owned()
            }
            SidebarLine::Shown { text, number } => {
                format!("{}|{}", text.as_str(), number.as_str())
            }
            SidebarLine::Coordinates => "(a place)".to_owned(),
            SidebarLine::NotKnown => "?".to_owned(),
        })
        .collect()
}

fn read(sidebar: &Sidebar, label: &str) -> ValueRead {
    let label = Label::try_new(label).unwrap();
    sidebar.read(&label, ValueKind::Amount { mark: None })
}

/// The amount behind `label` and its text, if it's read for certain.
fn amount(sidebar: &Sidebar, label: &str) -> Option<(String, f64)> {
    match read(sidebar, label) {
        ValueRead::Read {
            value: Value::Amount(amount),
            text,
        } => Some((text.as_str().to_owned(), amount)),
        _ => None,
    }
}

fn is(known: &Sidebar, label: &str, text: &str, value: f64) -> bool {
    amount(known, label).is_some_and(|(seen, amount)| seen == text && (amount - value).abs() < 1e-3)
}

/// Waits until the sidebar satisfies `done`, a game tick at a time.
async fn until(bench: &Bench, what: &str, done: impl Fn(&Sidebar) -> bool) -> Sidebar {
    let deadline = Instant::now() + WITHIN;
    loop {
        let seen = sidebar(bench).await;
        if done(&seen) {
            return seen;
        }
        assert!(
            Instant::now() < deadline,
            "{}: {what} didn't happen; the bot sees {:#?}",
            bench.name,
            lines(&seen)
        );
        ticks_pass(&bench.session, 1).await;
    }
}

fn measure(bench: &Bench, what: &str, seen: &Sidebar) {
    eprintln!("MEASURE {} sidebar: {what}: {:?}", bench.name, lines(seen));
}

/// Every line at once, as a server has them, each found by its label.
async fn every_way_a_line_is_built(bench: &Bench) {
    bench.rcon("scoreboard objectives add hud dummy").await;
    bench
        .rcon("scoreboard objectives modify hud numberformat blank")
        .await;
    bench
        .rcon("scoreboard objectives setdisplay sidebar hud")
        .await;
    for (way, score) in WAYS.iter().zip((1..=WAYS.len()).rev()) {
        bench
            .rcon(&format!("scoreboard players set {} hud {score}", way.owner))
            .await;
        for command in way.commands {
            let answer = bench.rcon(command).await;
            assert!(!answer.contains("<--"), "{command}: {answer}");
        }
    }

    let expected: Vec<&str> = WAYS.iter().map(|way| way.line).collect();
    let seen = until(bench, "every line", |seen| lines(seen) == expected).await;

    for way in &WAYS {
        let (text, value) = way.value;
        assert!(
            is(&seen, way.label, text, value),
            "{}: {:?}",
            way.how,
            read(&seen, way.label)
        );
        eprintln!(
            "MEASURE {} sidebar: {}: shown {:?}, read {:?}",
            bench.name,
            way.how,
            way.line,
            amount(&seen, way.label)
        );
    }
    assert_eq!(read(&seen, "Nowhere"), ValueRead::Missing);
}

/// Every line without a format of its own changes with one packet of the
/// objective's.
async fn the_objectives_own_format(bench: &Bench) {
    bench
        .rcon(r#"scoreboard players display name shown hud "Shown""#)
        .await;
    bench
        .rcon(r#"scoreboard objectives modify hud numberformat fixed {"text":"2,2M"}"#)
        .await;

    let seen = until(bench, "the objective's fixed number", |seen| {
        is(seen, "Shown", "2,2M", 2.2e6)
    })
    .await;

    measure(bench, "the objective's fixed number", &seen);
    // Two texts, each a value: nobody can say which is meant.
    assert_eq!(amount(&seen, "Glyph"), None);
    assert_eq!(amount(&seen, "Money"), None);
    // An entry's own format wins.
    assert!(is(&seen, "Fixed", "1,3M", 1.3e6));
    assert!(is(&seen, "Own:", "1,8M", 1.8e6));

    // And without any, the score itself is drawn, which is no value.
    bench
        .rcon("scoreboard objectives modify hud numberformat")
        .await;
    let seen = until(bench, "the scores", |seen| {
        lines(seen).iter().any(|line| line == "Shown|8")
    })
    .await;
    measure(bench, "no format at all", &seen);
    assert_eq!(amount(&seen, "Shown"), None);
    bench
        .rcon("scoreboard objectives modify hud numberformat blank")
        .await;
    until(bench, "no numbers", |seen| is(seen, "Glyph", "1,5M", 1.5e6)).await;
}

async fn a_place_is_never_given_out(bench: &Bench) {
    bench.rcon("scoreboard players set where hud 99").await;
    bench
        .rcon(r#"scoreboard players display name where hud "XYZ: 12 64 -7""#)
        .await;

    let seen = until(bench, "a line with a place", |seen| {
        lines(seen).first().is_some_and(|line| line == "(a place)")
    })
    .await;

    measure(bench, "a line with coordinates", &seen);
    assert_eq!(read(&seen, "XYZ"), ValueRead::NotKnown);
    bench.rcon("scoreboard players reset where hud").await;
    until(bench, "the place gone", |seen| {
        !lines(seen).contains(&"(a place)".to_owned())
    })
    .await;
}

/// Characters that are drawn as others all the time, and an amount that's
/// struck through: each is the server's own text and never an amount, however
/// the server says it.
async fn what_a_player_doesnt_read_as_written(bench: &Bench) {
    for (how, commands) in [
        (
            "obfuscated",
            [
                r#"scoreboard players display name hidden hud ["Hidden ",{"text":"00000","obfuscated":true}]"#,
                "scoreboard players display numberformat hidden hud blank",
            ],
        ),
        (
            "obfuscated by a code",
            [
                r#"scoreboard players display name hidden hud "Hidden §k12345""#,
                "scoreboard players display numberformat hidden hud blank",
            ],
        ),
        (
            "struck through",
            [
                r#"scoreboard players display name hidden hud ["Hidden ",{"text":"500","strikethrough":true}]"#,
                "scoreboard players display numberformat hidden hud blank",
            ],
        ),
        (
            "struck through in the number's place",
            [
                r#"scoreboard players display name hidden hud "Hidden""#,
                r#"scoreboard players display numberformat hidden hud fixed {"text":"500","strikethrough":true}"#,
            ],
        ),
    ] {
        bench.rcon("scoreboard players set hidden hud 99").await;
        for command in commands {
            let answer = bench.rcon(command).await;
            assert!(!answer.contains("<--"), "{command}: {answer}");
        }

        let seen = until(bench, how, |seen| {
            lines(seen)
                .first()
                .is_some_and(|line| line.starts_with("Hidden") && line.ends_with('□'))
        })
        .await;

        measure(bench, how, &seen);
        let told = read(&seen, "Hidden");
        assert!(
            matches!(&told, ValueRead::OwnText(own) if own.as_str() == "□"),
            "{how}: {told:?}"
        );
        bench.rcon("scoreboard players reset hidden hud").await;
        until(bench, "the line gone", |seen| {
            read(seen, "Hidden") == ValueRead::Missing
        })
        .await;
    }
}

/// A change comes in the team's packet alone, no score with it.
async fn a_value_that_changes(bench: &Bench) {
    let started = Instant::now();
    bench
        .rcon("team modify money prefix {\"text\":\"  \u{E123} Money 2,34M  \",\"shadow_color\":-16777216}")
        .await;

    let seen = until(bench, "the new value", |seen| {
        is(seen, "Money", "2,34M", 2.34e6)
    })
    .await;

    eprintln!(
        "MEASURE {} sidebar: a changed prefix, seen {:?} after its command was given",
        bench.name,
        started.elapsed()
    );
    // No other line is touched.
    assert!(is(&seen, "Team", "1,4M", 1.4e6));
}

async fn a_line_that_goes(bench: &Bench) {
    bench.rcon("scoreboard players reset §1 hud").await;

    let seen = until(bench, "the line gone", |seen| {
        read(seen, "Money") == ValueRead::Missing
    })
    .await;

    measure(bench, "a line reset", &seen);
    bench.rcon("scoreboard players set §1 hud 2").await;
    until(bench, "the line back", |seen| {
        is(seen, "Money", "2,34M", 2.34e6)
    })
    .await;
}

/// The sidebar of a team's colour wins for a player in it.
async fn the_sidebar_of_the_bots_team(bench: &Bench) {
    for command in [
        "scoreboard objectives add red dummy",
        "scoreboard objectives modify red numberformat blank",
        "scoreboard players set Red:3,3M red 1",
        "scoreboard objectives setdisplay sidebar.team.red red",
        "team add red",
        "team modify red color red",
    ] {
        bench.rcon(command).await;
    }
    ticks_pass(&bench.session, 5).await;
    let before = sidebar(bench).await;
    assert_eq!(read(&before, "Red:"), ValueRead::Missing);
    assert!(is(&before, "Money", "2,34M", 2.34e6));

    bench.rcon(&format!("team join red {NAME}")).await;
    let seen = until(bench, "the team's sidebar", |seen| {
        is(seen, "Red:", "3,3M", 3.3e6)
    })
    .await;
    measure(bench, "of the bot's team", &seen);
    assert_eq!(lines(&seen), ["Red:3,3M"]);

    bench.rcon(&format!("team leave {NAME}")).await;
    until(bench, "everybody's sidebar", |seen| {
        is(seen, "Money", "2,34M", 2.34e6)
    })
    .await;
}

/// A respawn packet takes the bot to another world. The server says nothing
/// of its scoreboard again, and a client keeps it.
async fn another_world_keeps_it(bench: &Bench) {
    let before = lines(&sidebar(bench).await);
    bench
        .rcon(&format!(
            "execute in minecraft:the_nether run tp {NAME} 0.5 128 0.5"
        ))
        .await;
    until_in(bench, "minecraft:the_nether").await;

    let there = sidebar(bench).await;
    measure(bench, "in the nether", &there);
    assert_eq!(lines(&there), before);

    bench
        .rcon(&format!(
            "execute in minecraft:overworld run tp {NAME} 0.5 {FEET} 0.5"
        ))
        .await;
    until_in(bench, "minecraft:overworld").await;
}

/// Waits until the bot is placed in `dimension`.
async fn until_in(bench: &Bench, dimension: &str) {
    crate::live::until(bench, dimension, |known| {
        known
            .place()
            .is_some_and(|place| place.dimension().as_str() == dimension)
    })
    .await;
}

/// azalea reads no text with an icon that has none (ADR-0064): the packet is
/// lost, and with it whatever it may have changed. A line is known again as
/// soon as the server says it again, and a join says all of them.
async fn a_line_with_an_icon_azalea_cant_read(bench: &mut Bench) {
    bench
        .rcon(r#"scoreboard players display name legacy hud [{"sprite":"item/emerald","atlas":"minecraft:items"}," Legacy 9,9K"]"#)
        .await;

    let seen = until(bench, "the lost packet", |seen| {
        read(seen, "Money") == ValueRead::NotKnown
    })
    .await;
    measure(bench, "behind a packet azalea couldn't read", &seen);
    assert!(lines(&seen).iter().all(|line| line == "?"));

    // Its score again, by which a server says the whole entry.
    bench.rcon("scoreboard players set §1 hud 3").await;
    let seen = until(bench, "the line told again", |seen| {
        is(seen, "Money", "2,34M", 2.34e6)
    })
    .await;
    measure(bench, "one line told again", &seen);
    assert_eq!(read(&seen, "Team"), ValueRead::NotKnown);

    bench
        .rcon(r#"scoreboard players display name legacy hud "Legacy 9,9K""#)
        .await;
    bench.rejoin().await;
    let seen = until(bench, "every line after a join", |seen| {
        is(seen, "Legacy", "9,9K", 9.9e3) && is(seen, "Money", "2,34M", 2.34e6)
    })
    .await;
    measure(bench, "after a join", &seen);
    assert!(!lines(&seen).contains(&"?".to_owned()));
}
