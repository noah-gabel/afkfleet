//! [`FakeSession`], [`FakeEvents`] and the test's [`SessionController`]: one
//! fake Minecraft session, shared between the code under test and the test.

use core::future::Future;
use core::time::Duration;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use chrono::{DateTime, Utc};
use fleet_core::chat::ChatMessage;
use fleet_core::hud::{Board, Sidebar};
use fleet_core::live::{LiveFacts, LiveParts, LiveSlot};
use fleet_core::live_view::{Draft, ViewAsk};
use fleet_core::mc::{
    Game, Guards, Liveness, MenuCommand, MenuError, Observation, SessionError, SessionEvent,
    SessionEvents, SessionHandle,
};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::menu::{MenuRefusal, Screen, ScreenId};
use fleet_core::script::{BotFacts, Input, MouseButton, Snapshot};
use tokio::sync::Notify;

use super::view::{FakeView, FakeWorld};

/// Something the code under test did in a session, in the order it happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Performed {
    /// [`SessionHandle::perform`] ran this action.
    Action(GameAction),
    /// [`SessionHandle::send_chat`] sent this message.
    Chat(ChatMessage),
    /// [`SessionHandle::respawn`] ran.
    Respawn,
    /// [`SessionHandle::observe`] took a snapshot.
    Observed,
    /// [`SessionHandle::set_guards`] set these.
    Guards(Guards),
    /// [`SessionHandle::menu`] carried this out. A command the test made
    /// it refuse isn't logged: nothing was sent.
    Menu(MenuCommand),
    /// [`SessionHandle::disconnect`] tore the session down. It's logged once,
    /// however often it's called.
    Disconnect,
}

/// What [`SessionController::emit`] did with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitOutcome {
    /// The event is queued for [`SessionEvents::next`].
    Queued,
    /// The queue was full, so the chat event was dropped and counted
    /// ([`SessionController::dropped_chat`]). Only chat is ever dropped.
    ChatDropped,
    /// A `Died` before the last one was answered with a confirmed respawn:
    /// dropped, as fleet-mc drops azalea's double death report (ADR-0008 §4).
    DuplicateDeath,
    /// A `Respawned` no respawn asked for: a death the code under test took
    /// and a [`SessionHandle::respawn`] since (ADR-0020, S22). Dropped.
    UnrequestedRespawn,
    /// The session already ended with a terminal event, or was torn down, so
    /// no more events are delivered.
    SessionEnded,
}

/// What came of a press that holds an input down ([`SessionController::presses`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressOutcome {
    /// The input went down.
    WentDown,
    /// It was down already: the input was pressed twice.
    WasDown,
    /// A screen was open, so nothing went down.
    BehindAScreen,
}

/// The state one fake session shares between its handle, its events and the
/// test's controller.
#[derive(Debug)]
struct Shared {
    /// How many events the queue holds before chat is dropped.
    capacity: usize,
    state: Mutex<State>,
    /// Wakes the one [`FakeEvents`] when an event is queued or the session is
    /// torn down. `notify_one` keeps a permit when nobody waits yet, so no
    /// wake-up is lost between checking the queue and waiting.
    events_ready: Notify,
    /// Wakes every call that waits as a proxy moves the bot.
    moved: Notify,
    /// When the session began, for the view's time.
    begun: Instant,
}

#[derive(Debug, Default)]
struct State {
    queue: VecDeque<SessionEvent>,
    phase: Phase,
    death: Death,
    /// Respawns asked for are confirmed only once this is false again.
    withholding: bool,
    hung: bool,
    failing_actions: Option<SessionError>,
    failing_performs: Option<SessionError>,
    failing_chat: Option<SessionError>,
    failing_respawn: Option<SessionError>,
    /// How long [`SessionHandle::disconnect`] takes after it has closed the
    /// session.
    disconnect_delay: Duration,
    /// How long [`SessionHandle::observe`] takes before it answers.
    observe_delay: Duration,
    /// How long a snapshot is on its way after it was taken.
    answer_delay: Duration,
    /// How long an action is on its way before [`SessionHandle::perform`]
    /// carries it out.
    perform_delay: Duration,
    /// How long the answer to an action is on its way after it was carried
    /// out.
    performed_delay: Duration,
    /// How long a chat message waits in [`SessionHandle::send_chat`] before
    /// it's sent.
    chat_delay: Duration,
    frozen_tick: Option<Instant>,
    /// When the bot was last in a world, while it's in none.
    frozen_world: Option<Instant>,
    frozen_packet: Option<Instant>,
    dropped_chat: u64,
    log: Vec<Performed>,
    /// The hotbar slot in the bot's hand, once the test showed one or the
    /// code under test selected one.
    hand: Option<HotbarSlot>,
    /// The slot the code under test selected last, whatever the server did
    /// since.
    chosen: Option<HotbarSlot>,
    /// The slot each chat message that was sent was meant for, in order.
    meant: Vec<Option<HotbarSlot>>,
    /// How often a proxy has moved the bot to another server.
    moves: u32,
    /// What [`SessionHandle::observe`] answers with, once the test has
    /// shown the session something.
    shown: Option<Observation>,
    /// The keys and buttons a scripted mode holds down, in the order they
    /// went down.
    held: Vec<Input>,
    /// What came of every press that holds an input, in order.
    presses: Vec<(Input, PressOutcome)>,
    /// A screen is open: from a `MenuOpened` the test emitted to its
    /// `MenuClosed`, or to a `MenuCommand::Close` the code under test sent.
    /// Nothing goes down meanwhile, as in fleet-mc (M8).
    screen_open: bool,
    /// What [`SessionHandle::menu`] answers with instead of carrying a
    /// command out, until the test lets it again.
    refusing_menu: Option<MenuError>,
    /// The server's screen, once the test opened one with
    /// [`SessionController::open_screen`].
    server: ServerScreen,
    /// The bot's own inventory as its next [`MenuCommand::OpenInventory`]
    /// opens it, once the test said so.
    inventory: Option<Box<Screen>>,
    /// How often [`SessionHandle::observe`] was asked.
    asked: u64,
    /// What is known of the bot, for [`SessionHandle::facts`].
    facts: LiveFacts,
    failing_facts: Option<SessionError>,
    /// How long [`SessionHandle::facts`] takes before it answers.
    facts_delay: Duration,
    /// The parts each [`SessionHandle::facts`] was asked for.
    looks: Vec<LiveParts>,
    /// What [`SessionHandle::sidebar`] answers with.
    sidebar: Sidebar,
    /// What [`SessionHandle::view`] looks at.
    view: FakeView,
    failing_view: Option<SessionError>,
    /// How long [`SessionHandle::view`] takes before it answers.
    view_delay: Duration,
    /// Every [`SessionHandle::view`] so far.
    asks: Vec<ViewAsk>,
}

/// The server's screen as [`SessionController::open_screen`] keeps it: what
/// the session shows, what it reports and what it takes agree, as in
/// fleet-mc.
#[derive(Debug, Default)]
enum ServerScreen {
    /// The test opened none this way: it says itself what the session shows
    /// and reports.
    #[default]
    Unset,
    /// None is open now.
    Closed,
    /// This one is.
    Open(Box<Screen>),
}

/// Where a session is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    /// Started, but `Joined` hasn't been emitted yet.
    #[default]
    Starting,
    /// `Joined` was emitted: the bot is in a world, and calls run.
    InWorld,
    /// A terminal event was emitted.
    Ended,
    /// [`SessionHandle::disconnect`] tore the session down.
    TornDown,
}

/// The death the session reported, as fleet-mc's bridge keeps it
/// (ADR-0020, S22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Death {
    /// None since the last confirmed respawn.
    #[default]
    None,
    /// `Died` is queued and not yet read.
    Queued,
    /// `Died` was read; `requested` once a respawn was asked for since.
    Read {
        /// Whether a respawn was asked for since.
        requested: bool,
    },
}

/// What [`FakeEvents::next`] finds when it looks.
enum Next {
    Event(SessionEvent),
    End,
    Wait,
}

impl State {
    /// A respawn was asked for: it counts only after its `Died` was read,
    /// and is confirmed at once unless held back. Returns whether it queued
    /// `Respawned`.
    fn respawn_asked(&mut self) -> bool {
        if let Death::Read { .. } = self.death {
            self.death = Death::Read { requested: true };
        }
        self.confirm()
    }

    /// Queues `Respawned` for a respawn asked for, unless held back or the
    /// session ended. Returns whether it did.
    fn confirm(&mut self) -> bool {
        let ended = matches!(self.phase, Phase::Ended | Phase::TornDown);
        if self.withholding || ended || self.death != (Death::Read { requested: true }) {
            return false;
        }
        self.death = Death::None;
        self.queue.push_back(SessionEvent::Respawned);
        true
    }

    /// Keeps what a scripted mode's `action` holds down, as fleet-mc's
    /// own record of it does: a press of an input that can be held puts it
    /// down, a release lets it go, and a tap holds nothing.
    fn hold(&mut self, action: GameAction) {
        match action {
            GameAction::Press(input) if input.can_be_held() => self.put_down(input),
            GameAction::HoldUntilUsed => self.put_down(Input::Mouse(MouseButton::Right)),
            GameAction::Release(input) => self.held.retain(|held| *held != input),
            GameAction::ReleaseKeys => self.held.retain(|held| matches!(held, Input::Mouse(_))),
            GameAction::ReleaseAll => self.held.clear(),
            _ => {}
        }
    }

    /// The bot has the hotbar slot `slot` in its hand now, and what the session
    /// shows says so too. Its live facts don't yet: fleet-mc's tell a slot once
    /// it was named to or by the server, and a selected one is named in the
    /// next game tick.
    fn selects(&mut self, slot: HotbarSlot) {
        self.hand = Some(slot);
        if let Some(shown) = &mut self.shown {
            let bot = BotFacts {
                selected: slot,
                ..shown.facts.bot().clone()
            };
            let entities = shown.facts.entities().to_vec();
            shown.facts = Snapshot::new(bot, entities, shown.facts.blocks().clone());
        }
    }

    /// The server puts the bot on the hotbar slot `slot`: what the session
    /// shows and knows of it says so too.
    fn is_put_on(&mut self, slot: HotbarSlot) {
        self.selects(slot);
        if self.facts.held().is_some() {
            let facts = core::mem::take(&mut self.facts);
            let slots: Vec<_> = LiveSlot::all()
                .map(|at| (at, facts.slot(at).clone()))
                .collect();
            self.facts = facts.with_known_slots(slot, slots);
        }
    }

    /// Puts `input` down, unless a screen is open, and notes what came of the
    /// press.
    fn put_down(&mut self, input: Input) {
        let outcome = if self.screen_open {
            PressOutcome::BehindAScreen
        } else if self.held.contains(&input) {
            PressOutcome::WasDown
        } else {
            self.held.push(input);
            PressOutcome::WentDown
        };
        self.presses.push((input, outcome));
    }

    /// The server's screen that's open, if the test opened it whole.
    const fn server_screen(&self) -> Option<&Screen> {
        match &self.server {
            ServerScreen::Open(screen) => Some(screen),
            ServerScreen::Closed | ServerScreen::Unset => None,
        }
    }

    /// The bot opens its own inventory, if the test said what that is, as
    /// fleet-mc's gate and session do: not over another screen, and with the
    /// let-go and the `MenuOpened` of any opening. Returns whether it opened.
    fn open_inventory(&mut self) -> Result<bool, MenuRefusal> {
        let Some(own) = self.inventory.take() else {
            return Ok(false);
        };
        if self.server_screen().is_some() {
            return Err(MenuRefusal::ScreenOpen);
        }
        self.queue.push_back(SessionEvent::MenuOpened(own.id()));
        self.server = ServerScreen::Open(own);
        self.held.clear();
        self.screen_open = true;
        Ok(true)
    }

    /// Ends the server's screen that's open, and queues its `MenuClosed`.
    /// Returns whether there was one.
    fn end_screen(&mut self) -> bool {
        let Some(screen) = self.server_screen().map(Screen::id) else {
            return false;
        };
        self.server = ServerScreen::Closed;
        self.screen_open = false;
        self.queue.push_back(SessionEvent::MenuClosed(screen));
        true
    }

    /// Whether the bot may close `screen`, as fleet-mc's gate answers: only
    /// the one that's open.
    fn may_close(&self, screen: ScreenId) -> Result<(), MenuRefusal> {
        match &self.server {
            ServerScreen::Unset => Ok(()),
            ServerScreen::Closed => Err(MenuRefusal::NoMenu),
            ServerScreen::Open(open) if open.id() == screen => Ok(()),
            ServerScreen::Open(_) => Err(MenuRefusal::ScreenChanged),
        }
    }

    /// Whether a handle call runs now, and the error it fails with if not.
    fn ready(&self) -> Result<(), SessionError> {
        // A torn-down session answers at once, even when it hung: fleet-mc
        // has abandoned the thread by then.
        if self.hung && self.phase != Phase::TornDown {
            return Err(SessionError::TimedOut);
        }
        match self.phase {
            Phase::Starting => Err(SessionError::NotInWorld),
            Phase::InWorld => Ok(()),
            Phase::Ended | Phase::TornDown => Err(SessionError::Closed),
        }
    }

    /// The game the session is in.
    const fn game(&self) -> Game {
        Game::new(self.moves)
    }

    /// Whether a call that's for `game` runs now: as [`ready`](Self::ready), and
    /// in that game alone.
    fn ready_in(&self, game: Game) -> Result<(), SessionError> {
        self.ready()?;
        if self.game() == game {
            Ok(())
        } else {
            Err(SessionError::NotInWorld)
        }
    }
}

impl State {
    /// `parts` of what's known of the bot. One that isn't in a world yet
    /// knows nothing, which is an answer (the port's contract).
    fn facts(&self, parts: LiveParts) -> Result<LiveFacts, SessionError> {
        match (self.ready(), self.failing_facts) {
            (Err(SessionError::NotInWorld), _) => Ok(LiveFacts::new()),
            (Err(error), _) | (Ok(()), Some(error)) => Err(error),
            (Ok(()), None) => Ok(self.facts.only(parts)),
        }
    }

    /// The sidebar the test showed. A bot that isn't in a world yet knows of
    /// none, which is an answer (the port's contract).
    fn sidebar(&self) -> Result<Sidebar, SessionError> {
        match self.ready() {
            Err(SessionError::NotInWorld) => Ok(Sidebar::not_known()),
            Err(error) => Err(error),
            Ok(()) => Ok(self.sidebar.clone()),
        }
    }

    /// The next message of the live view. One that's made while the view fails is lost on its
    /// way, as in fleet-mc.
    fn view(&mut self, ask: &ViewAsk, now: DateTime<Utc>) -> Result<Option<Draft>, SessionError> {
        match self.ready() {
            Err(SessionError::NotInWorld) => return Ok(None),
            ready => ready?,
        }
        let made = self.view.next(ask, now, self.frozen_world.is_some());
        self.failing_view.map_or(Ok(made), Err)
    }
}

impl Shared {
    fn new(capacity: usize) -> Self {
        Self {
            capacity,
            state: Mutex::new(State::default()),
            events_ready: Notify::new(),
            moved: Notify::new(),
            begun: now(),
        }
    }

    /// The time a view is made at, on tokio's clock.
    fn time(&self) -> DateTime<Utc> {
        let since = now().saturating_duration_since(self.begun);
        fleet_core::time::add(DateTime::UNIX_EPOCH, since)
    }

    /// Locks the state. A test that panicked while holding the lock leaves
    /// consistent data behind, so a poisoned lock is used as it is.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs one handle call: checks that the session can take it, then logs
    /// it. A respawn asked for after its `Died` was read is confirmed, as a
    /// cooperative server would, unless confirmations are held back.
    fn run(&self, call: Performed) -> Result<(), SessionError> {
        let confirmed = {
            let mut state = self.lock();
            state.ready()?;
            if let (Performed::Action(_) | Performed::Guards(_), Some(error)) =
                (&call, state.failing_actions)
            {
                return Err(error);
            }
            if let (Performed::Action(_), Some(error)) = (&call, state.failing_performs) {
                return Err(error);
            }
            if let (Performed::Chat(_), Some(error)) = (&call, state.failing_chat) {
                return Err(error);
            }
            if let (Performed::Respawn, Some(error)) = (&call, state.failing_respawn) {
                return Err(error);
            }
            let respawn = matches!(call, Performed::Respawn);
            if let Performed::Action(action) = &call {
                state.hold(*action);
                if let GameAction::SelectHotbarSlot { slot } = action {
                    state.chosen = Some(*slot);
                    state.selects(*slot);
                }
            }
            state.log.push(call);
            respawn && state.respawn_asked()
        };
        if confirmed {
            self.events_ready.notify_one();
        }
        Ok(())
    }

    /// Runs one [`SessionHandle::send_chat_in`] call: a message for another game
    /// isn't sent, nor one meant for another slot than the one in the bot's hand
    /// once the code under test selected one, as in fleet-mc.
    fn chat(
        &self,
        game: Game,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> Result<(), SessionError> {
        {
            let state = self.lock();
            state.ready_in(game)?;
            if state.failing_chat.is_none()
                && state.chosen.is_some()
                && let (Some(meant), Some(hand)) = (meant, state.hand)
                && meant != hand
            {
                return Err(SessionError::AnotherSlot);
            }
        }
        self.run(Performed::Chat(message))?;
        self.lock().meant.push(meant);
        Ok(())
    }

    /// A call's wait of `delay` on tokio's clock. One that's for `game` waits no
    /// longer than that game lasts, as in fleet-mc.
    async fn wait(&self, delay: Duration, game: Option<Game>) {
        if delay.is_zero() {
            return;
        }
        let over = async {
            loop {
                // Made before the look at the game, so that no move is missed.
                let moved = self.moved.notified();
                if game.is_some_and(|game| self.lock().game() != game) {
                    return;
                }
                moved.await;
            }
        };
        let _ = tokio::time::timeout(delay, over).await;
    }

    /// Takes a snapshot: checks that the session can answer, logs it, and
    /// answers with what the test last showed. A session shown nothing
    /// has a bot that isn't placed in its world yet.
    fn observe(&self) -> Result<Observation, SessionError> {
        let mut state = self.lock();
        state.asked = state.asked.saturating_add(1);
        state.ready()?;
        if let Some(error) = state.failing_actions {
            return Err(error);
        }
        let mut seen = state.shown.clone().ok_or(SessionError::NotInWorld)?;
        if !matches!(state.server, ServerScreen::Unset) {
            seen.menu.screen = state.server_screen().cloned();
        }
        state.log.push(Performed::Observed);
        Ok(seen)
    }

    /// Runs one [`SessionHandle::menu`] call: checks that the session can
    /// take it, answers with the refusal the test set, or logs it.
    fn menu(&self, command: MenuCommand) -> Result<(), MenuError> {
        let mut state = self.lock();
        state.ready()?;
        if let Some(error) = state.failing_actions {
            return Err(error.into());
        }
        if let Some(refusal) = state.refusing_menu {
            return Err(refusal);
        }
        // The bot's own close ends the screen, as fleet-mc's does: keys go
        // down again, and a screen opened whole is reported as closed.
        let reported = match &command {
            MenuCommand::Close(screen) => {
                state.may_close(*screen)?;
                state.screen_open = false;
                state.end_screen()
            }
            MenuCommand::OpenInventory => state.open_inventory()?,
            MenuCommand::Act(_) | MenuCommand::AnswerSign { .. } => false,
        };
        state.log.push(Performed::Menu(command));
        drop(state);
        if reported {
            self.events_ready.notify_one();
        }
        Ok(())
    }

    /// Tears the session down and returns how long the teardown still takes.
    fn tear_down(&self) -> Duration {
        let delay = {
            let mut state = self.lock();
            if state.phase != Phase::TornDown {
                state.phase = Phase::TornDown;
                state.held.clear();
                state.queue.clear();
                state.log.push(Performed::Disconnect);
            }
            state.disconnect_delay
        };
        self.events_ready.notify_one();
        delay
    }

    fn next(&self) -> Next {
        let mut state = self.lock();
        if state.phase == Phase::TornDown {
            return Next::End;
        }
        match state.queue.pop_front() {
            Some(SessionEvent::Died) => {
                if state.death == Death::Queued {
                    state.death = Death::Read { requested: false };
                }
                Next::Event(SessionEvent::Died)
            }
            Some(event) => Next::Event(event),
            None if state.phase == Phase::Ended => Next::End,
            None => Next::Wait,
        }
    }
}

/// Starts a fake session: its handle, its events and the test's controller.
pub(super) fn start(capacity: usize) -> (FakeSession, FakeEvents, SessionController) {
    let shared = Arc::new(Shared::new(capacity));
    (
        FakeSession {
            shared: Arc::clone(&shared),
        },
        FakeEvents {
            shared: Arc::clone(&shared),
        },
        SessionController { shared },
    )
}

/// tokio's clock as a std [`Instant`], so paused test time moves it.
fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

/// The fake [`SessionHandle`] that the code under test holds. Clones control
/// the same session.
///
/// A call fails with [`SessionError::Closed`] once the session is torn down
/// or has ended, with [`SessionError::TimedOut`] while it
/// [hangs](SessionController::hang), and with [`SessionError::NotInWorld`]
/// before `Joined` was emitted. Otherwise it's logged and succeeds.
#[derive(Debug, Clone)]
pub struct FakeSession {
    shared: Arc<Shared>,
}

impl FakeSession {
    /// Performs `action`, in `game` alone if it's for one.
    fn act(
        &self,
        game: Option<Game>,
        action: GameAction,
    ) -> impl Future<Output = Result<(), SessionError>> + Send + use<> {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = shared.lock().perform_delay;
            shared.wait(delay, game).await;
            if let Some(game) = game {
                shared.lock().ready_in(game)?;
            }
            let performed = shared.run(Performed::Action(action));
            let on_its_way = shared.lock().performed_delay;
            if !on_its_way.is_zero() {
                tokio::time::sleep(on_its_way).await;
            }
            performed
        }
    }
}

impl SessionHandle for FakeSession {
    fn perform(&self, action: GameAction) -> impl Future<Output = Result<(), SessionError>> + Send {
        // As in fleet-mc, the one action that waits is for the game it's asked
        // for in.
        let waits = matches!(action, GameAction::SelectHotbarSlot { .. });
        self.act(waits.then(|| self.game()), action)
    }

    fn send_chat(
        &self,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.send_chat_in(self.game(), message, meant)
    }

    fn game(&self) -> Game {
        self.shared.lock().game()
    }

    fn perform_in(
        &self,
        game: Game,
        action: GameAction,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.act(Some(game), action)
    }

    fn send_chat_in(
        &self,
        game: Game,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = shared.lock().chat_delay;
            shared.wait(delay, Some(game)).await;
            shared.chat(game, message, meant)
        }
    }

    fn facts(
        &self,
        parts: LiveParts,
    ) -> impl Future<Output = Result<LiveFacts, SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = {
                let mut state = shared.lock();
                state.looks.push(parts);
                state.facts_delay
            };
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            shared.lock().facts(parts)
        }
    }

    fn sidebar(&self) -> impl Future<Output = Result<Sidebar, SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move { shared.lock().sidebar() }
    }

    fn view(
        &self,
        ask: ViewAsk,
    ) -> impl Future<Output = Result<Option<Draft>, SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = {
                let mut state = shared.lock();
                state.asks.push(ask.clone());
                state.view_delay
            };
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let now = shared.time();
            shared.lock().view(&ask, now)
        }
    }

    fn observe(&self) -> impl Future<Output = Result<Observation, SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = shared.lock().observe_delay;
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let seen = shared.observe();
            let on_its_way = shared.lock().answer_delay;
            if !on_its_way.is_zero() {
                tokio::time::sleep(on_its_way).await;
            }
            seen
        }
    }

    fn set_guards(&self, guards: Guards) -> impl Future<Output = Result<(), SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move { shared.run(Performed::Guards(guards)) }
    }

    fn respawn(&self) -> impl Future<Output = Result<(), SessionError>> + Send {
        let shared = Arc::clone(&self.shared);
        async move { shared.run(Performed::Respawn) }
    }

    fn menu(&self, command: MenuCommand) -> impl Future<Output = Result<(), MenuError>> + Send {
        let shared = Arc::clone(&self.shared);
        // As in fleet-mc: every other command names a screen or an editor, which
        // ends with its game.
        let game = (command == MenuCommand::OpenInventory).then(|| self.game());
        async move {
            if let Some(game) = game {
                shared.lock().ready_in(game)?;
            }
            shared.menu(command)
        }
    }

    fn disconnect(&self) -> impl Future<Output = ()> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            let delay = shared.tear_down();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
        }
    }

    fn liveness(&self) -> Liveness {
        let state = self.shared.lock();
        let now = now();
        let last_tick = state.frozen_tick.map_or(now, |stops| stops.min(now));
        Liveness {
            last_tick,
            // Only a tick can find the bot in a world.
            last_in_world: state.frozen_world.unwrap_or(last_tick),
            last_packet: state.frozen_packet.unwrap_or(now),
        }
    }
}

/// The fake [`SessionEvents`] of one session.
#[derive(Debug)]
pub struct FakeEvents {
    shared: Arc<Shared>,
}

impl SessionEvents for FakeEvents {
    /// Cancel-safe: an event leaves the queue only in the poll that returns
    /// it.
    fn next(&mut self) -> impl Future<Output = Option<SessionEvent>> + Send {
        let shared = Arc::clone(&self.shared);
        async move {
            loop {
                match shared.next() {
                    Next::Event(event) => return Some(event),
                    Next::End => return None,
                    Next::Wait => shared.events_ready.notified().await,
                }
            }
        }
    }
}

/// The test's side of one fake session. Clones control the same session.
#[derive(Debug, Clone)]
pub struct SessionController {
    shared: Arc<Shared>,
}

impl SessionController {
    /// Emits `event` to the session's [`FakeEvents`], keeping the port
    /// contract (see [`EmitOutcome`]).
    ///
    /// `Joined` puts the bot in the world, so handle calls run. A terminal
    /// event (`Disconnected` or `ConnectionFailed`) ends the session: later
    /// calls fail with [`SessionError::Closed`], and
    /// [`next`](SessionEvents::next) returns `None` once it has delivered
    /// the queued events.
    ///
    /// The outcome is `#[must_use]`, so a test can't miss an event that was
    /// dropped or arrived after the session ended.
    #[must_use]
    pub fn emit(&self, event: SessionEvent) -> EmitOutcome {
        let outcome = {
            let mut state = self.shared.lock();
            if matches!(state.phase, Phase::Ended | Phase::TornDown) {
                EmitOutcome::SessionEnded
            } else {
                match event {
                    SessionEvent::Chat(_) if state.queue.len() >= self.shared.capacity => {
                        state.dropped_chat = state.dropped_chat.saturating_add(1);
                        EmitOutcome::ChatDropped
                    }
                    SessionEvent::Died if state.death != Death::None => EmitOutcome::DuplicateDeath,
                    SessionEvent::Respawned => {
                        if state.death == (Death::Read { requested: true }) {
                            state.death = Death::None;
                            state.queue.push_back(SessionEvent::Respawned);
                            EmitOutcome::Queued
                        } else {
                            EmitOutcome::UnrequestedRespawn
                        }
                    }
                    event => {
                        match event {
                            SessionEvent::Joined => state.phase = Phase::InWorld,
                            SessionEvent::Died => state.death = Death::Queued,
                            SessionEvent::Disconnected(_) | SessionEvent::ConnectionFailed(_) => {
                                state.phase = Phase::Ended;
                                state.held.clear();
                            }
                            // As fleet-mc does: a world change lets go of
                            // everything, and a let-go of its own inputs
                            // (ADR-0042, G1, G6).
                            SessionEvent::WorldChanged => state.held.clear(),
                            SessionEvent::LetGo(reason) => {
                                let gone = reason.inputs();
                                state.held.retain(|held| !gone.contains(held));
                            }
                            // A screen lets go of everything, and nothing
                            // goes down while it's open (ADR-0036, M8).
                            SessionEvent::MenuOpened(_) => {
                                state.held.clear();
                                state.screen_open = true;
                            }
                            SessionEvent::MenuClosed(_) => state.screen_open = false,
                            SessionEvent::Chat(_)
                            | SessionEvent::Respawned
                            | SessionEvent::MenuUpdated(_)
                            | SessionEvent::Clicked(_)
                            | SessionEvent::SignOpened(_) => {}
                        }
                        state.queue.push_back(event);
                        EmitOutcome::Queued
                    }
                }
            }
        };
        if outcome == EmitOutcome::Queued {
            self.shared.events_ready.notify_one();
        }
        outcome
    }

    /// Shows the session `observation`: what [`SessionHandle::observe`]
    /// answers with from now on. Before the first, a bot that is in the
    /// world still sees nothing, and `observe` fails with
    /// [`SessionError::NotInWorld`].
    pub fn show(&self, observation: Observation) {
        let mut state = self.shared.lock();
        state.hand = Some(observation.facts.bot().selected);
        state.shown = Some(observation);
    }

    /// Shows the session a bot of which `facts` are known: what
    /// [`SessionHandle::facts`] answers with from now on, the parts it's
    /// asked for alone. Before the first, a bot in its world knows nothing.
    /// The test changes them by showing others: a slot the bot selects isn't
    /// in them by itself, as before fleet-mc named it to the server.
    pub fn show_facts(&self, facts: LiveFacts) {
        let mut state = self.shared.lock();
        state.hand = facts.held().or(state.hand);
        state.facts = facts;
    }

    /// Shows the session the sidebar that `me` sees of `board`: what
    /// [`SessionHandle::sidebar`] answers with from now on. Before the first,
    /// nobody knows of one. A board that a server changes later is shown
    /// again.
    pub fn show_board(&self, board: &Board, me: &str) {
        self.shared.lock().sidebar = board.sidebar(me);
    }

    /// The server puts the bot on the hotbar slot `slot` by itself, as a
    /// plugin that takes a selection back does.
    pub fn server_selects(&self, slot: HotbarSlot) {
        self.shared.lock().is_put_on(slot);
    }

    /// A proxy moves the bot to another of its servers: the session is in its
    /// next game from now on, and whatever was asked for in the one before is
    /// refused with [`SessionError::NotInWorld`], as in fleet-mc: a message or an
    /// action that waits, right now. What the session shows, knows and reports is
    /// the test's to say.
    pub fn moves(&self) {
        {
            let mut state = self.shared.lock();
            state.moves = state.moves.wrapping_add(1);
        }
        self.shared.moved.notify_waiters();
    }

    /// Returns the hotbar slot each chat message that was sent was meant for,
    /// in the order they were sent.
    #[must_use]
    pub fn meant(&self) -> Vec<Option<HotbarSlot>> {
        self.shared.lock().meant.clone()
    }

    /// Makes [`SessionHandle::facts`] fail with `error` until
    /// [`succeed_facts`](Self::succeed_facts). Every other call still works.
    pub fn fail_facts(&self, error: SessionError) {
        self.shared.lock().failing_facts = Some(error);
    }

    /// Lets [`SessionHandle::facts`] succeed again.
    pub fn succeed_facts(&self) {
        self.shared.lock().failing_facts = None;
    }

    /// Makes every later [`SessionHandle::facts`] take `delay` on tokio's
    /// clock before it answers, as a host thread busy with a long job does.
    pub fn delay_facts(&self, delay: Duration) {
        self.shared.lock().facts_delay = delay;
    }

    /// Returns the parts of every look at the bot's live facts
    /// ([`SessionHandle::facts`]) so far, in order, whether the session
    /// answered or not. A look isn't in the [`log`](Self::log): it changes
    /// nothing, and a watched bot has some a second.
    #[must_use]
    pub fn looks(&self) -> Vec<LiveParts> {
        self.shared.lock().looks.clone()
    }

    /// The bot is in `world` from now on, for [`SessionHandle::view`]. Before the first there's
    /// nothing around it to tell.
    pub fn show_world(&self, world: FakeWorld) {
        self.shared.lock().view.show(world);
    }

    /// Makes [`SessionHandle::view`] fail with `error` until
    /// [`succeed_view`](Self::succeed_view). The messages it makes meanwhile are lost.
    pub fn fail_view(&self, error: SessionError) {
        self.shared.lock().failing_view = Some(error);
    }

    /// Lets [`SessionHandle::view`] succeed again.
    pub fn succeed_view(&self) {
        self.shared.lock().failing_view = None;
    }

    /// Makes every later [`SessionHandle::view`] take `delay` on tokio's clock before it answers.
    pub fn delay_view(&self, delay: Duration) {
        self.shared.lock().view_delay = delay;
    }

    /// Returns every [`SessionHandle::view`] so far, in order, whether the session answered or
    /// not. None is in the [`log`](Self::log).
    #[must_use]
    pub fn asks(&self) -> Vec<ViewAsk> {
        self.shared.lock().asks.clone()
    }

    /// Opens `screen` as a server does, with everything that goes with it, as
    /// in fleet-mc: everything held is let go of, nothing goes down while
    /// it's open, [`SessionHandle::observe`] shows it, and its `MenuOpened`
    /// is queued. One that's open is replaced: its `MenuClosed` goes first.
    ///
    /// From then on the session keeps its screen by itself. It ends with
    /// [`close_screen`](Self::close_screen) or with the bot's own close,
    /// which queues its `MenuClosed` too, and a close of any other screen is
    /// refused. So a test may let the server, the bot and the bot's slowness
    /// take any turn, where [`emit`](Self::emit) and [`show`](Self::show)
    /// only say what the test says at that moment. The bot must have been
    /// shown its world first.
    pub fn open_screen(&self, screen: Screen) {
        let opened = SessionEvent::MenuOpened(screen.id());
        {
            let mut state = self.shared.lock();
            state.end_screen();
            state.server = ServerScreen::Open(Box::new(screen));
        }
        // Lets go of everything and queues the opening. A session that has
        // ended has no reader to miss it.
        let _ = self.emit(opened);
    }

    /// Makes the bot's next [`MenuCommand::OpenInventory`] open `inventory`, as
    /// fleet-mc opens the bot's own: from that moment it's open with
    /// everything that goes with it, as after
    /// [`open_screen`](Self::open_screen). Refused while a screen is open.
    /// Without this, the fake takes the command and opens nothing.
    pub fn inventory_opens(&self, inventory: Screen) {
        self.shared.lock().inventory = Some(Box::new(inventory));
    }

    /// Closes the screen that [`open_screen`](Self::open_screen) opened, as a
    /// server does; nothing happens if none is open.
    pub fn close_screen(&self) {
        if self.shared.lock().end_screen() {
            self.shared.events_ready.notify_one();
        }
    }

    /// Returns the screen that [`open_screen`](Self::open_screen) opened, if
    /// it's still open.
    #[must_use]
    pub fn screen(&self) -> Option<ScreenId> {
        self.shared.lock().server_screen().map(Screen::id)
    }

    /// Returns how often the code under test asked what the bot sees
    /// ([`SessionHandle::observe`]), whether the session answered or not.
    #[must_use]
    pub fn asked(&self) -> u64 {
        self.shared.lock().asked
    }

    /// Stops the tick stamp where it is now, as if the session hung. A stamp
    /// that's already frozen stays where it was.
    pub fn freeze_ticks(&self) {
        let mut state = self.shared.lock();
        state.frozen_tick = Some(state.frozen_tick.unwrap_or_else(now));
    }

    /// Makes a session whose ticks are frozen tick once more, now: its thread
    /// got on for one moment. One that ticks, or that hung, stays as it is.
    pub fn tick_once(&self) {
        let mut state = self.shared.lock();
        if !state.hung {
            state.frozen_tick = state.frozen_tick.map(|_| now());
        }
    }

    /// Stops the packet stamp where it is now, as if the server went silent.
    /// A stamp that's already frozen stays where it was.
    pub fn freeze_packets(&self) {
        let mut state = self.shared.lock();
        state.frozen_packet = Some(state.frozen_packet.unwrap_or_else(now));
    }

    /// Takes the bot out of its world from now on, as a server that
    /// configures it anew and gives it no next world: the session goes on
    /// ticking.
    pub fn leave_world(&self) {
        let mut state = self.shared.lock();
        let left = state.frozen_tick.unwrap_or_else(now);
        state.frozen_world = Some(state.frozen_world.unwrap_or(left));
    }

    /// Lets every stamp follow the clock again. A hung session stays frozen.
    pub fn unfreeze(&self) {
        let mut state = self.shared.lock();
        if !state.hung {
            state.frozen_tick = None;
            state.frozen_world = None;
            state.frozen_packet = None;
        }
    }

    /// Makes the session hang for good: both stamps freeze, and every
    /// [`SessionHandle`] call fails with [`SessionError::TimedOut`].
    /// [`SessionHandle::disconnect`] still finishes, as fleet-mc abandons a
    /// hung host thread. Packets that were silent before stay as old as they
    /// were.
    pub fn hang(&self) {
        let mut state = self.shared.lock();
        state.hung = true;
        state.frozen_tick = Some(state.frozen_tick.unwrap_or_else(now));
        state.frozen_packet = Some(state.frozen_packet.unwrap_or_else(now));
    }

    /// Makes the session [`hang`](Self::hang) for good, but tick on for
    /// `quiet` before it stops, without another packet: a server doesn't send
    /// all the time, so a session that hangs last ticked later than it last
    /// heard from the server.
    pub fn hang_after(&self, quiet: Duration) {
        self.hang();
        let mut state = self.shared.lock();
        state.frozen_tick = state
            .frozen_tick
            .map(|now| now.checked_add(quiet).unwrap_or(now));
    }

    /// Makes [`SessionHandle::perform`], [`SessionHandle::set_guards`],
    /// [`SessionHandle::observe`] and [`SessionHandle::menu`] fail with
    /// `error` until
    /// [`succeed_actions`](Self::succeed_actions), as a session whose job
    /// queue is full or that doesn't answer. Chat and respawns still work.
    pub fn fail_actions(&self, error: SessionError) {
        self.shared.lock().failing_actions = Some(error);
    }

    /// Lets [`SessionHandle::perform`] succeed again.
    pub fn succeed_actions(&self) {
        self.shared.lock().failing_actions = None;
    }

    /// Makes [`SessionHandle::perform`] alone fail with `error` until
    /// [`succeed_performs`](Self::succeed_performs): the session still
    /// takes its guards and still says what the bot sees, which
    /// [`fail_actions`](Self::fail_actions) stops too.
    pub fn fail_performs(&self, error: SessionError) {
        self.shared.lock().failing_performs = Some(error);
    }

    /// Lets [`SessionHandle::perform`] succeed again, unless
    /// [`fail_actions`](Self::fail_actions) still holds it.
    pub fn succeed_performs(&self) {
        self.shared.lock().failing_performs = None;
    }

    /// Makes [`SessionHandle::send_chat`] fail with `error` until
    /// [`succeed_chat`](Self::succeed_chat), as when the session can't sign
    /// chat. Actions and respawns still work.
    pub fn fail_chat(&self, error: SessionError) {
        self.shared.lock().failing_chat = Some(error);
    }

    /// Lets [`SessionHandle::send_chat`] succeed again.
    pub fn succeed_chat(&self) {
        self.shared.lock().failing_chat = None;
    }

    /// Makes [`SessionHandle::respawn`] fail with `error` until
    /// [`succeed_respawn`](Self::succeed_respawn). A failed respawn leaves
    /// the bot dead. Actions and chat still work.
    pub fn fail_respawn(&self, error: SessionError) {
        self.shared.lock().failing_respawn = Some(error);
    }

    /// Lets [`SessionHandle::respawn`] succeed again.
    pub fn succeed_respawn(&self) {
        self.shared.lock().failing_respawn = None;
    }

    /// Makes [`SessionHandle::menu`] answer every command with `error`
    /// until [`accept_menu`](Self::accept_menu), as fleet-mc does when the
    /// gate, the guard or the sign desk says no. A session that can't take
    /// the call at all still fails with its [`SessionError`] first.
    pub fn refuse_menu(&self, error: MenuError) {
        self.shared.lock().refusing_menu = Some(error);
    }

    /// Lets [`SessionHandle::menu`] carry commands out again.
    pub fn accept_menu(&self) {
        self.shared.lock().refusing_menu = None;
    }

    /// Holds back the confirmation of every respawn asked for from now on,
    /// as a server that's slow to respawn the bot or ignores the request
    /// (ADR-0020, S23): `respawn()` still succeeds, but no `Respawned`
    /// comes until [`confirm_respawns`](Self::confirm_respawns).
    pub fn withhold_respawns(&self) {
        self.shared.lock().withholding = true;
    }

    /// Confirms respawns again: one asked for while they were held back is
    /// confirmed at once, as a late load would.
    pub fn confirm_respawns(&self) {
        let confirmed = {
            let mut state = self.shared.lock();
            state.withholding = false;
            state.confirm()
        };
        if confirmed {
            self.shared.events_ready.notify_one();
        }
    }

    /// Makes every later [`SessionHandle::disconnect`] slow, the way fleet-mc
    /// closes a session first and then waits for its host thread: the session
    /// is torn down at once (calls fail with [`SessionError::Closed`] and
    /// [`next`](SessionEvents::next) returns `None`), and `disconnect`
    /// returns after `delay` on tokio's clock.
    pub fn delay_disconnect(&self, delay: Duration) {
        self.shared.lock().disconnect_delay = delay;
    }

    /// Makes every later [`SessionHandle::observe`] take `delay` on tokio's
    /// clock before it answers, as a host thread busy with a long job does.
    pub fn delay_observe(&self, delay: Duration) {
        self.shared.lock().observe_delay = delay;
    }

    /// Makes every later [`SessionHandle::observe`] answer `delay` after it
    /// took its snapshot, on tokio's clock, as when the answer is a while on
    /// its way: what the session does in between isn't in it.
    pub fn delay_answer(&self, delay: Duration) {
        self.shared.lock().answer_delay = delay;
    }

    /// Makes every later [`SessionHandle::perform`] carry its action out
    /// `delay` after it was sent, on tokio's clock, as when a press is a while
    /// on its way: what the session does in between comes before it.
    pub fn delay_perform(&self, delay: Duration) {
        self.shared.lock().perform_delay = delay;
    }

    /// Makes every later [`SessionHandle::perform`] answer `delay` after it
    /// carried its action out, on tokio's clock, as when the answer is a while
    /// on its way: what the session does in between comes after the action and
    /// before its answer.
    pub fn delay_performed(&self, delay: Duration) {
        self.shared.lock().performed_delay = delay;
    }

    /// Makes every later [`SessionHandle::send_chat`] send its message `delay`
    /// after it was asked, on tokio's clock, as one that waits for the
    /// server's reply does: what the session does in between comes before it.
    pub fn delay_chat(&self, delay: Duration) {
        self.shared.lock().chat_delay = delay;
    }

    /// Returns what the code under test did in this session, in order.
    #[must_use]
    pub fn log(&self) -> Vec<Performed> {
        self.shared.lock().log.clone()
    }

    /// Returns the keys and buttons a scripted mode holds down in this
    /// session right now, in the order they went down: what its presses
    /// put down and no release, world change, let-go or end of the session
    /// has let go of since.
    #[must_use]
    pub fn held(&self) -> Vec<Input> {
        self.shared.lock().held.clone()
    }

    /// Returns every press that holds an input down (a `Press`, a
    /// `HoldUntilUsed`) with what came of it, in order: whether the input
    /// went down, was down already, or stayed up behind a screen. A press
    /// the session failed isn't among them.
    #[must_use]
    pub fn presses(&self) -> Vec<(Input, PressOutcome)> {
        self.shared.lock().presses.clone()
    }

    /// Returns how many chat events were dropped because the queue was full.
    #[must_use]
    pub fn dropped_chat(&self) -> u64 {
        self.shared.lock().dropped_chat
    }

    /// Returns whether [`SessionHandle::disconnect`] has torn the session
    /// down.
    #[must_use]
    pub fn is_torn_down(&self) -> bool {
        self.shared.lock().phase == Phase::TornDown
    }
}

#[cfg(test)]
mod tests {
    use fleet_core::mc::MenuView;
    use fleet_core::script::menu::{ClickGate, MenuRefusal, ScreenKind, StateId, WindowId};

    use super::*;

    const RIGHT: Input = Input::Mouse(MouseButton::Right);

    /// A chest the server opens in `gate`.
    fn chest(gate: &mut ClickGate) -> Screen {
        let id = gate.opened(WindowId::new(1));
        let kind = ScreenKind::Generic9x3;
        Screen::new(id, StateId::new(1), kind, "Rules", Vec::new(), None)
    }

    /// A session whose bot is in its world and holds the right button, with
    /// its `Joined` read.
    async fn holding() -> (FakeSession, SessionController) {
        let (session, _events, controller) = start(8);
        assert_eq!(controller.emit(SessionEvent::Joined), EmitOutcome::Queued);
        assert_eq!(reported(&controller), [SessionEvent::Joined]);
        controller.show(Observation {
            facts: Snapshot::nowhere(),
            anchor: None,
            menu: MenuView::default(),
        });
        session.perform(GameAction::Press(RIGHT)).await.unwrap();
        (session, controller)
    }

    /// What the session has reported since this was last asked. It never
    /// waits, so an event that's missing fails the test and doesn't hang it.
    fn reported(controller: &SessionController) -> Vec<SessionEvent> {
        controller.shared.lock().queue.drain(..).collect()
    }

    /// The screen the session shows.
    async fn shown(session: &FakeSession) -> Option<ScreenId> {
        let seen = session.observe().await.unwrap();
        seen.menu.screen.map(|screen| screen.id())
    }

    #[tokio::test]
    async fn a_server_that_opens_a_screen_shows_it_reports_it_and_lets_go() {
        let (session, controller) = holding().await;
        let screen = chest(&mut ClickGate::new());

        controller.open_screen(screen.clone());
        session.perform(GameAction::Press(RIGHT)).await.unwrap();

        assert_eq!(controller.held(), [], "nothing goes down meanwhile");
        assert_eq!(controller.screen(), Some(screen.id()));
        assert_eq!(shown(&session).await, Some(screen.id()));
        assert_eq!(
            reported(&controller),
            [SessionEvent::MenuOpened(screen.id())]
        );
    }

    #[tokio::test]
    async fn a_server_that_closes_its_screen_shows_none_and_reports_it_once() {
        let (session, controller) = holding().await;
        let screen = chest(&mut ClickGate::new());
        controller.open_screen(screen.clone());
        reported(&controller);

        controller.close_screen();
        controller.close_screen();
        session.perform(GameAction::Press(RIGHT)).await.unwrap();

        assert_eq!(controller.held(), [RIGHT]);
        assert_eq!(controller.screen(), None);
        assert_eq!(shown(&session).await, None);
        assert_eq!(
            reported(&controller),
            [SessionEvent::MenuClosed(screen.id())]
        );
    }

    #[tokio::test]
    async fn the_bots_own_close_ends_the_servers_screen_and_is_reported() {
        let (session, controller) = holding().await;
        let screen = chest(&mut ClickGate::new());
        controller.open_screen(screen.clone());
        reported(&controller);

        let closed = session.menu(MenuCommand::Close(screen.id())).await;

        assert_eq!(closed, Ok(()));
        assert_eq!(shown(&session).await, None);
        assert_eq!(
            reported(&controller),
            [SessionEvent::MenuClosed(screen.id())]
        );
    }

    /// Only the bot opens its own inventory, and by the time it's told so the
    /// session has let go of everything.
    #[tokio::test]
    async fn the_inventory_the_bot_opens_lets_go_shows_and_is_reported() {
        let (session, controller) = holding().await;
        let own = Screen::new(
            ClickGate::new().opened(WindowId::INVENTORY),
            StateId::new(0),
            ScreenKind::Inventory,
            "",
            Vec::new(),
            None,
        );
        controller.inventory_opens(own.clone());

        let opened = session.menu(MenuCommand::OpenInventory).await;
        let held = controller.held();
        controller.inventory_opens(own.clone());
        let again = session.menu(MenuCommand::OpenInventory).await;

        assert_eq!((opened, held), (Ok(()), Vec::new()));
        assert_eq!(shown(&session).await, Some(own.id()));
        assert_eq!(reported(&controller), [SessionEvent::MenuOpened(own.id())]);
        assert_eq!(again, Err(MenuError::Refused(MenuRefusal::ScreenOpen)));
    }

    /// As fleet-mc's gate answers: a close names the screen it's for.
    #[tokio::test]
    async fn a_close_of_a_screen_that_isnt_open_is_refused_and_changes_nothing() {
        let (session, controller) = holding().await;
        let mut gate = ClickGate::new();
        let first = chest(&mut gate);
        let second = chest(&mut gate);
        controller.open_screen(first.clone());
        controller.open_screen(second.clone());

        let of_the_first = session.menu(MenuCommand::Close(first.id())).await;
        let still_open = controller.screen();
        controller.close_screen();
        let of_none = session.menu(MenuCommand::Close(second.id())).await;

        assert_eq!(
            of_the_first,
            Err(MenuError::Refused(MenuRefusal::ScreenChanged))
        );
        assert_eq!(still_open, Some(second.id()));
        assert_eq!(of_none, Err(MenuError::Refused(MenuRefusal::NoMenu)));
        assert!(
            !controller
                .log()
                .contains(&Performed::Menu(MenuCommand::Close(first.id())))
        );
    }

    /// The second screen takes the first's place: its close comes before the
    /// second's opening.
    #[tokio::test]
    async fn a_second_screen_replaces_the_first() {
        let (session, controller) = holding().await;
        let mut gate = ClickGate::new();
        let first = chest(&mut gate);
        let second = chest(&mut gate);

        controller.open_screen(first.clone());
        controller.open_screen(second.clone());

        assert_eq!(shown(&session).await, Some(second.id()));
        assert_eq!(
            reported(&controller),
            [
                SessionEvent::MenuOpened(first.id()),
                SessionEvent::MenuClosed(first.id()),
                SessionEvent::MenuOpened(second.id()),
            ]
        );
    }

    /// A snapshot is what the session was when it was taken, however long it
    /// takes to arrive.
    #[tokio::test(start_paused = true)]
    async fn an_answer_that_is_on_its_way_doesnt_show_what_came_after_it() {
        let (session, controller) = holding().await;
        let screen = chest(&mut ClickGate::new());
        controller.delay_answer(Duration::from_millis(50));
        let asked = tokio::time::Instant::now();

        let (seen, ()) = tokio::join!(shown(&session), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            controller.open_screen(screen.clone());
        });

        assert_eq!(seen, None);
        assert_eq!(asked.elapsed(), Duration::from_millis(50));
        assert_eq!(shown(&session).await, Some(screen.id()));
    }

    /// The action is carried out at once, and only its answer is late: a screen
    /// in between lets go of what the press put down, before whoever pressed
    /// hears that it did.
    #[tokio::test(start_paused = true)]
    async fn a_press_whose_answer_is_on_its_way_is_down_already() {
        let (session, controller) = holding().await;
        let left = Input::Mouse(MouseButton::Left);
        controller.delay_performed(Duration::from_millis(50));
        let sent = tokio::time::Instant::now();

        let (answer, down) = tokio::join!(session.perform(GameAction::Press(left)), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            let down = controller.held();
            controller.open_screen(chest(&mut ClickGate::new()));
            controller.close_screen();
            down
        });

        assert_eq!(answer, Ok(()));
        assert_eq!(sent.elapsed(), Duration::from_millis(50));
        assert_eq!(down, [RIGHT, left]);
        assert_eq!(controller.held(), []);
    }

    /// The action itself is late: a screen in between lets go of nothing the
    /// press puts down.
    #[tokio::test(start_paused = true)]
    async fn a_press_that_is_on_its_way_goes_down_after_what_came_before_it() {
        let (session, controller) = holding().await;
        let left = Input::Mouse(MouseButton::Left);
        controller.delay_perform(Duration::from_millis(50));
        let sent = tokio::time::Instant::now();

        let (answer, down) = tokio::join!(session.perform(GameAction::Press(left)), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            let down = controller.held();
            controller.open_screen(chest(&mut ClickGate::new()));
            controller.close_screen();
            down
        });

        assert_eq!(answer, Ok(()));
        assert_eq!(sent.elapsed(), Duration::from_millis(50));
        assert_eq!(down, [RIGHT]);
        assert_eq!(controller.held(), [left]);
    }

    /// A message that waits in the session goes out after what came meanwhile.
    #[tokio::test(start_paused = true)]
    async fn a_chat_message_that_waits_is_sent_after_what_came_meanwhile() {
        let (session, controller) = holding().await;
        controller.delay_chat(Duration::from_millis(50));
        let asked = tokio::time::Instant::now();
        let before = controller.log().len();

        let (sent, pressed) = tokio::join!(
            session.send_chat("hello".parse().unwrap(), None),
            session.perform(GameAction::Jump)
        );

        assert_eq!((sent, pressed), (Ok(()), Ok(())));
        assert_eq!(asked.elapsed(), Duration::from_millis(50));
        assert_eq!(
            controller.log().get(before..),
            Some(
                [
                    Performed::Action(GameAction::Jump),
                    Performed::Chat("hello".parse().unwrap())
                ]
                .as_slice()
            )
        );
    }

    /// What came of a press is the session's to know: down, down already, or
    /// nothing behind a screen. A tap and a press it failed aren't among them.
    #[tokio::test]
    async fn every_press_that_holds_an_input_says_what_came_of_it() {
        use PressOutcome::{BehindAScreen, WasDown, WentDown};
        let (session, controller) = holding().await;
        let left = Input::Mouse(MouseButton::Left);

        session.perform(GameAction::HoldUntilUsed).await.unwrap();
        session.perform(GameAction::Tap(left)).await.unwrap();
        controller.open_screen(chest(&mut ClickGate::new()));
        session.perform(GameAction::Press(RIGHT)).await.unwrap();
        controller.close_screen();
        controller.fail_performs(SessionError::QueueFull);
        let failed = session.perform(GameAction::Press(RIGHT)).await;
        controller.succeed_performs();
        session.perform(GameAction::Press(left)).await.unwrap();

        assert_eq!(failed, Err(SessionError::QueueFull));
        assert_eq!(
            controller.presses(),
            [
                (RIGHT, WentDown),
                (RIGHT, WasDown),
                (RIGHT, BehindAScreen),
                (left, WentDown),
            ]
        );
    }

    #[tokio::test]
    async fn every_question_what_the_bot_sees_counts_answered_or_not() {
        let (session, controller) = holding().await;

        let answered = session.observe().await;
        controller.fail_actions(SessionError::QueueFull);
        let busy = session.observe().await;

        assert!(answered.is_ok() && busy.is_err());
        assert_eq!(controller.asked(), 2);
    }
}
