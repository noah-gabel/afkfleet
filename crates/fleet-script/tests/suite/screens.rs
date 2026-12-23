//! A server's screen and a script that has no `on_menu_open` (ADR-0052, G5;
//! ADR-0061): the engine closes the screen and presses again what the
//! session let go of, whenever and however the script hears of it.

use core::time::Duration;

use fleet_core::mc::MenuCommand;
use fleet_core::script::menu::{ClickGate, Screen, ScreenId, ScreenKind, StateId, WindowId};
use fleet_core::script::{ClickOutcome, HookEvent, Input, Key, MouseButton, ScriptDraft};
use fleet_core::time;
use fleet_script::{Action, Instance, Outcome, Presence, PressKind, Ran};

use crate::support::{World, draft, instance, logged, pickaxe, program_of, start, still, timer};

const RIGHT: Input = Input::Mouse(MouseButton::Right);
const LEFT: Input = Input::Mouse(MouseButton::Left);
const SNEAK: Input = Input::Key(Key::Sneak);
const FORWARD: Input = Input::Key(Key::Forward);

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

/// A server's screen whose window has number 0, which the bot's own inventory
/// has too: nothing below the engine refuses it.
fn window_0(gate: &mut ClickGate) -> Screen {
    screen(gate.opened(WindowId::INVENTORY), ScreenKind::Generic9x3)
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

const fn close(screen: &Screen) -> Action {
    Action::Menu(MenuCommand::Close(screen.id()))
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
    // Only a script opens it, and is told so when the session has.
    instance.inventory_opened();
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

/// How a server's screen comes after the script's own inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// It's open when its opening is heard.
    Open,
    /// It's gone by then.
    Gone,
    /// It's open when a hook is about to run.
    BeforeAHook,
}

/// The opening of the script's own inventory may never be heard: a server's
/// screen right behind it takes its place. What it let go of is known all the
/// same, so nothing is pressed after the server's.
#[rstest::rstest]
fn what_the_scripts_own_inventory_let_go_of_isnt_pressed_after_a_servers_screen(
    #[values(After::Open, After::Gone, After::BeforeAHook)] after: After,
    // Down for long, or just let go of by another screen and owed.
    #[values(20_000, 300)] at: u64,
) {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(30000, \"t\"); }\nfn on_timer(name) { }";
    let (mut world, mut instance) = joined(level_2(source), ms(at));
    let mut gate = ClickGate::new();
    world.opened(&mut instance, server_screen(&mut gate).id());
    let before = world.presses().len();
    gate.opened(WindowId::INVENTORY);
    let screen = server_screen(&mut gate);

    instance.inventory_opened();
    let at_once = instance.is_held(RIGHT);
    world.now = time::add(start(), ms(30_000));
    world.menu.screen = (after != After::Gone).then(|| screen.clone());
    let ran = if after == After::BeforeAHook {
        world.wake(&mut instance)
    } else {
        world.opened(&mut instance, screen.id())
    };
    world.menu.screen = None;
    until(&mut world, &mut instance, 60_000);

    assert!(!at_once);
    let closes = if after == After::Gone {
        vec![]
    } else {
        vec![close(&screen)]
    };
    assert_eq!(ran.actions, closes);
    assert!(!instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), before);
}

/// The opening of the script's own inventory heard late, like a server's: a
/// hook has closed it and pressed since, and what it pressed stays down.
#[test]
fn what_went_down_after_the_own_inventory_was_closed_stays_down() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { menu.close(); mouse.right.hold(); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let own = inventory(&mut ClickGate::new());
    instance.inventory_opened();
    world.menu.screen = Some(own.clone());
    let hook = world.wake(&mut instance);
    instance.went_down(RIGHT, own.id().opening());
    world.menu.screen = None;

    let ran = world.opened(&mut instance, own.id());

    assert_eq!(hook.actions, [close(&own), press(RIGHT, PressKind::Hold)]);
    assert_eq!(ran.actions, []);
    assert!(instance.is_held(RIGHT));
}

/// A script with `on_menu_open` hears of its own inventory's let-go when it
/// hears of its opening, as ever.
#[test]
fn a_script_with_on_menu_open_hears_its_own_inventorys_let_go_at_its_opening() {
    let source = "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let own = inventory(&mut ClickGate::new());

    instance.inventory_opened();
    let when_it_opened = instance.is_held(RIGHT);
    world.menu.screen = Some(own.clone());
    world.opened(&mut instance, own.id());

    assert!(when_it_opened);
    assert!(!instance.is_held(RIGHT));
}

/// It's a screen's kind that says whose it is, never its window's number: a
/// server's screen with the number of the bot's own inventory is closed and
/// got over like any other.
#[rstest::rstest]
#[case::open(true)]
#[case::gone_again(false)]
fn a_servers_screen_with_the_inventorys_number_is_a_servers_screen(#[case] open: bool) {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let screen = window_0(&mut ClickGate::new());
    world.menu.screen = open.then(|| screen.clone());

    let ran = world.opened(&mut instance, screen.id());

    let press = press(RIGHT, PressKind::Hold);
    let expected = if open {
        vec![close(&screen), press]
    } else {
        vec![press]
    };
    assert_eq!(ran.actions, expected);
    assert!(instance.is_held(RIGHT));
    assert_eq!(instance.closed_for_it(screen.id()), open);
}

/// Which closes were the engine's: those of a server's screen, for a script
/// that runs. A script closes its own inventory itself.
#[test]
fn a_close_of_the_scripts_own_isnt_the_engines() {
    let source =
        "fn on_join(first) { timer.after(1000, \"t\"); }\nfn on_timer(name) { menu.close(); }";
    let (mut world, mut instance) = joined(level_2(source), ms(1_000));
    let mut gate = ClickGate::new();
    let own = inventory(&mut gate);
    let servers = server_screen(&mut gate);
    let later = server_screen(&mut gate);
    world.menu.screen = Some(own.clone());
    let closes = world.wake(&mut instance).actions;
    let of_its_own = instance.closed_for_it(own.id());

    world.menu.screen = Some(servers.clone());
    world.opened(&mut instance, servers.id());
    let of_the_servers = [&own, &servers, &later].map(|screen| instance.closed_for_it(screen.id()));
    world.run(&mut instance, &HookEvent::Stop);

    assert_eq!(closes, [close(&own)]);
    assert!(!of_its_own);
    assert_eq!(of_the_servers, [false, true, false]);
    assert!(!instance.closed_for_it(servers.id()), "its script is over");
}

/// A session counts its screens from the start, so the script's own inventory
/// may have the very name of a server's screen of the session before.
#[test]
fn a_close_in_the_session_before_says_nothing_of_this_one() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let servers = window_0(&mut ClickGate::new());
    world.menu.screen = Some(servers.clone());
    world.opened(&mut instance, servers.id());
    world.menu.screen = None;
    let in_its_session = instance.closed_for_it(servers.id());

    instance.disconnected();
    world.run(&mut instance, &HookEvent::Join { first: false });

    assert!(in_its_session);
    let own = inventory(&mut ClickGate::new());
    assert_eq!(own.id(), servers.id());
    assert!(!instance.closed_for_it(own.id()));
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

// --- An opening lets go only of what was down when its screen opened ---

/// A screen opened and closed before the hook pressed, and its opening is
/// heard after. What the hook pressed went down behind that screen: it stays
/// down, nothing is pressed twice, and a `hold_for` ends when it was to end.
#[rstest::rstest]
#[case::a_key_for_200_ms("keys.forward.hold_for(200);", FORWARD, Some(200))]
#[case::the_button_for_300_ms("mouse.right.hold_for(300);", RIGHT, Some(300))]
#[case::the_button_until_a_release("mouse.right.hold();", RIGHT, None)]
#[case::the_button_until_used("mouse.right.hold_until_used();", RIGHT, None)]
fn what_went_down_after_a_screen_was_gone_stays_down_when_its_opening_is_heard(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] length: Option<u64>,
) {
    let (mut world, mut instance) = joined(farm(holds), ms(0));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(input, screen.id().opening());

    let ran = world.opened(&mut instance, screen.id());
    let at_the_opening = instance.is_held(input);
    until(&mut world, &mut instance, length.unwrap_or(60_000) - 1);
    let to_its_end = instance.is_held(input);
    until(&mut world, &mut instance, 60_000);

    assert_eq!(ran.actions, []);
    assert!(at_the_opening && to_its_end);
    assert_eq!(instance.is_held(input), length.is_none());
    assert_eq!(world.presses().len(), 1);
    assert_eq!(
        world.performed.contains(&Action::Release(input)),
        length.is_some()
    );
}

/// The key was down when the screen opened and the button went down after it:
/// the opening let go of the key alone.
#[test]
fn an_opening_lets_go_only_of_what_was_down_when_its_screen_opened() {
    let source = "fn on_join(first) { keys.sneak.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { mouse.right.hold(); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(SNEAK, 0);
    world.wake(&mut instance);
    instance.went_down(RIGHT, screen.id().opening());

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.actions, [press(SNEAK, PressKind::Hold)]);
    assert!(instance.is_held(SNEAK) && instance.is_held(RIGHT));
}

/// It's the press that counts, not the last `hold` that asked for the input:
/// one that finds it down presses nothing, so the screen after the press let
/// go of it all the same.
#[test]
fn a_hold_that_found_its_input_down_went_down_when_it_was_pressed() {
    let source = "fn on_join(first) { keys.sneak.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { keys.sneak.hold_for(60000); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(SNEAK, 0);
    world.wake(&mut instance);

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.actions, [press(SNEAK, PressKind::Hold)]);
}

/// Each press has its own place among the openings: the next screen lets go
/// of it, and so does the one after, which came after the press made again.
#[test]
fn the_screens_after_a_press_let_go_of_it_each_in_turn() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(0));
    let mut gate = ClickGate::new();
    let before = server_screen(&mut gate);
    instance.went_down(RIGHT, before.id().opening());
    world.opened(&mut instance, before.id());

    for presses in 2..5 {
        world.now = time::add(world.now, ms(20_000));
        let screen = server_screen(&mut gate);
        let ran = world.opened(&mut instance, screen.id());
        instance.went_down(RIGHT, screen.id().opening());

        assert_eq!(ran.actions, [press(RIGHT, PressKind::Hold)]);
        assert_eq!(world.presses().len(), presses);
    }
}

/// The news that a screen is gone may cross a press on its way. Then nobody
/// can say whether the press went down before the screen or after it, so what
/// isn't pressed again at once is released: the session holds nothing the
/// script believes is up.
#[rstest::rstest]
#[case::too_soon_to_press("mouse.right.hold();", RIGHT, 300, 2)]
#[case::a_hold_for_that_is_over("keys.forward.hold_for(200);", FORWARD, 160, 1)]
#[case::a_tool_nearly_used_up("mouse.left.hold();", LEFT, 20_000, 1)]
fn a_press_that_may_have_crossed_a_screen_is_released_unless_its_made_again(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] after: u64,
    #[case] presses: usize,
) {
    let (mut world, mut instance) = joined(farm(holds), ms(after));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(input, 0);
    world.bot.held = Some(pickaxe(1));

    let ran = world.opened(&mut instance, screen.id());
    let at_the_opening = instance.is_held(input);
    until(&mut world, &mut instance, 60_000);

    assert_eq!(ran.actions, [Action::Release(input)]);
    assert!(!at_the_opening);
    assert_eq!(world.presses().len(), presses);
    assert_eq!(instance.is_held(input), presses == 2);
}

/// Released once is released: a second screen that's gone too, while the press
/// is still owed, asks for nothing more.
#[test]
fn what_is_owed_isnt_released_a_second_time() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(300));
    let mut gate = ClickGate::new();
    instance.went_down(RIGHT, 0);

    let first = world.opened(&mut instance, server_screen(&mut gate).id());
    let second = world.opened(&mut instance, server_screen(&mut gate).id());
    until(&mut world, &mut instance, 60_000);

    assert_eq!(first.actions, [Action::Release(RIGHT)]);
    assert_eq!(second.actions, []);
    assert!(instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 2);
}

/// Every press has a moment of its own. One the session never took says
/// nothing of when it went down, whatever the press before it said.
#[test]
fn a_press_nobody_says_went_down_has_nothing_of_the_one_before_it() {
    let source = "fn on_join(first) { mouse.right.hold_for(1000); timer.after(20000, \"t\"); }\nfn on_timer(name) { mouse.right.hold(); }";
    let (mut world, mut instance) = joined(level_2(source), ms(0));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(RIGHT, screen.id().opening());
    until(&mut world, &mut instance, 40_000);

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.actions, [press(RIGHT, PressKind::Hold)]);
}

/// Between worlds the session takes no input, and what puts the bot into the
/// next one releases everything first: nothing is asked for.
#[test]
fn a_press_that_may_have_crossed_a_screen_isnt_released_between_worlds() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(RIGHT, 0);
    world.presence = Presence::NotInWorld;

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.actions, []);
    assert!(!instance.is_held(RIGHT));
}

/// A screen that's still open says it by itself: everything is up, whenever
/// it went down, and there's nothing to release.
#[test]
fn a_screen_that_is_still_open_let_go_of_everything_whatever_the_order() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(300));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(RIGHT, 0);
    world.menu.screen = Some(screen.clone());

    let ran = world.opened(&mut instance, screen.id());
    world.menu.screen = None;
    let at_the_opening = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 60_000);

    assert_eq!(ran.actions, [close(&screen)]);
    assert!(!at_the_opening);
    assert!(instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 2);
}

/// A session counts its openings from the start, so a press of the one before
/// says nothing about them.
#[rstest::rstest]
#[case::a_session_that_ended(true)]
#[case::one_whose_end_nobody_told(false)]
fn a_new_sessions_first_screen_lets_go_whatever_was_pressed_in_the_one_before(#[case] told: bool) {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    instance.went_down(RIGHT, 7);
    if told {
        instance.disconnected();
    }
    world.run(&mut instance, &HookEvent::Join { first: false });
    world.now = time::add(world.now, ms(20_000));

    let ran = world.opened(&mut instance, server_screen(&mut ClickGate::new()).id());

    assert_eq!(ran.actions, [press(RIGHT, PressKind::Hold)]);
}

/// A script with `on_menu_open` hears every opening as a let-go of
/// everything, as ever.
#[test]
fn a_script_with_on_menu_open_hears_a_let_go_whatever_went_down_when() {
    let source = "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { log.info(`${mouse.right.held}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    instance.went_down(RIGHT, screen.id().opening());

    let ran = world.opened(&mut instance, screen.id());

    assert_eq!(ran.actions, [log("false")]);
    assert!(!instance.is_held(RIGHT));
}

// --- A server's screen that's open when a hook is about to run (N1, N2) ---

/// Every event with a hook, at level 2, but `on_menu_open` and the hooks
/// that can't act: what `World::run` hands on, and the hook's signature.
fn events() -> Vec<(HookEvent, &'static str)> {
    vec![
        (HookEvent::Join { first: true }, "on_join(first)"),
        (HookEvent::WorldChange, "on_world_change()"),
        (HookEvent::Respawn, "on_respawn()"),
        (HookEvent::Timer(timer("t")), "on_timer(name)"),
        (HookEvent::MenuUpdate, "on_menu_update()"),
        (HookEvent::MenuClose, "on_menu_close()"),
        (HookEvent::SignOpen, "on_sign_open()"),
        (
            HookEvent::Click(ClickOutcome {
                slot: None,
                answer: Ok(()),
            }),
            "on_click(result)",
        ),
    ]
}

/// What's left of `actions` without the release that comes first at a join, a
/// respawn and a world change.
fn after_the_release(actions: &[Action]) -> &[Action] {
    actions
        .strip_prefix(&[Action::ReleaseAll])
        .unwrap_or(actions)
}

fn log(line: &str) -> Action {
    Action::Log(line.to_owned())
}

/// Whichever hook it is: the engine closes the screen first, in the same
/// turn, so the hook sees none and its hands are free.
#[test]
fn a_servers_screen_is_closed_before_any_hook_which_finds_its_hands_free() {
    for (event, signature) in events() {
        let source = format!(
            "fn {signature} {{ let held = mouse.right.hold(); log.info(`${{menu.open}} ${{held.ok}}`); }}"
        );
        let mut world = World::new();
        let mut instance = level_2(&source);
        let screen = server_screen(&mut ClickGate::new());
        world.menu.screen = Some(screen.clone());

        let ran = world.run(&mut instance, &event);

        assert_eq!(
            after_the_release(&ran.actions),
            [
                close(&screen),
                press(RIGHT, PressKind::Hold),
                log("false true")
            ],
            "{signature}"
        );
        assert_eq!(ran.refused, [], "{signature}");
    }
}

/// So is it at level 1, whose scripts know of no screen at all.
#[test]
fn a_servers_screen_is_closed_before_a_level_1_scripts_hook() {
    let mut world = World::new();
    let mut instance = instance("fn on_join(first) { mouse.right.hold(); }");
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(
        ran.actions,
        [
            Action::ReleaseAll,
            close(&screen),
            press(RIGHT, PressKind::Hold)
        ]
    );
}

/// A bot that died, or whose timer is due: the wake's hook, and a hook that
/// can't act, see no screen either.
#[test]
fn a_servers_screen_is_closed_before_a_timers_and_a_deaths_hook() {
    let source = "fn on_join(first) { timer.after(1000, \"t\"); }\nfn on_timer(name) { log.info(`${menu.open}`); }\nfn on_death() { log.info(`${menu.open}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(1_000));
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    world.menu.screen = Some(first.clone());

    let at_the_timer = world.wake(&mut instance);
    let second = server_screen(&mut gate);
    world.menu.screen = Some(second.clone());
    let at_the_death = world.run(&mut instance, &HookEvent::Death);

    assert_eq!(at_the_timer.actions, [close(&first), log("false")]);
    assert_eq!(
        at_the_death.actions,
        [Action::ReleaseAll, close(&second), log("false")]
    );
}

/// The session let go of everything when that screen opened, so what the
/// script held is pressed again before its hook reads it.
#[test]
fn what_was_held_is_pressed_again_before_the_hook_reads_it() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { log.info(`${mouse.right.held}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.wake(&mut instance);

    assert_eq!(
        ran.actions,
        [close(&screen), press(RIGHT, PressKind::Hold), log("true")]
    );
}

/// Too soon for the press, it's owed: the hook reads the button as up, and
/// it's made at the moment the limiter allows it.
#[test]
fn a_press_too_soon_before_a_hook_is_owed_and_made_when_its_time_comes() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(300, \"t\"); }\nfn on_timer(name) { log.info(`${mouse.right.held}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(300));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.wake(&mut instance);
    world.menu.screen = None;
    until(&mut world, &mut instance, 500);

    assert_eq!(ran.actions, [close(&screen), log("false")]);
    assert!(instance.is_held(RIGHT));
    assert_eq!(world.presses().len(), 2);
}

/// The hook may open the bot's own inventory right behind the close: that's
/// the one screen then, and its let-go is the script's own.
#[test]
fn a_hook_opens_the_inventory_itself_after_the_close() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { log.info(`${inventory.open().ok} ${keys.sneak.hold().reason}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let mut gate = ClickGate::new();
    let servers = server_screen(&mut gate);
    let own = inventory(&mut gate);
    world.menu.screen = Some(servers.clone());

    let ran = world.wake(&mut instance);
    world.menu.screen = None;
    world.opened(&mut instance, servers.id());
    let before_its_own = instance.is_held(RIGHT);
    world.menu.screen = Some(own.clone());
    let at_its_own = world.opened(&mut instance, own.id());

    assert_eq!(
        ran.actions,
        [
            close(&servers),
            press(RIGHT, PressKind::Hold),
            Action::Menu(MenuCommand::OpenInventory),
            log("true screen_open"),
        ]
    );
    assert!(before_its_own);
    assert_eq!(at_its_own.actions, []);
    assert!(!instance.is_held(RIGHT));
}

/// Two screens one after the other at a join, whether the second is open by
/// the time `on_join` runs or not: each is closed at most once, none stays
/// open, and the farm holds its button in the end.
#[rstest::rstest]
#[case::the_second_is_open_at_the_join(true)]
#[case::the_second_opens_after_it(false)]
fn two_screens_one_after_the_other_at_a_join_are_both_got_over(#[case] both: bool) {
    let mut world = World::new();
    let mut instance = farm("mouse.right.hold();");
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    let shown = if both { &second } else { &first };
    world.menu.screen = Some(shown.clone());
    let mut closes = closed(
        &world
            .run(&mut instance, &HookEvent::Join { first: true })
            .actions,
    );
    world.menu.screen = (!both).then(|| second.clone());

    for screen in [&first, &second] {
        let ran = world.opened(&mut instance, screen.id());
        closes.extend(closed(&ran.actions));
    }
    world.menu.screen = None;
    until(&mut world, &mut instance, 60_000);

    let expected: Vec<ScreenId> = if both {
        vec![second.id()]
    } else {
        vec![first.id(), second.id()]
    };
    assert_eq!(closes, expected);
    assert!(instance.is_held(RIGHT));
}

/// An event whose hook the script doesn't have closes the screen as well, so
/// no screen stays open because a script has nothing to do at a join.
#[test]
fn a_servers_screen_is_closed_at_an_event_without_a_hook_too() {
    let mut world = World::new();
    let mut instance = level_2("fn on_death() {}");
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.run(&mut instance, &HookEvent::Join { first: true });

    assert_eq!(ran.outcome, Outcome::NotDefined);
    assert_eq!(ran.actions, [Action::ReleaseAll, close(&screen)]);
}

/// A hook that fails after the engine's close leaves no screen open, and
/// it's closed once.
#[test]
fn a_hook_that_fails_after_the_close_leaves_the_screen_closed_once() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(20000, \"t\"); }\nfn on_timer(name) { let x = state.never_set; }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.wake(&mut instance);

    assert!(matches!(ran.outcome, Outcome::Stopped(_)));
    assert_eq!(ran.actions, [close(&screen), Action::ReleaseAll]);
    assert_eq!(instance.next_wake(), None);
}

/// A script's end closes it once and presses nothing, nor tries to.
#[test]
fn a_scripts_end_closes_the_screen_once_and_presses_nothing() {
    let source =
        "fn on_join(first) { mouse.right.hold(); }\nfn on_stop() { log.info(`${menu.open}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());

    let ran = world.run(&mut instance, &HookEvent::Stop);

    assert_eq!(
        ran.actions,
        [close(&screen), log("false"), Action::ReleaseAll]
    );
    assert_eq!(ran.refused, []);
}

/// The bot's own inventory is the script's: no hook closes it.
#[test]
fn the_bots_own_inventory_is_never_closed_before_a_hook() {
    let source = "fn on_join(first) { inventory.open(); timer.after(1000, \"t\"); }\nfn on_timer(name) { log.info(`${menu.open} ${mouse.right.hold().reason}`); }";
    let (mut world, mut instance) = joined(level_2(source), ms(1_000));
    world.menu.screen = Some(inventory(&mut ClickGate::new()));

    let ran = world.wake(&mut instance);

    assert_eq!(ran.actions, [log("true screen_open")]);
}

/// A script with `on_menu_open` finds the screen in every hook as it was:
/// it's the script's to handle.
#[test]
fn a_script_with_on_menu_open_finds_the_screen_open_in_every_hook() {
    for (event, signature) in events() {
        let source = format!(
            "fn on_menu_open() {{}}\nfn {signature} {{ log.info(`${{menu.open}} ${{mouse.right.hold().reason}}`); }}"
        );
        let mut world = World::new();
        let mut instance = level_2(&source);
        world.menu.screen = Some(server_screen(&mut ClickGate::new()));

        let ran = world.run(&mut instance, &event);

        assert_eq!(
            after_the_release(&ran.actions),
            [log("true screen_open")],
            "{signature}"
        );
    }
}

// --- A close the session couldn't take (N3) ---

/// The screen is still open then, whatever the engine asked for: its opening,
/// told again, is news again. What was pressed meanwhile went nowhere, and is
/// pressed again once the screen is gone.
#[test]
fn a_screen_the_session_couldnt_close_is_closed_when_its_opening_is_told_again() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let screen = server_screen(&mut ClickGate::new());
    world.menu.screen = Some(screen.clone());
    world.opened(&mut instance, screen.id());

    instance.not_closed(screen.id());
    world.now = time::add(world.now, ms(250));
    let again = world.opened(&mut instance, screen.id());
    world.menu.screen = None;
    let too_soon = instance.is_held(RIGHT);
    until(&mut world, &mut instance, 20_500);

    assert_eq!(again.actions, [close(&screen)]);
    assert!(!too_soon);
    assert!(instance.is_held(RIGHT));
}

/// It's that one screen's: one before it, which the script got over long ago,
/// is no news again.
#[test]
fn a_screen_that_couldnt_be_closed_makes_no_other_opening_news() {
    let (mut world, mut instance) = joined(farm("mouse.right.hold();"), ms(20_000));
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    world.menu.screen = Some(second.clone());
    world.opened(&mut instance, second.id());
    world.menu.screen = None;

    instance.not_closed(first.id());
    let the_second = world.opened(&mut instance, second.id());
    instance.not_closed(second.id());
    let the_first = world.opened(&mut instance, first.id());

    assert_eq!(the_second.actions, []);
    assert_eq!(the_first.actions, []);
    assert!(instance.is_held(RIGHT));
}
