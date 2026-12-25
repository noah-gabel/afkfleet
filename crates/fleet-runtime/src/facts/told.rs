//! [`Told`]: what one watch has been told, and the update that waits for it.
//! Plain data: no clock and no lock.

use core::task::Waker;

use fleet_core::live::{LiveFacts, LiveParts, LiveSlot, LiveUpdate};

/// One watch's side of a [`FactsSlot`](super::FactsSlot).
///
/// Its bound: `known` is one bot's facts, and `waiting` at most as much
/// again, however often the bot's server changes them.
pub(super) struct Told {
    parts: LiveParts,
    /// Whether the watch's first answer is made (F8): until then nothing is
    /// handed out.
    begun: bool,
    /// What the watch's holder knows once it took what waits.
    known: LiveFacts,
    /// What the holder hasn't taken yet. It never forgets a part of which
    /// something is known by now.
    waiting: LiveUpdate,
    /// The last slot of the last piece: the next one starts after it.
    after: Option<LiveSlot>,
    /// The holder's waker, while it waits.
    waker: Option<Waker>,
}

/// Whoever waits on a watch hears its end.
impl Drop for Told {
    fn drop(&mut self) {
        self.wake();
    }
}

impl Told {
    pub(super) fn new(parts: LiveParts) -> Self {
        Self {
            parts,
            begun: false,
            known: LiveFacts::new(),
            // As good as nothing known: the first look replaces it.
            waiting: LiveUpdate::forgetting(parts),
            after: None,
            waker: None,
        }
    }

    pub(super) const fn parts(&self) -> LiveParts {
        self.parts
    }

    fn wake(&mut self) {
        // Tokio's wakers only schedule their task: nothing runs in here.
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }

    /// Takes in what is known of the bot now. The first time, that is the
    /// watch's answer: its parts whole, even when nothing is known. After it,
    /// what differs from what the holder was told is merged into what waits
    /// for it.
    ///
    /// **A part whose loss still waits to be told, and which is known again,
    /// is told whole instead:** merged, the update would forget what it then
    /// tells, which a watch's answer never does (F8). Whole, it's right
    /// whatever the holder has of the part.
    pub(super) fn tell(&mut self, facts: LiveFacts) {
        let changed = self.known.diff(&facts, self.parts);
        if self.begun && changed.is_empty() {
            return;
        }
        self.begun = true;
        let lost = self.waiting.forgotten();
        if !lost.is_empty() {
            self.waiting = without_losses(&self.waiting);
        }
        self.waiting.merge(changed);
        self.waiting.merge(facts.whole(lost));
        self.known = facts;
        self.wake();
    }

    /// Whether something waits; if nothing does, `waker` hears of the next.
    pub(super) fn waits(&mut self, waker: &Waker) -> bool {
        // Registered either way: a watch that ends wakes its holder too.
        self.waker = Some(waker.clone());
        self.begun && !self.waiting.is_empty()
    }

    /// The next message's worth of what waits, at most
    /// `LiveUpdate::MAX_WEIGHT` heavy: all of it, or what is forgotten with
    /// everything but the slots, and as many slots as fit.
    ///
    /// **The slots take turns:** a piece starts after the last slot of the one
    /// before, so a server that keeps rewriting the first slots never holds
    /// up the last. What one piece forgets, no later one of the same update
    /// tells, so their order is free.
    pub(super) fn piece(&mut self) -> LiveUpdate {
        let whole = core::mem::take(&mut self.waiting);
        if whole.weight() <= LiveUpdate::MAX_WEIGHT {
            self.after = None;
            return whole;
        }
        let mut piece = but_the_slots(&whole, whole.forgotten());
        let start = self.after;
        let has_had_its_turn = |slot: LiveSlot| start.is_some_and(|after| slot <= after);
        let empty = LiveUpdate::default().weight();
        let mut weight = piece.weight();
        let mut full = false;
        for had_its_turn in [false, true] {
            for (slot, value) in whole.slots() {
                if has_had_its_turn(slot) != had_its_turn {
                    continue;
                }
                let alone = LiveUpdate::default().with_slot(slot, value.clone());
                let adds = alone.weight().saturating_sub(empty);
                // A slot heavier than a message would travel alone, as in
                // `LiveUpdate::split`: none is, and none is ever stuck.
                full = full
                    || (!piece.is_empty() && weight.saturating_add(adds) > LiveUpdate::MAX_WEIGHT);
                if full {
                    self.waiting.merge(alone);
                } else {
                    weight = weight.saturating_add(adds);
                    self.after = Some(slot);
                    piece.merge(alone);
                }
            }
        }
        piece
    }
}

/// `update` with `forgotten` as what it forgets, and without its slots.
fn but_the_slots(update: &LiveUpdate, forgotten: LiveParts) -> LiveUpdate {
    let mut rest = LiveUpdate::forgetting(forgotten);
    if let Some(vitals) = update.vitals() {
        rest = rest.with_vitals(vitals);
    }
    if let Some(place) = update.place() {
        rest = rest.with_place(place.clone());
    }
    if let Some(held) = update.held() {
        rest = rest.with_held(held);
    }
    rest
}

/// `update`'s values alone: nothing of it is forgotten.
fn without_losses(update: &LiveUpdate) -> LiveUpdate {
    update.slots().fold(
        but_the_slots(update, LiveParts::NONE),
        |values, (slot, value)| values.with_slot(slot, value.clone()),
    )
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;
    use core::sync::atomic::{AtomicUsize, Ordering};
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::task::Wake;

    use fleet_core::live::{Food, LiveItem, LivePart, Place, SlotValue, Vitals};
    use fleet_core::mode::HotbarSlot;
    use fleet_core::script::Position;
    use fleet_core::script::menu::{Item, ItemData, Lore};
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    fn food(points: u8) -> Vitals {
        Vitals {
            health: None,
            max_health: None,
            food: Some(Food::try_new(points).unwrap()),
        }
    }

    fn place(x: f64) -> Place {
        let position = Position::try_new(x, 64.0, 0.0).unwrap();
        Place::try_new(position, 0.0, 0.0, "minecraft:overworld".parse().unwrap()).unwrap()
    }

    /// An item with `lines` lines of lore as long as an item keeps them: with
    /// 16 an inventory takes a dozen messages, with none it fits into one.
    fn item(letter: char, lines: usize) -> LiveItem {
        let line = letter.to_string().repeat(Lore::MAX_LINE);
        let item = Item::new(
            "minecraft:paper".parse().unwrap(),
            NonZeroU32::MIN,
            ItemData::new(Vec::new()),
        )
        .with_lore(vec![line; lines]);
        LiveItem::new(item, None)
    }

    /// Facts of any kind: each part known or not, and of the inventory any
    /// slots, empty, light or heavy.
    fn any_facts() -> impl Strategy<Value = LiveFacts> {
        let slot = prop_oneof![
            1 => Just(SlotValue::NotKnown),
            1 => Just(SlotValue::Empty),
            1 => prop::char::range('a', 'c').prop_map(|letter| SlotValue::Item(item(letter, 0))),
            3 => prop::char::range('a', 'c')
                .prop_map(|letter| SlotValue::Item(item(letter, Lore::MAX_LINES))),
        ];
        (
            prop::option::of(0..=20_u8),
            prop::option::of(0..4_u8),
            prop::option::of(0..9_u8),
            prop::collection::vec(slot, LiveSlot::COUNT),
        )
            .prop_map(|(points, x, held, slots)| {
                let mut facts = LiveFacts::new();
                if let Some(points) = points {
                    facts = facts.with_vitals(food(points));
                }
                if let Some(x) = x {
                    facts = facts.with_place(place(f64::from(x)));
                }
                if let Some(held) = held {
                    let held = HotbarSlot::try_from(held).unwrap();
                    facts = facts.with_known_slots(held, LiveSlot::all().zip(slots));
                }
                facts
            })
    }

    fn any_parts() -> impl Strategy<Value = LiveParts> {
        prop::sample::subsequence(LivePart::ALL.to_vec(), 1..=LivePart::ALL.len())
            .prop_map(LiveParts::of)
    }

    #[derive(Debug, Clone)]
    enum Step {
        Tell(LiveFacts),
        Take,
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 64,
            ..ProptestConfig::default()
        })]

        /// Whatever is seen and however slowly the holder takes it: every
        /// message fits, none forgets a part of which anything is known, and
        /// once nothing waits the holder knows what was last seen, of the
        /// watched parts alone.
        #[test]
        fn whoever_takes_every_piece_knows_what_was_last_seen(
            parts in any_parts(),
            steps in prop::collection::vec(
                prop_oneof![any_facts().prop_map(Step::Tell), Just(Step::Take)],
                1..12,
            ),
        ) {
            let mut told = Told::new(parts);
            let mut holder = LiveFacts::new();
            let mut last = LiveFacts::new();
            told.tell(LiveFacts::new());
            let mut take = |told: &mut Told, last: &LiveFacts| -> Result<bool, TestCaseError> {
                if !told.waits(Waker::noop()) {
                    return Ok(false);
                }
                let piece = told.piece();
                prop_assert!(!piece.is_empty());
                prop_assert!(piece.weight() <= LiveUpdate::MAX_WEIGHT);
                let not_known = last.whole(parts).forgotten();
                prop_assert!(
                    piece.forgotten().iter().all(|part| not_known.contains(part)),
                    "{:?} forgotten, {not_known:?} not known",
                    piece.forgotten()
                );
                holder.apply(&piece);
                Ok(true)
            };

            for step in steps {
                match step {
                    Step::Tell(facts) => {
                        last = facts.only(parts);
                        told.tell(facts);
                    }
                    Step::Take => {
                        take(&mut told, &last)?;
                    }
                }
            }
            let mut pieces = 0;
            while take(&mut told, &last)? {
                pieces += 1;
                prop_assert!(pieces <= LiveSlot::COUNT, "what waits runs out");
            }

            prop_assert_eq!(holder, last);
        }
    }

    /// A chest is open: the armor and the offhand aren't known, and slot 36
    /// holds `letter`'s item.
    fn beside_a_chest(letter: char) -> LiveFacts {
        let known = LiveSlot::all().map(|slot| match slot.get() {
            5..=8 | 45 => (slot, SlotValue::NotKnown),
            36 => (slot, SlotValue::Item(item(letter, 0))),
            _ => (slot, SlotValue::Empty),
        });
        LiveFacts::new()
            .with_vitals(food(7))
            .with_known_slots(HotbarSlot::FIRST, known)
    }

    /// What a watch is answered with first (F8): all 41 slots, and nothing
    /// forgotten that it then tells, whatever was seen before it went.
    #[rstest]
    #[case::the_first_look(&[])]
    #[case::a_look_that_failed_before_it(&[LiveFacts::new()])]
    #[case::a_look_that_failed_after_one_that_didnt(&[beside_a_chest('a'), LiveFacts::new()])]
    #[case::other_facts_before_it(&[beside_a_chest('b')])]
    fn the_first_answer_is_whole_and_forgets_nothing_it_tells(#[case] before: &[LiveFacts]) {
        let mut told = Told::new(LiveParts::ALL);

        for seen in before {
            told.tell(seen.clone());
        }
        told.tell(beside_a_chest('a'));
        let first = told.piece();

        assert_eq!(first, beside_a_chest('a').whole(LiveParts::ALL));
        assert_eq!(first.slots().count(), LiveSlot::COUNT);
        assert_eq!(first.forgotten(), LiveParts::of([LivePart::Place]));
        assert!(!told.waits(Waker::noop()));
    }

    /// The holder has a part of the inventory, and it was lost and found
    /// again before the next message: it's told whole, over what the holder
    /// has, and never forgotten.
    #[test]
    fn a_part_known_again_before_its_loss_was_told_is_told_whole() {
        let heavy = LiveFacts::new().with_inventory(
            HotbarSlot::FIRST,
            LiveSlot::all().map(|slot| (slot, item('b', Lore::MAX_LINES))),
        );
        let mut told = Told::new(LiveParts::of([LivePart::Inventory]));
        let mut holder = LiveFacts::new();
        told.tell(heavy);
        let piece = told.piece();
        assert!(piece.slots().count() < LiveSlot::COUNT, "one piece of many");
        holder.apply(&piece);

        told.tell(LiveFacts::new());
        told.tell(beside_a_chest('a'));
        let next = told.piece();
        holder.apply(&next);

        assert_eq!(next.forgotten(), LiveParts::NONE);
        let inventory = LiveParts::of([LivePart::Inventory]);
        assert_eq!(holder, beside_a_chest('a').only(inventory));
    }

    /// Between two pieces the server rewrites everything again: the slots
    /// take turns, whoever is first.
    #[test]
    fn slots_that_keep_changing_take_turns() {
        let whole = |letter: char| {
            LiveFacts::new().with_inventory(
                HotbarSlot::FIRST,
                LiveSlot::all().map(|slot| (slot, item(letter, Lore::MAX_LINES))),
            )
        };
        let mut told = Told::new(LiveParts::ALL);
        let mut seen = BTreeSet::new();
        let mut pieces = 0;

        for letter in ['a', 'b'].into_iter().cycle().take(40) {
            told.tell(whole(letter));
            seen.extend(told.piece().slots().map(|(slot, _)| slot));
            pieces += 1;
            if seen.len() == LiveSlot::COUNT {
                break;
            }
        }

        assert_eq!(seen.len(), LiveSlot::COUNT);
        assert!(pieces < 15, "{pieces} pieces until each had its turn");
    }

    /// Counts how often it was woken.
    #[derive(Default)]
    struct Woken(AtomicUsize);

    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn whoever_waits_is_woken_by_news_and_by_the_end_and_by_nothing_else() {
        let woken = Arc::new(Woken::default());
        let waker = Waker::from(Arc::clone(&woken));
        let count = || woken.0.load(Ordering::SeqCst);
        let facts = LiveFacts::new().with_vitals(food(7));
        let mut told = Told::new(LiveParts::ALL);
        told.tell(facts.clone());
        assert!(told.waits(&waker));
        let _first = told.piece();
        assert!(!told.waits(&waker));

        told.tell(facts);
        let same = count();
        told.tell(LiveFacts::new());
        let news = count();
        let _forgotten = told.piece();
        assert!(!told.waits(&waker));
        drop(told);

        assert_eq!([same, news, count()], [0, 1, 2]);
    }
}
