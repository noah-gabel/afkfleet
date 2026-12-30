//! A session's driver: the long-lived job on its host thread that starts
//! azalea, feeds the event bridge and tears the session down (ADR-0008 §1,
//! §5, §10; ADR-0011).
//!
//! It holds the session's only counting [`EventSink`], and no handle of its
//! host thread: if the thread goes away, the sink drops and the session ends
//! as crashed. Every wait before the bot has joined also watches the stop
//! signal, the connect deadline and the ECS runner, so nothing before `Joined`
//! waits unbounded.

use core::any::Any;
use core::fmt;
use core::future::{Future, pending};
use core::pin::Pin;
use core::time::Duration;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use azalea::Client;
use azalea::Event;
use azalea::app::{App, AppExit};
use azalea::ecs::entity::Entity;
use azalea::join::{ConnectOpts, StartJoinServerEvent};
use azalea::protocol::account::Account;
use azalea::protocol::address::{ResolvedAddr, ServerAddr};
use azalea::protocol::resolve::ResolveError;
use azalea::tick_broadcast::TickBroadcast;
use fleet_core::disconnect::{ConnectFailure, DisconnectReason};
use fleet_core::id::BotId;
use fleet_core::net::{Range, TargetPolicy};
use fleet_core::value::{Host, ServerAddress};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::{self, Instant};
use tracing::{Instrument as _, debug, info_span, warn};

#[cfg(feature = "fault-injection")]
use super::AppHook;
use super::app::{build_app, event_channel};
use super::items::{ItemTable, LoadFailed};
use crate::account::AuthReports;
use crate::events::{EventSink, LivenessStamps, Phase, RespawnWatchPlugin, Terminal};
use crate::menu::Games;
use crate::signing::SigningPlugin;

/// Where a session's `Client` lives while the bot is in a world. Only the
/// host thread clones the `Client` out of it, so no handle outside the thread
/// keeps the World alive; the driver empties it when it ends.
#[derive(Default)]
pub(super) struct ClientSlot(Mutex<Option<Client>>);

impl fmt::Debug for ClientSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientSlot")
            .field("set", &self.lock().is_some())
            .finish()
    }
}

impl ClientSlot {
    /// Puts the session's `Client` in: the bot is in a world.
    pub(super) fn set(&self, client: Client) {
        *self.lock() = Some(client);
    }

    /// A clone of the `Client`, if the session has one.
    pub(super) fn get(&self) -> Option<Client> {
        self.lock().clone()
    }

    /// Empties the slot. The `Client` is dropped after the lock is released.
    fn clear(&self) {
        let client = self.lock().take();
        drop(client);
    }

    /// Locks the slot, poison-tolerantly: it holds a plain value.
    fn lock(&self) -> MutexGuard<'_, Option<Client>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Empties the slot when the driver ends, however it ends.
struct ClearOnDrop(Arc<ClientSlot>);

impl Drop for ClearOnDrop {
    fn drop(&mut self) {
        self.0.clear();
    }
}

/// The ECS Worlds of a connector's sessions, as `Weak`s, for
/// [`AzaleaConnector::live_worlds`](super::AzaleaConnector::live_worlds).
#[derive(Debug, Default)]
pub(super) struct Worlds(Mutex<Vec<Weak<dyn Any + Send + Sync>>>);

impl Worlds {
    /// Starts tracking `world`, and forgets the ones already freed.
    fn track(&self, world: Weak<impl Any + Send + Sync>) {
        let world: Weak<dyn Any + Send + Sync> = world;
        let mut worlds = self.lock();
        worlds.retain(|world| world.strong_count() > 0);
        worlds.push(world);
    }

    /// How many tracked Worlds are still alive.
    pub(super) fn live(&self) -> usize {
        let mut worlds = self.lock();
        worlds.retain(|world| world.strong_count() > 0);
        worlds.len()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Weak<dyn Any + Send + Sync>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Everything a session's driver needs, moved onto its host thread.
pub(super) struct Driver {
    pub(super) bot_id: BotId,
    pub(super) server: ServerAddress,
    /// Which resolved addresses it may dial (ADR-0019, S46, S69).
    pub(super) targets: Arc<TargetPolicy>,
    /// When `connect()` was called. The connect timeout runs from here, in
    /// std time, so a paused clock on the caller's runtime can't move it.
    pub(super) started: std::time::Instant,
    pub(super) connect_timeout: Duration,
    pub(super) account: Account,
    pub(super) reports: AuthReports,
    pub(super) sink: EventSink,
    pub(super) stamps: Arc<LivenessStamps>,
    /// Publishes where the session's chat signing is.
    pub(super) signing: SigningPlugin,
    /// Counts the session's games.
    pub(super) games: Games,
    pub(super) slot: Arc<ClientSlot>,
    pub(super) worlds: Arc<Worlds>,
    /// Sent, or closed, when the session is to be torn down.
    pub(super) stop: oneshot::Receiver<()>,
    /// Dropped when the driver ends, which is how the session learns it.
    pub(super) ended: watch::Sender<()>,
    pub(super) app_exit_timeout: Duration,
    /// How it resolves the server's address: [`azalea_resolve`], or a
    /// test's.
    pub(super) resolve: Resolve,
    /// azalea's item table, which the session waits for first (P17.15).
    pub(super) items: ItemTable,
    #[cfg(feature = "fault-injection")]
    pub(super) hook: Option<AppHook>,
}

/// The server's resolved address, or why there is none.
type Resolved = Result<ResolvedAddr, ResolveError>;

/// A way to resolve a server's address: [`azalea_resolve`], or a test's.
pub(super) type Resolve = fn(ServerAddr) -> Pin<Box<dyn Future<Output = Resolved>>>;

/// azalea's resolver. It builds its DNS resolver once for the process, at
/// the first resolve that needs one, and panics if it can't, which our
/// build has no way to make happen: hickory's only error there is its TLS
/// setup, which nothing turns on. A panic there would end that session as
/// crashed and leave its host thread running (P17.11), and every later
/// resolve that needs the resolver would panic too: a `LazyLock` whose
/// setup panicked stays poisoned.
pub(super) fn azalea_resolve(server: ServerAddr) -> Pin<Box<dyn Future<Output = Resolved>>> {
    Box::pin(ResolvedAddr::new(server))
}

impl Driver {
    /// Drives the session from connecting to its teardown, in a span named
    /// after the bot.
    pub(super) async fn run(self) {
        let span = info_span!("mc_session", bot_id = %self.bot_id);
        self.drive().instrument(span).await;
    }

    /// The session's lifecycle, in ADR-0008's order. The ECS handle stays in
    /// this function: its lock type is `parking_lot`'s, which azalea doesn't
    /// re-export, so everything else lives in the helpers below.
    async fn drive(self) {
        let Self {
            bot_id,
            server,
            targets,
            started,
            connect_timeout,
            account,
            reports,
            sink,
            stamps,
            signing,
            games,
            slot,
            worlds,
            mut stop,
            ended,
            app_exit_timeout,
            resolve: lookup,
            items,
            #[cfg(feature = "fault-injection")]
            hook,
        } = self;
        // Dropped last, when the driver ends or the host thread drops it.
        let _ended = ended;
        let _clear = ClearOnDrop(Arc::clone(&slot));
        let deadline = connect_deadline(started, connect_timeout);
        let mut reports = Some(reports);
        if !items_loaded(&items, deadline, &mut stop, &sink).await {
            return;
        }
        let Some(address) = resolve(lookup, &server, deadline, &mut stop, &sink).await else {
            return;
        };
        // The socket azalea would dial, checked before anything starts: a
        // refused one is never dialled, and no World is made (S46, S69).
        if !permitted(&targets, &server, &address, &sink) {
            return;
        }

        // The bot's events: azalea gets the sender the moment it spawns the
        // bot, so nothing it reports in that same frame is lost (found in CI
        // on Linux, where a refused connect fails within that frame).
        let (events_tx, mut events) = event_channel();
        let respawns = RespawnWatchPlugin(sink.control());
        #[cfg(feature = "fault-injection")]
        let mut app = session_app(
            stamps,
            events_tx,
            signing,
            respawns,
            games,
            bot_id,
            hook.as_ref(),
        );
        #[cfg(not(feature = "fault-injection"))]
        let mut app = session_app(stamps, events_tx, signing, respawns, games, bot_id);
        let mut ticks = game_ticks(&app);
        // Variant C (ADR-0008 §1). The runner is a task of the host thread's
        // LocalSet, so closing the thread drops it and with it the World.
        let (ecs, start_running_systems, app_exit) = azalea::start_ecs_runner(app.main_mut());
        start_running_systems();
        drop(app);
        worlds.track(Arc::downgrade(&ecs));
        let mut app_exit = Some(app_exit);

        #[expect(
            clippy::disallowed_methods,
            reason = "azalea's join callback takes an unbounded sender; it carries one entity (ADR-0011, approved)"
        )]
        let (callback_tx, mut callback_rx) = mpsc::unbounded_channel();
        ecs.write().write_message(StartJoinServerEvent {
            account,
            connect_opts: ConnectOpts {
                address,
                server_proxy: None,
                sessionserver_proxy: None,
            },
            start_join_callback_tx: Some(callback_tx),
        });
        // The callback comes right after the entity is spawned, before the
        // connect; the deadline, the stop signal and the runner bound it.
        let joined = before_join(callback_rx.recv(), deadline, &mut stop, &mut app_exit).await;

        if let Some(entity) = joining_entity(joined, &sink) {
            slot.set(Client::new(entity, Arc::clone(&ecs)));
            // After `Joined`, nothing here waits on the network but the event
            // stream; the watchdog bounds a session that goes quiet (P4.6).
            let end = session_loop(
                &sink,
                &mut events,
                &mut ticks,
                &mut reports,
                &mut app_exit,
                &mut stop,
                deadline,
            )
            .await;
            debug!(?end, "the session loop ended");
        }

        // The teardown (ADR-0008 §10): exit, wait for the runner, then drop
        // the `Client` and the event receiver. Closing the host thread, the
        // last step, is the session handle's.
        ecs.write().write_message(AppExit::Success);
        wait_for_runner(app_exit.take(), app_exit_timeout).await;
        slot.clear();
        drop(events);
        debug!("the session's driver ended");
    }
}

/// Waits for azalea's item table (`items`) before the deadline, so no bot
/// uses it before it's there. A table that couldn't be loaded ends the
/// session as crashed, as a session that can't start ends; the deadline
/// and the stop signal end the wait as any wait before the join.
async fn items_loaded(
    items: &ItemTable,
    deadline: Option<Instant>,
    stop: &mut oneshot::Receiver<()>,
    sink: &EventSink,
) -> bool {
    match before_join(items.ready(), deadline, stop, &mut None).await {
        Ok(Ok(())) => true,
        Ok(Err(LoadFailed)) => {
            warn!("azalea's item table isn't there, so the session ended as crashed");
            sink.terminate(Terminal::Disconnected(DisconnectReason::SessionCrashed));
            false
        }
        Err(interrupted) => {
            end_early(sink, interrupted);
            false
        }
    }
}

/// Resolves `server` with `lookup` before the deadline. A failure is
/// reported to the bridge, and then there's no address.
async fn resolve(
    lookup: Resolve,
    server: &ServerAddress,
    deadline: Option<Instant>,
    stop: &mut oneshot::Receiver<()>,
    sink: &EventSink,
) -> Option<ResolvedAddr> {
    // A network call; the deadline bounds it. azalea's resolver has no
    // timeout of its own.
    match before_join(lookup(server_addr(server)), deadline, stop, &mut None).await {
        Ok(Ok(address)) => Some(address),
        Ok(Err(error)) => {
            debug!(%error, "the server address couldn't be resolved");
            sink.terminate(Terminal::ConnectionFailed(ConnectFailure::Unresolvable));
            None
        }
        Err(interrupted) => {
            end_early(sink, interrupted);
            None
        }
    }
}

/// Whether `targets` allow the socket `address` resolved `server` to. A
/// refusal is one `warn` in the bot's span and the session's end as
/// [`ConnectFailure::Blocked`]: never dialled, the credentials unused.
fn permitted(
    targets: &TargetPolicy,
    server: &ServerAddress,
    address: &ResolvedAddr,
    sink: &EventSink,
) -> bool {
    let Err(refused) = targets.check(address.socket.ip()) else {
        return true;
    };
    let class = refused.class();
    warn!(
        server = %server,
        socket = %address.socket,
        class = class.as_str(),
        range = class.range().map_or("", Range::as_str),
        "the server's address is refused before dialling: it's never dialled, private and not in [control_plane] private_targets, or public while [control_plane] public_targets is false"
    );
    sink.terminate(Terminal::ConnectionFailed(ConnectFailure::Blocked));
    false
}

/// The session's App, which counts its `games`, with the test's hook if one is
/// set.
#[cfg(feature = "fault-injection")]
fn session_app(
    stamps: Arc<LivenessStamps>,
    events: mpsc::UnboundedSender<Event>,
    signing: SigningPlugin,
    respawns: RespawnWatchPlugin,
    games: Games,
    bot_id: BotId,
    hook: Option<&AppHook>,
) -> App {
    build_app(stamps, events, signing, respawns, |app| {
        app.insert_resource(games);
        if let Some(hook) = hook {
            hook(bot_id, app);
        }
    })
}

/// The session's App, which counts its `games`.
#[cfg(not(feature = "fault-injection"))]
fn session_app(
    stamps: Arc<LivenessStamps>,
    events: mpsc::UnboundedSender<Event>,
    signing: SigningPlugin,
    respawns: RespawnWatchPlugin,
    games: Games,
    _bot_id: BotId,
) -> App {
    build_app(stamps, events, signing, respawns, |app| {
        app.insert_resource(games);
    })
}

/// The bot's entity from the join callback, or `None` after reporting why
/// there is none.
fn joining_entity(joined: Result<Option<Entity>, Interrupted>, sink: &EventSink) -> Option<Entity> {
    match joined {
        Ok(Some(entity)) => Some(entity),
        Ok(None) => {
            warn!("azalea dropped the join callback, so the session ended as crashed");
            sink.terminate(Terminal::Disconnected(DisconnectReason::SessionCrashed));
            None
        }
        Err(interrupted) => {
            end_early(sink, interrupted);
            None
        }
    }
}

/// Waits for azalea's runner to end after `exit()`, up to `timeout`. A
/// runner that hangs is left to the host thread's shutdown, which drops it.
async fn wait_for_runner(app_exit: Option<oneshot::Receiver<AppExit>>, timeout: Duration) {
    let Some(app_exit) = app_exit else {
        return;
    };
    if time::timeout(timeout, app_exit).await.is_err() {
        warn!("azalea's runner didn't end in time after exit; the host thread's shutdown drops it");
    }
}

/// When connecting must have finished: `connect_timeout` after `started`, on
/// tokio's clock. `None` if that's too far to represent, which only a
/// nonsensical timeout reaches.
fn connect_deadline(started: std::time::Instant, connect_timeout: Duration) -> Option<Instant> {
    started.checked_add(connect_timeout).map(Instant::from_std)
}

/// azalea's address for `server`, built from its parts. An IP address goes in
/// bare (an IPv6 one without brackets), so azalea asks DNS for no A or AAAA
/// record of it. On port 25565 azalea still asks for a SRV record first,
/// `_minecraft._tcp.` and the address, and follows one if it comes; the
/// target check judges the socket it ends at either way (S46, S69).
fn server_addr(server: &ServerAddress) -> ServerAddr {
    let host = match server.host() {
        Host::Domain(domain) => domain.clone(),
        Host::Ip(ip) => ip.to_string(),
    };
    ServerAddr {
        host,
        port: server.port(),
    }
}

/// What ended a wait before the bot joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Interrupted {
    /// The session is being torn down.
    Stopped,
    /// The connect deadline passed.
    TimedOut,
    /// azalea's ECS runner ended without being asked to.
    Crashed,
}

/// Reports an early end to the bridge. A stop reports nothing: the session's
/// handle closed the bridge, or every handle is gone.
fn end_early(sink: &EventSink, interrupted: Interrupted) {
    let terminal = match interrupted {
        Interrupted::Stopped => return,
        Interrupted::TimedOut => Terminal::ConnectionFailed(ConnectFailure::TimedOut),
        Interrupted::Crashed => Terminal::Disconnected(DisconnectReason::SessionCrashed),
    };
    sink.terminate(terminal);
}

/// Waits for `work`, unless the session is stopped, the connect deadline
/// passes or azalea's runner ends first. They're checked in that order.
pub(super) async fn before_join<F: Future>(
    work: F,
    deadline: Option<Instant>,
    stop: &mut oneshot::Receiver<()>,
    app_exit: &mut Option<oneshot::Receiver<AppExit>>,
) -> Result<F::Output, Interrupted> {
    tokio::select! {
        biased;
        // Sent by `disconnect()`, or closed once every handle is gone.
        _ = stop => Err(Interrupted::Stopped),
        () = until(deadline) => Err(Interrupted::TimedOut),
        exit = runner_end(app_exit) => {
            *app_exit = None;
            warn!(?exit, "azalea's runner ended before the bot joined, so the session ended as crashed");
            Err(Interrupted::Crashed)
        }
        output = work => Ok(output),
    }
}

/// Where a session's azalea events come from: azalea's receiver, or a test's.
pub(super) trait EventSource {
    /// The next event, or `None` once no more can come.
    fn recv(&mut self) -> impl Future<Output = Option<Event>>;
}

impl EventSource for mpsc::UnboundedReceiver<Event> {
    fn recv(&mut self) -> impl Future<Output = Option<Event>> {
        mpsc::UnboundedReceiver::recv(self)
    }
}

/// Why [`session_loop`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoopEnd {
    /// The stop signal came.
    Stopped,
    /// The session ended, or its bridge was closed.
    Ended,
}

/// Feeds the bridge until the session ends or is stopped.
///
/// The branches are checked in a fixed order: the stop signal, the account's
/// auth reports (so a refused join wins over the kick that follows it), the
/// connect deadline until the bot has joined (so a server that keeps sending
/// events can't starve it), the ECS runner, the game ticks (20 a second, each
/// ahead of its own `Event::Tick`), then the events. Every branch is
/// cancel-safe: a oneshot, `broadcast::recv`, `mpsc::recv` and a sleep lose
/// nothing when another branch wins.
pub(super) async fn session_loop(
    sink: &EventSink,
    events: &mut impl EventSource,
    ticks: &mut Option<GameTicks>,
    reports: &mut Option<AuthReports>,
    app_exit: &mut Option<oneshot::Receiver<AppExit>>,
    stop: &mut oneshot::Receiver<()>,
    deadline: Option<Instant>,
) -> LoopEnd {
    loop {
        let connecting = sink.phase() == Phase::Starting;
        tokio::select! {
            biased;
            // Sent by `disconnect()`, or closed once every handle is gone.
            _ = &mut *stop => return LoopEnd::Stopped,
            report = next_report(reports) => match report {
                Some(reason) => {
                    sink.terminate(Terminal::Disconnected(reason));
                }
                // An offline account's channel is closed from the start.
                None => *reports = None,
            },
            // Ahead of the events: a server that keeps sending them before
            // the join must not starve the connect timeout.
            () = until(deadline), if connecting => {
                sink.terminate(Terminal::ConnectionFailed(ConnectFailure::TimedOut));
            }
            exit = runner_end(app_exit) => {
                *app_exit = None;
                warn!(?exit, "azalea's runner ended without being asked to, so the session ended as crashed");
                sink.terminate(Terminal::Disconnected(DisconnectReason::SessionCrashed));
            }
            () = next_tick(ticks) => sink.ticked(),
            event = events.recv() => {
                if let Some(event) = event {
                    sink.forward(&event);
                } else {
                    warn!("azalea's event channel closed, so the session ended as crashed");
                    sink.terminate(Terminal::Disconnected(DisconnectReason::SessionCrashed));
                }
            }
        }
        if matches!(sink.phase(), Phase::Ended | Phase::Closed) {
            return LoopEnd::Ended;
        }
    }
}

/// The next auth report; pending forever once the channel is gone.
async fn next_report(reports: &mut Option<AuthReports>) -> Option<DisconnectReason> {
    match reports {
        Some(reports) => reports.recv().await,
        None => pending().await,
    }
}

/// Hears of each game tick of a session's App, once it's over: azalea sends
/// the word in the tick, on the thread the session's loop waits on.
pub(super) type GameTicks = broadcast::Receiver<()>;

/// azalea's own word of every game tick `app` runs, whether or not the bot is
/// in a world, so nothing of ours has to stand in the tick to stamp it.
pub(super) fn game_ticks(app: &App) -> Option<GameTicks> {
    let ticks = app.world().get_resource::<TickBroadcast>()?;
    Some(ticks.subscribe())
}

/// The next game tick; pending forever once the App is gone. Ticks that ran
/// while the loop had no turn are ticks as well, though fewer are heard of.
async fn next_tick(ticks: &mut Option<GameTicks>) {
    if let Some(running) = ticks {
        match running.recv().await {
            Ok(()) | Err(RecvError::Lagged(_)) => return,
            Err(RecvError::Closed) => *ticks = None,
        }
    }
    pending::<()>().await;
}

/// How azalea's runner ended; pending forever once that's known. A oneshot
/// receiver must not be polled again after it finished, so the caller sets it
/// to `None` then.
async fn runner_end(
    app_exit: &mut Option<oneshot::Receiver<AppExit>>,
) -> Result<AppExit, oneshot::error::RecvError> {
    match app_exit {
        Some(app_exit) => app_exit.await,
        None => pending().await,
    }
}

/// Resolves at `deadline`, or never without one.
async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => time::sleep_until(deadline).await,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::num::NonZeroUsize;
    use core::task::Poll;

    use fleet_core::mc::SessionEvent;
    use fleet_testkit::log_capture;
    use rstest::rstest;
    use tracing::Level;

    use crate::account::account;
    use crate::command_tree::MessageCommands;
    use crate::events::{EventCounters, McEvents, bridge};
    use crate::signing::SigningState;
    use crate::{McConfig, McHostPool, ShutdownOutcome};
    use fleet_core::mc::SessionCredentials;

    const SECOND: Duration = Duration::from_secs(1);

    impl EventSource for mpsc::Receiver<Event> {
        fn recv(&mut self) -> impl Future<Output = Option<Event>> {
            mpsc::Receiver::recv(self)
        }
    }

    /// An event source that always has an event ready, like azalea's channel
    /// with a backlog, until it has served `limit` of them.
    struct Flood {
        served: usize,
        limit: usize,
    }

    impl EventSource for Flood {
        fn recv(&mut self) -> impl Future<Output = Option<Event>> {
            let ready = self.served < self.limit;
            if ready {
                self.served += 1;
            }
            async move {
                if ready {
                    Some(Event::Tick)
                } else {
                    pending().await
                }
            }
        }
    }

    fn open() -> (EventSink, McEvents) {
        let (sink, events, _) = open_with_stamps();
        (sink, events)
    }

    /// The same with the session's stamps.
    fn open_with_stamps() -> (EventSink, McEvents, Arc<LivenessStamps>) {
        let stamps = Arc::new(LivenessStamps::new(std::time::Instant::now()));
        let (sink, events) = bridge(
            "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
            NonZeroUsize::new(8).unwrap(),
            Arc::new(EventCounters::default()),
            Arc::clone(&stamps),
        );
        (sink, events, stamps)
    }

    /// Everything the bridge holds right now, without waiting.
    async fn drain(events: &mut McEvents) -> Vec<SessionEvent> {
        use fleet_core::mc::SessionEvents as _;
        let mut out = Vec::new();
        loop {
            let mut next = core::pin::pin!(events.next());
            match core::future::poll_fn(|cx| Poll::Ready(next.as_mut().poll(cx))).await {
                Poll::Ready(Some(event)) => out.push(event),
                Poll::Ready(None) | Poll::Pending => return out,
            }
        }
    }

    fn in_a_second() -> Instant {
        Instant::now() + SECOND
    }

    // --- Waiting before the join ---

    #[tokio::test(start_paused = true)]
    async fn before_join_returns_the_work_when_it_finishes_first() {
        let (_stop_tx, mut stop) = oneshot::channel();

        let done = before_join(async { 7 }, Some(in_a_second()), &mut stop, &mut None).await;

        assert_eq!(done, Ok(7));
    }

    #[tokio::test(start_paused = true)]
    async fn before_join_times_out_at_the_deadline() {
        let (_stop_tx, mut stop) = oneshot::channel();
        let started = Instant::now();

        let done = before_join(pending::<()>(), Some(in_a_second()), &mut stop, &mut None).await;

        assert_eq!(done, Err(Interrupted::TimedOut));
        assert_eq!(started.elapsed(), SECOND);
    }

    #[rstest]
    #[case::sent(true)]
    #[case::closed(false)]
    #[tokio::test(start_paused = true)]
    async fn before_join_ends_on_the_stop_signal(#[case] sent: bool) {
        let (stop_tx, mut stop) = oneshot::channel();
        if sent {
            stop_tx.send(()).unwrap();
        } else {
            drop(stop_tx);
        }

        let done = before_join(pending::<()>(), Some(in_a_second()), &mut stop, &mut None).await;

        assert_eq!(done, Err(Interrupted::Stopped));
    }

    #[tokio::test(start_paused = true)]
    async fn before_join_ends_when_the_runner_dies() {
        let (_stop_tx, mut stop) = oneshot::channel();
        let (exit_tx, exit_rx) = oneshot::channel::<AppExit>();
        let mut app_exit = Some(exit_rx);
        drop(exit_tx);

        let done = before_join(
            pending::<()>(),
            Some(in_a_second()),
            &mut stop,
            &mut app_exit,
        )
        .await;

        assert_eq!(done, Err(Interrupted::Crashed));
        assert!(
            app_exit.is_none(),
            "a finished receiver must not be polled again"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn before_join_without_a_deadline_waits_for_the_work() {
        let (_stop_tx, mut stop) = oneshot::channel();

        let done = before_join(
            async {
                time::sleep(Duration::from_secs(3600)).await;
                "done"
            },
            None,
            &mut stop,
            &mut None,
        )
        .await;

        assert_eq!(done, Ok("done"));
    }

    // --- The session loop ---

    /// Runs the loop with `events` and the given inputs until it returns.
    struct Inputs {
        ticks: Option<GameTicks>,
        reports: Option<AuthReports>,
        app_exit: Option<oneshot::Receiver<AppExit>>,
        stop: oneshot::Receiver<()>,
        deadline: Option<Instant>,
    }

    struct Senders {
        reports: mpsc::Sender<DisconnectReason>,
        app_exit: oneshot::Sender<AppExit>,
        stop: oneshot::Sender<()>,
    }

    fn inputs() -> (Inputs, Senders) {
        let (reports_tx, reports_rx) = mpsc::channel(1);
        let (exit_tx, exit_rx) = oneshot::channel();
        let (stop_tx, stop_rx) = oneshot::channel();
        (
            Inputs {
                ticks: None,
                reports: Some(reports_rx),
                app_exit: Some(exit_rx),
                stop: stop_rx,
                deadline: Some(in_a_second()),
            },
            Senders {
                reports: reports_tx,
                app_exit: exit_tx,
                stop: stop_tx,
            },
        )
    }

    async fn run_loop(
        sink: &EventSink,
        events: &mut impl EventSource,
        inputs: &mut Inputs,
    ) -> LoopEnd {
        session_loop(
            sink,
            events,
            &mut inputs.ticks,
            &mut inputs.reports,
            &mut inputs.app_exit,
            &mut inputs.stop,
            inputs.deadline,
        )
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn a_flood_of_events_before_the_join_still_times_out_at_the_deadline() {
        const LIMIT: usize = 100_000;
        let (sink, mut events) = open();
        let (mut inputs, _senders) = inputs();
        let mut flood = Flood {
            served: 0,
            limit: LIMIT,
        };
        // The deadline passes while events keep coming.
        time::advance(2 * SECOND).await;

        let end = run_loop(&sink, &mut flood, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert!(
            flood.served < LIMIT,
            "the connect timeout only fired once the flood of events had ended"
        );
        assert_eq!(
            drain(&mut events).await,
            [SessionEvent::ConnectionFailed(ConnectFailure::TimedOut)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_quiet_server_times_out_at_the_deadline() {
        let (sink, mut events) = open();
        let (mut inputs, _senders) = inputs();
        let (_tx, mut rx) = mpsc::channel::<Event>(1);
        let started = Instant::now();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert_eq!(started.elapsed(), SECOND);
        assert_eq!(
            drain(&mut events).await,
            [SessionEvent::ConnectionFailed(ConnectFailure::TimedOut)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn after_the_join_the_deadline_no_longer_fires() {
        let (sink, mut events) = open();
        let (mut inputs, senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        tx.send(Event::Spawn).await.unwrap();

        let looped = run_loop(&sink, &mut rx, &mut inputs);
        let outcome = time::timeout(10 * SECOND, looped).await;

        assert!(outcome.is_err(), "the loop ended after the bot had joined");
        assert_eq!(drain(&mut events).await, [SessionEvent::Joined]);
        drop(senders);
    }

    #[tokio::test(start_paused = true)]
    async fn an_auth_report_wins_over_a_kick_that_arrives_with_it() {
        let (sink, mut events) = open();
        let (mut inputs, senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        senders
            .reports
            .send(DisconnectReason::AuthRejected)
            .await
            .unwrap();
        tx.send(Event::Disconnect(None)).await.unwrap();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert_eq!(
            drain(&mut events).await,
            [SessionEvent::Disconnected(DisconnectReason::AuthRejected)]
        );
    }

    /// The loop shares its thread with the App, so a tick may run while it
    /// has no turn, and azalea keeps the word of the last one alone.
    #[tokio::test(start_paused = true)]
    async fn ticks_the_loop_had_no_turn_for_are_heard_of() {
        let (tick, running) = broadcast::channel(1);
        let (sink, _events, stamps) = open_with_stamps();
        let (mut inputs, _senders) = inputs();
        inputs.ticks = Some(running);
        inputs.deadline = None;
        let (_tx, mut rx) = mpsc::channel::<Event>(1);
        let before = stamps.read();
        for _ in 0..3 {
            tick.send(()).unwrap();
        }

        let looped = run_loop(&sink, &mut rx, &mut inputs);
        let outcome = time::timeout(SECOND, looped).await;

        assert!(outcome.is_err(), "a missed tick ended the loop");
        assert!(stamps.read().last_tick > before.last_tick);
    }

    /// The App is gone, and with it the word of its ticks: how the runner
    /// ended is what ends the session, and no tick is made up.
    #[tokio::test(start_paused = true)]
    async fn an_app_that_is_gone_ticks_no_more() {
        let (tick, running) = broadcast::channel(1);
        let (sink, _events, stamps) = open_with_stamps();
        let (mut inputs, _senders) = inputs();
        inputs.ticks = Some(running);
        inputs.deadline = None;
        let (_tx, mut rx) = mpsc::channel::<Event>(1);
        let before = stamps.read();
        drop(tick);

        let looped = run_loop(&sink, &mut rx, &mut inputs);
        let outcome = time::timeout(SECOND, looped).await;

        assert!(outcome.is_err(), "the loop ended without the runner");
        assert_eq!(stamps.read(), before);
        assert!(inputs.ticks.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_report_channel_is_left_alone() {
        let (sink, mut events) = open();
        let (mut inputs, senders) = inputs();
        drop(senders.reports);
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        tx.send(Event::Spawn).await.unwrap();
        tx.send(Event::Disconnect(None)).await.unwrap();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert!(inputs.reports.is_none());
        assert_eq!(
            drain(&mut events).await,
            [
                SessionEvent::Joined,
                SessionEvent::Disconnected(DisconnectReason::ConnectionClosed)
            ]
        );
    }

    #[rstest]
    #[case::runner_died(None)]
    #[case::runner_exited_unasked(Some(AppExit::Success))]
    #[tokio::test(start_paused = true)]
    async fn a_runner_end_nobody_asked_for_is_a_crash(#[case] exit: Option<AppExit>) {
        let (sink, mut events) = open();
        let (mut inputs, senders) = inputs();
        let (_tx, mut rx) = mpsc::channel::<Event>(4);
        match exit {
            Some(exit) => senders.app_exit.send(exit).unwrap(),
            None => drop(senders.app_exit),
        }

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert!(
            inputs.app_exit.is_none(),
            "a finished receiver must not be polled again"
        );
        assert_eq!(
            drain(&mut events).await,
            [SessionEvent::Disconnected(DisconnectReason::SessionCrashed)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_event_channel_is_a_crash() {
        let (sink, mut events) = open();
        let (mut inputs, _senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        tx.send(Event::Spawn).await.unwrap();
        drop(tx);

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert_eq!(
            drain(&mut events).await,
            [
                SessionEvent::Joined,
                SessionEvent::Disconnected(DisconnectReason::SessionCrashed)
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_terminal_event_ends_the_loop() {
        let (sink, mut events) = open();
        let (mut inputs, _senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        tx.send(Event::Spawn).await.unwrap();
        tx.send(Event::Disconnect(None)).await.unwrap();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
        assert_eq!(
            drain(&mut events).await,
            [
                SessionEvent::Joined,
                SessionEvent::Disconnected(DisconnectReason::ConnectionClosed)
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_stop_signal_ends_the_loop_without_an_event() {
        let (sink, mut events) = open();
        let (mut inputs, senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        tx.send(Event::Spawn).await.unwrap();
        senders.stop.send(()).unwrap();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Stopped);
        assert_eq!(drain(&mut events).await, []);
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_bridge_ends_the_loop() {
        let (sink, _events) = open();
        let (mut inputs, _senders) = inputs();
        let (tx, mut rx) = mpsc::channel::<Event>(4);
        sink.control().close();
        tx.send(Event::Tick).await.unwrap();

        let end = run_loop(&sink, &mut rx, &mut inputs).await;

        assert_eq!(end, LoopEnd::Ended);
    }

    // --- The target check (ADR-0019, S46, S69) ---

    fn resolved(server: &ServerAddress, socket: &str) -> ResolvedAddr {
        ResolvedAddr {
            server: server_addr(server),
            socket: socket.parse().unwrap(),
        }
    }

    #[rstest]
    #[case::unlisted_loopback("127.0.0.1:25565")]
    #[case::public("8.8.8.8:25565")]
    #[tokio::test]
    async fn a_refused_socket_ends_the_session_as_blocked(#[case] socket: &str) {
        let (sink, mut events) = open();
        let server: ServerAddress = "mc.example.com".parse().unwrap();

        let allowed = permitted(
            &TargetPolicy::default(),
            &server,
            &resolved(&server, socket),
            &sink,
        );

        assert!(!allowed);
        assert_eq!(
            drain(&mut events).await,
            [SessionEvent::ConnectionFailed(ConnectFailure::Blocked)]
        );
    }

    /// The refusal's one `warn`, with its fields (PR #78's review): a public
    /// address names its class with an empty range, a private one its range.
    #[tokio::test]
    async fn a_refused_socket_logs_one_warn_naming_its_class_and_range() {
        const TARGET: &str = "fleet_mc::connector::driver";
        const REFUSED: &str = "the server's address is refused before dialling";
        log_capture::install().unwrap();
        let (sink, _events) = open();
        let server: ServerAddress = "mc.example.com".parse().unwrap();
        let policy = TargetPolicy::default();

        let public = permitted(&policy, &server, &resolved(&server, "8.8.8.8:25565"), &sink);
        let private = permitted(
            &policy,
            &server,
            &resolved(&server, "192.168.1.10:25565"),
            &sink,
        );

        assert!(!public && !private);
        assert_eq!(log_capture::count_at(TARGET, Level::WARN, REFUSED), 2);
        assert_eq!(
            log_capture::count(TARGET, REFUSED),
            2,
            "no line at another level"
        );
        assert_eq!(
            log_capture::count_at(
                TARGET,
                Level::WARN,
                "server=mc.example.com socket=8.8.8.8:25565 class=public range= "
            ),
            1
        );
        assert_eq!(
            log_capture::count_at(
                TARGET,
                Level::WARN,
                "server=mc.example.com socket=192.168.1.10:25565 class=private range=rfc1918 "
            ),
            1
        );
    }

    #[tokio::test]
    async fn a_permitted_socket_leaves_the_session_going() {
        let (sink, mut events) = open();
        let server: ServerAddress = "mc.example.com".parse().unwrap();
        let listed = TargetPolicy::Checked {
            private: fleet_core::net::PrivateTargets::try_new(vec![
                "127.0.0.1/32".parse().unwrap(),
            ])
            .unwrap(),
            public: false,
        };
        let public_dialled = TargetPolicy::Checked {
            private: fleet_core::net::PrivateTargets::default(),
            public: true,
        };

        let public = permitted(
            &public_dialled,
            &server,
            &resolved(&server, "8.8.8.8:25565"),
            &sink,
        );
        let private = permitted(
            &listed,
            &server,
            &resolved(&server, "127.0.0.1:25565"),
            &sink,
        );
        let unchecked = permitted(
            &TargetPolicy::Unchecked,
            &server,
            &resolved(&server, "169.254.169.254:25565"),
            &sink,
        );

        assert!(public && private && unchecked);
        assert_eq!(drain(&mut events).await, []);
    }

    // --- Pieces ---

    #[rstest]
    #[case::domain("mc.example.com", "mc.example.com", 25_565)]
    #[case::domain_and_port("mc.example.com:25570", "mc.example.com", 25_570)]
    #[case::ipv4("192.0.2.10:25566", "192.0.2.10", 25_566)]
    #[case::ipv6("[2001:db8::1]:25567", "2001:db8::1", 25_567)]
    fn azaleas_address_comes_from_the_parts(
        #[case] server: &str,
        #[case] host: &str,
        #[case] port: u16,
    ) {
        let address = server_addr(&server.parse().unwrap());

        assert_eq!(address.host, host);
        assert_eq!(address.port, port);
    }

    /// S74's premise (ADR-0020): an address without a port reaches azalea as
    /// the one with the default port, so azalea's resolver tries the SRV
    /// record for both alike, and the two share one server key.
    #[test]
    fn an_address_without_a_port_reaches_azalea_as_the_default_port() {
        let bare = server_addr(&"mc.example.com".parse().unwrap());
        let given = server_addr(&"mc.example.com:25565".parse().unwrap());

        assert_eq!(
            (bare.host.as_str(), bare.port),
            (given.host.as_str(), given.port)
        );
        assert_eq!(bare.port, ServerAddress::DEFAULT_PORT);
    }

    #[test]
    fn the_deadline_is_the_timeout_after_the_start() {
        let started = std::time::Instant::now();

        let deadline = connect_deadline(started, SECOND);

        assert_eq!(deadline.map(Instant::into_std), Some(started + SECOND));
        assert_eq!(connect_deadline(started, Duration::MAX), None);
    }

    /// The session's handle reads the count its App keeps. With one of its own,
    /// a line from before a move would go to the next server (P18.37).
    #[test]
    fn a_sessions_app_counts_the_games_its_handle_reads() {
        let (sink, _events) = open();
        let (driver, _stop) = driver(sink, Arc::default(), loopback_resolve);
        let read = driver.games.clone();
        let app = session_app(
            driver.stamps,
            event_channel().0,
            driver.signing,
            RespawnWatchPlugin(driver.sink.control()),
            driver.games,
            driver.bot_id,
            #[cfg(feature = "fault-injection")]
            None,
        );
        let before = read.now();

        app.world().resource::<Games>().next();

        assert_ne!(read.now(), before);
    }

    #[test]
    fn worlds_counts_only_live_ones() {
        let worlds = Worlds::default();
        let kept = Arc::new(1_u8);
        let freed = Arc::new(2_u8);
        worlds.track(Arc::downgrade(&kept));
        worlds.track(Arc::downgrade(&freed));

        drop(freed);

        assert_eq!(worlds.live(), 1);
        drop(kept);
        assert_eq!(worlds.live(), 0);
    }

    #[test]
    fn an_empty_slot_has_no_client() {
        let slot = ClientSlot::default();

        assert!(slot.get().is_none());
        slot.clear();
        assert_eq!(format!("{slot:?}"), "ClientSlot { set: false }");
    }

    // --- A resolve that panics (P17.11) ---

    /// How long a step of the host thread may take: real time, on a thread
    /// of its own.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// A resolve that panics while it runs, as azalea's does when it can't
    /// build its DNS resolver.
    fn panicking_resolve(_: ServerAddr) -> Pin<Box<dyn Future<Output = Resolved>>> {
        Box::pin(core::future::poll_fn(|_| -> Poll<Resolved> {
            panic!("the DNS resolver can't be built")
        }))
    }

    /// A session's driver as `start` builds it, with `resolve` for its
    /// resolve, and the sender of its stop signal.
    fn driver(
        sink: EventSink,
        worlds: Arc<Worlds>,
        resolve: Resolve,
    ) -> (Driver, oneshot::Sender<()>) {
        let bot_id = "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap();
        let credentials = SessionCredentials::Offline {
            username: "AfkBot1".parse().unwrap(),
        };
        let (account, reports) = account(credentials, bot_id, PATIENCE);
        let (stop_tx, stop) = oneshot::channel();
        let driver = Driver {
            bot_id,
            server: "mc.example.com".parse().unwrap(),
            targets: Arc::new(TargetPolicy::default()),
            started: std::time::Instant::now(),
            connect_timeout: PATIENCE,
            account,
            reports,
            sink,
            stamps: Arc::new(LivenessStamps::new(std::time::Instant::now())),
            signing: SigningPlugin {
                online: false,
                state: Arc::new(watch::channel(SigningState::new(false)).0),
                commands: Arc::new(watch::channel(MessageCommands::default()).0),
            },
            games: Games::default(),
            slot: Arc::new(ClientSlot::default()),
            worlds,
            stop,
            ended: watch::channel(()).0,
            app_exit_timeout: PATIENCE,
            resolve,
            items: ItemTable::loaded(),
            #[cfg(feature = "fault-injection")]
            hook: None,
        };
        (driver, stop_tx)
    }

    // --- azalea's item table, waited for first (P17.15) ---

    /// A resolve to loopback, which the strictest target policy refuses: a
    /// session that got as far as its resolve ends as blocked.
    fn loopback_resolve(server: ServerAddr) -> Pin<Box<dyn Future<Output = Resolved>>> {
        Box::pin(core::future::ready(Ok(ResolvedAddr {
            server,
            socket: "127.0.0.1:25565".parse().unwrap(),
        })))
    }

    /// What a session's driver reports with `items` for azalea's item
    /// table, a connect timeout of a second and a resolve to loopback.
    async fn reported_with(items: ItemTable) -> Vec<SessionEvent> {
        let (sink, mut events) = open();
        let (mut driver, _stop) = driver(sink, Arc::default(), loopback_resolve);
        driver.items = items;
        driver.connect_timeout = SECOND;

        driver.run().await;

        drain(&mut events).await
    }

    #[tokio::test(start_paused = true)]
    async fn with_the_item_table_loaded_a_session_goes_on_to_its_resolve() {
        let reported = reported_with(ItemTable::loaded()).await;

        assert_eq!(
            reported,
            [SessionEvent::ConnectionFailed(ConnectFailure::Blocked)]
        );
    }

    /// A table that couldn't be loaded ends the session at its start as
    /// crashed, before its resolve, with one `warn`.
    #[tokio::test(start_paused = true)]
    async fn a_failed_item_table_ends_the_session_as_crashed_before_its_resolve() {
        log_capture::install().unwrap();

        let reported = reported_with(ItemTable::failed()).await;

        assert_eq!(
            reported,
            [SessionEvent::Disconnected(DisconnectReason::SessionCrashed)]
        );
        assert_eq!(
            log_capture::count_at(
                "fleet_mc::connector::driver",
                Level::WARN,
                "azalea's item table isn't there, so the session ended as crashed"
            ),
            1
        );
    }

    /// A load that takes longer than the connect timeout times the session
    /// out at its deadline, as a slow connect does.
    #[tokio::test(start_paused = true)]
    async fn an_item_table_still_loading_at_the_connect_deadline_times_the_session_out() {
        let (items, _loading) = ItemTable::loading();

        let reported = reported_with(items).await;

        assert_eq!(
            reported,
            [SessionEvent::ConnectionFailed(ConnectFailure::TimedOut)]
        );
    }

    /// azalea's resolver panics if it can't build its DNS resolver, which
    /// our build has no way to make happen. If it did, that bot's session
    /// would end as crashed, its host thread would take the next job, and
    /// no World would be left: the session had none yet. Real time: the
    /// driver runs on a host thread of its own.
    #[tokio::test]
    async fn a_resolve_that_panics_ends_the_session_as_crashed_and_spares_the_thread() {
        use fleet_core::mc::SessionEvents as _;
        log_capture::install().unwrap();
        let pool = McHostPool::new(&McConfig::default());
        let (sink, mut events) = open();
        let worlds = Arc::new(Worlds::default());
        let (driver, _stop) = driver(sink, Arc::clone(&worlds), panicking_resolve);
        let host = pool.spawn(driver.bot_id).unwrap();

        host.start(move || driver.run()).unwrap();
        let first = time::timeout(PATIENCE, events.next()).await.unwrap();
        let after = host.run(|| async { 7 }).await;

        assert_eq!(
            first,
            Some(SessionEvent::Disconnected(DisconnectReason::SessionCrashed))
        );
        assert_eq!(after, Ok(7), "the host thread takes the next job");
        assert_eq!(
            log_capture::count_at(
                "fleet_mc::host",
                Level::WARN,
                "a job on the host thread panicked"
            ),
            1
        );
        assert_eq!(worlds.live(), 0);
        assert_eq!(drain(&mut events).await, []);
        assert_eq!(host.shutdown().await, ShutdownOutcome::Ended);
        assert_eq!(pool.live_threads(), 0);
    }
}
