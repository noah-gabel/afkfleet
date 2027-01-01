//! API level 2's inventory, screens, clicks and signs (Plan.md P16.12;
//! ADR-0036, M1 to M18, R1, R2; ADR-0050, ADR-0052): what a hook reads,
//! what it may send, and what it hears back.

use core::num::NonZeroU32;
use core::time::Duration;

use fleet_core::mc::MenuCommand;
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{
    BotInventory, ClickGate, ClickKind, Item, ItemData, MenuAction, MenuRefusal, PerTick, Screen,
    ScreenId, ScreenKind, SignAnswer, SignDesk, SignDraft, SignSide, StateId, TradeOffer, WindowId,
};
use fleet_core::script::{
    BlockPosition, ClickOutcome, Hook, HookEvent, Input, Key, Leash, LeashRadius, MessageDraft,
    MouseButton, Refusal, ScriptDraft, ValueDraft, ValueKind,
};
use fleet_core::time;
use fleet_script::{
    Action, Asked, CompileErrorKind, Instance, Misuse, Outcome, Presence, PressKind, Ran, Refused,
    ScriptErrorKind, compile,
};
use proptest::prelude::*;

use crate::support::{
    World, at, draft, id, logged, pickaxe, program_of, script_of, start, still, timer,
};

/// A level-2 draft of `source`.
fn draft_2(source: &str) -> ScriptDraft {
    ScriptDraft {
        api: 2,
        ..draft(source)
    }
}

/// A level-2 instance of `source` with `messages` and `signs` declared.
fn level_2(source: &str, messages: Vec<MessageDraft>, signs: Vec<SignDraft>) -> Instance {
    let draft = ScriptDraft {
        messages,
        signs,
        ..draft_2(source)
    };
    Instance::new(program_of(draft), 7, still())
}

/// A level-2 instance of `source` with nothing declared.
fn instance_2(source: &str) -> Instance {
    level_2(source, Vec::new(), Vec::new())
}

fn item(name: &str, count: u32) -> Item {
    Item::new(
        id(name),
        NonZeroU32::new(count).unwrap(),
        ItemData::new(Vec::new()),
    )
}

/// A potion of the Turtle Master listed at `price` by `seller`.
fn listing(price: u32, seller: &str) -> Item {
    item("minecraft:potion", 1)
        .named("Potion of the Turtle Master")
        .with_lore([format!("Price: {price}"), format!("Seller: {seller}")])
        .with_potion(Some("minecraft:turtle_master"))
}

/// The screen `kind` opened in a new window of `gate`, with `items` in its
/// slots from 0, in state `state`.
fn open(gate: &mut ClickGate, kind: ScreenKind, state: u32, items: Vec<Option<Item>>) -> Screen {
    let id = gate.opened(WindowId::new(1));
    Screen::new(id, StateId::new(state), kind, "Auction House", items, None)
}

/// A chest of three rows with listings in slots 0 to 2 and a button in 22.
fn auction(gate: &mut ClickGate) -> Screen {
    let mut items: Vec<Option<Item>> = vec![
        Some(listing(500, "Someone")),
        Some(listing(450, "AfkBot1")),
        Some(listing(700, "Other")),
    ];
    items.resize(22, None);
    items.push(Some(item("minecraft:arrow", 1).named("Next Page")));
    open(gate, ScreenKind::Generic9x3, 1, items)
}

/// The menu actions among `actions`.
fn menu_actions(actions: &[Action]) -> Vec<&MenuCommand> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Menu(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// The clicks among `actions`: slot and kind.
fn clicks(actions: &[Action]) -> Vec<(u16, ClickKind)> {
    menu_actions(actions)
        .into_iter()
        .filter_map(|command| match command {
            MenuCommand::Act(MenuAction::Click(click)) => Some((click.slot(), click.kind())),
            _ => None,
        })
        .collect()
}

fn stopped_for(outcome: &Outcome) -> Option<&ScriptErrorKind> {
    match outcome {
        Outcome::Stopped(error) => Some(&error.kind),
        _ => None,
    }
}

// --- The level ---

#[test]
fn a_level_1_script_that_names_a_level_2_object_is_refused_with_the_level() {
    for name in ["inventory", "menu", "sign", "clock"] {
        let script = script_of(draft(&format!("fn on_join(first) {{\n  {name}.open;\n}}")));

        let error = compile(&script).unwrap_err();

        assert_eq!(
            error.kind,
            CompileErrorKind::NeedsLevel {
                name: name.to_owned(),
                level: 2
            }
        );
        assert_eq!(error.at.map(|at| at.line), Some(2), "{name}");
    }
}

#[test]
fn a_level_1_script_that_defines_a_level_2_hook_is_refused_with_the_level() {
    for (hook, parameters) in [
        ("on_menu_open", ""),
        ("on_menu_update", ""),
        ("on_menu_close", ""),
        ("on_click", "result"),
        ("on_sign_open", ""),
    ] {
        let script = script_of(draft(&format!("fn {hook}({parameters}) {{}}")));

        assert_eq!(
            compile(&script).unwrap_err().kind,
            CompileErrorKind::NeedsLevel {
                name: hook.to_owned(),
                level: 2
            }
        );
    }
}

#[test]
fn at_level_1_level_2s_names_stay_a_scripts_own() {
    let source = "fn on_join(first) {\n  let menu = 1; let sign = 2; let clock = 3; let inventory = 4;\n  log.info(`${menu + sign + clock + inventory}`);\n}\nfn number(text) { 7 }";
    let mut world = World::new();
    let mut instance = Instance::new(program_of(draft(source)), 7, still());

    let ran = world.run(&mut instance, &HookEvent::Join { first: true });

    assert!(matches!(ran.outcome, Outcome::Ran { .. }), "{ran:?}");
    assert_eq!(world.log, ["10"]);
}

#[test]
fn at_level_2_its_objects_are_reserved() {
    let script = script_of(draft_2("fn on_join(first) { let menu = 1; }"));

    assert_eq!(
        compile(&script).unwrap_err().kind,
        CompileErrorKind::ReservedName {
            name: "menu".to_owned()
        }
    );
}

#[test]
fn bot_name_is_the_accounts_at_level_2_and_stops_a_level_1_script() {
    let mut world = World::new();
    let mut two = instance_2("fn on_join(first) { log.info(bot.name); }");
    let mut one = Instance::new(
        program_of(draft("fn on_join(first) {\n  log.info(bot.name);\n}")),
        7,
        still(),
    );

    world.run(&mut two, &HookEvent::Join { first: true });
    let ran = world.run(&mut one, &HookEvent::Join { first: true });

    assert_eq!(world.log, ["AfkBot1"]);
    assert_eq!(
        stopped_for(&ran.outcome),
        Some(&ScriptErrorKind::Misuse(Misuse::NeedsLevel {
            level: 2,
            has: 1
        }))
    );
    assert_eq!(
        Misuse::NeedsLevel { level: 2, has: 1 }.to_string(),
        "this needs script API level 2; this mode's is 1"
    );
}

// --- A batch of shift-clicks, API level 3 (Plan.md P17.25; ADR-0058) ---

/// A level-3 instance of `source`.
fn instance_3(source: &str) -> Instance {
    let draft = ScriptDraft {
        api: 3,
        ..draft(source)
    };
    Instance::new(program_of(draft), 7, still())
}

/// A chest of three rows whose bot's slots 27 and 40 hold 64 cobblestone,
/// 28 twelve, 29 dirt; `full` fills all 36 of them with cobblestone.
fn sell_chest(gate: &mut ClickGate, full: bool) -> Screen {
    let mut items: Vec<Option<Item>> = vec![None; 63];
    if full {
        for slot in items.iter_mut().skip(27) {
            *slot = Some(item("minecraft:cobblestone", 64));
        }
    } else {
        items[27] = Some(item("minecraft:cobblestone", 64));
        items[28] = Some(item("minecraft:cobblestone", 12));
        items[29] = Some(item("minecraft:dirt", 64));
        items[40] = Some(item("minecraft:cobblestone", 64));
    }
    open(gate, ScreenKind::Generic9x3, 1, items)
}

/// The batches among `actions`: their slots and their moves a tick.
fn batches(actions: &[Action]) -> Vec<(Vec<u16>, Option<u8>)> {
    menu_actions(actions)
        .into_iter()
        .filter_map(|command| match command {
            MenuCommand::Act(MenuAction::ShiftBatch(batch)) => {
                Some((batch.slots().collect(), batch.per_tick().map(PerTick::get)))
            }
            _ => None,
        })
        .collect()
}

/// S1, S2: one batch of the clicked slot and every stack like it, one
/// fate, and nothing else onto the screen meanwhile.
#[test]
fn shift_click_all_sends_one_batch_of_every_stack_like_the_clicked_one_and_waits_for_its_fate() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let source = r"fn on_menu_open() {
  let first = menu.shift_click_all(28);
  let second = menu.shift_click_all(27, 10);
  log.info(`${first.ok} ${second.ok} ${second.reason} ${menu.pending}`);
}
fn on_click(result) {
  log.info(`${result.ok} ${result.reason} ${result.slot} ${menu.pending}`);
}";
    let mut instance = instance_3(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);
    world.now = time::add(world.now, Duration::from_millis(100));
    world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: Some(28),
            answer: Ok(()),
        }),
    );

    assert_eq!(batches(&ran.actions), [(vec![28, 27, 40], None)]);
    assert_eq!(
        world.log,
        ["true false click_pending true", "true  28 false"]
    );
}

#[rstest::rstest]
#[case::one("1", 1)]
#[case::ten("10", 10)]
#[case::the_most("36", 36)]
#[case::a_fraction_as_any_whole_number_of_the_api("2.5", 2)]
fn per_tick_is_how_many_moves_go_out_a_tick(#[case] per_tick: &str, #[case] sent: u8) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let mut instance = instance_3(&format!(
        "fn on_menu_open() {{ log.info(menu.shift_click_all(27, {per_tick}).ok); }}\nfn on_click(result) {{}}"
    ));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(batches(&ran.actions), [(vec![27, 28, 40], Some(sent))]);
    assert_eq!(world.log, ["true"]);
}

/// S4: a `per_tick` outside 1 to 36, or no number, is a value the script
/// gave wrong: `bad_value`, never a script error, as for a click's slot.
#[rstest::rstest]
#[case::none_a_tick("0")]
#[case::past_the_most("37")]
#[case::below_none("-1")]
#[case::a_text("\"ten\"")]
#[case::a_fraction_below_one("0.5")]
#[case::nothing("()")]
fn a_per_tick_outside_1_to_36_is_a_bad_value_and_sends_nothing(#[case] per_tick: &str) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let mut instance = instance_3(&format!(
        "fn on_menu_open() {{ log.info(menu.shift_click_all(27, {per_tick}).reason); }}\nfn on_click(result) {{}}"
    ));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(batches(&ran.actions), []);
    assert_eq!(stopped_for(&ran.outcome), None);
    assert_eq!(world.log, ["bad_value"]);
}

/// S2: nothing to move, a slot the screen lacks, no slot, and every screen
/// but a chest's, a dispenser's and a hopper's are `bad_value`; no screen
/// is `no_menu`.
#[test]
fn a_batch_of_nothing_or_on_a_screen_that_takes_none_is_a_bad_value_and_without_a_screen_no_menu() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_3(
        "fn on_join(first) { log.info(menu.shift_click_all(27).reason); }\nfn on_menu_open() { log.info(`${menu.shift_click_all(30).reason} ${menu.shift_click_all(99).reason} ${menu.shift_click_all(\"x\").reason}`); }\nfn on_menu_update() { log.info(menu.shift_click_all(10).reason); }\nfn on_click(result) {}",
    );
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let opened = world.run(&mut instance, &HookEvent::MenuOpen);
    let mut table: Vec<Option<Item>> = vec![None; 46];
    table[10] = Some(item("minecraft:stick", 5));
    table[11] = Some(item("minecraft:stick", 5));
    world.menu.screen = Some(open(&mut gate, ScreenKind::Crafting, 1, table));
    let crafting = world.run(&mut instance, &HookEvent::MenuUpdate);

    assert_eq!(batches(&opened.actions), []);
    assert_eq!(batches(&crafting.actions), []);
    assert_eq!(
        world.log,
        ["no_menu", "bad_value bad_value bad_value", "bad_value"]
    );
}

/// S6: a batch is one click, and the next click waits five milliseconds a
/// packet of it, its barrier among them, and never less than a tick.
#[test]
fn after_a_batch_of_36_the_next_click_waits_185_ms() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, true));
    let source = r"fn on_menu_open() { log.info(menu.shift_click_all(27).ok); }
fn on_click(result) { log.info(menu.shift_click(28).reason); }
fn on_menu_update() { log.info(menu.shift_click(28).reason); }";
    let mut instance = instance_3(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);
    world.now = time::add(world.now, Duration::from_millis(184));
    let early = world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: Some(27),
            answer: Ok(()),
        }),
    );
    world.now = time::add(world.now, Duration::from_millis(1));
    let after = world.run(&mut instance, &HookEvent::MenuUpdate);

    assert_eq!(
        batches(&ran.actions).first().map(|(slots, _)| slots.len()),
        Some(36)
    );
    assert_eq!(clicks(&early.actions), []);
    assert_eq!(clicks(&after.actions), [(28, ClickKind::Shift)]);
    assert_eq!(world.log, ["true", "too_soon", ""]);
}

/// A slot a hook read is batched only where this hook sees the same, as it
/// is clicked.
#[test]
fn a_slot_read_on_another_screen_is_batched_nowhere() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let source = r"fn on_menu_open() { state.chosen = menu.slot(27); }
fn on_timer(name) { log.info(`${menu.shift_click_all(state.chosen).reason}`); }
fn on_click(result) {}";
    let mut instance = instance_3(source);
    world.run(&mut instance, &HookEvent::MenuOpen);
    let first = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("sell")),
    );
    world.now = time::add(world.now, Duration::from_millis(100));
    world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: Some(27),
            answer: Ok(()),
        }),
    );

    // The same items on a new screen in the same window.
    world.menu.screen = Some(sell_chest(&mut gate, false));
    world.now = time::add(world.now, Duration::from_millis(100));
    let elsewhere = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("sell")),
    );

    assert_eq!(batches(&first.actions), [(vec![27, 28, 40], None)]);
    assert_eq!(batches(&elsewhere.actions), []);
    assert_eq!(world.log, ["", "screen_changed"]);
}

/// `screen` as it is after the server changed slot 27 to `stack`.
fn with_slot_27(screen: &Screen, stack: Option<&Item>) -> Screen {
    let items = screen
        .own()
        .chain(screen.player())
        .enumerate()
        .map(|(index, slot)| match index {
            27 => stack.cloned(),
            _ => slot.item().cloned(),
        });
    Screen::new(
        screen.id(),
        StateId::new(2),
        screen.kind(),
        "Sell",
        items.collect::<Vec<_>>(),
        None,
    )
}

/// A furnace, whose slot 27 is the bot's and holds what the chest's did.
fn furnace(gate: &mut ClickGate) -> Screen {
    let mut items: Vec<Option<Item>> = vec![None; 39];
    items[27] = Some(item("minecraft:cobblestone", 64));
    open(gate, ScreenKind::Furnace, 1, items)
}

/// For a slot a hook read, a batch is first refused for what a shift-click
/// of it is, so a script learns that it looked at something else: only then
/// for what it alone can't do, an empty slot or a screen that takes no
/// batch.
#[rstest::rstest]
#[case::another_screen_that_takes_none(27, |gate: &mut ClickGate, _: &Screen| furnace(gate), ["screen_changed", "screen_changed"])]
#[case::another_screen_that_lacks_the_slot(40, |gate: &mut ClickGate, _: &Screen| furnace(gate), ["bad_value", "bad_value"])]
#[case::another_screen_where_its_empty(
    27,
    |gate: &mut ClickGate, _: &Screen| open(gate, ScreenKind::Generic9x3, 1, vec![None; 63]),
    ["screen_changed", "screen_changed"]
)]
#[case::its_stack_gone(27, |_: &mut ClickGate, seen: &Screen| with_slot_27(seen, None), ["slot_changed", "slot_changed"])]
#[case::its_stack_changed(
    27,
    |_: &mut ClickGate, seen: &Screen| with_slot_27(seen, Some(&item("minecraft:dirt", 64))),
    ["slot_changed", "slot_changed"]
)]
#[case::fewer_of_its_stack(
    27,
    |_: &mut ClickGate, seen: &Screen| with_slot_27(seen, Some(&item("minecraft:cobblestone", 63))),
    ["slot_changed", "slot_changed"]
)]
#[case::read_empty_and_still_empty(30, |_: &mut ClickGate, seen: &Screen| seen.clone(), ["bad_value", ""])]
fn a_batch_of_a_slot_read_earlier_is_refused_first_as_a_shift_click_of_it(
    #[case] read: u16,
    #[case] now: fn(&mut ClickGate, &Screen) -> Screen,
    #[case] reasons: [&str; 2],
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let seen = sell_chest(&mut gate, false);
    world.menu.screen = Some(seen.clone());
    let mut instance = instance_3(&format!(
        r"fn on_menu_open() {{ state.chosen = menu.slot({read}); }}
fn on_timer(name) {{
  log.info(menu.shift_click_all(state.chosen).reason);
  log.info(menu.shift_click(state.chosen).reason);
}}
fn on_click(result) {{}}"
    ));
    world.run(&mut instance, &HookEvent::MenuOpen);

    world.menu.screen = Some(now(&mut gate, &seen));
    world.now = time::add(world.now, Duration::from_millis(500));
    let ran = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("sell")),
    );

    assert_eq!(batches(&ran.actions), []);
    assert_eq!(world.log, reasons);
}

/// S7: `shift_click_all` is level 3's: a script of an older level that
/// calls it stops there, with the level it needs.
#[test]
fn shift_click_all_stops_a_script_below_level_3_with_the_level() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));
    let mut two = instance_2("fn on_menu_open() { menu.shift_click_all(27); }");
    let mut with_per_tick = instance_2("fn on_menu_open() { menu.shift_click_all(27, 10); }");

    let ran = world.run(&mut two, &HookEvent::MenuOpen);
    let paced = world.run(&mut with_per_tick, &HookEvent::MenuOpen);

    let needs = ScriptErrorKind::Misuse(Misuse::NeedsLevel { level: 3, has: 2 });
    assert_eq!(stopped_for(&ran.outcome), Some(&needs));
    assert_eq!(stopped_for(&paced.outcome), Some(&needs));
    assert_eq!(batches(&ran.actions), []);
    assert_eq!(
        Misuse::NeedsLevel { level: 3, has: 2 }.to_string(),
        "this needs script API level 3; this mode's is 2"
    );
}

/// A script whose hook makes `call` on its third line and logs its answer.
fn makes_on_line_3(call: &str) -> String {
    format!(
        "fn on_menu_open() {{\n  log.info(\"before\");\n  let answer = {call};\n  log.info(answer.ok);\n}}\nfn on_click(result) {{}}"
    )
}

/// The lexer that stamps a script's level doesn't see a name in a text
/// (`levels`' test of it), so a function pointer reaches the batch at any
/// level: the call is judged where it's made.
#[rstest::rstest]
#[case::called("Fn(\"shift_click_all\").call(menu, 27)")]
#[case::called_as_a_function("call(Fn(\"shift_click_all\"), menu, 27)")]
#[case::curried("Fn(\"shift_click_all\").curry(menu).call(27)")]
#[case::with_per_tick("Fn(\"shift_click_all\").call(menu, 27, 36)")]
fn a_function_pointer_of_shift_click_all_stops_a_script_below_level_3_where_it_calls(
    #[case] call: &str,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));

    let ran = world.run(
        &mut instance_2(&makes_on_line_3(call)),
        &HookEvent::MenuOpen,
    );

    let Outcome::Stopped(error) = &ran.outcome else {
        panic!("not stopped: {:?}", ran.outcome);
    };
    assert_eq!(
        error.kind,
        ScriptErrorKind::Misuse(Misuse::NeedsLevel { level: 3, has: 2 })
    );
    assert_eq!(error.at.map(|at| at.line), Some(3));
    // Nothing onto the screen: a stopped script only closes it.
    assert!(
        menu_actions(&ran.actions)
            .iter()
            .all(|command| matches!(command, MenuCommand::Close(_))),
        "{:?}",
        ran.actions
    );
}

#[rstest::rstest]
#[case::called("Fn(\"shift_click_all\").call(menu, 27)", None)]
#[case::called_as_a_function("call(Fn(\"shift_click_all\"), menu, 27)", None)]
#[case::curried("Fn(\"shift_click_all\").curry(menu).call(27)", None)]
#[case::with_per_tick("Fn(\"shift_click_all\").call(menu, 27, 2)", Some(2))]
fn a_function_pointer_of_shift_click_all_sends_its_batch_at_level_3(
    #[case] call: &str,
    #[case] per_tick: Option<u8>,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(sell_chest(&mut gate, false));

    let ran = world.run(
        &mut instance_3(&makes_on_line_3(call)),
        &HookEvent::MenuOpen,
    );

    assert_eq!(stopped_for(&ran.outcome), None);
    assert_eq!(batches(&ran.actions), [(vec![27, 28, 40], per_tick)]);
    assert_eq!(world.log, ["before", "true"]);
}

#[test]
fn the_lore_helpers_read_every_line_a_slots_map_couldnt_keep() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let long = listing(800, "Someone").with_lore(
        (0..15)
            .map(|n| format!("{n:02} {}", "x".repeat(120)))
            .chain(["Seller: AfkBot1".to_owned()]),
    );
    world.menu.screen = Some(open(&mut gate, ScreenKind::Generic9x1, 1, vec![Some(long)]));
    let source = r#"fn on_menu_open() {
  let slot = menu.slot(0);
  log.info(`${slot.lore.len()} ${menu.lore_has(slot, "Seller: AfkBot1")} ${menu.lore_has(0, "Seller: AfkBot1")}`);
}"#;
    let mut instance = instance_2(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert!(matches!(ran.outcome, Outcome::Ran { .. }), "{ran:?}");
    assert_eq!(world.log, ["7 true true"]);
}

// --- Reading ---

#[test]
fn a_hook_reads_the_screen_its_slots_and_their_items_as_plain_data() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let source = r#"fn on_menu_open() {
  log.info(`${menu.open} ${menu.kind} ${menu.title} ${menu.rows}x${menu.columns} ${menu.slots.len()} ${menu.player.len()} ${menu.player[0]}`);
  let first = menu.slot(0);
  log.info(`${first.index} ${first.row} ${first.column} ${first.id} ${first.count} ${first.name} ${first.potion}`);
  log.info(`${menu.lore_number(first, "Price")} ${menu.lore_has(0, "Seller: Someone")} ${first.empty}`);
  let button = menu.at(2, 4);
  log.info(`${button.index} ${button.name} ${menu.find("minecraft:arrow").index} ${menu.slot(5).empty} ${menu.slot(5).id}`);
  state.kept = first;
}"#;
    let mut instance = instance_2(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert!(matches!(ran.outcome, Outcome::Ran { .. }), "{ran:?}");
    assert_eq!(
        world.log,
        [
            "true generic_9x3 Auction House 3x9 27 36 27",
            "0 0 0 minecraft:potion 1 Potion of the Turtle Master minecraft:turtle_master",
            "500.0 true false",
            "22 Next Page 22 true ",
        ]
    );
}

#[test]
fn without_a_screen_the_menu_reads_as_none() {
    let mut world = World::new();
    let source = r"fn on_join(first) {
  log.info(`${menu.open} ${menu.kind} ${menu.slots.len()} ${menu.slot(0)} ${menu.cursor} ${menu.screen} ${sign.open} ${sign.side}`);
}";
    let mut instance = instance_2(source);

    world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(world.log, ["false  0    false "]);
}

#[test]
fn the_inventory_reads_its_slots_finds_and_counts_items_and_names_the_hotbar() {
    let mut world = World::new();
    let mut slots: Vec<Option<Item>> = vec![None; 46];
    slots[10] = Some(item("minecraft:potion", 2).with_potion(Some("minecraft:turtle_master")));
    slots[36] =
        Some(item("minecraft:diamond_sword", 1).with_enchantments([("minecraft:sharpness", 5)]));
    slots[40] = Some(item("minecraft:potion", 3));
    world.menu.inventory = BotInventory::new(slots);
    let source = r#"fn on_join(first) {
  let potion = inventory.find("minecraft:potion");
  let sword = inventory.hotbar(1);
  log.info(`${inventory.slots.len()} ${inventory.slots[0]} ${potion.index} ${potion.screen} ${inventory.count("minecraft:potion")} ${inventory.slot(10).potion}`);
  log.info(`${sword.index} ${sword.enchantments["minecraft:sharpness"]} ${inventory.hotbar(10)}`);
}"#;
    let mut instance = instance_2(source);

    world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(world.log, ["41 5 10  5 minecraft:turtle_master", "36 5 "]);
}

#[test]
fn a_merchants_trades_read_as_maps_of_items() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen =
        open(&mut gate, ScreenKind::Merchant, 1, Vec::new()).with_offers([TradeOffer::new(
            item("minecraft:emerald", 3),
            None,
            item("minecraft:bread", 6),
            false,
        )]);
    world.menu.screen = Some(screen);
    let source = r"fn on_menu_open() {
  let trade = menu.trade(0);
  log.info(`${menu.trades} ${trade.cost_count} ${trade.cost_id} ${trade.second_id} ${trade.result_id} ${trade.result_count} ${trade.out_of_stock} ${menu.trade(1)}`);
}";
    let mut instance = instance_2(source);

    world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(
        world.log,
        ["1 3 minecraft:emerald  minecraft:bread 6 false "]
    );
}

#[test]
fn numbers_read_as_servers_write_them_with_either_decimal_mark() {
    let mut world = World::new();
    let source = r#"fn on_join(first) {
  log.info(`${menu.number("Price: 1,250.5 coins")} ${menu.number("2k")} ${menu.number("Seller: AfkBot1")} ${menu.number("1.234,5", ",")}`);
}"#;
    let mut instance = instance_2(source);

    world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(world.log, ["1250.5 2000.0  1234.5"]);
}

#[test]
fn a_decimal_mark_that_is_neither_a_point_nor_a_comma_stops_the_script() {
    let mut world = World::new();
    let mut instance = instance_2("fn on_join(first) {\n  menu.number(\"5\", \";\");\n}");

    let ran = world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(
        stopped_for(&ran.outcome),
        Some(&ScriptErrorKind::Misuse(Misuse::UnknownDecimalMark))
    );
}

// --- Clicks ---

#[test]
fn a_click_goes_out_as_the_screens_action_and_waits_for_its_fate() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let source = r"fn on_menu_open() {
  let first = menu.click(0);
  let second = menu.click(1);
  log.info(`${first.ok} ${second.ok} ${second.reason} ${menu.pending}`);
}
fn on_click(result) {
  log.info(`${result.ok} ${result.reason} ${result.slot} ${menu.pending}`);
}";
    let mut instance = instance_2(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);
    world.now = time::add(world.now, Duration::from_millis(100));
    world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: Some(0),
            answer: Ok(()),
        }),
    );

    assert_eq!(clicks(&ran.actions), [(0, ClickKind::Left)]);
    assert_eq!(
        world.log,
        ["true false click_pending true", "true  0 false"]
    );
    assert!(!instance.awaits_fate());
}

#[rstest::rstest]
#[case::corrected(Refusal::Rejected, "rejected")]
#[case::a_result_slot(Refusal::Unclear, "unclear")]
#[case::replaced(Refusal::Replaced, "replaced")]
#[case::unanswered(Refusal::Unanswered, "unanswered")]
#[case::refused_at_sending(Refusal::ScreenChanged, "screen_changed")]
#[case::refused_as_unsure(Refusal::ScreenUnsure, "screen_unsure")]
#[case::refused_on_bedrock(Refusal::NotOnBedrock, "not_on_bedrock")]
fn on_click_hears_every_fate_and_every_refusal_at_sending(
    #[case] answer: Refusal,
    #[case] reason: &str,
) {
    let mut world = World::new();
    let mut instance = instance_2(
        "fn on_click(result) { log.info(`${result.ok} ${result.reason} ${result.slot}`); }",
    );

    world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: None,
            answer: Err(answer),
        }),
    );

    assert_eq!(world.log, [format!("false {reason} ")]);
}

#[test]
fn every_kind_of_click_is_its_own_and_a_number_key_names_its_hotbar_slot() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let mut instance = instance_2(
        "fn on_click(result) {}\nfn on_menu_open() { log.info(`${menu.swap(0, 10).reason}`); }\nfn on_timer(name) {\n  if name == \"right\" { menu.right_click(1); }\n  if name == \"shift\" { menu.shift_click(1); }\n  if name == \"swap\" { menu.swap(2, 3); }\n  if name == \"drop\" { menu.drop(2); }\n  if name == \"stack\" { menu.drop_stack(2); }\n}",
    );
    let mut all = Vec::new();
    world.run(&mut instance, &HookEvent::MenuOpen);

    for name in ["right", "shift", "swap", "drop", "stack"] {
        world.now = time::add(world.now, Duration::from_millis(100));
        let ran = world.run(
            &mut instance,
            &HookEvent::Timer(crate::support::timer(name)),
        );
        all.extend(clicks(&ran.actions));
        world.run(
            &mut instance,
            &HookEvent::Click(ClickOutcome {
                slot: None,
                answer: Ok(()),
            }),
        );
    }

    assert_eq!(world.log, ["bad_value"]);
    assert_eq!(
        all,
        [
            (1, ClickKind::Right),
            (1, ClickKind::Shift),
            (2, ClickKind::NumberKey(HotbarSlot::try_from(2).unwrap())),
            (2, ClickKind::Drop),
            (2, ClickKind::DropStack),
        ]
    );
}

#[test]
fn a_slot_read_in_an_earlier_hook_is_clicked_only_where_this_hook_sees_the_same() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let source = r"fn on_menu_open() { state.chosen = menu.slot(0); }
fn on_timer(name) { log.info(`${menu.click(state.chosen).reason}`); }
fn on_click(result) {}";
    let mut instance = instance_2(source);
    world.run(&mut instance, &HookEvent::MenuOpen);

    // Another player bought the listing; a cheaper one took its slot.
    let mut changed: Vec<Option<Item>> = vec![Some(listing(400, "Someone"))];
    changed.resize(27, None);
    world.menu.screen = Some(Screen::new(
        screen.id(),
        StateId::new(2),
        ScreenKind::Generic9x3,
        "Auction House",
        changed,
        None,
    ));
    world.now = time::add(world.now, Duration::from_millis(500));
    let refused = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("buy")),
    );

    // The same item on a new screen in the same window.
    let reopened = auction(&mut gate);
    world.menu.screen = Some(reopened);
    world.now = time::add(world.now, Duration::from_millis(500));
    let elsewhere = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("buy")),
    );

    // Back as it was.
    world.menu.screen = Some(screen);
    world.now = time::add(world.now, Duration::from_millis(500));
    let taken = world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("buy")),
    );

    assert_eq!(clicks(&refused.actions), []);
    assert_eq!(clicks(&elsewhere.actions), []);
    assert_eq!(clicks(&taken.actions), [(0, ClickKind::Left)]);
    assert_eq!(world.log, ["slot_changed", "screen_changed", ""]);
}

#[test]
fn a_click_without_a_screen_on_no_slot_or_too_soon_is_refused_and_sends_nothing() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_2(
        "fn on_join(first) { log.info(menu.click(0).reason); }\nfn on_menu_open() { log.info(`${menu.click(99).reason} ${menu.click(\"x\").reason} ${menu.click(0).reason}`); }\nfn on_click(result) { log.info(menu.click(1).reason); }",
    );
    let joined = world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(auction(&mut gate));
    let opened = world.run(&mut instance, &HookEvent::MenuOpen);
    // The fate comes 20 ms after the click: within the 50 ms a click waits.
    world.now = time::add(world.now, Duration::from_millis(20));
    let fate = world.run(
        &mut instance,
        &HookEvent::Click(ClickOutcome {
            slot: Some(0),
            answer: Ok(()),
        }),
    );

    assert_eq!(clicks(&joined.actions), []);
    assert_eq!(clicks(&opened.actions), [(0, ClickKind::Left)]);
    assert_eq!(clicks(&fate.actions), []);
    assert_eq!(world.log, ["no_menu", "bad_value bad_value ", "too_soon"]);
}

/// A jukebox's screen, new in 26.4: its kind, its title and its grid read,
/// no slot of its own or of the bot's, and a click on any slot is
/// `bad_value` and sends nothing (Plan.md P17.16).
#[test]
fn a_jukebox_reads_its_kind_and_title_and_no_slot() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let discs = (0..63)
        .map(|_| Some(item("minecraft:music_disc_cat", 1)))
        .collect();
    world.menu.screen = Some(open(&mut gate, ScreenKind::Jukebox, 1, discs));
    let mut instance = instance_2(
        r#"fn on_menu_open() {
  log.info(`${menu.kind} ${menu.title} ${menu.rows}x${menu.columns} ${menu.slots.len()} ${menu.player.len()} ${menu.slot(0)} ${menu.at(0, 0)} ${menu.find("minecraft:music_disc_cat")}`);
  log.info(`${menu.click(0).reason} ${menu.shift_click(27).reason} ${menu.swap(62, 0).reason}`);
}
fn on_click(result) {}"#,
    );

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(clicks(&ran.actions), []);
    assert_eq!(
        world.log,
        [
            "jukebox Auction House 3x9 0 0   ",
            "bad_value bad_value bad_value"
        ]
    );
}

/// A lectern's screen: its kind and its title read, no grid, no slot of
/// its book or of the bot's, and a click on any slot is `bad_value` and
/// sends nothing (Plan.md P17.20).
#[test]
fn a_lectern_reads_its_kind_and_title_and_no_slot() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let book = (0..37)
        .map(|_| Some(item("minecraft:written_book", 1)))
        .collect();
    world.menu.screen = Some(open(&mut gate, ScreenKind::Lectern, 1, book));
    let mut instance = instance_2(
        r#"fn on_menu_open() {
  log.info(`${menu.kind} ${menu.title} ${menu.rows}x${menu.columns} ${menu.slots.len()} ${menu.player.len()} ${menu.slot(0)} ${menu.find("minecraft:written_book")}`);
  log.info(`${menu.click(0).reason} ${menu.shift_click(1).reason} ${menu.swap(28, 0).reason}`);
}
fn on_click(result) {}"#,
    );

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(clicks(&ran.actions), []);
    assert_eq!(
        world.log,
        [
            "lectern Auction House x 0 0  ",
            "bad_value bad_value bad_value"
        ]
    );
}

#[test]
fn a_dead_bot_clicks_nothing() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let mut instance = instance_2("fn on_death() { log.info(menu.click(0).reason); }");

    let ran = world.run(&mut instance, &HookEvent::Death);

    assert_eq!(clicks(&ran.actions), []);
    assert_eq!(world.log, ["dead"]);
}

#[test]
fn a_button_a_trade_and_a_name_go_out_on_their_own_screens_only() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let price = MessageDraft {
        key: "price".to_owned(),
        text: "{price}".to_owned(),
        values: vec![ValueDraft {
            name: "price".to_owned(),
            kind: ValueKind::Integer {
                min: 1,
                max: 1_000_000,
            },
        }],
    };
    let source = r#"fn on_menu_open() {
  log.info(`${menu.kind} ${menu.button(1).reason} ${menu.select_trade(0).reason} ${menu.rename("price", #{ price: 1499.9 }).reason}`);
}
fn on_click(result) {}"#;
    let mut instance = level_2(source, vec![price], Vec::new());
    let mut actions = Vec::new();

    for kind in [
        ScreenKind::Enchantment,
        ScreenKind::Merchant,
        ScreenKind::Anvil,
        ScreenKind::Generic9x1,
    ] {
        let screen = open(&mut gate, kind, 1, Vec::new());
        let screen = if kind == ScreenKind::Merchant {
            screen.with_offers([TradeOffer::new(
                item("minecraft:emerald", 1),
                None,
                item("minecraft:bread", 1),
                false,
            )])
        } else {
            screen
        };
        world.menu.screen = Some(screen);
        world.now = time::add(world.now, Duration::from_millis(100));
        let ran = world.run(&mut instance, &HookEvent::MenuOpen);
        actions.extend(menu_actions(&ran.actions).into_iter().cloned());
        world.run(
            &mut instance,
            &HookEvent::Click(ClickOutcome {
                slot: None,
                answer: Ok(()),
            }),
        );
    }

    assert_eq!(
        world.log,
        [
            "enchantment  bad_value bad_value",
            "merchant bad_value  bad_value",
            "anvil bad_value bad_value ",
            "generic_9x1 bad_value bad_value bad_value",
        ]
    );
    let names: Vec<&str> = actions
        .iter()
        .filter_map(|command| match command {
            MenuCommand::Act(MenuAction::Rename(rename)) => Some(rename.name().as_str()),
            _ => None,
        })
        .collect();
    // M15: a decimal for a whole number counts down.
    assert_eq!(names, ["1499"]);
    assert_eq!(actions.len(), 3);
}

#[test]
fn every_slot_of_a_full_screen_and_a_trade_with_the_most_a_server_sends_reads_within_the_limits() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let heavy = || {
        let many: Vec<(String, i32)> = (0..20)
            .map(|n| (format!("minecraft:e{n:02}"), 255))
            .collect();
        item("minecraft:enchanted_book", 64)
            .named(&"\u{1f600}".repeat(100))
            .with_lore((0..20).map(|_| "\u{1f600}".repeat(200)))
            .with_enchantments(many.iter().map(|(id, level)| (id.as_str(), *level)))
            .with_stored_enchantments(many.iter().map(|(id, level)| (id.as_str(), *level)))
    };
    let screen = open(&mut gate, ScreenKind::Merchant, 1, vec![Some(heavy()); 3])
        .with_offers((0..64).map(|_| TradeOffer::new(heavy(), Some(heavy()), heavy(), false)));
    world.menu.screen = Some(screen);
    let source = r"fn on_menu_open() {
  let n = 0;
  for i in menu.slots { let slot = menu.slot(i); n += slot.enchantments.len() + slot.stored_enchantments.len() + slot.lore.len(); }
  for i in 0..menu.trades { let trade = menu.trade(i); n += trade.result_stored_enchantments.len(); }
  state.kept = menu.slot(0).id;
  log.info(`${n}`);
}";
    let mut instance = instance_2(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert!(matches!(ran.outcome, Outcome::Ran { .. }), "{ran:?}");
    // 3 slots of 16 enchantments of each kind and 1 line of lore (a name of
    // 64 four-byte characters takes 256 bytes, a line of 128 takes 512),
    // and 64 trades of 16.
    assert_eq!(world.log, [format!("{}", 3 * (32 + 1) + 64 * 16)]);
}

#[test]
fn a_name_from_a_message_the_mode_doesnt_declare_stops_the_script() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(open(&mut gate, ScreenKind::Anvil, 1, Vec::new()));
    let mut instance =
        instance_2("fn on_menu_open() {\n  menu.rename(\"price\", #{ price: 5 });\n}");

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(
        stopped_for(&ran.outcome),
        Some(&ScriptErrorKind::Misuse(Misuse::UnknownMessage))
    );
}

#[test]
fn a_close_names_the_screen_the_hook_saw_and_frees_the_keys_for_the_rest_of_the_hook() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let source = r"fn on_menu_open() {
  log.info(`${keys.jump.tap().reason} ${mouse.right.hold().reason} ${look.at(0, 0).reason} ${hotbar.select(2).reason} ${inventory.open().reason}`);
  let closed = menu.close();
  log.info(`${closed.ok} ${menu.close().reason} ${keys.jump.tap().ok} ${menu.click(0).reason}`);
}";
    let mut instance = instance_2(source);

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(
        world.log,
        [
            "screen_open screen_open screen_open screen_open screen_open",
            "true no_menu true no_menu",
        ]
    );
    assert_eq!(
        menu_actions(&ran.actions),
        [&MenuCommand::Close(screen.id())]
    );
}

#[test]
fn the_inventory_opens_only_with_no_screen_and_then_holds_the_keys_back() {
    let mut world = World::new();
    let mut instance = instance_2(
        "fn on_join(first) { log.info(`${inventory.open().ok} ${keys.forward.hold().reason}`); }",
    );

    let ran = world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(menu_actions(&ran.actions), [&MenuCommand::OpenInventory]);
    assert_eq!(world.log, ["true screen_open"]);
}

#[test]
fn a_release_is_never_refused_while_a_screen_is_open() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let mut instance =
        instance_2("fn on_menu_update() { log.info(`${mouse.right.release().ok}`); }");

    let ran = world.run(&mut instance, &HookEvent::MenuUpdate);

    assert_eq!(world.log, ["true"]);
    assert!(
        ran.actions
            .contains(&Action::Release(Input::Mouse(MouseButton::Right)))
    );
}

// --- A screen opening ---

/// A farm that holds the right button from `on_join`, at `level`.
fn farm(level: u8, source: &str) -> Instance {
    let draft = ScriptDraft {
        api: level,
        ..draft(source)
    };
    Instance::new(program_of(draft), 7, still())
}

const FARM: &str = "fn on_join(first) { mouse.right.hold(); keys.sneak.hold_for(60000); }";
const LEFT: Input = Input::Mouse(MouseButton::Left);
const RIGHT: Input = Input::Mouse(MouseButton::Right);
const SNEAK: Input = Input::Key(Key::Sneak);

#[test]
fn a_level_1_farm_has_a_servers_screen_closed_and_its_buttons_pressed_again() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(1, FARM);
    world.run(&mut instance, &HookEvent::Join { first: true });
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    world.now = time::add(world.now, Duration::from_secs(20));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(ran.outcome, Outcome::NotDefined);
    assert_eq!(
        ran.actions,
        [
            Action::Menu(MenuCommand::Close(screen.id())),
            Action::Press {
                input: RIGHT,
                kind: PressKind::Hold
            },
            Action::Press {
                input: SNEAK,
                kind: PressKind::Hold
            },
        ]
    );
    assert!(instance.is_held(RIGHT));
    assert!(instance.is_held(SNEAK));
    // The sneak's hold ends when it was to end: 40 s on.
    assert_eq!(
        instance.next_wake(),
        Some(time::add(world.now, Duration::from_secs(40)))
    );
}

#[test]
fn a_level_1_script_hears_the_screen_as_a_let_go_even_when_a_press_is_refused() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(1, "fn on_join(first) { mouse.right.hold(); }");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(auction(&mut gate));
    // 100 ms on: the use button's hold waits 500 ms between presses.
    world.now = time::add(world.now, Duration::from_millis(100));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert!(!instance.is_held(RIGHT));
    assert_eq!(ran.refused.len(), 1);
    assert_eq!(
        ran.refused.first().map(|refused| refused.reason),
        Some(Refusal::TooSoon)
    );
}

/// A level-1 farm whose `on_join` runs `holds`, and a server's screen that
/// opens `ms` milliseconds after the join: the world with that screen closed
/// again, as the engine asked, the farm, and what it did at the opening.
fn farm_met_by_a_screen(holds: &str, ms: u64) -> (World, Instance, Ran) {
    met_by_a_screen(&format!("fn on_join(first) {{ {holds} }}"), ms)
}

/// [`farm_met_by_a_screen`] for a whole `source`.
fn met_by_a_screen(source: &str, ms: u64) -> (World, Instance, Ran) {
    let mut world = World::new();
    let mut instance = farm(1, source);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.now = time::add(world.now, Duration::from_millis(ms));
    let ran = a_screen_opens(&mut world, &mut instance);
    (world, instance, ran)
}

/// Lets time pass until `ms` milliseconds after the tests' start.
fn until(world: &mut World, instance: &mut Instance, ms: u64) -> Vec<Ran> {
    let end = time::add(start(), Duration::from_millis(ms));
    world.pass(instance, time::elapsed(world.now, end))
}

/// Runs `on_timer("act")`, whatever timers the script has.
fn act(world: &mut World, instance: &mut Instance) -> Ran {
    world.run(instance, &HookEvent::Timer(timer("act")))
}

/// A server's screen opens and `instance` hears of it; the close it asks for
/// is carried out.
fn a_screen_opens(world: &mut World, instance: &mut Instance) -> Ran {
    let screen = auction(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());
    let ran = world.run(instance, &HookEvent::MenuOpen);
    if menu_actions(&ran.actions).contains(&&MenuCommand::Close(screen.id())) {
        world.menu.screen = None;
    }
    ran
}

/// A button goes down at most once in 500 ms. A screen that opens 300 ms
/// after the farm pressed its button leaves the press to be made again too
/// soon: it's made when those 500 ms are over, never forgotten.
#[rstest::rstest]
#[case::the_left_button("mouse.left.hold();", LEFT, PressKind::Hold)]
#[case::the_right_button("mouse.right.hold();", RIGHT, PressKind::Hold)]
#[case::the_right_button_until_used(
    "mouse.right.hold_until_used();",
    RIGHT,
    PressKind::HoldUntilUsed
)]
#[case::a_hold_for_with_time_left("mouse.right.hold_for(60000);", RIGHT, PressKind::Hold)]
fn a_press_too_soon_after_a_screen_is_made_once_the_limiter_allows_it(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] kind: PressKind,
) {
    let (mut world, mut instance, ran) = farm_met_by_a_screen(holds, 300);
    let closed = world.menu.screen.is_none();
    let at_the_screen = instance.is_held(input);

    world.pass(&mut instance, Duration::from_millis(199));
    let a_millisecond_early = instance.is_held(input);
    world.pass(&mut instance, Duration::from_millis(1));

    assert_eq!(ran.outcome, Outcome::NotDefined);
    assert!(closed, "the screen is closed at once");
    assert!(!at_the_screen);
    assert!(!a_millisecond_early);
    assert!(
        instance.is_held(input),
        "the button is still up 500 ms after its first press; presses: {:?}",
        world.presses()
    );
    assert_eq!(world.presses(), [(input, kind), (input, kind)]);
}

/// Whatever a farm holds, and whenever one to four screens open while the
/// limiter still waits: the input is down again when the wait is over, by one
/// press.
#[rstest::rstest]
#[case::the_left_button("mouse.left.hold();", LEFT, 500)]
#[case::the_right_button("mouse.right.hold();", RIGHT, 500)]
#[case::the_right_button_until_used("mouse.right.hold_until_used();", RIGHT, 500)]
#[case::the_right_button_for_a_time("mouse.right.hold_for(550);", RIGHT, 500)]
#[case::a_key("keys.sneak.hold();", SNEAK, 250)]
fn whenever_a_screen_opens_the_input_is_down_again_by_the_limits_end(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] limit: u64,
) {
    let screens = prop::collection::btree_set(0..limit * 1_000, 1..5);
    proptest!(ProptestConfig::with_cases(64), |(screens in screens)| {
        let mut world = World::new();
        let mut instance = farm(1, &format!("fn on_join(first) {{ {holds} }}"));
        world.run(&mut instance, &HookEvent::Join { first: true });
        for micros in &screens {
            world.now = time::add(start(), Duration::from_micros(*micros));
            a_screen_opens(&mut world, &mut instance);
            prop_assert!(!instance.is_held(input));
        }

        until(&mut world, &mut instance, limit);

        prop_assert!(instance.is_held(input), "screens after {screens:?} µs");
        prop_assert_eq!(world.presses().len(), 2);
    });
}

/// Each input waits for its own limit: a key 250 ms, a button 500 ms.
#[test]
fn each_press_too_soon_after_a_screen_is_made_at_its_own_time() {
    let (mut world, mut instance, _) =
        farm_met_by_a_screen("mouse.right.hold(); keys.sneak.hold();", 100);
    let mut down = Vec::new();

    for ms in [249, 250, 499, 500] {
        until(&mut world, &mut instance, ms);
        down.push((instance.is_held(SNEAK), instance.is_held(RIGHT)));
    }

    assert_eq!(
        down,
        [(false, false), (true, false), (true, false), (true, true)]
    );
}

/// What a script reads while a press waits: the input is up, and a hold of
/// its own is too soon and changes nothing. The press still comes, as the
/// script held the input before the screen.
#[test]
fn while_a_press_waits_the_input_reads_up_and_a_hold_too_soon_changes_nothing() {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { log.info(`${mouse.right.held} ${mouse.right.hold_for(1000).reason}`); }",
        300,
    );

    until(&mut world, &mut instance, 400);
    act(&mut world, &mut instance);
    until(&mut world, &mut instance, 60_000);
    act(&mut world, &mut instance);

    assert_eq!(world.log, ["false too_soon", "true "]);
    assert_eq!(
        world.presses(),
        [(RIGHT, PressKind::Hold), (RIGHT, PressKind::Hold)]
    );
}

/// What was left of a `hold_for` is reckoned when the press is made: it ends
/// when the script's own would have.
#[test]
fn a_hold_for_pressed_later_still_ends_when_it_was_to_end() {
    let (mut world, mut instance, _) = farm_met_by_a_screen("mouse.right.hold_for(2000);", 300);
    let mut down = Vec::new();

    for ms in [500, 1_999, 2_000] {
        until(&mut world, &mut instance, ms);
        down.push(instance.is_held(RIGHT));
    }

    assert_eq!(down, [true, true, false]);
    assert_eq!(
        world.performed.last(),
        Some(&Action::Release(RIGHT)),
        "let go by itself"
    );
}

/// A `hold_for` with less than a game tick left when its press would be
/// allowed is over: nothing is pressed for it.
#[test]
fn a_hold_for_that_is_over_before_its_press_is_allowed_isnt_pressed() {
    let (mut world, mut instance, _) = farm_met_by_a_screen("mouse.right.hold_for(549);", 300);

    until(&mut world, &mut instance, 60_000);

    assert_eq!(world.presses(), [(RIGHT, PressKind::Hold)]);
    assert!(!instance.is_held(RIGHT));
    assert_eq!(instance.next_wake(), None);
}

/// The press made later counts once for the limiter, at the moment it's
/// made: the script's next one waits 500 ms from there.
#[test]
fn a_press_made_later_counts_once_and_from_its_own_moment() {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { mouse.right.release(); log.info(mouse.right.hold().reason); }",
        300,
    );

    for ms in [999, 1_000] {
        until(&mut world, &mut instance, ms);
        act(&mut world, &mut instance);
    }

    assert_eq!(world.log, ["too_soon", ""]);
    assert_eq!(world.presses().len(), 3);
}

/// One due thing a wake (ADR-0043): the press goes first, and a timer due at
/// the same moment runs in the next wake, at once, and finds the input down.
#[test]
fn a_press_made_later_is_a_wake_of_its_own_before_a_timer_that_is_due_too() {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); timer.after(500, \"look\"); }\nfn on_timer(name) { log.info(`${name} ${mouse.right.held}`); }",
        300,
    );
    world.now = time::add(start(), Duration::from_millis(500));

    let first = world.wake(&mut instance);
    let second = world.wake(&mut instance);

    assert_eq!(
        first.actions,
        [Action::Press {
            input: RIGHT,
            kind: PressKind::Hold
        }]
    );
    assert_eq!(first.outcome, Outcome::Ran { operations: 0 });
    assert_eq!(first.next_wake, Some(world.now));
    assert_eq!(first.refused, []);
    assert_eq!(logged(&second.actions), ["look true"]);
    assert_eq!(second.next_wake, None);
}

/// What the script does with the input itself, before the press is made,
/// is its last word: the press that waited is dropped.
#[rstest::rstest]
#[case::a_release("mouse.right.hold();", "mouse.right.release();", RIGHT, &[])]
#[case::a_release_of_every_key("keys.sneak.hold();", "keys.release_all();", SNEAK, &[])]
#[case::a_tap(
    "mouse.right.hold();",
    "mouse.right.tap();",
    RIGHT,
    &[(RIGHT, PressKind::Tap)]
)]
fn a_press_that_waits_is_dropped_when_the_script_lets_go_of_the_input_or_taps_it(
    #[case] holds: &str,
    #[case] does: &str,
    #[case] input: Input,
    #[case] pressed: &[(Input, PressKind)],
) {
    let (mut world, mut instance, _) = met_by_a_screen(
        &format!("fn on_join(first) {{ {holds} }}\nfn on_timer(name) {{ {does} }}"),
        200,
    );

    act(&mut world, &mut instance);
    until(&mut world, &mut instance, 60_000);

    assert!(!instance.is_held(input));
    assert_eq!(world.presses().get(1..), Some(pressed));
}

/// Letting go of the keys leaves a button's press waiting: `keys` has no
/// buttons.
#[test]
fn a_buttons_press_still_comes_when_the_script_lets_go_of_every_key() {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { keys.release_all(); }",
        300,
    );

    act(&mut world, &mut instance);
    until(&mut world, &mut instance, 500);

    assert!(instance.is_held(RIGHT));
}

/// The script holds the input itself, at the moment the press is allowed and
/// before it's made: nothing is pressed twice, and its own length counts.
#[test]
fn a_press_that_waits_is_dropped_when_the_script_presses_the_input_itself() {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { mouse.right.hold_for(1000); }",
        300,
    );
    world.now = time::add(start(), Duration::from_millis(500));

    act(&mut world, &mut instance);
    until(&mut world, &mut instance, 1_499);
    let before_its_end = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 1_500);

    assert!(before_its_end);
    assert!(!instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 2);
}

/// A server may open one screen after another, its rules and then a daily
/// reward. Each is closed, and what the script held before the first comes
/// back when the limiter allows it, by one press.
#[rstest::rstest]
#[case::two_screens("mouse.right.hold();", PressKind::Hold, &[100, 300])]
#[case::three_screens("mouse.right.hold();", PressKind::Hold, &[100, 300, 499])]
#[case::three_at_one_moment("mouse.right.hold();", PressKind::Hold, &[300, 300, 300])]
#[case::two_over_a_hold_until_used(
    "mouse.right.hold_until_used();",
    PressKind::HoldUntilUsed,
    &[100, 300]
)]
fn a_press_that_waits_is_carried_over_another_screen_the_engine_closes(
    #[case] holds: &str,
    #[case] kind: PressKind,
    #[case] screens: &[u64],
) {
    let mut world = World::new();
    let mut instance = farm(1, &format!("fn on_join(first) {{ {holds} }}"));
    world.run(&mut instance, &HookEvent::Join { first: true });
    let mut closed = 0;

    for ms in screens {
        until(&mut world, &mut instance, *ms);
        let ran = a_screen_opens(&mut world, &mut instance);
        closed += menu_actions(&ran.actions).len();
    }
    until(&mut world, &mut instance, 499);
    let a_millisecond_early = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 500);

    assert_eq!(closed, screens.len());
    assert!(!a_millisecond_early);
    assert!(
        instance.is_held(RIGHT),
        "the button is still up 500 ms after its first press; presses: {:?}",
        world.presses()
    );
    assert_eq!(world.presses(), [(RIGHT, kind), (RIGHT, kind)]);
}

/// Carried over, a `hold_for` still ends when the script's own would have.
#[test]
fn a_hold_for_carried_over_another_screen_ends_when_it_was_to_end() {
    let (mut world, mut instance, _) = farm_met_by_a_screen("mouse.right.hold_for(2000);", 100);
    until(&mut world, &mut instance, 300);
    a_screen_opens(&mut world, &mut instance);
    let mut down = Vec::new();

    for ms in [500, 1_999, 2_000] {
        until(&mut world, &mut instance, ms);
        down.push(instance.is_held(RIGHT));
    }

    assert_eq!(down, [true, true, false]);
}

/// The press's time comes when the next screen is open already and the
/// script hasn't heard of it yet: the press isn't lost to it. It waits, with
/// no wake asked for at once, and comes when that screen is closed.
#[test]
fn a_press_that_is_due_behind_a_screen_not_heard_of_yet_comes_after_it() {
    let (mut world, mut instance, _) = farm_met_by_a_screen("mouse.right.hold();", 100);
    world.now = time::add(start(), Duration::from_millis(500));
    world.menu.screen = Some(auction(&mut ClickGate::new()));

    let due = world.wake(&mut instance);
    let behind = instance.is_held(RIGHT);
    world.now = time::add(start(), Duration::from_millis(510));
    let heard = a_screen_opens(&mut world, &mut instance);

    assert_eq!(due.actions, []);
    assert!(due.next_wake > Some(time::add(start(), Duration::from_millis(500))));
    assert!(!behind);
    assert_eq!(menu_actions(&heard.actions).len(), 1);
    assert!(instance.is_held(RIGHT), "presses: {:?}", world.presses());
    assert_eq!(world.presses().len(), 2);
}

/// The bot's own inventory is a screen the script asked for: it lets go of
/// everything, and the press that waits with it.
#[test]
fn a_press_that_waits_is_dropped_when_the_script_opens_the_inventory() {
    let mut world = World::new();
    let mut instance = farm(
        2,
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { inventory.open(); }",
    );
    world.run(&mut instance, &HookEvent::Join { first: true });
    until(&mut world, &mut instance, 100);
    a_screen_opens(&mut world, &mut instance);
    act(&mut world, &mut instance);
    let id: ScreenId = ClickGate::new().opened(WindowId::INVENTORY);
    world.menu.screen = Some(Screen::new(
        id,
        StateId::new(0),
        ScreenKind::Inventory,
        "",
        Vec::new(),
        None,
    ));

    world.run(&mut instance, &HookEvent::MenuOpen);
    world.menu.screen = None;
    until(&mut world, &mut instance, 60_000);

    assert!(!instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 1);
    assert_eq!(instance.next_wake(), None);
}

/// Something that happens to a bot while a press waits.
type Meanwhile = fn(&mut World, &mut Instance);

/// Whatever puts the bot somewhere new, takes it out of the world or lets go
/// of the input below the script drops the press that waits: afterwards
/// nothing is pressed that no hook asked for.
#[rstest::rstest]
#[case::a_death_and_a_respawn(|world: &mut World, instance: &mut Instance| {
    world.run(instance, &HookEvent::Death);
    world.run(instance, &HookEvent::Respawn);
})]
#[case::another_world(|world: &mut World, instance: &mut Instance| {
    world.run(instance, &HookEvent::WorldChange);
})]
#[case::between_worlds_at_a_hook(|world: &mut World, instance: &mut Instance| {
    world.presence = Presence::NotInWorld;
    act(world, instance);
    world.presence = Presence::InWorld;
})]
#[case::between_worlds_at_a_wake(|world: &mut World, instance: &mut Instance| {
    world.presence = Presence::NotInWorld;
    world.wake(instance);
    world.presence = Presence::InWorld;
})]
#[case::another_session(|world: &mut World, instance: &mut Instance| {
    instance.disconnected();
    world.run(instance, &HookEvent::Join { first: false });
})]
#[case::a_let_go_below_the_script(|_: &mut World, instance: &mut Instance| {
    instance.let_go([RIGHT]);
})]
fn a_press_that_waits_is_dropped_by_what_happens_to_the_bot(#[case] meanwhile: Meanwhile) {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { if first { mouse.right.hold(); } }\nfn on_timer(name) {}",
        300,
    );
    until(&mut world, &mut instance, 400);

    meanwhile(&mut world, &mut instance);
    until(&mut world, &mut instance, 60_000);

    assert!(!instance.is_held(RIGHT));
    assert_eq!(world.presses(), [(RIGHT, PressKind::Hold)]);
    assert_eq!(instance.next_wake(), None);
}

/// A script that ends, or that a limit stops, presses nothing more.
#[rstest::rstest]
#[case::its_end(HookEvent::Stop)]
#[case::a_limit(HookEvent::Timer(timer("spin")))]
fn a_press_that_waits_is_dropped_when_the_script_is_over(#[case] event: HookEvent) {
    let (mut world, mut instance, _) = met_by_a_screen(
        "fn on_join(first) { mouse.right.hold(); }\nfn on_timer(name) { loop {} }",
        300,
    );

    let ran = world.run(&mut instance, &event);
    world.now = time::add(start(), Duration::from_secs(60));
    let later = world.wake(&mut instance);

    assert_eq!(ran.actions, [Action::ReleaseAll]);
    assert_eq!(ran.next_wake, None);
    assert_eq!(instance.next_wake(), None);
    assert_eq!(later.outcome, Outcome::Over);
    assert_eq!(later.actions, []);
}

/// The bot can't act when the screen opens, or a guard holds the button
/// back: the press isn't made then, and isn't owed either.
#[rstest::rstest]
#[case::a_tool_nearly_used_up(
    |world: &mut World| world.bot.held = Some(pickaxe(1)),
    Refusal::ToolGuard
)]
#[case::a_dead_bot(|world: &mut World| world.presence = Presence::Dead, Refusal::Dead)]
#[case::a_bot_between_worlds(
    |world: &mut World| world.presence = Presence::NotInWorld,
    Refusal::NotInWorld
)]
fn a_press_refused_for_more_than_its_time_after_a_screen_stays_up(
    #[case] then: fn(&mut World),
    #[case] reason: Refusal,
) {
    let mut world = World::new();
    let mut instance = farm(1, "fn on_join(first) { mouse.left.hold(); }");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.now = time::add(world.now, Duration::from_millis(300));
    then(&mut world);

    let ran = a_screen_opens(&mut world, &mut instance);
    world.presence = Presence::InWorld;
    world.bot.held = Some(pickaxe(100));
    until(&mut world, &mut instance, 60_000);

    assert_eq!(ran.refused, [refused(reason)]);
    assert!(!instance.is_held(LEFT));
    assert_eq!(world.presses().len(), 1);
}

/// The leash and the guards judge a press again when it's made: refused by
/// them then, it stays up, noted once.
#[rstest::rstest]
#[case::a_tool_nearly_used_up(
    "mouse.left.hold();",
    LEFT,
    |world: &mut World| world.bot.held = Some(pickaxe(1)),
    Refusal::ToolGuard
)]
#[case::the_leashs_end(
    "keys.forward.hold();",
    Input::Key(Key::Forward),
    // Yaw 0 looks south: forward leads further from an anchor in the north.
    |world: &mut World| {
        world.leash = Some(Leash::new(LeashRadius::DEFAULT, at(0.5, 64.0, -99.5)));
    },
    Refusal::Leashed
)]
fn a_press_a_guard_or_the_leash_refuses_when_its_made_stays_up_and_is_noted(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] then: fn(&mut World),
    #[case] reason: Refusal,
) {
    let (mut world, mut instance, _) = farm_met_by_a_screen(holds, 200);
    then(&mut world);

    let wakes = until(&mut world, &mut instance, 60_000);
    world.leash = None;
    world.bot.held = None;
    until(&mut world, &mut instance, 120_000);

    let noted: Vec<Refused> = wakes.into_iter().flat_map(|ran| ran.refused).collect();
    assert_eq!(noted, [refused(reason)]);
    assert!(!instance.is_held(input));
    assert_eq!(world.presses().len(), 1);
}

/// A press refused once for `reason`.
const fn refused(reason: Refusal) -> Refused {
    Refused {
        asked: Asked::Press,
        reason,
        times: 1,
    }
}

#[test]
fn a_hold_until_used_is_pressed_again_as_one_and_an_ended_hold_for_isnt() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(
        1,
        "fn on_join(first) { mouse.right.hold_until_used(); keys.forward.hold_for(1000); }",
    );
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(auction(&mut gate));
    world.now = time::add(world.now, Duration::from_millis(990));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    let presses: Vec<&Action> = ran
        .actions
        .iter()
        .filter(|action| matches!(action, Action::Press { .. }))
        .collect();
    assert_eq!(
        presses,
        [&Action::Press {
            input: RIGHT,
            kind: PressKind::HoldUntilUsed
        }]
    );
}

#[test]
fn a_level_2_script_without_on_menu_open_is_treated_as_level_1s() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(2, FARM);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(auction(&mut gate));
    world.now = time::add(world.now, Duration::from_secs(20));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert!(matches!(
        ran.actions.first(),
        Some(Action::Menu(MenuCommand::Close(_)))
    ));
    assert!(instance.is_held(RIGHT));
}

#[test]
fn a_level_2_script_with_on_menu_open_hears_the_let_go_and_handles_the_screen() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(
        2,
        "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { log.info(`${mouse.right.held}`); }",
    );
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.screen = Some(auction(&mut gate));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(world.log, ["false"]);
    assert_eq!(menu_actions(&ran.actions), Vec::<&MenuCommand>::new());
    assert!(!instance.is_held(RIGHT));
}

#[test]
fn the_bots_own_inventory_is_never_closed_for_a_script_without_the_hook() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = farm(2, "fn on_join(first) { inventory.open(); }");
    world.run(&mut instance, &HookEvent::Join { first: true });
    let id: ScreenId = gate.opened(WindowId::INVENTORY);
    world.menu.screen = Some(Screen::new(
        id,
        StateId::new(0),
        ScreenKind::Inventory,
        "",
        Vec::new(),
        None,
    ));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(menu_actions(&ran.actions), Vec::<&MenuCommand>::new());
}

#[test]
fn the_menus_other_hooks_run_when_their_events_come() {
    let mut world = World::new();
    let mut instance = instance_2(
        "fn on_menu_update() { log.info(\"update\"); }\nfn on_menu_close() { log.info(\"close\"); }\nfn on_sign_open() { log.info(\"sign\"); }",
    );

    for event in [
        HookEvent::MenuUpdate,
        HookEvent::MenuClose,
        HookEvent::SignOpen,
    ] {
        world.run(&mut instance, &event);
    }

    assert_eq!(world.log, ["update", "close", "sign"]);
    assert_eq!(Hook::Click.parameters(), ["result"]);
}

#[test]
fn a_fate_that_never_came_before_a_disconnect_lets_the_next_click_go() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.screen = Some(auction(&mut gate));
    let mut instance = instance_2("fn on_menu_open() { menu.click(0); }");
    world.run(&mut instance, &HookEvent::MenuOpen);
    assert!(instance.awaits_fate());

    instance.disconnected();

    assert!(!instance.awaits_fate());
}

// --- A script's end leaves no screen open (Plan.md P16.17, the user's point 3) ---

/// A script that clicks in every screen that opens, and whose timer
/// `spin` never ends: the operations' limit stops it there.
const CLICKS_THEN_SPINS: &str = r#"fn on_menu_open() { menu.click(0); timer.after(300, "spin"); }
fn on_click(result) {}
fn on_timer(name) { loop {} }"#;

#[test]
fn a_script_that_hits_a_limit_with_a_click_pending_closes_its_screen_then_lets_go() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let mut instance = instance_2(CLICKS_THEN_SPINS);
    world.run(&mut instance, &HookEvent::MenuOpen);
    assert!(instance.awaits_fate());
    world.now = time::add(world.now, Duration::from_millis(300));

    let ran = world.wake(&mut instance);

    assert!(matches!(
        stopped_for(&ran.outcome),
        Some(ScriptErrorKind::Limit(_))
    ));
    assert_eq!(
        ran.actions,
        [
            Action::Menu(MenuCommand::Close(screen.id())),
            Action::ReleaseAll
        ]
    );
}

#[test]
fn a_script_that_fails_with_a_screen_open_closes_it_then_lets_go() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let mut instance = instance_2("fn on_menu_update() { let x = state.never_set; }");

    let ran = world.run(&mut instance, &HookEvent::MenuUpdate);

    assert!(stopped_for(&ran.outcome).is_some());
    assert_eq!(
        ran.actions,
        [
            Action::Menu(MenuCommand::Close(screen.id())),
            Action::ReleaseAll
        ]
    );
}

#[rstest::rstest]
#[case::without_on_stop("fn on_menu_open() { menu.click(0); }\nfn on_click(result) {}")]
#[case::with_on_stop(
    "fn on_menu_open() { menu.click(0); }\nfn on_click(result) {}\nfn on_stop() { log.info(\"bye\"); }"
)]
#[case::with_a_failing_on_stop(
    "fn on_menu_open() { menu.click(0); }\nfn on_click(result) {}\nfn on_stop() { let x = state.never_set; }"
)]
fn a_script_that_ends_mid_click_closes_its_screen_then_lets_go(#[case] source: &str) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let mut instance = instance_2(source);
    world.run(&mut instance, &HookEvent::MenuOpen);
    assert!(instance.awaits_fate());

    let ran = world.run(&mut instance, &HookEvent::Stop);

    assert_eq!(
        menu_actions(&ran.actions),
        [&MenuCommand::Close(screen.id())]
    );
    assert_eq!(ran.actions.last(), Some(&Action::ReleaseAll));
}

#[test]
fn an_on_stop_that_closes_the_screen_itself_closes_it_once() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let screen = auction(&mut gate);
    world.menu.screen = Some(screen.clone());
    let mut instance = instance_2("fn on_stop() { menu.close(); }");

    let ran = world.run(&mut instance, &HookEvent::Stop);

    assert_eq!(
        ran.actions,
        [
            Action::Menu(MenuCommand::Close(screen.id())),
            Action::ReleaseAll
        ]
    );
}

#[test]
fn the_bots_own_inventory_is_closed_too_at_a_scripts_end() {
    let mut world = World::new();
    let inventory = Screen::new(
        ClickGate::new().opened(WindowId::INVENTORY),
        StateId::new(0),
        ScreenKind::Inventory,
        "",
        Vec::new(),
        None,
    );
    world.menu.screen = Some(inventory.clone());
    let mut instance = instance_2("fn on_join(first) {}");

    let ran = world.run(&mut instance, &HookEvent::Stop);

    assert_eq!(
        ran.actions,
        [
            Action::Menu(MenuCommand::Close(inventory.id())),
            Action::ReleaseAll
        ]
    );
}

#[test]
fn a_script_that_ends_or_fails_without_a_screen_only_lets_go() {
    let mut world = World::new();
    let mut ending = instance_2("fn on_join(first) {}");
    let mut failing = instance_2("fn on_join(first) { let x = state.never_set; }");

    let ended = world.run(&mut ending, &HookEvent::Stop);
    let failed = world.run(&mut failing, &HookEvent::Join { first: true });

    assert_eq!(ended.actions, [Action::ReleaseAll]);
    assert!(stopped_for(&failed.outcome).is_some());
    assert_eq!(failed.actions, [Action::ReleaseAll]);
}

// --- Signs ---

fn price_sign() -> SignDraft {
    SignDraft {
        key: "price".to_owned(),
        lines: vec!["{price}".to_owned()],
        values: vec![ValueDraft {
            name: "price".to_owned(),
            kind: ValueKind::Integer {
                min: 1,
                max: 1_000_000,
            },
        }],
    }
}

#[test]
fn a_sign_is_answered_with_a_declared_sign_once_and_reads_where_it_is() {
    let mut world = World::new();
    let mut desk = SignDesk::new();
    let editor = desk.opened(BlockPosition { x: 3, y: 64, z: -2 }, SignSide::Front);
    world.menu.sign = Some(editor);
    let source = r#"fn on_sign_open() {
  log.info(`${sign.open} ${sign.x} ${sign.y} ${sign.z} ${sign.side}`);
  log.info(`${sign.write("price", #{ price: 250 }).ok} ${sign.cancel().reason}`);
}"#;
    let mut instance = level_2(source, Vec::new(), vec![price_sign()]);

    let ran = world.run(&mut instance, &HookEvent::SignOpen);

    assert_eq!(world.log, ["true 3 64 -2 front", "true sign_answered"]);
    let answers: Vec<&MenuCommand> = menu_actions(&ran.actions);
    let [
        MenuCommand::AnswerSign {
            editor: answered,
            answer: SignAnswer::Write(text),
        },
    ] = answers.as_slice()
    else {
        panic!("{answers:?}");
    };
    assert_eq!(*answered, editor);
    assert_eq!(text.lines(), ["250", "", "", ""]);
}

#[test]
fn a_sign_without_an_editor_with_a_bad_value_or_too_soon_is_refused() {
    let mut world = World::new();
    let mut desk = SignDesk::new();
    let source = r#"fn on_join(first) { log.info(sign.cancel().reason); }
fn on_sign_open() { log.info(`${sign.write("price", #{ price: 0 }).reason} ${sign.cancel().ok}`); }
fn on_timer(name) { log.info(sign.cancel().reason); }"#;
    let mut instance = level_2(source, Vec::new(), vec![price_sign()]);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.menu.sign = Some(desk.opened(BlockPosition { x: 0, y: 0, z: 0 }, SignSide::Back));
    world.run(&mut instance, &HookEvent::SignOpen);
    world.now = time::add(world.now, Duration::from_millis(10));
    world.run(
        &mut instance,
        &HookEvent::Timer(crate::support::timer("again")),
    );

    assert_eq!(world.log, ["no_sign", "bad_value true", "too_soon"]);
}

#[test]
fn a_sign_the_mode_doesnt_declare_stops_the_script() {
    let mut world = World::new();
    let mut instance =
        instance_2("fn on_sign_open() {\n  sign.write(\"price\", #{ price: 5 });\n}");

    let ran = world.run(&mut instance, &HookEvent::SignOpen);

    assert_eq!(
        stopped_for(&ran.outcome),
        Some(&ScriptErrorKind::Misuse(Misuse::UnknownSign))
    );
}

#[test]
fn the_screens_refusals_read_as_the_scripts_reasons() {
    for refusal in MenuRefusal::ALL {
        let outcome = ClickOutcome::refused(Some(1), refusal);
        assert_eq!(
            outcome.answer.map_err(Refusal::as_str),
            Err(refusal.as_str())
        );
    }
    let _ = logged(&[]);
}
