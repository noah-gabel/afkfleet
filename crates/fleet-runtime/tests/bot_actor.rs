//! Component tests for the bot actor (Plan.md P4.2; ADR-0010, ADR-0013),
//! against fleet-testkit's fakes on paused time.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

#[path = "common/bedrock.rs"]
mod bedrock;
mod common;

use core::future::Future;
use core::num::{NonZeroU32, NonZeroUsize};
use core::time::Duration;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use fleet_core::account::Edition;
use fleet_core::bot::{
    BotAccount, BotNotification, BotSnapshot, BotSpec, BotState, DesiredRunState, Effect,
    FailReason, Hangs, PauseReason, Restarts, Transition, UnreadKicks,
};
use fleet_core::chat::{ChatMessage, IncomingChat};
use fleet_core::disconnect::{
    ConflictKind, ConflictTexts, ConnectFailure, DisconnectReason, PermanentKind, Transfer,
};
use fleet_core::id::BotId;
use fleet_core::mc::{
    ConnectError, ConnectParams, CredentialError, GrantedSession, Liveness, MinecraftConnector,
    SessionCredentials, SessionError, SessionEvent, SessionHandle,
};
use fleet_core::mode::{Action, GameAction, HotbarSlot, ModeDefinition, ModeDraft, Schedule, Step};
use fleet_core::resilience::{CircuitBreaker, CircuitPolicy, RetryPolicy};
use fleet_core::time;
use fleet_runtime::{
    ActorExit, BotActor, BotActorParts, BotCommand, BotInbox, ChatBucket, ChatError, ChatTickets,
    CrashedTask, FleetEvent, FleetEventKind, HangNotes, InboxError, RuntimeClock, RuntimeConfig,
    SnapshotOwner,
};
use fleet_testkit::mc::{
    EmitOutcome, FakeConnector, FakeCredentials, FakeEvents, FakeSession, Performed,
    SessionController,
};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rstest::rstest;
use tokio::sync::{broadcast, oneshot, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::Level;

use common::Levels;

// --- Values ---

const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

const fn secs(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

fn n(attempt: u32) -> NonZeroU32 {
    NonZeroU32::new(attempt).unwrap()
}

fn bot_id() -> BotId {
    BOT.parse().unwrap()
}

/// The runtime clock starts here in every test.
fn anchor() -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000, 0).unwrap()
}

fn message(text: &str) -> ChatMessage {
    text.parse().unwrap()
}

fn mode(steps: Vec<Step>) -> ModeDefinition {
    ModeDraft { steps }.validate().unwrap()
}

fn at_start(action: Action) -> Step {
    Step {
        action,
        schedule: Schedule::AtStart,
        probability: 100,
    }
}

fn idle() -> ModeDefinition {
    mode(Vec::new())
}

fn spec(desired: DesiredRunState) -> BotSpec {
    BotSpec {
        id: bot_id(),
        account: BotAccount::Offline("AfkBot1".parse().unwrap()),
        server: "localhost".try_into().unwrap(),
        mode: idle(),
        desired,
        conflict_texts: ConflictTexts::default(),
        chat_rate: fleet_core::chat::ChatRate::default(),
        chat_formats: fleet_core::chat::ChatFormats::default(),
    }
}

fn running() -> BotSpec {
    spec(DesiredRunState::Running)
}

fn stopped() -> BotSpec {
    spec(DesiredRunState::Stopped)
}

/// A Bedrock bot that should run.
fn bedrock() -> BotSpec {
    BotSpec {
        account: BotAccount::Bedrock("018bcfe5-6800-7ddd-8ddd-dddddddddddd".parse().unwrap()),
        ..running()
    }
}

/// The defaults of Appendix A: 5 s to 300 s, stable after 300 s.
fn policy() -> RetryPolicy {
    RetryPolicy::try_new(secs(5), secs(300), secs(300)).unwrap()
}

/// `threshold` failures within 600 s open the breaker for 900 s.
fn circuit(threshold: usize) -> CircuitPolicy {
    CircuitPolicy::try_new(NonZeroUsize::new(threshold).unwrap(), secs(600), secs(900)).unwrap()
}

fn kick(key: &str) -> SessionEvent {
    SessionEvent::Disconnected(DisconnectReason::kicked(Some(key), "Kicked"))
}

fn duplicate_login() -> SessionEvent {
    kick("multiplayer.disconnect.duplicate_login")
}

fn transient_kick() -> SessionEvent {
    kick("multiplayer.disconnect.server_shutdown")
}

const DUPLICATE_LOGIN: BotState = BotState::Paused {
    reason: PauseReason::Conflict {
        kind: ConflictKind::DuplicateLogin,
    },
};

const fn online(since: DateTime<Utc>, attempt: NonZeroU32) -> BotState {
    BotState::Online {
        since,
        attempt,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    }
}

const fn awaiting(attempt: NonZeroU32) -> BotState {
    BotState::AwaitingSession {
        attempt,
        fresh: false,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    }
}

const fn connecting(attempt: NonZeroU32) -> BotState {
    BotState::Connecting {
        attempt,
        auth_retried: false,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    }
}

const fn backoff(attempt: NonZeroU32) -> BotState {
    BotState::Backoff {
        attempt,
        fresh: false,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    }
}

fn emit(controller: &SessionController, event: SessionEvent) {
    assert_eq!(controller.emit(event), EmitOutcome::Queued);
}

// --- Time ---

/// Lets every spawned task run until it waits.
async fn settle() {
    for _ in 0..64 {
        tokio::task::yield_now().await;
    }
}

/// Moves paused time forward by `duration` and lets the tasks run.
async fn advance(duration: Duration) {
    tokio::time::advance(duration).await;
    settle().await;
}

// --- The actor under test ---

/// Where a new bot's actor starts: Stopped, with nothing to do.
fn new_start() -> Transition {
    Transition {
        state: BotState::Stopped,
        effects: Vec::new(),
    }
}

/// What a test sets up before the actor starts.
struct Setup {
    spec: BotSpec,
    config: RuntimeConfig,
    retry: RetryPolicy,
    circuit: CircuitPolicy,
    seed: u64,
    connector: FakeConnector,
    credentials: FakeCredentials,
    /// What the snapshot `watch` holds before the actor starts: the last
    /// snapshot of an actor that crashed, or a new bot's Stopped.
    previous: BotSnapshot,
    /// Where the actor starts.
    start: Transition,
    /// The breaker the actor starts with; a new one if `None`.
    breaker: Option<CircuitBreaker>,
    /// The bot's script slot, which outlives the actor.
    script: fleet_runtime::ScriptSlot,
    /// What a script's hooks are timed by.
    stopwatch: fleet_testkit::stopwatch::ManualStopwatch,
    hangs: HangNotes,
}

impl Setup {
    fn new(spec: BotSpec) -> Self {
        Self {
            spec,
            config: RuntimeConfig::default(),
            retry: policy(),
            circuit: circuit(8),
            seed: 1,
            connector: FakeConnector::new(),
            credentials: FakeCredentials::new(),
            previous: BotSnapshot {
                bot_id: bot_id(),
                state: BotState::Stopped,
                since: anchor(),
                last_disconnect: None,
            },
            start: new_start(),
            breaker: None,
            script: fleet_runtime::ScriptSlot::new(),
            stopwatch: fleet_testkit::stopwatch::ManualStopwatch::standing(),
            hangs: HangNotes::default(),
        }
    }

    /// A Bedrock bot that should run, with `logins` logins waiting for it.
    fn bedrock(logins: usize) -> Self {
        let setup = Self::new(bedrock());
        for _ in 0..logins {
            let login = bedrock::login(Some("AfkBot1"));
            setup.credentials.push_answer(Ok(login.into()));
        }
        setup
    }

    async fn start(self) -> Bot {
        let connector = self.connector.clone();
        self.start_with(connector).await
    }

    /// Starts the actor on `connector`, which may wrap this setup's fake.
    async fn start_with<C: MinecraftConnector>(self, connector: C) -> Bot {
        let clock = RuntimeClock::new(anchor());
        let (events_tx, events) = broadcast::channel(256);
        let snapshot = SnapshotOwner::new(self.previous);
        let (breaker_tx, breaker) = watch::channel(
            self.breaker
                .unwrap_or_else(|| CircuitBreaker::new(self.circuit)),
        );
        let bucket = ChatBucket::new(self.spec.chat_rate);
        let (actor, inbox) = BotActor::new(BotActorParts {
            spec: self.spec,
            connector: Arc::new(connector),
            credentials: Arc::new(self.credentials.clone()),
            retry: self.retry,
            config: self.config,
            clock,
            rng: StdRng::seed_from_u64(self.seed),
            events: events_tx,
            bucket,
            tickets: ChatTickets::new(),
            script: self.script.clone(),
            facts: fleet_runtime::FactsSlot::new(),
            view: fleet_runtime::ViewSlot::new(1),
            programs: fleet_runtime::ScriptPrograms::new(),
            turns: fleet_runtime::ScriptTurns::new(),
            stopwatch: std::sync::Arc::new(self.stopwatch.clone()),
            hangs: self.hangs.clone(),
            snapshot: snapshot.publisher(),
            breaker: breaker_tx,
            start: self.start,
        });
        let cancel = CancellationToken::new();
        let task = tokio::spawn(actor.run(cancel.clone()));
        settle().await;
        Bot {
            connector: self.connector,
            credentials: self.credentials,
            circuit: self.circuit,
            inbox: Some(inbox),
            snapshot,
            breaker,
            events,
            cancel,
            task,
            clock,
        }
    }
}

/// A running actor and the test's handles on it.
struct Bot {
    connector: FakeConnector,
    credentials: FakeCredentials,
    circuit: CircuitPolicy,
    inbox: Option<BotInbox>,
    snapshot: SnapshotOwner,
    breaker: watch::Receiver<CircuitBreaker>,
    events: broadcast::Receiver<FleetEvent>,
    cancel: CancellationToken,
    task: JoinHandle<ActorExit>,
    clock: RuntimeClock,
}

impl Bot {
    /// Starts a bot that should run, joins its first session and forgets
    /// the events so far.
    async fn online(setup: Setup) -> (Self, SessionController) {
        let mut bot = setup.start().await;
        let controller = bot.session(0).await;
        emit(&controller, SessionEvent::Joined);
        settle().await;
        assert!(matches!(bot.state(), BotState::Online { .. }));
        let _ = bot.kinds();
        (bot, controller)
    }

    fn state(&self) -> BotState {
        self.snapshot.borrow().state
    }

    fn last_disconnect(&self) -> Option<DisconnectReason> {
        self.snapshot.borrow().last_disconnect.clone()
    }

    fn connects(&self) -> usize {
        self.connector.connects().len()
    }

    async fn session(&self, index: usize) -> SessionController {
        tokio::time::timeout(secs(1), self.connector.session(index))
            .await
            .expect("the session should have started")
    }

    /// Every event published since the last call, in order.
    fn kinds(&mut self) -> Vec<FleetEventKind> {
        let mut kinds = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            assert_eq!(event.bot_id, bot_id());
            kinds.push(event.kind);
        }
        kinds
    }

    /// The states published since the last call, in order.
    fn states(&mut self) -> Vec<BotState> {
        self.kinds()
            .into_iter()
            .filter_map(|kind| match kind {
                FleetEventKind::StateChanged(snapshot) => Some(snapshot.state),
                _ => None,
            })
            .collect()
    }

    fn inbox(&self) -> &BotInbox {
        self.inbox.as_ref().unwrap()
    }

    async fn send(&self, command: BotCommand) {
        self.inbox().try_send(command).unwrap();
        settle().await;
    }

    async fn update(&self, spec: BotSpec) {
        self.send(BotCommand::UpdateSpec(Box::new(spec))).await;
    }

    async fn chat(&self, text: &str) -> Result<fleet_runtime::ChatTicket, ChatError> {
        let (reply, answer) = oneshot::channel();
        self.send(BotCommand::SendChat {
            message: message(text),
            reply,
        })
        .await;
        answer.await.unwrap()
    }

    async fn exit(self) -> ActorExit {
        tokio::time::timeout(secs(60), self.task)
            .await
            .expect("the actor should have ended")
            .unwrap()
    }
}

// --- The scenarios of P4.2 ---

#[tokio::test(start_paused = true)]
async fn the_happy_path_asks_for_a_session_connects_and_goes_online() {
    let mut bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;

    emit(&controller, SessionEvent::Joined);
    settle().await;

    let since = bot.clock.now();
    assert_eq!(bot.state(), online(since, n(1)));
    assert_eq!(
        bot.states(),
        [awaiting(n(1)), connecting(n(1)), online(since, n(1))]
    );
    let requests = bot.credentials.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].bot_id, bot_id());
    assert!(!requests[0].fresh);
    let connects = bot.connector.connects();
    assert_eq!(connects.len(), 1);
    assert_eq!(connects[0].bot_id, bot_id());
    assert_eq!(connects[0].server, running().server);
    assert_eq!(connects[0].credentials.player_name(), Some("AfkBot1"));
    assert_eq!(connects[0].connect_timeout, secs(30));
    assert_eq!(*bot.breaker.borrow(), CircuitBreaker::new(bot.circuit));
}

#[tokio::test(start_paused = true)]
async fn a_transient_kick_backs_off_then_reconnects_within_the_policy_bounds() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(&controller, transient_kick());
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert!(controller.is_torn_down());
    assert!(matches!(
        bot.last_disconnect(),
        Some(DisconnectReason::Kicked(_))
    ));
    assert_ne!(
        *bot.breaker.borrow(),
        CircuitBreaker::new(bot.circuit),
        "the failure was recorded"
    );
    let (lower, upper) = policy().bounds(n(1));
    advance(lower.checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 1);
    advance(upper.checked_sub(lower).unwrap() + ms(1)).await;
    assert_eq!(bot.connects(), 2);
    assert_eq!(bot.state(), connecting(n(2)));
    assert_eq!(
        bot.states(),
        [backoff(n(1)), awaiting(n(2)), connecting(n(2))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_permanent_kick_fails_the_bot_for_good() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(&controller, kick("multiplayer.disconnect.banned"));
    settle().await;
    advance(secs(3_600)).await;

    let reason = FailReason::Permanent {
        kind: PermanentKind::Banned,
    };
    assert_eq!(bot.state(), BotState::Failed { reason });
    assert_eq!(bot.connects(), 1);
    let kinds = bot.kinds();
    assert!(matches!(
        &kinds[..],
        [
            FleetEventKind::StateChanged(snapshot),
            FleetEventKind::Alert(BotNotification::Failed { reason: alerted }),
        ] if snapshot.state == BotState::Failed { reason } && *alerted == reason
    ));
}

#[tokio::test(start_paused = true)]
async fn a_duplicate_login_pauses_the_bot_and_never_fights_the_human() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(&controller, duplicate_login());
    settle().await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.connects(), 1);
    assert_eq!(
        bot.kinds().last(),
        Some(&FleetEventKind::Alert(BotNotification::Paused {
            reason: PauseReason::Conflict {
                kind: ConflictKind::DuplicateLogin
            }
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_kick_text_on_the_conflict_list_pauses_the_bot() {
    let mut spec = running();
    spec.conflict_texts = ConflictTexts::try_new(&["You logged in from another location"]).unwrap();
    let (bot, controller) = Bot::online(Setup::new(spec)).await;

    emit(
        &controller,
        SessionEvent::Disconnected(DisconnectReason::kicked(
            None,
            "You logged in from another location",
        )),
    );
    settle().await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
}

// --- A Bedrock bot (ADR-0082) ---

/// The same policy has a Java bot back within 10 s.
#[tokio::test(start_paused = true)]
async fn a_bedrock_bot_waits_45_seconds_after_a_lost_connection() {
    let setup = Setup::bedrock(2);
    let (bot, controller) = Bot::online(setup).await;

    emit(
        &controller,
        SessionEvent::Disconnected(DisconnectReason::ConnectionClosed),
    );
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    advance(secs(45).checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 1);
    advance(secs(45) + ms(1)).await;
    assert_eq!(bot.connects(), 2);
}

/// The user's numbers (ADR-0067, part F): five minutes before each try, to the
/// millisecond, and a server that's still away uses one up. There's no fourth.
#[tokio::test(start_paused = true)]
async fn a_bedrock_bot_tries_a_server_that_restarts_three_times_five_minutes_apart() {
    let setup = Setup::bedrock(4);
    let (mut bot, controller) = Bot::online(setup).await;

    emit(&controller, kick("multiplayer.disconnect.server_shutdown"));
    settle().await;
    for connects in 1..=3 {
        assert!(matches!(bot.state(), BotState::Backoff { .. }));
        advance(secs(5 * 60).checked_sub(ms(1)).unwrap()).await;
        assert_eq!(bot.connects(), connects, "it waits its five minutes");
        advance(ms(1)).await;
        assert_eq!(bot.connects(), connects + 1);
        emit(
            &bot.session(connects).await,
            SessionEvent::ConnectionFailed(ConnectFailure::Refused),
        );
        settle().await;
    }
    advance(secs(3_600)).await;

    let reason = FailReason::Kicked;
    assert_eq!(bot.state(), BotState::Failed { reason });
    assert_eq!(bot.connects(), 4);
    let alerts = bot
        .kinds()
        .into_iter()
        .filter(|kind| matches!(kind, FleetEventKind::Alert(_)))
        .collect::<Vec<_>>();
    assert!(
        matches!(
            alerts[..],
            [FleetEventKind::Alert(BotNotification::Failed { reason: alerted })]
                if alerted == reason
        ),
        "{alerts:?}"
    );
}

/// Any other kick stops it at the first.
#[tokio::test(start_paused = true)]
async fn a_kicked_bedrock_bot_stays_off() {
    let setup = Setup::bedrock(1);
    let (bot, controller) = Bot::online(setup).await;

    emit(&controller, kick("multiplayer.disconnect.idling"));
    settle().await;
    advance(secs(3_600)).await;

    let reason = FailReason::Kicked;
    assert_eq!(bot.state(), BotState::Failed { reason });
    assert_eq!(bot.connects(), 1);
    assert_eq!(bot.credentials.requests().len(), 1);
}

/// 30 s at least, since its way leads through the translator. A Java bot keeps
/// what the config says.
#[rstest]
#[case::java_keeps_a_short_time(Edition::Java, 5, 5)]
#[case::java_keeps_a_long_time(Edition::Java, 60, 60)]
#[case::bedrock_gets_30_seconds(Edition::Bedrock, 5, 30)]
#[case::bedrock_keeps_a_long_time(Edition::Bedrock, 60, 60)]
#[tokio::test(start_paused = true)]
async fn only_a_bedrock_bots_time_to_join_grows(
    #[case] edition: Edition,
    #[case] config: u64,
    #[case] expected: u64,
) {
    let mut setup = match edition {
        Edition::Java => Setup::new(running()),
        Edition::Bedrock => Setup::bedrock(1),
    };
    setup.config.connect_timeout = secs(config);

    let bot = setup.start().await;

    let connects = bot.connector.connects();
    assert_eq!(connects[0].connect_timeout, secs(expected));
    // A session that doesn't end itself by then has 30 s more.
    bot.session(0).await.hang();
    tick_seconds(expected + 29).await;
    assert_eq!(bot.state(), connecting(n(1)));
    tick_seconds(1).await;
    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// Whoever mixed them up, no bot joins as a player of the other edition.
#[rstest]
#[case::a_java_session_for_a_bedrock_bot(
    bedrock(),
    SessionCredentials::Offline { username: "AfkBot1".parse().unwrap() }.into()
)]
#[case::a_bedrock_login_for_a_java_bot(running(), bedrock::login(Some("AfkBot1")).into())]
#[tokio::test(start_paused = true)]
async fn a_login_of_the_other_edition_starts_no_session(
    #[case] spec: BotSpec,
    #[case] granted: GrantedSession,
) {
    let setup = Setup::new(spec);
    setup.credentials.push_answer(Ok(granted));

    let bot = setup.start().await;

    assert_eq!(bot.connects(), 0);
    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectFailed {
            failure: ConnectFailure::Other
        })
    );
}

/// An agent that has none yet: the bot asks again, as after any attempt that
/// didn't get it there.
#[tokio::test(start_paused = true)]
async fn without_a_translator_a_bedrock_bot_tries_again_later() {
    let setup = Setup::bedrock(2);
    setup
        .connector
        .push_connect_result(Err(ConnectError::NoTranslator));

    let bot = setup.start().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectFailed {
            failure: ConnectFailure::TranslatorUnavailable
        })
    );
    advance(secs(90)).await;
    assert_eq!(bot.state(), connecting(n(2)));
}

/// The bot stays off such a server by itself, whatever it was told to do, and
/// each Reset by a person tries once.
#[tokio::test(start_paused = true)]
async fn a_server_that_bans_translators_is_tried_once_for_every_reset() {
    let reason = FailReason::Permanent {
        kind: PermanentKind::ServerBansTranslators,
    };
    let bot = Setup::bedrock(3).start().await;

    for connects in 1..=2 {
        let controller = bot.session(connects - 1).await;
        emit(
            &controller,
            SessionEvent::Disconnected(DisconnectReason::ServerBansTranslators),
        );
        settle().await;
        bot.send(BotCommand::Restart).await;
        advance(secs(3_600)).await;

        assert_eq!(bot.state(), BotState::Failed { reason });
        assert_eq!(
            bot.last_disconnect(),
            Some(DisconnectReason::ServerBansTranslators)
        );
        assert_eq!(bot.connects(), connects);
        bot.send(BotCommand::Reset).await;
        assert_eq!(bot.connects(), connects + 1);
    }
}

// --- Kicks that couldn't be read (ADR-0062) ---

fn kick_unread() -> SessionEvent {
    SessionEvent::Disconnected(DisconnectReason::KickUnread)
}

/// The count of a state that has one.
fn unread_kicks(state: BotState) -> u8 {
    match state {
        BotState::AwaitingSession { unread_kicks, .. }
        | BotState::Connecting { unread_kicks, .. }
        | BotState::Online { unread_kicks, .. }
        | BotState::Backoff { unread_kicks, .. } => unread_kicks.get(),
        other => panic!("{other:?} counts no kicks"),
    }
}

/// The user's numbers: five minutes before each attempt, to the
/// millisecond, and no fourth connect.
#[tokio::test(start_paused = true)]
async fn a_kick_that_couldnt_be_read_waits_five_minutes_and_the_third_stops_the_bot() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(&controller, kick_unread());
    settle().await;
    for connects in [1, 2] {
        assert!(matches!(bot.state(), BotState::Backoff { .. }));
        assert_eq!(unread_kicks(bot.state()), u8::try_from(connects).unwrap());
        assert_eq!(bot.last_disconnect(), Some(DisconnectReason::KickUnread));
        advance(secs(5 * 60).checked_sub(ms(1)).unwrap()).await;
        assert_eq!(bot.connects(), connects, "it waits its five minutes");
        advance(ms(1)).await;
        assert_eq!(bot.connects(), connects + 1);
        let controller = bot.session(connects).await;
        emit(&controller, SessionEvent::Joined);
        settle().await;
        emit(&controller, kick_unread());
        settle().await;
    }
    advance(secs(3_600)).await;

    let reason = FailReason::KickUnread;
    assert_eq!(bot.state(), BotState::Failed { reason });
    assert_eq!(bot.connects(), 3);
    assert!(matches!(
        &bot.kinds()[..],
        [
            ..,
            FleetEventKind::StateChanged(snapshot),
            FleetEventKind::Alert(BotNotification::Failed { reason: alerted }),
        ] if snapshot.state == BotState::Failed { reason } && *alerted == reason
    ));
}

#[tokio::test(start_paused = true)]
async fn a_readable_duplicate_login_after_an_unread_kick_pauses_the_bot_at_once() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, kick_unread());
    settle().await;
    advance(secs(5 * 60)).await;
    let controller = bot.session(1).await;

    emit(&controller, duplicate_login());
    settle().await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.connects(), 2);
}

/// The supervisor restarts a crashed actor with `restore()` of its last
/// snapshot: the kicks are still counted, and the wait begins again.
#[tokio::test(start_paused = true)]
async fn a_restarted_actor_still_knows_the_unread_kicks_and_waits_as_long() {
    let (first, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, kick_unread());
    settle().await;
    let last = first.snapshot.borrow().clone();
    first.task.abort();
    let mut setup = Setup::new(running());
    setup.start = fleet_core::bot::restore(
        &last.state,
        anchor(),
        &fleet_core::bot::BotRules::new(Edition::Java, setup.retry, ConflictTexts::default()),
    );
    setup.previous = last;

    let bot = setup.start().await;

    assert_eq!(unread_kicks(bot.state()), 1);
    advance(secs(5 * 60).checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 0);
    advance(ms(1)).await;
    assert_eq!(bot.connects(), 1);
}

/// The breaker's own pause is still held to where it's the longer one.
#[tokio::test(start_paused = true)]
async fn an_open_breaker_holds_a_bot_longer_than_an_unread_kick_does() {
    let mut setup = Setup::new(running());
    setup.circuit = circuit(1);
    let (bot, controller) = Bot::online(setup).await;

    emit(&controller, kick_unread());
    settle().await;
    advance(secs(900).checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 1, "the breaker is still open");
    advance(ms(2)).await;

    assert_eq!(bot.connects(), 2);
}

// --- Sessions that hung (P18.49) ---

/// The hangs of a state that counts them, the newest first.
fn hangs(state: BotState) -> Vec<DateTime<Utc>> {
    match state {
        BotState::AwaitingSession { hangs, .. }
        | BotState::Connecting { hangs, .. }
        | BotState::Online { hangs, .. }
        | BotState::Backoff { hangs, .. } => hangs.times().collect(),
        other => panic!("{other:?} counts no hangs"),
    }
}

/// `state` after hangs at `times`, the oldest first.
fn after_hangs(mut state: BotState, times: &[DateTime<Utc>]) -> BotState {
    if let BotState::AwaitingSession { hangs, .. }
    | BotState::Connecting { hangs, .. }
    | BotState::Online { hangs, .. }
    | BotState::Backoff { hangs, .. } = &mut state
    {
        for &time in times {
            *hangs = hangs.one_more(time).expect("a running bot's hangs");
        }
    }
    state
}

/// Lets the backoff pass and the bot's session `index` join.
async fn back_online(bot: &mut Bot, index: usize) -> SessionController {
    advance(secs(60)).await;
    let controller = bot.session(index).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    controller
}

const KEPT_HANGING: BotState = BotState::Failed {
    reason: FailReason::ConnectionHung,
};

/// The user's rule: the third time within an hour that the watchdog gives
/// the session up, the bot stops, connects no more, and a reset starts it
/// with no hang behind it.
#[rstest]
#[case::the_game_stands_still(SessionController::freeze_ticks, 30)]
#[case::everything_stands_still(SessionController::hang, 30)]
#[case::behind_a_quiet_server(|controller: &SessionController| controller.hang_after(secs(2)), 32)]
#[tokio::test(start_paused = true)]
async fn the_third_hang_within_an_hour_stops_the_bot_until_its_reset(
    #[case] hang: fn(&SessionController),
    #[case] seconds: u64,
) {
    let (mut bot, mut controller) = Bot::online(Setup::new(running())).await;

    for hung in 1..=2 {
        hang(&controller);
        tick_seconds(seconds).await;
        assert!(matches!(bot.state(), BotState::Backoff { .. }));
        assert_eq!(hangs(bot.state()).len(), hung);
        controller = back_online(&mut bot, hung).await;
    }
    hang(&controller);
    tick_seconds(seconds).await;
    assert_eq!(bot.state(), KEPT_HANGING);
    advance(secs(2 * 3_600)).await;

    assert_eq!(bot.state(), KEPT_HANGING);
    assert_eq!(bot.connects(), 3);
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
    assert!(matches!(
        &bot.kinds()[..],
        [
            ..,
            FleetEventKind::StateChanged(snapshot),
            FleetEventKind::Alert(BotNotification::Failed { reason: FailReason::ConnectionHung }),
        ] if snapshot.state == KEPT_HANGING
    ));

    bot.send(BotCommand::Reset).await;

    assert_eq!(bot.connects(), 4);
    assert_eq!(hangs(bot.state()).len(), 0);
}

/// The user's rule: a server that froze or a dead link is no hang, however
/// often it comes.
#[tokio::test(start_paused = true)]
async fn a_server_that_goes_silent_again_and_again_stops_nothing() {
    let (mut bot, mut controller) = Bot::online(Setup::new(running())).await;

    for ended in 1..=6 {
        controller.freeze_packets();
        tick_seconds(30).await;
        assert!(matches!(bot.state(), BotState::Backoff { .. }));
        assert_eq!(
            bot.last_disconnect(),
            Some(DisconnectReason::LivenessTimeout)
        );
        assert_eq!(hangs(bot.state()).len(), 0);
        advance(secs(300)).await;
        controller = back_online(&mut bot, ended).await;
    }
}

/// A server doesn't send all the time, so the last packet of a session that
/// hangs is mostly older than its last tick. However the two timeouts lie, a
/// session that stopped ticking is no silent server.
#[rstest]
#[tokio::test(start_paused = true)]
async fn a_session_that_hangs_behind_a_quiet_server_is_a_hang(
    #[values(1, 2, 7, 29)] quiet: u64,
    #[values(30, 60)] packet_timeout: u64,
) {
    let mut setup = Setup::new(running());
    setup.config.packet_liveness_timeout = secs(packet_timeout);
    let (bot, controller) = Bot::online(setup).await;
    controller.freeze_packets();
    tick_seconds(quiet).await;

    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
}

#[tokio::test(start_paused = true)]
async fn a_shorter_packet_timeout_hides_no_hang() {
    let mut setup = Setup::new(running());
    setup.config.packet_liveness_timeout = secs(10);
    let (bot, controller) = Bot::online(setup).await;
    controller.freeze_packets();
    tick_seconds(9).await;

    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// A server doesn't send all the time, and each of its packets ends the
/// silence before it.
#[tokio::test(start_paused = true)]
async fn a_server_that_is_quiet_again_and_again_is_not_silent() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;

    for _ in 0..4 {
        controller.freeze_packets();
        tick_seconds(20).await;
        controller.unfreeze();
        tick_seconds(1).await;
    }

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.connects(), 1);
}

/// A server that took the bot out of its world and gives it no other, though
/// it goes on sending: the bot comes back by itself, and nothing hung.
#[tokio::test(start_paused = true)]
async fn a_bot_kept_in_no_world_is_brought_back_and_counts_no_hang() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    controller.leave_world();

    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert!(matches!(bot.state(), BotState::Backoff { .. }));
    assert_eq!(hangs(bot.state()).len(), 0);
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::LivenessTimeout)
    );
    back_online(&mut bot, 1).await;
}

#[tokio::test(start_paused = true)]
async fn a_bot_between_two_worlds_for_a_while_stays() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;

    for _ in 0..4 {
        controller.leave_world();
        tick_seconds(20).await;
        controller.unfreeze();
        tick_seconds(1).await;
    }

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_session_that_hangs_in_no_world_is_a_hang() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.leave_world();
    tick_seconds(2).await;

    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// The supervisor restarts a crashed actor with `restore()` of its last
/// snapshot: two hangs are still counted, so the next one stops the bot.
#[tokio::test(start_paused = true)]
async fn a_restarted_actor_still_knows_the_hangs() {
    let (first, _controller) = Bot::online(Setup::new(running())).await;
    let mut last = first.snapshot.borrow().clone();
    first.task.abort();
    last.state = after_hangs(last.state, &[anchor(), anchor()]);
    let mut setup = Setup::new(running());
    setup.start = fleet_core::bot::restore(
        &last.state,
        anchor(),
        &fleet_core::bot::BotRules::new(Edition::Java, setup.retry, ConflictTexts::default()),
    );
    setup.previous = last;
    let mut bot = setup.start().await;

    let controller = back_online(&mut bot, 0).await;
    controller.freeze_ticks();
    tick_seconds(30).await;

    assert_eq!(bot.state(), KEPT_HANGING);
}

#[tokio::test(start_paused = true)]
async fn stopping_during_backoff_stops_at_once_and_never_reconnects() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, transient_kick());
    settle().await;

    bot.update(stopped()).await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.connects(), 1);
    assert_eq!(bot.states(), [backoff(n(1)), BotState::Stopped]);
}

#[tokio::test(start_paused = true)]
async fn a_server_change_while_online_reconnects_to_the_new_server() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    let mut moved = running();
    moved.server = "example.com".try_into().unwrap();

    bot.update(moved.clone()).await;

    assert!(controller.is_torn_down());
    assert_eq!(
        bot.states(),
        [
            BotState::Stopping { restart: false },
            BotState::Stopping { restart: true },
            awaiting(n(1)),
            connecting(n(1)),
        ]
    );
    let connects = bot.connector.connects();
    assert_eq!(connects.len(), 2);
    assert_eq!(connects[1].server, moved.server);
}

#[tokio::test(start_paused = true)]
async fn a_mode_change_while_online_does_not_reconnect() {
    let mut spec = running();
    spec.mode = mode(vec![at_start(Action::Jump)]);
    let (mut bot, controller) = Bot::online(Setup::new(spec.clone())).await;

    spec.mode = mode(vec![at_start(Action::SwingArm)]);
    bot.update(spec).await;

    assert_eq!(
        controller.log(),
        [
            Performed::Action(GameAction::Jump),
            Performed::Action(GameAction::HoldUse { on: false }),
            Performed::Action(GameAction::Sneak { on: false }),
            Performed::Action(GameAction::SwingArm),
        ]
    );
    assert!(!controller.is_torn_down());
    assert_eq!(bot.connects(), 1);
    assert_eq!(bot.states(), []);
}

// --- Starting points (P4.7) ---

/// A snapshot the `watch` held before the actor starts, as a crashed actor
/// left it.
fn previous(state: BotState, since: DateTime<Utc>) -> BotSnapshot {
    BotSnapshot {
        bot_id: bot_id(),
        state,
        since,
        last_disconnect: Some(DisconnectReason::ConnectionClosed),
    }
}

/// `restore()`'s answer for an unstable Online or a Backoff on `attempt`.
fn restored(attempt: NonZeroU32) -> Transition {
    Transition {
        state: backoff(attempt),
        effects: vec![Effect::ScheduleRetry { attempt }],
    }
}

fn earlier(duration: Duration) -> DateTime<Utc> {
    anchor() - chrono::TimeDelta::from_std(duration).unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_restored_bot_backs_off_before_it_connects_again() {
    let mut setup = Setup::new(running());
    setup.previous = previous(online(earlier(secs(60)), n(2)), earlier(secs(60)));
    setup.start = restored(n(2));
    let mut bot = setup.start().await;

    assert_eq!(bot.state(), backoff(n(2)));
    assert_eq!(
        bot.snapshot.borrow().since,
        anchor(),
        "it entered Backoff now"
    );
    assert_eq!(bot.states(), [backoff(n(2))]);
    let (lower, upper) = policy().bounds(n(2));
    advance(lower.checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 0);
    advance(upper.checked_sub(lower).unwrap() + ms(1)).await;
    assert_eq!(bot.connects(), 1);
    assert_eq!(bot.state(), connecting(n(3)));
}

#[tokio::test(start_paused = true)]
async fn a_restored_backoff_waits_out_an_open_breaker() {
    let mut setup = Setup::new(running());
    setup.circuit = circuit(1);
    let mut breaker = CircuitBreaker::new(setup.circuit);
    breaker.record_failure(anchor());
    let until = breaker.open_until().unwrap();
    setup.breaker = Some(breaker);
    setup.previous = previous(backoff(n(1)), earlier(secs(1)));
    setup.start = restored(n(1));
    let bot = setup.start().await;

    advance(time::elapsed(anchor(), until).checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 0, "the breaker is still open");
    advance(ms(2)).await;

    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_last_disconnect_carries_over_to_a_restarted_actor() {
    let mut setup = Setup::new(running());
    setup.previous = previous(online(earlier(secs(60)), n(1)), earlier(secs(60)));
    setup.start = restored(n(1));

    let bot = setup.start().await;

    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectionClosed)
    );
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_start_publishes_nothing_and_keeps_its_since() {
    let mut setup = Setup::new(running());
    setup.previous = previous(DUPLICATE_LOGIN, earlier(secs(100)));
    setup.start = Transition {
        state: DUPLICATE_LOGIN,
        effects: Vec::new(),
    };
    let mut bot = setup.start().await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.snapshot.borrow().since, earlier(secs(100)));
    assert_eq!(bot.kinds(), []);
    assert_eq!(bot.connects(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_sticky_start_publishes_its_state_without_an_alert() {
    let mut setup = Setup::new(running());
    setup.start = Transition {
        state: DUPLICATE_LOGIN,
        effects: Vec::new(),
    };
    let mut bot = setup.start().await;
    advance(secs(3_600)).await;

    assert_eq!(
        bot.kinds(),
        [FleetEventKind::StateChanged(BotSnapshot {
            bot_id: bot_id(),
            state: DUPLICATE_LOGIN,
            since: anchor(),
            last_disconnect: None,
        })]
    );
    assert_eq!(bot.connects(), 0);
    assert_eq!(bot.credentials.requests().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_crash_loop_start_publishes_the_failure_then_its_alert() {
    let failed = BotState::Failed {
        reason: FailReason::CrashLoop,
    };
    let alert = BotNotification::Failed {
        reason: FailReason::CrashLoop,
    };
    let mut setup = Setup::new(running());
    setup.previous = previous(backoff(n(3)), earlier(secs(5)));
    setup.start = Transition {
        state: failed,
        effects: vec![Effect::Notify(alert)],
    };
    let mut bot = setup.start().await;
    advance(secs(3_600)).await;

    let kinds = bot.kinds();
    assert!(
        matches!(
            &kinds[..],
            [FleetEventKind::StateChanged(snapshot), FleetEventKind::Alert(alerted)]
                if snapshot.state == failed && *alerted == alert
        ),
        "{kinds:?}"
    );
    assert_eq!(bot.connects(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_restored_bot_that_should_be_stopped_ends_stopped() {
    let mut setup = Setup::new(stopped());
    setup.previous = previous(online(earlier(secs(60)), n(1)), earlier(secs(60)));
    setup.start = restored(n(1));
    let mut bot = setup.start().await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.states(), [backoff(n(1)), BotState::Stopped]);
    assert_eq!(bot.connects(), 0);
}

// --- Sessions and credentials ---

#[tokio::test(start_paused = true)]
async fn the_mode_runs_and_chat_goes_out_once_online() {
    let mut spec = running();
    spec.mode = mode(vec![
        at_start(Action::Jump),
        at_start(Action::SendChat {
            message: message("hello"),
        }),
    ]);
    let mut bot = Setup::new(spec).start().await;
    let controller = bot.session(0).await;

    emit(&controller, SessionEvent::Joined);
    settle().await;
    let ticket = bot.chat("hi there").await.unwrap();
    settle().await;

    assert_eq!(
        controller.log(),
        [
            Performed::Action(GameAction::Jump),
            Performed::Chat(message("hello")),
            Performed::Chat(message("hi there")),
        ]
    );
    let chat: Vec<_> = bot
        .kinds()
        .into_iter()
        .filter(|kind| !matches!(kind, FleetEventKind::StateChanged(_)))
        .collect();
    assert_eq!(
        chat,
        [
            FleetEventKind::ModeChatSent {
                message: message("hello")
            },
            FleetEventKind::ChatSent { ticket },
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn user_chat_is_refused_until_the_bot_is_online() {
    let bot = Setup::new(running()).start().await;

    assert_eq!(bot.state(), connecting(n(1)));
    assert_eq!(bot.chat("too early").await, Err(ChatError::NotOnline));
}

#[tokio::test(start_paused = true)]
async fn incoming_chat_and_deaths_are_published() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(
        &controller,
        SessionEvent::Chat(IncomingChat::system("Welcome")),
    );
    emit(&controller, SessionEvent::Died);
    settle().await;

    assert_eq!(
        bot.kinds(),
        [
            FleetEventKind::ChatReceived(IncomingChat::system("Welcome")),
            FleetEventKind::Died,
        ]
    );
    assert_eq!(controller.log(), [Performed::Respawn]);
}

// A scripted mode's runner reads a world change and what the session let
// go of (Plan.md P15.14, P15.16). For the bot's lifecycle and a step mode
// they change nothing: the bot stays online, nothing is published, and the
// session is asked for nothing.
#[tokio::test(start_paused = true)]
async fn a_world_change_and_a_let_go_leave_the_bot_as_it_was() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    emit(&controller, SessionEvent::WorldChanged);
    for reason in fleet_core::mc::LetGo::ALL {
        emit(&controller, SessionEvent::LetGo(reason));
    }
    settle().await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.last_disconnect(), None);
    assert_eq!(bot.kinds(), []);
    assert_eq!(controller.log(), []);
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_session_request_that_never_answers_times_out_at_its_bound() {
    let setup = Setup::new(running());
    let limit = setup.config.session_request_timeout;
    setup.credentials.push_never_answer();
    let bot = setup.start().await;

    advance(limit.saturating_sub(ms(1))).await;
    assert_eq!(bot.state(), awaiting(n(1)));
    advance(ms(1)).await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(bot.connects(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_rejected_session_is_retried_once_with_a_fresh_token_then_fails() {
    let mut bot = Setup::new(running()).start().await;
    let first = bot.session(0).await;

    emit(
        &first,
        SessionEvent::Disconnected(DisconnectReason::AuthRejected),
    );
    settle().await;
    let second = bot.session(1).await;
    emit(
        &second,
        SessionEvent::Disconnected(DisconnectReason::AuthRejected),
    );
    settle().await;

    let fresh: Vec<bool> = bot
        .credentials
        .requests()
        .iter()
        .map(|request| request.fresh)
        .collect();
    assert_eq!(fresh, [false, true]);
    assert_eq!(bot.connects(), 2);
    assert_eq!(
        bot.state(),
        BotState::Failed {
            reason: FailReason::Auth
        }
    );
    assert!(bot.states().contains(&BotState::AwaitingSession {
        attempt: n(1),
        fresh: true,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    }));
}

/// U24 (ADR-0020, S1): after a refused login, every request stays fresh
/// through the backoffs until a session arrives, so the server never hands
/// out the cached session it just refused. The fresh session is refused too,
/// which fails the bot: §6 row 5's one fresh token.
#[tokio::test(start_paused = true)]
async fn a_refused_logins_requests_stay_fresh_through_its_backoffs_until_a_grant_arrives() {
    let mut bot = Setup::new(running()).start().await;
    let first = bot.session(0).await;
    bot.credentials
        .push_answer(Err(CredentialError { retryable: true }));
    bot.credentials
        .push_answer(Err(CredentialError { retryable: true }));

    emit(
        &first,
        SessionEvent::Disconnected(DisconnectReason::AuthRejected),
    );
    settle().await;
    // The first and second backoffs wait 5–10 s and 10–20 s.
    advance(ms(10_000)).await;
    advance(ms(20_000)).await;
    let second = bot.session(1).await;
    emit(
        &second,
        SessionEvent::Disconnected(DisconnectReason::AuthRejected),
    );
    settle().await;

    let fresh: Vec<bool> = bot
        .credentials
        .requests()
        .iter()
        .map(|request| request.fresh)
        .collect();
    assert_eq!(fresh, [false, true, true, true]);
    assert_eq!(bot.connects(), 2);
    assert_eq!(
        bot.state(),
        BotState::Failed {
            reason: FailReason::Auth
        }
    );
    let states = bot.states();
    for attempt in [n(1), n(2)] {
        let backoff = BotState::Backoff {
            attempt,
            fresh: true,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        };
        assert!(states.contains(&backoff), "{backoff:?} in {states:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_session_that_cannot_be_issued_fails_the_bot() {
    let setup = Setup::new(running());
    setup
        .credentials
        .push_answer(Err(CredentialError { retryable: false }));
    let bot = setup.start().await;

    assert_eq!(
        bot.state(),
        BotState::Failed {
            reason: FailReason::SessionDenied
        }
    );
    assert_eq!(bot.connects(), 0);
}

#[tokio::test(start_paused = true)]
async fn no_host_thread_backs_off_and_is_recorded() {
    let setup = Setup::new(running());
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    let bot = setup.start().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectFailed {
            failure: ConnectFailure::HostUnavailable
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_connection_that_fails_backs_off_and_is_recorded() {
    let bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;

    emit(
        &controller,
        SessionEvent::ConnectionFailed(ConnectFailure::Refused),
    );
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectFailed {
            failure: ConnectFailure::Refused
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_session_that_is_unavailable_for_now_backs_off() {
    let setup = Setup::new(running());
    setup
        .credentials
        .push_answer(Err(CredentialError { retryable: true }));
    let bot = setup.start().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(bot.connects(), 0);
    assert_eq!(bot.last_disconnect(), None, "no session ended");
}

/// A connector whose `connect` never resolves.
#[derive(Debug, Clone, Copy)]
struct HangingConnector;

impl MinecraftConnector for HangingConnector {
    type Session = FakeSession;
    type Events = FakeEvents;

    fn connect(
        &self,
        _: ConnectParams,
    ) -> impl Future<Output = Result<(Self::Session, Self::Events), ConnectError>> + Send {
        core::future::pending()
    }
}

#[tokio::test(start_paused = true)]
async fn a_connect_that_hangs_times_out_and_backs_off() {
    let bot = Setup::new(running()).start_with(HangingConnector).await;
    assert_eq!(bot.state(), connecting(n(1)));

    advance(ms(29_999)).await;
    assert_eq!(bot.state(), connecting(n(1)));
    advance(ms(1)).await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::ConnectFailed {
            failure: ConnectFailure::TimedOut
        })
    );
}

/// A connector that keeps a clone of every session's handle, so a test can
/// end a session from outside the actor.
#[derive(Debug, Clone, Default)]
struct KeepingConnector {
    fake: FakeConnector,
    handles: Arc<std::sync::Mutex<Vec<FakeSession>>>,
}

impl MinecraftConnector for KeepingConnector {
    type Session = FakeSession;
    type Events = FakeEvents;

    fn connect(
        &self,
        params: ConnectParams,
    ) -> impl Future<Output = Result<(Self::Session, Self::Events), ConnectError>> + Send {
        let connector = self.clone();
        async move {
            let (session, events) = connector.fake.connect(params).await?;
            connector.handles.lock().unwrap().push(session.clone());
            Ok((session, events))
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_session_whose_events_end_without_a_reason_counts_as_a_crash() {
    let connector = KeepingConnector::default();
    let mut setup = Setup::new(running());
    setup.connector = connector.fake.clone();
    let bot = setup.start_with(connector.clone()).await;
    let controller = bot.session(0).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;

    // A teardown the actor didn't start ends the events without a terminal
    // event, as when a session's host thread is gone.
    let handle = connector.handles.lock().unwrap()[0].clone();
    handle.disconnect().await;
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::SessionCrashed)
    );
}

// --- The breaker and the backoff ---

#[tokio::test(start_paused = true)]
async fn an_open_breaker_holds_the_retry_until_its_cool_down_ends() {
    let mut setup = Setup::new(running());
    setup.circuit = circuit(2);
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    let bot = setup.start().await;
    assert_eq!(bot.breaker.borrow().open_until(), None);

    advance(policy().bounds(n(1)).1).await;

    assert_eq!(bot.connects(), 2);
    assert_eq!(bot.state(), backoff(n(2)));
    let until = bot
        .breaker
        .borrow()
        .open_until()
        .expect("the breaker opened");
    let wait = time::elapsed(bot.clock.now(), until);
    assert!(
        wait > policy().bounds(n(2)).1,
        "the cool-down is the later one"
    );
    advance(wait.checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 2);
    advance(ms(2)).await;
    assert_eq!(bot.connects(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_stable_session_records_a_success_and_starts_the_attempts_over() {
    let mut setup = Setup::new(running());
    setup.retry = RetryPolicy::try_new(secs(5), secs(300), secs(60)).unwrap();
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    let bot = setup.start().await;
    assert_ne!(*bot.breaker.borrow(), CircuitBreaker::new(bot.circuit));
    advance(secs(10)).await;
    let controller = bot.session(0).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;
    assert!(matches!(bot.state(), BotState::Online { attempt, .. } if attempt == n(2)));

    advance(secs(60)).await;
    emit(&controller, transient_kick());
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(*bot.breaker.borrow(), CircuitBreaker::new(bot.circuit));
}

/// A seed whose first backoff (the old timer) is due before the second one
/// would be, so a timer that survived a restart would fire early.
const RESTART_SEED: u64 = 3;

#[tokio::test(start_paused = true)]
async fn a_restart_during_backoff_starts_over_and_drops_the_old_timer() {
    let mut rng = StdRng::seed_from_u64(RESTART_SEED);
    let old = policy().delay(n(1), &mut rng);
    let new = policy().delay(n(1), &mut rng);
    assert!(
        old + ms(3) < new,
        "pick a seed whose old timer is due first"
    );
    let mut setup = Setup::new(running());
    setup.seed = RESTART_SEED;
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    setup
        .connector
        .push_connect_result(Err(ConnectError::HostUnavailable));
    let mut bot = setup.start().await;
    advance(ms(1)).await;

    bot.send(BotCommand::Restart).await;

    assert_eq!(bot.connects(), 2);
    assert_eq!(
        bot.states(),
        [
            awaiting(n(1)),
            connecting(n(1)),
            backoff(n(1)),
            BotState::Stopped,
            awaiting(n(1)),
            connecting(n(1)),
            backoff(n(1)),
        ]
    );
    advance(new.checked_sub(ms(1)).unwrap()).await;
    assert_eq!(bot.connects(), 2, "the old timer must not fire");
    advance(ms(2)).await;
    assert_eq!(bot.connects(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_restart_while_waiting_for_a_session_drops_the_old_request() {
    let setup = Setup::new(running());
    let third = setup.config.session_request_timeout / 3;
    setup.credentials.push_never_answer();
    setup.credentials.push_never_answer();
    let bot = setup.start().await;
    advance(third).await;

    bot.send(BotCommand::Restart).await;
    advance(third * 2 + ms(1)).await;

    assert_eq!(bot.credentials.requests().len(), 2);
    assert_eq!(bot.state(), awaiting(n(1)), "the old timeout must not fire");
    advance(third).await;
    assert_eq!(bot.state(), backoff(n(1)));
}

// --- Teardown ---

#[tokio::test(start_paused = true)]
async fn the_bot_is_stopped_only_once_its_teardown_has_finished() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.delay_disconnect(secs(20));

    bot.update(stopped()).await;
    advance(ms(19_999)).await;
    assert_eq!(bot.state(), BotState::Stopping { restart: false });
    advance(ms(1)).await;

    assert_eq!(bot.state(), BotState::Stopped);
}

#[tokio::test(start_paused = true)]
async fn an_old_sessions_slow_teardown_never_ends_a_newer_session() {
    let (bot, old) = Bot::online(Setup::new(running())).await;
    old.delay_disconnect(secs(60));
    emit(&old, transient_kick());
    settle().await;
    advance(policy().bounds(n(1)).1).await;
    let new = bot.session(1).await;
    emit(&new, SessionEvent::Joined);
    settle().await;
    assert!(matches!(bot.state(), BotState::Online { .. }));

    advance(secs(60)).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert!(!new.is_torn_down());
    assert_eq!(bot.connects(), 2);
}

// --- A server that sends the bot elsewhere (ADR-0082) ---

/// Only the Owner and Admins may read the address, and an agent may run on
/// anybody's PC: no line of its log and no span holds a part of it, at any
/// level, only that there was one. The bot connects to no address but its own.
#[tokio::test(start_paused = true)]
async fn where_a_server_sent_the_bot_is_in_no_log_and_never_dialled() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    let sent = DisconnectReason::Transferred(Transfer::read("lobby.example.net", "19133"));

    emit(&controller, SessionEvent::Disconnected(sent.clone()));
    settle().await;
    assert_eq!(bot.last_disconnect(), Some(sent));
    advance(secs(3_600)).await;

    let everything = format!("{levels:?}");
    for part in ["lobby", "example.net", "19133"] {
        assert!(!everything.contains(part), "{part} in {everything}");
    }
    assert_eq!(levels.of("names_an_address=true"), [Level::DEBUG]);
    for connect in bot.connector.connects() {
        assert!(!connect.server.to_string().contains("lobby"));
    }
}

// --- Respawn ---

#[tokio::test(start_paused = true)]
async fn a_failed_respawn_is_retried_every_5_s_until_it_works() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.fail_respawn(SessionError::TimedOut);

    emit(&controller, SessionEvent::Died);
    settle().await;
    advance(secs(5)).await;
    controller.succeed_respawn();
    advance(ms(4_999)).await;
    assert_eq!(controller.log(), []);
    advance(ms(1)).await;

    assert_eq!(controller.log(), [Performed::Respawn]);
    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(levels.of("a respawn failed"), [Level::WARN, Level::DEBUG]);
}

#[tokio::test(start_paused = true)]
async fn twelve_failed_respawns_end_the_session() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.fail_respawn(SessionError::TimedOut);

    emit(&controller, SessionEvent::Died);
    settle().await;
    for _ in 0..10 {
        advance(secs(5)).await;
    }
    advance(ms(4_999)).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    advance(ms(1)).await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(bot.last_disconnect(), Some(DisconnectReason::RespawnFailed));
    assert!(controller.is_torn_down());
}

#[tokio::test(start_paused = true)]
async fn a_respawn_that_finds_the_session_closed_stops_without_a_warning() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.fail_respawn(SessionError::Closed);

    emit(&controller, SessionEvent::Died);
    settle().await;
    advance(secs(120)).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(levels.of("the respawn stops"), [Level::DEBUG]);
    assert!(!levels.any_warning());
}

#[tokio::test(start_paused = true)]
async fn each_death_warns_on_its_first_failed_respawn() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (_bot, controller) = Bot::online(Setup::new(running())).await;
    controller.fail_respawn(SessionError::TimedOut);
    emit(&controller, SessionEvent::Died);
    settle().await;
    advance(secs(5)).await;
    controller.succeed_respawn();
    advance(secs(5)).await;

    controller.fail_respawn(SessionError::TimedOut);
    emit(&controller, SessionEvent::Died);
    settle().await;

    assert_eq!(
        levels.of("a respawn failed"),
        [Level::WARN, Level::DEBUG, Level::WARN]
    );
}

/// The actor no longer trusts `respawn()`'s `Ok`: with no `Respawned` within
/// 5 s it asks again, and that counts as a failure (ADR-0020, S20, S23).
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_respawn_counts_as_a_failure_after_5_s() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.withhold_respawns();

    emit(&controller, SessionEvent::Died);
    settle().await;
    advance(ms(4_999)).await;
    let before = controller.log();
    advance(ms(1)).await;

    assert_eq!(before, [Performed::Respawn]);
    assert_eq!(controller.log(), [Performed::Respawn, Performed::Respawn]);
    assert_eq!(
        levels.of("the server didn't confirm a respawn"),
        [Level::WARN]
    );
    assert!(matches!(bot.state(), BotState::Online { .. }));
}

#[tokio::test(start_paused = true)]
async fn a_confirmation_within_5_s_ends_the_retry() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.withhold_respawns();
    emit(&controller, SessionEvent::Died);
    settle().await;

    advance(secs(2)).await;
    controller.confirm_respawns();
    settle().await;
    advance(secs(120)).await;

    assert_eq!(controller.log(), [Performed::Respawn]);
    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert!(!levels.any_warning());
    assert_eq!(
        levels.of("the server confirmed the respawn"),
        [Level::DEBUG]
    );
}

#[tokio::test(start_paused = true)]
async fn twelve_unconfirmed_respawns_end_the_session_after_60_s() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.withhold_respawns();

    emit(&controller, SessionEvent::Died);
    settle().await;
    // One call every 5 s: at 0, 5, …, 55 s.
    for _ in 0..11 {
        advance(secs(5)).await;
    }
    advance(ms(4_999)).await;
    let still_online = matches!(bot.state(), BotState::Online { .. });
    advance(ms(1)).await;

    assert!(still_online);
    let calls = |log: Vec<Performed>| {
        log.iter()
            .filter(|done| **done == Performed::Respawn)
            .count()
    };
    assert_eq!(calls(controller.log()), 12);
    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(bot.last_disconnect(), Some(DisconnectReason::RespawnFailed));
    assert!(controller.is_torn_down());
}

/// Failed calls and unconfirmed ones count together: three errors, then
/// nine calls the server never confirms, end the session 60 s after the
/// death.
#[tokio::test(start_paused = true)]
async fn failed_and_unconfirmed_calls_count_together() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.withhold_respawns();
    controller.fail_respawn(SessionError::TimedOut);

    emit(&controller, SessionEvent::Died);
    settle().await;
    // Failed calls at 0, 5 and 10 s; unconfirmed ones at 15, 20, …, 55 s.
    advance(secs(5)).await;
    advance(secs(5)).await;
    advance(secs(4)).await;
    controller.succeed_respawn();
    advance(secs(1)).await;
    for _ in 0..8 {
        advance(secs(5)).await;
    }
    advance(ms(4_999)).await;
    let still_online = matches!(bot.state(), BotState::Online { .. });
    advance(ms(1)).await;

    assert!(still_online);
    let calls = |log: Vec<Performed>| {
        log.iter()
            .filter(|done| **done == Performed::Respawn)
            .count()
    };
    assert_eq!(calls(controller.log()), 9);
    assert_eq!(bot.last_disconnect(), Some(DisconnectReason::RespawnFailed));
}

/// A spec running a mode that sends `/home` and jumps on respawn.
fn homing() -> BotSpec {
    let on_respawn = |action| Step {
        action,
        schedule: Schedule::OnRespawn,
        probability: 100,
    };
    BotSpec {
        mode: mode(vec![
            on_respawn(Action::SendChat {
                message: message("/home"),
            }),
            on_respawn(Action::Jump),
        ]),
        ..running()
    }
}

/// A confirmed respawn reaches the runner of its own session only: the next
/// session's runner subscribes afresh and runs no old respawn's steps
/// (ADR-0020, S23).
#[tokio::test(start_paused = true)]
async fn a_new_sessions_runner_never_sees_an_old_respawn() {
    let (bot, old) = Bot::online(Setup::new(homing())).await;
    emit(&old, SessionEvent::Died);
    settle().await;
    let jumped = old.log().contains(&Performed::Action(GameAction::Jump));
    emit(&old, transient_kick());
    settle().await;
    advance(policy().bounds(n(1)).1).await;
    let new = bot.session(1).await;
    emit(&new, SessionEvent::Joined);
    settle().await;

    advance(secs(60)).await;

    assert!(jumped, "the old session ran its steps on respawn");
    assert_eq!(new.log(), [], "the new session's runner ran nothing");
}

/// A bot that dies five times in one instant: the on-respawn steps run each
/// time, the on-respawn chat once (ADR-0020, S24; the user's death-loop
/// rule).
#[tokio::test(start_paused = true)]
async fn a_burst_of_deaths_runs_the_steps_each_time_and_chats_once() {
    let (mut bot, controller) = Bot::online(Setup::new(homing())).await;

    for _ in 0..5 {
        emit(&controller, SessionEvent::Died);
        settle().await;
    }
    advance(secs(10)).await;

    let log = controller.log();
    let count = |done: &Performed| log.iter().filter(|logged| *logged == done).count();
    assert_eq!(count(&Performed::Respawn), 5);
    assert_eq!(count(&Performed::Action(GameAction::Jump)), 5);
    assert_eq!(count(&Performed::Chat(message("/home"))), 1);
    let sent: Vec<_> = bot
        .kinds()
        .into_iter()
        .filter(|kind| matches!(kind, FleetEventKind::ModeChatSent { .. }))
        .collect();
    assert_eq!(sent.len(), 1);
}

/// A bot that dies again and again (lava, a mob farm): each death is
/// respawned once, confirmed, without a warning (ADR-0020, S23).
#[tokio::test(start_paused = true)]
async fn a_burst_of_deaths_respawns_each_once() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (bot, controller) = Bot::online(Setup::new(running())).await;

    for _ in 0..5 {
        emit(&controller, SessionEvent::Died);
        settle().await;
    }
    advance(secs(60)).await;

    assert_eq!(controller.log(), vec![Performed::Respawn; 5]);
    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert!(!levels.any_warning());
}

// --- Commands ---

#[tokio::test(start_paused = true)]
async fn a_restart_while_online_reconnects() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    bot.send(BotCommand::Restart).await;

    assert!(controller.is_torn_down());
    assert_eq!(
        bot.states(),
        [
            BotState::Stopping { restart: false },
            BotState::Stopping { restart: true },
            awaiting(n(1)),
            connecting(n(1)),
        ]
    );
    assert_eq!(bot.connects(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_restart_does_nothing_while_the_bot_should_be_stopped() {
    let mut bot = Setup::new(stopped()).start().await;

    bot.send(BotCommand::Restart).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.states(), []);
    assert_eq!(bot.connects(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_restart_leaves_a_paused_bot_paused() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());
    settle().await;
    let _ = bot.kinds();

    bot.send(BotCommand::Restart).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.states(), []);
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn resume_and_reset_connect_again() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());
    settle().await;

    bot.send(BotCommand::Resume).await;
    assert_eq!(bot.state(), connecting(n(1)));
    let second = bot.session(1).await;
    emit(&second, kick("multiplayer.disconnect.not_whitelisted"));
    settle().await;
    assert!(matches!(bot.state(), BotState::Failed { .. }));
    bot.send(BotCommand::Reset).await;

    assert_eq!(bot.state(), connecting(n(1)));
    assert_eq!(bot.connects(), 3);
}

// Found in P4.7's plan review: Resume and Reset ignored the desired state, so
// a paused bot that should be stopped connected again.
#[tokio::test(start_paused = true)]
async fn resume_leaves_a_paused_bot_that_should_be_stopped_stopped() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());
    settle().await;
    bot.update(stopped()).await;
    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    let _ = bot.kinds();

    bot.send(BotCommand::Resume).await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.states(), [awaiting(n(1)), BotState::Stopped]);
    assert_eq!(
        bot.credentials.requests().len(),
        1,
        "no new session request"
    );
    assert_eq!(bot.connects(), 1, "no new connect");
}

#[tokio::test(start_paused = true)]
async fn reset_leaves_a_failed_bot_that_should_be_stopped_stopped() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, kick("multiplayer.disconnect.banned"));
    settle().await;
    bot.update(stopped()).await;
    assert!(matches!(bot.state(), BotState::Failed { .. }));
    let _ = bot.kinds();

    bot.send(BotCommand::Reset).await;
    advance(secs(3_600)).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.states(), [awaiting(n(1)), BotState::Stopped]);
    assert_eq!(
        bot.credentials.requests().len(),
        1,
        "no new session request"
    );
    assert_eq!(bot.connects(), 1, "no new connect");
}

#[tokio::test(start_paused = true)]
async fn a_bot_that_should_be_stopped_starts_when_its_spec_says_so() {
    let mut bot = Setup::new(stopped()).start().await;
    assert_eq!(bot.connects(), 0);

    bot.update(running()).await;

    assert_eq!(bot.states(), [awaiting(n(1)), connecting(n(1))]);
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_spec_for_another_bot_or_account_is_ignored() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    let mut other_bot = stopped();
    other_bot.id = "018bcfe5-6800-7cdc-8dcd-cdcdcdcdcdcd".parse().unwrap();
    let mut other_account = stopped();
    other_account.account = BotAccount::Offline("AfkBot2".parse().unwrap());

    bot.update(other_bot).await;
    bot.update(other_account).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert!(!controller.is_torn_down());
    assert_eq!(bot.states(), []);
    assert_eq!(levels.of("was ignored"), [Level::ERROR, Level::ERROR]);
}

#[tokio::test(start_paused = true)]
async fn a_full_inbox_refuses_a_command_and_an_ended_actor_closes_it() {
    let config = RuntimeConfig {
        actor_inbox: NonZeroUsize::MIN,
        ..RuntimeConfig::default()
    };
    let mut setup = Setup::new(stopped());
    setup.config = config;
    let bot = setup.start().await;
    let inbox = bot.inbox().clone();
    bot.cancel.cancel();
    // Ending takes a turn of the scheduler; until then the inbox still holds
    // one command.
    assert_eq!(inbox.try_send(BotCommand::Restart), Ok(()));
    assert_eq!(inbox.try_send(BotCommand::Restart), Err(InboxError::Full));

    assert_eq!(bot.exit().await, ActorExit::Stopped);

    assert_eq!(inbox.try_send(BotCommand::Restart), Err(InboxError::Closed));
}

// --- Ending ---

#[tokio::test(start_paused = true)]
async fn cancellation_stops_the_bot_and_ends_the_actor() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    bot.cancel.cancel();
    settle().await;

    assert!(controller.is_torn_down());
    assert_eq!(
        bot.states(),
        [BotState::Stopping { restart: false }, BotState::Stopped]
    );
    assert_eq!(bot.exit().await, ActorExit::Stopped);
}

#[tokio::test(start_paused = true)]
async fn a_dropped_inbox_stops_the_bot_and_ends_the_actor() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;

    bot.inbox = None;
    settle().await;

    assert!(controller.is_torn_down());
    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.exit().await, ActorExit::Stopped);
}

#[tokio::test(start_paused = true)]
async fn the_actor_waits_for_a_slow_teardown_before_it_ends() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.delay_disconnect(secs(20));

    bot.cancel.cancel();
    settle().await;
    advance(ms(19_999)).await;
    assert!(!bot.task.is_finished());
    advance(ms(1)).await;

    assert_eq!(bot.state(), BotState::Stopped);
    assert_eq!(bot.exit().await, ActorExit::Stopped);
}

// --- A crashed task ---

/// Where a [`PanickySession`] panics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanicOn {
    /// When it's asked to jump, which the mode runner does.
    Jump,
    /// In its teardown.
    Disconnect,
}

/// A connector whose sessions panic at one call: a stand-in for a bug in a
/// `SessionHandle`. The fakes stay panic-free (ADR-0013).
#[derive(Debug, Clone)]
struct PanickyConnector(FakeConnector, PanicOn);

#[derive(Debug, Clone)]
struct PanickySession(FakeSession, PanicOn);

impl SessionHandle for PanickySession {
    fn perform(&self, action: GameAction) -> impl Future<Output = Result<(), SessionError>> + Send {
        let session = self.0.clone();
        let jump_panics = self.1 == PanicOn::Jump;
        async move {
            assert!(
                !(jump_panics && action == GameAction::Jump),
                "a test panic in perform"
            );
            session.perform(action).await
        }
    }

    fn send_chat(
        &self,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.0.send_chat(message, meant)
    }

    fn game(&self) -> fleet_core::mc::Game {
        self.0.game()
    }

    fn observe(
        &self,
    ) -> impl Future<Output = Result<fleet_core::mc::Observation, SessionError>> + Send {
        self.0.observe()
    }

    fn facts(
        &self,
        parts: fleet_core::live::LiveParts,
    ) -> impl Future<Output = Result<fleet_core::live::LiveFacts, SessionError>> + Send {
        self.0.facts(parts)
    }

    fn sidebar(
        &self,
    ) -> impl Future<Output = Result<fleet_core::hud::Sidebar, SessionError>> + Send {
        self.0.sidebar()
    }

    fn view(
        &self,
        ask: fleet_core::live_view::ViewAsk,
    ) -> impl Future<Output = Result<Option<fleet_core::live_view::Draft>, SessionError>> + Send
    {
        self.0.view(ask)
    }

    fn set_guards(
        &self,
        guards: fleet_core::mc::Guards,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.0.set_guards(guards)
    }

    fn respawn(&self) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.0.respawn()
    }

    fn menu(
        &self,
        command: fleet_core::mc::MenuCommand,
    ) -> impl Future<Output = Result<(), fleet_core::mc::MenuError>> + Send {
        self.0.menu(command)
    }

    fn disconnect(&self) -> impl Future<Output = ()> + Send {
        let session = self.0.clone();
        let panics = self.1 == PanicOn::Disconnect;
        async move {
            session.disconnect().await;
            assert!(!panics, "a test panic in disconnect");
        }
    }

    fn liveness(&self) -> Liveness {
        self.0.liveness()
    }
}

impl MinecraftConnector for PanickyConnector {
    type Session = PanickySession;
    type Events = FakeEvents;

    fn connect(
        &self,
        params: ConnectParams,
    ) -> impl Future<Output = Result<(Self::Session, Self::Events), ConnectError>> + Send {
        let connector = self.0.clone();
        let panic_on = self.1;
        async move {
            let (session, events) = connector.connect(params).await?;
            Ok((PanickySession(session, panic_on), events))
        }
    }
}

/// Starts a bot whose sessions panic at `panic_on`, with `spec`.
async fn panicky(spec: BotSpec, panic_on: PanicOn) -> Bot {
    let setup = Setup::new(spec);
    let connector = PanickyConnector(setup.connector.clone(), panic_on);
    setup.start_with(connector).await
}

#[tokio::test(start_paused = true)]
async fn a_crashed_mode_runner_ends_the_actor_without_a_state_change() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let mut spec = running();
    spec.mode = mode(vec![at_start(Action::Jump)]);
    let mut bot = panicky(spec, PanicOn::Jump).await;
    let controller = bot.session(0).await;

    emit(&controller, SessionEvent::Joined);
    settle().await;

    let since = bot.clock.now();
    assert_eq!(bot.state(), online(since, n(1)), "the last state stays");
    assert_eq!(
        bot.states(),
        [awaiting(n(1)), connecting(n(1)), online(since, n(1))]
    );
    assert!(controller.is_torn_down());
    assert_eq!(levels.of("a task of the bot crashed"), [Level::ERROR]);
    assert_eq!(
        bot.exit().await,
        ActorExit::TaskCrashed {
            task: CrashedTask::ModeRunner
        }
    );
}

#[tokio::test(start_paused = true)]
async fn a_crashed_teardown_ends_the_actor_without_a_state_change() {
    let bot = panicky(running(), PanicOn::Disconnect).await;
    let controller = bot.session(0).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;

    bot.update(stopped()).await;

    assert_eq!(bot.state(), BotState::Stopping { restart: false });
    assert!(controller.is_torn_down());
    assert_eq!(
        bot.exit().await,
        ActorExit::TaskCrashed {
            task: CrashedTask::Teardown
        }
    );
}

#[tokio::test(start_paused = true)]
async fn a_teardown_that_crashes_while_the_actor_stops_is_reported() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let bot = panicky(running(), PanicOn::Disconnect).await;
    let controller = bot.session(0).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;

    bot.cancel.cancel();
    settle().await;

    assert_eq!(levels.of("crashed while it stopped"), [Level::ERROR]);
    assert_eq!(
        bot.exit().await,
        ActorExit::TaskCrashed {
            task: CrashedTask::Teardown
        }
    );
}

// --- Logs and spans ---

#[tokio::test(start_paused = true)]
async fn the_actor_and_its_tasks_log_in_the_bots_span() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let mut spec = running();
    spec.mode = mode(vec![at_start(Action::Jump)]);
    let setup = Setup::new(spec);
    let bot = setup.start().await;
    let controller = bot.session(0).await;
    controller.fail_actions(SessionError::TimedOut);
    controller.fail_chat(SessionError::TimedOut);

    emit(&controller, SessionEvent::Joined);
    settle().await;
    bot.chat("hi").await.unwrap();
    settle().await;

    let span = format!("bot bot_id={BOT}");
    for needle in [
        "the bot's state changed",
        "a mode action failed",
        "user chat wasn't sent",
    ] {
        let spans = levels.spans_of(needle);
        assert!(!spans.is_empty(), "{needle}: nothing logged");
        assert!(
            spans.iter().all(|logged| logged.contains(&span)),
            "{needle}: {spans:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_disconnect_never_warns_about_mode_chat_in_flight() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let mut spec = running();
    spec.mode = mode(vec![at_start(Action::SendChat {
        message: message("hello"),
    })]);
    let bot = Setup::new(spec).start().await;
    let controller = bot.session(0).await;

    emit(&controller, SessionEvent::Joined);
    emit(&controller, transient_kick());
    settle().await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert!(!levels.of("mode chat").contains(&Level::WARN));
    assert_eq!(levels.of("the session ended"), [Level::WARN]);
}

// --- Ready session events go first ---

#[tokio::test(start_paused = true)]
async fn a_restart_applies_a_queued_duplicate_login_first_and_stays_paused() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    for i in 0..64 {
        emit(
            &controller,
            SessionEvent::Chat(IncomingChat::system(&format!("chat {i}"))),
        );
    }
    emit(&controller, duplicate_login());

    bot.send(BotCommand::Restart).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.connects(), 1);
    let kinds = bot.kinds();
    let chats = kinds
        .iter()
        .filter(|kind| matches!(kind, FleetEventKind::ChatReceived(_)))
        .count();
    assert_eq!(chats, 64);
}

#[tokio::test(start_paused = true)]
async fn stopping_applies_a_queued_duplicate_login_first() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());

    bot.update(stopped()).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN, "Paused is sticky");
}

#[tokio::test(start_paused = true)]
async fn a_server_change_applies_a_queued_duplicate_login_first() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());
    let mut moved = running();
    moved.server = "example.com".try_into().unwrap();

    bot.update(moved).await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn cancellation_applies_a_queued_duplicate_login_first() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    emit(&controller, duplicate_login());

    bot.cancel.cancel();
    settle().await;

    assert_eq!(bot.state(), DUPLICATE_LOGIN);
    assert_eq!(bot.exit().await, ActorExit::Stopped);
}

// --- The watchdog (P4.6) ---

/// Steps paused time forward one second at a time, `seconds` times, so the
/// watchdog checks once a second as it does in production.
async fn tick_seconds(seconds: u64) {
    for _ in 0..seconds {
        advance(secs(1)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_tick_stall_trips_the_watchdog_after_30_s_and_reconnects() {
    let (mut bot, controller) = Bot::online(Setup::new(running())).await;
    controller.freeze_ticks();

    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    let backoff = after_hangs(backoff(n(1)), &[bot.clock.now()]);
    assert_eq!(bot.state(), backoff);
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
    assert!(controller.is_torn_down());
    assert_eq!(bot.states(), [backoff]);
    advance(policy().bounds(n(1)).1).await;
    assert_eq!(bot.connects(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_packet_stall_ends_the_session_as_a_liveness_timeout() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.freeze_packets();

    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(bot.state(), backoff(n(1)));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::LivenessTimeout)
    );
    assert!(controller.is_torn_down());
}

#[tokio::test(start_paused = true)]
async fn a_session_whose_stamps_all_stop_is_a_hang() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.freeze_ticks();
    controller.freeze_packets();

    tick_seconds(30).await;

    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
}

#[tokio::test(start_paused = true)]
async fn a_shorter_packet_timeout_trips_first_when_only_packets_are_stale() {
    let mut setup = Setup::new(running());
    setup.config.packet_liveness_timeout = secs(10);
    let (bot, controller) = Bot::online(setup).await;
    controller.freeze_packets();

    tick_seconds(10).await;

    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::LivenessTimeout)
    );
}

#[tokio::test(start_paused = true)]
async fn a_hung_session_trips_the_watchdog_and_the_bot_reconnects() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.hang();

    tick_seconds(30).await;

    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
    assert!(
        controller.is_torn_down(),
        "a hung session's teardown finishes"
    );
    advance(policy().bounds(n(1)).1).await;
    let next = bot.session(1).await;
    emit(&next, SessionEvent::Joined);
    settle().await;
    assert!(matches!(bot.state(), BotState::Online { attempt, .. } if attempt == n(2)));
}

#[tokio::test(start_paused = true)]
async fn healthy_stamps_never_trip_the_watchdog() {
    let (bot, _controller) = Bot::online(Setup::new(running())).await;

    tick_seconds(300).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.connects(), 1);
}

/// The machine stands still for `duration`: no session does anything, and
/// every timer that would have gone off meanwhile does so late, at its end.
async fn stand_still(controller: &SessionController, duration: Duration) {
    controller.freeze_ticks();
    controller.freeze_packets();
    advance(duration).await;
}

/// A machine that stood still says nothing about the bot's
/// session, however often it comes (P18.49).
#[rstest]
#[case::as_long_as_the_timeout(secs(30))]
#[case::longer(secs(45))]
#[case::for_hours(secs(5 * 3_600))]
#[tokio::test(start_paused = true)]
async fn a_machine_that_stood_still_ends_no_session(#[case] stall: Duration) {
    let (bot, controller) = Bot::online(Setup::new(running())).await;

    for _ in 0..4 {
        stand_still(&controller, stall).await;
        controller.unfreeze();
        tick_seconds(60).await;
    }

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(hangs(bot.state()).len(), 0);
    assert_eq!(bot.last_disconnect(), None);
    assert_eq!(bot.connects(), 1);
}

/// A machine that was away has much to do at first, and gives a session's
/// thread its turn when it can.
#[rstest]
#[tokio::test(start_paused = true)]
async fn a_session_may_take_a_while_to_tick_again_after_the_machine_stood_still(
    #[values(45, 5 * 3_600)] standstill: u64,
    #[values(2, 24)] seconds: u64,
) {
    let (bot, controller) = Bot::online(Setup::new(running())).await;

    for _ in 0..4 {
        stand_still(&controller, secs(standstill)).await;
        tick_seconds(seconds).await;
        controller.unfreeze();
        tick_seconds(60).await;
    }

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(hangs(bot.state()).len(), 0);
    assert_eq!(bot.connects(), 1);
}

/// The session ticks again at once, and the server's next packet comes later.
#[rstest]
#[tokio::test(start_paused = true)]
async fn a_server_may_take_a_while_to_send_again_after_the_machine_stood_still(
    #[values(SessionController::freeze_packets, SessionController::leave_world)] stall: fn(
        &SessionController,
    ),
    #[values(3, 24)] seconds: u64,
) {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    stall(&controller);

    advance(secs(45)).await;
    tick_seconds(seconds).await;
    controller.unfreeze();
    tick_seconds(60).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.last_disconnect(), None);
    assert_eq!(bot.connects(), 1);
}

/// However the two timeouts lie, one standstill leaves the session some of
/// both: here it ticks again a second later, and its server sends two seconds
/// after that.
#[rstest]
#[case::the_ticks_have_longer(30, 5)]
#[case::the_packets_have_longer(5, 30)]
#[case::both_are_short(5, 5)]
#[tokio::test(start_paused = true)]
async fn a_standstill_uses_up_neither_timeout(#[case] ticks: u64, #[case] packets: u64) {
    let mut setup = Setup::new(running());
    setup.config.watchdog_timeout = secs(ticks);
    setup.config.packet_liveness_timeout = secs(packets);
    let (bot, controller) = Bot::online(setup).await;

    stand_still(&controller, secs(45)).await;
    tick_seconds(1).await;
    for _ in 0..2 {
        controller.tick_once();
        tick_seconds(1).await;
    }
    controller.unfreeze();
    tick_seconds(60).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.last_disconnect(), None);
    assert_eq!(bot.connects(), 1);
}

/// Several standstills behind each other, and the session gets no turn in
/// between.
#[tokio::test(start_paused = true)]
async fn a_machine_that_stands_still_again_and_again_ends_no_session() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.freeze_ticks();
    controller.freeze_packets();

    for _ in 0..5 {
        advance(secs(45)).await;
    }
    controller.unfreeze();
    tick_seconds(60).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(hangs(bot.state()).len(), 0);
    assert_eq!(bot.connects(), 1);
}

/// A thread that stood still ticks once more and then hangs for good. No
/// packet was read in between, but the session wasn't ticking either, so its
/// server wasn't silent.
#[tokio::test(start_paused = true)]
async fn a_session_that_stood_still_and_then_hangs_is_a_hang() {
    let mut setup = Setup::new(running());
    setup.config.packet_liveness_timeout = secs(10);
    let (bot, controller) = Bot::online(setup).await;
    controller.freeze_ticks();
    controller.freeze_packets();
    tick_seconds(20).await;

    controller.tick_once();
    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// The standstill costs the stall 5 s of its 30, and the rest has to follow.
#[rstest]
#[case::hung(SessionController::hang, DisconnectReason::WatchdogTimeout, 1)]
#[case::silent_server(
    SessionController::freeze_packets,
    DisconnectReason::LivenessTimeout,
    0
)]
#[tokio::test(start_paused = true)]
async fn a_session_that_stalls_while_the_machine_stands_still_is_given_up_25_s_later(
    #[case] stall: fn(&SessionController),
    #[case] reason: DisconnectReason,
    #[case] counted: usize,
) {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    tick_seconds(5).await;
    stall(&controller);

    advance(secs(45)).await;
    tick_seconds(24).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert!(matches!(bot.state(), BotState::Backoff { .. }));
    assert_eq!(bot.last_disconnect(), Some(reason));
    assert_eq!(hangs(bot.state()).len(), counted);
}

/// It had a second left before the machine stood still.
#[tokio::test(start_paused = true)]
async fn a_late_look_ends_a_session_whose_time_is_nearly_over() {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));

    advance(secs(45)).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// A look also comes late when the bot itself was busy, which mustn't keep a
/// hung session.
#[rstest]
#[case::a_little(secs(6))]
#[case::much(secs(45))]
#[case::hours(secs(5 * 3_600))]
#[tokio::test(start_paused = true)]
async fn a_hung_session_is_given_up_at_the_sixth_look_if_they_all_come_late(
    #[case] late: Duration,
) {
    let (bot, controller) = Bot::online(Setup::new(running())).await;
    controller.hang();

    for _ in 0..5 {
        advance(late).await;
        assert!(matches!(bot.state(), BotState::Online { .. }));
    }
    advance(late).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// The connector ends a session that takes too long to join, by the connect
/// timeout. Until then nothing about its stamps ends it.
#[tokio::test(start_paused = true)]
async fn a_connecting_sessions_stamps_are_not_looked_at() {
    let bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;
    controller.freeze_ticks();
    controller.freeze_packets();

    tick_seconds(59).await;

    assert_eq!(bot.state(), connecting(n(1)));
    assert_eq!(bot.last_disconnect(), None);
}

/// The connect timeout runs where the session runs, so one that hangs can't
/// end itself by it: the bot gives it up the watchdog's timeout later.
#[tokio::test(start_paused = true)]
async fn a_session_that_hangs_before_it_joined_is_given_up_and_counted() {
    let bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;
    controller.hang();

    tick_seconds(59).await;
    assert_eq!(bot.state(), connecting(n(1)));
    tick_seconds(1).await;

    assert_eq!(bot.state(), after_hangs(backoff(n(1)), &[bot.clock.now()]));
    assert_eq!(
        bot.last_disconnect(),
        Some(DisconnectReason::WatchdogTimeout)
    );
    assert!(controller.is_torn_down());
}

#[tokio::test(start_paused = true)]
async fn the_third_session_that_hangs_before_it_joined_stops_the_bot() {
    let bot = Setup::new(running()).start().await;

    for index in 0..3 {
        bot.session(index).await.hang();
        tick_seconds(60).await;
        advance(secs(60)).await;
    }

    assert_eq!(bot.state(), KEPT_HANGING);
    assert_eq!(bot.connects(), 3);
}

/// A server that answers slowly or not at all is the connector's to tell.
#[tokio::test(start_paused = true)]
async fn a_server_that_never_lets_the_bot_join_counts_no_hang() {
    let bot = Setup::new(running()).start().await;

    for index in 0..4 {
        let controller = bot.session(index).await;
        controller.freeze_packets();
        tick_seconds(30).await;
        emit(
            &controller,
            SessionEvent::ConnectionFailed(ConnectFailure::TimedOut),
        );
        settle().await;
        assert!(matches!(bot.state(), BotState::Backoff { .. }));
        assert_eq!(hangs(bot.state()).len(), 0);
        advance(secs(900)).await;
    }

    assert_eq!(bot.connects(), 5);
}

/// The connector's timeout is over then, or the session joins after all: it
/// has its time to say so.
#[rstest]
#[case::the_connector_ends_it(SessionEvent::ConnectionFailed(ConnectFailure::TimedOut), false)]
#[case::it_joins_after_all(SessionEvent::Joined, true)]
#[tokio::test(start_paused = true)]
async fn a_machine_that_stood_still_while_a_bot_connected_counts_no_hang(
    #[case] event: SessionEvent,
    #[case] online: bool,
    #[values(0, 2, 24)] seconds: u64,
) {
    let bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;
    tick_seconds(5).await;

    advance(secs(300)).await;
    tick_seconds(seconds).await;
    assert_eq!(bot.state(), connecting(n(1)));
    emit(&controller, event);
    tick_seconds(5).await;

    assert_eq!(matches!(bot.state(), BotState::Online { .. }), online);
    assert_eq!(hangs(bot.state()).len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_session_that_hangs_while_the_bot_connects_and_the_machine_stands_still_is_given_up() {
    let bot = Setup::new(running()).start().await;
    let controller = bot.session(0).await;
    controller.hang();

    advance(secs(300)).await;
    tick_seconds(54).await;
    assert_eq!(bot.state(), connecting(n(1)));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

/// A session that logs in for longer than its server may be silent: it's in no
/// world yet and hears nothing.
async fn joined_after_40_s() -> (Bot, SessionController) {
    let mut setup = Setup::new(running());
    setup.config.connect_timeout = secs(60);
    let bot = setup.start().await;
    let controller = bot.session(0).await;
    controller.leave_world();
    controller.freeze_packets();
    tick_seconds(40).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    (bot, controller)
}

/// Its first world and its first packet may take a while.
#[tokio::test(start_paused = true)]
async fn a_session_that_took_long_to_join_has_its_whole_time_online() {
    let (bot, controller) = joined_after_40_s().await;

    tick_seconds(20).await;
    controller.unfreeze();
    tick_seconds(60).await;

    assert!(matches!(bot.state(), BotState::Online { .. }));
    assert_eq!(bot.last_disconnect(), None);
    assert_eq!(bot.connects(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_session_that_hangs_as_it_joins_after_long_is_a_hang() {
    let (bot, controller) = joined_after_40_s().await;

    controller.hang();
    tick_seconds(29).await;
    assert!(matches!(bot.state(), BotState::Online { .. }));
    tick_seconds(1).await;

    assert_eq!(hangs(bot.state()), [bot.clock.now()]);
}

#[tokio::test(start_paused = true)]
async fn a_watchdog_trip_logs_a_warning() {
    let levels = Levels::default();
    let _guard = tracing::subscriber::set_default(levels.clone());
    let (_bot, controller) = Bot::online(Setup::new(running())).await;
    controller.freeze_ticks();

    tick_seconds(30).await;

    assert_eq!(levels.of("the session ended"), [Level::WARN]);
    assert!(levels.of("reason=WatchdogTimeout").contains(&Level::WARN));
}
