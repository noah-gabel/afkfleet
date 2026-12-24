//! A watch of a bot's live facts (Plan.md P18.7; ADR-0063, F2, F3, F8),
//! against fleet-testkit's fake sessions on paused time: what the first
//! answer holds, when a change is told, how a heavy one is cut, what a slow
//! or failing session makes of it, and when nothing is read at all.

use core::num::NonZeroU32;
use core::time::Duration;
use std::collections::BTreeSet;

use fleet_core::disconnect::DisconnectReason;
use fleet_core::live::{
    FASTEST, Food, Health, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, Place,
    SlotValue, Vitals,
};
use fleet_core::mc::{SessionError, SessionEvent};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::Position;
use fleet_core::script::menu::{Item, ItemData, Lore};
use fleet_runtime::{FACTS_PACE, FACTS_PATIENCE, FactsWatch, Fleet, FleetError};
use tokio::time::Instant;

use crate::harness::{
    BOT, Harness, OTHER, Setup, advance, emit, id, jumping, ms, running, secs, settle, stopped,
};
use crate::panicky::PanicOn;

const SECOND: Duration = secs(1);

/// The most a look and its answer take on a session that isn't slow.
const A_LOOK: Duration = ms(1);

fn vitals(food: u8) -> Vitals {
    Vitals {
        health: Some(Health::try_new(19.5).unwrap()),
        max_health: None,
        food: Some(Food::try_new(food).unwrap()),
    }
}

fn place(x: f64) -> Place {
    let position = Position::try_new(x, 64.0, -3.5).unwrap();
    Place::try_new(position, 90.0, 0.0, "minecraft:overworld".parse().unwrap()).unwrap()
}

fn slot(index: u16) -> LiveSlot {
    LiveSlot::try_new(index).unwrap()
}

fn item(count: u32) -> LiveItem {
    let id = "minecraft:cobblestone".parse().unwrap();
    let count = NonZeroU32::new(count).unwrap();
    LiveItem::new(Item::new(id, count, ItemData::new(Vec::new())), None)
}

/// An item with as much text as an item keeps, all of it `letter`.
fn heavy(letter: char) -> LiveItem {
    let text = |letters: usize| letter.to_string().repeat(letters);
    let item = Item::new(
        "minecraft:paper".parse().unwrap(),
        NonZeroU32::MIN,
        ItemData::new(Vec::new()),
    )
    .named(&text(Item::MAX_NAME))
    .with_lore(vec![text(Lore::MAX_LINE); Lore::MAX_LINES]);
    LiveItem::new(item, None)
}

/// Everything of a bot with `food` that stands at `x` and holds `count`
/// cobblestone in its first hotbar slot.
fn facts(food: u8, x: f64, count: u32) -> LiveFacts {
    LiveFacts::new()
        .with_vitals(vitals(food))
        .with_place(place(x))
        .with_inventory(HotbarSlot::FIRST, [(slot(36), item(count))])
}

/// An inventory whose every slot holds the heaviest item of `letter`.
fn heavy_facts(letter: char) -> LiveFacts {
    LiveFacts::new().with_inventory(
        HotbarSlot::FIRST,
        LiveSlot::all().map(|slot| (slot, heavy(letter))),
    )
}

/// An inventory while a chest is open: the armor and the offhand aren't
/// known, and the first hotbar slot holds `count` cobblestone.
fn beside_a_chest(count: u32) -> LiveFacts {
    LiveFacts::new().with_known_slots(
        HotbarSlot::FIRST,
        LiveSlot::all().map(|slot| match slot.get() {
            5..=8 | 45 => (slot, SlotValue::NotKnown),
            36 => (slot, SlotValue::Item(item(count))),
            _ => (slot, SlotValue::Empty),
        }),
    )
}

/// The same inventory with no chest open: a helmet worn, nothing else.
fn beside_no_chest(count: u32) -> LiveFacts {
    LiveFacts::new().with_inventory(
        HotbarSlot::FIRST,
        [(slot(5), item(1)), (slot(36), item(count))],
    )
}

async fn watch(fleet: &Fleet, bot: &str, parts: LiveParts) -> FactsWatch {
    fleet.watch_facts(id(bot), parts).await.unwrap()
}

/// The watch's next update, if one comes within `within`.
async fn within(watch: &mut FactsWatch, within: Duration) -> Option<LiveUpdate> {
    tokio::time::timeout(within, watch.next())
        .await
        .ok()
        .map(|update| update.expect("the watch has ended"))
}

/// Whether the watch has ended, without waiting.
async fn has_ended(watch: &mut FactsWatch) -> bool {
    settle().await;
    let next = tokio::time::timeout(Duration::ZERO, watch.next()).await;
    matches!(next, Ok(None))
}

/// Everything the watch tells within `within`, each with when it came.
async fn all_within(watch: &mut FactsWatch, within: Duration) -> Vec<(Instant, LiveUpdate)> {
    let end = Instant::now() + within;
    let mut told = Vec::new();
    while let Ok(update) = tokio::time::timeout_at(end, watch.next()).await {
        told.push((Instant::now(), update.expect("the watch has ended")));
    }
    told
}

fn applied<'a>(mut to: LiveFacts, updates: impl IntoIterator<Item = &'a LiveUpdate>) -> LiveFacts {
    for update in updates {
        to.apply(update);
    }
    to
}

/// An online bot that shows `known`.
async fn online(harness: &Harness, known: LiveFacts) -> fleet_testkit::mc::SessionController {
    let controller = harness.online(BOT, "AfkBot1", 0).await;
    controller.show_facts(known);
    controller
}

// --- The first update of a watch (F8) ---

#[tokio::test(start_paused = true)]
async fn a_watchs_first_answer_holds_its_parts_whole() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let parts = LiveParts::of([LivePart::Vitals, LivePart::Inventory]);

    let mut watch = watch(&harness.fleet, BOT, parts).await;
    let told = within(&mut watch, A_LOOK).await;

    assert_eq!(watch.parts(), parts);
    let told = told.unwrap();
    assert_eq!(told, facts(18, 1.5, 3).whole(parts));
    assert_eq!(told.forgotten(), LiveParts::NONE);
    assert_eq!(told.slots().count(), LiveSlot::COUNT);
}

/// A slot that isn't known is in the answer as that, and so is a part.
#[tokio::test(start_paused = true)]
async fn a_watchs_first_answer_names_what_isnt_known() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, beside_a_chest(3)).await;

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = within(&mut watch, A_LOOK).await.unwrap();

    assert_eq!(told, beside_a_chest(3).whole(LiveParts::ALL));
    let not_known: Vec<u16> = told
        .slots()
        .filter(|(_, value)| **value == SlotValue::NotKnown)
        .map(|(slot, _)| slot.get())
        .collect();
    assert_eq!(not_known, [5, 6, 7, 8, 45]);
    assert_eq!(
        told.forgotten(),
        LiveParts::of([LivePart::Vitals, LivePart::Place])
    );
}

/// The server's stream is slow, and the bot's session begins before the
/// watch's answer went: the answer is what's known by then, and forgets
/// nothing of it.
#[tokio::test(start_paused = true)]
async fn an_answer_that_still_waits_is_replaced_by_what_is_known_since() {
    let harness = Setup::new().start().await;
    harness.apply(running(BOT, "AfkBot1")).await;
    let controller = harness.session(0).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    advance(SECOND).await;

    emit(&controller, SessionEvent::Joined);
    controller.show_facts(facts(18, 1.5, 3));
    advance(SECOND).await;
    let told = all_within(&mut watch, SECOND).await;

    let updates: Vec<&LiveUpdate> = told.iter().map(|(_, update)| update).collect();
    assert_eq!(updates, [&facts(18, 1.5, 3).whole(LiveParts::ALL)]);
}

/// The server sends a watch again after it lost its own copy.
#[tokio::test(start_paused = true)]
async fn the_same_watch_again_is_told_everything_again_and_the_one_before_it_ends() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut before = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told_before = within(&mut before, SECOND).await;

    let mut again = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = within(&mut again, FASTEST).await;

    assert!(told_before.is_some());
    assert!(has_ended(&mut before).await);
    assert_eq!(told, Some(facts(18, 1.5, 3).whole(LiveParts::ALL)));
}

#[tokio::test(start_paused = true)]
async fn a_bot_without_a_session_is_said_to_be_not_known_at_once() {
    let harness = Setup::new().start().await;
    harness.apply(stopped(BOT, "AfkBot1")).await;

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = within(&mut watch, A_LOOK).await;
    let then = within(&mut watch, secs(30)).await;

    assert_eq!(told, Some(LiveUpdate::forgetting(LiveParts::ALL)));
    assert_eq!(then, None);
}

#[tokio::test(start_paused = true)]
async fn a_bot_of_which_nothing_is_known_yet_is_said_to_be_not_known() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, LiveFacts::new()).await;

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = within(&mut watch, A_LOOK).await;
    controller.show_facts(facts(18, 1.5, 3));
    let then = within(&mut watch, SECOND).await;

    assert_eq!(told, Some(LiveUpdate::forgetting(LiveParts::ALL)));
    assert_eq!(then, Some(facts(18, 1.5, 3).whole(LiveParts::ALL)));
}

// --- A change ---

#[tokio::test(start_paused = true)]
async fn a_change_is_told_alone_and_within_a_second() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());
    // Right after a look: the longest a change can wait.
    settle().await;
    let changed = Instant::now();

    controller.show_facts(facts(17, 1.5, 3));
    let told = within(&mut watch, SECOND).await;

    assert_eq!(told, Some(LiveUpdate::default().with_vitals(vitals(17))));
    assert!(changed.elapsed() < SECOND, "{:?}", changed.elapsed());
}

/// A bot opens a chest and closes it: the five slots a chest doesn't show
/// are told alone, each time, and the rest of the inventory not at all.
#[tokio::test(start_paused = true)]
async fn slots_that_stop_being_known_are_told_one_by_one_and_forget_nothing() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, beside_no_chest(3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    controller.show_facts(beside_a_chest(3));
    let opened = within(&mut watch, SECOND).await;
    controller.show_facts(beside_no_chest(3));
    let closed = within(&mut watch, SECOND).await;

    let each = |value: fn(u16) -> SlotValue| {
        Some(
            [5, 6, 7, 8, 45]
                .into_iter()
                .fold(LiveUpdate::default(), |update, index| {
                    update.with_slot(slot(index), value(index))
                }),
        )
    };
    assert_eq!(opened, each(|_| SlotValue::NotKnown));
    assert_eq!(
        closed,
        each(|index| match index {
            5 => SlotValue::Item(item(1)),
            _ => SlotValue::Empty,
        })
    );
}

#[tokio::test(start_paused = true)]
async fn what_doesnt_change_is_told_once() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;

    let told = all_within(&mut watch, secs(20)).await;

    assert_eq!(told.len(), 1, "{told:?}");
}

/// The watch's holder is slow: what changed meanwhile is one update, with
/// each thing's last value.
#[tokio::test(start_paused = true)]
async fn updates_nobody_took_yet_are_merged_into_one() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let begun = within(&mut watch, SECOND).await.unwrap();

    controller.show_facts(facts(17, 2.5, 3));
    advance(SECOND).await;
    controller.show_facts(facts(16, 2.5, 5));
    advance(SECOND).await;
    let told = all_within(&mut watch, secs(5)).await;

    let expected = LiveUpdate::default()
        .with_vitals(vitals(16))
        .with_place(place(2.5))
        .with_slot(slot(36), SlotValue::Item(item(5)));
    let updates: Vec<&LiveUpdate> = told.iter().map(|(_, update)| update).collect();
    assert_eq!(updates, [&expected]);
    assert_eq!(
        applied(LiveFacts::new(), [&begun, &expected]),
        facts(16, 2.5, 5)
    );
}

// --- Nothing is read for a bot nobody watches (F1) ---

#[tokio::test(start_paused = true)]
async fn a_bot_nobody_watches_is_never_looked_at() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;

    advance(secs(10)).await;

    assert_eq!(controller.looks(), []);
}

#[tokio::test(start_paused = true)]
async fn a_look_asks_for_the_watched_parts_alone() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let vitals = LiveParts::of([LivePart::Vitals]);

    let mut watch = watch(&harness.fleet, BOT, vitals).await;
    let _told = all_within(&mut watch, secs(4)).await;

    let looks = controller.looks();
    let asked: BTreeSet<Vec<LivePart>> = looks.iter().map(|parts| parts.iter().collect()).collect();
    assert_eq!(asked, [vec![LivePart::Vitals]].into());
    // At its pace: neither more often nor so rarely that a change waits.
    assert!((8..=11).contains(&looks.len()), "{} looks", looks.len());
}

#[tokio::test(start_paused = true)]
async fn a_watch_that_was_dropped_is_no_longer_read_for() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    drop(watch);
    settle().await;
    let looks = controller.looks().len();
    advance(secs(10)).await;

    assert!(looks > 0);
    assert_eq!(controller.looks().len(), looks);
}

#[tokio::test(start_paused = true)]
async fn a_watch_of_no_part_ends_the_one_before_it_and_watches_nothing() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut before = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut before, SECOND).await.is_some());

    let mut none = watch(&harness.fleet, BOT, LiveParts::NONE).await;
    let ended = [has_ended(&mut before).await, has_ended(&mut none).await];
    let looks = controller.looks().len();
    advance(secs(10)).await;

    assert_eq!(ended, [true, true]);
    assert_eq!(controller.looks().len(), looks);
}

/// The last watch wins, whichever way its holders let go of the others.
#[tokio::test(start_paused = true)]
async fn dropping_a_watch_that_was_replaced_leaves_its_successor() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let before = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let mut after = watch(&harness.fleet, BOT, LiveParts::ALL).await;

    drop(before);

    assert_eq!(
        within(&mut after, SECOND).await,
        Some(facts(18, 1.5, 3).whole(LiveParts::ALL))
    );
}

// --- A watch over the bot's life (F8) ---

#[tokio::test(start_paused = true)]
async fn a_watch_outlives_its_session_forgotten_at_its_end_and_whole_in_the_next() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    emit(
        &controller,
        SessionEvent::Disconnected(DisconnectReason::ConnectionClosed),
    );
    let ended = within(&mut watch, SECOND).await;
    let meanwhile = within(&mut watch, secs(3)).await;
    let next = tokio::time::timeout(secs(20), harness.fake.session(1))
        .await
        .unwrap();
    emit(&next, SessionEvent::Joined);
    next.show_facts(facts(12, 7.5, 1));
    let again = within(&mut watch, SECOND).await;

    assert_eq!(ended, Some(LiveUpdate::forgetting(LiveParts::ALL)));
    assert_eq!(meanwhile, None);
    assert_eq!(again, Some(facts(12, 7.5, 1).whole(LiveParts::ALL)));
}

/// What waited when the session ended is of a world the bot left.
#[tokio::test(start_paused = true)]
async fn what_still_waits_at_a_sessions_end_is_forgotten_with_it() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, heavy_facts('a')).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let one = within(&mut watch, A_LOOK).await.unwrap();
    assert!(one.slots().count() < LiveSlot::COUNT, "one piece of many");

    emit(
        &controller,
        SessionEvent::Disconnected(DisconnectReason::ConnectionClosed),
    );
    let told = all_within(&mut watch, secs(3)).await;

    let updates: Vec<&LiveUpdate> = told.iter().map(|(_, update)| update).collect();
    assert_eq!(
        updates,
        [&LiveUpdate::forgetting(LiveParts::of([
            LivePart::Inventory
        ]))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_watch_outlives_an_actor_that_crashed() {
    let harness = Setup::new().start().await;
    let panics_once = |own: &mut crate::panicky::BotScript| own.perform_panics = true;
    harness.connector.script(id(BOT), panics_once);
    harness.apply(jumping(BOT, "AfkBot1")).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());
    let controller = harness.session(0).await;
    controller.show_facts(facts(18, 1.5, 3));
    // The bot's mode jumps as it joins, and its runner panics there.
    emit(&controller, SessionEvent::Joined);
    advance(SECOND).await;
    assert!(controller.is_torn_down());

    let next = tokio::time::timeout(secs(20), harness.fake.session(1))
        .await
        .unwrap();
    emit(&next, SessionEvent::Joined);
    next.show_facts(facts(12, 7.5, 1));
    let told = all_within(&mut watch, SECOND).await;

    let updates: Vec<&LiveUpdate> = told.iter().map(|(_, update)| update).collect();
    assert_eq!(applied(LiveFacts::new(), updates), facts(12, 7.5, 1));
}

#[tokio::test(start_paused = true)]
async fn removing_the_bot_ends_its_watch_and_tells_it_nothing() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    harness.remove(BOT).await;

    assert!(has_ended(&mut watch).await);
}

#[tokio::test(start_paused = true)]
async fn the_fleets_shutdown_ends_every_watch() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    let _report = harness.fleet.shutdown(secs(5)).await.unwrap();

    assert!(has_ended(&mut watch).await);
}

#[tokio::test(start_paused = true)]
async fn a_bot_the_fleet_doesnt_hold_or_removes_cant_be_watched() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    controller.delay_disconnect(secs(3));
    harness.fleet.remove(id(BOT)).await.unwrap();
    settle().await;

    let removing = harness.fleet.watch_facts(id(BOT), LiveParts::ALL).await;
    let unknown = harness.fleet.watch_facts(id(OTHER), LiveParts::ALL).await;

    assert_eq!(removing.err(), Some(FleetError::UnknownBot));
    assert_eq!(unknown.err(), Some(FleetError::UnknownBot));
}

// --- One bounded message at a time (F3) ---

#[tokio::test(start_paused = true)]
async fn a_heavy_update_comes_in_pieces_that_each_fit_at_most_one_in_a_quarter_second() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, heavy_facts('a')).await;

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = all_within(&mut watch, secs(10)).await;

    assert!(told.len() > 1, "{} pieces", told.len());
    for (_, piece) in &told {
        assert!(piece.weight() <= LiveUpdate::MAX_WEIGHT);
    }
    for pair in told.windows(2) {
        assert!(pair[1].0 - pair[0].0 >= FASTEST, "too close");
    }
    let forgotten: Vec<LiveParts> = told.iter().map(|(_, piece)| piece.forgotten()).collect();
    let (first, rest) = forgotten.split_first().unwrap();
    assert_eq!(*first, LiveParts::of([LivePart::Vitals, LivePart::Place]));
    assert!(rest.iter().all(|parts| parts.is_empty()), "{rest:?}");
    let slots: usize = told.iter().map(|(_, piece)| piece.slots().count()).sum();
    assert_eq!(slots, LiveSlot::COUNT, "each slot once");
    assert_eq!(
        applied(LiveFacts::new(), told.iter().map(|(_, piece)| piece)),
        heavy_facts('a')
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_meanwhile_is_merged_into_the_pieces_that_still_wait() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, heavy_facts('a')).await;
    let unchanged = {
        let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
        all_within(&mut watch, secs(10)).await.len()
    };

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let mut told = vec![within(&mut watch, SECOND).await.unwrap()];
    let last = LiveSlot::LAST;
    let newer = heavy_facts('a')
        .whole(LiveParts::ALL)
        .with_slot(last, SlotValue::Empty);
    controller.show_facts(applied(LiveFacts::new(), [&newer]));
    told.extend(
        all_within(&mut watch, secs(10))
            .await
            .into_iter()
            .map(|(_, piece)| piece),
    );

    assert!(told.len() <= unchanged, "{} pieces", told.len());
    let offhand: Vec<&SlotValue> = told
        .iter()
        .flat_map(LiveUpdate::slots)
        .filter(|(slot, _)| *slot == last)
        .map(|(_, value)| value)
        .collect();
    assert_eq!(offhand, [&SlotValue::Empty], "never the item it replaced");
}

/// A server that rewrites every item as fast as it can: each slot still
/// gets its turn.
#[tokio::test(start_paused = true)]
async fn a_server_that_rewrites_every_slot_starves_none_of_them() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, heavy_facts('a')).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let begun = Instant::now();
    let mut told: BTreeSet<u16> = BTreeSet::new();
    let mut messages = 0_u32;

    for round in 0..20_u32 {
        let letter = char::from_digit(round % 10 + 10, 36).unwrap();
        controller.show_facts(heavy_facts(letter));
        for (_, piece) in all_within(&mut watch, FACTS_PACE).await {
            messages += 1;
            told.extend(piece.slots().map(|(slot, _)| slot.get()));
        }
    }

    assert_eq!(told.len(), LiveSlot::COUNT, "{told:?}");
    let most = begun.elapsed().as_millis() / FASTEST.as_millis() + 1;
    assert!(u128::from(messages) <= most, "{messages} of {most}");
}

/// A server that asks for the watch again at once gets no message more.
#[tokio::test(start_paused = true)]
async fn a_bots_messages_keep_their_distance_over_its_watches() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut before = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut before, A_LOOK).await.is_some());
    let last = Instant::now();
    drop(before);

    let mut again = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = within(&mut again, SECOND).await;

    assert!(told.is_some());
    assert!(last.elapsed() >= FASTEST, "{:?}", last.elapsed());
}

// --- A reader that fails or is slow: not known, never old ---

#[tokio::test(start_paused = true)]
async fn a_look_that_fails_makes_the_facts_not_known_until_one_answers() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());

    controller.fail_facts(SessionError::QueueFull);
    let failed = all_within(&mut watch, secs(5)).await;
    controller.succeed_facts();
    let again = within(&mut watch, SECOND).await;

    let failed: Vec<&LiveUpdate> = failed.iter().map(|(_, update)| update).collect();
    assert_eq!(failed, [&LiveUpdate::forgetting(LiveParts::ALL)]);
    assert_eq!(again, Some(facts(18, 1.5, 3).whole(LiveParts::ALL)));
}

#[tokio::test(start_paused = true)]
async fn a_look_that_doesnt_answer_makes_the_facts_not_known_within_a_second() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    assert!(within(&mut watch, SECOND).await.is_some());
    settle().await;
    let hung = Instant::now();
    let looks = controller.looks().len();

    controller.delay_facts(secs(5));
    let told = within(&mut watch, SECOND).await;
    let told_after = hung.elapsed();
    let meanwhile = within(&mut watch, secs(3)).await;
    let looks = controller.looks().len() - looks;
    let late = within(&mut watch, secs(3)).await;

    assert_eq!(told, Some(LiveUpdate::forgetting(LiveParts::ALL)));
    assert!(told_after <= FACTS_PACE + FACTS_PATIENCE + ms(5));
    assert!(told_after < SECOND, "{told_after:?}");
    assert_eq!(meanwhile, None, "said once");
    assert_eq!(looks, 1, "one look at a time, however slow");
    assert_eq!(
        late,
        Some(facts(18, 1.5, 3).whole(LiveParts::ALL)),
        "what the look saw when it answered"
    );
}

/// A new watch isn't left without a word while the look of the one before
/// it hangs.
#[tokio::test(start_paused = true)]
async fn a_watch_that_comes_while_a_look_hangs_is_answered_within_a_second() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    controller.delay_facts(secs(10));
    let _before = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    advance(secs(2)).await;

    let vitals = LiveParts::of([LivePart::Vitals]);
    let mut after = watch(&harness.fleet, BOT, vitals).await;

    assert_eq!(
        within(&mut after, SECOND).await,
        Some(LiveUpdate::forgetting(vitals))
    );
}

/// A slow look never tells a later watch what the earlier one asked for.
#[tokio::test(start_paused = true)]
async fn a_look_made_for_the_watch_before_isnt_told_to_the_next() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, facts(18, 1.5, 3)).await;
    controller.delay_facts(ms(300));
    let vitals = LiveParts::of([LivePart::Vitals]);
    let place = LiveParts::of([LivePart::Place]);
    let _before = watch(&harness.fleet, BOT, vitals).await;
    advance(ms(100)).await;

    let mut after = watch(&harness.fleet, BOT, place).await;
    let told = within(&mut after, SECOND).await;

    assert_eq!(told, Some(facts(18, 1.5, 3).whole(place)));
}

#[tokio::test(start_paused = true)]
async fn a_look_that_panics_costs_the_bot_nothing_and_its_facts_are_not_known() {
    let mut harness = Setup::new().start().await;
    harness.connector.sessions_panic_on(PanicOn::Facts);
    let _controller = online(&harness, facts(18, 1.5, 3)).await;
    let _ = harness.kinds_of(BOT);

    let mut watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let told = all_within(&mut watch, secs(3)).await;

    let updates: Vec<&LiveUpdate> = told.iter().map(|(_, update)| update).collect();
    assert_eq!(updates, [&LiveUpdate::forgetting(LiveParts::ALL)]);
    assert_eq!(harness.kinds_of(BOT), [], "the bot stays online");
}

// --- Many bots ---

#[tokio::test(start_paused = true)]
async fn each_bot_has_a_watch_of_its_own() {
    let harness = Setup::new().start().await;
    let _one = online(&harness, facts(18, 1.5, 3)).await;
    harness.apply(running(OTHER, "AfkBot2")).await;
    let other = harness.session(1).await;
    emit(&other, SessionEvent::Joined);
    other.show_facts(facts(5, 9.5, 1));
    settle().await;

    let mut first_watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    let mut second_watch = watch(&harness.fleet, OTHER, LiveParts::ALL).await;

    assert_eq!(
        within(&mut first_watch, A_LOOK).await,
        Some(facts(18, 1.5, 3).whole(LiveParts::ALL))
    );
    assert_eq!(
        within(&mut second_watch, A_LOOK).await,
        Some(facts(5, 9.5, 1).whole(LiveParts::ALL))
    );
}

/// Neither a place nor an item's text is anywhere a line of the log could
/// take it from.
#[tokio::test(start_paused = true)]
async fn a_watchs_debug_output_names_its_parts_and_never_a_fact() {
    let harness = Setup::new().start().await;
    let named = LiveItem::new(item(1).item().clone().named("SecretName"), None);
    let known = LiveFacts::new()
        .with_place(place(48_151.5))
        .with_inventory(HotbarSlot::FIRST, [(slot(36), named)]);
    let _controller = online(&harness, known).await;

    let watch = watch(&harness.fleet, BOT, LiveParts::ALL).await;
    settle().await;
    let debug = format!("{watch:?}");

    assert!(debug.contains("Inventory"), "{debug}");
    assert!(!debug.contains("Secret"), "{debug}");
    assert!(!debug.contains("48151"), "{debug}");
}
