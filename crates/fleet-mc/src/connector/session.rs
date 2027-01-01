//! [`McSession`]: the actor's handle to one azalea session.

use core::fmt;
use core::future::Future;
use core::time::Duration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use azalea::Client;
use fleet_core::chat::ChatMessage;
use fleet_core::hud::Sidebar;
use fleet_core::id::BotId;
use fleet_core::live::{LiveFacts, LiveParts};
use fleet_core::live_view::{Draft, ViewAsk};
use fleet_core::mc::{
    Game, Guards, Liveness, MenuCommand, MenuError, Observation, SessionError, SessionHandle,
};
use fleet_core::mode::{GameAction, HotbarSlot};
use tokio::sync::{RwLock, oneshot, watch};
use tokio::time::{self, Instant};
use tracing::{debug, info, warn};

use super::driver::ClientSlot;
use crate::actions::{self, Chatted, Selected, Turn, Unproven, Unsure};
use crate::command_tree::MessageCommands;
use crate::events::{BridgeControl, LivenessStamps, Phase};
use crate::host::HostThread;
use crate::hud;
use crate::live;
use crate::menu::Games;
use crate::script;
use crate::signing::{self, Decision, Kind, SigningState};
use crate::view;

/// How much longer than the driver's own wait for azalea's runner
/// [`disconnect`](McSession::disconnect) waits for the driver to end, before
/// it shuts the host thread down regardless.
const DRIVER_GRACE: Duration = Duration::from_secs(1);

/// How long a chat line waits at most for the server's word that it has read
/// what the bot did before it: far more than a round trip and a server's tick,
/// and less than a script's end has for its last message (2 s by default).
///
/// After that a line behind a close or a click goes out all the same, as a
/// server that never answers must not hold the bot's chat; ADR-0036's rules
/// for a screen that opens before the reply hold then (R1; Plan.md P18.33). One
/// behind a hotbar slot the fleet selected isn't sent: a command would be run
/// with an item nobody knows (P18.36). A selection waits no longer for the
/// server to have read a line before it, and is then made.
pub(super) const REPLY_PATIENCE: Duration = Duration::from_secs(1);

/// The handle to one azalea session (the `SessionHandle` of
/// [`AzaleaConnector`](super::AzaleaConnector)). Clones control the same
/// session.
///
/// Every call runs on the session's host thread and waits for the answer
/// with the job timeout, so none blocks the caller's runtime. Before the bot
/// has joined, calls fail with [`SessionError::NotInWorld`]; once the session
/// ended or is torn down, with [`SessionError::Closed`].
#[derive(Clone)]
pub struct McSession {
    inner: Arc<Inner>,
}

struct Inner {
    bot_id: BotId,
    host: HostThread,
    slot: Arc<ClientSlot>,
    stamps: Arc<LivenessStamps>,
    control: BridgeControl,
    /// Taken by the first `disconnect()`. Dropping it, with the last handle,
    /// stops the driver too.
    stop: Mutex<Option<oneshot::Sender<()>>>,
    /// Closes when the driver has ended.
    driver_ended: watch::Receiver<()>,
    /// How long `disconnect()` waits for the driver to end.
    driver_wait: Duration,
    /// Where the session's chat signing is, published by its App.
    signing: watch::Receiver<SigningState>,
    /// The server's commands with a message argument, published by its App.
    commands: watch::Receiver<MessageCommands>,
    /// Which game the bot is in, counted by its App.
    games: Games,
    /// How long after the game state chat may wait for signing.
    chat_signing_timeout: Duration,
    /// How long chat waits for a screen's or a slot's reply, and a selection
    /// for a line's ([`REPLY_PATIENCE`]).
    reply_patience: Duration,
    /// Which of a text and a selection was asked for first: a text holds it
    /// shared until it's sent or given up, and a selection alone. Whoever asks
    /// first gets it first, so a selection goes behind the texts before it, and
    /// a text behind the selection before it.
    order: RwLock<()>,
    /// Whether unavailable chat was logged at `warn` already.
    warned_chat_unavailable: AtomicBool,
    /// Whether a refused command with a message was logged at `warn`
    /// already.
    warned_command_unavailable: AtomicBool,
    /// Whether a text that wasn't sent for its hotbar slot was logged at
    /// `warn` already.
    warned_slot_unsure: AtomicBool,
    /// Whether it was logged already that a server keeps no hand for the bot.
    said_no_hand: AtomicBool,
}

impl fmt::Debug for McSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McSession")
            .field("bot_id", &self.inner.bot_id)
            .field("host", &self.inner.host)
            .finish_non_exhaustive()
    }
}

/// What a session's handle is built from.
pub(super) struct Parts {
    pub(super) bot_id: BotId,
    pub(super) host: HostThread,
    pub(super) slot: Arc<ClientSlot>,
    pub(super) stamps: Arc<LivenessStamps>,
    pub(super) control: BridgeControl,
    pub(super) stop: oneshot::Sender<()>,
    pub(super) driver_ended: watch::Receiver<()>,
    pub(super) app_exit_timeout: Duration,
    pub(super) signing: watch::Receiver<SigningState>,
    pub(super) commands: watch::Receiver<MessageCommands>,
    pub(super) games: Games,
    pub(super) chat_signing_timeout: Duration,
    pub(super) reply_patience: Duration,
}

impl McSession {
    pub(super) fn new(parts: Parts) -> Self {
        Self {
            inner: Arc::new(Inner {
                bot_id: parts.bot_id,
                host: parts.host,
                slot: parts.slot,
                stamps: parts.stamps,
                control: parts.control,
                stop: Mutex::new(Some(parts.stop)),
                driver_ended: parts.driver_ended,
                driver_wait: parts.app_exit_timeout.saturating_add(DRIVER_GRACE),
                signing: parts.signing,
                commands: parts.commands,
                games: parts.games,
                chat_signing_timeout: parts.chat_signing_timeout,
                reply_patience: parts.reply_patience,
                order: RwLock::new(()),
                warned_chat_unavailable: AtomicBool::new(false),
                warned_command_unavailable: AtomicBool::new(false),
                warned_slot_unsure: AtomicBool::new(false),
                said_no_hand: AtomicBool::new(false),
            }),
        }
    }

    /// Runs `work` with the session's `Client` on its host thread, if the bot
    /// is in a world.
    fn call<T>(
        &self,
        work: impl FnOnce(&Client) -> Result<T, SessionError> + Send + 'static,
    ) -> impl Future<Output = Result<T, SessionError>> + Send + 'static
    where
        T: Send + 'static,
    {
        self.call_in(None, work)
    }

    /// [`call`](Self::call), for one that was asked for in `game` and may have
    /// waited since, here or on its way here: in another game it's
    /// [`SessionError::NotInWorld`], and nothing is done (Plan.md P18.37).
    fn call_in<T>(
        &self,
        game: Option<Game>,
        work: impl FnOnce(&Client) -> Result<T, SessionError> + Send + 'static,
    ) -> impl Future<Output = Result<T, SessionError>> + Send + 'static
    where
        T: Send + 'static,
    {
        let job = match self.inner.control.phase() {
            Phase::Starting => Err(SessionError::NotInWorld),
            Phase::Ended | Phase::Closed => Err(SessionError::Closed),
            Phase::Joined => {
                let slot = Arc::clone(&self.inner.slot);
                let games = self.inner.games.clone();
                Ok(self.inner.host.run(move || async move {
                    // The host thread counts the games, so none begins in a job.
                    if game.is_some_and(|game| games.now() != game) {
                        debug!(
                            "the server the bot was on when this was asked for has it no more; nothing done"
                        );
                        return Err(SessionError::NotInWorld);
                    }
                    // The `Client` is cloned only here, on the host thread.
                    match slot.get() {
                        Some(client) => work(&client),
                        // The driver has let go of it: the bot has left.
                        None => Err(SessionError::NotInWorld),
                    }
                }))
            }
        };
        async move { job?.await? }
    }

    /// Logs, once per session, that chat can't go out because it can't be
    /// signed. Later refusals only return the error.
    fn chat_unavailable(&self) {
        if !self
            .inner
            .warned_chat_unavailable
            .swap(true, Ordering::Relaxed)
        {
            let signing = self.inner.signing.borrow().signing;
            warn!(
                bot_id = %self.inner.bot_id,
                ?signing,
                "the server requires signed chat and the session can't sign it, so chat fails until it can"
            );
        }
    }

    /// Logs, once per session, that commands with a message argument can't
    /// go out on this server: it requires signed chat, and azalea signs no
    /// command (ADR-0020, S2). Never the command itself; later refusals only
    /// return the error.
    fn command_unavailable(&self) {
        if !self
            .inner
            .warned_command_unavailable
            .swap(true, Ordering::Relaxed)
        {
            warn!(
                bot_id = %self.inner.bot_id,
                "the server requires signed chat, and a command with a message can't be signed, so such commands fail on this server"
            );
        }
    }

    /// Logs the refusal of a message of `kind` once per session, in its own
    /// words.
    fn unavailable(&self, kind: Kind) {
        match kind {
            Kind::CommandWithMessage => self.command_unavailable(),
            Kind::Chat | Kind::Command => self.chat_unavailable(),
        }
    }

    /// Logs, once per session, that a text wasn't sent because nobody knows
    /// which item the server would run it with. Never the text itself; later
    /// ones only return the error.
    fn slot_unsure(&self, why: Unsure) {
        if !self.inner.warned_slot_unsure.swap(true, Ordering::Relaxed) {
            warn!(
                bot_id = %self.inner.bot_id,
                ?why,
                "a chat line behind a selected hotbar slot wasn't sent: the server didn't say in time that it has the slot, or has another one"
            );
        }
    }

    /// Logs why a text went out though the server never said which hotbar slot
    /// it has. Never the text itself. That a server keeps no hand for the bot
    /// is said once per session.
    fn slot_unproven(&self, why: Unproven) {
        match why {
            Unproven::NoHand => {
                if !self.inner.said_no_hand.swap(true, Ordering::Relaxed) {
                    info!(
                        bot_id = %self.inner.bot_id,
                        "the server keeps no hotbar slot for the bot, as one that only lets it log in: chat lines don't wait for one there"
                    );
                }
            }
            Unproven::EmptyHands => debug!(
                bot_id = %self.inner.bot_id,
                "a chat line went out without the server's word on the hotbar slot: nothing is in any it may have"
            ),
        }
    }

    /// Selects the hotbar slot `slot`, behind every text the session was given
    /// before: they're meant for the slot the bot had then (Plan.md P18.36).
    ///
    /// It waits for each of them, no longer than they may wait themselves
    /// ([`send_chat`](SessionHandle::send_chat)), and then `reply_patience` at
    /// most for the server's word that it has read the last one. It's for the
    /// `game` it was asked for in: once a proxy has moved the bot, it isn't made.
    async fn select(&self, slot: HotbarSlot, game: Game) -> Result<(), SessionError> {
        // No timeout of its own: every text and selection before it has one.
        let _turn = self.inner.order.write().await;
        let patience = self.inner.reply_patience;
        let called = Instant::now();
        let deadline = called.checked_add(patience).unwrap_or(called);
        loop {
            let wait = if Instant::now() < deadline {
                patience
            } else {
                Duration::ZERO
            };
            let selected = self
                .call_in(Some(game), move |client| {
                    actions::select(client, slot, wait)
                })
                .await?;
            match selected {
                Selected::Done => return Ok(()),
                Selected::Held(mut reply) => {
                    debug!(
                        bot_id = %self.inner.bot_id,
                        "a hotbar slot waits until the server has read the bot's last chat line"
                    );
                    let _ = time::timeout_at(deadline, reply.changed()).await;
                }
            }
        }
    }

    /// Performs `action`, in `game` alone if it's for one.
    fn act(
        &self,
        game: Option<Game>,
        action: GameAction,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let finite = actions::has_finite_angles(&action);
        if !finite {
            warn!(
                bot_id = %self.inner.bot_id,
                ?action,
                "skipped a game action with a non-finite angle; mode validation should have refused it"
            );
        }
        let job = match action {
            // It may wait, so it's for one game, whoever asks.
            GameAction::SelectHotbarSlot { slot } => {
                Err((slot, game.unwrap_or_else(|| self.inner.games.now())))
            }
            // Its job is posted right here, as every call's is.
            action => Ok(self.call_in(game, move |client| {
                if finite {
                    actions::perform(client, action)
                } else {
                    Ok(())
                }
            })),
        };
        async move {
            match job {
                Ok(job) => job.await,
                Err((slot, game)) => self.select(slot, game).await,
            }
        }
    }

    /// Locks the stop signal, poison-tolerantly: it holds a plain value.
    fn lock_stop(&self) -> MutexGuard<'_, Option<oneshot::Sender<()>>> {
        self.inner
            .stop
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl SessionHandle for McSession {
    /// Skips an action with a non-finite angle and logs it, as a safety net
    /// behind mode validation (ADR-0010). A hotbar slot waits behind the texts
    /// before it (`McSession::select`).
    fn perform(&self, action: GameAction) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.act(None, action)
    }

    /// Asked again on the host thread, right before the action (`call_in`).
    fn perform_in(
        &self,
        game: Game,
        action: GameAction,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.act(Some(game), action)
    }

    fn game(&self) -> Game {
        self.inner.games.now()
    }

    fn send_chat(
        &self,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.send_chat_in(self.game(), message, meant)
    }

    /// A chat message on a server that enforces secure chat waits for
    /// azalea's chat-signing session, at most until `chat_signing_timeout`
    /// after the bot entered the game, and fails with
    /// [`SessionError::ChatUnavailable`] if it can't be signed: azalea would
    /// send it unsigned, and the server would drop it (ADR-0011). A command
    /// with a message argument, by the server's command tree, fails the same
    /// way there at once, since azalea signs no command (ADR-0020, S2).
    /// Other commands and offline accounts never wait for signing.
    ///
    /// Any text waits for the server's reply to what the bot did in a screen
    /// before it, at most a second: a server may run a command ahead of the
    /// bot's close or click (ADR-0036, R1; Plan.md P18.33). The wait is the
    /// caller's, never the host thread's, and every check is made again in
    /// the job that sends.
    ///
    /// It waits as long for the server's word that it has read which hotbar
    /// slot the fleet selected, and fails with
    /// [`SessionError::SlotUnconfirmed`] if that doesn't come, and with
    /// [`SessionError::AnotherSlot`] if the bot has another slot selected than
    /// `meant`, once the fleet selected one: nothing was sent then, since a
    /// command is run with the item in the hand (P18.36).
    ///
    /// Wherever it waited, here or on its way here, it's for `game`, the server
    /// the bot was on as it was asked for: as soon as a proxy begins to move the
    /// bot, it's [`SessionError::NotInWorld`] and never sent to the next server
    /// (P18.37). That holds for the wait for its signature too, however long the
    /// signing takes.
    fn send_chat_in(
        &self,
        game: Game,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let session = self.clone();
        async move {
            // No timeout of its own: what holds it has one ([`Self::select`]).
            let _turn = session.inner.order.read().await;
            // azalea sends text starting with `/` as a command, never signed
            // (ADR-0008 §7): only plain chat waits for signing.
            let timeout = session.inner.chat_signing_timeout;
            if !message.is_command() && session.inner.control.phase() == Phase::Joined {
                let mut signing = session.inner.signing.clone();
                let games = &session.inner.games;
                let over = || games.now() != game;
                let ready = signing::signed_chat_ready(&mut signing, over, timeout).await;
                if ready == Err(SessionError::ChatUnavailable) {
                    session.chat_unavailable();
                }
                ready?;
            }
            let patience = session.inner.reply_patience;
            // From when it first had to wait, so that whatever it asked the
            // server by then has been open for the whole patience at the end.
            let mut deadline = None;
            loop {
                let signing = session.inner.signing.clone();
                let commands = session.inner.commands.clone();
                let message = message.clone();
                let turn = Turn {
                    may_wait: deadline.is_none_or(|deadline| Instant::now() < deadline),
                    meant,
                    patience,
                };
                // `ChatMessage` already keeps to azalea's limits, so nothing
                // is dropped or cut silently.
                let chatted = session
                    .call_in(Some(game), move |client| {
                        // Decided on the host thread, right before the
                        // message goes out, so neither unsigned chat nor a
                        // command whose message needs a signature ever slips
                        // out, nor anything while the server doesn't have the
                        // bot in the game (P18.33). A refusal names the kind
                        // decided here, so its warning has the right words
                        // (PR #59's review).
                        actions::chat(client, message.as_str(), turn, || {
                            sendable(&signing, &commands, &message, timeout)
                        })
                    })
                    .await?;
                match chatted {
                    Chatted::Sent(unproven) => {
                        if let Some(why) = unproven {
                            session.slot_unproven(why);
                        }
                        return Ok(());
                    }
                    Chatted::Refused(kind) => {
                        session.unavailable(kind);
                        return Err(SessionError::ChatUnavailable);
                    }
                    Chatted::Unsure(why) => {
                        session.slot_unsure(why);
                        return Err(match why {
                            Unsure::Unread => SessionError::SlotUnconfirmed,
                            Unsure::AnotherSlot => SessionError::AnotherSlot,
                        });
                    }
                    // A reply, the deadline, or the session's end: whichever
                    // it is, the job says what's next. The one deadline
                    // bounds the loop, however many replies come.
                    Chatted::Held(mut reply) => {
                        debug!(
                            bot_id = %session.inner.bot_id,
                            "a chat line waits until the server has read what the bot did before it"
                        );
                        let until = *deadline.get_or_insert_with(|| {
                            let now = Instant::now();
                            now.checked_add(patience).unwrap_or(now)
                        });
                        let _ = time::timeout_at(until, reply.changed()).await;
                    }
                }
            }
        }
    }

    fn observe(&self) -> impl Future<Output = Result<Observation, SessionError>> + Send {
        self.call(script::observe)
    }

    /// A bot that isn't in a world has none, which is an answer.
    fn facts(
        &self,
        parts: LiveParts,
    ) -> impl Future<Output = Result<LiveFacts, SessionError>> + Send {
        let known =
            self.call(move |client| Ok(live::read(&client.ecs.read(), client.entity, parts)));
        async move {
            match known.await {
                Err(SessionError::NotInWorld) => Ok(LiveFacts::new()),
                answer => answer,
            }
        }
    }

    /// A bot that isn't in a world knows of none, which is an answer.
    fn sidebar(&self) -> impl Future<Output = Result<Sidebar, SessionError>> + Send {
        let known = self.call(move |client| Ok(hud::read(&client.ecs.read(), client.entity)));
        async move {
            match known.await {
                Err(SessionError::NotInWorld) => Ok(Sidebar::not_known()),
                answer => answer,
            }
        }
    }

    /// A bot that isn't in a world has nothing to show, which is an answer.
    fn view(
        &self,
        ask: ViewAsk,
    ) -> impl Future<Output = Result<Option<Draft>, SessionError>> + Send {
        let next = self.call(move |client| Ok(view::look(client, &ask)));
        async move {
            match next.await {
                Err(SessionError::NotInWorld) => Ok(None),
                answer => answer,
            }
        }
    }

    fn set_guards(&self, guards: Guards) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.call(move |client| script::set_guards(client, guards))
    }

    /// Decided on the host thread, against the screen and the sign
    /// editor as they are at the moment of sending (ADR-0050, ADR-0051).
    ///
    /// Each command but one names a screen or an editor, which ends with its
    /// server. The bot's own inventory is there on every server, so it opens in the
    /// game it's asked for in alone (P18.37).
    fn menu(&self, command: MenuCommand) -> impl Future<Output = Result<(), MenuError>> + Send {
        let session = self.clone();
        let game = (command == MenuCommand::OpenInventory).then(|| self.game());
        async move {
            session
                .call_in(game, move |client| {
                    Ok(crate::menu::command(client, command))
                })
                .await?
        }
    }

    fn respawn(&self) -> impl Future<Output = Result<(), SessionError>> + Send {
        let control = self.inner.control.clone();
        self.call(move |client| {
            actions::respawn(client)?;
            // In the same job: a server that respawned the bot by itself
            // left the removal and the load behind already, so no load will
            // follow to confirm it (ADR-0020, S22, S27).
            control.respawn_asked(actions::loaded(client));
            Ok(())
        })
    }

    /// Tears the session down in ADR-0008 §10's order. The bridge is closed
    /// first, so the end of the driver doesn't count as a crash; the driver
    /// then exits azalea, waits for its runner and drops the `Client`; last,
    /// the host thread is shut down, or abandoned if it hangs.
    fn disconnect(&self) -> impl Future<Output = ()> + Send {
        self.inner.control.close();
        if let Some(stop) = self.lock_stop().take() {
            // The driver may have ended already; then nobody listens.
            let _ = stop.send(());
        }
        let driver_ended = self.inner.driver_ended.clone();
        let driver_wait = self.inner.driver_wait;
        let shutdown = self.inner.host.shutdown();
        let bot_id = self.inner.bot_id;
        async move {
            if time::timeout(driver_wait, closed(driver_ended))
                .await
                .is_err()
            {
                debug!(%bot_id, "the session's driver didn't end in time; shutting its host thread down");
            }
            let outcome = shutdown.await;
            debug!(%bot_id, ?outcome, "session disconnected");
        }
    }

    fn liveness(&self) -> Liveness {
        self.inner.stamps.read()
    }
}

/// Whether `message` can go out now, given the session's `signing` and the
/// server's `commands` with a message argument: the host job's last check,
/// right before azalea sends it.
fn sendable(
    signing: &watch::Receiver<SigningState>,
    commands: &watch::Receiver<MessageCommands>,
    message: &ChatMessage,
    timeout: Duration,
) -> Result<(), Kind> {
    let state = *signing.borrow();
    let kind = signing::kind(message, &commands.borrow());
    let now = tokio::time::Instant::now();
    let past_deadline = now >= signing::deadline(state, now, timeout);
    if signing::decide(state.signing, kind, past_deadline) == Decision::Send {
        Ok(())
    } else {
        Err(kind)
    }
}

/// Waits until `receiver`'s sender is gone. It never sends.
async fn closed(mut receiver: watch::Receiver<()>) {
    while receiver.changed().await.is_ok() {}
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::signing::Signing;

    const TIMEOUT: Duration = Duration::from_secs(10);

    /// Plain chat goes out only once signing allows it; a command with a
    /// message, only where signing isn't needed (ADR-0020, S2); any other
    /// command always. A refusal names the kind the job decided, so its
    /// warning has the right words (PR #59's review).
    #[rstest]
    #[case::chat_signed("hello", &["me"], Signing::Ready, Ok(()))]
    #[case::chat_unsigned_where_it_must_be("hello", &["me"], Signing::Failed, Err(Kind::Chat))]
    #[case::an_emote_where_chat_is_signed(
        "/me waves",
        &["me"],
        Signing::Ready,
        Err(Kind::CommandWithMessage)
    )]
    #[case::an_emote_where_it_isnt_needed("/me waves", &["me"], Signing::NotNeeded, Ok(()))]
    #[case::a_command_without_a_message("/spawn", &["me"], Signing::Failed, Ok(()))]
    #[case::an_emote_before_the_tree("/me waves", &[], Signing::Ready, Ok(()))]
    #[tokio::test(start_paused = true)]
    async fn the_host_job_queues_only_what_the_server_takes(
        #[case] text: &str,
        #[case] names: &[&str],
        #[case] signing: Signing,
        #[case] expected: Result<(), Kind>,
    ) {
        let (_state, state_rx) = watch::channel(SigningState {
            signing,
            in_game_since: Some(tokio::time::Instant::now()),
        });
        let (_commands, commands_rx) = watch::channel(MessageCommands::from_names(names));
        let message: ChatMessage = text.parse().unwrap();

        assert_eq!(
            sendable(&state_rx, &commands_rx, &message, TIMEOUT),
            expected
        );
    }
}
