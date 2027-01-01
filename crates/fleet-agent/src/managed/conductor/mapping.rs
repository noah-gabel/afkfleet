//! What the conductor makes of the fleet's answers (ADR-0019, S65), as
//! exhaustive tables: a chat message's failure and refusal as the wire's
//! [`ChatFailedReason`], an apply's error as what happens to the spec, and a
//! watch's as what happens to the watch.

use fleet_proto::control::ChatFailedReason;
use fleet_runtime::{ChatError, ChatFailure, FleetError, SendChatError};

/// A queued chat message's failure. The two about the hotbar slot have no
/// reason of their own on the wire: a server that didn't confirm the slot, or
/// put the bot on another one, is `TimedOut` there, and a script's log has
/// the words (Plan.md P18.36).
pub(crate) const fn failed(failure: ChatFailure) -> ChatFailedReason {
    match failure {
        ChatFailure::Disconnected => ChatFailedReason::Disconnected,
        ChatFailure::ChatUnavailable => ChatFailedReason::ChatUnavailable,
        ChatFailure::TimedOut | ChatFailure::SlotUnconfirmed | ChatFailure::AnotherSlot => {
            ChatFailedReason::TimedOut
        }
        ChatFailure::SessionBusy => ChatFailedReason::SessionBusy,
        ChatFailure::NotInWorld => ChatFailedReason::NotInWorld,
    }
}

/// A refusal to queue a chat message. The errors `send_chat` never returns
/// become `AgentBusy`.
pub(crate) const fn refused(error: SendChatError) -> ChatFailedReason {
    match error {
        SendChatError::Chat(ChatError::NotOnline) => ChatFailedReason::NotOnline,
        SendChatError::Chat(ChatError::QueueFull) => ChatFailedReason::QueueFull,
        SendChatError::Chat(ChatError::RateLimited) => ChatFailedReason::RateLimited,
        SendChatError::Fleet(FleetError::UnknownBot) => ChatFailedReason::UnknownBot,
        SendChatError::Fleet(FleetError::ShuttingDown) => ChatFailedReason::ShuttingDown,
        SendChatError::Fleet(
            FleetError::Busy
            | FleetError::TimedOut
            | FleetError::AtCapacity
            | FleetError::AccountChanged
            | FleetError::AccountInUse
            | FleetError::NoLiveView,
        ) => ChatFailedReason::AgentBusy,
    }
}

/// What happens to a spec the fleet didn't apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unapplied {
    /// It stays pending and is tried again after any `Removed` and on the
    /// retry tick; `ends_batch` stops the instructions after it for now.
    Retry {
        /// The fleet didn't answer in time: give it room.
        ends_batch: bool,
    },
    /// It stays pending until a bot is removed, with one `warn`.
    AwaitRemoved,
    /// It's dropped with an `error` naming the bot.
    Rejected,
    /// It's dropped quietly: the fleet is going away.
    Dropped,
}

/// What `error` means for an apply.
pub(crate) const fn unapplied(error: FleetError) -> Unapplied {
    match error {
        FleetError::Busy => Unapplied::Retry { ends_batch: false },
        FleetError::TimedOut => Unapplied::Retry { ends_batch: true },
        FleetError::AtCapacity | FleetError::AccountInUse => Unapplied::AwaitRemoved,
        FleetError::AccountChanged => Unapplied::Rejected,
        // `apply` never answers the last two.
        FleetError::ShuttingDown | FleetError::UnknownBot | FleetError::NoLiveView => {
            Unapplied::Dropped
        }
    }
}

/// What happens to a watch of a bot's live facts the fleet didn't begin
/// (ADR-0063, F8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unwatched {
    /// It's owed and tried again on the retry tick; `ends_batch` leaves the
    /// owed watches after it for the next one.
    Retry {
        /// The fleet didn't answer in time: give it room.
        ends_batch: bool,
    },
    /// It's dropped quietly: the fleet is going away.
    Dropped,
}

/// What `error` means for a watch of a bot the stream gave.
pub(crate) const fn unwatched(error: FleetError) -> Unwatched {
    match error {
        // The bot waits to be applied, or for its own removal before it.
        FleetError::UnknownBot | FleetError::Busy => Unwatched::Retry { ends_batch: false },
        FleetError::TimedOut => Unwatched::Retry { ends_batch: true },
        // `watch_facts` never answers the last four.
        FleetError::ShuttingDown
        | FleetError::AtCapacity
        | FleetError::AccountChanged
        | FleetError::AccountInUse
        | FleetError::NoLiveView => Unwatched::Dropped,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(ChatFailure::Disconnected, ChatFailedReason::Disconnected)]
    #[case(ChatFailure::ChatUnavailable, ChatFailedReason::ChatUnavailable)]
    #[case(ChatFailure::TimedOut, ChatFailedReason::TimedOut)]
    #[case(ChatFailure::SessionBusy, ChatFailedReason::SessionBusy)]
    #[case(ChatFailure::NotInWorld, ChatFailedReason::NotInWorld)]
    #[case(ChatFailure::SlotUnconfirmed, ChatFailedReason::TimedOut)]
    #[case(ChatFailure::AnotherSlot, ChatFailedReason::TimedOut)]
    fn every_chat_failure_has_its_reason(
        #[case] failure: ChatFailure,
        #[case] reason: ChatFailedReason,
    ) {
        assert_eq!(failed(failure), reason);
    }

    #[rstest]
    #[case(SendChatError::Chat(ChatError::NotOnline), ChatFailedReason::NotOnline)]
    #[case(SendChatError::Chat(ChatError::QueueFull), ChatFailedReason::QueueFull)]
    #[case(
        SendChatError::Chat(ChatError::RateLimited),
        ChatFailedReason::RateLimited
    )]
    #[case(
        SendChatError::Fleet(FleetError::UnknownBot),
        ChatFailedReason::UnknownBot
    )]
    #[case(SendChatError::Fleet(FleetError::Busy), ChatFailedReason::AgentBusy)]
    #[case(
        SendChatError::Fleet(FleetError::TimedOut),
        ChatFailedReason::AgentBusy
    )]
    #[case(
        SendChatError::Fleet(FleetError::ShuttingDown),
        ChatFailedReason::ShuttingDown
    )]
    #[case(
        SendChatError::Fleet(FleetError::AtCapacity),
        ChatFailedReason::AgentBusy
    )]
    #[case(
        SendChatError::Fleet(FleetError::AccountChanged),
        ChatFailedReason::AgentBusy
    )]
    #[case(
        SendChatError::Fleet(FleetError::AccountInUse),
        ChatFailedReason::AgentBusy
    )]
    fn every_chat_refusal_has_its_reason(
        #[case] error: SendChatError,
        #[case] reason: ChatFailedReason,
    ) {
        assert_eq!(refused(error), reason);
    }

    #[rstest]
    #[case(FleetError::UnknownBot, Unwatched::Retry { ends_batch: false })]
    #[case(FleetError::Busy, Unwatched::Retry { ends_batch: false })]
    #[case(FleetError::TimedOut, Unwatched::Retry { ends_batch: true })]
    #[case(FleetError::ShuttingDown, Unwatched::Dropped)]
    #[case(FleetError::AtCapacity, Unwatched::Dropped)]
    #[case(FleetError::AccountChanged, Unwatched::Dropped)]
    #[case(FleetError::AccountInUse, Unwatched::Dropped)]
    #[case(FleetError::NoLiveView, Unwatched::Dropped)]
    fn every_watch_error_has_its_outcome(#[case] error: FleetError, #[case] outcome: Unwatched) {
        assert_eq!(unwatched(error), outcome);
    }

    #[rstest]
    #[case(FleetError::Busy, Unapplied::Retry { ends_batch: false })]
    #[case(FleetError::TimedOut, Unapplied::Retry { ends_batch: true })]
    #[case(FleetError::AtCapacity, Unapplied::AwaitRemoved)]
    #[case(FleetError::AccountInUse, Unapplied::AwaitRemoved)]
    #[case(FleetError::NoLiveView, Unapplied::Dropped)]
    #[case(FleetError::AccountChanged, Unapplied::Rejected)]
    #[case(FleetError::ShuttingDown, Unapplied::Dropped)]
    #[case(FleetError::UnknownBot, Unapplied::Dropped)]
    fn every_apply_error_has_its_outcome(#[case] error: FleetError, #[case] outcome: Unapplied) {
        assert_eq!(unapplied(error), outcome);
    }
}
