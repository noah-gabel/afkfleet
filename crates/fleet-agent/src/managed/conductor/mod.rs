//! [`Conductor`]: the one task that owns every Fleet call and the mapping
//! state of a managed agent (Plan.md P10.7; ADR-0019, S65, R47–R49).
//!
//! - **One FIFO.** The stream's reader hands the eight instructions to an
//!   [`Inbox`] of [`INBOUND_QUEUE`] (the server's queue depth) and never
//!   waits: a full one ends the stream, and the next hello resyncs. Session
//!   answers go straight to the credentials, never through here.
//! - **The hello barrier** (R48): before each hello, the link queues a
//!   barrier behind what's queued, so the previous stream's instructions are
//!   applied first; the barrier drains the fleet's ready events, prepares the
//!   outbox, and answers with `snapshot_all` (bots being removed included),
//!   never with the conductor's own view. It clears what was pending, told,
//!   owed a watch or busy to remove: the reconcile resends what still holds and takes
//!   away what doesn't.
//! - **Instructions:** a full reconcile opens the outbox's gate first (R49),
//!   removes every bot the hello listed or the stream told that it leaves
//!   out, in ID order, then applies in message order; an assignment applies
//!   with its restore; an unassignment removes; an update applies only to a
//!   bot this stream told, keeping a pending apply's restore; a spec that
//!   says Stopped forgets the bot's kept grant first. A removal the fleet
//!   doesn't know is answered with `Removed` at once (S44). `SendChat` and
//!   lifecycle commands apply only while their stream lives, and die with
//!   it; a lifecycle command makes exactly one Fleet call (S49), and a chat
//!   ticket is mapped inline, so its outcome can't beat it.
//! - **A watch of a bot's live facts** (ADR-0063, F8) goes from the fleet to
//!   the outbox's lane, which sends what it tells until the server takes it
//!   back, the bot or the stream goes. One of a bot this stream didn't give
//!   is ignored with a `debug` line. One the fleet can't begin yet, since the
//!   bot waits to be applied or the fleet is slow, is answered with "nothing
//!   is known" at once and tried again every [`RETRY_TICK`].
//! - **The fleet's answers** follow the `mapping` module's tables: `Busy` and
//!   `TimedOut` stay pending and are tried again after any `Removed` and
//!   every [`RETRY_TICK`], which tries busy removals first (a bot the stream
//!   gives again leaves them; a busy removal is one `debug` line);
//!   `AtCapacity` and `AccountInUse` wait for a `Removed`, with one `warn`
//!   when the wait starts and `debug` for every retry that finds it still
//!   waiting; `AccountChanged` is an `error` naming the
//!   bot; `ShuttingDown` is dropped.
//! - **Events** go to the outbox; a `Removed` forgets the bot's kept grant.
//!   A lag is one `warn` with the count and a resync from `snapshot_all`: a
//!   status per bot, and a `Removed` only for a bot being removed that the
//!   snapshot no longer lists. Lost alerts, answers and chat are counted,
//!   never invented.
//!
//! Every Fleet call is awaited in a branch body, never as a `select!`
//! future, and the ready events are drained after each.

mod chat;
mod mapping;
mod state;

use core::time::Duration;
use std::collections::BTreeSet;
use std::sync::Arc;

use fleet_core::bot::{BotSnapshot, BotSpec, DesiredRunState, Lifecycle, StickyState};
use fleet_core::id::BotId;
use fleet_core::live::LiveParts;
use fleet_proto::control::{
    Assignment, LifecycleCommand, ScreenAnswer, ScreenOutcome, ScreenRequest, ScreenUnseen, Seen,
    SendChat, WatchFacts,
};
use fleet_runtime::{
    ChatTicket, FactsSlot, Fleet, FleetError, FleetEvent, FleetEventKind, HangNotes, LOOK_TIMEOUT,
    LookError, RuntimeClock, ScriptEvent,
};
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, warn};

use self::chat::ChatRequests;
use self::mapping::{Unapplied, Unwatched};
use self::state::{Book, Wait};
use crate::managed::credentials::{LinkGeneration, ManagedCredentials};
use crate::managed::outbound::Outbox;

/// How many instructions wait for the conductor: the server's queue depth.
pub const INBOUND_QUEUE: usize = 2048;

/// How often pending applies, owed watches and busy removals are tried again.
pub const RETRY_TICK: Duration = Duration::from_secs(1);

/// The longest the conductor waits for a look at a bot's screen: its
/// actor's own bound, and a second more.
const LOOK_WAIT: Duration = LOOK_TIMEOUT.saturating_add(Duration::from_secs(1));

/// The eight instructions of a stream, in the order the reader read them.
#[derive(Debug, Clone)]
pub enum Instruction {
    /// The full reconcile: every bot the agent should run.
    Reconcile(Vec<Assignment>),
    /// Run this bot.
    Assign(Assignment),
    /// Stop running this bot.
    Unassign(BotId),
    /// A told bot's new spec.
    Update(BotSpec),
    /// Send a user's chat message.
    SendChat(SendChat),
    /// Restart, reset or resume a bot.
    Lifecycle(LifecycleCommand),
    /// Say what a bot sees (Plan.md P16.20).
    ReadScreen(ScreenRequest),
    /// Tell these parts of a bot's live facts from now on (ADR-0063, F8).
    WatchFacts(WatchFacts),
}

/// What the conductor takes, in order.
#[derive(Debug)]
enum Inbound {
    /// An instruction of the stream of `generation`.
    Instruction {
        generation: LinkGeneration,
        instruction: Instruction,
    },
    /// The barrier before a hello: its answer is the hello's snapshot.
    Barrier(oneshot::Sender<Result<Vec<BotSnapshot>, FleetError>>),
}

/// The conductor's FIFO, as the link holds it. Clones share it.
#[derive(Debug, Clone)]
pub struct Inbox(mpsc::Sender<Inbound>);

/// The FIFO was full, or the conductor is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InboxError {
    /// [`INBOUND_QUEUE`] instructions wait already.
    #[error("the conductor's queue is full")]
    Full,
    /// The conductor ended.
    #[error("the conductor ended")]
    Gone,
}

impl Inbox {
    /// Queues `instruction` of the stream of `generation`, never waiting.
    ///
    /// # Errors
    /// [`InboxError`].
    pub fn instruction(
        &self,
        generation: LinkGeneration,
        instruction: Instruction,
    ) -> Result<(), InboxError> {
        self.0
            .try_send(Inbound::Instruction {
                generation,
                instruction,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => InboxError::Full,
                mpsc::error::TrySendError::Closed(_) => InboxError::Gone,
            })
    }

    /// The barrier before a hello (R48): once everything queued is applied,
    /// the hello's snapshot. The caller bounds the wait.
    ///
    /// # Errors
    /// [`BarrierError`].
    pub async fn barrier(&self) -> Result<Vec<BotSnapshot>, BarrierError> {
        let (reply, answer) = oneshot::channel();
        // Waits for room: the previous stream's instructions drain first.
        self.0
            .send(Inbound::Barrier(reply))
            .await
            .map_err(|_| BarrierError::Gone)?;
        answer
            .await
            .map_err(|_| BarrierError::Gone)?
            .map_err(BarrierError::Fleet)
    }
}

/// Why the barrier gave no snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BarrierError {
    /// The conductor ended.
    #[error("the conductor ended")]
    Gone,
    /// The fleet didn't give its snapshot.
    #[error("the fleet's snapshot failed: {0}")]
    Fleet(FleetError),
}

/// The conductor's FIFO, as the conductor reads it: what the [`Inbox`] queued.
#[derive(Debug)]
pub struct Instructions(mpsc::Receiver<Inbound>);

/// A new FIFO of [`INBOUND_QUEUE`] instructions.
#[must_use]
pub fn inbox() -> (Inbox, Instructions) {
    let (sender, receiver) = mpsc::channel(INBOUND_QUEUE);
    (Inbox(sender), Instructions(receiver))
}

/// Everything a conductor is built from.
#[derive(Debug)]
pub struct ConductorParts {
    /// The fleet it drives.
    pub fleet: Fleet,
    /// The fleet's events, subscribed before its supervisor runs.
    pub events: broadcast::Receiver<FleetEvent>,
    /// Where events and answers go.
    pub outbox: Outbox,
    /// The managed credentials, whose kept grants it forgets.
    pub credentials: Arc<ManagedCredentials<Outbox>>,
    /// What's noted of the bots' hangs: it forgets the ones of bots that
    /// aren't this agent's any more.
    pub hangs: HangNotes,
    /// Its FIFO.
    pub inbound: Instructions,
    /// The run's clock, for the `Removed`s it answers itself.
    pub clock: RuntimeClock,
    /// `[runtime] max_bots`: the most pending applies.
    pub max_bots: usize,
    /// `[runtime] chat_queue`: with `max_bots`, the most chat tickets
    /// waiting.
    pub chat_queue: usize,
    /// `[runtime] event_buffer`: the most events drained after a call.
    pub event_buffer: usize,
}

/// The conductor; see the [module docs](self).
#[derive(Debug)]
pub struct Conductor {
    fleet: Fleet,
    events: broadcast::Receiver<FleetEvent>,
    events_open: bool,
    outbox: Outbox,
    credentials: Arc<ManagedCredentials<Outbox>>,
    hangs: HangNotes,
    inbound: mpsc::Receiver<Inbound>,
    clock: RuntimeClock,
    event_buffer: usize,
    book: Book,
    tickets: ChatRequests<ChatTicket>,
    /// A lag's resync that failed, tried again on the tick.
    resync_owed: bool,
    /// The looks at bots' screens being waited for, at most `max_looks`,
    /// each answered on its own stream (Plan.md P16.20).
    looks: JoinSet<(LinkGeneration, ScreenAnswer)>,
    /// `[runtime] max_bots`: the most looks waited for at once.
    max_looks: usize,
}

impl Conductor {
    /// A conductor of `parts`.
    #[must_use]
    pub fn new(parts: ConductorParts) -> Self {
        Self {
            fleet: parts.fleet,
            events: parts.events,
            events_open: true,
            outbox: parts.outbox,
            credentials: parts.credentials,
            hangs: parts.hangs,
            inbound: parts.inbound.0,
            clock: parts.clock,
            event_buffer: parts.event_buffer,
            book: Book::new(parts.max_bots),
            tickets: ChatRequests::new(parts.max_bots.saturating_mul(parts.chat_queue)),
            resync_owed: false,
            looks: JoinSet::new(),
            max_looks: parts.max_bots,
        }
    }

    /// Runs until `stop`.
    pub async fn run(mut self, stop: CancellationToken) {
        let mut tick = tokio::time::interval(RETRY_TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                // Every branch is cancel-safe: the token, `mpsc::recv`,
                // `Interval::tick` and `broadcast::recv` lose nothing when
                // another wins; the Fleet calls run in the bodies.
                () = stop.cancelled() => return,
                inbound = self.inbound.recv() => match inbound {
                    Some(inbound) => self.take(inbound).await,
                    // The run keeps an inbox until it ends.
                    None => return stop.cancelled().await,
                },
                _ = tick.tick() => self.tick().await,
                received = self.events.recv(), if self.events_open => {
                    self.received(received).await;
                }
                // Cancel-safe too: a look's task that loses waits in the set.
                Some(looked) = self.looks.join_next(), if !self.looks.is_empty() => {
                    match looked {
                        Ok((generation, answer)) => self.outbox.screen(generation, answer),
                        // Its server times the request out.
                        Err(error) => warn!(%error, "a look at a bot's screen failed"),
                    }
                }
            }
            self.drain().await;
        }
    }

    /// Takes one item of the FIFO.
    async fn take(&mut self, inbound: Inbound) {
        match inbound {
            Inbound::Barrier(reply) => {
                let snapshot = self.barrier().await;
                // A link that gave up waiting has ended its attempt.
                let _ = reply.send(snapshot);
            }
            Inbound::Instruction {
                generation,
                instruction,
            } => self.instruction(generation, instruction).await,
        }
    }

    /// The hello barrier (R48).
    async fn barrier(&mut self) -> Result<Vec<BotSnapshot>, FleetError> {
        self.drain().await;
        self.outbox.prepare();
        let snapshot = self.fleet.snapshot_all().await?;
        self.book
            .barrier(snapshot.iter().map(|bot| bot.bot_id).collect());
        Ok(snapshot)
    }

    /// One instruction of the stream of `generation`.
    async fn instruction(&mut self, generation: LinkGeneration, instruction: Instruction) {
        match instruction {
            Instruction::Reconcile(assignments) => self.reconcile(generation, assignments).await,
            Instruction::Assign(assignment) => {
                self.book.tell(assignment.spec.id);
                let prior = self.book.pending_wait(assignment.spec.id);
                self.apply(assignment.spec, assignment.restore, prior).await;
            }
            Instruction::Unassign(bot) => {
                self.book.untell(bot);
                self.outbox.unwatch(bot);
                self.credentials.forget(bot);
                self.remove(bot).await;
            }
            Instruction::Update(spec) => {
                if !self.book.told(spec.id) {
                    debug!(bot_id = %spec.id, "an update of a bot this stream didn't give was dropped");
                    return;
                }
                let restore = self.book.pending_restore(spec.id);
                let prior = self.book.pending_wait(spec.id);
                self.apply(spec, restore, prior).await;
            }
            Instruction::SendChat(chat) => self.send_chat(generation, chat).await,
            Instruction::Lifecycle(command) => self.lifecycle(generation, command).await,
            Instruction::ReadScreen(request) => self.read_screen(generation, request).await,
            Instruction::WatchFacts(watch) => self.watch_facts(generation, watch).await,
        }
    }

    /// The stream's full reconcile: the gate, the removals, the applies.
    async fn reconcile(&mut self, generation: LinkGeneration, assignments: Vec<Assignment>) {
        let given: BTreeSet<BotId> = assignments
            .iter()
            .map(|assignment| assignment.spec.id)
            .collect();
        self.outbox.reconciled(generation, &given);
        // Also the ones of bots that left while the agent was away.
        self.hangs.retain(|bot| given.contains(&bot));
        for bot in self.book.reconcile(&given) {
            self.outbox.unwatch(bot);
            self.credentials.forget(bot);
            self.remove(bot).await;
        }
        let mut assignments = assignments.into_iter();
        while let Some(assignment) = assignments.next() {
            let prior = self.book.pending_wait(assignment.spec.id);
            if self.apply(assignment.spec, assignment.restore, prior).await == Outcome::EndsBatch {
                // The fleet is slow: the rest waits for the tick.
                for rest in assignments.by_ref() {
                    self.hold(rest.spec, rest.restore, Wait::Retry);
                }
            }
        }
    }

    /// Applies `spec` with `restore`, keeping it pending when the fleet
    /// says to try again. `prior` is what it waited for, if it was pending:
    /// a bot that already waited for a `Removed` was warned about once.
    async fn apply(
        &mut self,
        spec: BotSpec,
        restore: Option<StickyState>,
        prior: Option<Wait>,
    ) -> Outcome {
        let bot = spec.id;
        if spec.desired == DesiredRunState::Stopped {
            // The bot stops and stays; its session is over (S63).
            self.credentials.forget(bot);
        }
        let error = match self.fleet.apply(spec.clone(), restore).await {
            Ok(()) => {
                let _ = self.book.take_pending(bot);
                return Outcome::Applied;
            }
            Err(error) => error,
        };
        match mapping::unapplied(error) {
            Unapplied::Retry { ends_batch } => {
                self.hold(spec, restore, Wait::Retry);
                if ends_batch {
                    return Outcome::EndsBatch;
                }
            }
            Unapplied::AwaitRemoved => {
                // One warn per wait, not one per retry: every Removed retries.
                if prior == Some(Wait::Removed) {
                    debug!(bot_id = %bot, %error, "a bot still waits for another bot's removal");
                } else {
                    warn!(bot_id = %bot, %error, "a bot waits for another bot's removal");
                }
                self.hold(spec, restore, Wait::Removed);
            }
            Unapplied::Rejected => {
                error!(bot_id = %bot, %error, "the fleet refused a bot's spec; it was dropped");
                let _ = self.book.take_pending(bot);
            }
            Unapplied::Dropped => {
                debug!(bot_id = %bot, %error, "a bot's spec was dropped");
                let _ = self.book.take_pending(bot);
            }
        }
        Outcome::Pending
    }

    /// Keeps `spec` pending, or drops it with a `warn` when the book is full.
    fn hold(&mut self, spec: BotSpec, restore: Option<StickyState>, wait: Wait) {
        let bot = spec.id;
        if !self.book.hold(spec, restore, wait) {
            warn!(bot_id = %bot, "too many bots wait to be applied; this one was dropped");
        }
    }

    /// Removes `bot`; one the fleet doesn't know gets its `Removed` at once.
    async fn remove(&mut self, bot: BotId) {
        match self.fleet.remove(bot).await {
            Ok(()) => self.book.removing(bot),
            Err(FleetError::UnknownBot) => {
                // The fleet forgets what's noted of the bots it removes.
                self.hangs.forget(bot);
                self.outbox.removed(bot, self.clock.now());
            }
            Err(error @ (FleetError::Busy | FleetError::TimedOut)) => {
                debug!(bot_id = %bot, %error, "a bot's removal waits for the next tick");
                self.book.unremoved(bot);
            }
            Err(
                error @ (FleetError::ShuttingDown
                | FleetError::AtCapacity
                | FleetError::AccountChanged
                | FleetError::AccountInUse
                | FleetError::NoLiveView),
            ) => {
                debug!(bot_id = %bot, %error, "a removal was dropped");
            }
        }
    }

    /// A user's chat message, only while its stream lives.
    async fn send_chat(&mut self, generation: LinkGeneration, chat: SendChat) {
        let SendChat {
            request,
            bot_id: bot,
            message,
        } = chat;
        if !self.outbox.is_live(generation) {
            debug!(bot_id = %bot, "a chat message of an ended stream was dropped");
            return;
        }
        match self.fleet.send_chat(bot, message).await {
            // Mapped before any event is read, so its outcome finds it.
            Ok(ticket) => {
                if self.tickets.insert(ticket, request, bot).is_some() {
                    debug!(bot_id = %bot, "the oldest chat ticket was forgotten");
                }
            }
            Err(error) => {
                self.outbox
                    .chat_failed(bot, self.clock.now(), request, mapping::refused(error));
            }
        }
    }

    /// A screen request (Plan.md P16.20): one Fleet call, only while its
    /// stream lives, whose look is then waited for in [`Conductor::looks`],
    /// never here. Past as many waiting looks as the fleet runs bots, it's
    /// answered busy at once.
    async fn read_screen(&mut self, generation: LinkGeneration, request: ScreenRequest) {
        if !self.outbox.is_live(generation) {
            debug!(bot_id = %request.bot_id, "a screen request of an ended stream was dropped");
            return;
        }
        let answer = move |outcome| ScreenAnswer {
            id: request.id,
            bot_id: request.bot_id,
            outcome,
        };
        if self.looks.len() >= self.max_looks {
            let busy = answer(ScreenOutcome::Unseen(ScreenUnseen::Busy));
            self.outbox.screen(generation, busy);
            return;
        }
        let look = match self.fleet.look(request.bot_id).await {
            Ok(look) => look,
            Err(FleetError::UnknownBot) => {
                let unknown = answer(ScreenOutcome::Unseen(ScreenUnseen::UnknownBot));
                self.outbox.screen(generation, unknown);
                return;
            }
            Err(error) => {
                debug!(bot_id = %request.bot_id, %error, "a screen request was refused");
                self.outbox.screen(
                    generation,
                    answer(ScreenOutcome::Unseen(ScreenUnseen::Busy)),
                );
                return;
            }
        };
        self.looks.spawn(async move {
            // The actor answers within LOOK_TIMEOUT; this bounds the wait
            // whatever becomes of it.
            let outcome = match tokio::time::timeout(LOOK_WAIT, look.seen()).await {
                Ok(Ok(view)) => ScreenOutcome::Seen(Box::new(Seen::of(&view))),
                Ok(Err(LookError::NotOnline)) => ScreenOutcome::Unseen(ScreenUnseen::NotOnline),
                Ok(Err(LookError::Busy)) => ScreenOutcome::Unseen(ScreenUnseen::Busy),
                Ok(Err(LookError::TimedOut)) | Err(_) => {
                    ScreenOutcome::Unseen(ScreenUnseen::TimedOut)
                }
            };
            (generation, answer(outcome))
        });
    }

    /// A watch of a bot's live facts (ADR-0063, F8), only while its stream
    /// lives, in place of the bot's watch before it. An `Unassign` can cross
    /// it, so one of a bot the stream doesn't give is ignored.
    async fn watch_facts(&mut self, generation: LinkGeneration, watch: WatchFacts) {
        let WatchFacts { bot_id: bot, parts } = watch;
        if !self.outbox.is_live(generation) {
            debug!(bot_id = %bot, "a watch of an ended stream was dropped");
            return;
        }
        if parts.is_empty() {
            self.book.watched(bot);
            self.outbox.unwatch(bot);
            return;
        }
        if !self.book.told(bot) {
            debug!(bot_id = %bot, "a watch of a bot this stream didn't give was ignored");
            return;
        }
        if let Err(error) = self.begin_watch(generation, bot, parts).await {
            debug!(bot_id = %bot, %error, "a bot's live facts can't be watched yet");
            // What is true until the fleet can watch it: nothing is known. A
            // slot no session reads says so, once.
            let unread = FactsSlot::new().watch(parts);
            self.outbox.watch(generation, bot, unread);
        }
    }

    /// Asks the fleet to watch `parts` of `bot` for the stream of
    /// `generation`; what it can't begin yet is owed.
    async fn begin_watch(
        &mut self,
        generation: LinkGeneration,
        bot: BotId,
        parts: LiveParts,
    ) -> Result<(), FleetError> {
        self.book.watched(bot);
        match self.fleet.watch_facts(bot, parts).await {
            Ok(watch) => {
                self.outbox.watch(generation, bot, watch);
                Ok(())
            }
            Err(error) => {
                if matches!(mapping::unwatched(error), Unwatched::Retry { .. }) {
                    self.book.unwatched(bot, parts);
                }
                Err(error)
            }
        }
    }

    /// Tries the owed watches again.
    async fn retry_watches(&mut self) {
        let mut owed = self.book.take_unwatched().into_iter();
        // The stream that owes them: a hello's barrier forgets the ones of
        // the stream before it. None any more, and they died with it.
        let Some(generation) = self.outbox.live() else {
            return;
        };
        while let Some((bot, parts)) = owed.next() {
            if let Err(error) = self.begin_watch(generation, bot, parts).await
                && mapping::unwatched(error) == (Unwatched::Retry { ends_batch: true })
            {
                for (bot, parts) in owed.by_ref() {
                    self.book.unwatched(bot, parts);
                }
            }
        }
    }

    /// A user's lifecycle command: one Fleet call, only while its stream
    /// lives; a refusal is dropped (S49).
    async fn lifecycle(&mut self, generation: LinkGeneration, command: LifecycleCommand) {
        let LifecycleCommand {
            bot_id: bot,
            command,
        } = command;
        if !self.outbox.is_live(generation) {
            debug!(bot_id = %bot, "a lifecycle command of an ended stream was dropped");
            return;
        }
        let done = match command {
            Lifecycle::Restart => self.fleet.restart(bot).await,
            Lifecycle::Reset => self.fleet.reset(bot).await,
            Lifecycle::Resume => self.fleet.resume(bot).await,
        };
        if let Err(error) = done {
            debug!(bot_id = %bot, %error, "a lifecycle command was refused");
        }
    }

    /// The retry tick: busy removals first, as a reconcile removes before it
    /// applies; then pending applies, the watches owed to bots they may have
    /// brought, and an owed resync.
    async fn tick(&mut self) {
        for bot in self.book.take_unremoved() {
            self.remove(bot).await;
        }
        self.retry(false).await;
        self.retry_watches().await;
        if self.resync_owed {
            self.resync().await;
        }
    }

    /// Tries the pending applies again; after a `Removed`, those waiting for
    /// one too.
    async fn retry(&mut self, removed: bool) {
        let mut due = self.book.due(removed).into_iter();
        while let Some(pending) = due.next() {
            if self
                .apply(pending.spec, pending.restore, Some(pending.wait))
                .await
                == Outcome::EndsBatch
            {
                for rest in due.by_ref() {
                    self.hold(rest.spec, rest.restore, rest.wait);
                }
            }
        }
    }

    /// One `recv` of the fleet's events.
    async fn received(&mut self, received: Result<FleetEvent, RecvError>) {
        match received {
            Ok(event) => {
                if self.forward(event) {
                    self.retry(true).await;
                }
            }
            Err(RecvError::Lagged(missed)) => self.lagged(missed).await,
            Err(RecvError::Closed) => self.events_open = false,
        }
    }

    /// The ready events, at most `event_buffer`, without waiting.
    async fn drain(&mut self) {
        let mut removed = false;
        let mut lag = None;
        for _ in 0..self.event_buffer {
            match self.events.try_recv() {
                Ok(event) => removed |= self.forward(event),
                Err(TryRecvError::Lagged(missed)) => {
                    lag = Some(missed);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Closed) => {
                    self.events_open = false;
                    break;
                }
            }
        }
        if let Some(missed) = lag {
            self.lagged(missed).await;
        }
        if removed {
            self.retry(true).await;
        }
    }

    /// Hands `event` to the outbox: whether it was a `Removed`.
    fn forward(&mut self, event: FleetEvent) -> bool {
        let FleetEvent {
            bot_id: bot,
            at,
            kind,
        } = event;
        match kind {
            FleetEventKind::StateChanged(snapshot) => self.outbox.status(snapshot),
            FleetEventKind::Died => self.outbox.died(bot, at),
            FleetEventKind::ChatReceived(chat) => self.outbox.received(bot, at, chat),
            FleetEventKind::ModeChatSent { message } => self.outbox.mode_sent(bot, at, message),
            FleetEventKind::Alert(notification) => self.outbox.alert(bot, at, notification),
            FleetEventKind::ChatSent { ticket } => {
                if let Some((request, owner)) = self.tickets.take(ticket) {
                    self.outbox.chat_sent(owner, at, request);
                } else {
                    debug!(bot_id = %bot, "a chat outcome nobody waits for was dropped");
                }
            }
            FleetEventKind::ChatFailed { ticket, reason } => {
                if let Some((request, owner)) = self.tickets.take(ticket) {
                    self.outbox
                        .chat_failed(owner, at, request, mapping::failed(reason));
                } else {
                    debug!(bot_id = %bot, "a chat outcome nobody waits for was dropped");
                }
            }
            // Reported as fleet-core's types, a sent message by its key
            // alone (Plan.md P15.20, P15.23).
            FleetEventKind::Script(ScriptEvent::Status(status)) => {
                self.outbox.script_status(bot, at, status.report());
            }
            FleetEventKind::Script(ScriptEvent::Log(line)) => {
                self.outbox.script_log(bot, at, line.report());
            }
            FleetEventKind::Removed => {
                let _ = self.book.removed(bot);
                self.credentials.forget(bot);
                self.outbox.removed(bot, at);
                return true;
            }
        }
        false
    }

    /// The events lagged by `missed`: one `warn`, and a resync.
    async fn lagged(&mut self, missed: u64) {
        warn!(
            missed,
            "the agent's fleet events lagged; it resyncs from the fleet's snapshots, and the alerts, answers and chat lost are only counted"
        );
        self.resync().await;
    }

    /// A status for every bot, and a `Removed` for each bot being removed
    /// that the snapshot no longer lists.
    async fn resync(&mut self) {
        let snapshots = match self.fleet.snapshot_all().await {
            Ok(snapshots) => snapshots,
            Err(error) => {
                warn!(%error, "the fleet's snapshots for a resync failed; tried again on the tick");
                self.resync_owed = true;
                return;
            }
        };
        self.resync_owed = false;
        let present: BTreeSet<BotId> = snapshots.iter().map(|bot| bot.bot_id).collect();
        for snapshot in snapshots {
            self.outbox.status(snapshot);
        }
        for bot in self.book.vanished(&present) {
            self.credentials.forget(bot);
            self.outbox.removed(bot, self.clock.now());
        }
        self.retry(true).await;
    }
}

/// How an apply went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// The fleet took it.
    Applied,
    /// It's pending, or dropped.
    Pending,
    /// It's pending, and the fleet was slow: the batch ends here.
    EndsBatch,
}
