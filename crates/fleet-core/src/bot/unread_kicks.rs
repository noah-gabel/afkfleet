//! [`UnreadKicks`]: how many kicks in a row the bot couldn't read, and what
//! that means for its next attempt (ADR-0062).

use core::time::Duration;

/// How many times in a row the server kicked the bot with a reason that
/// couldn't be read ([`DisconnectReason::KickUnread`]).
///
/// What such a kick said isn't known: the server may be restarting, and then
/// the bot should come back, or someone may have logged in with its account,
/// and then it must not. So the bot waits long and gives up soon (the user's
/// decision, 2026-12-23): [`WAIT`](Self::WAIT) before each attempt, and at the
/// [`MOST`](Self::MOST)th kick in a row it fails.
///
/// The count is part of the bot's running states, so
/// [`transition`](super::transition) alone changes it, and
/// [`restore`](super::restore) keeps it when the actor crashes:
/// - It starts at none with every deliberate start.
/// - Such a kick adds one. After a session that lasted the stable period it's
///   the first again: that join was a success.
/// - Any other end of a session starts it again.
/// - No credentials for the next attempt, or a backoff, changes nothing: the
///   server had no say in between.
///
/// [`DisconnectReason::KickUnread`]: crate::disconnect::DisconnectReason::KickUnread
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UnreadKicks(u8);

impl UnreadKicks {
    /// None: the last session, if any, ended otherwise.
    pub const NONE: Self = Self(0);

    /// The kick in a row that fails the bot (the user's decision,
    /// 2026-12-23).
    pub const MOST: u8 = 3;

    /// How long the bot waits after one before it connects again (the
    /// user's decision, 2026-12-23).
    pub const WAIT: Duration = Duration::from_mins(5);

    /// How many: fewer than [`MOST`](Self::MOST).
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The count with one more, or `None` when that's the last the bot
    /// takes.
    #[must_use]
    pub const fn one_more(self) -> Option<Self> {
        let kicks = self.0.saturating_add(1);
        if kicks < Self::MOST {
            Some(Self(kicks))
        } else {
            None
        }
    }
}

#[cfg(test)]
impl UnreadKicks {
    /// Every count a bot goes on with.
    pub(crate) const COUNTS: [Self; 3] = [Self(0), Self(1), Self(2)];
}

#[cfg(test)]
impl super::BotState {
    /// This state after `kicks` in a row that couldn't be read, if it's one
    /// that counts them.
    pub(crate) fn after(mut self, kicks: UnreadKicks) -> Self {
        if let Self::AwaitingSession { unread_kicks, .. }
        | Self::Connecting { unread_kicks, .. }
        | Self::Online { unread_kicks, .. }
        | Self::Backoff { unread_kicks, .. } = &mut self
        {
            *unread_kicks = kicks;
        }
        self
    }

    /// How many the state counts, if it's one that does.
    pub(crate) fn unread_kicks(self) -> Option<UnreadKicks> {
        match self {
            Self::AwaitingSession { unread_kicks, .. }
            | Self::Connecting { unread_kicks, .. }
            | Self::Online { unread_kicks, .. }
            | Self::Backoff { unread_kicks, .. } => Some(unread_kicks),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_third_in_a_row_is_the_last() {
        let first = UnreadKicks::NONE.one_more().unwrap();
        let second = first.one_more().unwrap();

        assert_eq!([first, second].map(UnreadKicks::get), [1, 2]);
        assert_eq!(second.one_more(), None);
        assert_eq!(UnreadKicks::COUNTS, [UnreadKicks::NONE, first, second]);
    }

    /// The user's numbers, 2026-12-23.
    #[test]
    fn the_bot_waits_five_minutes_and_stops_at_three() {
        assert_eq!(UnreadKicks::WAIT, Duration::from_secs(300));
        assert_eq!(UnreadKicks::MOST, 3);
    }
}
