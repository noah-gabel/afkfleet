//! A section's see-through cells, joined into parts: two cells are in one part if a way through
//! the section leads from one to the other. As for a game's own cave culling, this is done once
//! for a section and kept, so that the way through a world is a walk over few parts and not over
//! its cells.

use super::bits::{Bits, Mask};
use crate::live_view::area::Cell;

/// A side of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    West,
    East,
    North,
    South,
    Down,
    Up,
}

impl Side {
    pub(super) const ALL: [Self; 6] = [
        Self::West,
        Self::East,
        Self::North,
        Self::South,
        Self::Down,
        Self::Up,
    ];

    pub(super) const fn opposite(self) -> Self {
        match self {
            Self::West => Self::East,
            Self::East => Self::West,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::Down => Self::Up,
            Self::Up => Self::Down,
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// See-through cells in one row, side by side along x.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    from: u8,
    to: u8,
    part: u16,
}

impl Run {
    /// Its cells as a row's bits.
    const fn bits(self) -> u16 {
        (u16::MAX >> (15 - self.to)) & (u16::MAX << self.from)
    }
}

/// Which of a section's parts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct PartSet(Vec<u64>);

impl PartSet {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn has(&self, part: u16) -> bool {
        let word = self.0.get(usize::from(part / 64));
        word.is_some_and(|word| word >> (part % 64) & 1 == 1)
    }

    /// Adds a part; whether it's new.
    pub(super) fn add(&mut self, part: u16) -> bool {
        let index = usize::from(part / 64);
        if self.0.len() <= index {
            self.0.resize(index + 1, 0);
        }
        let bit = 1 << (part % 64);
        self.0.get_mut(index).is_some_and(|word| {
            let new = *word & bit == 0;
            *word |= bit;
            new
        })
    }
}

/// A section's parts.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Parts {
    /// Row by row, and along x.
    runs: Vec<Run>,
    /// Where each row's runs begin, and where the last one's end.
    rows: Box<[u16; Bits::ROWS + 1]>,
    /// For each part which of the section's sides it touches.
    touches: Vec<u8>,
}

/// Each run's number of another one in its part; the first one's is its own.
struct Joined(Vec<u16>);

impl Joined {
    fn first(&mut self, mut run: u16) -> u16 {
        loop {
            let next = self.0.get(usize::from(run)).copied().unwrap_or(run);
            if next == run {
                return run;
            }
            let after = self.0.get(usize::from(next)).copied().unwrap_or(next);
            if let Some(own) = self.0.get_mut(usize::from(run)) {
                *own = after;
            }
            run = after;
        }
    }

    fn join(&mut self, one: u16, other: u16) {
        let (one, other) = (self.first(one), self.first(other));
        if let Some(own) = self.0.get_mut(usize::from(one.max(other))) {
            *own = one.min(other);
        }
    }
}

/// Calls `met` with the places of two runs that share a cell along x, in two rows side by side.
fn meet(one: &[Run], other: &[Run], mut met: impl FnMut(u16, u16)) {
    let (mut first, mut second) = (one.iter().zip(0..), other.iter().zip(0..));
    let (mut a, mut b) = (first.next(), second.next());
    while let (Some((run, at)), Some((beside, place))) = (a, b) {
        if run.from <= beside.to && beside.from <= run.to {
            met(at, place);
        }
        if run.to <= beside.to {
            a = first.next();
        } else {
            b = second.next();
        }
    }
}

/// A small number as one of 16 bits: a section has at most 2,048 runs.
fn short(number: usize) -> u16 {
    u16::try_from(number).unwrap_or(u16::MAX)
}

impl Parts {
    /// The parts of a section with these see-through cells.
    pub(super) fn of(open: &Mask) -> Self {
        let bits = match open {
            Mask::None => Bits::none(),
            Mask::All => Bits::from_words(|_| u64::MAX),
            Mask::Some(bits) => bits.clone(),
        };
        let mut runs = Vec::new();
        let mut rows = Box::new([0; Bits::ROWS + 1]);
        for (row, begins) in rows.iter_mut().enumerate() {
            *begins = short(runs.len());
            let mut left = if row < Bits::ROWS { bits.row(row) } else { 0 };
            while left != 0 {
                let from = left.trailing_zeros();
                let to = from + (left >> from).trailing_ones() - 1;
                let [from, to] = [from, to].map(|x| u8::try_from(x).unwrap_or(15));
                let run = Run { from, to, part: 0 };
                left &= !run.bits();
                runs.push(run);
            }
        }
        let mut parts = Self {
            runs,
            rows,
            touches: Vec::new(),
        };
        let joined = parts.joined();
        parts.number(joined);
        parts
    }

    fn joined(&self) -> Joined {
        let mut joined = Joined((0..short(self.runs.len())).collect());
        for row in 0..Bits::ROWS {
            let begins = self.begins(row);
            let mut join = |beside: usize| {
                let other = self.begins(beside);
                meet(self.row(row), self.row(beside), |one, two| {
                    joined.join(begins + one, other + two);
                });
            };
            if row % 16 > 0 {
                join(row - 1);
            }
            if row >= 16 {
                join(row - 16);
            }
        }
        joined
    }

    /// Numbers the parts in their first runs' order.
    fn number(&mut self, mut joined: Joined) {
        let mut numbers: Vec<u16> = Vec::with_capacity(self.runs.len());
        for run in 0..short(self.runs.len()) {
            let first = joined.first(run);
            let known = numbers.get(usize::from(first)).copied();
            numbers.push(known.unwrap_or_else(|| {
                self.touches.push(0);
                short(self.touches.len() - 1)
            }));
        }
        for (run, number) in self.runs.iter_mut().zip(numbers) {
            run.part = number;
        }
        for row in 0..Bits::ROWS {
            let (y, z) = (row / 16, row % 16);
            let sides = [
                (Side::North, z == 0),
                (Side::South, z == 15),
                (Side::Down, y == 0),
                (Side::Up, y == 15),
            ];
            let of_row: u8 = sides
                .iter()
                .filter(|(_, at)| *at)
                .map(|(side, _)| side.bit())
                .sum();
            for index in self.begins(row)..self.begins(row + 1) {
                let Some(run) = self.runs.get(usize::from(index)) else {
                    continue;
                };
                let west = if run.from == 0 { Side::West.bit() } else { 0 };
                let east = if run.to == 15 { Side::East.bit() } else { 0 };
                if let Some(touches) = self.touches.get_mut(usize::from(run.part)) {
                    *touches |= of_row | west | east;
                }
            }
        }
    }

    /// How many rows of cells side by side it's made of: what joining them costs grows with it.
    pub(super) const fn runs(&self) -> usize {
        self.runs.len()
    }

    fn begins(&self, row: usize) -> u16 {
        self.rows.get(row).copied().unwrap_or(0)
    }

    fn row(&self, row: usize) -> &[Run] {
        let (from, to) = (self.begins(row), self.begins(row + 1));
        self.runs
            .get(usize::from(from)..usize::from(to))
            .unwrap_or(&[])
    }

    /// The part that holds `cell`.
    pub(super) fn at(&self, cell: Cell) -> Option<u16> {
        let index = cell.get();
        let [x, _] = (index % 16).to_le_bytes();
        let row = self.row(usize::from(index / 16));
        let run = row.iter().find(|run| run.from <= x && x <= run.to);
        run.map(|run| run.part)
    }

    /// Whether `part` has a cell at this side.
    pub(super) fn touches(&self, part: u16, side: Side) -> bool {
        let touches = self.touches.get(usize::from(part)).copied().unwrap_or(0);
        touches & side.bit() != 0
    }

    /// The parts at this side.
    pub(super) fn touching(&self, side: Side) -> impl Iterator<Item = u16> {
        let parts = self.touches.iter().zip(0..);
        parts
            .filter(move |(touches, _)| **touches & side.bit() != 0)
            .map(|(_, part)| part)
    }

    /// Every see-through cell.
    pub(super) fn open(&self) -> Bits {
        self.cells(|_| true)
    }

    /// The same, without memory where it's none or all.
    pub(super) fn mask(&self) -> Mask {
        match self.runs.len() {
            0 => Mask::None,
            _ => Mask::of(self.open()),
        }
    }

    /// The cells of `those`.
    pub(super) fn cells_of(&self, those: &PartSet) -> Mask {
        if those.is_empty() {
            return Mask::None;
        }
        Mask::of(self.cells(|part| those.has(part)))
    }

    fn cells(&self, wanted: impl Fn(u16) -> bool) -> Bits {
        let mut bits = Bits::none();
        for row in 0..Bits::ROWS {
            let runs = self.row(row).iter().filter(|run| wanted(run.part));
            bits.add_row(row, runs.fold(0, |cells, run| cells | run.bits()));
        }
        bits
    }

    /// Which parts of this section and of the `other` one at this side of it share an open way,
    /// each pair once, in order.
    pub(super) fn links(&self, side: Side, other: &Self) -> Vec<(u16, u16)> {
        let mut links = Vec::new();
        let mut rows = |own: usize, beside: usize| {
            let (own, beside) = (self.row(own), other.row(beside));
            meet(own, beside, |one, two| {
                if let (Some(one), Some(two)) =
                    (own.get(usize::from(one)), beside.get(usize::from(two)))
                {
                    links.push((one.part, two.part));
                }
            });
        };
        match side {
            Side::Down => (0..16).for_each(|z| rows(z, 240 + z)),
            Side::Up => (0..16).for_each(|z| rows(240 + z, z)),
            Side::North => (0..16).for_each(|y| rows(y * 16, y * 16 + 15)),
            Side::South => (0..16).for_each(|y| rows(y * 16 + 15, y * 16)),
            Side::West | Side::East => {
                for row in 0..Bits::ROWS {
                    let (own, beside) = (self.row(row), other.row(row));
                    let ends = if side == Side::West {
                        (own.first(), beside.last())
                    } else {
                        (own.last(), beside.first())
                    };
                    let (Some(one), Some(two)) = ends else {
                        continue;
                    };
                    let (west, east) = if side == Side::West {
                        (two, one)
                    } else {
                        (one, two)
                    };
                    if west.to == 15 && east.from == 0 {
                        links.push((one.part, two.part));
                    }
                }
            }
        }
        links.sort_unstable();
        links.dedup();
        links
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;

    use super::*;

    /// Some of a section's cells, so many of ten open, in rows or all over.
    fn mask() -> impl Strategy<Value = Mask> {
        let words = |strategy| prop::collection::vec(strategy, Bits::WORDS);
        let few = (any::<u64>(), any::<u64>()).prop_map(|(a, b)| a & b);
        let rows =
            prop::sample::select(vec![0, u64::MAX, 0xffff, 0xffff_0000_0000_0000, 1, 1 << 63]);
        prop_oneof![
            words(few.boxed()),
            words(any::<u64>().boxed()),
            words(rows.boxed()),
            Just(vec![0; Bits::WORDS]),
            Just(vec![u64::MAX; Bits::WORDS]),
        ]
        .prop_map(|words| Mask::from_words(|index| words[index]))
    }

    fn at([x, y, z]: [u16; 3]) -> Cell {
        Cell::new(y << 8 | z << 4 | x).unwrap()
    }

    fn place(cell: Cell) -> [u16; 3] {
        [cell.get() & 15, cell.get() >> 8, cell.get() >> 4 & 15]
    }

    /// The cell beside one at a side; of the section beside this one where it ends.
    fn beside(cell: Cell, side: Side) -> (Cell, bool) {
        let axis = [0, 0, 2, 2, 1, 1][side as usize];
        let up = [Side::East, Side::South, Side::Up].contains(&side);
        let mut at_place = place(cell);
        let ends = at_place[axis] == if up { 15 } else { 0 };
        at_place[axis] = if up {
            at_place[axis] + 1
        } else {
            at_place[axis] + 15
        } % 16;
        (at(at_place), ends)
    }

    /// The cells a way through the section leads to from `cell`.
    fn flood(open: &Mask, cell: Cell) -> BTreeSet<u16> {
        let (mut reached, mut next) = (BTreeSet::new(), vec![cell]);
        while let Some(cell) = next.pop() {
            if open.has(cell) && reached.insert(cell.get()) {
                let sides = Side::ALL.map(|side| beside(cell, side));
                next.extend(sides.iter().filter(|(_, ends)| !ends).map(|(cell, _)| cell));
            }
        }
        reached
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// Two cells are in one part exactly if a way through the section leads from one to the
        /// other, and a part touches the sides its cells are at.
        #[test]
        fn a_part_is_what_a_way_connects(open in mask()) {
            let parts = Parts::of(&open);

            let mut left: BTreeSet<u16> = Cell::all()
                .filter(|cell| open.has(*cell))
                .map(Cell::get)
                .collect();
            prop_assert!(Cell::all().all(|cell| parts.at(cell).is_some() == open.has(cell)));
            prop_assert!(Mask::of(parts.open()) == open);
            let mut count = 0;
            while let Some(first) = left.first().and_then(|first| Cell::new(*first)) {
                let reached = flood(&open, first);
                let part = parts.at(first).unwrap();
                prop_assert_eq!(part, count, "they're numbered from their first cell on");
                let mut only = PartSet::default();
                prop_assert!(only.add(part) && !only.add(part));
                let cells = parts.cells_of(&only);
                prop_assert!(Cell::all().all(|cell| cells.has(cell) == reached.contains(&cell.get())));
                for side in Side::ALL {
                    let mut own = reached.iter().map(|cell| Cell::new(*cell).unwrap());
                    let touches = own.any(|cell| beside(cell, side).1);
                    prop_assert_eq!(parts.touches(part, side), touches);
                    prop_assert_eq!(parts.touching(side).any(|other| other == part), touches);
                }
                left.retain(|cell| !reached.contains(cell));
                count += 1;
            }
            prop_assert!(parts.cells_of(&PartSet::default()).is_none());
        }

        /// The ways between two sections side by side are those their open cells make.
        #[test]
        fn links_are_the_open_cells_that_meet(open in mask(), other in mask()) {
            let (own, beyond) = (Parts::of(&open), Parts::of(&other));

            for side in Side::ALL {
                let mut links: BTreeSet<(u16, u16)> = BTreeSet::new();
                for cell in Cell::all() {
                    let (next, ends) = beside(cell, side);
                    if ends && let Some(link) = own.at(cell).zip(beyond.at(next)) {
                        links.insert(link);
                    }
                }
                let links = Vec::from_iter(links);
                prop_assert_eq!(&own.links(side, &beyond), &links, "{:?}", side);
                let mut back: Vec<_> = links.iter().map(|(one, two)| (*two, *one)).collect();
                back.sort_unstable();
                prop_assert_eq!(beyond.links(side.opposite(), &own), back, "{:?}", side);
            }
        }
    }
}
