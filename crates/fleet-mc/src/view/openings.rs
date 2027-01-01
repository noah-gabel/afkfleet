//! What isn't to be told yet, because what belongs to it may still be on its way: [`Openings`]
//! and [`Newcomers`], by what [`Arrivals`] counted (Plan.md P18.9; ADR-0080).
//!
//! **A server writes what belongs together in one of its ticks, and the network may part it.**
//! Where rock goes, a server with anti-xray tells the true blocks behind it in the same tick,
//! and where a player comes, that it's invisible. A look between the two would tell the made-up
//! ores and the hidden player. Nothing in the protocol ends a tick, but TCP keeps the order: once
//! something came that the server can only have written later, everything before it is in. So a
//! word is whole when the server was heard again [`BURST`] of the bot's ticks later, and
//! [`SLACK`] more have passed.
//!
//! **A silent server proves nothing,** and what it said last waits with it: a second as a rule,
//! since a server tells the time that often, and a keep-alive's pause at most.

use core::ops::Bound;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use azalea::block::BlockState;
use fleet_core::live_view::{Cell, ChunkPos, SectionPos};
use fleet_core::script::BlockPosition;

/// For how many of the bot's ticks what comes may still be the rest of one of the server's. Its
/// packets leave together, so they come within moments of each other, or after a loss all at
/// once.
const BURST: u64 = 3;
/// How many ticks more are for the rest of what a lost packet held up.
const SLACK: u64 = 2;
/// The most blocks kept as they were: as many as four sections have. Past it a section where
/// something opens is missing as a whole until the server has said all: late, and little memory.
const MOST_CELLS: usize = 16 * 1024;
/// The most entities that wait each on its own. Past it all of them wait.
const MOST_NEWCOMERS: usize = 4 * 1024;

/// When the server was heard, in the bot's ticks, since somebody watches.
#[derive(Debug, Default)]
pub(super) struct Arrivals {
    tick: u64,
    /// Whether it was heard in this tick.
    is_heard: bool,
    /// In which of the last ticks it was heard, the last one in the lowest bit.
    recent: u8,
    /// The last tick it was heard in that lies far enough back.
    proven: Option<u64>,
    /// When it last said something nobody could read.
    lost: Option<u64>,
}

/// A moment by [`Arrivals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Moment(u64);

impl Moment {
    /// What belongs to it was lost.
    const NEVER: Self = Self(u64::MAX);
}

impl Arrivals {
    /// A packet came.
    pub(super) const fn hear(&mut self) {
        self.is_heard = true;
    }

    /// A packet came that nobody could read, and it may have belonged to whatever is said
    /// around now.
    pub(super) const fn lose(&mut self) {
        self.lost = Some(self.tick);
    }

    /// A tick of the bot's ends.
    pub(super) fn tick(&mut self) {
        self.recent = self.recent << 1 | u8::from(self.is_heard);
        self.is_heard = false;
        if self.recent >> SLACK & 1 == 1 {
            self.proven = self.tick.checked_sub(SLACK);
        }
        self.tick += 1;
    }

    /// The moment of what is said now.
    pub(super) const fn now(&self) -> Moment {
        Moment(self.tick)
    }

    /// Whether something nobody could read came so short a while ago that it may belong to what
    /// is said now.
    pub(super) fn is_losing(&self) -> bool {
        self.lost.is_some_and(|lost| self.tick <= lost + BURST)
    }

    /// The moment of a block that goes now: what's behind it may have been lost.
    pub(super) fn now_of_a_block(&self) -> Moment {
        if self.is_losing() {
            Moment::NEVER
        } else {
            self.now()
        }
    }

    /// Whether everything that belongs to what the server said at `moment` is in.
    pub(super) fn is_whole(&self, moment: Moment) -> bool {
        self.proven >= Some(moment.0.saturating_add(BURST))
    }
}

/// What opened in a section and isn't told yet.
#[derive(Debug)]
enum Held {
    /// The blocks as they were, and when the last of them opened.
    Cells(BTreeMap<Cell, (BlockState, Moment)>),
    /// Too much to keep.
    Whole(Moment),
}

/// What a look at a section finds where something opened.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Before<'a> {
    /// These blocks are to be told as they were.
    Cells(&'a BTreeMap<Cell, (BlockState, Moment)>),
    /// Nobody can say what's there.
    Unknown,
}

/// The blocks that made room a moment ago, as they were before: what's behind them may still
/// be made up.
#[derive(Debug, Default)]
pub(super) struct Openings {
    sections: BTreeMap<SectionPos, Held>,
    cells: usize,
    /// The sections in which something may still become whole: each tick looks at these alone.
    /// What's in doubt for good piles up as a server likes.
    waiting: BTreeSet<SectionPos>,
}

/// What is told from now on.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    pub(super) blocks: Vec<BlockPosition>,
    /// Of these all of a section.
    pub(super) chunks: Vec<ChunkPos>,
}

/// A section is looked at. How many there are is a server's choice, so the tests count it.
fn look() {
    #[cfg(test)]
    tests::LOOKS.with(|looks| looks.set(looks.get() + 1));
}

impl Openings {
    /// The block `at` was `old` and made room `now`. A block that opens again before it was
    /// told stays as it was first. Whether the whole section is missing from now on.
    pub(super) fn open(&mut self, at: BlockPosition, old: BlockState, now: Moment) -> bool {
        let section = SectionPos::holding(at);
        if now != Moment::NEVER {
            self.waiting.insert(section);
        }
        let is_full = self.cells >= MOST_CELLS;
        match self
            .sections
            .entry(section)
            .or_insert_with(|| Held::Cells(BTreeMap::new()))
        {
            Held::Whole(last) => {
                *last = now.max(*last);
                false
            }
            Held::Cells(cells) => {
                let cell = Cell::holding(at);
                if let Some((_, last)) = cells.get_mut(&cell) {
                    *last = now.max(*last);
                    return false;
                }
                if is_full {
                    self.cells -= cells.len();
                    // What was in doubt of any of them is of the section now.
                    let last = cells.values().fold(now, |last, (_, one)| last.max(*one));
                    self.sections.insert(section, Held::Whole(last));
                    return true;
                }
                cells.insert(cell, (old, now));
                self.cells += 1;
                false
            }
        }
    }

    /// Whether the block `at` waits by itself.
    #[cfg(test)]
    pub(super) fn holds(&self, at: BlockPosition) -> bool {
        matches!(
            self.sections.get(&SectionPos::holding(at)),
            Some(Held::Cells(cells)) if cells.contains_key(&Cell::holding(at))
        )
    }

    /// The block `at` has closed again: nothing is behind it that could be told.
    pub(super) fn close(&mut self, at: BlockPosition) {
        let section = SectionPos::holding(at);
        if let Some(Held::Cells(cells)) = self.sections.get_mut(&section)
            && cells.remove(&Cell::holding(at)).is_some()
        {
            self.cells -= 1;
            if cells.is_empty() {
                self.sections.remove(&section);
            }
        }
    }

    /// Lets go of whatever the server has said all of by now.
    pub(super) fn tell(&mut self, arrivals: &Arrivals) -> Told {
        let mut told = Told::default();
        let mut waiting = core::mem::take(&mut self.waiting);
        waiting.retain(|section| {
            look();
            // What has closed or is gone waits no more.
            let Some(held) = self.sections.get_mut(section) else {
                return false;
            };
            let (is_told, waits) = match held {
                Held::Whole(last) if arrivals.is_whole(*last) => {
                    told.chunks.push(section.chunk);
                    (true, false)
                }
                Held::Whole(last) => (false, *last != Moment::NEVER),
                Held::Cells(cells) => {
                    cells.retain(|cell, (_, last)| {
                        let is_whole = arrivals.is_whole(*last);
                        if is_whole {
                            told.blocks.push(section.block(*cell));
                        }
                        !is_whole
                    });
                    let mut left = cells.values();
                    (
                        cells.is_empty(),
                        left.any(|(_, last)| *last != Moment::NEVER),
                    )
                }
            };
            if is_told {
                self.sections.remove(section);
            }
            waits
        });
        self.waiting = waiting;
        self.cells -= told.blocks.len();
        told
    }

    /// What waits in `chunk`, or anywhere.
    fn held(&self, chunk: Option<ChunkPos>) -> impl Iterator<Item = (&SectionPos, &Held)> {
        let bound = |chunk, y| Bound::Included(SectionPos { chunk, y });
        let range = match chunk {
            Some(chunk) => (bound(chunk, i32::MIN), bound(chunk, i32::MAX)),
            None => (Bound::Unbounded, Bound::Unbounded),
        };
        self.sections.range(range).inspect(|_| look())
    }

    /// What of `section` isn't told yet.
    pub(super) fn of(&self, section: SectionPos) -> Option<Before<'_>> {
        Some(match self.sections.get(&section)? {
            Held::Cells(cells) => Before::Cells(cells),
            Held::Whole(_) => Before::Unknown,
        })
    }

    /// A packet nobody could read came, and it may have told what's behind any of these: they
    /// stay as they were until they close, or their chunk or the whole world goes.
    pub(super) fn doubt(&mut self) {
        // Whatever doesn't wait is in doubt already.
        for section in core::mem::take(&mut self.waiting) {
            look();
            match self.sections.get_mut(&section) {
                Some(Held::Whole(last)) => *last = Moment::NEVER,
                Some(Held::Cells(cells)) => cells
                    .values_mut()
                    .for_each(|(_, last)| *last = Moment::NEVER),
                None => {}
            }
        }
    }

    /// The chunks in which something may be made up for good, as what was said of it was lost:
    /// those of the blocks that opened then, in `chunk` or in all, and where such a block stands
    /// at a border, the one beside.
    pub(super) fn doubted(&self, chunk: Option<ChunkPos>) -> BTreeSet<ChunkPos> {
        let is_lost = |last: &Moment| *last == Moment::NEVER;
        let mut doubted = BTreeSet::new();
        for (section, held) in self.held(chunk) {
            match held {
                Held::Whole(last) if is_lost(last) => {
                    let corner = Cell::all().next().map(|cell| section.block(cell));
                    doubted.extend(corner.into_iter().flat_map(|at| around(at, 16)));
                }
                Held::Whole(_) => {}
                Held::Cells(cells) => {
                    let lost = cells.iter().filter(|(_, (_, last))| is_lost(last));
                    doubted.extend(lost.flat_map(|(cell, _)| around(section.block(*cell), 1)));
                }
            }
        }
        doubted
    }

    /// The bot has forgotten `chunk`, and nothing of it is told.
    pub(super) fn forget(&mut self, chunk: ChunkPos) {
        let gone: Vec<SectionPos> = self.held(Some(chunk)).map(|(at, _)| *at).collect();
        for section in gone {
            if let Some(Held::Cells(cells)) = self.sections.remove(&section) {
                self.cells -= cells.len();
            }
        }
    }

    /// Nothing waits any more: the bot is in another world.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The chunks that hold `at` and what's so many blocks to its sides.
fn around(at: BlockPosition, blocks: i32) -> [ChunkPos; 5] {
    [(0, 0), (-blocks, 0), (blocks, 0), (0, -blocks), (0, blocks)].map(|(x, z)| {
        ChunkPos::holding(BlockPosition {
            x: at.x.saturating_add(x),
            z: at.z.saturating_add(z),
            ..at
        })
    })
}

/// The entities the server told of a moment ago, by its numbers: whether one is invisible may
/// still be on its way.
#[derive(Debug, Default)]
pub(super) struct Newcomers {
    since: HashMap<i32, Moment>,
    /// Too many came to keep each.
    crowd: Option<Moment>,
}

impl Newcomers {
    pub(super) fn come(&mut self, id: i32, now: Moment) {
        if self.since.len() >= MOST_NEWCOMERS {
            // Nobody waits for longer than who came last. Who is in doubt for good isn't here
            // (`LostLooks`).
            self.since.clear();
            self.crowd = Some(now);
        }
        self.since.insert(id, now);
    }

    /// An entity is gone.
    pub(super) fn go(&mut self, id: i32) {
        self.since.remove(&id);
    }

    /// Forgets whoever the server has said all of by now.
    pub(super) fn settle(&mut self, arrivals: &Arrivals) {
        self.crowd = self.crowd.filter(|last| !arrivals.is_whole(*last));
        self.since.retain(|_, since| !arrivals.is_whole(*since));
    }

    /// Whether something about the entity may still be missing.
    pub(super) fn is_new(&self, id: i32) -> bool {
        self.crowd.is_some() || self.since.contains_key(&id)
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell as Count;

    use azalea::registry::builtin::BlockKind;
    use rstest::rstest;

    use super::*;

    thread_local! {
        /// How many sections this test has looked at.
        pub(super) static LOOKS: Count<usize> = const { Count::new(0) };
    }

    fn at(x: i32, y: i32, z: i32) -> BlockPosition {
        BlockPosition { x, y, z }
    }

    fn stone() -> BlockState {
        BlockKind::Stone.into()
    }

    fn dirt() -> BlockState {
        BlockKind::Dirt.into()
    }

    /// Ticks, heard or not.
    fn pass(arrivals: &mut Arrivals, heard: &[bool]) {
        for heard in heard {
            if *heard {
                arrivals.hear();
            }
            arrivals.tick();
        }
    }

    /// Ticks of a busy server until what it says now is whole, but for the last one.
    fn almost(arrivals: &mut Arrivals) {
        pass(arrivals, &[true; 5]);
    }

    fn cells(openings: &Openings, of: BlockPosition) -> Vec<BlockState> {
        match openings.of(SectionPos::holding(of)) {
            Some(Before::Cells(cells)) => cells.values().map(|(old, _)| *old).collect(),
            Some(Before::Unknown) => panic!("the section is missing"),
            None => Vec::new(),
        }
    }

    #[rstest]
    #[case::at_once(&[], false)]
    #[case::its_own_burst(&[true, true, true], false)]
    #[case::heard_again(&[true, true, true, true], false)]
    #[case::heard_again_and_the_rest_had_time(&[true, true, true, true, false, false], true)]
    // A lost packet holds up everything behind it: silence proves nothing.
    #[case::a_gap(&[true, false, false, false, false, false, false, false], false)]
    #[case::right_behind_the_gap(&[true, true, false, false, false, false, true], false)]
    #[case::some_time_behind_the_gap(&[true, true, false, false, false, false, true, false, false], true)]
    fn a_word_is_whole_once_the_server_was_heard_again_some_ticks_later(
        #[case] heard: &[bool],
        #[case] is_whole: bool,
    ) {
        let mut arrivals = Arrivals::default();
        pass(&mut arrivals, &[true; 9]);
        arrivals.hear();
        let word = arrivals.now();

        pass(&mut arrivals, heard);

        assert_eq!(arrivals.is_whole(word), is_whole);
    }

    #[test]
    fn what_is_said_around_something_unreadable_is_never_whole() {
        let mut arrivals = Arrivals::default();
        arrivals.lose();
        pass(&mut arrivals, &[true; 3]);
        let near = arrivals.now_of_a_block();
        pass(&mut arrivals, &[true]);
        let later = arrivals.now_of_a_block();

        pass(&mut arrivals, &[true; 100]);

        assert_eq!(
            [near, later].map(|moment| arrivals.is_whole(moment)),
            [false, true]
        );
    }

    #[test]
    fn a_block_that_opened_stays_as_it_was_until_the_server_has_said_all() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let (first, second) = (at(-1, 64, 5), at(3, 64, 5));
        openings.open(first, stone(), arrivals.now());
        pass(&mut arrivals, &[true]);
        openings.open(second, dirt(), arrivals.now());

        pass(&mut arrivals, &[true; 4]);
        assert_eq!(openings.tell(&arrivals), Told::default());
        assert_eq!(cells(&openings, first), [stone()]);
        pass(&mut arrivals, &[true]);
        assert_eq!(openings.tell(&arrivals).blocks, [first]);
        assert!(!openings.holds(first) && openings.holds(second));
        assert_eq!(openings.of(SectionPos::holding(first)), None);
        pass(&mut arrivals, &[true]);
        assert_eq!(openings.tell(&arrivals).blocks, [second]);
        assert_eq!((openings.cells, openings.sections.len()), (0, 0));
    }

    /// It's told as it was first, and waits from the last time on.
    #[test]
    fn a_block_that_opens_again_waits_again() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let block = at(0, 0, 0);
        openings.open(block, stone(), arrivals.now());
        pass(&mut arrivals, &[true]);
        openings.open(block, dirt(), arrivals.now());
        almost(&mut arrivals);

        assert_eq!(openings.tell(&arrivals), Told::default());
        assert_eq!(cells(&openings, block), [stone()]);
        pass(&mut arrivals, &[true]);
        assert_eq!(openings.tell(&arrivals).blocks, [block]);
    }

    #[test]
    fn a_block_that_closes_again_is_as_it_is() {
        let mut openings = Openings::default();
        let (one, other) = (at(0, 0, 0), at(1, 0, 0));
        openings.open(one, stone(), Moment(0));
        openings.open(other, dirt(), Moment(0));

        openings.close(one);
        openings.close(at(2, 0, 0));
        assert_eq!(cells(&openings, one), [dirt()]);
        openings.close(other);

        assert_eq!((openings.cells, openings.sections.len()), (0, 0));
    }

    /// What may have been told behind it in a packet nobody could read stays untold, whatever
    /// else comes.
    #[test]
    fn what_opened_around_something_unreadable_waits_until_its_chunk_goes() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let (before, after) = (at(0, 0, 0), at(1, 0, 0));
        openings.open(before, stone(), arrivals.now_of_a_block());
        arrivals.lose();
        openings.doubt();
        openings.open(after, dirt(), arrivals.now_of_a_block());
        pass(&mut arrivals, &[true; 100]);
        openings.open(before, dirt(), arrivals.now_of_a_block());
        openings.open(at(20, 0, 0), stone(), arrivals.now_of_a_block());
        pass(&mut arrivals, &[true; 100]);

        assert_eq!(openings.tell(&arrivals).blocks, [at(20, 0, 0)]);
        assert_eq!(cells(&openings, before), [stone(), dirt()]);
        openings.forget(ChunkPos::holding(at(20, 0, 0)));
        assert_eq!(openings.cells, 2);
        openings.forget(ChunkPos::holding(before));
        assert_eq!((openings.cells, openings.sections.len()), (0, 0));
    }

    /// What's behind a block may be made up in the chunk beside, too.
    #[test]
    fn what_is_in_doubt_lies_around_the_blocks_that_opened() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let chunks = |openings: &Openings, of: Option<(i32, i32)>| -> Vec<(i32, i32)> {
            let of = of.map(|(x, z)| ChunkPos::new(x, z).unwrap());
            let doubted = openings.doubted(of);
            doubted.iter().map(|at| (at.x(), at.z())).collect()
        };
        openings.open(at(40, 0, 40), stone(), arrivals.now_of_a_block());
        arrivals.lose();
        for block in [at(0, 5, 8), at(8, -70, 15), at(90, 0, 90)] {
            openings.open(block, stone(), arrivals.now_of_a_block());
        }

        assert_eq!(chunks(&openings, None), [(-1, 0), (0, 0), (0, 1), (5, 5)]);
        assert_eq!(chunks(&openings, Some((5, 5))), [(5, 5)]);
        assert_eq!(chunks(&openings, Some((2, 2))), []);

        let whole = |last| Openings {
            sections: BTreeMap::from([(SectionPos::holding(at(40, 0, 40)), Held::Whole(last))]),
            ..Openings::default()
        };
        assert_eq!(chunks(&whole(Moment(3)), None), []);
        let around = [(1, 2), (2, 1), (2, 2), (2, 3), (3, 2)];
        assert_eq!(chunks(&whole(Moment::NEVER), None), around);
    }

    /// A server may open something in every section the bot knows, and lose the rest of the word.
    /// What waits for nothing any more isn't looked at each tick, and a chunk that goes is a look
    /// at its own sections: 4,000 chunks took 0.7 s.
    #[test]
    fn what_piles_up_in_doubt_isnt_looked_at_again_and_again() {
        const CHUNKS: i32 = 50;
        const SECTIONS: usize = 50 * 20;
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        for (x, y) in (0..CHUNKS).flat_map(|x| (0..20).map(move |y| (x, y))) {
            openings.open(at(16 * x, 16 * y, 0), stone(), arrivals.now());
        }
        openings.doubt();
        // In each of them something else opens, which the server says all of.
        for (x, y) in (0..CHUNKS).flat_map(|x| (0..20).map(move |y| (x, y))) {
            openings.open(at(16 * x, 16 * y, 1), stone(), arrivals.now());
        }
        let mut told = 0;
        for _ in 0..100 {
            pass(&mut arrivals, &[true]);
            told += openings.tell(&arrivals).blocks.len();
        }
        assert_eq!(told, SECTIONS);
        for x in 0..CHUNKS {
            let chunk = ChunkPos::new(x, 0).unwrap();
            assert!(openings.doubted(Some(chunk)).contains(&chunk));
            openings.forget(chunk);
        }

        assert_eq!((openings.cells, openings.sections.len()), (0, 0));
        let looked_at = LOOKS.get();
        assert!(looked_at <= 12 * SECTIONS, "{looked_at}");
    }

    /// A server that opens everything costs so much and no more, and what there's no room for
    /// is missing, never told.
    #[test]
    fn a_flood_of_openings_leaves_sections_missing() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let now = arrivals.now();
        let mut missing = 0;
        for section in 0..6 {
            for index in 0..4096 {
                let place = SectionPos::holding(at(0, 16 * section, 0));
                let block = place.block(Cell::new(index).unwrap());
                missing += u32::from(openings.open(block, stone(), now));
            }
        }

        assert_eq!(openings.cells, MOST_CELLS);
        assert_eq!(missing, 2, "each section says once that it's missing");
        let last = at(0, 16 * 5, 0);
        assert_eq!(
            openings.of(SectionPos::holding(last)),
            Some(Before::Unknown)
        );
        openings.close(last);
        pass(&mut arrivals, &[true]);
        openings.open(last, stone(), arrivals.now());
        almost(&mut arrivals);
        let told = openings.tell(&arrivals);
        assert_eq!((told.blocks.len(), told.chunks.len()), (MOST_CELLS, 1));
        pass(&mut arrivals, &[true]);
        assert_eq!(openings.tell(&arrivals).chunks, [ChunkPos::holding(last)]);
        assert_eq!((openings.cells, openings.sections.len()), (0, 0));
    }

    /// A section that had some of its blocks kept gives their room back when it's given up.
    #[test]
    fn a_section_that_goes_missing_keeps_none_of_its_blocks() {
        let mut openings = Openings::default();
        let place = |section: i32, index: u16| {
            SectionPos::holding(at(0, 16 * section, 0)).block(Cell::new(index).unwrap())
        };
        openings.open(place(4, 0), stone(), Moment(0));
        for index in 0..MOST_CELLS - 1 {
            let (section, index) = (index / Cell::COUNT, index % Cell::COUNT);
            let (section, index) = (section.try_into().unwrap(), index.try_into().unwrap());
            openings.open(place(section, index), stone(), Moment(0));
        }
        assert_eq!(openings.cells, MOST_CELLS);

        assert!(openings.open(place(4, 1), stone(), Moment(0)));

        assert_eq!(openings.cells, MOST_CELLS - 1);
    }

    /// The bound takes the block, not the doubt about what's behind it.
    #[test]
    fn a_section_that_goes_missing_with_a_block_in_doubt_stays_missing() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let doubted = at(0, 16 * 4, 0);
        openings.open(doubted, stone(), arrivals.now());
        openings.doubt();
        for index in 0..MOST_CELLS - 1 {
            let place = SectionPos::holding(at(0, i32::try_from(index / 4096).unwrap() * 16, 0));
            let cell = Cell::new(u16::try_from(index % 4096).unwrap()).unwrap();
            openings.open(place.block(cell), stone(), arrivals.now());
        }

        assert!(openings.open(at(1, 16 * 4, 0), stone(), arrivals.now()));
        pass(&mut arrivals, &[true; 100]);

        assert_eq!(openings.tell(&arrivals).chunks, []);
        let section = SectionPos::holding(doubted);
        assert_eq!(openings.of(section), Some(Before::Unknown));
        openings.forget(section.chunk);
        assert_eq!(openings.of(section), None);
    }

    /// A section that's missing already, and then something about its blocks is lost: it stays
    /// so, whatever else opens there and is whole.
    #[test]
    fn a_missing_section_that_gets_into_doubt_stays_missing() {
        let (mut arrivals, mut openings) = (Arrivals::default(), Openings::default());
        let missing = at(0, 16 * 4, 0);
        for index in 0..MOST_CELLS {
            let place = SectionPos::holding(at(0, i32::try_from(index / 4096).unwrap() * 16, 0));
            let cell = Cell::new(u16::try_from(index % 4096).unwrap()).unwrap();
            openings.open(place.block(cell), stone(), arrivals.now());
        }
        assert!(openings.open(missing, stone(), arrivals.now()));

        openings.doubt();
        assert!(!openings.open(at(1, 16 * 4, 0), stone(), arrivals.now()));
        pass(&mut arrivals, &[true; 100]);

        assert_eq!(openings.tell(&arrivals).chunks, []);
        let section = SectionPos::holding(missing);
        assert_eq!(openings.of(section), Some(Before::Unknown));
    }

    #[test]
    fn somebody_who_came_is_new_until_the_server_has_said_all() {
        let (mut arrivals, mut newcomers) = (Arrivals::default(), Newcomers::default());
        newcomers.come(7, arrivals.now());
        pass(&mut arrivals, &[true]);
        newcomers.come(8, arrivals.now());
        almost(&mut arrivals);

        newcomers.settle(&arrivals);

        assert_eq!(
            [6, 7, 8].map(|id| newcomers.is_new(id)),
            [false, false, true]
        );
    }

    #[test]
    fn a_crowd_waits_as_a_whole() {
        let (mut arrivals, mut newcomers) = (Arrivals::default(), Newcomers::default());
        for id in 0..5_000 {
            newcomers.come(id, arrivals.now());
        }

        assert!(newcomers.since.len() <= MOST_NEWCOMERS);
        assert!(newcomers.is_new(0) && newcomers.is_new(9_999));
        pass(&mut arrivals, &[true; 6]);
        newcomers.settle(&arrivals);
        assert!(!newcomers.is_new(0) && !newcomers.is_new(4_999));
    }
}
