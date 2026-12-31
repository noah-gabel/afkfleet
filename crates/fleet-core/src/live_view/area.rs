//! Where things are in a picture: chunks, sections and cells, the dimension, and the area around
//! the bot that is told.

use super::bytes::{Reader, Writer};
use super::caps::{MAX_CHUNKS, MAX_SECTIONS};
use super::{FormError, Part};
use crate::script::{BlockPosition, Identifier, Position};

/// How far past its chunk's border a bot goes before the picture's middle follows, in blocks. A
/// bot that walks to and fro over a border would otherwise cost five chunks each time.
const BORDER: i32 = 4;

/// How near the bot comes to the lowest or highest section that is told before those follow, in
/// sections. It only matters in a world higher than [`MAX_SECTIONS`].
const EDGE: i32 = 6;

/// The name of a dimension that has none this release can read, as the rest of afkfleet has it.
const UNKNOWN: &str = "minecraft:unknown";

/// The lowest and the highest section a Minecraft dimension can have (its lowest block is at
/// least -2,032, its highest at most 2,031).
const LOWEST: i32 = -127;
const HIGHEST: i32 = 126;

/// The whole number at or below `value`, or the nearest an `i32` holds; 0 for no number.
pub(super) fn whole(value: f64) -> i32 {
    /// 2^52 + 2^51. Beside it the last bit of an `f64` counts 1, so the sum's low 32 bits are
    /// the whole number's own. It's exact for every `i32`, and needs no cast.
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    let floored = value.floor();
    if floored.is_nan() {
        0
    } else if floored >= f64::from(i32::MAX) {
        i32::MAX
    } else if floored <= f64::from(i32::MIN) {
        i32::MIN
    } else {
        let [a, b, c, d, ..] = (floored + SHIFT).to_bits().to_le_bytes();
        i32::from_le_bytes([a, b, c, d])
    }
}

/// A chunk's place: a column of 16×16 blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkPos {
    x: i32,
    z: i32,
}

impl ChunkPos {
    /// The lowest and highest chunk that holds a block an `i32` can name.
    const RANGE: core::ops::RangeInclusive<i32> = (i32::MIN >> 4)..=(i32::MAX >> 4);

    /// The chunk `x` and `z`, counted in chunks. `None` for one whose blocks no `i32` can name.
    #[must_use]
    pub fn new(x: i32, z: i32) -> Option<Self> {
        (Self::RANGE.contains(&x) && Self::RANGE.contains(&z)).then_some(Self { x, z })
    }

    /// The chunk that holds the block `at`.
    #[must_use]
    pub const fn holding(at: BlockPosition) -> Self {
        Self {
            x: at.x >> 4,
            z: at.z >> 4,
        }
    }

    /// East (positive) and west, in chunks.
    #[must_use]
    pub const fn x(self) -> i32 {
        self.x
    }

    /// South (positive) and north, in chunks.
    #[must_use]
    pub const fn z(self) -> i32 {
        self.z
    }

    /// How far `other` is, in chunks, along the axis on which it's farther.
    const fn steps_to(self, other: Self) -> u32 {
        let (x, z) = (self.x.abs_diff(other.x), self.z.abs_diff(other.z));
        if x > z { x } else { z }
    }

    /// The square of the distance to `other`, in chunks.
    pub(super) fn square_to(self, other: Self) -> u64 {
        let x = u64::from(self.x.abs_diff(other.x));
        let z = u64::from(self.z.abs_diff(other.z));
        x * x + z * z
    }

    pub(super) fn put(self, out: &mut Writer) {
        out.signed(self.x);
        out.signed(self.z);
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let (x, z) = (from.signed()?, from.signed()?);
        Self::new(x, z).ok_or(FormError::NotAllowed { part: Part::Chunk })
    }
}

/// A section's place: 16×16×16 blocks of a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionPos {
    /// Its chunk.
    pub chunk: ChunkPos,
    /// Its height, in sections: 0 holds the blocks 0 to 15, -4 is an overworld's lowest.
    pub y: i32,
}

impl SectionPos {
    /// The section that holds the block `at`.
    #[must_use]
    pub const fn holding(at: BlockPosition) -> Self {
        Self {
            chunk: ChunkPos::holding(at),
            y: at.y >> 4,
        }
    }

    /// The block in `cell` of this section.
    #[must_use]
    pub fn block(self, cell: Cell) -> BlockPosition {
        let (x, y, z) = cell.within();
        // A chunk's place is in range, so nothing wraps there; a height is any number.
        BlockPosition {
            x: self.chunk.x.wrapping_mul(16).wrapping_add(x),
            y: self.y.wrapping_mul(16).wrapping_add(y),
            z: self.chunk.z.wrapping_mul(16).wrapping_add(z),
        }
    }
}

/// A block's place in its section: its height's four bits, then z's, then x's, so that cells in
/// order run along x first, then z, then y.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell(u16);

impl Cell {
    /// How many cells a section has.
    pub const COUNT: usize = 4096;

    /// The cell numbered `index`, from 0 to 4,095.
    #[must_use]
    pub const fn new(index: u16) -> Option<Self> {
        if index < 4096 {
            Some(Self(index))
        } else {
            None
        }
    }

    /// The cell that holds the block `at`.
    #[must_use]
    pub const fn holding(at: BlockPosition) -> Self {
        let [low, high, ..] = ((at.y & 15) << 8 | (at.z & 15) << 4 | (at.x & 15)).to_le_bytes();
        Self(u16::from_le_bytes([low, high]))
    }

    /// Its number, 0 to 4,095.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Every cell, in order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..4096).map(Self)
    }

    /// The block's place in the section: x, y, z.
    fn within(self) -> (i32, i32, i32) {
        let index = i32::from(self.0);
        (index & 15, index >> 8, (index >> 4) & 15)
    }
}

/// The dimension a picture shows: its name and how high it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dimension {
    name: Identifier,
    lowest: i32,
    sections: u16,
}

impl Dimension {
    /// A dimension called `name` with `sections` sections, the lowest at `lowest`: an overworld
    /// has 24 from -4 on. `None` for a height no Minecraft dimension can have.
    #[must_use]
    pub fn new(name: Identifier, lowest: i32, sections: u16) -> Option<Self> {
        let fits = sections > 0
            && (LOWEST..=HIGHEST).contains(&lowest)
            && lowest + i32::from(sections) <= HIGHEST + 1;
        fits.then_some(Self {
            name,
            lowest,
            sections,
        })
    }

    /// Its name.
    #[must_use]
    pub const fn name(&self) -> &Identifier {
        &self.name
    }

    /// Its lowest section.
    #[must_use]
    pub const fn lowest(&self) -> i32 {
        self.lowest
    }

    /// How many sections it has, one above the other.
    #[must_use]
    pub const fn sections(&self) -> u16 {
        self.sections
    }

    pub(super) fn put(&self, out: &mut Writer) {
        out.text(self.name.as_str());
        out.signed(self.lowest);
        out.var(u32::from(self.sections));
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let refused = FormError::NotAllowed {
            part: Part::Dimension,
        };
        let text = from.text(Part::Dimension, Identifier::MAX_LEN)?;
        // Only the whole name is written. What this release takes for none is a dimension it
        // can't name, and it goes on with the picture.
        let name = Identifier::try_from(text)
            .ok()
            .filter(|name| name.as_str() == text)
            .or_else(|| Identifier::try_from(UNKNOWN).ok())
            .ok_or(refused)?;
        Self::new(name, from.signed()?, from.short()?).ok_or(refused)
    }
}

/// How many chunks to every side of the bot's a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radius {
    /// 3×3 chunks, for a weak PC.
    One,
    /// 5×5 chunks.
    Two,
}

impl Radius {
    /// The number of chunks to every side.
    #[must_use]
    pub const fn get(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }
}

/// What part of the dimension a picture shows: the chunks around the bot's, and in each the
/// sections around the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    center: ChunkPos,
    radius: Radius,
    lowest: i32,
    sections: u8,
}

impl Area {
    /// The area around a bot at `position`. It stays where `before` was while the bot is within a
    /// few blocks of it, so that a bot on a border doesn't move it to and fro.
    #[must_use]
    pub(super) fn around(
        position: Position,
        dimension: &Dimension,
        radius: Radius,
        before: Option<Self>,
    ) -> Self {
        let at = block_at(position);
        let center = match before {
            Some(area) if near(area.center.x, at.x) && near(area.center.z, at.z) => area.center,
            _ => ChunkPos::holding(at),
        };
        let all = i32::from(dimension.sections);
        let sections = all.min(i32::from(MAX_SECTIONS));
        let highest_start = dimension.lowest + all - sections;
        let own = at.y >> 4;
        let far_from_the_edges = |lowest: i32| {
            let below = own - lowest;
            let above = lowest + sections - 1 - own;
            (lowest == dimension.lowest || below >= EDGE)
                && (lowest == highest_start || above >= EDGE)
        };
        let lowest = match before {
            Some(area) if far_from_the_edges(area.lowest) => area.lowest,
            _ => (own - sections / 2).clamp(dimension.lowest, highest_start),
        };
        Self {
            center,
            radius,
            lowest,
            sections: u8::try_from(sections).unwrap_or(MAX_SECTIONS),
        }
    }

    /// The chunk in the middle.
    #[must_use]
    pub const fn center(&self) -> ChunkPos {
        self.center
    }

    /// How many chunks to every side of it.
    #[must_use]
    pub const fn radius(&self) -> Radius {
        self.radius
    }

    /// The heights that are shown, in sections, the lowest first.
    pub fn heights(&self) -> impl Iterator<Item = i32> + use<> {
        self.lowest..self.lowest + i32::from(self.sections)
    }

    /// Whether the area holds this chunk.
    #[must_use]
    pub fn has_chunk(&self, at: ChunkPos) -> bool {
        self.center.steps_to(at) <= u32::from(self.radius.get())
    }

    /// Whether the area holds this section.
    #[must_use]
    pub fn has_section(&self, at: SectionPos) -> bool {
        self.has_chunk(at.chunk) && self.has_height(at.y)
    }

    /// Whether something in the section `at` is shown.
    pub(super) fn view_of(&self, at: SectionPos) -> InView {
        match (self.has_chunk(at.chunk), self.has_height(at.y)) {
            (true, true) => InView::Shown,
            (true, false) => InView::Cut,
            (false, _) => InView::Outside,
        }
    }

    /// Whether whoever is in the section `at` is shown. Over the world's highest block and under
    /// its lowest there's room that no section stands for, as over the roof a bot stands on: it
    /// belongs to the highest and the lowest section.
    pub(super) fn room_of(&self, at: SectionPos, dimension: &Dimension) -> InView {
        let highest = dimension.lowest + i32::from(dimension.sections) - 1;
        let y = at.y.clamp(dimension.lowest, highest);
        self.view_of(SectionPos { y, ..at })
    }

    /// Whether sections at this height are shown.
    pub(super) fn has_height(&self, y: i32) -> bool {
        y >= self.lowest && y < self.lowest + i32::from(self.sections)
    }

    /// Whether `other` shows the same heights: a chunk that is in both was told whole.
    pub(super) const fn same_heights(&self, other: &Self) -> bool {
        self.lowest == other.lowest && self.sections == other.sections
    }

    /// Its chunks, at most [`MAX_CHUNKS`].
    pub fn chunks(&self) -> impl Iterator<Item = ChunkPos> + use<> {
        let reach = i32::from(self.radius.get());
        let center = self.center;
        (-reach..=reach)
            .flat_map(move |z| (-reach..=reach).map(move |x| (x, z)))
            .filter_map(move |(x, z)| ChunkPos::new(center.x + x, center.z + z))
            .take(MAX_CHUNKS)
    }

    pub(super) fn put(&self, out: &mut Writer) {
        self.center.put(out);
        out.byte(self.radius.get());
        out.signed(self.lowest);
        out.byte(self.sections);
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let refused = FormError::NotAllowed { part: Part::Area };
        let center = ChunkPos::read(from)?;
        let radius = match from.byte()? {
            1 => Radius::One,
            2 => Radius::Two,
            _ => return Err(refused),
        };
        let (lowest, sections) = (from.signed()?, from.byte()?);
        let fits = (1..=MAX_SECTIONS).contains(&sections)
            && (LOWEST..=HIGHEST).contains(&lowest)
            && lowest + i32::from(sections) <= HIGHEST + 1;
        fits.then_some(Self {
            center,
            radius,
            lowest,
            sections,
        })
        .ok_or(refused)
    }
}

/// Whether a picture shows something, by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InView {
    Shown,
    /// Its chunk is shown and its height isn't: it's counted as left out.
    Cut,
    /// Its chunk isn't shown.
    Outside,
}

/// The block a point is in.
pub(super) fn block_at(position: Position) -> BlockPosition {
    BlockPosition {
        x: whole(position.x()),
        y: whole(position.y()),
        z: whole(position.z()),
    }
}

/// Whether the block coordinate `at` is in the chunk `chunk` or a few blocks beside it.
fn near(chunk: i32, at: i32) -> bool {
    let first = chunk.saturating_mul(16);
    at >= first.saturating_sub(BORDER) && at <= first.saturating_add(15 + BORDER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    fn at(x: f64, y: f64, z: f64) -> Position {
        Position::try_new(x, y, z).unwrap()
    }

    fn dimension(lowest: i32, sections: u16) -> Dimension {
        Dimension::new("overworld".parse().unwrap(), lowest, sections).unwrap()
    }

    fn overworld() -> Dimension {
        dimension(-4, 24)
    }

    fn chunk(x: i32, z: i32) -> ChunkPos {
        ChunkPos::new(x, z).unwrap()
    }

    #[rstest]
    #[case::inside(1.75, 1)]
    #[case::below_zero(-0.25, -1)]
    #[case::the_largest(2_147_483_647.0, i32::MAX)]
    #[case::past_the_largest(1e300, i32::MAX)]
    #[case::the_smallest(-2_147_483_648.0, i32::MIN)]
    #[case::past_the_smallest(-1e300, i32::MIN)]
    #[case::no_number(f64::NAN, 0)]
    #[case::endless(f64::INFINITY, i32::MAX)]
    fn a_decimal_reads_as_the_whole_number_below(#[case] value: f64, #[case] expected: i32) {
        assert_eq!(whole(value), expected);
    }

    #[test]
    fn cells_run_along_x_then_z_then_y() {
        let section = SectionPos {
            chunk: chunk(-1, 2),
            y: -4,
        };
        let block = BlockPosition {
            x: -13,
            y: -63,
            z: 34,
        };

        assert_eq!(SectionPos::holding(block), section);
        assert_eq!(Cell::holding(block).get(), 0x123);
        assert_eq!(section.block(Cell::holding(block)), block);
        assert_eq!(Cell::new(4095).map(Cell::get), Some(4095));
        assert_eq!(Cell::new(4096), None);
    }

    #[rstest]
    #[case::an_overworld(-4, 24, true)]
    #[case::the_highest(-127, 254, true)]
    #[case::no_sections(0, 0, false)]
    #[case::too_low(-128, 1, false)]
    #[case::too_high(126, 2, false)]
    #[case::far_out(i32::MAX, 1, false)]
    fn a_dimension_has_a_height_minecraft_allows(
        #[case] lowest: i32,
        #[case] sections: u16,
        #[case] allowed: bool,
    ) {
        let name: Identifier = "overworld".parse().unwrap();
        assert_eq!(Dimension::new(name, lowest, sections).is_some(), allowed);
    }

    #[test]
    fn an_area_is_the_chunks_around_the_bots_and_the_whole_height() {
        let area = Area::around(at(-0.5, 64.0, 40.0), &overworld(), Radius::Two, None);

        assert_eq!(area.center(), chunk(-1, 2));
        assert_eq!(area.chunks().count(), MAX_CHUNKS);
        assert!(area.chunks().all(|at| area.has_chunk(at)));
        assert!(area.has_chunk(chunk(-3, 4)) && !area.has_chunk(chunk(-4, 2)));
        assert_eq!(
            area.heights().collect::<Vec<_>>(),
            (-4..20).collect::<Vec<_>>()
        );
    }

    /// Standing on a border costs nothing: the middle follows a few blocks behind.
    #[rstest]
    #[case::four_blocks_past(-4.0, 0)]
    #[case::five_blocks_past(-4.1, -1)]
    #[case::four_blocks_past_the_other(19.9, 0)]
    #[case::five_blocks_past_the_other(20.0, 1)]
    fn the_middle_follows_a_few_blocks_behind(#[case] x: f64, #[case] expected: i32) {
        let before = Area::around(at(8.0, 64.0, 8.0), &overworld(), Radius::One, None);

        let after = Area::around(at(x, 64.0, 8.0), &overworld(), Radius::One, Some(before));

        assert_eq!(after.center(), chunk(expected, 0));
    }

    /// A world higher than 24 sections is shown around the bot, and the shown part follows only
    /// near its edge.
    #[rstest]
    #[case::at_the_bottom(-2032.0, None, -127)]
    #[case::at_the_top(2031.0, None, 103)]
    #[case::in_the_middle(0.0, None, -12)]
    #[case::still_far_from_the_edge(80.0, Some(0.0), -12)]
    #[case::near_the_upper_edge(96.0, Some(0.0), -6)]
    #[case::near_the_lower_edge(-112.0, Some(0.0), -19)]
    #[case::the_bottom_has_no_edge(-2032.0, Some(-1900.0), -127)]
    #[case::far_below_the_world(-1e9, None, -127)]
    fn a_high_world_is_shown_around_the_bot(
        #[case] y: f64,
        #[case] before: Option<f64>,
        #[case] lowest: i32,
    ) {
        let high = dimension(-127, 254);
        let before = before.map(|y| Area::around(at(0.0, y, 0.0), &high, Radius::One, None));

        let area = Area::around(at(0.0, y, 0.0), &high, Radius::One, before);

        assert_eq!(area.heights().next(), Some(lowest));
        assert_eq!(area.heights().count(), usize::from(MAX_SECTIONS));
    }

    proptest! {
        /// Wherever a server puts a bot, the area holds it.
        #[test]
        fn the_bot_is_always_in_its_area(
            from in any::<(f64, f64, f64)>(),
            to in any::<(f64, f64, f64)>(),
            lowest in -127..=0_i32,
            sections in 1..=127_u16,
        ) {
            let (Ok(from), Ok(to)) = (
                Position::try_new(from.0, from.1, from.2),
                Position::try_new(to.0, to.1, to.2),
            ) else { return Ok(()) };
            let dimension = dimension(lowest, sections);
            let before = Area::around(from, &dimension, Radius::Two, None);

            let area = Area::around(to, &dimension, Radius::Two, Some(before));

            prop_assert!(area.has_chunk(ChunkPos::holding(block_at(to))));
            prop_assert!(area.heights().all(|y| y >= lowest && y < lowest + i32::from(sections)));
        }

        #[test]
        fn a_whole_number_reads_as_itself(value in any::<i32>()) {
            prop_assert_eq!(whole(f64::from(value)), value);
            prop_assert_eq!(whole(f64::from(value) + 0.5), value);
        }
    }
}
