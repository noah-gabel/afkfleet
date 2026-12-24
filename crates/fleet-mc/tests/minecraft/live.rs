//! A bot's live facts on real servers, through `SessionHandle::facts`
//! (Plan.md P18.7; ADR-0063).
//!
//! **The trap they pin:** while a container is open, a server tells the
//! bot's 36 slots in the container's own window and says nothing of the
//! bot's own window 0, so that one goes stale. The `MEASURE` lines say what
//! the server told while a container was open: nothing of the armor and the
//! offhand, on either server.

use std::time::Instant;

use fleet_core::live::{
    Food, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, MaxHealth, SlotValue,
};
use fleet_core::mc::SessionHandle as _;

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, WITHIN, within};
use crate::screens::{Bench, FEET, NAME, lock};

/// The chest east of the bot, and the lectern west of it.
const CHEST: (i32, i32, i32) = (2, FEET, 0);
const LECTERN: (i32, i32, i32) = (-2, FEET, 0);

/// The helmet's slot and the offhand's.
const HEAD: u16 = 5;
const OFFHAND: u16 = 45;

#[tokio::test(flavor = "multi_thread")]
async fn slow_live_facts_on_vanilla() {
    let mut bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;

    the_slots_while_a_container_is_open(&mut bench).await;
    the_vitals_and_the_place(&bench).await;
    a_maximum_that_isnt_20_after_a_join(&mut bench).await;
    another_world(&bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_live_facts_on_paper() {
    let mut bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;

    the_slots_while_a_container_is_open(&mut bench).await;
    the_vitals_and_the_place(&bench).await;
    a_maximum_that_isnt_20_after_a_join(&mut bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

async fn facts(bench: &Bench, parts: LiveParts) -> LiveFacts {
    within("the facts", bench.session.facts(parts))
        .await
        .expect("the session answers")
}

/// Waits until the facts satisfy `done`, a game tick at a time.
async fn until(bench: &Bench, what: &str, done: impl Fn(&LiveFacts) -> bool) -> LiveFacts {
    let deadline = Instant::now() + WITHIN;
    loop {
        let known = facts(bench, LiveParts::ALL).await;
        if done(&known) {
            return known;
        }
        assert!(
            Instant::now() < deadline,
            "{}: {what} isn't among the facts: {}\nheard: {:#?}",
            bench.name,
            shown(&known),
            lock(&bench.wire).heard
        );
        ticks_pass(&bench.session, 1).await;
    }
}

/// The facts in a few lines: every slot that isn't empty.
fn shown(known: &LiveFacts) -> String {
    let slots: Vec<String> = LiveSlot::all()
        .filter_map(|slot| match known.slot(slot) {
            SlotValue::NotKnown => Some(format!("{}: not known", slot.get())),
            SlotValue::Empty => None,
            SlotValue::Item(item) => Some(format!("{}: {}", slot.get(), named(item))),
        })
        .collect();
    format!(
        "{:?}, {:?}, held {:?}, slots {slots:?}",
        known.vitals(),
        known.place(),
        known.held()
    )
}

fn named(item: &LiveItem) -> String {
    format!("{} {}", item.item().count(), item.item().id().as_str())
}

fn slot(index: u16) -> LiveSlot {
    LiveSlot::try_new(index).unwrap()
}

/// What the facts say of slot `index`: `None` if it isn't known, an empty
/// text for an empty slot.
fn at(known: &LiveFacts, index: u16) -> Option<String> {
    match known.slot(slot(index)) {
        SlotValue::NotKnown => None,
        SlotValue::Empty => Some(String::new()),
        SlotValue::Item(item) => Some(named(item)),
    }
}

fn holds(known: &LiveFacts, index: u16, what: &str) -> bool {
    at(known, index).as_deref() == Some(what)
}

/// What the server said since `before` lines were heard.
fn heard_since(bench: &Bench, before: usize) -> Vec<String> {
    (lock(&bench.wire).heard.iter().skip(before).cloned()).collect()
}

fn heard_so_far(bench: &Bench) -> usize {
    lock(&bench.wire).heard.len()
}

async fn replace(bench: &Bench, place: &str, with: &str) {
    let done = bench
        .rcon(&format!("item replace entity {NAME} {place} with {with}"))
        .await;
    assert!(done.contains("Replaced"), "{done}");
}

/// The bot's own slots with no container open, with a chest open in which
/// they change, and with a lectern open, whose window has none of them.
async fn the_slots_while_a_container_is_open(bench: &mut Bench) {
    let joined = until(bench, "the whole inventory", LiveFacts::inventory_is_whole).await;
    eprintln!(
        "MEASURE {} live facts: after the join {}; heard {:?}",
        bench.name,
        shown(&joined),
        heard_since(bench, 0)
    );

    replace(bench, "inventory.0", "minecraft:diamond 3").await;
    replace(bench, "hotbar.2", "minecraft:cobblestone 64").await;
    replace(bench, "armor.head", "minecraft:iron_helmet[damage=10]").await;
    replace(bench, "weapon.offhand", "minecraft:torch 5").await;
    let before = until(bench, "what the bot was given", |known| {
        holds(known, 9, "3 minecraft:diamond")
            && holds(known, 38, "64 minecraft:cobblestone")
            && holds(known, HEAD, "1 minecraft:iron_helmet")
            && holds(known, OFFHAND, "5 minecraft:torch")
    })
    .await;
    let SlotValue::Item(helmet) = before.slot(slot(HEAD)) else {
        panic!("the helmet is known: {}", shown(&before));
    };
    assert_eq!(helmet.item().durability(), Some(155));
    assert_eq!(helmet.max_durability(), Some(165));
    assert!(before.inventory_is_whole(), "{}", shown(&before));

    let (x, y, z) = CHEST;
    bench
        .rcon(&format!("setblock {x} {y} {z} minecraft:chest"))
        .await;
    bench
        .use_at(f64::from(x) + 0.5, f64::from(y) + 0.5, 0.5)
        .await;
    bench.screen("Chest").await;
    let opened = heard_so_far(bench);
    // The trap: window 0 hears of none of these.
    replace(bench, "inventory.5", "minecraft:dirt 7").await;
    replace(bench, "inventory.0", "minecraft:air").await;
    replace(bench, "armor.head", "minecraft:diamond_helmet").await;
    replace(bench, "weapon.offhand", "minecraft:emerald 2").await;
    let open = until(bench, "the dirt, while the chest is open", |known| {
        holds(known, 14, "7 minecraft:dirt")
    })
    .await;
    ticks_pass(&bench.session, 20).await;
    let later = facts(bench, LiveParts::ALL).await;
    eprintln!(
        "MEASURE {} live facts: while the chest was open the server said {:?}",
        bench.name,
        heard_since(bench, opened)
    );
    assert_eq!(at(&later, 9).as_deref(), Some(""), "the diamonds are gone");
    assert!(holds(&open, 38, "64 minecraft:cobblestone"));
    assert_eq!(later.held(), before.held());
    for (index, now) in [
        (HEAD, "1 minecraft:diamond_helmet"),
        (OFFHAND, "2 minecraft:emerald"),
    ] {
        let known = at(&later, index);
        assert!(
            known.is_none() || known.as_deref() == Some(now),
            "slot {index} is not known or what it holds, never what it held: {known:?}"
        );
    }

    let closed = heard_so_far(bench);
    bench.close().await;
    let after = until(bench, "every slot as it is, after the close", |known| {
        known.inventory_is_whole()
            && holds(known, 9, "")
            && holds(known, 14, "7 minecraft:dirt")
            && holds(known, HEAD, "1 minecraft:diamond_helmet")
            && holds(known, OFFHAND, "2 minecraft:emerald")
    })
    .await;
    eprintln!(
        "MEASURE {} live facts: after the close {}; the server said {:?}",
        bench.name,
        shown(&after),
        heard_since(bench, closed)
    );

    a_lectern(bench).await;
}

/// A lectern's window has the book alone, so the server says nothing of any
/// of the bot's slots while it's open.
async fn a_lectern(bench: &Bench) {
    let (x, y, z) = LECTERN;
    bench
        .rcon(&format!(
            "setblock {x} {y} {z} minecraft:lectern[has_book=true]{{Book:{{id:\"minecraft:written_book\",count:1,components:{{\"minecraft:written_book_content\":{{title:\"Notes\",author:\"afkfleet\",pages:[\"One page\"]}}}}}}}}"
        ))
        .await;
    bench
        .use_at(f64::from(x) + 0.5, f64::from(y) + 0.5, 0.5)
        .await;
    bench.screen("Lectern").await;
    let opened = heard_so_far(bench);
    replace(bench, "inventory.6", "minecraft:gravel 9").await;
    ticks_pass(&bench.session, 20).await;
    let open = facts(bench, LiveParts::ALL).await;
    eprintln!(
        "MEASURE {} live facts: while the lectern was open the server said {:?}",
        bench.name,
        heard_since(bench, opened)
    );
    let known = at(&open, 15);
    assert!(
        known.is_none() || known.as_deref() == Some("9 minecraft:gravel"),
        "not known, never empty: {known:?}"
    );

    bench.close().await;
    until(bench, "the gravel, after the lectern's close", |known| {
        known.inventory_is_whole() && holds(known, 15, "9 minecraft:gravel")
    })
    .await;
}

/// Health, its maximum and food as the server says them, through a death.
async fn the_vitals_and_the_place(bench: &Bench) {
    let health = |known: &LiveFacts| Some(known.vitals()?.health?.get());
    let most = |known: &LiveFacts| Some(known.vitals()?.max_health?.get());
    let from = heard_so_far(bench);

    let full = until(bench, "a full health of 20", |known| {
        health(known) == Some(20.0) && most(known) == Some(20.0)
    })
    .await;
    assert_eq!(
        full.vitals().unwrap().food.map(Food::get),
        Some(20),
        "{}",
        shown(&full)
    );
    let place = full.place().expect("a placed bot's place");
    assert_eq!(place.dimension().as_str(), "minecraft:overworld");
    assert!((place.position().x() - 0.5).abs() < 0.01);
    assert!((place.position().y() - f64::from(FEET)).abs() < 0.01);

    let done = bench
        .rcon(&format!(
            "attribute {NAME} minecraft:max_health base set 30"
        ))
        .await;
    eprintln!("MEASURE {} live facts: {done}", bench.name);
    until(bench, "a maximum of 30", |known| most(known) == Some(30.0)).await;
    bench.rcon(&format!("damage {NAME} 4")).await;
    until(bench, "a hurt bot's health", |known| {
        health(known).is_some_and(|health| health < 20.0)
    })
    .await;

    // The parts that aren't asked for aren't answered.
    let vitals = facts(bench, LiveParts::of([LivePart::Vitals])).await;
    assert!(vitals.vitals().is_some());
    assert_eq!(vitals.place(), None);
    assert_eq!(vitals.held(), None);
    assert_eq!(*vitals.slot(slot(9)), SlotValue::NotKnown);

    bench.rcon(&format!("kill {NAME}")).await;
    until(bench, "a dead bot's health of 0", |known| {
        health(known) == Some(0.0)
    })
    .await;
    let died = heard_so_far(bench);
    assert_eq!(
        within("the respawn", bench.session.respawn()).await,
        Ok(()),
        "the bot asks to respawn"
    );
    let alive = until(bench, "everything of a bot that respawned", |known| {
        health(known).is_some_and(|health| health > 0.0)
            && most(known).is_some()
            && known.place().is_some()
            && known.inventory_is_whole()
    })
    .await;
    eprintln!(
        "MEASURE {} live facts: after the respawn {}; the server said {:?}; since the \
         start of the vitals {} lines",
        bench.name,
        shown(&alive),
        heard_since(bench, died),
        heard_so_far(bench) - from
    );
    assert_eq!(most(&alive), Some(30.0), "a base outlives a death");
}

/// A bot whose maximum the server set to 30 before it joined: the first
/// maximum that's known is 30, never a player's 20.
async fn a_maximum_that_isnt_20_after_a_join(bench: &mut Bench) {
    let before = heard_so_far(bench);
    bench.rejoin().await;

    let known = until(bench, "a maximum after the join", |known| {
        known
            .vitals()
            .is_some_and(|vitals| vitals.max_health.is_some())
    })
    .await;

    eprintln!(
        "MEASURE {} live facts: after joining again {}; the server said {:?}",
        bench.name,
        shown(&known),
        heard_since(bench, before)
    );
    assert_eq!(
        known.vitals().unwrap().max_health.map(MaxHealth::get),
        Some(30.0)
    );
}

/// The nether, on its roof: another dimension's name, and everything known
/// again there.
async fn another_world(bench: &Bench) {
    let before = heard_so_far(bench);
    bench
        .rcon(&format!(
            "execute in minecraft:the_nether run tp {NAME} 0.5 128 0.5"
        ))
        .await;
    let there = until(bench, "everything known in the nether", |known| {
        known
            .place()
            .is_some_and(|place| place.dimension().as_str() == "minecraft:the_nether")
            && known
                .vitals()
                .is_some_and(|vitals| vitals.health.is_some() && vitals.max_health.is_some())
            && known.inventory_is_whole()
    })
    .await;
    eprintln!(
        "MEASURE {} live facts: in the nether {}; the server said {:?}",
        bench.name,
        shown(&there),
        heard_since(bench, before)
    );
}
