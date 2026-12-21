//! The app's list of screens whose slots aren't read against fleet-core's
//! (Plan.md P17.20): `packages/ui/src/features/bots/sight.ts` declares them
//! once, `const UNREAD: ReadonlySet<string> = new Set([…]);`, by each kind's
//! name as `GET /bots/{id}/screen` carries it. This test reads that set and
//! fails on a kind that shows no slot and is missing from it, and on a name
//! in it that isn't such a kind, so a screen whose slots aren't read can
//! never show "All empty." in the app.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use fleet_api_types::screen::BotScreenResponse;
use fleet_core::script::menu::{Item, Screen, ScreenKind};

/// Where the set starts, after its name and type.
const OPENING: &str = "const UNREAD: ReadonlySet<string> = new Set([";
/// Where it ends.
const CLOSING: &str = "]);";

/// The name `GET /bots/{id}/screen` gives a screen of `kind`.
fn wire_name(kind: ScreenKind) -> String {
    let screen = Screen::shown(kind, "Screen", core::iter::empty::<Option<Item>>(), None);
    let answer = BotScreenResponse::of_screen(&screen, None);
    answer.screen.unwrap().kind.as_str().to_owned()
}

/// Every kind whose slots fleet-core doesn't show, by its name on the wire.
fn expected() -> BTreeSet<String> {
    ScreenKind::ALL
        .into_iter()
        .filter(|kind| !kind.shows_slots())
        .map(wire_name)
        .collect()
}

/// The names in `text`'s one `UNREAD` set, as Biome writes it on one line
/// or over several; refuses a second declaration, a name that isn't a
/// quoted kind's name, and a name given twice.
fn parse(text: &str) -> Result<BTreeSet<String>, String> {
    let (_, from) = text
        .split_once(OPENING)
        .ok_or_else(|| format!("no `{OPENING}…{CLOSING}`"))?;
    if from.contains(OPENING) {
        return Err("UNREAD is declared twice".to_owned());
    }
    let (inside, _) = from
        .split_once(CLOSING)
        .ok_or_else(|| format!("the set doesn't end with `{CLOSING}`"))?;
    let items: Vec<&str> = inside.split(',').map(str::trim).collect();
    // Biome ends a set it writes over several lines with a comma.
    let items = match items.split_last() {
        Some((&"", before)) => before,
        _ => items.as_slice(),
    };
    let mut names = BTreeSet::new();
    for item in items {
        let name = item
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .filter(|name| {
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            })
            .ok_or_else(|| format!("not a kind's name: {item:?}"))?;
        if !names.insert(name.to_owned()) {
            return Err(format!("{name} is in the set twice"));
        }
    }
    Ok(names)
}

#[test]
fn the_apps_unread_screens_are_exactly_the_ones_fleet_core_shows_no_slot_of() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/src/features/bots/sight.ts");
    let text = fs::read_to_string(&path).unwrap();

    let unread = parse(&text).unwrap();

    assert_eq!(unread, expected());
}

#[test]
fn every_screens_name_on_the_wire_is_its_name_in_a_script() {
    for kind in ScreenKind::ALL {
        assert_eq!(wire_name(kind), kind.as_str(), "{kind:?}");
    }
}

#[test]
fn the_parser_reads_one_set_on_one_line_or_over_several() {
    let one_line =
        "// a comment\nconst UNREAD: ReadonlySet<string> = new Set([\"jukebox\", \"lectern\"]);\n";
    let several =
        "const UNREAD: ReadonlySet<string> = new Set([\n  \"jukebox\",\n  \"lectern\",\n]);\n";
    let none = "const UNREAD: ReadonlySet<string> = new Set([]);\n";

    let names = BTreeSet::from(["jukebox".to_owned(), "lectern".to_owned()]);
    assert_eq!(parse(one_line), Ok(names.clone()));
    assert_eq!(parse(several), Ok(names));
    assert_eq!(parse(none), Ok(BTreeSet::new()));
}

#[test]
fn the_parser_refuses_anything_but_one_set_of_kind_names() {
    for text in [
        "const UNREAD = new Set([\"jukebox\"]);\n",
        "const UNREAD: ReadonlySet<string> = new Set([\"jukebox\"]);\nconst UNREAD: ReadonlySet<string> = new Set([\"lectern\"]);\n",
        "const UNREAD: ReadonlySet<string> = new Set([\"jukebox\"\n",
        "const UNREAD: ReadonlySet<string> = new Set([\"jukebox\", \"jukebox\"]);\n",
        "const UNREAD: ReadonlySet<string> = new Set(['jukebox']);\n",
        "const UNREAD: ReadonlySet<string> = new Set([JUKEBOX]);\n",
        "const UNREAD: ReadonlySet<string> = new Set([\"jukebox\", , \"lectern\"]);\n",
        "const UNREAD: ReadonlySet<string> = new Set([\"\"]);\n",
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
}
