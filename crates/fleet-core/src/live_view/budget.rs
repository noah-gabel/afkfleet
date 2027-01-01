//! [`ByteBudget`]: how much one watched bot may send. And [`Effort`]: how much work it may be.

use core::time::Duration;

use chrono::{DateTime, Utc};

use super::caps::{BURST, BYTES_A_SECOND, LEAST_COST, WORK_A_SECOND, WORK_AT_ONCE, WORK_IN_DEBT};
use crate::time;

/// What may be spent: so much at once, and so much more a second.
///
/// It holds no clock: every call takes `now`. A clock that went backwards adds nothing.
#[derive(Debug, Clone)]
struct Purse {
    /// What's left, in thousandths. It may be less than nothing.
    left: i64,
    at: Option<DateTime<Utc>>,
    full: i64,
    /// What a second brings, and so what a millisecond does in thousandths.
    a_second: u32,
}

impl Purse {
    /// One of which nothing is spent.
    const fn new(at_once: u32, a_second: u32) -> Self {
        let full = at_once as i64 * 1000;
        Self {
            left: full,
            at: None,
            full,
            a_second,
        }
    }

    /// Adds what the time brought. Whatever else came, more than full it never is.
    fn refill(&mut self, now: DateTime<Utc>) {
        let since = self.at.map_or(Duration::ZERO, |at| time::elapsed(at, now));
        let millis = i64::try_from(since.as_millis()).unwrap_or(i64::MAX);
        // What is less than a millisecond counts the next time.
        let rest = Duration::from_nanos(u64::from(since.subsec_nanos() % 1_000_000));
        self.at = Some(time::sub(now, rest));
        let more = millis.saturating_mul(i64::from(self.a_second));
        self.left = self.left.saturating_add(more).min(self.full);
    }
}

/// How much work watching one bot may be to the thread it runs on, beside the other bots there:
/// [`WORK_A_SECOND`] after [`WORK_AT_ONCE`]. What something costs is known only once it's done,
/// so one thing may take it below nothing; the next waits until that's paid.
///
/// What looking found must be told before a server makes another look needed, or it never would
/// be: so telling may take on a debt, which looking pays off first.
#[derive(Debug)]
pub(super) struct Effort(Purse);

impl Effort {
    pub(super) const fn new() -> Self {
        Self(Purse::new(WORK_AT_ONCE, WORK_A_SECOND))
    }

    /// Whether there's time to look at the world.
    pub(super) fn may_look(&mut self, now: DateTime<Utc>) -> bool {
        self.0.refill(now);
        self.0.left > 0
    }

    /// Whether there's time to tell some of it.
    pub(super) fn may_tell(&mut self, now: DateTime<Utc>) -> bool {
        self.0.refill(now);
        self.0.left > -i64::from(WORK_IN_DEBT) * 1000
    }

    /// Takes so many units.
    pub(super) fn spend(&mut self, units: u32) {
        self.0.left = self.0.left.saturating_sub(i64::from(units) * 1000);
    }
}

/// How much one watched bot may send: [`BYTES_A_SECOND`] after a burst of [`BURST`], and at least
/// [`LEAST_COST`] for each message.
///
/// A message's size is known only once it's made and deflated. So a message may be made while
/// anything is left, and it may take the budget below nothing, by itself and no further: the next
/// one waits until that's paid. While it waits to be deflated it counts as it was made.
///
/// It holds no clock: every call takes `now`. A clock that went backwards adds nothing.
#[derive(Debug, Clone)]
pub struct ByteBudget(Purse);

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
    /// A budget of which nothing is spent.
    #[must_use]
    pub const fn new() -> Self {
        Self(Purse::new(BURST, BYTES_A_SECOND))
    }

    /// How long until the next message may be made: nothing when it may be now.
    #[must_use]
    pub fn wait(&mut self, now: DateTime<Utc>) -> Duration {
        self.0.refill(now);
        // A millisecond brings `BYTES_A_SECOND` thousandths; one more than nothing is enough.
        let missing = u64::try_from(1 - self.0.left).unwrap_or(0);
        Duration::from_millis(missing.div_ceil(u64::from(BYTES_A_SECOND)))
    }

    /// Takes a message of `made` bytes, not yet deflated, out of the budget.
    pub fn spend(&mut self, made: usize, now: DateTime<Utc>) {
        self.0.refill(now);
        self.0.left = self.0.left.saturating_sub(cost(made));
    }

    /// Gives back what deflating a message of `made` bytes to `deflated` saved.
    pub fn deflated(&mut self, made: usize, deflated: usize) {
        let saved = cost(made).saturating_sub(cost(deflated));
        self.0.left = self.0.left.saturating_add(saved);
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    /// Looking ends where nothing is left. Telling goes on into a debt, which is paid before
    /// anything is looked at again.
    #[test]
    fn looking_waits_until_what_telling_took_is_paid() {
        let now = DateTime::from_timestamp(1_000_000, 0).unwrap();
        let after = |millis| now + TimeDelta::milliseconds(millis);
        let mut effort = Effort::new();
        effort.spend(WORK_AT_ONCE - 1);
        assert!(effort.may_look(now) && effort.may_tell(now));

        effort.spend(1);
        assert!(!effort.may_look(now) && effort.may_tell(now));
        effort.spend(WORK_IN_DEBT);
        assert!(!effort.may_tell(now));
        assert!(!effort.may_look(after(1)) && effort.may_tell(after(1)));

        let paid = i64::from(1000 * WORK_IN_DEBT / WORK_A_SECOND);
        assert!(!effort.may_look(after(paid)));
        assert!(effort.may_look(after(paid + 1)));
        // Nothing is saved up beyond what may be spent at once.
        assert!(effort.may_look(after(3_600_000)));
        effort.spend(WORK_AT_ONCE);
        assert!(!effort.may_look(after(3_600_000)));
    }
}
