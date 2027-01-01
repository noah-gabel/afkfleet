//! [`Restarts`]: how often a Bedrock bot tries to get back to a server that
//! shut down (ADR-0082).

use core::time::Duration;

/// Which try this is of a Bedrock bot to get back to a server that said it
/// was shutting down (`multiplayer.disconnect.server_shutdown`).
///
/// Any other kick stops a Bedrock bot at once ([`FailReason::Kicked`]). A
/// server that restarts gets its bot back: the bot waits
/// [`WAIT`](Self::WAIT) before each try, and when [`TRIES`](Self::TRIES) of
/// them got it nowhere it stops as well (the user's decision, ADR-0067,
/// part F).
///
/// The count is part of the bot's running states, so
/// [`transition`](super::transition) alone changes it, and
/// [`restore`](super::restore) keeps it when the actor crashes:
/// - It starts at none with every deliberate start.
/// - Such a kick makes the next try the first, or one more if the bot was
///   trying already. After a session that lasted the stable period it's the
///   first again: that join was a success, and the server shut down anew.
/// - A try that doesn't get the bot online is used up, whatever ended it: a
///   server that's still away counts.
/// - Any other end of a session that was online starts the count again.
/// - No credentials for the next try, or an attempt that ended on the bot's own
///   machine, changes nothing: the server had no say in between.
///
/// A Java bot's is always none: to it a server that shut down is a lost
/// connection.
///
/// [`FailReason::Kicked`]: super::FailReason::Kicked
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Restarts(u8);

impl Restarts {
    /// None: the bot isn't waiting for a server to come back.
    pub const NONE: Self = Self(0);

    /// How many tries the bot has (the user's decision, ADR-0067, part F).
    pub const TRIES: u8 = 3;

    /// How long the bot waits before each of them: "a few minutes" in the
    /// user's words.
    pub const WAIT: Duration = Duration::from_mins(5);

    /// Which try it is, from 1 to [`TRIES`](Self::TRIES), or 0 for none.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The next try, or `None` when the bot has had its last.
    #[must_use]
    pub const fn one_more(self) -> Option<Self> {
        if self.0 < Self::TRIES {
            Some(Self(self.0.saturating_add(1)))
        } else {
            None
        }
    }
}

#[cfg(test)]
impl Restarts {
    /// Every count a bot goes on with.
    pub(crate) const COUNTS: [Self; 4] = [Self(0), Self(1), Self(2), Self(3)];
}

#[cfg(test)]
impl super::BotState {
    /// This state on the try `restarts`, if it's one that counts them.
    pub(crate) fn on_try(mut self, count: Restarts) -> Self {
        if let Self::AwaitingSession { restarts, .. }
        | Self::Connecting { restarts, .. }
        | Self::Online { restarts, .. }
        | Self::Backoff { restarts, .. } = &mut self
        {
            *restarts = count;
        }
        self
    }

    /// Which try the state is on, if it's one that counts them.
    pub(crate) fn restarts(self) -> Option<Restarts> {
        match self {
            Self::AwaitingSession { restarts, .. }
            | Self::Connecting { restarts, .. }
            | Self::Online { restarts, .. }
            | Self::Backoff { restarts, .. } => Some(restarts),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_third_try_is_the_last() {
        let first = Restarts::NONE.one_more().unwrap();
        let second = first.one_more().unwrap();
        let third = second.one_more().unwrap();

        assert_eq!([first, second, third].map(Restarts::get), [1, 2, 3]);
        assert_eq!(third.one_more(), None);
        assert_eq!(Restarts::COUNTS, [Restarts::NONE, first, second, third]);
    }

    /// The user's numbers (ADR-0067, part F).
    #[test]
    fn the_bot_waits_five_minutes_and_tries_three_times() {
        assert_eq!(Restarts::WAIT, Duration::from_secs(300));
        assert_eq!(Restarts::TRIES, 3);
    }
}
