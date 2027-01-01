//! One bit for each cell of a section.

use super::super::area::Cell;

/// Some of a section's cells, in [`Cell`]'s order: a word holds four rows along x, four words a
/// layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct Bits(Box<[u64; Self::WORDS]>);

impl Bits {
    pub(in super::super) const WORDS: usize = Cell::COUNT / 64;
    /// How many rows along x a section has.
    pub(super) const ROWS: usize = Cell::COUNT / 16;

    pub(in super::super) fn none() -> Self {
        Self(Box::new([0; Self::WORDS]))
    }

    /// The cells whose words `word` says.
    pub(in super::super) fn from_words(word: impl FnMut(usize) -> u64) -> Self {
        Self(Box::new(core::array::from_fn(word)))
    }

    pub(in super::super) fn word(&self, index: usize) -> u64 {
        self.0.get(index).copied().unwrap_or(0)
    }

    /// The 16 cells of a row, its height's four bits before z's.
    pub(super) fn row(&self, row: usize) -> u16 {
        let word = self.word(row / 4) >> (16 * (row % 4));
        u16::try_from(word & 0xFFFF).unwrap_or(0)
    }

    pub(super) fn add_row(&mut self, row: usize, cells: u16) {
        if let Some(word) = self.0.get_mut(row / 4) {
            *word |= u64::from(cells) << (16 * (row % 4));
        }
    }

    pub(in super::super) fn has(&self, cell: Cell) -> bool {
        let (word, bit) = place(cell);
        self.word(word) & bit != 0
    }

    pub(in super::super) fn set(&mut self, cell: Cell, on: bool) {
        let (word, bit) = place(cell);
        if let Some(word) = self.0.get_mut(word) {
            *word = if on { *word | bit } else { *word & !bit };
        }
    }

    pub(in super::super) fn count(&self) -> usize {
        let ones = self.0.iter().map(|word| word.count_ones());
        usize::try_from(ones.sum::<u32>()).unwrap_or(Cell::COUNT)
    }

    /// The cells, in order.
    pub(in super::super) fn cells(&self) -> impl Iterator<Item = Cell> {
        self.0.iter().zip(0_u16..).flat_map(|(word, index)| {
            let mut left = *word;
            core::iter::from_fn(move || {
                let bit = u16::try_from(left.trailing_zeros()).ok()?;
                left &= left.checked_sub(1)?;
                Cell::new(index * 64 + bit)
            })
        })
    }
}

const fn place(cell: Cell) -> (usize, u64) {
    let index = cell.get() as usize;
    (index / 64, 1 << (index % 64))
}

/// Some of a section's cells, with no memory of their own where it's none or all of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in super::super) enum Mask {
    #[default]
    None,
    All,
    Some(Bits),
}

impl Mask {
    pub(in super::super) fn of(bits: Bits) -> Self {
        if bits.0.iter().all(|word| *word == 0) {
            Self::None
        } else if bits.0.iter().all(|word| *word == u64::MAX) {
            Self::All
        } else {
            Self::Some(bits)
        }
    }

    pub(in super::super) fn from_words(word: impl FnMut(usize) -> u64) -> Self {
        Self::of(Bits::from_words(word))
    }

    pub(in super::super) fn word(&self, index: usize) -> u64 {
        match self {
            Self::None => 0,
            Self::All => u64::MAX,
            Self::Some(bits) => bits.word(index),
        }
    }

    pub(super) fn bits(&self) -> Bits {
        Bits::from_words(|index| self.word(index))
    }

    pub(in super::super) fn has(&self, cell: Cell) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Some(bits) => bits.has(cell),
        }
    }

    /// These cells and those of `other`.
    pub(super) fn and(self, other: &Self) -> Self {
        match (self, other) {
            (Self::None, other) => other.clone(),
            (own, Self::None) => own,
            (Self::All, _) | (_, Self::All) => Self::All,
            (own, other) => Self::from_words(|index| own.word(index) | other.word(index)),
        }
    }

    pub(in super::super) const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    pub(in super::super) fn add(&mut self, cell: Cell) {
        match self {
            Self::None => {
                let mut bits = Bits::none();
                bits.set(cell, true);
                *self = Self::Some(bits);
            }
            Self::All => {}
            Self::Some(bits) => bits.set(cell, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(index: u16) -> Cell {
        Cell::new(index).unwrap()
    }

    #[test]
    fn cells_and_rows_are_the_same_bits() {
        let mut bits = Bits::none();
        for index in [0, 17, 63, 64, 4095] {
            bits.set(cell(index), true);
        }
        bits.set(cell(64), false);

        let cells: Vec<_> = bits.cells().map(Cell::get).collect();
        assert_eq!(cells, [0, 17, 63, 4095]);
        assert_eq!(bits.count(), 4);
        assert!(bits.has(cell(63)) && !bits.has(cell(64)));
        let rows = [0, 1, 2, 3, 4, 255].map(|row| bits.row(row));
        assert_eq!(rows, [1, 2, 0, 0x8000, 0, 0x8000]);

        let mut again = Bits::none();
        for row in 0..Bits::ROWS {
            again.add_row(row, bits.row(row));
        }
        assert_eq!(again, bits);
    }

    #[test]
    fn none_and_all_take_no_memory() {
        assert!(matches!(Mask::from_words(|_| 0), Mask::None));
        assert!(matches!(Mask::from_words(|_| u64::MAX), Mask::All));
        let one = Mask::from_words(|index| u64::from(index == 1));
        assert!(one.has(cell(64)) && !one.has(cell(0)) && !one.is_none());
        assert!(Mask::All.has(cell(5)) && !Mask::None.has(cell(5)));
    }
}
