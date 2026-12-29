//! A server's screen and a script that has no `on_menu_open`, through the
//! real runner (ADR-0061): however the session and the runner lag, no
//! server's screen stays open, and what the script held is down in the end.
//!
//! The fake session keeps its screen whole here
//! ([`SessionController::open_screen`]): what it shows, reports and takes
//! agree, whoever closes the screen and whenever.

use core::time::Duration;

use fleet_core::bot::BotSpec;
use fleet_core::mc::{MenuCommand, MenuError, SessionError, SessionEvent};
use fleet_core::mode::{GameAction, ModeDefinition};
use fleet_core::script::menu::{ClickGate, Screen, ScreenId, ScreenKind, StateId, WindowId};
use fleet_core::script::{Input, Key, MouseButton, Refusal, ScriptDraft};
use fleet_runtime::ScriptLog;
use fleet_script::Asked;
use fleet_testkit::mc::{Performed, PressOutcome, SessionController};
use proptest::prelude::*;

use crate::harness::{BOT, Harness, Setup, emit, running, secs};
use crate::scripted::{actions, draft, lines, logged, ms, online, pass, scripted, seen};

/// A farm: it holds its button from `on_join`, and that's all it does.
const FARM: &str = "fn on_join(first) { mouse.right.hold(); }";

const RIGHT: Input = Input::Mouse(MouseButton::Right);
const FORWARD: Input = Input::Key(Key::Forward);

fn level_2(source: &str) -> ScriptDraft {
    ScriptDraft {
        api: 2,
        ..draft(source)
    }
}

/// A screen the server opens in `gate`.
fn server_screen(gate: &mut ClickGate) -> Screen {
    screen_in(1, gate)
}

/// A screen the server opens in `gate`, in the window of this number.
fn screen_in(window: i32, gate: &mut ClickGate) -> Screen {
    let id = gate.opened(WindowId::new(window));
    let kind = ScreenKind::Generic9x3;
    Screen::new(id, StateId::new(1), kind, "Rules", Vec::new(), None)
}

/// A bot online with `source`'s script, whose last press is long enough ago
/// for the next.
async fn farming(source: &str) -> (Harness, SessionController) {
    let (harness, controller) = online(level_2(source)).await;
    pass(secs(2)).await;
    (harness, controller)
}

/// The screens the bot closed, in order.
fn closed(controller: &SessionController) -> Vec<ScreenId> {
    controller
        .log()
        .into_iter()
        .filter_map(|performed| match performed {
            Performed::Menu(MenuCommand::Close(screen)) => Some(screen),
            _ => None,
        })
        .collect()
}

/// How often the bot pressed the right button.
fn presses(controller: &SessionController) -> usize {
    actions(controller)
        .into_iter()
        .filter(|action| *action == GameAction::Press(RIGHT))
        .count()
}

// --- The session is too busy to say what the bot sees (N3) ---

/// The opening is kept until the session answers: then the screen is closed
/// and the button goes down again.
#[rstest::rstest]
#[case::its_queue_is_full(SessionError::QueueFull)]
#[case::it_doesnt_answer(SessionError::TimedOut)]
#[tokio::test(start_paused = true)]
async fn an_opening_a_busy_session_couldnt_show_is_got_over_once_it_answers(
    #[case] busy: SessionError,
) {
    let (_harness, controller) = farming(FARM).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(busy);

    controller.open_screen(screen.clone());
    pass(secs(3)).await;
    controller.succeed_actions();
    pass(ms(250)).await;

    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), [RIGHT]);
}

/// It's asked again as a wake that was due is: once in 250 ms.
#[tokio::test(start_paused = true)]
async fn a_kept_opening_asks_a_busy_session_four_times_a_second_and_no_more() {
    let (_harness, controller) = farming(FARM).await;
    controller.fail_actions(SessionError::QueueFull);
    let before = controller.asked();

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(1_000)).await;

    assert_eq!(controller.asked() - before, 1 + 4);
}

/// The screen is gone by the time the session answers: the button is pressed
/// again all the same.
#[tokio::test(start_paused = true)]
async fn a_kept_opening_whose_screen_is_gone_by_then_presses_again() {
    let (_harness, controller) = farming(FARM).await;
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.close_screen();
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(secs(1)).await;

    assert_eq!(closed(&controller), []);
    assert_eq!(controller.held(), [RIGHT]);
}

/// Another screen opens while an opening waits: it takes its place, and each
/// is one let-go.
#[tokio::test(start_paused = true)]
async fn a_screen_that_opens_while_an_opening_is_kept_takes_its_place() {
    let (_harness, controller) = farming(FARM).await;
    let mut gate = ClickGate::new();
    let first = server_screen(&mut gate);
    let second = server_screen(&mut gate);
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(first);
    pass(ms(100)).await;
    controller.open_screen(second.clone());
    pass(ms(100)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [second.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2, "the join's and one after them");
}

/// A timer's hook runs before the kept opening is tried again: the engine
/// closed the screen before that hook, so the opening is no news any more.
#[tokio::test(start_paused = true)]
async fn a_hook_that_runs_before_a_kept_opening_is_tried_again_gets_over_the_screen() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"t\"); }\nfn on_timer(name) { log.info(`${menu.open} ${mouse.right.held}`); }";
    let (mut harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(screen.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(lines(&mut harness), ["false true"]);
    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2);
}

/// A bot that died or went to another world let go of everything anew, and
/// its hook holds what it wants there: an opening from before says nothing
/// about that.
#[rstest::rstest]
#[case::a_death(SessionEvent::Died, "on_respawn()")]
#[case::a_world_change(SessionEvent::WorldChanged, "on_world_change()")]
#[tokio::test(start_paused = true)]
async fn a_kept_opening_is_forgotten_when_the_bot_is_somewhere_new(
    #[case] event: SessionEvent,
    #[case] hook: &str,
) {
    let source = format!("{FARM}\nfn {hook} {{ mouse.right.hold(); }}");
    let (_harness, controller) = farming(&source).await;
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.close_screen();
    emit(&controller, event);
    // Long enough for the bot to be back, with the opening still kept.
    pass(secs(5)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2, "the join's and the hook's own");
}

/// Nor does an opening kept while the bot lay dead say anything about what
/// its `on_respawn` holds.
#[tokio::test(start_paused = true)]
async fn an_opening_kept_while_the_bot_is_dead_is_forgotten_at_its_respawn() {
    let source = format!("{FARM}\nfn on_respawn() {{ mouse.right.hold(); }}");
    let (_harness, controller) = farming(&source).await;
    controller.withhold_respawns();
    emit(&controller, SessionEvent::Died);
    pass(secs(5)).await;
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.close_screen();
    controller.confirm_respawns();
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2, "the join's and the hook's own");
}

/// A farm without a hook for it stays idle after a death or a world change,
/// as ever: nothing it held before is pressed there.
#[rstest::rstest]
#[case::a_death(SessionEvent::Died)]
#[case::a_world_change(SessionEvent::WorldChanged)]
#[tokio::test(start_paused = true)]
async fn nothing_is_pressed_again_where_the_bot_is_somewhere_new(#[case] event: SessionEvent) {
    let (_harness, controller) = farming(FARM).await;
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.close_screen();
    emit(&controller, event);
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(controller.held(), []);
    assert_eq!(presses(&controller), 1);
}

/// The mode changes while an opening is kept: the script's end closes the
/// screen, and nothing of the kept opening is left.
#[tokio::test(start_paused = true)]
async fn a_scripts_end_while_an_opening_is_kept_closes_the_screen_and_presses_nothing() {
    let (harness, controller) = farming(FARM).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(screen.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    harness
        .apply(BotSpec {
            mode: ModeDefinition::afk(),
            ..running(BOT, "AfkBot1")
        })
        .await;
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), []);
    assert_eq!(presses(&controller), 1);
}

/// A script that stopped for an error has nothing left to hear.
#[tokio::test(start_paused = true)]
async fn a_script_that_stops_while_an_opening_is_kept_asks_nothing_more() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"t\"); }\nfn on_timer(name) { let x = state.never_set; }";
    let (_harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(screen.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(ms(200)).await;
    let asked = controller.asked();
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.asked(), asked);
    assert_eq!(controller.held(), []);
}

/// The session shows the screen and then doesn't take its close: that's
/// tried again until it does. The button's press, which nothing below took
/// either, isn't lost with it, and the script's log says nothing of a close
/// the script never asked for.
#[rstest::rstest]
#[case::it_doesnt_answer(SessionError::TimedOut, false)]
#[case::its_queue_is_full(SessionError::QueueFull, false)]
#[case::it_takes_no_press_either(SessionError::QueueFull, true)]
#[tokio::test(start_paused = true)]
async fn a_close_the_session_didnt_take_is_tried_again(
    #[case] busy: SessionError,
    #[case] presses_too: bool,
) {
    let (mut harness, controller) = farming(FARM).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.refuse_menu(MenuError::Session(busy));
    if presses_too {
        controller.fail_performs(busy);
    }

    controller.open_screen(screen.clone());
    pass(secs(1)).await;
    let meanwhile = controller.screen();
    controller.accept_menu();
    controller.succeed_performs();
    pass(secs(1)).await;

    assert_eq!(meanwhile, Some(screen.id()));
    assert_eq!(controller.screen(), None);
    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(logged(&mut harness), Vec::<ScriptLog>::new());
}

/// The engine closed the screen before a hook while its opening was still
/// kept, so that opening is no news any more. A press the session doesn't take
/// after that close is up, and the script reads it so, as any press it fails.
#[tokio::test(start_paused = true)]
async fn a_press_the_session_fails_behind_a_taken_close_isnt_read_as_held() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"t\"); timer.after(9000, \"u\"); }\nfn on_timer(name) { log.info(`${mouse.right.held}`); }";
    let (mut harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(screen.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    controller.fail_performs(SessionError::QueueFull);
    pass(ms(100)).await;
    controller.succeed_performs();
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), []);
    assert_eq!(lines(&mut harness), ["true", "false"]);
}

/// A farm that opens its own inventory, closes it 100 ms later, and writes
/// much later whether it holds its button.
const OPENS_AND_CLOSES: &str = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"open\"); timer.after(2200, \"close\"); timer.after(9000, \"look\"); }\nfn on_timer(name) { if name == \"open\" { inventory.open(); } if name == \"close\" { menu.close(); } if name == \"look\" { log.info(`${mouse.right.held}`); } }";

/// The bot's own inventory is the script's to close, and its close drops no
/// opening that's kept: only the engine's close of a server's screen gets the
/// script over one. Here the session opened the inventory without answering in
/// time, so nothing but that opening tells the script that everything was let
/// go of. Heard with the inventory gone, it's as a server's: the button is
/// pressed again, where it would stay up with the script reading it as down.
#[tokio::test(start_paused = true)]
async fn a_kept_opening_of_the_own_inventory_is_heard_though_the_script_closed_it() {
    let (mut harness, controller) = farming(OPENS_AND_CLOSES).await;
    let own = own_inventory(&mut ClickGate::new());
    controller.refuse_menu(MenuError::Session(SessionError::TimedOut));
    pass(ms(110)).await;
    controller.accept_menu();
    controller.fail_actions(SessionError::QueueFull);

    // The session gets to it after all.
    controller.open_screen(own.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(ms(100)).await;
    let once_its_closed = (controller.screen(), controller.held());
    pass(secs(60)).await;

    assert_eq!(once_its_closed, (None, vec![]), "the opening is still kept");
    assert_eq!(closed(&controller), [own.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(controller.presses(), [(RIGHT, PressOutcome::WentDown); 2]);
    assert_eq!(lines(&mut harness), ["true"]);
}

/// The session said yes to the inventory, so what it let go of is known since:
/// its opening, kept and told again after the script closed it, presses
/// nothing.
#[tokio::test(start_paused = true)]
async fn a_kept_opening_of_an_own_inventory_the_session_answered_presses_nothing() {
    let (mut harness, controller) = farming(OPENS_AND_CLOSES).await;
    let own = own_inventory(&mut ClickGate::new());
    controller.inventory_opens(own.clone());
    controller.delay_observe(ms(50));

    pass(ms(155)).await;
    controller.fail_actions(SessionError::QueueFull);
    pass(ms(50)).await;
    controller.succeed_actions();
    controller.delay_observe(Duration::ZERO);
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [own.id()]);
    assert_eq!(lines(&mut harness), ["false"]);
    assert_eq!(presses(&controller), 1);
}

/// The bot's own inventory, as fleet-mc opens it in `gate`.
fn own_inventory(gate: &mut ClickGate) -> Screen {
    Screen::new(
        gate.opened(WindowId::INVENTORY),
        StateId::new(1),
        ScreenKind::Inventory,
        "",
        Vec::new(),
        None,
    )
}

/// A script opens its inventory, and a server's screen comes before the
/// script heard of that: the opening of its own is dropped, by the feed or
/// where it was kept for a session too busy. What the inventory let go of is
/// known all the same, so nothing is pressed after the server's screen.
#[rstest::rstest]
#[case::dropped_by_the_feed(false)]
#[case::dropped_while_it_was_kept(true)]
#[tokio::test(start_paused = true)]
async fn nothing_is_pressed_after_an_own_inventory_whose_opening_is_never_heard(
    #[case] kept: bool,
) {
    // The second timer is due with the first: its hook's snapshot is on its
    // way when the server's screen opens.
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"open\"); timer.after(2100, \"next\"); timer.after(9000, \"look\"); }\nfn on_timer(name) { if name == \"open\" { inventory.open(); } if name == \"look\" { log.info(`${mouse.right.held}`); } }";
    let (mut harness, controller) = farming(source).await;
    let mut gate = ClickGate::new();
    let own = own_inventory(&mut gate);
    let servers = server_screen(&mut gate);
    controller.inventory_opens(own.clone());
    controller.delay_observe(ms(50));

    pass(ms(155)).await;
    let opened = controller.screen();
    if kept {
        controller.fail_actions(SessionError::QueueFull);
        pass(ms(60)).await;
        controller.succeed_actions();
    }
    controller.open_screen(servers.clone());
    pass(ms(100)).await;
    controller.delay_observe(Duration::ZERO);
    pass(secs(60)).await;

    assert_eq!(opened, Some(own.id()));
    assert_eq!(closed(&controller), [servers.id()]);
    assert_eq!(controller.held(), []);
    assert_eq!(controller.presses(), [(RIGHT, PressOutcome::WentDown)]);
    assert_eq!(lines(&mut harness), ["false"]);
}

/// The opening of the script's own inventory is kept, and before it's told
/// again a hook closes the inventory and presses: that went down after it.
#[tokio::test(start_paused = true)]
async fn what_a_hook_presses_after_its_own_inventory_stays_down() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(2100, \"open\"); timer.after(2200, \"close\"); timer.after(9000, \"look\"); }\nfn on_timer(name) { if name == \"open\" { inventory.open(); } if name == \"close\" { menu.close(); mouse.right.hold(); } if name == \"look\" { log.info(`${mouse.right.held}`); } }";
    let (mut harness, controller) = farming(source).await;
    let own = own_inventory(&mut ClickGate::new());
    controller.inventory_opens(own.clone());
    controller.delay_observe(ms(50));

    pass(ms(155)).await;
    let opened = controller.screen();
    controller.fail_actions(SessionError::QueueFull);
    pass(ms(50)).await;
    controller.succeed_actions();
    controller.delay_observe(Duration::ZERO);
    pass(secs(60)).await;

    assert_eq!(opened, Some(own.id()));
    assert_eq!(closed(&controller), [own.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(controller.presses(), [(RIGHT, PressOutcome::WentDown); 2]);
    assert_eq!(lines(&mut harness), ["true"]);
}

/// A server's screen whose window has the number of the bot's own inventory
/// is a server's: its close is tried again when the session was too busy for
/// it, and what was held is down after it, whoever closed it.
#[rstest::rstest]
#[case::a_close_the_session_didnt_take(true)]
#[case::gone_before_it_was_heard(false)]
#[tokio::test(start_paused = true)]
async fn a_servers_screen_with_the_inventorys_number_is_got_over_too(#[case] stays: bool) {
    let (mut harness, controller) = farming(FARM).await;
    let screen = screen_in(WindowId::INVENTORY.get(), &mut ClickGate::new());
    controller.refuse_menu(MenuError::Session(SessionError::TimedOut));

    controller.open_screen(screen.clone());
    if !stays {
        controller.close_screen();
    }
    pass(ms(10)).await;
    controller.accept_menu();
    pass(secs(60)).await;

    assert_eq!(controller.screen(), None);
    let closes: &[ScreenId] = if stays { &[screen.id()] } else { &[] };
    assert_eq!(closed(&controller), closes);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(logged(&mut harness), []);
}

/// How a server makes the engine's close come too late.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TooLate {
    /// It closes the screen itself while the close is on its way.
    Closed,
    /// It opens another in its place.
    Replaced,
}

/// A server decides how often the engine's close comes too late, and the
/// script never asked for it: none of them is a line in the script's log. The
/// button is down again after the last.
#[rstest::rstest]
#[case::the_server_closes_the_screen_first(TooLate::Closed)]
#[case::the_server_opens_another_first(TooLate::Replaced)]
#[tokio::test(start_paused = true)]
async fn a_close_that_comes_too_late_again_and_again_writes_no_line(#[case] how: TooLate) {
    let (mut harness, controller) = farming(FARM).await;
    let mut gate = ClickGate::new();
    controller.delay_answer(ms(20));
    let tried = 5 * fleet_core::script::limits::LOG_LINES_PER_MINUTE;

    for _ in 0..tried {
        controller.open_screen(server_screen(&mut gate));
        pass(ms(10)).await;
        match how {
            TooLate::Closed => controller.close_screen(),
            TooLate::Replaced => controller.open_screen(server_screen(&mut gate)),
        }
        pass(ms(100)).await;
    }
    pass(secs(1)).await;

    let closes = u32::try_from(closed(&controller).len()).unwrap();
    assert_eq!(closes, if how == TooLate::Closed { 0 } else { tried });
    assert_eq!(logged(&mut harness).len(), 0);
    assert_eq!(
        (controller.screen(), controller.held()),
        (None, vec![RIGHT])
    );
}

/// The E key is a press as any other: what a hook asked for on the last server opens
/// nothing on the next one, where it would let go of everything and keep every key
/// up. The log says why.
#[tokio::test(start_paused = true)]
async fn an_inventory_asked_for_on_the_last_server_doesnt_open_on_the_next() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(3000, \"open\"); }\nfn on_timer(name) { inventory.open(); }";
    let (mut harness, controller) = farming(source).await;
    controller.inventory_opens(own_inventory(&mut ClickGate::new()));
    controller.delay_answer(ms(400));
    pass(ms(1_200)).await;

    controller.moves();
    pass(secs(1)).await;

    assert_eq!(
        (controller.screen(), controller.held()),
        (None, vec![RIGHT])
    );
    assert_eq!(
        logged(&mut harness),
        [ScriptLog::Menu {
            asked: Asked::Screen,
            slot: None,
            batch: false,
            reason: Refusal::NotInWorld,
            sent: false,
        }]
    );
}

/// The opening of the last server's screen is heard only once the bot is on the next
/// one: what the script held there isn't pressed again here, not for a moment,
/// whether a screen of this server's is open by then or not.
#[rstest::rstest]
#[tokio::test(start_paused = true)]
async fn what_was_held_on_the_last_server_isnt_pressed_again_on_the_next(
    #[values(false, true)] another: bool,
) {
    let (_harness, controller) = farming(FARM).await;
    let mut gate = ClickGate::new();
    let pressed = presses(&controller);

    controller.open_screen(server_screen(&mut gate));
    controller.close_screen();
    controller.moves();
    if another {
        controller.open_screen(server_screen(&mut gate));
    }
    emit(&controller, SessionEvent::WorldChanged);
    pass(secs(3)).await;

    assert_eq!(
        (presses(&controller), controller.held(), controller.screen()),
        (pressed, vec![], None)
    );
}

/// A move ends only what was held before it: what a hook that saw the next server
/// holds there is pressed again behind a screen, as anywhere.
#[tokio::test(start_paused = true)]
async fn what_is_held_on_the_next_server_is_pressed_again_there() {
    let source = "fn on_join(first) { }\nfn on_world_change() { mouse.right.hold(); }";
    let (_harness, controller) = farming(source).await;
    controller.moves();
    emit(&controller, SessionEvent::WorldChanged);
    pass(secs(1)).await;
    let pressed = presses(&controller);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(secs(1)).await;

    assert_eq!(
        (pressed, presses(&controller), controller.held()),
        (1, 2, vec![RIGHT])
    );
}

/// A close the script asked for itself is its own to hear of: refused, it's a
/// line in its log.
#[tokio::test(start_paused = true)]
async fn a_scripts_own_close_that_comes_too_late_is_in_its_log() {
    let source = "fn on_join(first) { timer.after(2100, \"open\"); timer.after(3000, \"close\"); }\nfn on_timer(name) { if name == \"open\" { inventory.open(); } else { menu.close(); } }";
    let (mut harness, controller) = farming(source).await;
    controller.inventory_opens(own_inventory(&mut ClickGate::new()));
    controller.delay_answer(ms(50));

    // The hook that closes it was shown it open.
    pass(ms(1_020)).await;
    controller.close_screen();
    pass(secs(1)).await;

    assert_eq!(closed(&controller), []);
    assert_eq!(
        logged(&mut harness),
        [ScriptLog::Menu {
            asked: Asked::Screen,
            slot: None,
            batch: false,
            reason: Refusal::NoMenu,
            sent: false,
        }]
    );
}

/// At the script's end nobody tries again, so the log says what the session
/// left undone, as for every script.
#[tokio::test(start_paused = true)]
async fn a_close_at_a_scripts_end_that_the_session_didnt_take_is_in_its_log() {
    let (mut harness, controller) = farming(FARM).await;
    controller.fail_actions(SessionError::QueueFull);
    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.succeed_actions();
    controller.refuse_menu(MenuError::Session(SessionError::TimedOut));

    harness
        .apply(BotSpec {
            mode: ModeDefinition::afk(),
            ..running(BOT, "AfkBot1")
        })
        .await;
    pass(secs(1)).await;

    assert_eq!(
        logged(&mut harness),
        [ScriptLog::Menu {
            asked: Asked::Screen,
            slot: None,
            batch: false,
            reason: Refusal::Unanswered,
            sent: true,
        }]
    );
}

/// A script with `on_menu_open` keeps what it had: a hook the session was
/// too busy for is skipped, and nothing is asked again.
#[tokio::test(start_paused = true)]
async fn a_script_with_on_menu_open_has_its_hook_skipped_by_a_busy_session() {
    let source =
        "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { log.info(\"open\"); }";
    let (mut harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.fail_actions(SessionError::QueueFull);
    let before = controller.asked();

    controller.open_screen(screen.clone());
    pass(ms(10)).await;
    controller.succeed_actions();
    pass(secs(60)).await;

    assert_eq!(controller.asked() - before, 1);
    assert_eq!(lines(&mut harness), [""; 0]);
    assert_eq!(closed(&controller), []);
    assert_eq!(controller.screen(), Some(screen.id()));
    assert_eq!(presses(&controller), 1);
}

// --- The screen opens and closes before the runner reads either (N5) ---

/// The runner reads nothing between them, and still hears of the let-go: the
/// button goes down again, once however many screens there were.
#[rstest::rstest]
#[case::one(1)]
#[case::a_hundred(100)]
#[tokio::test(start_paused = true)]
async fn screens_that_open_and_close_unread_are_one_let_go(#[case] screens: usize) {
    let (_harness, controller) = farming(FARM).await;
    let mut gate = ClickGate::new();

    for _ in 0..screens {
        controller.open_screen(server_screen(&mut gate));
        controller.close_screen();
    }
    pass(ms(1)).await;

    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2);
    assert_eq!(closed(&controller), []);
}

/// Too soon after the last press, it's owed as after any screen.
#[tokio::test(start_paused = true)]
async fn an_unread_let_go_too_soon_after_a_press_is_made_good_when_its_time_comes() {
    let (_harness, controller) = online(level_2(FARM)).await;
    pass(ms(299)).await;

    controller.open_screen(server_screen(&mut ClickGate::new()));
    controller.close_screen();
    pass(ms(199)).await;
    let a_millisecond_early = controller.held();
    pass(ms(1)).await;

    assert_eq!(a_millisecond_early, []);
    assert_eq!(controller.held(), [RIGHT]);
}

/// The runner is asking for a timer's hook when the screen opens, so the
/// engine closes it before that hook. Its opening and that close are read
/// after, both at once: they're no second let-go.
#[tokio::test(start_paused = true)]
async fn an_unread_screen_the_engine_closed_itself_is_no_second_let_go() {
    let source = "fn on_join(first) { mouse.right.hold(); timer.after(3000, \"t\"); }\nfn on_timer(name) { log.info(`${menu.open} ${mouse.right.held}`); }";
    let (mut harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.delay_observe(ms(50));
    pass(ms(1_010)).await;

    controller.open_screen(screen.clone());
    pass(secs(60)).await;

    assert_eq!(lines(&mut harness), ["false true"]);
    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2);
}

/// The session is too busy to show the bot when the runner hears of it: it's
/// told again, as an opening is.
#[tokio::test(start_paused = true)]
async fn an_unread_let_go_is_told_again_when_the_session_was_too_busy() {
    let (_harness, controller) = farming(FARM).await;
    controller.fail_actions(SessionError::QueueFull);

    controller.open_screen(server_screen(&mut ClickGate::new()));
    controller.close_screen();
    pass(secs(2)).await;
    controller.succeed_actions();
    pass(ms(250)).await;

    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(presses(&controller), 2);
}

/// A script with `on_menu_open` hears nothing of a screen it never saw, as
/// before: nothing is asked, no hook runs, and nothing is pressed for it.
#[tokio::test(start_paused = true)]
async fn a_script_with_on_menu_open_never_hears_of_a_screen_that_was_gone_unread() {
    let source = "fn on_join(first) { mouse.right.hold(); }\nfn on_menu_open() { log.info(\"open\"); }\nfn on_menu_close() { log.info(\"close\"); }";
    let (mut harness, controller) = farming(source).await;
    let before = controller.asked();

    controller.open_screen(server_screen(&mut ClickGate::new()));
    controller.close_screen();
    pass(secs(60)).await;

    assert_eq!(controller.asked(), before);
    assert_eq!(lines(&mut harness), [""; 0]);
    assert_eq!(presses(&controller), 1);
}

// --- A hook presses after a screen whose opening is heard later ---

/// How a hook comes to press after a server's screen has opened and closed,
/// with its opening not heard yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// While the runner waited for the bot's placement at the join.
    AtTheJoin,
    /// The same at a respawn.
    AtARespawn,
    /// The same in another world.
    InAnotherWorld,
    /// While the hook's snapshot was on its way.
    BehindTheSnapshot,
    /// The session was too busy when the opening was read. The server closed
    /// the screen, and the hook runs before the opening is told again.
    WhileItsKept,
}

/// The script's hook that presses in this `way`.
const fn hook(way: Way) -> &'static str {
    match way {
        Way::AtTheJoin => "on_join(first)",
        Way::AtARespawn => "on_respawn()",
        Way::InAnotherWorld => "on_world_change()",
        Way::BehindTheSnapshot | Way::WhileItsKept => "on_timer(name)",
    }
}

/// A bot whose hook has just run `presses` in this `way`: the time is the
/// press's.
async fn pressed_after_a_screen(way: Way, presses: &str) -> (Harness, SessionController) {
    let source = match way {
        // Its own timer writes later whether it holds the input.
        Way::AtTheJoin | Way::AtARespawn | Way::InAnotherWorld => format!(
            "fn {} {{ {presses} }}\nfn on_timer(name) {{ look(name); }}",
            hook(way)
        ),
        Way::BehindTheSnapshot | Way::WhileItsKept => format!(
            "fn on_join(first) {{ timer.after(2100, \"press\"); }}\nfn {} {{ if name == \"press\" {{ {presses} }} else {{ look(name); }} }}",
            hook(way)
        ),
    };
    let source = format!(
        "{source}\nfn look(name) {{ log.info(`${{name}} ${{keys.forward.held || mouse.right.held}}`); }}"
    );
    let screen = server_screen(&mut ClickGate::new());
    let opens_and_closes = async |controller: &SessionController| {
        pass(ms(10)).await;
        controller.open_screen(screen.clone());
        pass(ms(10)).await;
        controller.close_screen();
        pass(ms(30)).await;
    };
    let (harness, controller) = if way == Way::AtTheJoin {
        starting(&source).await
    } else {
        farming(&source).await
    };
    match way {
        Way::AtTheJoin | Way::InAnotherWorld => {
            controller.delay_observe(ms(50));
            emit(
                &controller,
                if way == Way::AtTheJoin {
                    SessionEvent::Joined
                } else {
                    SessionEvent::WorldChanged
                },
            );
            opens_and_closes(&controller).await;
        }
        Way::AtARespawn => {
            controller.withhold_respawns();
            emit(&controller, SessionEvent::Died);
            pass(secs(5)).await;
            controller.delay_observe(ms(50));
            controller.confirm_respawns();
            opens_and_closes(&controller).await;
        }
        Way::BehindTheSnapshot => {
            controller.delay_answer(ms(50));
            // The timer is due 100 ms from now, less the join's own.
            pass(ms(99)).await;
            opens_and_closes(&controller).await;
        }
        Way::WhileItsKept => {
            controller.fail_actions(SessionError::QueueFull);
            pass(ms(49)).await;
            controller.open_screen(screen);
            pass(ms(10)).await;
            controller.close_screen();
            controller.succeed_actions();
            pass(ms(40)).await;
        }
    }
    controller.delay_observe(Duration::ZERO);
    controller.delay_answer(Duration::ZERO);
    (harness, controller)
}

/// Whatever the way: the opening heard after it lets go of nothing that went
/// down after its screen. The input is down in the session from the press to
/// its end and no longer, `held` says the same, and it's pressed once.
#[rstest::rstest]
#[tokio::test(start_paused = true)]
async fn what_a_hook_presses_after_a_screen_is_no_let_go_of_that_screens(
    #[values(
        Way::AtTheJoin,
        Way::AtARespawn,
        Way::InAnotherWorld,
        Way::BehindTheSnapshot,
        Way::WhileItsKept
    )]
    way: Way,
    #[values(
        ("keys.forward.hold_for(200);", FORWARD, Some(200)),
        ("mouse.right.hold_for(300);", RIGHT, Some(300)),
        ("mouse.right.hold();", RIGHT, None)
    )]
    hold: (&str, Input, Option<u64>),
) {
    let (press, input, length) = hold;
    let presses = format!("{press} timer.after(250, \"soon\"); timer.after(10000, \"late\");");
    let (mut harness, controller) = pressed_after_a_screen(way, &presses).await;
    let mut down = vec![controller.held() == [input]];

    let end = length.unwrap_or(5_000);
    pass(ms(end / 2)).await;
    down.push(controller.held() == [input]);
    pass(ms(end - end / 2 - 1)).await;
    down.push(controller.held() == [input]);
    pass(ms(1)).await;
    let at_its_end = controller.held();
    pass(secs(60)).await;

    assert_eq!(down, [true; 3], "it's down to its end");
    let at_the_end: &[Input] = if length.is_some() { &[] } else { &[input] };
    assert_eq!(at_its_end, at_the_end);
    assert_eq!(controller.held(), at_the_end);
    assert_eq!(controller.presses(), [(input, PressOutcome::WentDown)]);
    assert_eq!(
        lines(&mut harness),
        [
            format!("soon {}", end > 250),
            format!("late {}", length.is_none())
        ]
    );
}

/// The screen is still open when the press goes out: nothing went down, so
/// the opening heard after it presses again.
#[tokio::test(start_paused = true)]
async fn a_press_that_went_out_behind_an_open_screen_is_made_again() {
    let source = "fn on_join(first) { timer.after(2100, \"t\"); }\nfn on_timer(name) { mouse.right.hold(); }";
    let (_harness, controller) = farming(source).await;
    let screen = server_screen(&mut ClickGate::new());
    controller.delay_answer(ms(50));
    pass(ms(109)).await;

    controller.open_screen(screen.clone());
    pass(secs(60)).await;

    assert_eq!(closed(&controller), [screen.id()]);
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(
        controller.presses(),
        [
            (RIGHT, PressOutcome::BehindAScreen),
            (RIGHT, PressOutcome::WentDown)
        ]
    );
}

// --- A press and the news of a screen that's gone pass each other ---

/// A bot whose hook has just sent the presses of `holds` and waits for the
/// session's answer to the first; its log says later whether it holds any.
async fn pressing(
    holds: &str,
    delays: impl FnOnce(&SessionController),
) -> (Harness, SessionController) {
    let source = format!(
        "fn on_join(first) {{ timer.after(2100, \"press\"); timer.after(9000, \"look\"); }}\nfn on_timer(name) {{ if name == \"press\" {{ {holds} }} else {{ log.info(`${{keys.forward.held || mouse.right.held}}`); }} }}"
    );
    let (harness, controller) = farming(&source).await;
    delays(&controller);
    // The timer is due 100 ms from now, less the join's own.
    pass(ms(99 + 10)).await;
    (harness, controller)
}

/// The button is down when the screen opens, and the news that the screen is
/// gone is there before the session's answer to the press. A press's place
/// among the openings is the one it was sent with, never the one its answer
/// finds: this one was let go of, so it's made again.
#[tokio::test(start_paused = true)]
async fn a_screen_between_a_press_and_its_answer_let_go_of_that_press() {
    let (mut harness, controller) = pressing("mouse.right.hold();", |controller| {
        controller.delay_performed(ms(50));
    })
    .await;
    let when_it_opens = controller.held();

    controller.open_screen(server_screen(&mut ClickGate::new()));
    controller.close_screen();
    pass(ms(10)).await;
    let before_the_answer = controller.held();
    controller.delay_performed(Duration::ZERO);
    pass(secs(60)).await;

    assert_eq!((when_it_opens, before_the_answer), (vec![RIGHT], vec![]));
    assert_eq!(controller.held(), [RIGHT]);
    assert_eq!(controller.presses(), [(RIGHT, PressOutcome::WentDown); 2]);
    assert_eq!(lines(&mut harness), ["true"]);
}

/// The crossing case: the press is on its way while the screen opens and
/// closes, so it goes down after it, though it was sent before anybody knew.
/// Nobody can tell that from the case above. So it's made again, once more
/// than needed, or, where it can't be, released as soon as the opening is
/// heard: nothing stays down that the script reads as up.
#[rstest::rstest]
#[case::made_again_at_once("mouse.right.hold();", RIGHT, 600, true, true, &[PressOutcome::WentDown, PressOutcome::WasDown])]
#[case::too_soon_to_press("mouse.right.hold();", RIGHT, 20, false, true, &[PressOutcome::WentDown; 2])]
#[case::a_hold_for_that_is_nearly_over("keys.forward.hold_for(60);", FORWARD, 20, false, false, &[PressOutcome::WentDown])]
#[tokio::test(start_paused = true)]
async fn a_press_that_crosses_a_screen_is_made_again_or_released(
    #[case] holds: &str,
    #[case] input: Input,
    #[case] on_its_way: u64,
    #[case] at_once: bool,
    #[case] in_the_end: bool,
    #[case] outcomes: &[PressOutcome],
) {
    let (mut harness, controller) = pressing(holds, |controller| {
        controller.delay_perform(ms(on_its_way));
    })
    .await;
    let when_it_opens = controller.presses();

    controller.open_screen(server_screen(&mut ClickGate::new()));
    controller.close_screen();
    pass(ms(5)).await;
    controller.delay_perform(Duration::ZERO);
    pass(ms(on_its_way - 10 - 5 + 1)).await;
    let once_its_heard = controller.held();
    pass(secs(60)).await;

    let down = |is_down: bool| if is_down { vec![input] } else { vec![] };
    assert_eq!(when_it_opens, [], "it's still on its way");
    assert_eq!(once_its_heard, down(at_once));
    assert_eq!(controller.held(), down(in_the_end));
    let presses: Vec<_> = outcomes.iter().map(|outcome| (input, *outcome)).collect();
    assert_eq!(controller.presses(), presses);
    assert_eq!(lines(&mut harness), [in_the_end.to_string()]);
}

// --- A script with `on_menu_open`, where no other test above has it (N1, N2, N4) ---

/// What it writes: whether a screen is open in each hook.
const HANDLES: &str = "fn on_join(first) { log.info(`join ${menu.open}`); }\nfn on_menu_open() { log.info(`open ${menu.open}`); }";

/// A bot with `source`'s script whose session has started and not joined yet.
async fn starting(source: &str) -> (Harness, SessionController) {
    let harness = Setup::new().start().await;
    harness.apply(scripted(level_2(source))).await;
    let controller = harness.session(0).await;
    controller.show(seen());
    (harness, controller)
}

/// It finds the screen open in `on_join`, and hears of it after.
#[tokio::test(start_paused = true)]
async fn a_script_with_on_menu_open_met_by_an_open_screen_at_its_join_handles_it() {
    let (mut harness, controller) = starting(HANDLES).await;
    controller.delay_observe(ms(50));
    emit(&controller, SessionEvent::Joined);
    pass(ms(10)).await;

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(secs(60)).await;

    assert_eq!(lines(&mut harness), ["join true", "open true"]);
    assert_eq!(closed(&controller), []);
}

/// An opening right behind the join is from before the script started
/// reading: it finds the screen open in `on_join`, and that's how it knows.
#[tokio::test(start_paused = true)]
async fn a_script_with_on_menu_open_finds_a_screen_from_right_behind_the_join_in_on_join() {
    let (mut harness, controller) = starting(HANDLES).await;

    emit(&controller, SessionEvent::Joined);
    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(secs(60)).await;

    assert_eq!(lines(&mut harness), ["join true"]);
    assert_eq!(closed(&controller), []);
}

/// Its `on_menu_open` runs for a screen that's gone again, and nothing is
/// pressed for it.
#[tokio::test(start_paused = true)]
async fn a_script_with_on_menu_open_hears_of_a_screen_that_is_gone_when_the_runner_looks() {
    let source = format!("{FARM}\nfn on_menu_open() {{ log.info(`open ${{menu.open}}`); }}");
    let (mut harness, controller) = farming(&source).await;
    controller.delay_observe(ms(20));

    controller.open_screen(server_screen(&mut ClickGate::new()));
    pass(ms(10)).await;
    controller.close_screen();
    pass(secs(60)).await;

    assert_eq!(lines(&mut harness), ["open false"]);
    assert_eq!(controller.held(), []);
    assert_eq!(presses(&controller), 1);
}

// --- Whatever order, and however late ---

/// Something that happens in a session, some time after the last thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The bot joins; only the first counts.
    Join,
    /// The server opens a screen, or another in its place.
    Open,
    /// The server closes the screen, if one is open.
    Close,
    /// The session takes this long to say what the bot sees, from now on.
    Slow(Duration),
    /// The session is too busy for anything, or isn't any more.
    Busy(bool),
    /// The session takes no close, or takes them again.
    Stuck(bool),
    /// Nothing: time passes.
    Wait,
}

/// Takes `steps`, each after its pause, on a farm of `source`; then the
/// session answers again and a minute passes. Returns the session, and how
/// many screens opened.
async fn live(source: &str, steps: &[(Duration, Step)]) -> (Harness, SessionController, usize) {
    let (harness, controller) = starting(source).await;
    let mut gate = ClickGate::new();
    let mut joined = false;
    let mut opened = 0;
    for (pause, step) in steps {
        if !pause.is_zero() {
            pass(*pause).await;
        }
        match *step {
            Step::Join => {
                if !joined {
                    emit(&controller, SessionEvent::Joined);
                }
                joined = true;
            }
            Step::Open => {
                // Every other one has the number of the bot's own inventory.
                let window = i32::try_from(opened % 2).unwrap();
                controller.open_screen(screen_in(window, &mut gate));
                opened += 1;
            }
            Step::Close => controller.close_screen(),
            Step::Slow(delay) => controller.delay_observe(delay),
            Step::Busy(true) => controller.fail_actions(SessionError::QueueFull),
            Step::Busy(false) => controller.succeed_actions(),
            Step::Stuck(true) => {
                controller.refuse_menu(MenuError::Session(SessionError::TimedOut));
            }
            Step::Stuck(false) => controller.accept_menu(),
            Step::Wait => {}
        }
    }
    if !joined {
        emit(&controller, SessionEvent::Joined);
    }
    controller.succeed_actions();
    controller.accept_menu();
    pass(secs(60)).await;
    (harness, controller, opened)
}

/// A join, an opening and a close in every order they can come in, any time
/// apart, read at once or late. The button is pressed once at the join, and
/// once more only if the screen opened after that: never while it's down, and
/// never behind the screen. A `hold_for` is over in the end, in the session
/// too.
#[rstest::rstest]
#[case::until_a_release("mouse.right.hold();", true)]
#[case::for_300_ms("mouse.right.hold_for(300);", false)]
#[tokio::test(start_paused = true)]
async fn a_farm_holds_its_button_whatever_order_a_join_an_opening_and_a_close_come_in(
    #[case] holds: &str,
    #[case] stays: bool,
) {
    let source = format!("fn on_join(first) {{ {holds} }}");
    let orders: [&[Step]; 5] = [
        &[Step::Join, Step::Open],
        &[Step::Open, Step::Join],
        &[Step::Join, Step::Open, Step::Close],
        &[Step::Open, Step::Join, Step::Close],
        &[Step::Open, Step::Close, Step::Join],
    ];
    let pauses = [0, 1, 20, 300, 2_000];
    let delays = [0, 20, 400];
    for order in orders {
        for second in pauses {
            for third in pauses {
                for delay in delays {
                    let mut steps = vec![(Duration::ZERO, Step::Slow(ms(delay)))];
                    steps.extend(
                        [0, second, third]
                            .into_iter()
                            .map(ms)
                            .zip(order.iter().copied()),
                    );

                    let (_harness, controller, _) = live(&source, &steps).await;

                    assert_eq!(controller.screen(), None, "{steps:?}");
                    let down: &[Input] = if stays { &[RIGHT] } else { &[] };
                    assert_eq!(controller.held(), down, "{steps:?}");
                    let presses = controller.presses();
                    assert!(
                        presses
                            .iter()
                            .all(|press| *press == (RIGHT, PressOutcome::WentDown)),
                        "{presses:?} for {steps:?}"
                    );
                    let at = |step| {
                        let place = order.iter().position(|found| *found == step).unwrap();
                        [0, second, second + third][place]
                    };
                    // The hook runs once the session has said what the bot
                    // sees. At one moment with the opening, either is first.
                    let (hook, opening) = (at(Step::Join) + delay, at(Step::Open));
                    if stays && (hook != opening || delay == 0) {
                        let expected = if opening > hook { 2 } else { 1 };
                        assert_eq!(presses.len(), expected, "{steps:?}");
                    }
                }
            }
        }
    }
}

/// A step of a session's life and the pause before it.
///
/// Everything the runner does falls on a multiple of 10 ms here, and the
/// session starts and stops answering 5 ms beside one. So it never stops
/// between showing the bot's screen and taking the press that follows: a
/// press the session itself doesn't take isn't owed (ADR-0052, G5), and is no
/// matter of when a screen's opening is read.
fn step() -> impl Strategy<Value = Vec<(Duration, Step)>> {
    let pause = prop_oneof![
        3 => Just(0_u64),
        3 => (0_u64..10).prop_map(|tens| tens * 10),
        2 => (0_u64..200).prop_map(|tens| tens * 10),
    ];
    let at_a_ten = prop_oneof![
        2 => Just(Step::Join),
        6 => Just(Step::Open),
        5 => Just(Step::Close),
        1 => (0_u64..60).prop_map(|tens| Step::Slow(ms(tens * 10))),
    ];
    let beside = prop_oneof![
        any::<bool>().prop_map(Step::Busy),
        any::<bool>().prop_map(Step::Stuck),
    ];
    prop_oneof![
        5 => (pause, at_a_ten).prop_map(|(pause, step)| vec![(ms(pause), step)]),
        1 => ((0_u64..60), beside).prop_map(|(tens, step)| vec![
            (ms(tens * 10 + 5), step),
            // Back on a multiple of 10.
            (ms(5), Step::Wait),
        ]),
    ]
}

/// How the farm of a random session holds its button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// Until it's released.
    Open,
    /// Until the item is used up once.
    UntilUsed,
    /// For this many milliseconds.
    For(u64),
}

fn hold() -> impl Strategy<Value = Hold> {
    prop_oneof![
        3 => Just(Hold::Open),
        2 => Just(Hold::UntilUsed),
        // Over before its press is allowed again, and long after.
        4 => (5_u64..60).prop_map(|tens| Hold::For(tens * 10)),
        2 => (6_u64..60).prop_map(|hundreds| Hold::For(hundreds * 100)),
        // Not over in the whole session.
        1 => Just(Hold::For(600_000)),
    ]
}

/// What timers the farm has beside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Timers {
    /// None: nothing runs after `on_join` but what the engine does.
    None,
    /// One every second, whose hook does nothing.
    Tick,
    /// One every 30 s, whose hook writes whether the button is held.
    Look,
    /// One every so many milliseconds, whose hook holds the button as
    /// `on_join` did, [`AGAIN`] times.
    Again(u64),
}

/// How often a farm holds its button again in a timer's hook.
const AGAIN: usize = 8;

fn timers() -> impl Strategy<Value = Timers> {
    prop_oneof![
        2 => Just(Timers::None),
        2 => Just(Timers::Tick),
        1 => Just(Timers::Look),
        3 => (5_u64..40).prop_map(|fifties| Timers::Again(fifties * 50)),
    ]
}

proptest! {
    /// Whatever a server and a slow session do: the farm's button is down in
    /// the end, or up once its `hold_for` is over, and the script reads it so;
    /// no server's screen stays open; and nothing but its button was ever
    /// pressed, never while it was down, at most once for each hook that holds
    /// it and once for every opening.
    #[test]
    fn a_farm_holds_its_button_and_no_screen_stays_open_whatever_happens(
        steps in prop::collection::vec(step(), 1..12),
        hold in hold(),
        timers in timers(),
    ) {
        let holds = match hold {
            Hold::Open => "hold()".to_owned(),
            Hold::UntilUsed => "hold_until_used()".to_owned(),
            Hold::For(length) => format!("hold_for({length})"),
        };
        let timer = match timers {
            Timers::None => String::new(),
            Timers::Tick => " timer.every(1000, \"tick\");".to_owned(),
            Timers::Look => " timer.every(30000, \"look\");".to_owned(),
            Timers::Again(every) => format!(" state.left = {AGAIN}; timer.every({every}, \"again\");"),
        };
        let source = format!(
            "fn on_join(first) {{ mouse.right.{holds};{timer} }}\nfn on_timer(name) {{ if name == \"look\" {{ log.info(`${{mouse.right.held}}`); }} if name == \"again\" && state.left > 0 {{ state.left -= 1; mouse.right.{holds}; }} }}"
        );
        let steps: Vec<(Duration, Step)> = steps.into_iter().flatten().collect();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();

        let (mut harness, controller, opened) = runtime.block_on(live(&source, &steps));

        prop_assert_eq!(controller.screen(), None);
        // A minute has passed since the last step.
        let down = !matches!(hold, Hold::For(length) if length < 60_000);
        let held: &[Input] = if down { &[RIGHT] } else { &[] };
        prop_assert_eq!(controller.held(), held);
        if timers == Timers::Look {
            prop_assert_eq!(lines(&mut harness).pop(), Some(down.to_string()));
        }
        let farms = if hold == Hold::UntilUsed {
            GameAction::HoldUntilUsed
        } else {
            GameAction::Press(RIGHT)
        };
        let of_the_button = [farms, GameAction::Release(RIGHT), GameAction::ReleaseAll];
        prop_assert!(actions(&controller).iter().all(|action| of_the_button.contains(action)));
        let presses = controller.presses();
        prop_assert!(
            presses.iter().all(|(_, outcome)| *outcome != PressOutcome::WasDown),
            "{:?}", presses
        );
        if !steps.iter().any(|(_, step)| *step == Step::Stuck(true)) {
            let hooks = if matches!(timers, Timers::Again(_)) { 1 + AGAIN } else { 1 };
            prop_assert!(presses.len() <= hooks + opened, "{} for {opened}", presses.len());
        }
    }
}
