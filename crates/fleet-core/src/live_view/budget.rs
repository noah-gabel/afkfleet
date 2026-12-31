//! [`ByteBudget`]: how much one watched bot may send.

use core::time::Duration;

use chrono::{DateTime, Utc};

use super::caps::{BURST, BYTES_A_SECOND, LEAST_COST};
use crate::time;

/// How much one watched bot may send: [`BYTES_A_SECOND`] after a burst of [`BURST`], and at least
/// [`LEAST_COST`] for each message.
///
/// A message's size is known only once it's made and deflated. So a message may be made while
/// anything is left, and it may take the budget below nothing, by itself and no further: the next
/// one waits until that's paid. While it waits to be deflated it counts as it was made.
///
/// It holds no clock: every call takes `now`. A clock that went backwards adds nothing.
#[derive(Debug, Clone)]
pub struct ByteBudget {
    /// What's left, in thousandths of a byte.
    left: i64,
    at: Option<DateTime<Utc>>,
}

impl Default for ByteBudget {
    fn default() -> Self {
        Self::new()
    }
}

/// `bytes` in thousandths. No message is near `u32::MAX` bytes.
fn thousandths(bytes: usize) -> i64 {
    i64::from(u32::try_from(bytes).unwrap_or(u32::MAX)) * 1000
}

/// What a message of `bytes` costs.
fn cost(bytes: usize) -> i64 {
    thousandths(bytes).max(i64::from(LEAST_COST) * 1000)
}

impl ByteBudget {
    const FULL: i64 = BURST as i64 * 1000;

    /// A budget of which nothing is spent.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            left: Self::FULL,
            at: None,
        }
    }

    /// How long until the next message may be made: nothing when it may be now.
    #[must_use]
    pub fn wait(&mut self, now: DateTime<Utc>) -> Duration {
        self.refill(now);
        // A millisecond brings `BYTES_A_SECOND` thousandths; one more than nothing is enough.
        let missing = u64::try_from(1 - self.left).unwrap_or(0);
        Duration::from_millis(missing.div_ceil(u64::from(BYTES_A_SECOND)))
    }

    /// Takes a message of `made` bytes, not yet deflated, out of the budget.
    pub fn spend(&mut self, made: usize, now: DateTime<Utc>) {
        self.refill(now);
        self.left = self.left.saturating_sub(cost(made));
    }

    /// Gives back what deflating a message of `made` bytes to `deflated` saved.
    pub fn deflated(&mut self, made: usize, deflated: usize) {
        let saved = cost(made).saturating_sub(cost(deflated));
        self.left = self.left.saturating_add(saved);
    }

    /// Adds what the time brought. Whatever else came, more than the burst is never left.
    fn refill(&mut self, now: DateTime<Utc>) {
        let since = self.at.map_or(Duration::ZERO, |at| time::elapsed(at, now));
        let millis = i64::try_from(since.as_millis()).unwrap_or(i64::MAX);
        // What is less than a millisecond counts the next time.
        let rest = Duration::from_nanos(u64::from(since.subsec_nanos() % 1_000_000));
        self.at = Some(time::sub(now, rest));
        let more = millis.saturating_mul(i64::from(BYTES_A_SECOND));
        self.left = self.left.saturating_add(more).min(Self::FULL);
    }
}
