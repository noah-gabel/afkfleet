//! [`ChatQueue`]: a bot's outbound chat, and [`ChatDelivery`], the task that
//! sends it.

use core::convert::Infallible;
use core::num::NonZeroUsize;

use chrono::{DateTime, Utc};
use fleet_core::chat::ChatMessage;
use fleet_core::id::BotId;
use fleet_core::mc::{SessionError, SessionHandle};
use fleet_core::script::{Ident, SendId};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::order::Meant;
use super::{ChatBucket, ChatError, ChatFailure, ChatTicket, ChatTickets};
use crate::clock::RuntimeClock;
use crate::event::{FleetEvent, FleetEventKind};
use crate::failure_log::{FailureKind, FailureLog, warn_or_debug};

/// One message in a bot's chat queue.
#[derive(Debug)]
enum Outgoing {
    /// User chat, with the ticket its caller got. It's meant for no hotbar
    /// slot and no server of its own: it goes out with the slot the bot has by
    /// then, on the server it's on.
    User {
        ticket: ChatTicket,
        message: ChatMessage,
    },
    /// Chat from the bot's mode.
    Mode {
        message: ChatMessage,
        /// What it's meant for ([`LineOrder`](super::LineOrder)); `None` as for
        /// `User`.
        meant: Option<Meant>,
        /// Dropped once it's delivered ([`Queued`]).
        way: oneshot::Sender<Infallible>,
    },
    /// A declared message of the bot's script, whose runner hears what
    /// became of it.
    Script {
        send: SendId,
        key: Ident,
        message: ChatMessage,
        /// What it's meant for, as for `Mode`.
        meant: Meant,
        report: mpsc::Sender<SendOutcome>,
        /// Dropped once it's delivered ([`Queued`]).
        way: oneshot::Sender<Infallible>,
    },
}

/// A mode's message on its way through the queue: it's over once the session
/// sent it or gave it up, or the queue is closed.
#[derive(Debug)]
pub(crate) struct Queued(oneshot::Receiver<Infallible>);

impl Queued {
    /// A message's way, and what ends it when it's dropped.
    fn new() -> (oneshot::Sender<Infallible>, Self) {
        let (way, over) = oneshot::channel();
        (way, Self(over))
    }

    /// Waits until the message was delivered. Cancel-safe.
    pub(super) async fn delivered(&mut self) {
        // Nothing is ever sent: the sender's end is the news.
        let _ = (&mut self.0).await;
    }
}

/// What became of a declared message a script asked to send
/// (ADR-0037, C4): a reply's window opens only for a command the session
/// took, at the moment it took it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SendOutcome {
    /// The send, as the script's instance numbered it.
    pub(crate) send: SendId,
    /// The declared message's key.
    pub(crate) key: Ident,
    /// The finished text.
    pub(crate) message: ChatMessage,
    /// When the session answered, by the runtime's clock.
    pub(crate) at: DateTime<Utc>,
    /// Whether the session took it.
    pub(crate) result: Result<(), ChatFailure>,
}

/// The open side of a [`ChatQueue`]: where messages go while the bot is
/// Online.
#[derive(Debug)]
struct Open {
    sender: mpsc::Sender<Outgoing>,
    cancel: CancellationToken,
}

/// A bot's outbound chat queue (Plan.md P4.5; ADR-0013). The bot's actor owns
/// it.
///
/// While the bot is Online the queue is [open](Self::open): messages go to
/// the session through its [`ChatDelivery`] task, one at a time, in order.
/// Otherwise [`send`](Self::send) refuses with [`ChatError::NotOnline`]. The
/// bucket outlives the sessions, so a reconnect doesn't refill it.
#[derive(Debug)]
pub struct ChatQueue {
    bot_id: BotId,
    capacity: NonZeroUsize,
    bucket: ChatBucket,
    tickets: ChatTickets,
    open: Option<Open>,
}

impl ChatQueue {
    /// Builds a closed queue for `bot_id` that holds `capacity` messages
    /// while it's open. `bucket` is the bot's rate limit, and `tickets` the
    /// fleet's ticket counter.
    #[must_use]
    pub fn new(
        bot_id: BotId,
        capacity: NonZeroUsize,
        bucket: ChatBucket,
        tickets: ChatTickets,
    ) -> Self {
        Self {
            bot_id,
            capacity,
            bucket,
            tickets,
            open: None,
        }
    }

    /// Opens the queue for a session that just went Online. A queue that's
    /// still open for an earlier session is [closed](Self::close) first.
    ///
    /// Returns the session's [`ChatDelivery`], which the caller spawns, and
    /// the [`ModeChat`] handle for the session's mode runner. The delivery
    /// publishes on `events`, stamped by `clock`, and ends when `cancel` is
    /// cancelled, which [`close`](Self::close) does. The actor opens the
    /// queue before it starts the mode runner (ADR-0013).
    #[must_use = "nothing is sent until the delivery runs"]
    pub fn open<S: SessionHandle>(
        &mut self,
        session: S,
        events: broadcast::Sender<FleetEvent>,
        clock: RuntimeClock,
        cancel: CancellationToken,
    ) -> (ChatDelivery<S>, ModeChat) {
        self.close();
        let (sender, queue) = mpsc::channel(self.capacity.get());
        self.open = Some(Open {
            sender: sender.clone(),
            cancel: cancel.clone(),
        });
        let delivery = ChatDelivery {
            bot_id: self.bot_id,
            session,
            queue,
            events,
            clock,
            cancel,
            failures: FailureLog::default(),
        };
        let mode_chat = ModeChat {
            sender,
            bucket: self.bucket.clone(),
        };
        (delivery, mode_chat)
    }

    /// Closes the queue: the session's [`ChatDelivery`] stops and fails what's
    /// still queued with [`ChatFailure::Disconnected`].
    /// From then on [`send`](Self::send) and [`ModeChat::send`] refuse with
    /// [`ChatError::NotOnline`]. Closing a closed queue does nothing.
    ///
    /// The actor stops the mode runner before it closes the queue, so mode
    /// chat never meets a closed queue (ADR-0013).
    pub fn close(&mut self) {
        if let Some(open) = self.open.take() {
            open.cancel.cancel();
        }
    }

    /// Queues a user's chat message and returns its ticket. The outcome comes
    /// later as a `ChatSent` or `ChatFailed` event with that ticket.
    ///
    /// # Errors
    /// At once, without waiting: [`ChatError::NotOnline`] while the queue is
    /// closed, [`ChatError::QueueFull`] if the queue is full, and
    /// [`ChatError::RateLimited`] if the bucket is empty.
    pub fn send(&self, message: ChatMessage) -> Result<ChatTicket, ChatError> {
        let open = self.open.as_ref().ok_or(ChatError::NotOnline)?;
        let slot = admit(&open.sender, &self.bucket)?;
        let ticket = self.tickets.next();
        slot.send(Outgoing::User { ticket, message });
        Ok(ticket)
    }
}

/// Admits one message: reserves a queue slot, then takes a token. The slot
/// comes first, so a full queue uses up no token, and a refused message
/// gives its slot back.
fn admit<'a>(
    sender: &'a mpsc::Sender<Outgoing>,
    bucket: &ChatBucket,
) -> Result<mpsc::Permit<'a, Outgoing>, ChatError> {
    let slot = sender.try_reserve().map_err(|error| match error {
        TrySendError::Full(()) => ChatError::QueueFull,
        TrySendError::Closed(()) => ChatError::NotOnline,
    })?;
    if bucket.try_take() {
        Ok(slot)
    } else {
        Err(ChatError::RateLimited)
    }
}

/// The mode runner's handle to the chat queue of one session. Mode chat
/// shares the queue and the bucket with user chat, but has no ticket.
#[derive(Debug, Clone)]
pub struct ModeChat {
    sender: mpsc::Sender<Outgoing>,
    bucket: ChatBucket,
}

impl ModeChat {
    /// Queues a chat message of the bot's mode, meant for no hotbar slot and no
    /// server of its own, as a user's. If the session sends it, a
    /// `ModeChatSent` event follows; if it doesn't, that's only logged.
    ///
    /// # Errors
    /// As for [`ChatQueue::send`]: [`ChatError::NotOnline`] once the queue
    /// is closed, [`ChatError::QueueFull`] and [`ChatError::RateLimited`].
    pub fn send(&self, message: ChatMessage) -> Result<(), ChatError> {
        self.queue(message, None).map(drop)
    }

    /// The same for a message that's `meant` for a hotbar slot and a game, and
    /// hands out the message's way, for a selection behind it
    /// ([`LineOrder`](super::LineOrder)).
    pub(crate) fn queue(
        &self,
        message: ChatMessage,
        meant: Option<Meant>,
    ) -> Result<Queued, ChatError> {
        let (way, queued) = Queued::new();
        admit(&self.sender, &self.bucket)?.send(Outgoing::Mode {
            message,
            meant,
            way,
        });
        Ok(queued)
    }

    /// Queues a declared message of the bot's script, `meant` for a hotbar slot
    /// and a game, at the bot's own chat rate like every other message. What
    /// becomes of it comes on `report`: sent, or why not. If `report` is full
    /// the outcome is lost, and a window that waited for it never opens.
    ///
    /// # Errors
    /// As for [`send`](Self::send); nothing is reported then.
    pub(crate) fn send_script(
        &self,
        send: SendId,
        key: Ident,
        message: ChatMessage,
        meant: Meant,
        report: &mpsc::Sender<SendOutcome>,
    ) -> Result<Queued, ChatError> {
        let (way, queued) = Queued::new();
        admit(&self.sender, &self.bucket)?.send(Outgoing::Script {
            send,
            key,
            message,
            meant,
            report: report.clone(),
            way,
        });
        Ok(queued)
    }

    /// Takes one message's worth of the bot's chat rate, for a message
    /// that goes to the session past the queue: `on_stop`'s. `false` if
    /// the rate is used up.
    pub(crate) fn take_token(&self) -> bool {
        self.bucket.try_take()
    }
}

/// Sends one session's queued chat, one message at a time, and publishes the
/// outcomes. [`ChatQueue::open`] returns it; the bot's actor spawns
/// [`run`](Self::run) next to the session.
#[derive(Debug)]
pub struct ChatDelivery<S> {
    bot_id: BotId,
    session: S,
    queue: mpsc::Receiver<Outgoing>,
    events: broadcast::Sender<FleetEvent>,
    clock: RuntimeClock,
    cancel: CancellationToken,
    failures: FailureLog,
}

impl<S: SessionHandle> ChatDelivery<S> {
    /// Sends queued messages until the queue is closed, then fails the ones
    /// still queued with
    /// [`ChatFailure::Disconnected`].
    pub async fn run(mut self) {
        loop {
            let next = tokio::select! {
                biased;
                // Both branches are cancel-safe: neither loses a message when
                // the other one wins. Cancellation comes first, so nothing is
                // sent once the queue is closed.
                () = self.cancel.cancelled() => break,
                next = self.queue.recv() => next,
            };
            // `None`: every sending end is gone, so nothing more can come.
            let Some(outgoing) = next else { break };
            self.deliver(outgoing).await;
        }
        self.fail_queued();
    }

    /// Sends one message and publishes or logs the outcome. A send that's
    /// already running finishes even if the queue is closed meanwhile, so its
    /// outcome is the real one. It needs no timeout of its own: every
    /// `SessionHandle` call has one.
    async fn deliver(&mut self, outgoing: Outgoing) {
        match outgoing {
            Outgoing::User { ticket, message } => {
                let kind = match self.session.send_chat(message, None).await {
                    Ok(()) => FleetEventKind::ChatSent { ticket },
                    Err(error) => {
                        debug!(ticket = ticket.get(), %error, "user chat wasn't sent");
                        FleetEventKind::ChatFailed {
                            ticket,
                            reason: ChatFailure::from(error),
                        }
                    }
                };
                self.publish(kind);
            }
            Outgoing::Mode {
                message,
                meant,
                way,
            } => {
                // One copy goes to the session, the other into the event.
                let sent = self.hand_over(message.clone(), meant).await;
                drop(way);
                match sent {
                    Ok(()) => self.publish(FleetEventKind::ModeChatSent { message }),
                    // fleet-mc already warns about `ChatUnavailable` once per
                    // session. `Closed` only means the session has ended,
                    // and the actor closes the queue then: no fault worth a
                    // warning, as for the mode runner (ADR-0013).
                    Err(error @ (SessionError::ChatUnavailable | SessionError::Closed)) => {
                        debug!(%error, "mode chat wasn't sent; skipped");
                    }
                    Err(error) => {
                        let level = self.failures.level(FailureKind::Session(error));
                        warn_or_debug!(level, %error, "mode chat wasn't sent; skipped");
                    }
                }
            }
            Outgoing::Script {
                send,
                key,
                message,
                meant,
                report,
                way,
            } => {
                let result = self.hand_over(message.clone(), Some(meant)).await;
                drop(way);
                if result.is_ok() {
                    self.publish(FleetEventKind::ModeChatSent {
                        message: message.clone(),
                    });
                } else if let Err(error) = result {
                    debug!(%error, "a message of the bot's script wasn't sent");
                }
                Self::report(
                    &report,
                    SendOutcome {
                        send,
                        key,
                        message,
                        at: self.clock.now(),
                        result: result.map_err(ChatFailure::from),
                    },
                );
            }
        }
    }

    /// Hands a mode's message to the session, with what it's `meant` for.
    async fn hand_over(
        &self,
        message: ChatMessage,
        meant: Option<Meant>,
    ) -> Result<(), SessionError> {
        match meant {
            Some(Meant { game, slot }) => self.session.send_chat_in(game, message, slot).await,
            None => self.session.send_chat(message, None).await,
        }
    }

    /// Tells a script's runner what became of its send. A runner that's
    /// gone, or too far behind to take it, opens no window for it.
    fn report(report: &mpsc::Sender<SendOutcome>, outcome: SendOutcome) {
        if report.try_send(outcome).is_err() {
            debug!("a script's send outcome wasn't taken; its window stays closed");
        }
    }

    /// Closes the queue and fails what's still in it: user chat with
    /// [`ChatFailure::Disconnected`], mode chat with a log entry.
    fn fail_queued(&mut self) {
        self.queue.close();
        while let Ok(outgoing) = self.queue.try_recv() {
            match outgoing {
                Outgoing::User { ticket, .. } => self.publish(FleetEventKind::ChatFailed {
                    ticket,
                    reason: ChatFailure::Disconnected,
                }),
                Outgoing::Mode { .. } => debug!("mode chat dropped: the queue was closed"),
                Outgoing::Script {
                    send,
                    key,
                    message,
                    report,
                    ..
                } => Self::report(
                    &report,
                    SendOutcome {
                        send,
                        key,
                        message,
                        at: self.clock.now(),
                        result: Err(ChatFailure::Disconnected),
                    },
                ),
            }
        }
    }

    fn publish(&self, kind: FleetEventKind) {
        let event = FleetEvent {
            bot_id: self.bot_id,
            at: self.clock.now(),
            kind,
        };
        // An error only means nobody subscribes right now, so nobody misses
        // the event.
        let _ = self.events.send(event);
    }
}
