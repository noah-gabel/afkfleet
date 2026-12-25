//! A bot's live facts on real servers, through `SessionHandle::facts`
//! (Plan.md P18.7; ADR-0063).
//!
//! **The trap they pin:** while a container is open, a server tells the
//! bot's 36 slots in the container's own window and says nothing of the
//! bot's own window 0, so that one goes stale. The container shows neither
//! the armor nor the offhand: a watch is told that those five slots aren't
//! known, each alone, and what they hold once it's closed. The `MEASURE`
//! lines say what each server told of them and when.

use std::collections::BTreeSet;
use std::time::Instant;

use fleet_core::live::{
    Food, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, MaxHealth, SlotValue,
};
use fleet_core::mc::SessionHandle as _;
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::{Input, Key};

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, WITHIN, within};
use crate::screens::{Bench, FEET, NAME, lock};

/// The chest east of the bot, and the lectern west of it.
const CHEST: (i32, i32, i32) = (2, FEET, 0);
const LECTERN: (i32, i32, i32) = (-2, FEET, 0);

/// The helmet's slot and the offhand's.
const HEAD: u16 = 5;
const OFFHAND: u16 = 45;

/// The slots a container doesn't show: the armor's four and the offhand's.
const WORN: [u16; 5] = [HEAD, 6, 7, 8, OFFHAND];

#[tokio::test(flavor = "multi_thread")]
async fn slow_live_facts_on_vanilla() {
    let mut bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;

    the_slots_while_a_container_is_open(&mut bench).await;
    the_drop_key(&bench).await;
    the_vitals_and_the_place(&bench).await;
    the_held_slot_through_a_death(&bench, AfterADeath::SaysNothingOfIt).await;
    a_maximum_that_isnt_20_after_a_join(&mut bench).await;
    another_world(&bench).await;
    the_held_slot_out_of_the_end(&bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_live_facts_on_paper() {
    let mut bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;

    the_slots_while_a_container_is_open(&mut bench).await;
    the_drop_key(&bench).await;
    the_vitals_and_the_place(&bench).await;
    the_held_slot_through_a_death(&bench, AfterADeath::NamesTheHeldSlot).await;
    a_maximum_that_isnt_20_after_a_join(&mut bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

pub(crate) fn health(known: &LiveFacts) -> Option<f32> {
    Some(known.vitals()?.health?.get())
}

fn is_in(known: &LiveFacts, dimension: &str) -> bool {
    known
        .place()
        .is_some_and(|place| place.dimension().as_str() == dimension)
}

pub(crate) async fn facts(bench: &Bench, parts: LiveParts) -> LiveFacts {
    within("the facts", bench.session.facts(parts))
        .await
        .expect("the session answers")
}

/// What a watch would be told: the bot is looked at a game tick at a time,
/// and each look is told as what differs from the one before.
struct Watched {
    known: LiveFacts,
    told: Vec<LiveUpdate>,
}

impl Watched {
    const fn from(known: LiveFacts) -> Self {
        Self {
            known,
            told: Vec::new(),
        }
    }

    async fn until(
        &mut self,
        bench: &Bench,
        what: &str,
        done: impl Fn(&LiveFacts) -> bool,
    ) -> LiveFacts {
        until(bench, what, |known| {
            let update = self.known.diff(known, LiveParts::ALL);
            if !update.is_empty() {
                self.told.push(update);
            }
            self.known.clone_from(known);
            done(known)
        })
        .await
    }

    /// The updates since the last call. None forgot a part.
    fn told(&mut self) -> Vec<LiveUpdate> {
        for update in &self.told {
            assert!(update.forgotten().is_empty(), "{:?}", self.told);
        }
        core::mem::take(&mut self.told)
    }
}

/// The slots `updates` say aren't known, whatever they say later.
fn lost(updates: &[LiveUpdate]) -> BTreeSet<u16> {
    updates
        .iter()
        .flat_map(LiveUpdate::slots)
        .filter(|(_, value)| **value == SlotValue::NotKnown)
        .map(|(slot, _)| slot.get())
        .collect()
}

/// The slots that aren't known.
fn not_known(known: &LiveFacts) -> Vec<u16> {
    LiveSlot::all()
        .filter(|slot| *known.slot(*slot) == SlotValue::NotKnown)
        .map(LiveSlot::get)
        .collect()
}

/// Waits until the facts satisfy `done`, a game tick at a time.
pub(crate) async fn until(
    bench: &Bench,
    what: &str,
    mut done: impl FnMut(&LiveFacts) -> bool,
) -> LiveFacts {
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
pub(crate) fn at(known: &LiveFacts, index: u16) -> Option<String> {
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

pub(crate) async fn replace(bench: &Bench, place: &str, with: &str) {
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
    let mut watched = Watched::from(before.clone());
    let opened = heard_so_far(bench);
    bench
        .use_at(f64::from(x) + 0.5, f64::from(y) + 0.5, 0.5)
        .await;
    watched
        .until(bench, "five slots not known beside the chest", |known| {
            not_known(known) == WORN
        })
        .await;
    bench.screen("Chest").await;
    // The trap: window 0 hears of none of these.
    replace(bench, "inventory.5", "minecraft:dirt 7").await;
    replace(bench, "inventory.0", "minecraft:air").await;
    replace(bench, "armor.head", "minecraft:diamond_helmet").await;
    replace(bench, "weapon.offhand", "minecraft:emerald 2").await;
    let open = watched
        .until(bench, "the dirt, while the chest is open", |known| {
            holds(known, 14, "7 minecraft:dirt")
        })
        .await;
    ticks_pass(&bench.session, 20).await;
    let later = watched
        .until(bench, "the diamonds gone from slot 9", |known| {
            holds(known, 9, "")
        })
        .await;
    let told = watched.told();
    eprintln!(
        "MEASURE {} live facts: while the chest was open the server said {:?}; a watch was \
         told of {} updates, slots {:?} as not known",
        bench.name,
        heard_since(bench, opened),
        told.len(),
        lost(&told)
    );
    assert!(holds(&open, 38, "64 minecraft:cobblestone"));
    assert_eq!(later.held(), before.held());
    assert_eq!(not_known(&later), WORN, "as long as the chest is open");
    assert!(WORN.iter().all(|slot| lost(&told).contains(slot)));

    let closed = heard_so_far(bench);
    bench.close().await;
    let after = watched
        .until(bench, "every slot as it is, after the close", |known| {
            known.inventory_is_whole()
                && holds(known, 9, "")
                && holds(known, 14, "7 minecraft:dirt")
                && holds(known, HEAD, "1 minecraft:diamond_helmet")
                && holds(known, OFFHAND, "2 minecraft:emerald")
        })
        .await;
    let told = watched.told();
    eprintln!(
        "MEASURE {} live facts: after the close {}; the server said {:?}; a watch was told {told:?}",
        bench.name,
        shown(&after),
        heard_since(bench, closed)
    );
    assert_eq!(lost(&told), BTreeSet::new(), "no slot is lost by the close");
    for index in WORN {
        assert!(
            (told.iter().flat_map(LiveUpdate::slots)).any(|(slot, _)| slot.get() == index),
            "slot {index} is told again: {told:?}"
        );
    }

    a_lectern(bench).await;
}

/// A lectern's window has the book alone, so the server says nothing of any
/// of the bot's slots while it's open: none is known, each told alone, and
/// the held one still is.
async fn a_lectern(bench: &Bench) {
    let before = facts(bench, LiveParts::ALL).await;
    let held = before.held();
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
    let mut watched = Watched::from(before);
    replace(bench, "inventory.6", "minecraft:gravel 9").await;
    ticks_pass(&bench.session, 20).await;
    let open = watched
        .until(bench, "no slot known beside the lectern", |known| {
            not_known(known).len() == LiveSlot::COUNT
        })
        .await;
    eprintln!(
        "MEASURE {} live facts: while the lectern was open the server said {:?}",
        bench.name,
        heard_since(bench, opened)
    );
    assert_eq!(open.held(), held, "the held slot is known");

    bench.close().await;
    watched
        .until(bench, "the gravel, after the lectern's close", |known| {
            known.inventory_is_whole() && holds(known, 15, "9 minecraft:gravel")
        })
        .await;
    let _told = watched.told();
}

/// How many items the server has in the bot's hand, by its own word.
async fn the_servers_count(bench: &Bench) -> u32 {
    let told = bench
        .rcon(&format!("data get entity {NAME} SelectedItem.count"))
        .await;
    (told.trim().rsplit(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no count in {told:?}"))
}

/// The bot drops one item of the stack in its hand. The `MEASURE` lines say
/// what the live facts and a script read of the stack after it, beside what
/// the server holds; a whole content puts it right.
async fn the_drop_key(bench: &Bench) {
    const HAND: u16 = 36;
    selects(bench, 0).await;
    replace(bench, "hotbar.0", "minecraft:cobblestone 64").await;
    until(bench, "the stack in the hand", |known| {
        known.inventory_is_whole() && holds(known, HAND, "64 minecraft:cobblestone")
    })
    .await;
    let from = heard_so_far(bench);

    let drop = GameAction::Tap(Input::Key(Key::Drop));
    bench.perform(drop).await;

    let mut passed = 0;
    // A game tick, a look (400 ms), a second after that, and ten more.
    for ticks in [1, 8, 28, 228] {
        ticks_pass(&bench.session, ticks - passed).await;
        passed = ticks;
        let known = facts(bench, LiveParts::ALL).await;
        let seen = bench.observe().await.menu.inventory;
        let script = seen.slot(HAND).and_then(|slot| slot.item());
        eprintln!(
            "MEASURE {} live facts: {ticks} ticks after the drop key the bot knows {:?} in its \
             hand, a script reads {:?}, the server has {}; the server said {:?}",
            bench.name,
            at(&known, HAND),
            script.map(|item| item.count().get()),
            the_servers_count(bench).await,
            heard_since(bench, from)
        );
        // Never picked up again.
        bench.rcon("kill @e[type=minecraft:item]").await;
    }
    assert_eq!(the_servers_count(bench).await, 63);

    let (x, y, _) = CHEST;
    bench
        .use_at(f64::from(x) + 0.5, f64::from(y) + 0.5, 0.5)
        .await;
    bench.screen("Chest").await;
    until(bench, "the stack as the server has it", |known| {
        holds(known, HAND, "63 minecraft:cobblestone")
    })
    .await;
    bench.close().await;
    until(bench, "every slot again", LiveFacts::inventory_is_whole).await;
}

/// Health, its maximum and food as the server says them, through a death.
async fn the_vitals_and_the_place(bench: &Bench) {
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

/// What a server says of the held slot after a death, measured on 26.4.1.
#[derive(Debug, Clone, Copy)]
enum AfterADeath {
    /// Paper's.
    NamesTheHeldSlot,
    /// Vanilla's.
    SaysNothingOfIt,
}

/// The hotbar slot the server has the bot hold, by its own word.
pub(crate) async fn the_servers_held(bench: &Bench) -> u8 {
    let told = bench
        .rcon(&format!("data get entity {NAME} SelectedItemSlot"))
        .await;
    (told.trim().rsplit(' ').next())
        .and_then(|slot| slot.parse().ok())
        .unwrap_or_else(|| panic!("no slot in {told:?}"))
}

/// The bot selects a hotbar slot, and azalea's next tick tells the server.
pub(crate) async fn selects(bench: &Bench, slot: u8) {
    let slot = HotbarSlot::try_from(slot).unwrap();
    let action = GameAction::SelectHotbarSlot { slot };
    assert_eq!(
        within("a hotbar slot", bench.session.perform(action)).await,
        Ok(())
    );
    ticks_pass(&bench.session, 5).await;
}

/// A bot that selected another slot than the first dies and respawns, once
/// with a server that drops the inventory and once with one that keeps it.
/// Paper then says which slot is held. **Vanilla doesn't, and it's the first
/// one or the bot's own:** nobody knows, and no slot with it, until the bot
/// names one itself.
async fn the_held_slot_through_a_death(bench: &Bench, after_it: AfterADeath) {
    for keeps in [false, true] {
        let rule = bench
            .rcon(&format!("gamerule minecraft:keep_inventory {keeps}"))
            .await;
        assert!(rule.contains(&format!("set to {keeps}")), "{rule}");
        selects(bench, 4).await;
        assert_eq!(the_servers_held(bench).await, 4);
        let before = until(bench, "the selected slot", LiveFacts::inventory_is_whole).await;
        assert_eq!(before.held().map(HotbarSlot::get), Some(4));

        bench.rcon(&format!("kill {NAME}")).await;
        until(bench, "a dead bot's health of 0", |known| {
            health(known) == Some(0.0)
        })
        .await;
        let died = heard_so_far(bench);
        assert_eq!(within("the respawn", bench.session.respawn()).await, Ok(()));
        until(bench, "a living bot's health", |known| {
            health(known).is_some_and(|health| health > 0.0)
        })
        .await;
        ticks_pass(&bench.session, 20).await;

        let servers = the_servers_held(bench).await;
        let alive = facts(bench, LiveParts::ALL).await;
        eprintln!(
            "MEASURE {} live facts: after a death that keeps the inventory: {keeps}, the server \
             has slot {servers} held, the bot knows {:?} and {} slots; the server said {:?}",
            bench.name,
            alive.held(),
            LiveSlot::COUNT - not_known(&alive).len(),
            heard_since(bench, died)
        );
        match after_it {
            AfterADeath::NamesTheHeldSlot => {
                assert_eq!(alive.held().map(HotbarSlot::get), Some(servers));
                assert!(alive.inventory_is_whole(), "{}", shown(&alive));
            }
            AfterADeath::SaysNothingOfIt => {
                assert_eq!(servers, if keeps { 4 } else { 0 });
                assert_eq!(alive.held(), None);
                assert_eq!(not_known(&alive).len(), LiveSlot::COUNT);
                // The bot believes it's selected, so nothing goes out.
                selects(bench, 4).await;
                assert_eq!(the_servers_held(bench).await, servers);
                assert_eq!(facts(bench, LiveParts::ALL).await.held(), None);
            }
        }

        selects(bench, 6).await;
        assert_eq!(the_servers_held(bench).await, 6);
        let named = until(
            bench,
            "the slot the bot named",
            LiveFacts::inventory_is_whole,
        )
        .await;
        assert_eq!(named.held().map(HotbarSlot::get), Some(6));
    }
    bench.rcon("gamerule minecraft:keep_inventory false").await;
}

/// Out of the End, the one respawn that keeps the bot's attributes alone.
/// The server says nothing of the held slot, and it's still the bot's.
async fn the_held_slot_out_of_the_end(bench: &Bench) {
    for command in [
        "execute in minecraft:the_end run forceload add 100 0".to_owned(),
        "execute in minecraft:the_end run fill 98 59 -2 102 59 2 minecraft:obsidian".to_owned(),
        format!("execute in minecraft:the_end run tp {NAME} 100.5 60 0.5"),
    ] {
        bench.rcon(&command).await;
    }
    until(bench, "everything known in the End", |known| {
        is_in(known, "minecraft:the_end") && known.inventory_is_whole()
    })
    .await;
    selects(bench, 7).await;
    let from = heard_so_far(bench);
    bench
        .rcon("execute in minecraft:the_end run setblock 100 60 0 minecraft:end_portal")
        .await;
    ticks_pass(&bench.session, 20).await;
    assert_eq!(
        within("the credits' end", bench.session.respawn()).await,
        Ok(())
    );

    let out = until(bench, "everything known out of the End", |known| {
        is_in(known, "minecraft:overworld") && known.inventory_is_whole()
    })
    .await;

    eprintln!(
        "MEASURE {} live facts: out of the End {}; the server said {:?}",
        bench.name,
        shown(&out),
        heard_since(bench, from)
    );
    assert_eq!(the_servers_held(bench).await, 7);
    assert_eq!(out.held().map(HotbarSlot::get), Some(7));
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
        is_in(known, "minecraft:the_nether")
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
