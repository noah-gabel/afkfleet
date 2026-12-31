//! Which blocks of a chunk changed and wait to be told. It's bounded whatever a server does: a
//! section keeps one bit a block, and from [`WHOLE_SECTION`] of them on none at all.

use std::collections::BTreeMap;

use super::area::Cell;
use super::caps::WHOLE_SECTION;

/// What of a chunk waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Waiting {
    /// The whole chunk.
    Chunk,
    /// These sections, by their height; none where nothing waits.
    Sections(BTreeMap<i32, Cells>),
}

/// What of a section waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Cells {
    /// The whole section.
    All,
    /// These cells: one bit each.
    Some {
        bits: Box<[u64; Cell::COUNT / 64]>,
        count: usize,
    },
}

impl Waiting {
    pub(super) const NOTHING: Self = Self::Sections(BTreeMap::new());

    /// Whether single sections wait.
    pub(super) fn has_sections(&self) -> bool {
        matches!(self, Self::Sections(sections) if !sections.is_empty())
    }

    /// Notes the block in `cell` of the section at `y`.
    pub(super) fn mark(&mut self, y: i32, cell: Cell) {
        if let Self::Sections(sections) = self {
            sections.entry(y).or_insert_with(Cells::none).mark(cell);
        }
    }

    /// Notes everything `other` notes.
    pub(super) fn merge(&mut self, other: Self) {
        match (&mut *self, other) {
            (Self::Chunk, _) => {}
            (Self::Sections(_), Self::Chunk) => *self = Self::Chunk,
            (Self::Sections(own), Self::Sections(others)) => {
                for (y, cells) in others {
                    own.entry(y).or_insert_with(Cells::none).merge(&cells);
                }
            }
        }
    }
}

impl Cells {
    fn none() -> Self {
        Self::Some {
            bits: Box::new([0; Cell::COUNT / 64]),
            count: 0,
        }
    }

    fn mark(&mut self, cell: Cell) {
        let Self::Some { bits, count } = self else {
            return;
        };
        let (word, bit) = (usize::from(cell.get() / 64), 1_u64 << (cell.get() % 64));
        if let Some(word) = bits.get_mut(word)
            && *word & bit == 0
        {
            *word |= bit;
            *count += 1;
        }
        if *count >= WHOLE_SECTION {
            *self = Self::All;
        }
    }

    fn merge(&mut self, other: &Self) {
        match other.cells() {
            None => *self = Self::All,
            Some(cells) => cells.for_each(|cell| self.mark(cell)),
        }
    }

    /// The cells that wait, in order; `None` for the whole section.
    pub(super) fn cells(&self) -> Option<impl Iterator<Item = Cell>> {
        match self {
            Self::All => None,
            Self::Some { bits, .. } => Some(Cell::all().filter(|cell| {
                bits.get(usize::from(cell.get() / 64))
                    .is_some_and(|word| word >> (cell.get() % 64) & 1 == 1)
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(index: usize) -> Cell {
        Cell::new(u16::try_from(index).unwrap()).unwrap()
    }

    fn marked(cells: impl IntoIterator<Item = usize>) -> Waiting {
        let mut waiting = Waiting::NOTHING;
        for index in cells {
            waiting.mark(3, cell(index));
        }
        waiting
    }

    fn cells(waiting: &Waiting) -> Option<Vec<Cell>> {
        match waiting {
            Waiting::Chunk => None,
            Waiting::Sections(sections) => sections.get(&3)?.cells().map(Iterator::collect),
        }
    }

    #[test]
    fn a_block_waits_once_however_often_it_changes() {
        let waiting = marked([4095, 0, 64, 0, 0]);

        assert!(waiting.has_sections() && !Waiting::NOTHING.has_sections());
        assert_eq!(cells(&waiting), Some(vec![cell(0), cell(64), cell(4095)]));
    }

    /// From there on the section keeps no cell: a server that changes on costs nothing more.
    #[test]
    fn a_section_with_many_changes_waits_whole() {
        let almost = marked(0..WHOLE_SECTION - 1);
        let mut whole = marked(0..WHOLE_SECTION);

        assert_eq!(
            cells(&almost).map(|cells| cells.len()),
            Some(WHOLE_SECTION - 1)
        );
        assert_eq!(cells(&whole), None);
        whole.mark(3, cell(4000));
        assert_eq!(whole, Waiting::Sections(BTreeMap::from([(3, Cells::All)])));
    }

    #[test]
    fn merging_loses_nothing() {
        let mut waiting = marked([1]);
        waiting.merge(marked([2]));
        assert_eq!(cells(&waiting), Some(vec![cell(1), cell(2)]));

        let mut all = marked([1]);
        all.merge(marked(0..WHOLE_SECTION));
        assert_eq!(all, Waiting::Sections(BTreeMap::from([(3, Cells::All)])));
        all.merge(marked([1]));
        assert_eq!(all, Waiting::Sections(BTreeMap::from([(3, Cells::All)])));

        waiting.merge(Waiting::Chunk);
        waiting.merge(marked([5]));
        waiting.mark(3, cell(6));
        assert_eq!(waiting, Waiting::Chunk);
    }
}
