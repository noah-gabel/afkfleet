//! Who has a place for a live view ([`Places`]): one a person, over all their
//! sessions, and none past the bounds (ADR-0081, W1, W2).
//!
//! **A ticket is a place.** Whoever asks for a view gets its place at once,
//! reserved for [`RESERVED_FOR`], and the place holds the ticket's hash, the
//! session and the bot it's for. So a socket is never turned away for room
//! behind a ticket that was given, and there's no second list to keep in step.

use core::time::Duration;
use std::collections::{BTreeSet, HashMap};

use fleet_api_types::live_view::{LIVE_VIEW_MAX_VIEWERS, LIVE_VIEW_TICKET_MAX_SECS};
use fleet_core::id::{BotId, SessionId, UserId};

use super::pace::Moment;
use crate::config::LiveViewConfig;
use crate::ports::tokens::TokenHash;

/// How long a place is kept for its ticket.
pub(super) const RESERVED_FOR: Duration = Duration::from_secs(LIVE_VIEW_TICKET_MAX_SECS as u64);

/// Whose a place is, and for which bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holder {
    /// The person.
    pub user: UserId,
    /// The one session of theirs it's for.
    pub session: SessionId,
    /// The bot.
    pub bot: BotId,
}

/// One place.
#[derive(Debug, Clone, Copy)]
struct Place {
    holder: Holder,
    /// Which view of this service it is: no number is given twice.
    number: u64,
    phase: Phase,
}

/// What a place waits for.
#[derive(Debug, Clone, Copy)]
enum Phase {
    /// Its ticket, until then.
    Reserved { ticket: TokenHash, until: Moment },
    /// Nothing: a socket holds it.
    Open,
}

/// A view that was open, and isn't any more since its person has another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Replaced {
    pub(super) holder: Holder,
    pub(super) number: u64,
}

/// Why there's no place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoPlace {
    /// The person has one in another session.
    Elsewhere,
    /// A bound is reached.
    Full,
}

/// Why a ticket opens nothing. Whoever presents one gets the same answer for
/// each; the reason is only for the one `debug` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ViewTicketRefusal {
    /// Not shaped like one: another kind of token, or anything else.
    #[error("not shaped like a live view's ticket")]
    Malformed,
    /// None like it is held: never issued, used, replaced or dropped.
    #[error("no such ticket")]
    Unknown,
    /// Held for too long; gone all the same.
    #[error("the ticket expired")]
    Expired,
    /// Another person's, another session's or for another bot; gone all the
    /// same.
    #[error("another session's ticket, or one for another bot")]
    NotTheirs,
}

/// Every place.
#[derive(Debug)]
pub(super) struct Places {
    bounds: LiveViewConfig,
    /// By the person: nobody has two.
    held: HashMap<UserId, Place>,
    /// The last one's number.
    numbers: u64,
}

impl Places {
    /// None taken, and never more than `bounds`.
    pub(super) fn new(bounds: LiveViewConfig) -> Self {
        Self {
            bounds,
            held: HashMap::new(),
            numbers: 0,
        }
    }

    /// Drops the places whose tickets are over at `now`.
    pub(super) fn expire(&mut self, now: Moment) {
        self.held.retain(
            |_, place| !matches!(place.phase, Phase::Reserved { until, .. } if until <= now),
        );
    }

    /// Every bot somebody has a place for, without the places of `user`: what
    /// a request of theirs is judged beside.
    pub(super) fn bots_beside(&self, user: UserId) -> BTreeSet<BotId> {
        self.beside(user).map(|holder| holder.bot).collect()
    }

    /// Everybody else's places.
    fn beside(&self, user: UserId) -> impl Iterator<Item = &Holder> {
        self.held
            .values()
            .map(|place| &place.holder)
            .filter(move |holder| holder.user != user)
    }

    /// Whether `holder` gets a place, in place of the one they have: always
    /// when that's this session's own, and with `take_over` any. Nothing
    /// changes here.
    ///
    /// # Errors
    /// [`NoPlace`].
    pub(super) fn may_have(&self, holder: &Holder, take_over: bool) -> Result<(), NoPlace> {
        let elsewhere = self
            .held
            .get(&holder.user)
            .is_some_and(|place| place.holder.session != holder.session);
        if elsewhere && !take_over {
            return Err(NoPlace::Elsewhere);
        }
        let of_bot = self
            .beside(holder.user)
            .filter(|other| other.bot == holder.bot)
            .count();
        let bots = self.bots_beside(holder.user);
        let full = of_bot >= LIVE_VIEW_MAX_VIEWERS
            || self.beside(holder.user).count() >= self.bounds.max_viewers()
            || (!bots.contains(&holder.bot) && bots.len() >= self.bounds.max_bots());
        if full {
            return Err(NoPlace::Full);
        }
        Ok(())
    }

    /// Gives `holder` a place for `ticket` from `now` on, whatever
    /// [`may_have`](Self::may_have) says. Names the open view this ends.
    pub(super) fn reserve(
        &mut self,
        holder: Holder,
        ticket: TokenHash,
        now: Moment,
    ) -> Option<Replaced> {
        self.numbers = self.numbers.saturating_add(1);
        let place = Place {
            holder,
            number: self.numbers,
            phase: Phase::Reserved {
                ticket,
                until: now.after(RESERVED_FOR),
            },
        };
        let before = self.held.insert(holder.user, place)?;
        matches!(before.phase, Phase::Open).then_some(Replaced {
            holder: before.holder,
            number: before.number,
        })
    }

    /// Opens the place `ticket` was given for, if `holder` is who it's for,
    /// and returns its number. The first who presents a ticket burns it,
    /// whoever that is, and its place is free if it wasn't theirs.
    ///
    /// # Errors
    /// [`ViewTicketRefusal`], never [`Malformed`](ViewTicketRefusal::Malformed).
    pub(super) fn open(
        &mut self,
        ticket: &TokenHash,
        holder: &Holder,
        now: Moment,
    ) -> Result<u64, ViewTicketRefusal> {
        // Each of them is compared, in constant time: how long it takes says
        // nothing about which one it is, or how near it came.
        let mut found = None;
        for (user, place) in &self.held {
            if let Phase::Reserved {
                ticket: reserved, ..
            } = &place.phase
                && reserved.ct_eq(ticket)
            {
                found = Some(*user);
            }
        }
        let place = found
            .and_then(|user| self.held.remove(&user))
            .ok_or(ViewTicketRefusal::Unknown)?;
        if matches!(place.phase, Phase::Reserved { until, .. } if until <= now) {
            return Err(ViewTicketRefusal::Expired);
        }
        if place.holder != *holder {
            return Err(ViewTicketRefusal::NotTheirs);
        }
        self.held.insert(
            holder.user,
            Place {
                phase: Phase::Open,
                ..place
            },
        );
        Ok(place.number)
    }

    /// Frees `user`'s place, if it's still view `number`'s.
    pub(super) fn free(&mut self, user: UserId, number: u64) {
        if self
            .held
            .get(&user)
            .is_some_and(|place| place.number == number)
        {
            self.held.remove(&user);
        }
    }

    /// How many places are taken: reserved ones, and open ones.
    pub(super) fn count(&self) -> (usize, usize) {
        let open = self
            .held
            .values()
            .filter(|place| matches!(place.phase, Phase::Open))
            .count();
        (self.held.len().saturating_sub(open), open)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn holder(user: u8, session: u8, bot: u8) -> Holder {
        Holder {
            user: UserId::new_v7(chrono::DateTime::UNIX_EPOCH, [user; 10]).unwrap(),
            session: SessionId::new_v7(chrono::DateTime::UNIX_EPOCH, [session; 10]).unwrap(),
            bot: BotId::new_v7(chrono::DateTime::UNIX_EPOCH, [bot; 10]).unwrap(),
        }
    }

    const fn ticket(n: u8) -> TokenHash {
        TokenHash::from_bytes([n; TokenHash::LEN])
    }

    fn at(secs: u64) -> Moment {
        Moment::default().after(Duration::from_secs(secs))
    }

    fn places(max_bots: u32, max_viewers: u32) -> Places {
        Places::new(LiveViewConfig::try_new(max_bots, max_viewers).unwrap())
    }

    /// Places with `holders` in them, each with an open socket.
    fn taken(mut places: Places, holders: &[Holder]) -> Places {
        for (n, holder) in (100..).zip(holders) {
            assert_eq!(places.may_have(holder, false), Ok(()), "{holder:?}");
            places.reserve(*holder, ticket(n), at(0));
            places.open(&ticket(n), holder, at(0)).unwrap();
        }
        places
    }

    #[rstest]
    #[case::another_session(holder(1, 2, 1), false, Err(NoPlace::Elsewhere))]
    #[case::another_session_and_bot(holder(1, 2, 2), false, Err(NoPlace::Elsewhere))]
    #[case::another_session_takes_over(holder(1, 2, 1), true, Ok(()))]
    #[case::the_same_session(holder(1, 1, 1), false, Ok(()))]
    #[case::the_same_session_and_another_bot(holder(1, 1, 2), false, Ok(()))]
    #[case::somebody_else(holder(2, 3, 1), false, Ok(()))]
    fn one_place_a_person(
        #[case] asks: Holder,
        #[case] take_over: bool,
        #[case] expected: Result<(), NoPlace>,
        #[values(true, false)] open: bool,
    ) {
        let mut places = places(16, 32);
        places.reserve(holder(1, 1, 1), ticket(1), at(0));
        if open {
            places.open(&ticket(1), &holder(1, 1, 1), at(0)).unwrap();
        }

        assert_eq!(places.may_have(&asks, take_over), expected);
    }

    #[test]
    fn the_ninth_viewer_of_a_bot_gets_no_place() {
        let eight: Vec<_> = (1..=8).map(|n| holder(n, n, 1)).collect();
        let places = taken(places(16, 32), &eight);

        assert_eq!(places.may_have(&holder(9, 9, 1), false), Err(NoPlace::Full));
        assert_eq!(places.may_have(&holder(9, 9, 2), false), Ok(()));
        // Their own place is the one that's replaced.
        assert_eq!(places.may_have(&holder(8, 8, 1), false), Ok(()));
        assert_eq!(places.may_have(&holder(8, 9, 1), true), Ok(()));
    }

    #[test]
    fn the_server_holds_so_many_viewers_and_no_more() {
        let places = taken(
            places(16, 3),
            &[holder(1, 1, 1), holder(2, 2, 1), holder(3, 3, 2)],
        );

        assert_eq!(places.may_have(&holder(4, 4, 1), false), Err(NoPlace::Full));
        assert_eq!(places.may_have(&holder(3, 3, 1), false), Ok(()));
    }

    #[test]
    fn the_server_watches_so_many_bots_and_no_more() {
        let places = taken(places(2, 32), &[holder(1, 1, 1), holder(2, 2, 2)]);

        assert_eq!(places.may_have(&holder(3, 3, 3), false), Err(NoPlace::Full));
        assert_eq!(places.may_have(&holder(3, 3, 2), false), Ok(()));
        // The bot they leave makes room for the next.
        assert_eq!(places.may_have(&holder(2, 2, 3), false), Ok(()));
    }

    /// A place that's only reserved counts as one that's open.
    #[test]
    fn a_reserved_place_counts_until_its_ticket_is_over() {
        let mut places = places(1, 32);
        places.reserve(holder(1, 1, 1), ticket(1), at(0));
        let other = holder(2, 2, 2);

        places.expire(at(29));
        assert_eq!(places.may_have(&other, false), Err(NoPlace::Full));
        places.expire(at(30));
        assert_eq!(places.may_have(&other, false), Ok(()));
        assert_eq!(places.count(), (0, 0));
    }

    #[test]
    fn a_ticket_opens_its_place_once() {
        let mut places = places(16, 32);
        places.reserve(holder(1, 1, 1), ticket(1), at(0));

        let first = places.open(&ticket(1), &holder(1, 1, 1), at(29));
        let second = places.open(&ticket(1), &holder(1, 1, 1), at(29));

        assert_eq!(first, Ok(1));
        assert_eq!(second, Err(ViewTicketRefusal::Unknown));
        assert_eq!(places.count(), (0, 1), "the open one stays");
        places.expire(at(3_600));
        assert_eq!(places.count(), (0, 1), "and doesn't run out");
    }

    #[rstest]
    #[case::another_person(holder(2, 1, 1), 0, ViewTicketRefusal::NotTheirs)]
    #[case::another_session(holder(1, 2, 1), 0, ViewTicketRefusal::NotTheirs)]
    #[case::another_bot(holder(1, 1, 2), 0, ViewTicketRefusal::NotTheirs)]
    #[case::too_late(holder(1, 1, 1), 30, ViewTicketRefusal::Expired)]
    fn a_ticket_presented_wrongly_opens_nothing_and_is_gone(
        #[case] presents: Holder,
        #[case] secs: u64,
        #[case] expected: ViewTicketRefusal,
    ) {
        let mut places = places(16, 32);
        places.reserve(holder(1, 1, 1), ticket(1), at(0));

        assert_eq!(places.open(&ticket(1), &presents, at(secs)), Err(expected));

        assert_eq!(
            places.open(&ticket(1), &holder(1, 1, 1), at(0)),
            Err(ViewTicketRefusal::Unknown)
        );
        assert_eq!(places.count(), (0, 0), "its place is free");
    }

    #[test]
    fn a_new_ticket_ends_the_one_before_and_an_open_view() {
        let mut places = places(16, 32);
        let (first, second) = (holder(1, 1, 1), holder(1, 2, 2));

        assert_eq!(places.reserve(first, ticket(1), at(0)), None);
        assert_eq!(places.reserve(first, ticket(2), at(0)), None, "none open");
        assert_eq!(
            places.open(&ticket(1), &first, at(0)),
            Err(ViewTicketRefusal::Unknown)
        );
        let number = places.open(&ticket(2), &first, at(0)).unwrap();

        assert_eq!(
            places.reserve(second, ticket(3), at(1)),
            Some(Replaced {
                holder: first,
                number
            })
        );
        // What ends now is the older view, whose place it isn't any more.
        places.free(first.user, number);
        let number = places.open(&ticket(3), &second, at(1)).unwrap();
        places.free(second.user, number);
        assert_eq!(places.count(), (0, 0));
    }
}
