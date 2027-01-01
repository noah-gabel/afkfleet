//! Who is named to a bot's owner as watching it ([`Names`]; ADR-0081, W7).
//!
//! Somebody is named from right before their first picture is sent until their
//! view's place is free. Whoever only lost their socket stays named for
//! [`LINGERS`], so that a connection that comes back doesn't blink on the
//! owner's page.
//!
//! These are user IDs, and nobody is told one. Whoever tells the owner asks the
//! rights for each, as they are then: the name, and whether this person may
//! still watch the bot.

use core::time::Duration;
use std::collections::BTreeMap;

use fleet_core::id::{BotId, UserId};

use super::pace::Moment;

/// How long somebody whose socket was only lost is still named.
pub(super) const LINGERS: Duration = Duration::from_secs(10);

/// Until when somebody is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// They watch.
    TheyLeave,
    /// Their socket was lost: until they come back, or this.
    Then(Moment),
}

/// Each watched bot's watchers.
#[derive(Debug, Default)]
pub(super) struct Names {
    bots: BTreeMap<BotId, BTreeMap<UserId, Until>>,
}

impl Names {
    /// `user` is about to be sent `bot`'s first picture. Whether that's news.
    pub(super) fn watches(&mut self, bot: BotId, user: UserId) -> bool {
        self.bots
            .entry(bot)
            .or_default()
            .insert(user, Until::TheyLeave)
            .is_none()
    }

    /// `user`'s view of `bot` is over: for good, or, when they may come back,
    /// named until `lingers`. Whether that's news now.
    pub(super) fn leaves(&mut self, bot: BotId, user: UserId, lingers: Option<Moment>) -> bool {
        let Some(named) = self.bots.get_mut(&bot) else {
            return false;
        };
        if let Some(until) = lingers {
            // One who never got a picture isn't named, and isn't from now on.
            if let Some(named) = named.get_mut(&user) {
                *named = Until::Then(until);
            }
            return false;
        }
        let news = named.remove(&user).is_some();
        if named.is_empty() {
            self.bots.remove(&bot);
        }
        news
    }

    /// Ends what is over at `now`, and names the bots whose watchers that
    /// changes.
    pub(super) fn over(&mut self, now: Moment) -> Vec<BotId> {
        let mut changed = Vec::new();
        self.bots.retain(|bot, named| {
            let before = named.len();
            named.retain(|_, until| !matches!(until, Until::Then(at) if *at <= now));
            if named.len() != before {
                changed.push(*bot);
            }
            !named.is_empty()
        });
        changed
    }

    /// Who is named as watching `bot`: first those who do, then those whose
    /// socket was lost.
    pub(super) fn of(&self, bot: BotId) -> Vec<UserId> {
        let Some(named) = self.bots.get(&bot) else {
            return Vec::new();
        };
        let with = |lost: bool| {
            named
                .iter()
                .filter(move |(_, until)| matches!(until, Until::Then(_)) == lost)
                .map(|(user, _)| *user)
        };
        with(false).chain(with(true)).collect()
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn bot(n: u8) -> BotId {
        BotId::new_v7(chrono::DateTime::UNIX_EPOCH, [n; 10]).unwrap()
    }

    fn user(n: u8) -> UserId {
        UserId::new_v7(chrono::DateTime::UNIX_EPOCH, [n; 10]).unwrap()
    }

    fn at(secs: u64) -> Moment {
        Moment::default().after(Duration::from_secs(secs))
    }

    #[test]
    fn somebody_is_named_once_and_goes_at_once_when_they_leave() {
        let mut names = Names::default();

        assert!(names.watches(bot(1), user(1)));
        assert!(!names.watches(bot(1), user(1)), "no news");
        assert!(names.watches(bot(1), user(2)));
        assert_eq!(names.of(bot(1)), [user(1), user(2)]);
        assert_eq!(names.of(bot(2)), []);

        assert!(names.leaves(bot(1), user(1), None));
        assert!(!names.leaves(bot(1), user(1), None), "no news");
        assert_eq!(names.of(bot(1)), [user(2)]);
        assert!(names.leaves(bot(1), user(2), None));
        assert!(names.bots.is_empty());
    }

    #[test]
    fn a_lost_socket_stays_named_until_its_end_and_no_longer() {
        let mut names = Names::default();
        names.watches(bot(1), user(1));

        assert!(!names.leaves(bot(1), user(1), Some(at(10))));
        assert_eq!(names.of(bot(1)), [user(1)]);
        assert_eq!(names.over(at(9)), []);
        assert_eq!(names.of(bot(1)), [user(1)]);

        assert_eq!(names.over(at(10)), [bot(1)]);
        assert_eq!(names.of(bot(1)), []);
        assert!(names.bots.is_empty());
    }

    #[test]
    fn whoever_comes_back_was_never_gone() {
        let mut names = Names::default();
        names.watches(bot(1), user(1));
        names.leaves(bot(1), user(1), Some(at(10)));

        assert!(!names.watches(bot(1), user(1)), "no news");
        assert_eq!(names.over(at(60)), []);
        assert_eq!(names.of(bot(1)), [user(1)]);
    }

    #[test]
    fn a_lost_one_goes_at_once_when_theyre_gone_for_good() {
        let mut names = Names::default();
        names.watches(bot(1), user(1));
        names.leaves(bot(1), user(1), Some(at(10)));

        assert!(names.leaves(bot(1), user(1), None));
        assert_eq!(names.of(bot(1)), []);
    }

    /// Whoever lost their socket before the first picture never saw a thing.
    #[test]
    fn nobody_is_named_for_a_view_that_showed_nothing() {
        let mut names = Names::default();

        assert!(!names.leaves(bot(1), user(1), Some(at(10))));
        names.watches(bot(1), user(2));
        assert!(!names.leaves(bot(1), user(1), Some(at(10))));

        assert_eq!(names.of(bot(1)), [user(2)]);
    }

    #[test]
    fn those_who_watch_come_before_those_who_were_lost() {
        let mut names = Names::default();
        names.watches(bot(1), user(1));
        names.watches(bot(1), user(2));
        names.leaves(bot(1), user(1), Some(at(10)));

        assert_eq!(names.of(bot(1)), [user(2), user(1)]);
    }
}
