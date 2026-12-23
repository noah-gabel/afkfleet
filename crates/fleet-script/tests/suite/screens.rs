//! A server's screen and a script that has no `on_menu_open` (ADR-0052, G5;
//! ADR-0061): the engine closes the screen and presses again what the
//! session let go of, whenever and however the script hears of it.

use core::time::Duration;

use fleet_core::mc::MenuCommand;
use fleet_core::script::menu::{ClickGate, Screen, ScreenId, ScreenKind, StateId, WindowId};
use fleet_core::script::{HookEvent, Input, Key, MouseButton, ScriptDraft};
use fleet_core::time;
use fleet_script::{Action, Instance, Outcome, PressKind, Ran};

use crate::support::{World, draft, logged, program_of, start, still};

const RIGHT: Input = Input::Mouse(MouseButton::Right);
const SNEAK: Input = Input::Key(Key::Sneak);

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// An instance of `source` at API level 2.
fn level_2(source: &str) -> Instance {
    let draft = ScriptDraft {
        api: 2,
        ..draft(source)
    };
    Instance::new(program_of(draft), 7, still())
}

/// A farm: `holds` in `on_join`, and nothing else.
fn farm(holds: &str) -> Instance {
    level_2(&format!("fn on_join(first) {{ {holds} }}"))
}

/// A chest-shaped screen the server opens in `gate`.
fn server_screen(gate: &mut ClickGate) -> Screen {
    screen(gate.opened(WindowId::new(1)), ScreenKind::Generic9x3)
}

/// The bot's own inventory, opened in `gate`.
fn inventory(gate: &mut ClickGate) -> Screen {
    screen(gate.opened(WindowId::INVENTORY), ScreenKind::Inventory)
}

fn screen(id: ScreenId, kind: ScreenKind) -> Screen {
    Screen::new(id, StateId::new(1), kind, "Rules", Vec::new(), None)
}

/// `instance` in a fresh world, joined, `after` its `on_join`.
fn joined(mut instance: Instance, after: Duration) -> (World, Instance) {
    let mut world = World::new();
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.now = time::add(world.now, after);
    (world, instance)
}

/// Lets time pass until `ms` milliseconds after the tests' start.
fn until(world: &mut World, instance: &mut Instance, ms: u64) {
    let end = time::add(start(), Duration::from_millis(ms));
    world.pass(instance, time::elapsed(world.now, end));
}

/// The screens `actions` close, in order.
fn closed(actions: &[Action]) -> Vec<ScreenId> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Menu(MenuCommand::Close(screen)) => Some(*screen),
            _ => None,
        })
        .collect()
}

const fn press(input: Input, kind: PressKind) -> Action {
    Action::Press { input, kind }
}

// --- An opening whose screen is gone again (N4) ---

/// The session let go of everything at the opening, though its screen is gone
/// when the script hears of it: what it held is pressed again, as it was held.
#[rstest::rstest]
#[case::a_button("mouse.right.hold();", RIGHT, PressKind::Hold)]
#[case::a_button_until_used("mouse.right.hold_until_used();", RIGHT, PressKind::HoldUntilUsed)]
#[case::a_key("keys.sneak.hold();", SNEAK, PressKind::Hold)]
#[case::a_hold_for_with_time_left("mouse.right.hold_for(60000);", RIGHT, PressKind::Hold)]
fn a_screen_that_is_gone_when_its_opening_is_heard_leaves_the_input_down(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] kind: PressKind,
) {
    let (mut world, mut instance) = joined(farm(holds), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.outcome, Outcome::NotDefined);
    assert_eq!(ran.actions, [press(input, kind)]);
    assert!(instance.is_held(input));
}

/// Pressed again too soon, it's owed as after any screen: made when the
/// limiter allows it.
#[test]
fn a_press_too_soon_after_a_screen_that_is_gone_is_made_when_its_time_comes() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(300));
    let screen = server_screen(&mut ClickGate::new());

    let ran = world.opened(&mut instance, screen.id());
    let at_the_opening = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 499);
    let a_millisecond_early = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 500);

    assert_eq!(ran.actions, []);
    assert!(!at_the_opening && !a_millisecond_early);
    assert!(instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 2);
}

/// A caller that names no screen, and shows none, says no less: a screen
/// opened, and it's gone.
#[test]
fn an_opening_told_without_its_screen_presses_again_too() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));

    let ran = world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(ran.actions, [press(RIGHT, PressKind::Hold)]);
    assert!(instance.is_held(RIGHT));
}

/// Two screens open one after the other. The first's opening is heard when
/// the second is open already: the engine closes that one and presses again.
/// The second's own opening, heard after, lets go of nothing: the button went
/// down after it.
#[test]
fn the_opening_of_a_screen_the_engine_closed_already_is_no_second_let_go() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    world.menu.screen = Some(second.clone());

    let at_the_first = world.opened(&mut instance, first.id());
    world.menu.screen = None;
    let at_the_second = world.opened(&mut instance, second.id());
    let held = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 60_000);

    assert_eq!(closed(&at_the_first.actions), [second.id()]);
    assert_eq!(at_the_second.actions, []);
    assert_eq!(at_the_second.outcome, Outcome::NotDefined);
    assert!(held);
    assert_eq!(world.presses().len(), 2, "the join's and one after it");
}

/// Nor is the opening of a screen before the one the engine closed.
#[test]
fn the_opening_of_a_screen_before_the_one_the_engine_closed_is_no_let_go_either() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    world.menu.screen = Some(second.clone());
    world.opened(&mut instance, second.id());
    world.menu.screen = None;

    let ran = world.opened(&mut instance, first.id());

    assert_eq!(ran.actions, []);
    assert!(instance.is_held(RIGHT));
}

/// A screen that opens after the one the engine closed is a new one.
#[test]
fn a_screen_after_the_one_the_engine_closed_lets_go_and_is_closed_too() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let mut gate = ClickGate::new();
    let mut closes = Vec::new();

    for _ in 0..3 {
        let screen = server_screen(&mut gate);
        world.menu.screen = Some(screen.clone());
        let ran = world.opened(&mut instance, screen.id());
        world.menu.screen = None;
        assert_eq!(closed(&ran.actions), [screen.id()]);
        closes.push(instance.is_held(RIGHT));
        world.now = time::add(world.now, ms(500));
    }

    assert_eq!(closes, [true, true, true]);
    assert_eq!(world.presses().len(), 4);
}

/// Openings are counted a session: the first screen of a new one has the
/// number of the first one before it, and is a new screen all the same.
#[rstest::rstest]
#[case::a_session_that_ended(true)]
#[case::one_whose_end_nobody_told(false)]
fn a_new_sessions_first_screen_is_a_new_screen(#[case] told: bool) {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());
    world.opened(&mut instance, screen.id());
    world.menu.screen = None;
    if told {
        instance.disconnected();
    }
    world.now = time::add(world.now, ms(20_000));
    world.run(&mut instance, &HookEvent::Join { first: false });
    world.now = time::add(world.now, ms(20_000));
    let again = server_screen(&mut ClickGate::new());
    assert_eq!(again.id(), screen.id());
    world.menu.screen = Some(again.clone());

    let ran = world.opened(&mut instance, again.id());

    assert_eq!(closed(&ran.actions), [again.id()]);
    assert!(instance.is_held(RIGHT));
}

/// The bot's own inventory is a let-go the script asked for: gone again or
/// open, nothing is pressed after it.
#[rstest::rstest]
#[case::open(true)]
#[case::gone_again(false)]
fn the_bots_own_inventory_presses_nothing_again(#[case] open: bool) {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let screen = inventory(&mut ClickGate::new());
    world.menu.screen = open.then(|| screen.clone());

    let ran = world.opened(&mut instance, screen.id());
    world.menu.screen = None;
    until(&mut world, &mut instance, 60_000);

    assert_eq!(ran.actions, []);
    assert_eq!(ran.refused, [], "no press is even tried");
    assert!(!instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 1);
    assert_eq!(instance.next_wake(), None);
}

/// A script with `on_menu_open` hears of every opening, whether its screen is
/// gone or older than one before, and nothing is closed or pressed for it.
#[test]
fn a_script_with_on_menu_open_hears_every_opening_and_is_pressed_nothing_again() {
    let source = "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { log.info(`${menu.open} ${mouse.right.held}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    world.menu.screen = Some(second.clone());

    let ran: Vec<Ran> = [second.id(), first.id()]
        .into_iter()
        .map(|id| {
            let ran = world.opened(&mut instance, id);
            world.menu.screen = None;
            ran
        })
        .collect();

    assert!(
        ran.iter()
            .all(|ran| matches!(ran.outcome, Outcome::Ran { .. }))
    );
    assert_eq!(
        ran.iter()
            .flat_map(|ran| logged(&ran.actions))
            .collect::<Vec<_>>(),
        ["true false", "false false"]
    );
    assert!(ran.iter().all(|ran| closed(&ran.actions).is_empty()));
    assert_eq!(world.presses().len(), 1);
    assert_eq!(instance.next_wake(), None);
}
