//! What has open sky straight above it: each column from the world's top down, as far as one can
//! see through or past what stands in it. Straight down only: a cave whose mouth is on the
//! surface stays what it is, a cave.

use super::super::area::{Cell, SectionPos};
use super::bits::{Bits, Mask};
use crate::script::BlockPosition;

/// The words of a section's layer.
const WIDE: usize = 4;
const LAYERS: usize = Bits::WORDS / WIDE;
/// The columns of a chunk.
const COLUMNS: usize = 256;

/// So many changed blocks above a chunk are kept one by one: four layers, for a roof with what's
/// on it. Past that its sections are looked at anew.
const MOST_UNSEEN: usize = 1024;

/// Some of a chunk's columns, in the order a layer's cells have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Columns([u64; WIDE]);

impl Columns {
    pub(super) const NONE: Self = Self([0; WIDE]);
    pub(super) const ALL: Self = Self([u64::MAX; WIDE]);

    pub(super) fn is_none(self) -> bool {
        self == Self::NONE
    }
}

/// How the sky's light falls through a section.
#[derive(Debug, PartialEq, Eq, Default)]
pub(super) struct Light {
    /// The columns it comes in through, and those it leaves through.
    pub(super) from: Columns,
    pub(super) to: Columns,
    /// The cells it passes.
    pub(super) cells: Mask,
}

impl Light {
    /// It comes in `from` above, into a section with these `open` cells, and ends in the ones
    /// that are `roofs`.
    pub(super) fn falling(from: Columns, open: &Mask, roofs: &Mask) -> Self {
        let mut to = from;
        let mut cells = [0; Bits::WORDS];
        for layer in (0..LAYERS).rev() {
            for (row, light) in to.0.iter_mut().enumerate() {
                let index = layer * WIDE + row;
                *light &= open.word(index);
                if let Some(word) = cells.get_mut(index) {
                    *word = *light;
                }
                *light &= !roofs.word(index);
            }
        }
        let cells = Mask::from_words(|index| cells.get(index).copied().unwrap_or(0));
        Self { from, to, cells }
    }
}

/// What closes a chunk's columns above the picture, in a world that's higher than one.
pub(super) struct High {
    /// Its sections were looked at from the world's top down to this one.
    down_to: i32,
    /// The height of each column's highest block in those that isn't clear;
    /// [`OPEN`](Self::OPEN) for none.
    floors: [i32; COLUMNS],
    /// The blocks in them that changed since.
    unseen: Vec<BlockPosition>,
}

impl High {
    const OPEN: i32 = i32::MIN;

    /// Nothing is looked at yet, in a world up to the section `top`.
    pub(super) const fn new(top: i32) -> Self {
        Self {
            down_to: top,
            floors: [Self::OPEN; COLUMNS],
            unseen: Vec::new(),
        }
    }

    /// The picture ends at the section `bottom` now: what's below is its own to say.
    pub(super) fn end_at(&mut self, bottom: i32) {
        self.down_to = self.down_to.max(bottom);
        for floor in &mut self.floors {
            if *floor < bottom * 16 {
                *floor = Self::OPEN;
            }
        }
        let down_to = self.down_to;
        self.unseen
            .retain(|at| SectionPos::holding(*at).y >= down_to);
    }

    /// Whether nothing is left to look at down to `bottom`.
    pub(super) fn is_known(&self, bottom: i32) -> bool {
        self.unseen.is_empty() && self.next(bottom).is_none()
    }

    /// The section to look at next on the way down to `bottom`; `None` once that's done, or
    /// where no light comes that far.
    pub(super) fn next(&self, bottom: i32) -> Option<i32> {
        (self.down_to > bottom && !self.light().is_none()).then_some(self.down_to - 1)
    }

    /// The section [`next`](Self::next) asked for has these `clear` cells.
    pub(super) fn take(&mut self, clear: &Mask) {
        self.down_to -= 1;
        for (column, floor) in self.floors.iter_mut().enumerate() {
            if *floor == Self::OPEN {
                let (word, bit) = (column / 64, column % 64);
                let is_clear = |layer: &usize| clear.word(layer * WIDE + word) >> bit & 1 == 1;
                let closed = (0..LAYERS).rev().find(|layer| !is_clear(layer));
                if let Some(layer) = closed.and_then(|layer| i32::try_from(layer).ok()) {
                    *floor = self.down_to * 16 + layer;
                }
            }
        }
    }

    /// The block `at` changes. Returns whether all of it must be looked at anew: so many are
    /// kept and no more.
    pub(super) fn mark(&mut self, at: BlockPosition) -> bool {
        // What's below wasn't looked at yet.
        if SectionPos::holding(at).y >= self.down_to {
            self.unseen.push(at);
        }
        self.unseen.len() > MOST_UNSEEN
    }

    /// Looks at one of the blocks that changed, as they all are now, and returns how many it
    /// looked at; `None` if there's none left.
    pub(super) fn look(
        &mut self,
        mut is_clear: impl FnMut(BlockPosition) -> bool,
    ) -> Option<usize> {
        let at = self.unseen.pop()?;
        let column = usize::from(Cell::holding(at).get()) % COLUMNS;
        let mut looks = 1;
        let Some(floor) = self.floors.get_mut(column) else {
            return Some(looks);
        };
        if !is_clear(at) {
            *floor = at.y.max(*floor);
        } else if *floor == at.y {
            let mut below = (self.down_to * 16..at.y).rev();
            let next = below.find(|y| {
                looks += 1;
                !is_clear(BlockPosition { y: *y, ..at })
            });
            *floor = next.unwrap_or(Self::OPEN);
        }
        Some(looks)
    }

    /// The columns open to the sky as far down as was looked.
    pub(super) fn light(&self) -> Columns {
        let mut columns = Columns::NONE;
        for (word, floors) in columns.0.iter_mut().zip(self.floors.chunks(64)) {
            let open = floors.iter().rev().map(|floor| *floor == Self::OPEN);
            *word = open.fold(0, |word, open| word << 1 | u64::from(open));
        }
        columns
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::*;

    use super::super::super::section::{Block, Blocks};
    use super::*;

    fn cell(x: u16, y: u16, z: u16) -> Cell {
        Cell::new(y << 8 | z << 4 | x).unwrap()
    }

    fn has(columns: Columns, x: u16, z: u16) -> bool {
        let column = usize::from(z << 4 | x);
        columns.0[column / 64] >> (column % 64) & 1 == 1
    }

    /// The open cells of a section of which these are closed.
    fn but(closed: impl Fn(BlockPosition) -> bool, y: i32) -> Mask {
        let mut blocks = Blocks::new();
        let at = |cell: Cell| BlockPosition {
            x: i32::from(cell.get() & 15),
            y: y * 16 + i32::from(cell.get() >> 8),
            z: i32::from(cell.get() >> 4 & 15),
        };
        for cell in Cell::all().filter(|cell| !closed(at(*cell))) {
            blocks.set(cell, Block::Air);
        }
        blocks.open(|block| block == Block::Air)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// A cell has light exactly if its column had some above, no cell from there down to it is
        /// closed, and none above it is a roof.
        #[test]
        fn light_falls_straight_down_to_the_first_closed_cell(
            words in prop::collection::vec(any::<u64>(), Bits::WORDS),
            full in prop::collection::vec(any::<bool>(), 16),
            roofs in prop::collection::vec(any::<u64>(), Bits::WORDS),
            from in any::<[u64; WIDE]>(),
        ) {
            // Layers of air among the others, or hardly anything would come through.
            let open = Mask::from_words(|index| if full[index / 4] { u64::MAX } else { words[index] });
            let roofs = Mask::from_words(|index| if full[index / 4] { 0 } else { roofs[index] });
            let from = Columns(from);

            let light = Light::falling(from, &open, &roofs);

            for (x, z) in (0..256).map(|column| (column % 16, column / 16)) {
                let mut falls = has(from, x, z);
                for y in (0..16).rev() {
                    falls &= open.has(cell(x, y, z));
                    prop_assert_eq!(light.cells.has(cell(x, y, z)), falls);
                    falls &= !roofs.has(cell(x, y, z));
                }
                prop_assert_eq!(has(light.to, x, z), falls);
            }
        }

        /// However the blocks above a picture change, wherever it ends, and however far down was
        /// looked by then: a column is open exactly if none of its blocks there is closed.
        #[test]
        fn a_column_is_open_if_nothing_above_the_picture_closes_it(
            begins in prop::collection::btree_map((0..3_i32, 32..96_i32), any::<bool>(), 0..8),
            events in prop::collection::vec(
                (0..5_u8, 0..3_i32, 32..96_i32, prop::bool::weighted(0.4)),
                0..60,
            ),
        ) {
            let mut closed: BTreeMap<(i32, i32), bool> = begins;
            let is_closed = |closed: &BTreeMap<(i32, i32), bool>, at: BlockPosition| {
                at.z == 0 && closed.get(&(at.x, at.y)) == Some(&true)
            };
            // The world's highest section is the fifth.
            let (mut bottom, mut high) = (4, High::new(6));
            for (what, x, y, closes) in events {
                match what {
                    0 => {
                        bottom = y / 16;
                        high.end_at(bottom);
                    }
                    1 => {
                        while high.look(|at| !is_closed(&closed, at)).is_some() {}
                        if let Some(next) = high.next(bottom) {
                            high.take(&but(|at| is_closed(&closed, at), next));
                        }
                    }
                    _ => {
                        closed.insert((x, y), closes);
                        let is_too_much = high.mark(BlockPosition { x, y, z: 0 });
                        prop_assert!(!is_too_much);
                    }
                }
            }

            while !high.is_known(bottom) {
                if high.look(|at| !is_closed(&closed, at)).is_none() {
                    let next = high.next(bottom).unwrap();
                    high.take(&but(|at| is_closed(&closed, at), next));
                }
            }
            for x in 0..4_u16 {
                let shut = closed.iter().any(|((column, y), shut)| {
                    *column == i32::from(x) && *y >= bottom * 16 && *shut
                });
                prop_assert_eq!(has(high.light(), x, 0), !shut, "{}", x);
            }
        }
    }

    /// So many changes are kept and no more.
    #[test]
    fn a_sky_that_changes_everywhere_is_looked_at_anew() {
        let mut high = High::new(6);
        high.take(&Mask::All);
        let at = |y| BlockPosition { x: 0, y, z: 0 };
        // Below what was looked at it will be looked at anyway.
        assert!((0..2 * MOST_UNSEEN).all(|_| !high.mark(at(79))));
        assert!((0..MOST_UNSEEN).all(|_| !high.mark(at(80))));
        assert!(high.mark(at(80)));
    }

    /// Where no light comes any more, nothing below needs a look.
    #[test]
    fn a_closed_sky_ends_the_look() {
        let mut high = High::new(6);
        assert_eq!(high.next(2), Some(5));
        high.take(&Mask::None);
        assert_eq!((high.next(2), high.light()), (None, Columns::NONE));
        // One block opens, and only then the look goes on.
        high.mark(BlockPosition { x: 3, y: 95, z: 0 });
        assert_eq!(high.look(|at| at.y == 95), Some(2));
        assert_eq!((high.next(2), high.light()), (None, Columns::NONE));
    }
}
