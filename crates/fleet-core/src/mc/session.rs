//! [`SessionHandle`]: how the runtime acts in a running session.

use core::future::Future;

use super::{Game, Guards, Liveness, MenuCommand, MenuError, Observation};
use crate::chat::ChatMessage;
use crate::hud::Sidebar;
use crate::live::{LiveFacts, LiveParts};
use crate::live_view::{Draft, ViewAsk};
use crate::mode::{GameAction, HotbarSlot};

/// Why a [`SessionHandle`] call didn't run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    /// The session has ended, or is being torn down.
    #[error("the session has ended")]
    Closed,
    /// The session's job queue is full, so the call was dropped instead of
    /// waiting.
    #[error("the session's job queue is full")]
    QueueFull,
    /// The session didn't answer in time; it may hang. The watchdog decides
    /// whether it does.
    #[error("the session didn't answer in time")]
    TimedOut,
    /// The bot isn't in a world: it hasn't joined yet, or it has left.
    #[error("the bot isn't in a world")]
    NotInWorld,
    /// The server requires signed chat and the session can't sign it, so the
    /// message wasn't sent: plain chat before the chat-signing session is set
    /// up, or a command with a message argument, which azalea never signs
    /// (ADR-0020, S2). The session itself stays up (ADR-0011).
    #[error("the server requires signed chat, and the session can't sign it")]
    ChatUnavailable,
    /// The message wasn't sent: the server didn't say in time that it has
    /// the hotbar slot the bot selected before it, so a command could be run
    /// with another item in the hand (Plan.md P18.36; ADR-0065).
    #[error("the server didn't confirm the selected hotbar slot in time")]
    SlotUnconfirmed,
    /// The message wasn't sent: the bot holds another hotbar slot than the
    /// one it was meant for, as where the server put it on another one
    /// (Plan.md P18.36; ADR-0065).
    #[error("the bot is on another hotbar slot than the message was meant for")]
    AnotherSlot,
}

/// A handle to one running Minecraft session (Plan.md P2.10; ADR-0008,
/// ADR-0010).
///
/// Clones control the same session. The calls queue work for the session's
/// host thread and wait for the answer, with a timeout; none of them blocks
/// the caller's runtime.
pub trait SessionHandle: Clone + Send + Sync + 'static {
    /// Performs a game action.
    ///
    /// The adapter skips an action with a non-finite angle and logs it, as a
    /// safety net behind mode validation (P3.6).
    ///
    /// # Errors
    /// [`SessionError::Closed`], [`SessionError::QueueFull`],
    /// [`SessionError::TimedOut`] or [`SessionError::NotInWorld`].
    fn perform(&self, action: GameAction) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Sends a chat message or a `/command`, `meant` for a hotbar slot or for
    /// none: a server runs a command with the item in the bot's hand, and the
    /// bot may have another slot selected by the time a message that waited
    /// goes out. One meant for a slot the bot isn't on then isn't sent, once
    /// a slot was selected in this session: before that, nobody asked for one.
    /// One meant for none goes out with whichever slot the bot has (Plan.md
    /// P18.36). A mode's own goes through [`send_chat_in`](Self::send_chat_in),
    /// so that it's never sent on another server than the one it was for.
    ///
    /// The answer says what became of it, so it may take a moment: an
    /// adapter may hold a line back until the server has read what the bot
    /// did right before it (fleet-mc: a second at most, ADR-0065).
    ///
    /// # Errors
    /// As for [`perform`](Self::perform), and
    /// [`SessionError::ChatUnavailable`] for a chat message the server would
    /// drop because the session can't sign it, a command with a message
    /// argument included; [`SessionError::AnotherSlot`] for one meant for
    /// another slot than the bot's; and [`SessionError::SlotUnconfirmed`]
    /// where the server doesn't say in time that it has the slot the bot
    /// selected, or where a proxy moves the bot and no server has placed it by
    /// then.
    fn send_chat(
        &self,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Which of the session's games the bot is in: a proxy that moves the bot to
    /// another of its servers begins the next one, from the moment the bot
    /// leaves the last server on (Plan.md P18.37; ADR-0065). It never waits.
    ///
    /// A mode notes it before it looks at the game, and hands it to
    /// [`perform_in`](Self::perform_in) with everything but what only lets go,
    /// and to [`send_chat_in`](Self::send_chat_in). [`perform`](Self::perform) of
    /// a hotbar slot, [`send_chat`](Self::send_chat) and
    /// [`menu`](Self::menu) of the bot's own inventory are for the game they're
    /// called in, and refused with [`SessionError::NotInWorld`] if they still
    /// wait as it ends.
    ///
    /// Provided for a session that's in one game for as long as it lives.
    ///
    /// **A type that wraps another session's handle hands on all three:** this,
    /// `perform_in` and `send_chat_in`. Without this one every game looks like the
    /// first, and what comes late is done on the next server. With this one alone
    /// the game is compared once, as the call is made: what waits behind that, in
    /// the session or on its way to where it acts, is no longer held back.
    fn game(&self) -> Game {
        Game::default()
    }

    /// [`perform`](Self::perform), asked for by what a mode saw in `game`: in
    /// another game nothing is done.
    ///
    /// Provided by asking [`game`](Self::game) as it's called. An adapter whose
    /// bot can be moved asks again right where it acts, and a type that wraps one
    /// hands the call on to it.
    ///
    /// # Errors
    /// As for [`perform`](Self::perform); [`SessionError::NotInWorld`] also in
    /// another game.
    fn perform_in(
        &self,
        game: Game,
        action: GameAction,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        // Asked for right here, not where the answer is awaited.
        let performed = (self.game() == game).then(|| self.perform(action));
        async move {
            match performed {
                Some(performed) => performed.await,
                None => Err(SessionError::NotInWorld),
            }
        }
    }

    /// [`send_chat`](Self::send_chat), asked for by what a mode saw in `game`: in
    /// another game nothing is sent, since the slot it's `meant` for holds
    /// another item there.
    ///
    /// Provided as [`perform_in`](Self::perform_in) is.
    ///
    /// # Errors
    /// As for [`send_chat`](Self::send_chat); [`SessionError::NotInWorld`] also
    /// in another game.
    fn send_chat_in(
        &self,
        game: Game,
        message: ChatMessage,
        meant: Option<HotbarSlot>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let sent = (self.game() == game).then(|| self.send_chat(message, meant));
        async move {
            match sent {
                Some(sent) => sent.await,
                None => Err(SessionError::NotInWorld),
            }
        }
    }

    /// Takes a snapshot of the game as the bot sees it right now, with
    /// where its leash is anchored: what a scripted mode's hook is given
    /// (ADR-0036, D12).
    ///
    /// # Errors
    /// As for [`perform`](Self::perform); [`SessionError::NotInWorld`] also
    /// while the bot is between worlds, where it has no position yet.
    fn observe(&self) -> impl Future<Output = Result<Observation, SessionError>> + Send;

    /// Reads `parts` of what the bot knows of itself right now: its live
    /// facts (Plan.md P18.7; ADR-0063, F7). It's cheap enough to ask several
    /// times a second: none of [`observe`](Self::observe)'s blocks and
    /// entities. A part the bot doesn't know, and every part that wasn't
    /// asked for, is absent from the answer; a bot that isn't in a world
    /// knows none, which is an answer and not an error.
    ///
    /// # Errors
    /// [`SessionError::Closed`], [`SessionError::QueueFull`] or
    /// [`SessionError::TimedOut`].
    fn facts(
        &self,
        parts: LiveParts,
    ) -> impl Future<Output = Result<LiveFacts, SessionError>> + Send;

    /// Looks at the server's sidebar as the bot was told of it up to now: its
    /// lines ([`Sidebar::lines`]), and one value of it by its label
    /// ([`Sidebar::read`]), all of one moment (Plan.md P18.11). Nothing is
    /// asked of the server, and it's cheap enough to ask several times a
    /// second. A server without a sidebar is an answer, and so is a bot that
    /// isn't in a world: its sidebar isn't known ([`Sidebar::not_known`]).
    ///
    /// **A look can fall between two packets that belong together.** Most
    /// servers write a line in several: what stands in front of a value and
    /// what stands behind it, or a line taken away and the one in its place.
    /// Packets that arrive together are read before a look; where the network
    /// parted them, a look between the two sees a line that's half the old one
    /// and half the new, a value included that never was one. So **a caller
    /// that sends a value on, stores it or acts on it waits until it stood for
    /// two looks,** some time apart: two looks in one frame are one.
    ///
    /// **That makes half a line unlikely, not impossible,** and the longer the
    /// wait, the less likely. What the network lost comes again after 200 ms
    /// or more, and a server may write the two halves in different ticks. How
    /// long to wait is the caller's to choose by what a wrong value costs it:
    /// for one that's only shown, a second is better than a game tick.
    ///
    /// It's what the server shows, and a player sees the same with one
    /// exception: where a packet nobody could read was one line more, that
    /// line may have pushed the last of the fifteen off the player's sidebar.
    /// The value read there is still the server's own.
    ///
    /// # Errors
    /// [`SessionError::Closed`], [`SessionError::QueueFull`] or
    /// [`SessionError::TimedOut`].
    fn sidebar(&self) -> impl Future<Output = Result<Sidebar, SessionError>> + Send;

    /// Looks around the bot for whoever watches it, and makes the next message of its live view
    /// (Plan.md P18.9; ADR-0076): `None` where there's nothing to tell now. So it's asked again
    /// at the bot's next tick, and a bot that isn't in a world is an answer and not an error.
    ///
    /// **Who asks tells what becomes of each message,** with a later ask or none
    /// ([`ViewAsk::fates`]). A watch that hasn't asked for some seconds has ended: the session
    /// keeps nothing of it, and the next ask begins a new picture. So does one that names another
    /// watch, which whoever lost a message on its way here asks with.
    ///
    /// A bot nobody watches costs nothing: no mark, no memory, no work.
    ///
    /// # Errors
    /// [`SessionError::Closed`], [`SessionError::QueueFull`] or [`SessionError::TimedOut`].
    /// After one a message may have been made that never arrives: ask with another
    /// [`ViewAsk::watch`].
    fn view(
        &self,
        ask: ViewAsk,
    ) -> impl Future<Output = Result<Option<Draft>, SessionError>> + Send;

    /// Sets the leash's radius and the tool guard for this session. A new
    /// session starts with [`Guards::default`]; the leash's anchor stays
    /// where it is (ADR-0036, D10, D11).
    ///
    /// # Errors
    /// As for [`perform`](Self::perform).
    fn set_guards(&self, guards: Guards) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Does something in a screen or a sign editor for a scripted mode
    /// (ADR-0036, M3, M7, M8, M16, R1; ADR-0050, ADR-0051).
    ///
    /// It's decided on the session's host thread at the moment of sending,
    /// by fleet-core's `ClickGate` and `SignDesk`, against the screen and
    /// the editor as they are then. `Ok` means it went out (or, for
    /// [`MenuCommand::OpenInventory`], that the inventory is open); an
    /// action's fate comes later as
    /// [`SessionEvent::Clicked`](super::SessionEvent::Clicked). No action
    /// goes out while an earlier one's fate is still to come or unread
    /// ([`MenuRefusal::ClickPending`](crate::script::menu::MenuRefusal::ClickPending)).
    /// Every command but [`MenuCommand::OpenInventory`] names a screen or an
    /// editor, which ends with its server; that one is for the
    /// [`game`](Self::game) it's called in.
    ///
    /// # Errors
    /// [`MenuError::Session`] as for [`perform`](Self::perform);
    /// [`MenuError::Refused`] with the gate's or the guard's reason; and
    /// [`MenuError::Sign`] with the desk's. Nothing is sent then.
    fn menu(&self, command: MenuCommand) -> impl Future<Output = Result<(), MenuError>> + Send;

    /// Asks the server to respawn the bot after it died. `Ok` means it was
    /// asked, not that the bot lives: [`SessionEvent::Respawned`] confirms
    /// that (ADR-0020, S22). A call before the `Died` was delivered, or
    /// with no death open, still asks but is never confirmed.
    ///
    /// [`SessionEvent::Respawned`]: super::SessionEvent::Respawned
    ///
    /// # Errors
    /// As for [`perform`](Self::perform).
    fn respawn(&self) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Tears the session down completely (ADR-0008 §10): exit the client,
    /// wait for its runner, drop every handle and close the host thread.
    ///
    /// It always finishes: a host thread that hangs is abandoned. Calling it
    /// again, from any clone, or after the session ended on its own is
    /// harmless.
    fn disconnect(&self) -> impl Future<Output = ()> + Send;

    /// Reads when the session last ticked and last heard from the server.
    fn liveness(&self) -> Liveness;
}

#[cfg(test)]
mod tests {
    use core::future::ready;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};
    use std::sync::{Arc, Mutex};

    use super::*;
    use rstest::rstest;

    /// A session that says which game it's in and notes what it was asked to
    /// do. All else is as the port has it.
    #[derive(Debug, Clone, Default)]
    struct Moved {
        game: Game,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Moved {
        /// The session in its game number `game`.
        fn into(game: u32) -> Self {
            Self {
                game: Game::new(game),
                ..Self::default()
            }
        }

        fn note(&self, what: String) -> impl Future<Output = Result<(), SessionError>> + Send {
            let asked = Arc::clone(&self.asked);
            async move {
                asked.lock().unwrap().push(what);
                Ok(())
            }
        }
    }

    impl SessionHandle for Moved {
        fn perform(
            &self,
            action: GameAction,
        ) -> impl Future<Output = Result<(), SessionError>> + Send {
            self.note(format!("{action:?}"))
        }

        fn send_chat(
            &self,
            message: ChatMessage,
            meant: Option<HotbarSlot>,
        ) -> impl Future<Output = Result<(), SessionError>> + Send {
            self.note(format!("{} {meant:?}", message.as_str()))
        }

        fn game(&self) -> Game {
            self.game
        }

        fn observe(&self) -> impl Future<Output = Result<Observation, SessionError>> + Send {
            ready(Err(SessionError::NotInWorld))
        }

        fn facts(
            &self,
            _: LiveParts,
        ) -> impl Future<Output = Result<LiveFacts, SessionError>> + Send {
            ready(Ok(LiveFacts::new()))
        }

        fn sidebar(&self) -> impl Future<Output = Result<Sidebar, SessionError>> + Send {
            ready(Ok(Sidebar::not_known()))
        }

        fn view(
            &self,
            _: ViewAsk,
        ) -> impl Future<Output = Result<Option<Draft>, SessionError>> + Send {
            ready(Ok(None))
        }

        fn set_guards(&self, _: Guards) -> impl Future<Output = Result<(), SessionError>> + Send {
            ready(Ok(()))
        }

        fn menu(&self, _: MenuCommand) -> impl Future<Output = Result<(), MenuError>> + Send {
            ready(Ok(()))
        }

        fn respawn(&self) -> impl Future<Output = Result<(), SessionError>> + Send {
            ready(Ok(()))
        }

        fn disconnect(&self) -> impl Future<Output = ()> + Send {
            ready(())
        }

        fn liveness(&self) -> Liveness {
            unreachable!("no test here asks for it")
        }
    }

    /// The answer of a call that never waits.
    fn answer<T>(call: impl Future<Output = T>) -> T {
        match pin!(call).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(answer) => answer,
            Poll::Pending => panic!("the call waits"),
        }
    }

    /// What a mode asks for in the game it saw is done in that game alone: a
    /// proxy may have moved the bot since (Plan.md P18.37).
    #[rstest]
    #[case::the_same_game(3, 3, true)]
    #[case::a_later_game(4, 3, false)]
    fn a_call_for_a_game_is_made_in_that_game_alone(
        #[case] is_in: u32,
        #[case] seen: u32,
        #[case] made: bool,
    ) {
        let session = Moved::into(is_in);
        let slot = HotbarSlot::LAST;

        let answers = [
            answer(session.perform_in(Game::new(seen), GameAction::SelectHotbarSlot { slot })),
            answer(session.send_chat_in(
                Game::new(seen),
                "/ah sell 5".parse().unwrap(),
                Some(slot),
            )),
        ];

        let asked = session.asked.lock().unwrap().clone();
        if made {
            assert_eq!(answers, [Ok(()); 2]);
            assert_eq!(asked.len(), 2, "{asked:?}");
        } else {
            assert_eq!(answers, [Err(SessionError::NotInWorld); 2]);
            assert_eq!(asked, Vec::<String>::new());
        }
    }

    #[rstest]
    #[case::closed(SessionError::Closed, "the session has ended")]
    #[case::queue_full(SessionError::QueueFull, "the session's job queue is full")]
    #[case::timed_out(SessionError::TimedOut, "the session didn't answer in time")]
    #[case::not_in_world(SessionError::NotInWorld, "the bot isn't in a world")]
    #[case::chat_unavailable(
        SessionError::ChatUnavailable,
        "the server requires signed chat, and the session can't sign it"
    )]
    #[case::slot_unconfirmed(
        SessionError::SlotUnconfirmed,
        "the server didn't confirm the selected hotbar slot in time"
    )]
    #[case::another_slot(
        SessionError::AnotherSlot,
        "the bot is on another hotbar slot than the message was meant for"
    )]
    fn errors_have_fixed_messages(#[case] error: SessionError, #[case] message: &str) {
        assert_eq!(error.to_string(), message);
    }
}
