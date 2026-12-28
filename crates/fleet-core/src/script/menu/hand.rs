//! Which hotbar slot the server has in the bot's hand, by what it and the bot
//! told each other ([`ServersHand`]; Plan.md P18.36, ADR-0065).

use crate::mode::HotbarSlot;

/// A set of hotbar slots: a bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Slots(u16);

impl Slots {
    fn one(slot: HotbarSlot) -> Self {
        Self(1_u16.checked_shl(slot.get().into()).unwrap_or_default())
    }

    const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn holds(self, slot: HotbarSlot) -> bool {
        self.0 & Self::one(slot).0 != 0
    }
}

/// The hotbar slots a server may have in the bot's hand.
///
/// **The bot and the server each name the slot to the other, and the words may
/// cross:** where the server names a slot while the bot's own name is on its
/// way to it, it has the bot's in the end, and nothing says so. So one slot
/// isn't enough to say what the server has, and this keeps every slot it may
/// have, as far as the bot was told:
/// - **what the server said last** ([`server_named`](Self::server_named)), or
///   nothing is known before it said anything;
/// - **every name of the bot's that it may still read**
///   ([`bot_named`](Self::bot_named)), until the reply to a barrier behind the
///   last of them says that it has read them all ([`read`](Self::read); the
///   [`ClickGate`](super::ClickGate) counts it as a [`Word`](super::Word)).
///
/// **A server may drop a name without a word:** Paper takes none from a player
/// that's dead or asleep. So a reply that comes then says that the names were
/// read, and not that the last one counts; and a name that was on its way when
/// that ended may have been dropped too
/// ([`names_may_be_lost`](Self::names_may_be_lost)).
///
/// A slot is worth naming again wherever the server doesn't end up with it by
/// itself ([`ends_at`](Self::ends_at)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ServersHand {
    /// What it has, but for the names it hasn't read; `None` where nobody
    /// knows.
    settled: Option<Slots>,
    /// The bot's names it may still read.
    unread: Slots,
    /// The bot's last name, while it counts if it's read.
    named: Option<HotbarSlot>,
    /// The server's own last word since then.
    since: Option<HotbarSlot>,
}

impl ServersHand {
    /// In a world whose server hasn't said anything yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The server says that it has `slot`.
    pub fn server_named(&mut self, slot: HotbarSlot) {
        self.settled = Some(Slots::one(slot));
        self.since = Some(slot);
    }

    /// The server may have any slot: it named one, and nobody could read which.
    pub const fn unknown(&mut self) {
        self.settled = None;
        // Which of the two came first, nobody knows either.
        self.named = None;
        self.since = None;
    }

    /// The bot enters a world, whose server hasn't said anything yet.
    ///
    /// What the bot named before may still be on its way to that server: the
    /// bot is back in the game a moment before it hears of the world, and
    /// azalea names a slot there by itself. The server puts the bot into its
    /// world with a slot of its own, says so, and reads the bot's name behind
    /// that. So the names stay unread, and a proxy that dropped them costs a
    /// question at most.
    pub const fn entered_a_world(&mut self) {
        self.unknown();
    }

    /// The bot names `slot` to the server. The slot it has for sure is no news
    /// to it, and [`is`](Self::is) goes on saying so.
    pub fn bot_named(&mut self, slot: HotbarSlot) {
        self.unread = self.unread.and(Slots::one(slot));
        self.named = Some(slot);
        self.since = None;
    }

    /// The server has read every name of the bot's so far. It took them if the
    /// bot was `able` to have another slot by then: neither dead nor asleep.
    pub fn read(&mut self, able: bool) {
        self.settled = match self.named.filter(|_| able) {
            Some(named) => {
                let since = self.since.map_or_else(Slots::default, Slots::one);
                Some(Slots::one(named).and(since))
            }
            None => self.slots(),
        };
        self.unread = Slots::default();
        self.named = None;
        self.since = None;
    }

    /// The bot can have another slot again, after it couldn't: nobody knows
    /// whether the server read its names before that or after it.
    pub const fn names_may_be_lost(&mut self) {
        self.settled = self.slots();
        self.named = None;
        self.since = None;
    }

    /// The server made the player anew after its death, with the first slot in
    /// its hand or with the one from before, and says neither.
    pub fn made_anew(&mut self) {
        self.names_may_be_lost();
        let first = Slots::one(HotbarSlot::FIRST);
        self.settled = self.settled.map(|slots| slots.and(first));
    }

    /// Whether the server has `slot` for sure, whatever it reads next.
    #[must_use]
    pub fn is(&self, slot: HotbarSlot) -> bool {
        self.slots() == Some(Slots::one(slot))
    }

    /// Whether the server has `slot` once it has read all that the bot named,
    /// if it takes it.
    #[must_use]
    pub fn ends_at(&self, slot: HotbarSlot) -> bool {
        let last = self
            .named
            .filter(|_| self.since.is_none_or(|since| since == slot));
        self.is(slot) || last == Some(slot)
    }

    /// What it has, or will have when it reads one of the bot's names.
    const fn slots(&self) -> Option<Slots> {
        match self.settled {
            Some(settled) => Some(settled.and(self.unread)),
            None => None,
        }
    }

    /// Every slot the server may have by now; `None` where nobody knows, and
    /// it may be any.
    #[must_use]
    pub fn may_have(&self) -> Option<impl Iterator<Item = HotbarSlot> + use<>> {
        let slots = self.slots()?;
        Some(
            (HotbarSlot::FIRST.get()..=HotbarSlot::LAST.get())
                .filter_map(|slot| HotbarSlot::try_from(slot).ok())
                .filter(move |slot| slots.holds(*slot)),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use proptest::prelude::*;

    use super::super::{ClickGate, Word};
    use super::*;

    fn slot(index: u8) -> HotbarSlot {
        index.try_into().unwrap()
    }

    fn may_have(hand: &ServersHand) -> Option<Vec<u8>> {
        Some(hand.may_have()?.map(HotbarSlot::get).collect())
    }

    #[test]
    fn before_the_server_said_anything_it_may_have_any_slot() {
        let mut hand = ServersHand::new();

        let first = may_have(&hand);
        hand.bot_named(slot(4));

        assert_eq!(first, None);
        assert_eq!(may_have(&hand), None, "and it may not have read the bot's");
        assert!(!hand.is(slot(4)));
        assert!(hand.ends_at(slot(4)));
    }

    #[test]
    fn the_servers_own_word_says_what_it_has() {
        let mut hand = ServersHand::new();

        hand.server_named(slot(2));

        assert_eq!(may_have(&hand), Some(vec![2]));
        assert!(hand.is(slot(2)) && hand.ends_at(slot(2)));
        assert!(!hand.is(slot(0)) && !hand.ends_at(slot(0)));
    }

    /// Until it says that it read them, the server may have any of the bot's
    /// names, and the slot from before: also one it was named in between.
    #[test]
    fn a_name_counts_beside_the_old_slot_until_its_read() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(0));

        hand.bot_named(slot(6));
        hand.bot_named(slot(4));
        let on_the_way = may_have(&hand);
        let ends = [0, 6, 4].map(|index| hand.ends_at(slot(index)));
        hand.read(true);

        assert_eq!(on_the_way, Some(vec![0, 4, 6]));
        assert_eq!(ends, [false, false, true]);
        assert_eq!(may_have(&hand), Some(vec![4]));
        assert!(hand.is(slot(4)));
    }

    /// The slot it has is no news, and costs no question.
    #[test]
    fn the_name_of_the_slot_it_has_is_no_news() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(4));

        hand.bot_named(slot(4));

        assert!(hand.is(slot(4)));
    }

    /// Nor does another world make them read: the bot may have named a slot
    /// before it heard of the world's login, and the server reads that name
    /// behind its own word.
    #[test]
    fn a_name_from_before_a_login_may_still_be_read_behind_it() {
        let mut hand = ServersHand::new();
        hand.bot_named(slot(0));

        hand.entered_a_world();
        let at_first = may_have(&hand);
        hand.server_named(slot(5));

        assert_eq!(at_first, None, "the server has said nothing yet");
        assert_eq!(may_have(&hand), Some(vec![0, 5]));
        assert!(!hand.is(slot(5)) && !hand.ends_at(slot(5)));
    }

    /// Even that name is on its way: where the server names another slot
    /// meanwhile, it may read the bot's behind that, and has it again.
    #[test]
    fn a_name_that_was_no_news_may_still_undo_the_servers_own() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(4));
        hand.bot_named(slot(4));

        hand.server_named(slot(1));
        let crossed = (may_have(&hand), hand.ends_at(slot(1)));
        hand.bot_named(slot(1));

        assert_eq!(crossed, (Some(vec![1, 4]), false));
        assert!(hand.ends_at(slot(1)) && !hand.is(slot(1)));
    }

    /// The bot has the slot the server named, and the server the one the bot
    /// did: the reply says that it read the bot's, and not which came first.
    #[test]
    fn names_that_cross_leave_two_slots() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(0));
        hand.bot_named(slot(4));

        hand.server_named(slot(0));
        let ends = hand.ends_at(slot(0));
        hand.read(true);
        let read = may_have(&hand);
        hand.bot_named(slot(0));
        let named_again = hand.is(slot(0));
        hand.read(true);

        assert!(!ends);
        assert_eq!(read, Some(vec![0, 4]));
        assert!(!named_again, "it's news to a server that has the other");
        assert!(hand.is(slot(0)));
    }

    /// A dead or a sleeping bot's names are read, and may not count.
    #[test]
    fn a_name_that_was_read_from_a_bot_that_has_no_hand_proves_nothing() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(0));
        hand.bot_named(slot(4));

        hand.read(false);

        assert_eq!(may_have(&hand), Some(vec![0, 4]));
        assert!(!hand.ends_at(slot(4)), "it has to be named again");
        hand.bot_named(slot(4));
        hand.read(true);
        assert!(hand.is(slot(4)));
    }

    /// Nor does a reply prove one that was on its way when the bot could have
    /// another slot again.
    #[test]
    fn a_name_from_before_the_bot_had_a_hand_again_proves_nothing() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(0));
        hand.bot_named(slot(4));

        hand.names_may_be_lost();
        let ends = hand.ends_at(slot(4));
        hand.read(true);

        assert!(!ends);
        assert_eq!(may_have(&hand), Some(vec![0, 4]));
    }

    /// After a death a server gives the new player the first slot or the one
    /// from before.
    #[test]
    fn a_player_made_anew_may_have_the_first_slot() {
        let mut known = ServersHand::new();
        known.server_named(slot(3));
        let mut first = ServersHand::new();
        first.server_named(slot(0));
        let mut unknown = ServersHand::new();

        known.made_anew();
        first.made_anew();
        unknown.made_anew();

        assert_eq!(may_have(&known), Some(vec![0, 3]));
        assert!(first.is(slot(0)));
        assert_eq!(may_have(&unknown), None);
    }

    /// Nobody could read which slot the server named: any, until it names one
    /// again or takes the bot's.
    #[test]
    fn a_slot_nobody_could_read_may_be_any() {
        let mut hand = ServersHand::new();
        hand.server_named(slot(4));

        hand.unknown();
        let lost = (may_have(&hand), hand.ends_at(slot(4)));
        hand.bot_named(slot(4));
        hand.unknown();
        hand.read(true);
        let after_another = may_have(&hand);
        hand.bot_named(slot(4));
        hand.read(true);

        assert_eq!(lost, (None, false));
        assert_eq!(after_another, None, "it may have come after the bot's name");
        assert!(hand.is(slot(4)));
    }

    /// What happens, for the property below.
    #[derive(Debug, Clone, Copy)]
    enum Event {
        BotNames(u8),
        BotAsks,
        /// The server reads what the bot sent next.
        ServerReads,
        ServerNames(u8),
        /// The bot falls asleep, or wakes up.
        Sleeps(bool),
        /// The server makes the player anew, with the first slot or the one
        /// from before, and says neither.
        MadeAnew {
            keeps: bool,
        },
        /// A proxy moves the bot: the game is over, and the next server hasn't
        /// placed the bot yet.
        Moves,
        /// It places the bot, with a slot of its own in the hand, and then
        /// reads what the bot sent since the move, unless the proxy `drops`
        /// that.
        Places {
            slot: u8,
            drops: bool,
        },
        /// The bot gets into another world with no configuration before it.
        LogsIn(u8),
        /// The bot reads what the server sent next.
        BotReads,
    }

    fn any_event() -> impl Strategy<Value = Event> {
        prop_oneof![
            3 => (0_u8..3).prop_map(Event::BotNames),
            3 => Just(Event::BotAsks),
            6 => Just(Event::ServerReads),
            2 => (0_u8..3).prop_map(Event::ServerNames),
            1 => any::<bool>().prop_map(Event::Sleeps),
            1 => any::<bool>().prop_map(|keeps| Event::MadeAnew { keeps }),
            1 => Just(Event::Moves),
            3 => (0_u8..3, any::<bool>()).prop_map(|(slot, drops)| Event::Places { slot, drops }),
            1 => (0_u8..3).prop_map(Event::LogsIn),
            6 => Just(Event::BotReads),
        ]
    }

    /// What's on its way to the server.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Up {
        Name(u8),
        Request,
    }

    /// What's on its way to the bot.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Down {
        Held(u8),
        Reply,
        Sleeps(bool),
        MadeAnew,
        Login,
    }

    /// Where a move to another server is.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    enum Move {
        /// Over: the bot has read the login.
        #[default]
        Done,
        /// No server has placed the bot yet.
        OnItsWay,
        /// The next server placed the bot, which hasn't read the login yet.
        Placed,
    }

    /// A server that takes no name from a sleeping player, as Paper's, and a
    /// bot that hears of it in order. Before it has read a move's login, the
    /// bot asks nothing.
    #[derive(Debug, Default)]
    struct Talk {
        has: u8,
        sleeps: bool,
        moves: Move,
        up: VecDeque<Up>,
        down: VecDeque<Down>,
        bot_sleeps: bool,
        hand: ServersHand,
        gate: ClickGate,
    }

    impl Talk {
        /// The server has the bot as a new player, with `slot` in its hand.
        fn is_placed(&mut self, slot: u8) {
            if self.moves == Move::OnItsWay {
                self.moves = Move::Placed;
            }
            self.has = slot;
            self.sleeps = false;
            self.down.extend([Down::Login, Down::Held(slot)]);
        }

        fn happens(&mut self, event: Event) {
            match event {
                Event::Moves => {
                    *self = Self {
                        moves: Move::OnItsWay,
                        gate: self.gate.clone(),
                        ..Self::default()
                    };
                    assert_eq!(self.gate.starts_anew(), None);
                }
                Event::Places { slot, drops } if self.moves == Move::OnItsWay => {
                    if drops {
                        self.up.clear();
                    }
                    self.is_placed(slot);
                }
                Event::Places { .. } => {}
                Event::BotAsks if self.moves != Move::Done => {}
                // Nobody reads the bot's packets yet, or says anything.
                Event::ServerReads
                | Event::ServerNames(_)
                | Event::Sleeps(_)
                | Event::MadeAnew { .. }
                | Event::LogsIn(_)
                    if self.moves == Move::OnItsWay => {}
                Event::LogsIn(slot) => self.is_placed(slot),
                Event::BotNames(index) => {
                    self.hand.bot_named(slot(index));
                    self.gate.said(Word::Slot);
                    self.up.push_back(Up::Name(index));
                }
                Event::BotAsks => {
                    assert!(self.gate.ask());
                    self.up.push_back(Up::Request);
                }
                Event::ServerReads => match self.up.pop_front() {
                    Some(Up::Name(index)) if !self.sleeps => self.has = index,
                    Some(Up::Request) => self.down.push_back(Down::Reply),
                    _ => {}
                },
                Event::ServerNames(index) => {
                    self.has = index;
                    self.down.push_back(Down::Held(index));
                }
                Event::Sleeps(sleeps) => {
                    self.sleeps = sleeps;
                    self.down.push_back(Down::Sleeps(sleeps));
                }
                Event::MadeAnew { keeps } => {
                    if !keeps {
                        self.has = 0;
                    }
                    self.down.push_back(Down::MadeAnew);
                }
                Event::BotReads => self.bot_reads(),
            }
        }

        fn bot_reads(&mut self) {
            match self.down.pop_front() {
                Some(Down::Held(index)) => self.hand.server_named(slot(index)),
                Some(Down::Reply) => {
                    let was_unread = self.gate.is_unread(Word::Slot);
                    self.gate.barrier_answered();
                    if was_unread && !self.gate.is_unread(Word::Slot) {
                        self.hand.read(!self.bot_sleeps);
                    }
                }
                Some(Down::Sleeps(sleeps)) => {
                    if self.bot_sleeps && !sleeps {
                        self.hand.names_may_be_lost();
                    }
                    self.bot_sleeps = sleeps;
                }
                Some(Down::MadeAnew) => self.hand.made_anew(),
                Some(Down::Login) => {
                    self.hand.entered_a_world();
                    self.bot_sleeps = false;
                    self.moves = Move::Done;
                }
                None => {}
            }
        }
    }

    proptest! {
        /// Whatever crosses, gets dropped or is made anew: once the bot has
        /// read all that the server said, the server has one of the slots it
        /// may have, and so it does after each name that's still on its way.
        /// And a bot that's awake always gets there: a name, a question and
        /// its reply leave one slot.
        #[test]
        fn the_server_has_one_of_the_slots_it_may_have(
            events in proptest::collection::vec(any_event(), 1..80),
        ) {
            let mut talk = Talk::default();
            for event in events {
                talk.happens(event);
                if !talk.down.iter().any(|word| *word != Down::Reply)
                    && let Some(slots) = may_have(&talk.hand)
                {
                    prop_assert!(slots.contains(&talk.has), "{:?} of {:?}", talk.has, slots);
                    for word in &talk.up {
                        if let Up::Name(index) = word {
                            prop_assert!(slots.contains(index), "{} of {:?}", index, slots);
                        }
                    }
                }
                for index in 0..3 {
                    let (is, ends) = (talk.hand.is(slot(index)), talk.hand.ends_at(slot(index)));
                    prop_assert!(ends || !is, "it has {}, and ends there", index);
                    prop_assert!(
                        is || !ends || talk.gate.is_unread(Word::Slot),
                        "nothing would say that it has {}", index
                    );
                }
            }

            talk.happens(Event::Places { slot: 0, drops: false });
            talk.happens(Event::Sleeps(false));
            while talk.moves != Move::Done {
                talk.happens(Event::BotReads);
            }
            talk.happens(Event::BotNames(2));
            talk.happens(Event::BotAsks);
            while !talk.up.is_empty() || !talk.down.is_empty() {
                talk.happens(Event::ServerReads);
                talk.happens(Event::BotReads);
            }
            if !talk.hand.ends_at(slot(2)) {
                // The name was on its way as the bot woke up.
                talk.happens(Event::BotNames(2));
                talk.happens(Event::BotAsks);
                talk.happens(Event::ServerReads);
                talk.happens(Event::ServerReads);
                talk.happens(Event::BotReads);
            }
            prop_assert_eq!(talk.has, 2);
            prop_assert!(talk.hand.is(slot(2)), "{:?}", talk.hand);
        }
    }
}
