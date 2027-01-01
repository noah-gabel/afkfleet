//! Tests for one fake session: its events, its handle, its liveness stamps,
//! and the port contract it keeps (Plan.md P3.1; ADR-0010, ADR-0011).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::time::Duration;

use fleet_core::chat::{ChatMessage, IncomingChat};
use fleet_core::disconnect::{ConnectFailure, DisconnectReason};
use fleet_core::hud::{
    Board, BoardUpdate, Label, NumberFormat, Sidebar, SidebarSlot, Value, ValueKind, ValueRead,
};
use fleet_core::live::{Food, Health, LiveFacts, LivePart, LiveParts, Vitals};
use fleet_core::live_view::caps::MAX_IN_FLIGHT;
use fleet_core::live_view::{Block, Fate, Radius, Seen, StateId, Ticket, ViewAsk, Viewer};
use fleet_core::mc::{
    ConnectParams, Guards, LetGo, MenuCommand, MenuError, MenuView, MinecraftConnector,
    Observation, SessionCredentials, SessionError, SessionEvent, SessionEvents, SessionHandle,
};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::menu::{ClickFate, ClickGate, ClickResult, MenuRefusal, WindowId};
use fleet_core::script::{
    BlockGuard, BlockPosition, Blocks, BotFacts, Identifier, Input, Key, LeashRadius, MouseButton,
    Position, Snapshot, ToolGuard,
};
use fleet_testkit::mc::{
    EmitOutcome, FakeConnector, FakeEvents, FakeSession, FakeWorld, Performed, SessionController,
    fake_state_name,
};
use tokio::time::Instant;

fn params() -> ConnectParams {
    ConnectParams {
        bot_id: "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
        server: "localhost".try_into().unwrap(),
        credentials: SessionCredentials::Offline {
            username: "AfkBot1".try_into().unwrap(),
        }
        .into(),
        connect_timeout: Duration::from_secs(30),
    }
}

/// Starts one fake session on a connector with the given event capacity.
async fn start_with_capacity(capacity: usize) -> (FakeSession, FakeEvents, SessionController) {
    let connector = FakeConnector::with_event_capacity(capacity);
    let (session, events) = connector.connect(params()).await.unwrap();
    (session, events, connector.session(0).await)
}

async fn start() -> (FakeSession, FakeEvents, SessionController) {
    start_with_capacity(FakeConnector::DEFAULT_EVENT_CAPACITY).await
}

/// Starts a session whose bot has joined, with `Joined` already consumed.
async fn start_joined() -> (FakeSession, FakeEvents, SessionController) {
    let (session, mut events, controller) = start().await;
    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_eq!(events.next().await, Some(SessionEvent::Joined));
    (session, events, controller)
}

/// The next event within a second of paused time, so a broken fake fails
/// a test instead of hanging it; `None` when none came.
async fn next(events: &mut FakeEvents) -> Option<SessionEvent> {
    tokio::time::timeout(Duration::from_secs(1), events.next())
        .await
        .unwrap_or(None)
}

fn chat(text: &str) -> SessionEvent {
    SessionEvent::Chat(IncomingChat::system(text))
}

fn message(text: &str) -> ChatMessage {
    text.try_into().unwrap()
}

// --- Events ---

#[tokio::test(start_paused = true)]
async fn emitted_events_arrive_in_order() {
    let (_session, mut events, controller) = start().await;

    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_eq!(controller.emit(chat("hello")), EmitOutcome::Queued);
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);

    assert_eq!(events.next().await, Some(SessionEvent::Joined));
    assert_eq!(events.next().await, Some(chat("hello")));
    assert_eq!(events.next().await, Some(SessionEvent::Died));
}

#[tokio::test(start_paused = true)]
async fn next_waits_for_an_event_emitted_later() {
    let (_session, mut events, controller) = start().await;
    let test = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    });

    let event = tokio::time::timeout(Duration::from_secs(5), events.next()).await;

    assert_eq!(event, Ok(Some(SessionEvent::Joined)));
    test.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn next_is_cancel_safe() {
    let (_session, mut events, controller) = start().await;

    // `next` is polled first and waits; the second branch then emits and
    // wins, so the woken `next` is dropped without being polled again.
    tokio::select! {
        biased;
        event = events.next() => panic!("nothing was emitted yet, got {event:?}"),
        () = async { assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued); } => {}
    }

    assert_eq!(events.next().await, Some(SessionEvent::Joined));
}

#[tokio::test(start_paused = true)]
async fn disconnected_is_the_last_event() {
    let (_session, mut events, controller) = start().await;
    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_eq!(
        controller.emit(SessionEvent::Disconnected(
            DisconnectReason::ConnectionClosed,
        )),
        EmitOutcome::Queued
    );

    let after = controller.emit(chat("too late"));

    assert_eq!(after, EmitOutcome::SessionEnded);
    assert_eq!(events.next().await, Some(SessionEvent::Joined));
    assert_eq!(
        events.next().await,
        Some(SessionEvent::Disconnected(
            DisconnectReason::ConnectionClosed
        ))
    );
    assert_eq!(events.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn connection_failed_is_the_last_event() {
    let (_session, mut events, controller) = start().await;
    assert_eq!(
        controller.emit(SessionEvent::ConnectionFailed(ConnectFailure::Refused)),
        EmitOutcome::Queued
    );

    let after = controller.emit(SessionEvent::Joined);

    assert_eq!(after, EmitOutcome::SessionEnded);
    assert_eq!(
        events.next().await,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Refused))
    );
    assert_eq!(events.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn a_second_death_before_respawn_is_dropped() {
    let (_session, mut events, controller) = start_joined().await;

    let first = controller.emit(SessionEvent::Died);
    let second = controller.emit(SessionEvent::Died);
    assert_eq!(controller.emit(chat("after")), EmitOutcome::Queued);

    assert_eq!(first, EmitOutcome::Queued);
    assert_eq!(second, EmitOutcome::DuplicateDeath);
    assert_eq!(events.next().await, Some(SessionEvent::Died));
    assert_eq!(events.next().await, Some(chat("after")));
}

#[tokio::test(start_paused = true)]
async fn a_death_after_a_confirmed_respawn_is_delivered() {
    let (session, mut events, controller) = start_joined().await;
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));
    session.respawn().await.unwrap();
    assert_eq!(next(&mut events).await, Some(SessionEvent::Respawned));

    let again = controller.emit(SessionEvent::Died);

    assert_eq!(again, EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));
}

/// A respawn is confirmed only when it was asked for after its `Died` was
/// read, once per death (ADR-0020, S22).
#[tokio::test(start_paused = true)]
async fn a_respawn_asked_before_its_death_was_read_is_never_confirmed() {
    let (session, mut events, controller) = start_joined().await;
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);

    session.respawn().await.unwrap();
    assert_eq!(controller.emit(chat("marker")), EmitOutcome::Queued);

    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));
    assert_eq!(next(&mut events).await, Some(chat("marker")));
    assert_eq!(
        controller.emit(SessionEvent::Died),
        EmitOutcome::DuplicateDeath,
        "still dead"
    );
}

#[tokio::test(start_paused = true)]
async fn a_respawn_is_confirmed_once_per_death() {
    let (session, mut events, controller) = start_joined().await;
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));

    session.respawn().await.unwrap();
    session.respawn().await.unwrap();
    assert_eq!(controller.emit(chat("marker")), EmitOutcome::Queued);

    assert_eq!(next(&mut events).await, Some(SessionEvent::Respawned));
    assert_eq!(next(&mut events).await, Some(chat("marker")));
    assert_eq!(controller.log(), [Performed::Respawn, Performed::Respawn]);
}

/// A server that's slow or silent: a withheld confirmation leaves the bot
/// dead, until it's released, which confirms the request at once.
#[tokio::test(start_paused = true)]
async fn a_withheld_respawn_is_confirmed_when_released() {
    let (session, mut events, controller) = start_joined().await;
    controller.withhold_respawns();
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));

    session.respawn().await.unwrap();
    let still_dead = controller.emit(SessionEvent::Died);
    assert_eq!(controller.emit(chat("marker")), EmitOutcome::Queued);
    controller.confirm_respawns();

    assert_eq!(still_dead, EmitOutcome::DuplicateDeath);
    assert_eq!(next(&mut events).await, Some(chat("marker")));
    assert_eq!(next(&mut events).await, Some(SessionEvent::Respawned));
}

/// A `Respawned` a test emits follows the same rules: only for a request.
#[tokio::test(start_paused = true)]
async fn a_respawned_emitted_by_hand_needs_a_request() {
    let (session, mut events, controller) = start_joined().await;
    controller.withhold_respawns();

    let unasked = controller.emit(SessionEvent::Respawned);
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));
    session.respawn().await.unwrap();
    let asked = controller.emit(SessionEvent::Respawned);
    let twice = controller.emit(SessionEvent::Respawned);

    assert_eq!(unasked, EmitOutcome::UnrequestedRespawn);
    assert_eq!(asked, EmitOutcome::Queued);
    assert_eq!(twice, EmitOutcome::UnrequestedRespawn);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Respawned));
}

#[tokio::test(start_paused = true)]
async fn respawned_is_delivered_even_when_the_queue_is_full() {
    let (session, mut events, controller) = start_with_capacity(1).await;
    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Joined));
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Died));
    assert_eq!(
        controller.emit(chat("fills the queue")),
        EmitOutcome::Queued
    );

    session.respawn().await.unwrap();

    assert_eq!(next(&mut events).await, Some(chat("fills the queue")));
    assert_eq!(next(&mut events).await, Some(SessionEvent::Respawned));
}

#[tokio::test(start_paused = true)]
async fn chat_is_dropped_and_counted_when_the_queue_is_full() {
    let (_session, mut events, controller) = start_with_capacity(2).await;

    let outcomes = [
        controller.emit(chat("one")),
        controller.emit(chat("two")),
        controller.emit(chat("three")),
        controller.emit(chat("four")),
    ];

    assert_eq!(
        outcomes,
        [
            EmitOutcome::Queued,
            EmitOutcome::Queued,
            EmitOutcome::ChatDropped,
            EmitOutcome::ChatDropped
        ]
    );
    assert_eq!(controller.dropped_chat(), 2);
    assert_eq!(events.next().await, Some(chat("one")));
    assert_eq!(events.next().await, Some(chat("two")));
}

#[tokio::test(start_paused = true)]
async fn lifecycle_events_are_delivered_even_when_the_queue_is_full() {
    let (_session, mut events, controller) = start_with_capacity(1).await;
    assert_eq!(
        controller.emit(chat("fills the queue")),
        EmitOutcome::Queued
    );

    let outcomes = [
        controller.emit(SessionEvent::Joined),
        controller.emit(SessionEvent::Died),
        controller.emit(SessionEvent::Disconnected(
            DisconnectReason::ConnectionClosed,
        )),
    ];

    assert_eq!(outcomes, [EmitOutcome::Queued; 3]);
    assert_eq!(events.next().await, Some(chat("fills the queue")));
    assert_eq!(events.next().await, Some(SessionEvent::Joined));
    assert_eq!(events.next().await, Some(SessionEvent::Died));
    assert_eq!(
        events.next().await,
        Some(SessionEvent::Disconnected(
            DisconnectReason::ConnectionClosed
        ))
    );
}

// --- The handle ---

#[tokio::test(start_paused = true)]
async fn calls_before_joined_fail_with_not_in_world() {
    let (session, _events, controller) = start().await;

    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::NotInWorld)
    );
    assert_eq!(
        session.send_chat(message("hi"), None).await,
        Err(SessionError::NotInWorld)
    );
    assert_eq!(session.respawn().await, Err(SessionError::NotInWorld));
    assert_eq!(controller.log(), []);
}

#[tokio::test(start_paused = true)]
async fn calls_after_joined_are_logged_in_order() {
    let (session, _events, controller) = start_joined().await;

    session.perform(GameAction::SwingArm).await.unwrap();
    session.send_chat(message("hello"), None).await.unwrap();
    session.respawn().await.unwrap();
    session.clone().perform(GameAction::Jump).await.unwrap();

    assert_eq!(
        controller.log(),
        [
            Performed::Action(GameAction::SwingArm),
            Performed::Chat(message("hello")),
            Performed::Respawn,
            Performed::Action(GameAction::Jump),
        ]
    );
}

/// As in fleet-mc: once a slot was selected, a message goes out only with the
/// slot it's meant for in the bot's hand, whoever put another one there. One
/// that's meant for none goes out, and so does each one before that.
#[tokio::test(start_paused = true)]
async fn a_message_meant_for_another_slot_than_the_bots_isnt_sent() {
    let (session, _events, controller) = start_joined().await;
    let slot = |slot: u8| HotbarSlot::try_from(slot).unwrap();
    let says = |text: &str, meant: Option<u8>| session.send_chat(message(text), meant.map(slot));

    controller.server_selects(slot(1));
    let nobody_selected = says("one", Some(7)).await;
    let select = GameAction::SelectHotbarSlot { slot: slot(2) };
    session.perform(select).await.unwrap();
    let its_own = says("two", Some(2)).await;
    controller.server_selects(slot(5));
    let answers = [
        says("three", Some(2)).await,
        says("four", Some(5)).await,
        says("five", None).await,
    ];

    assert_eq!([nobody_selected, its_own], [Ok(()); 2]);
    assert_eq!(answers, [Err(SessionError::AnotherSlot), Ok(()), Ok(())]);
    assert_eq!(
        controller.meant(),
        [Some(slot(7)), Some(slot(2)), Some(slot(5)), None]
    );
}

/// As in fleet-mc: a message or a hotbar slot of a mode that saw the game before
/// a proxy moved the bot is nothing for the next server (Plan.md P18.37).
#[tokio::test(start_paused = true)]
async fn what_was_asked_for_in_the_game_before_a_move_is_refused() {
    let (session, _events, controller) = start_joined().await;
    let slot = HotbarSlot::try_from(3).unwrap();
    let select = GameAction::SelectHotbarSlot { slot };
    let before = session.game();

    controller.moves();
    let too_late = [
        session.perform_in(before, select).await,
        session
            .send_chat_in(before, message("one"), Some(slot))
            .await,
    ];
    let nothing_done = controller.log();
    let now = session.game();
    let in_time = [
        session.perform_in(now, select).await,
        session.send_chat_in(now, message("two"), Some(slot)).await,
    ];

    assert_eq!(too_late, [Err(SessionError::NotInWorld); 2]);
    assert_eq!(nothing_done, []);
    assert_eq!(in_time, [Ok(()); 2]);
    assert_eq!(
        controller.log(),
        [Performed::Action(select), Performed::Chat(message("two"))]
    );
}

/// The two calls that may wait are for the game they were made in, whoever
/// made them.
#[tokio::test(start_paused = true)]
async fn a_message_and_a_slot_that_wait_as_the_bot_is_moved_are_refused() {
    let (session, _events, controller) = start_joined().await;
    controller.delay_chat(Duration::from_secs(1));
    controller.delay_perform(Duration::from_secs(1));
    let slot = HotbarSlot::try_from(3).unwrap();
    let says = session.send_chat(message("one"), None);
    let selects = session.perform(GameAction::SelectHotbarSlot { slot });

    controller.moves();
    let answers = [says.await, selects.await];

    assert_eq!(answers, [Err(SessionError::NotInWorld); 2]);
    assert_eq!(controller.log(), []);
}

/// As in fleet-mc, whoever waits hears of the move as it begins, not at the end of a
/// wait that's for nothing by then.
#[tokio::test(start_paused = true)]
async fn whoever_waits_as_the_bot_is_moved_is_refused_at_once() {
    let (session, _events, controller) = start_joined().await;
    controller.delay_chat(Duration::from_secs(10));
    controller.delay_perform(Duration::from_secs(10));
    let slot = HotbarSlot::try_from(3).unwrap();
    let began = Instant::now();

    let (says, selects, ()) = tokio::join!(
        session.send_chat(message("one"), None),
        session.perform(GameAction::SelectHotbarSlot { slot }),
        async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            controller.moves();
        }
    );

    assert_eq!([says, selects], [Err(SessionError::NotInWorld); 2]);
    assert_eq!(began.elapsed(), Duration::from_secs(1));
}

/// The bot's own inventory is asked for as the E key asks: on the server the bot is
/// on then.
#[tokio::test(start_paused = true)]
async fn an_inventory_asked_for_before_a_move_isnt_opened_behind_it() {
    let (session, _events, controller) = start_joined().await;
    let opens = session.menu(MenuCommand::OpenInventory);

    controller.moves();
    let too_late = opens.await;
    let nothing_done = controller.log();
    let in_time = session.menu(MenuCommand::OpenInventory).await;

    assert_eq!(too_late, Err(SessionError::NotInWorld.into()));
    assert_eq!(nothing_done, []);
    assert_eq!(in_time, Ok(()));
}

/// Letting go is never refused for a move: the bot holds nothing afterwards.
#[tokio::test(start_paused = true)]
async fn letting_go_goes_through_over_a_move() {
    let (session, _events, controller) = start_joined().await;
    controller.delay_perform(Duration::from_secs(1));
    let lets_go = session.perform(GameAction::ReleaseAll);

    controller.moves();

    assert_eq!(lets_go.await, Ok(()));
}

/// What the test shows of the bot follows its hand, and the hand what the test
/// shows. The live facts hear of a selected slot later, as fleet-mc's do: only
/// once it was named to the server.
#[tokio::test(start_paused = true)]
async fn the_bots_hand_is_the_one_it_shows() {
    let (session, _events, controller) = start_joined().await;
    let slot = |slot: u8| HotbarSlot::try_from(slot).unwrap();
    controller.show(Observation {
        facts: Snapshot::nowhere(),
        anchor: None,
        menu: MenuView::default(),
    });
    controller.show_facts(LiveFacts::new().with_inventory(slot(1), []));
    let hand = async || {
        let known = session.facts(LiveParts::of([LivePart::Inventory])).await;
        let seen = session.observe().await.unwrap();
        (seen.facts.bot().selected, known.unwrap().held())
    };

    let select = GameAction::SelectHotbarSlot { slot: slot(3) };
    session.perform(select).await.unwrap();
    let selected = hand().await;
    let for_another = session.send_chat(message("one"), Some(slot(1))).await;
    controller.server_selects(slot(6));
    let taken = hand().await;

    assert_eq!(for_another, Err(SessionError::AnotherSlot));
    assert_eq!(selected, (slot(3), Some(slot(1))));
    assert_eq!(taken, (slot(6), Some(slot(6))));
}

#[tokio::test(start_paused = true)]
async fn failing_actions_fail_perform_only_until_they_succeed_again() {
    let (session, _events, controller) = start_joined().await;
    controller.fail_actions(SessionError::QueueFull);

    let failed = session.perform(GameAction::Jump).await;
    let chat = session.send_chat(message("still works"), None).await;
    controller.succeed_actions();
    let again = session.perform(GameAction::Jump).await;

    assert_eq!(failed, Err(SessionError::QueueFull));
    assert_eq!(chat, Ok(()));
    assert_eq!(again, Ok(()));
    assert_eq!(
        controller.log(),
        [
            Performed::Chat(message("still works")),
            Performed::Action(GameAction::Jump),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn failing_chat_fails_send_chat_only_until_it_succeeds_again() {
    let (session, _events, controller) = start_joined().await;
    controller.fail_chat(SessionError::ChatUnavailable);

    let failed = session.send_chat(message("not signed"), None).await;
    let action = session.perform(GameAction::Jump).await;
    controller.succeed_chat();
    let again = session.send_chat(message("signed"), None).await;

    assert_eq!(failed, Err(SessionError::ChatUnavailable));
    assert_eq!(action, Ok(()));
    assert_eq!(again, Ok(()));
    assert_eq!(
        controller.log(),
        [
            Performed::Action(GameAction::Jump),
            Performed::Chat(message("signed")),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn failing_respawns_fail_respawn_only_until_they_succeed_again() {
    let (session, _events, controller) = start_joined().await;
    controller.fail_respawn(SessionError::NotInWorld);

    let failed = session.respawn().await;
    let action = session.perform(GameAction::Jump).await;
    controller.succeed_respawn();
    let again = session.respawn().await;

    assert_eq!(failed, Err(SessionError::NotInWorld));
    assert_eq!(action, Ok(()));
    assert_eq!(again, Ok(()));
    assert_eq!(
        controller.log(),
        [Performed::Action(GameAction::Jump), Performed::Respawn]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_respawn_leaves_the_bot_dead() {
    let (session, _events, controller) = start_joined().await;
    assert_eq!(controller.emit(SessionEvent::Died), EmitOutcome::Queued);
    controller.fail_respawn(SessionError::TimedOut);

    assert_eq!(session.respawn().await, Err(SessionError::TimedOut));

    assert_eq!(
        controller.emit(SessionEvent::Died),
        EmitOutcome::DuplicateDeath
    );
}

#[tokio::test(start_paused = true)]
async fn calls_after_a_terminal_event_fail_with_closed() {
    let (session, _events, controller) = start_joined().await;
    assert_eq!(
        controller.emit(SessionEvent::Disconnected(
            DisconnectReason::ConnectionClosed,
        )),
        EmitOutcome::Queued
    );

    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::Closed)
    );
    assert_eq!(
        session.send_chat(message("hi"), None).await,
        Err(SessionError::Closed)
    );
    assert_eq!(session.respawn().await, Err(SessionError::Closed));
}

#[tokio::test(start_paused = true)]
async fn hang_makes_every_call_time_out() {
    let (session, _events, controller) = start_joined().await;

    controller.hang();

    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::TimedOut)
    );
    assert_eq!(
        session.send_chat(message("hi"), None).await,
        Err(SessionError::TimedOut)
    );
    assert_eq!(session.respawn().await, Err(SessionError::TimedOut));
    assert_eq!(controller.log(), []);
}

#[tokio::test(start_paused = true)]
async fn disconnect_tears_the_session_down() {
    let (session, mut events, controller) = start_joined().await;
    assert_eq!(controller.emit(chat("never read")), EmitOutcome::Queued);

    session.disconnect().await;
    session.clone().disconnect().await;

    assert!(controller.is_torn_down());
    assert_eq!(events.next().await, None);
    assert_eq!(
        controller.emit(SessionEvent::Died),
        EmitOutcome::SessionEnded
    );
    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::Closed)
    );
    assert_eq!(controller.log(), [Performed::Disconnect]);
}

#[tokio::test(start_paused = true)]
async fn disconnect_wakes_a_waiting_next() {
    let (session, mut events, _controller) = start_joined().await;
    let waiting = tokio::spawn(async move { events.next().await });
    tokio::task::yield_now().await;

    session.disconnect().await;

    let event = tokio::time::timeout(Duration::from_secs(5), waiting).await;
    assert_eq!(event.unwrap().unwrap(), None);
}

#[tokio::test(start_paused = true)]
async fn disconnect_finishes_on_a_hung_session() {
    let (session, _events, controller) = start_joined().await;
    controller.hang();

    let teardown = tokio::time::timeout(Duration::from_secs(5), session.disconnect()).await;

    assert!(teardown.is_ok());
    assert!(controller.is_torn_down());
}

#[tokio::test(start_paused = true)]
async fn a_delayed_disconnect_closes_at_once_and_returns_after_the_delay() {
    let (session, mut events, controller) = start_joined().await;
    controller.delay_disconnect(Duration::from_secs(10));
    let started = tokio::time::Instant::now();
    let teardown = tokio::spawn({
        let session = session.clone();
        async move { session.disconnect().await }
    });
    tokio::task::yield_now().await;

    assert!(controller.is_torn_down());
    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::Closed)
    );
    assert_eq!(events.next().await, None);
    assert!(!teardown.is_finished());

    teardown.await.unwrap();

    assert_eq!(started.elapsed(), Duration::from_secs(10));
    assert_eq!(controller.log(), [Performed::Disconnect]);
}

// --- Liveness ---

#[tokio::test(start_paused = true)]
async fn liveness_stamps_start_at_creation() {
    let created = tokio::time::Instant::now().into_std();
    let (session, _events, _controller) = start().await;

    let liveness = session.liveness();

    assert_eq!(liveness.last_tick, created);
    assert_eq!(liveness.last_packet, created);
}

#[tokio::test(start_paused = true)]
async fn liveness_follows_the_clock() {
    let (session, _events, _controller) = start().await;
    let before = session.liveness();

    tokio::time::advance(Duration::from_secs(5)).await;
    let after = session.liveness();

    assert_eq!(after.last_tick - before.last_tick, Duration::from_secs(5));
    assert_eq!(
        after.last_packet - before.last_packet,
        Duration::from_secs(5)
    );
}

#[tokio::test(start_paused = true)]
async fn freeze_ticks_stops_only_the_tick_stamp() {
    let (session, _events, controller) = start().await;
    let frozen_at = session.liveness();

    controller.freeze_ticks();
    tokio::time::advance(Duration::from_secs(30)).await;
    let liveness = session.liveness();

    assert_eq!(liveness.last_tick, frozen_at.last_tick);
    assert_eq!(
        liveness.last_packet - frozen_at.last_packet,
        Duration::from_secs(30)
    );
}

#[tokio::test(start_paused = true)]
async fn freeze_packets_stops_only_the_packet_stamp() {
    let (session, _events, controller) = start().await;
    let frozen_at = session.liveness();

    controller.freeze_packets();
    tokio::time::advance(Duration::from_secs(30)).await;
    let liveness = session.liveness();

    assert_eq!(liveness.last_packet, frozen_at.last_packet);
    assert_eq!(
        liveness.last_tick - frozen_at.last_tick,
        Duration::from_secs(30)
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_freeze_keeps_the_first_stamp() {
    let (session, _events, controller) = start().await;
    let frozen_at = session.liveness();
    controller.freeze_ticks();
    tokio::time::advance(Duration::from_secs(10)).await;

    controller.freeze_ticks();
    tokio::time::advance(Duration::from_secs(10)).await;

    assert_eq!(session.liveness().last_tick, frozen_at.last_tick);
}

#[tokio::test(start_paused = true)]
async fn unfreeze_lets_both_stamps_follow_the_clock_again() {
    let (session, _events, controller) = start().await;
    controller.freeze_ticks();
    controller.freeze_packets();
    tokio::time::advance(Duration::from_secs(10)).await;

    controller.unfreeze();
    let now = tokio::time::Instant::now().into_std();

    assert_eq!(session.liveness().last_tick, now);
    assert_eq!(session.liveness().last_packet, now);
}

#[tokio::test(start_paused = true)]
async fn a_bot_that_left_its_world_ticks_on_in_none() {
    let (session, _events, controller) = start().await;
    let left_at = session.liveness();

    controller.leave_world();
    tokio::time::advance(Duration::from_secs(10)).await;
    let outside = session.liveness();
    controller.unfreeze();
    let back = session.liveness();

    let now = tokio::time::Instant::now().into_std();
    assert_eq!(outside.last_in_world, left_at.last_in_world);
    assert_eq!([outside.last_tick, outside.last_packet], [now; 2]);
    assert_eq!(back.last_in_world, now);
}

#[tokio::test(start_paused = true)]
async fn a_frozen_session_that_ticks_once_stands_still_from_there() {
    let (session, _events, controller) = start().await;
    let start = tokio::time::Instant::now().into_std();
    controller.freeze_ticks();
    controller.freeze_packets();
    tokio::time::advance(Duration::from_secs(10)).await;

    controller.tick_once();
    tokio::time::advance(Duration::from_secs(10)).await;
    let liveness = session.liveness();

    let ticked = start + Duration::from_secs(10);
    assert_eq!([liveness.last_tick, liveness.last_in_world], [ticked; 2]);
    assert_eq!(liveness.last_packet, start);
}

#[tokio::test(start_paused = true)]
async fn a_single_tick_stops_no_session_that_ticks() {
    let (session, _events, controller) = start().await;

    controller.tick_once();
    tokio::time::advance(Duration::from_secs(10)).await;

    let now = tokio::time::Instant::now().into_std();
    assert_eq!(session.liveness().last_tick, now);
}

#[tokio::test(start_paused = true)]
async fn hang_after_ticks_on_without_a_packet_and_then_stops() {
    let (session, _events, controller) = start().await;
    let start = tokio::time::Instant::now().into_std();
    let second = Duration::from_secs(1);

    controller.hang_after(2 * second);
    tokio::time::advance(second).await;
    let ticking = session.liveness();
    tokio::time::advance(60 * second).await;
    controller.tick_once();
    controller.unfreeze();
    let hung = session.liveness();

    assert_eq!(ticking.last_tick, start + second);
    assert_eq!(
        [hung.last_tick, hung.last_in_world],
        [start + 2 * second; 2]
    );
    assert_eq!([ticking.last_packet, hung.last_packet], [start; 2]);
}

#[tokio::test(start_paused = true)]
async fn hang_freezes_both_stamps_for_good() {
    let (session, _events, controller) = start().await;
    let hung_at = session.liveness();

    controller.hang();
    tokio::time::advance(Duration::from_secs(60)).await;
    controller.unfreeze();

    assert_eq!(session.liveness(), hung_at);
}

// --- Scripted modes: the inputs, the snapshot, the guards (Plan.md P15.10) ---

/// What a bot standing at `x` in the overworld sees, anchored at the origin.
fn observation(x: f64) -> Observation {
    let bot = BotFacts {
        health: 20.0,
        food: 20,
        position: Position::try_new(x, 64.0, 0.5).unwrap(),
        yaw: 0.0,
        pitch: 0.0,
        dimension: Identifier::try_from("overworld").unwrap(),
        riding: None,
        held: None,
        selected: HotbarSlot::FIRST,
        looking_at: None,
    };
    let blocks = Blocks::read(BlockPosition { x: 0, y: 64, z: 0 }, |_| None);
    Observation {
        facts: Snapshot::new(bot, Vec::new(), blocks),
        anchor: Some(Position::try_new(0.5, 64.0, 0.5).unwrap()),
        menu: MenuView::default(),
    }
}

#[tokio::test(start_paused = true)]
async fn every_input_action_is_recorded_as_it_was_asked() {
    let (session, _events, controller) = start_joined().await;
    let actions = [
        GameAction::Press(Input::Key(Key::Forward)),
        GameAction::Press(Input::Key(Key::Sprint)),
        GameAction::Tap(Input::Key(Key::Jump)),
        GameAction::Tap(Input::Key(Key::Drop)),
        GameAction::Tap(Input::Key(Key::DropStack)),
        GameAction::Tap(Input::Key(Key::SwapOffhand)),
        GameAction::Press(Input::Mouse(MouseButton::Left)),
        GameAction::HoldUntilUsed,
        GameAction::Release(Input::Key(Key::Sneak)),
        GameAction::LookAtPosition(Position::try_new(1.5, 65.0, -3.5).unwrap()),
        GameAction::Mount,
        GameAction::Dismount,
        GameAction::ReleaseKeys,
        GameAction::ReleaseAll,
    ];

    for action in actions {
        assert_eq!(session.perform(action).await, Ok(()));
    }

    assert_eq!(controller.log(), actions.map(Performed::Action));
}

#[tokio::test(start_paused = true)]
async fn a_session_shown_nothing_has_nothing_to_observe() {
    let (session, _events, controller) = start_joined().await;

    assert_eq!(session.observe().await, Err(SessionError::NotInWorld));
    assert_eq!(controller.log(), []);
}

#[tokio::test(start_paused = true)]
async fn observing_answers_with_what_the_test_last_showed_and_is_logged() {
    let (session, _events, controller) = start_joined().await;

    controller.show(observation(1.5));
    let first = session.observe().await;
    controller.show(observation(7.5));
    let second = session.observe().await;

    assert_eq!(first, Ok(observation(1.5)));
    assert_eq!(second, Ok(observation(7.5)));
    assert_eq!(controller.log(), [Performed::Observed, Performed::Observed]);
}

// --- A bot's live facts (Plan.md P18.7) ---

/// Facts of a bot with `food` and an empty inventory.
fn live(food: u8) -> LiveFacts {
    LiveFacts::new()
        .with_vitals(Vitals {
            health: Some(Health::try_new(20.0).unwrap()),
            max_health: None,
            food: Some(Food::try_new(food).unwrap()),
        })
        .with_inventory(HotbarSlot::FIRST, [])
}

#[tokio::test(start_paused = true)]
async fn a_look_answers_with_the_parts_it_asks_for_of_what_the_test_last_showed() {
    let vitals = LiveParts::of([LivePart::Vitals]);
    let (session, _events, controller) = start_joined().await;

    let unknown = session.facts(LiveParts::ALL).await;
    controller.show_facts(live(3));
    let first = session.facts(vitals).await;
    controller.show_facts(live(4));
    let second = session.facts(LiveParts::ALL).await;

    assert_eq!(unknown, Ok(LiveFacts::new()));
    assert_eq!(first, Ok(live(3).only(vitals)));
    assert_eq!(second, Ok(live(4)));
    assert_eq!(controller.looks(), [LiveParts::ALL, vitals, LiveParts::ALL]);
    assert_eq!(controller.log(), [], "a look changes nothing");
}

/// As the port says: a bot that isn't in a world knows nothing, and that's
/// an answer.
#[tokio::test(start_paused = true)]
async fn a_look_before_the_join_is_answered_and_one_after_the_end_is_not() {
    let (session, _events, controller) = start().await;
    controller.show_facts(live(3));

    let before = session.facts(LiveParts::ALL).await;
    session.disconnect().await;
    let after = session.facts(LiveParts::ALL).await;

    assert_eq!(before, Ok(LiveFacts::new()));
    assert_eq!(after, Err(SessionError::Closed));
}

#[tokio::test(start_paused = true)]
async fn failing_facts_fail_the_looks_alone_until_they_succeed_again() {
    let (session, _events, controller) = start_joined().await;
    controller.show_facts(live(3));

    controller.fail_facts(SessionError::QueueFull);
    let failed = session.facts(LiveParts::ALL).await;
    let performed = session.perform(GameAction::Jump).await;
    controller.succeed_facts();
    let again = session.facts(LiveParts::ALL).await;
    controller.hang();
    let hung = session.facts(LiveParts::ALL).await;

    assert_eq!(failed, Err(SessionError::QueueFull));
    assert_eq!(performed, Ok(()));
    assert_eq!(again, Ok(live(3)));
    assert_eq!(hung, Err(SessionError::TimedOut));
    assert_eq!(controller.looks().len(), 3, "asked, answered or not");
}

/// The answer is what's known when it's given, as a busy host thread's is.
#[tokio::test(start_paused = true)]
async fn a_slow_look_answers_after_its_delay_with_what_is_known_then() {
    let (session, _events, controller) = start_joined().await;
    controller.show_facts(live(3));
    controller.delay_facts(Duration::from_millis(400));
    let begun = tokio::time::Instant::now();

    let looking = tokio::spawn({
        let session = session.clone();
        async move { session.facts(LiveParts::ALL).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let asked = controller.looks().len();
    controller.show_facts(live(4));
    let answer = looking.await.unwrap();

    assert_eq!(asked, 1, "counted when it's asked");
    assert_eq!(answer, Ok(live(4)));
    assert_eq!(begun.elapsed(), Duration::from_millis(400));
}

#[tokio::test(start_paused = true)]
async fn setting_the_guards_is_logged_with_what_was_set() {
    let (session, _events, controller) = start_joined().await;
    let guards = Guards {
        leash: LeashRadius::try_from(16).unwrap(),
        tool_guard: ToolGuard::OFF,
        block_guard: BlockGuard::try_from(vec!["cobblestone".to_owned()]).unwrap(),
    };

    assert_eq!(session.set_guards(guards.clone()).await, Ok(()));

    assert_eq!(controller.log(), [Performed::Guards(guards)]);
}

#[tokio::test(start_paused = true)]
async fn the_new_calls_fail_like_every_other_before_the_join_and_after_the_end() {
    let (session, mut events, controller) = start().await;
    controller.show(observation(1.5));

    assert_eq!(session.observe().await, Err(SessionError::NotInWorld));
    assert_eq!(
        session.set_guards(Guards::default()).await,
        Err(SessionError::NotInWorld)
    );

    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_eq!(next(&mut events).await, Some(SessionEvent::Joined));
    controller.fail_actions(SessionError::QueueFull);
    assert_eq!(session.observe().await, Err(SessionError::QueueFull));
    assert_eq!(
        session.set_guards(Guards::default()).await,
        Err(SessionError::QueueFull)
    );
    controller.succeed_actions();
    controller.hang();
    assert_eq!(session.observe().await, Err(SessionError::TimedOut));

    session.disconnect().await;
    assert_eq!(session.observe().await, Err(SessionError::Closed));
    assert_eq!(
        session.set_guards(Guards::default()).await,
        Err(SessionError::Closed)
    );
    assert_eq!(controller.log(), [Performed::Disconnect]);
}

#[tokio::test(start_paused = true)]
async fn a_world_change_and_a_let_go_are_delivered_in_order() {
    let (_session, mut events, controller) = start_joined().await;

    assert_eq!(
        controller.emit(SessionEvent::LetGo(LetGo::Leash)),
        EmitOutcome::Queued
    );
    assert_eq!(
        controller.emit(SessionEvent::WorldChanged),
        EmitOutcome::Queued
    );
    assert_eq!(
        controller.emit(SessionEvent::LetGo(LetGo::ItemUsed)),
        EmitOutcome::Queued
    );

    assert_eq!(
        next(&mut events).await,
        Some(SessionEvent::LetGo(LetGo::Leash))
    );
    assert_eq!(next(&mut events).await, Some(SessionEvent::WorldChanged));
    assert_eq!(
        next(&mut events).await,
        Some(SessionEvent::LetGo(LetGo::ItemUsed))
    );
}

// --- What a scripted mode holds (Plan.md P15.17) ---

const FORWARD: Input = Input::Key(Key::Forward);
const SNEAK: Input = Input::Key(Key::Sneak);
const LEFT: Input = Input::Mouse(MouseButton::Left);
const RIGHT: Input = Input::Mouse(MouseButton::Right);

/// A joined session in which a script holds two keys and both buttons.
async fn holding() -> (FakeSession, FakeEvents, SessionController) {
    let (session, events, controller) = start_joined().await;
    for action in [
        GameAction::Press(FORWARD),
        GameAction::Press(SNEAK),
        GameAction::Press(LEFT),
        GameAction::HoldUntilUsed,
    ] {
        session.perform(action).await.unwrap();
    }
    assert_eq!(controller.held(), [FORWARD, SNEAK, LEFT, RIGHT]);
    (session, events, controller)
}

#[tokio::test(start_paused = true)]
async fn a_new_session_holds_nothing_and_a_tap_holds_nothing() {
    let (session, _events, controller) = start_joined().await;

    session.perform(GameAction::Tap(FORWARD)).await.unwrap();
    session.perform(GameAction::Jump).await.unwrap();
    // A key that only taps is tapped, pressed or not.
    session
        .perform(GameAction::Press(Input::Key(Key::Drop)))
        .await
        .unwrap();

    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn a_press_holds_its_input_once_until_its_release() {
    let (session, _events, controller) = holding().await;

    session.perform(GameAction::Press(FORWARD)).await.unwrap();
    let pressed_again = controller.held();
    session.perform(GameAction::Release(SNEAK)).await.unwrap();
    session.perform(GameAction::Release(SNEAK)).await.unwrap();

    assert_eq!(pressed_again, [FORWARD, SNEAK, LEFT, RIGHT]);
    assert_eq!(controller.held(), [FORWARD, LEFT, RIGHT]);
}

#[tokio::test(start_paused = true)]
async fn releasing_the_keys_leaves_the_buttons_and_releasing_all_leaves_nothing() {
    let (session, _events, controller) = holding().await;

    session.perform(GameAction::ReleaseKeys).await.unwrap();
    let buttons = controller.held();
    session.perform(GameAction::ReleaseAll).await.unwrap();

    assert_eq!(buttons, [LEFT, RIGHT]);
    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn the_session_lets_go_by_itself_as_fleet_mc_does() {
    let (_session, _events, controller) = holding().await;

    let _ = controller.emit(SessionEvent::LetGo(LetGo::Leash));
    let after_the_leash = controller.held();
    let _ = controller.emit(SessionEvent::LetGo(LetGo::ToolGuard));
    let _ = controller.emit(SessionEvent::LetGo(LetGo::ItemUsed));
    let after_the_guards = controller.held();

    // Sneaking is no walking.
    assert_eq!(after_the_leash, [SNEAK, LEFT, RIGHT]);
    assert_eq!(after_the_guards, [SNEAK]);
}

#[tokio::test(start_paused = true)]
async fn a_world_change_lets_go_of_everything() {
    let (_session, _events, controller) = holding().await;

    let _ = controller.emit(SessionEvent::WorldChanged);

    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn the_sessions_end_lets_go_of_everything() {
    let (_session, _events, controller) = holding().await;

    let _ = controller.emit(SessionEvent::Disconnected(DisconnectReason::kicked(
        None, "Kicked",
    )));

    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn a_teardown_lets_go_of_everything() {
    let (session, _events, controller) = holding().await;

    session.disconnect().await;

    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn a_press_the_session_didnt_take_holds_nothing() {
    let (session, _events, controller) = start_joined().await;
    controller.fail_performs(SessionError::QueueFull);

    let failed = session.perform(GameAction::Press(FORWARD)).await;

    assert_eq!(failed, Err(SessionError::QueueFull));
    assert_eq!(controller.held(), []);
}

#[tokio::test(start_paused = true)]
async fn failing_performs_fail_perform_alone_until_they_succeed_again() {
    let (session, _events, controller) = start_joined().await;
    controller.show(observation(7.5));
    controller.fail_performs(SessionError::TimedOut);

    let failed = session.perform(GameAction::Jump).await;
    let guards = session.set_guards(Guards::default()).await;
    let seen = session.observe().await;
    controller.succeed_performs();
    let again = session.perform(GameAction::Jump).await;

    assert_eq!(failed, Err(SessionError::TimedOut));
    assert_eq!(guards, Ok(()));
    assert_eq!(seen, Ok(observation(7.5)));
    assert_eq!(again, Ok(()));
}

// --- Scripted modes: screens and signs (Plan.md P16.8 to P16.10) ---

#[tokio::test(start_paused = true)]
async fn a_menu_command_carried_out_is_logged() {
    let (session, _events, controller) = start_joined().await;
    let screen = ClickGate::new().opened(WindowId::new(1));

    assert_eq!(session.menu(MenuCommand::OpenInventory).await, Ok(()));
    assert_eq!(session.menu(MenuCommand::Close(screen)).await, Ok(()));

    assert_eq!(
        controller.log(),
        [
            Performed::Menu(MenuCommand::OpenInventory),
            Performed::Menu(MenuCommand::Close(screen)),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_refused_menu_command_answers_with_its_reason_and_isnt_logged() {
    let (session, _events, controller) = start_joined().await;
    controller.refuse_menu(MenuError::Refused(MenuRefusal::ClickPending));

    let refused = session.menu(MenuCommand::OpenInventory).await;
    controller.accept_menu();
    let accepted = session.menu(MenuCommand::OpenInventory).await;

    assert_eq!(refused, Err(MenuError::Refused(MenuRefusal::ClickPending)));
    assert_eq!(accepted, Ok(()));
    assert_eq!(
        controller.log(),
        [Performed::Menu(MenuCommand::OpenInventory)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_menu_command_fails_as_any_call_before_the_join_and_after_the_end() {
    let (session, _events, controller) = start().await;
    let before = session.menu(MenuCommand::OpenInventory).await;
    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    controller.fail_actions(SessionError::QueueFull);
    let busy = session.menu(MenuCommand::OpenInventory).await;
    controller.succeed_actions();
    session.disconnect().await;
    let after = session.menu(MenuCommand::OpenInventory).await;

    assert_eq!(before, Err(MenuError::Session(SessionError::NotInWorld)));
    assert_eq!(busy, Err(MenuError::Session(SessionError::QueueFull)));
    assert_eq!(after, Err(MenuError::Session(SessionError::Closed)));
}

#[tokio::test(start_paused = true)]
async fn a_screen_lets_go_of_everything_and_nothing_goes_down_until_it_closes() {
    let (session, mut events, controller) = start_joined().await;
    let screen = ClickGate::new().opened(WindowId::new(1));
    let forward = Input::Key(Key::Forward);
    let left = Input::Mouse(MouseButton::Left);
    for input in [forward, left] {
        assert_eq!(session.perform(GameAction::Press(input)).await, Ok(()));
    }

    assert_eq!(
        controller.emit(SessionEvent::MenuOpened(screen)),
        EmitOutcome::Queued
    );
    let let_go = controller.held();
    assert_eq!(session.perform(GameAction::Press(forward)).await, Ok(()));
    assert_eq!(session.perform(GameAction::HoldUntilUsed).await, Ok(()));
    let while_open = controller.held();
    assert_eq!(
        controller.emit(SessionEvent::MenuClosed(screen)),
        EmitOutcome::Queued
    );
    assert_eq!(session.perform(GameAction::Press(forward)).await, Ok(()));

    assert_eq!(let_go, []);
    assert_eq!(while_open, []);
    assert_eq!(controller.held(), [forward]);
    assert_eq!(
        next(&mut events).await,
        Some(SessionEvent::MenuOpened(screen))
    );
    assert_eq!(
        next(&mut events).await,
        Some(SessionEvent::MenuClosed(screen))
    );
}

#[tokio::test(start_paused = true)]
async fn the_bots_own_close_ends_the_screen_and_keys_go_down_again() {
    let (session, _events, controller) = start_joined().await;
    let screen = ClickGate::new().opened(WindowId::new(1));
    let forward = Input::Key(Key::Forward);
    assert_eq!(
        controller.emit(SessionEvent::MenuOpened(screen)),
        EmitOutcome::Queued
    );

    assert_eq!(session.menu(MenuCommand::Close(screen)).await, Ok(()));
    assert_eq!(session.perform(GameAction::Press(forward)).await, Ok(()));

    assert_eq!(controller.held(), [forward]);
}

#[tokio::test(start_paused = true)]
async fn the_other_menu_events_are_delivered_as_emitted() {
    let (_session, mut events, controller) = start_joined().await;
    let mut gate = ClickGate::new();
    let screen = gate.opened(WindowId::new(3));
    let clicked = ClickResult {
        screen,
        slot: Some(0),
        fate: ClickFate::Rejected,
    };
    let emitted = [
        SessionEvent::MenuUpdated(screen),
        SessionEvent::Clicked(clicked),
    ];

    for event in emitted.clone() {
        assert_eq!(controller.emit(event), EmitOutcome::Queued);
    }

    for event in emitted {
        assert_eq!(next(&mut events).await, Some(event));
    }
}

/// A board that shows everyone one line about money.
fn board(money: &str) -> Board {
    let mut board = Board::default();
    board.apply(BoardUpdate::ObjectiveAdded {
        objective: "hud",
        format: NumberFormat::Blank,
    });
    board.apply(BoardUpdate::Slot {
        slot: SidebarSlot::Everyone,
        objective: Some("hud"),
    });
    board.apply(BoardUpdate::Score {
        objective: "hud",
        owner: money,
        score: 1,
        name: None,
        format: None,
    });
    board
}

#[tokio::test(start_paused = true)]
async fn the_sidebar_is_the_one_of_the_board_the_test_showed() {
    let (session, _events, controller) = start_joined().await;
    let money = Label::try_new("Money").unwrap();
    let amount = ValueKind::Amount { mark: None };
    assert_eq!(session.sidebar().await, Ok(Sidebar::not_known()));

    controller.show_board(&board("Money 5M"), "AfkBot1");
    let first = session.sidebar().await.unwrap();
    controller.show_board(&board("Money 7M"), "AfkBot1");
    let second = session.sidebar().await.unwrap();

    let value = |sidebar: &Sidebar| match sidebar.read(&money, amount) {
        ValueRead::Read { value, .. } => value,
        other => panic!("{other:?}"),
    };
    assert_eq!(value(&first), Value::Amount(5_000_000.0));
    assert_eq!(value(&second), Value::Amount(7_000_000.0));
}

#[tokio::test(start_paused = true)]
async fn a_session_out_of_the_world_knows_no_sidebar_and_one_that_ended_answers_nothing() {
    let (session, _events, controller) = start().await;
    controller.show_board(&board("Money 5M"), "AfkBot1");
    assert_eq!(session.sidebar().await, Ok(Sidebar::not_known()));

    assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
    assert_ne!(session.sidebar().await, Ok(Sidebar::not_known()));
    controller.hang();
    assert_eq!(session.sidebar().await, Err(SessionError::TimedOut));
    session.disconnect().await;
    assert_eq!(session.sidebar().await, Err(SessionError::Closed));
}

// --- A bot's live view (Plan.md P18.9) ---

/// A block under the bot's feet, and one of another kind to put there.
const UNDER: BlockPosition = BlockPosition { x: 0, y: 63, z: 0 };
const ORE: StateId = StateId(7);

const fn ask(watch: u64, fates: Vec<(Ticket, Fate)>) -> ViewAsk {
    ViewAsk {
        watch,
        radius: Radius::One,
        anew: false,
        fates,
    }
}

/// Hands `viewer` every message of the watch there is, as somebody who asks twenty times a second
/// for three seconds. How many there were.
async fn told(session: &FakeSession, watch: u64, viewer: &mut Viewer) -> usize {
    let (mut told, mut fates) = (0, Vec::new());
    for _ in 0..60 {
        while let Some(draft) = session.view(ask(watch, fates.split_off(0))).await.unwrap() {
            viewer.take(draft.bytes()).unwrap();
            fates.push((draft.ticket(), Fate::Sent));
            told += 1;
        }
        tokio::time::advance(Duration::from_millis(50)).await;
    }
    told
}

fn under_the_bot(viewer: &Viewer) -> Option<&str> {
    match viewer.block(UNDER) {
        Seen::Block(name) => Some(name.as_str()),
        Seen::Missing | Seen::Air | Seen::Hidden => None,
    }
}

#[tokio::test(start_paused = true)]
async fn a_watch_is_told_the_world_the_test_shows_and_what_changes_of_it() {
    let (session, _events, controller) = start_joined().await;
    let mut viewer = Viewer::new();

    assert_eq!(told(&session, 1, &mut viewer).await, 0, "no world yet");
    controller.show_world(FakeWorld::default());
    assert!(told(&session, 1, &mut viewer).await > 0);
    let rock = fake_state_name(StateId(1));
    assert_eq!(under_the_bot(&viewer), Some(rock.as_str()));

    controller.show_world(FakeWorld::default().with(UNDER, Block::State(ORE)));
    told(&session, 1, &mut viewer).await;
    let ore = fake_state_name(ORE);
    assert_eq!(under_the_bot(&viewer), Some(ore.as_str()));
    assert_eq!(controller.log(), [], "a look changes nothing");
}

/// As the port says: what fails may have made a message that's lost, and another watch begins
/// with a picture of its own.
#[tokio::test(start_paused = true)]
async fn a_view_that_fails_loses_its_message_and_another_watch_begins_anew() {
    let (session, _events, controller) = start_joined().await;
    controller.show_world(FakeWorld::default());

    controller.fail_view(SessionError::TimedOut);
    let failed = session.view(ask(1, Vec::new())).await;
    controller.succeed_view();
    let second = session.view(ask(1, Vec::new())).await.unwrap().unwrap();
    let anew = session.view(ask(2, Vec::new())).await.unwrap().unwrap();

    assert_eq!(failed.unwrap_err(), SessionError::TimedOut);
    assert_ne!(second.place(), 0, "the first of its picture was lost");
    assert_eq!(anew.place(), 0);
    assert_ne!(anew.picture(), second.picture());
    let watches: Vec<u64> = controller.asks().iter().map(|ask| ask.watch).collect();
    assert_eq!(watches, [1, 1, 2]);
}

/// As in fleet-mc: nothing is told, and what's said of the last messages is heard.
#[tokio::test(start_paused = true)]
async fn a_bot_in_no_world_hears_what_became_of_the_messages() {
    let (session, _events, controller) = start_joined().await;
    controller.show_world(FakeWorld::default());
    let mut viewer = Viewer::new();
    let mut fates = Vec::new();
    while let Some(draft) = session.view(ask(1, Vec::new())).await.unwrap() {
        viewer.take(draft.bytes()).unwrap();
        fates.push((draft.ticket(), Fate::Sent));
    }
    assert_eq!(fates.len(), MAX_IN_FLIGHT);

    controller.leave_world();
    assert!(session.view(ask(1, fates)).await.unwrap().is_none());
    controller.unfreeze();
    controller.show_world(FakeWorld::default().with(UNDER, Block::State(ORE)));
    told(&session, 1, &mut viewer).await;

    assert!(viewer.is_whole());
    let ore = fake_state_name(ORE);
    assert_eq!(under_the_bot(&viewer), Some(ore.as_str()));
}

#[tokio::test(start_paused = true)]
async fn a_view_before_the_join_is_answered_and_one_after_the_end_is_not() {
    let (session, _events, controller) = start().await;
    controller.show_world(FakeWorld::default());
    controller.delay_view(Duration::from_secs(1));

    let asked = Instant::now();
    let before = session.view(ask(1, Vec::new())).await;
    assert_eq!(asked.elapsed(), Duration::from_secs(1));
    session.disconnect().await;
    let after = session.view(ask(1, Vec::new())).await;

    assert!(before.unwrap().is_none());
    assert_eq!(after.unwrap_err(), SessionError::Closed);
}
