//! The bot state machine (Plan.md Appendix E, refined by ADR-0010).
//!
//! [`transition`] is the only place that decides a bot's lifecycle. It takes
//! the current [`BotState`] and a [`BotEvent`] and returns the next state plus
//! the [`Effect`]s the bot's actor executes, in order. It's pure and total:
//! every event fits every state, and one that doesn't make sense there changes
//! nothing.
//!
//! In short:
//! - `Start` asks for a session, `SessionReady` connects, `Joined` goes
//!   online and starts the mode.
//! - A session that ends is classified by the bot's rules
//!   ([`BotRules::classify`]): transient ends back off and retry, a permanent
//!   kick fails the bot, a duplicate login pauses it, and a rejected session
//!   is retried once with a fresh token before the bot fails. A kick that
//!   couldn't be read gets a long wait, and the third in a row fails the bot
//!   ([`UnreadKicks`]). A session that hung backs off like a transient end,
//!   and the third within an hour fails the bot ([`Hangs`]).
//! - A Bedrock bot that its server kicks stops at once, whatever the kick
//!   says, but for a server that shut down: that gets three tries
//!   ([`Restarts`]; ADR-0082).
//! - After the stable-online period the attempt counter starts over, and the
//!   circuit breaker hears about every session's outcome.
//! - `Paused` and `Failed` are sticky: only `Resume` and `Reset` (or a crash
//!   loop) leave them, so the bot never fights a human playing on the account.
//! - `Stop` tears a session down through `Stopping`; `Start` during `Stopping`
//!   restarts the bot once the teardown has finished.
//!
//! [`BotRules`] carry what `transition` needs to know about one bot: its
//! edition, the retry policy, and the kick texts that count as a duplicate
//! login. A bot's [`BotSpec`] says what it should be doing, and its
//! [`BotSnapshot`] what it's doing now (ADR-0013).
//!
//! [`judge_command`] decides what a user's restart, reset or resume does
//! before the server acts on it: sent to the stream that holds the bot,
//! a resting bot's sticky state cleared, or refused with why (S48–S50).
//! [`judge_chat`] decides the same for a user's chat line: it goes only to a
//! held bot that should run and is Online (ADR-0020, S5).
//!
//! [`restore`] picks a bot up after its actor crashed, from the last state it
//! published, without skipping the backoff. A [`StickyState`] is a Paused or
//! Failed state that outlives the actor and the agent: the server passes it
//! back when it assigns the bot, so a bot never connects over a human playing
//! on its account (ADR-0013). A [`HangNote`] is what of a bot's hangs outlives
//! the agent: the agent keeps it itself, and goes on from it.
//!
//! The actor's side of the contract:
//! - It holds the session credentials; events carry none.
//! - Leaving a state cancels that state's timer or session request.
//! - Only the current session's events reach [`transition`] (see
//!   [`BotEvent`]).
//! - It publishes every state change, plus `Died`, as events for the app.
//!   [`Effect::Notify`] is only for alerts that need a human.

mod chat;
mod effect;
mod event;
mod hangs;
mod last_state;
mod lifecycle;
mod restarts;
mod restore;
mod rules;
mod shown;
mod snapshot;
mod spec;
mod state;
mod transition;
mod unread_kicks;

pub use chat::{ChatFacts, ChatRefusal, judge_chat};
pub use effect::{BotNotification, Effect};
pub use event::BotEvent;
pub use hangs::{HangNote, Hangs};
pub use last_state::{LastReport, LastState, LastStateError};
pub use lifecycle::{CommandEffect, CommandFacts, CommandRefusal, Lifecycle, Reach, judge_command};
pub use restarts::Restarts;
pub use restore::restore;
pub use rules::BotRules;
pub use shown::{AssignedTo, ShownFacts, ShownState, StreamFacts, UnplacedWhy, shown};
pub use snapshot::BotSnapshot;
pub use spec::{BotAccount, BotSpec, DesiredRunState, StickyState, UnknownDesiredStateError};
pub use state::{BotState, FailReason, PauseReason};
pub use transition::{Transition, transition};
pub use unread_kicks::UnreadKicks;
