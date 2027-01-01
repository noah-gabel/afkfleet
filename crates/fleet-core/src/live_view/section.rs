//! A section's blocks: as a reader of the world fills them in, and as they travel.

use std::collections::HashMap;

use super::area::Cell;
use super::bytes::{Reader, Writer};
use super::caps::{MAX_INFLATED, MAX_SECTIONS};
use super::name::Code;
use super::{FormError, Part};

/// Minecraft's own number of a block state, in the version the bot plays. It never travels: it
/// only lets an [`Encoder`](super::Encoder) tell which states it has named already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateId(pub u16);

/// What a reader of the world finds at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Block {
    /// The reader can't say what's here.
    #[default]
    Missing,
    /// Air of any kind.
    Air,
    /// A block in this state.
    State(StateId),
}

/// Room for a section's blocks, for a [`Scene`](super::Scene) to fill in. Each is missing until
/// it's set.
pub struct Blocks(Box<[Block; Cell::COUNT]>);

impl core::fmt::Debug for Blocks {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Blocks").finish_non_exhaustive()
    }
}

impl Blocks {
    pub(super) fn new() -> Self {
        Self(Box::new([Block::Missing; Cell::COUNT]))
    }

    /// Every block of the section is `block`.
    pub fn fill(&mut self, block: Block) {
        self.0.fill(block);
    }

    /// Sets the block in `cell`.
    pub fn set(&mut self, cell: Cell, block: Block) {
        if let Some(place) = self.0.get_mut(usize::from(cell.get())) {
            *place = block;
        }
    }

    /// The section's 4,096 blocks in the cells' order: along x first, then z, then y.
    pub fn as_mut_slice(&mut self) -> &mut [Block] {
        self.0.as_mut_slice()
    }

    /// The section as it travels, `code` giving each block's.
    pub(super) fn coded(&self, mut code: impl FnMut(Block) -> Code) -> Section {
        let mut last = None;
        let mut codes = [Code::MISSING; Cell::COUNT];
        for (place, block) in codes.iter_mut().zip(self.0.iter()) {
            *place = match last {
                Some((known, code)) if known == *block => code,
                _ => code(*block),
            };
            last = Some((*block, *place));
        }
        Section::of(&codes)
    }
}

/// A section's codes, as compact as they came: a message never makes its reader hold much more
/// than the message itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section(Kept);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kept {
    /// Every block is the same.
    One(Code),
    /// Up to 256 different ones, and for each block which.
    Few {
        palette: Vec<Code>,
        cells: Box<[u8; Cell::COUNT]>,
    },
    /// Every block's own.
    Many(Box<[Code; Cell::COUNT]>),
}

const _: () = {
    // A chunk of the largest sections fits into one message, told whole or as its changes: each
    // section behind its chunk, its height and a mark, all of them behind the message's head.
    let sections = MAX_SECTIONS as usize * (3 * 5 + 1 + Section::MAX_BYTES);
    assert!(sections + 64 <= MAX_INFLATED);
};

impl Section {
    /// The most codes for which each block takes one byte.
    const FEW: usize = 256;
    /// The largest section that travels, in bytes: a count, and two bytes a block.
    const MAX_BYTES: usize = 1 + 2 * Cell::COUNT;

    /// The section with these codes.
    pub(super) fn of(codes: &[Code; Cell::COUNT]) -> Self {
        let mut palette: Vec<Code> = Vec::new();
        let mut places: HashMap<Code, u8> = HashMap::new();
        let mut cells = Box::new([0_u8; Cell::COUNT]);
        let mut last = None;
        for (cell, code) in cells.iter_mut().zip(codes) {
            *cell = match last {
                Some((known, place)) if known == *code => place,
                _ => {
                    if let Some(place) = places.get(code) {
                        *place
                    } else {
                        let Ok(place) = u8::try_from(palette.len()) else {
                            return Self(Kept::Many(Box::new(*codes)));
                        };
                        palette.push(*code);
                        places.insert(*code, place);
                        place
                    }
                }
            };
            last = Some((*code, *cell));
        }
        match palette.as_slice() {
            [one] => Self::filled(*one),
            _ => Self(Kept::Few { palette, cells }),
        }
    }

    /// A section in which every block is `code`.
    #[must_use]
    pub(super) const fn filled(code: Code) -> Self {
        Self(Kept::One(code))
    }

    /// Whether there's nothing but air.
    pub(super) const fn is_air(&self) -> bool {
        matches!(self.0, Kept::One(Code::AIR))
    }

    /// The code of the block in `cell`.
    #[must_use]
    pub fn code(&self, cell: Cell) -> Code {
        let index = usize::from(cell.get());
        let found = match &self.0 {
            Kept::One(code) => Some(code),
            Kept::Few { palette, cells } => cells
                .get(index)
                .and_then(|place| palette.get(usize::from(*place))),
            Kept::Many(codes) => codes.get(index),
        };
        found.copied().unwrap_or(Code::MISSING)
    }

    /// The highest code it names.
    pub(super) fn highest(&self) -> Code {
        let codes: &[Code] = match &self.0 {
            Kept::One(code) => return *code,
            Kept::Few { palette, .. } => palette,
            Kept::Many(codes) => codes.as_slice(),
        };
        codes.iter().copied().max().unwrap_or(Code::MISSING)
    }

    /// The section with `cells` changed to their codes.
    pub(super) fn with(&self, cells: &[(Cell, Code)]) -> Self {
        let mut codes = [Code::MISSING; Cell::COUNT];
        for (place, cell) in codes.iter_mut().zip(Cell::all()) {
            *place = self.code(cell);
        }
        for (cell, code) in cells {
            if let Some(place) = codes.get_mut(usize::from(cell.get())) {
                *place = *code;
            }
        }
        Self::of(&codes)
    }

    pub(super) fn put(&self, out: &mut Writer) {
        match &self.0 {
            Kept::One(code) => {
                out.count(1);
                code.put(out);
            }
            Kept::Few { palette, cells } => {
                out.count(palette.len());
                for code in palette {
                    code.put(out);
                }
                out.bytes(cells.as_slice());
            }
            Kept::Many(codes) => {
                out.count(0);
                for code in codes.as_slice() {
                    out.bytes(&code.get().to_le_bytes());
                }
            }
        }
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let refused = FormError::NotAllowed {
            part: Part::Section,
        };
        let palette = from.list(Part::Section, Self::FEW, 1, Code::read)?;
        match palette.as_slice() {
            [] => {
                let bytes = from.take(2 * Cell::COUNT)?;
                let mut codes = Box::new([Code::MISSING; Cell::COUNT]);
                for (code, pair) in codes.iter_mut().zip(bytes.as_chunks::<2>().0) {
                    *code = Code::from(u16::from_le_bytes(*pair));
                }
                Ok(Self(Kept::Many(codes)))
            }
            [one] => Ok(Self::filled(*one)),
            _ => {
                let cells = Box::new(from.array::<{ Cell::COUNT }>()?);
                let known = |place: &u8| usize::from(*place) < palette.len();
                if !cells.iter().all(known) {
                    return Err(refused);
                }
                Ok(Self(Kept::Few { palette, cells }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// A section whose blocks take turns among `different` codes.
    fn turns(different: u16) -> [Code; Cell::COUNT] {
        core::array::from_fn(|index| Code::from(u16::try_from(index).unwrap() % different + 1))
    }

    fn bytes(section: &Section) -> Vec<u8> {
        let mut out = Writer::default();
        section.put(&mut out);
        out.into_bytes()
    }

    #[rstest]
    #[case::all_the_same(1, 2)]
    #[case::two(2, 1 + 2 + 4096)]
    #[case::the_most_with_a_byte_each(256, 2 + 127 + 129 * 2 + 4096)]
    #[case::two_bytes_each(257, Section::MAX_BYTES)]
    #[case::all_different(4096, Section::MAX_BYTES)]
    fn a_section_travels_in_the_smallest_of_three_ways(
        #[case] different: u16,
        #[case] size: usize,
    ) {
        let codes = turns(different);
        let section = Section::of(&codes);

        let written = bytes(&section);

        assert_eq!(written.len(), size);
        let mut reader = Reader::new(&written);
        let read = Section::read(&mut reader).unwrap();
        assert_eq!(reader.end(), Ok(()));
        assert_eq!(read, section);
        assert!(
            Cell::all()
                .zip(codes)
                .all(|(cell, code)| read.code(cell) == code)
        );
        assert_eq!(read.highest(), Code::from(different));
    }

    #[test]
    fn a_cell_that_names_no_code_is_refused() {
        let mut written = bytes(&Section::of(&turns(2)));
        *written.last_mut().unwrap() = 2;

        assert_eq!(
            Section::read(&mut Reader::new(&written)),
            Err(FormError::NotAllowed {
                part: Part::Section
            })
        );
    }

    #[test]
    fn changed_cells_replace_theirs_alone() {
        let cell = Cell::new(77).unwrap();
        let section = Section::filled(Code::AIR).with(&[(cell, Code::MISSING)]);

        assert_eq!(section.code(cell), Code::MISSING);
        let others = Cell::all().filter(|other| *other != cell);
        assert!(
            others
                .into_iter()
                .all(|other| section.code(other) == Code::AIR)
        );
        assert!(!section.is_air());
        assert!(section.with(&[(cell, Code::AIR)]).is_air());
    }

    #[test]
    fn blocks_are_missing_until_they_are_set() {
        let mut blocks = Blocks::new();
        blocks.set(Cell::new(5).unwrap(), Block::Air);
        let code = |block| match block {
            Block::Missing => Code::MISSING,
            Block::Air => Code::AIR,
            Block::State(StateId(id)) => Code::from(id),
        };

        let section = blocks.coded(code);

        assert_eq!(section.code(Cell::new(5).unwrap()), Code::AIR);
        assert_eq!(section.code(Cell::new(6).unwrap()), Code::MISSING);
        blocks.fill(Block::State(StateId(9)));
        assert_eq!(blocks.coded(code), Section::filled(Code::from(9)));
    }
}
