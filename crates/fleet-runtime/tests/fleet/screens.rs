//! A server's screen and a script that has no `on_menu_open`, through the
//! real runner (ADR-0061): however the session and the runner lag, no
//! server's screen stays open, and what the script held is down in the end.
//!
//! The fake session keeps its screen whole here
//! ([`SessionController::open_screen`]): what it shows, reports and takes
//! agree, whoever closes the screen and whenever.

use fleet_core::bot::BotSpec;
use fleet_core::mc::{MenuCommand, MenuError, SessionError, SessionEvent};
use fleet_core::mode::{GameAction, ModeDefinition};
use fleet_core::script::menu::{ClickGate, Screen, ScreenId, ScreenKind, StateId, WindowId};
use fleet_core::script::{Input, MouseButton, Refusal, ScriptDraft};
use fleet_runtime::ScriptLog;
use fleet_script::Asked;
use fleet_testkit::mc::{Performed, SessionController};

use crate::harness::{BOT, Harness, emit, running, secs};
use crate::scripted::{actions, draft, lines, logged, ms, online, pass};

/// A farm: it holds its button from `on_join`, and that's all it does.
const FARM: &str = "fn on_join(first) { mouse.right.hold(); }";

const RIGHT: Input = Input::Mouse(MouseButton::Right);

fn level_2(source: &str) -> ScriptDraft {
    ScriptDraft {
        api: 2,
        ..draft(source)
    }
}

/// A screen the server opens in `gate`.
fn server_screen(gate: &mut ClickGate) -> Screen {
    let id = gate.opened(WindowId::new(1));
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
    pass(ms(10)).await;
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
