//! [`Grid`]: where in a picture a section is.

use super::super::area::{Area, ChunkPos, Dimension, SectionPos};
use super::parts::Side;

/// The sections a picture shows, in a row: chunk by chunk, and upwards in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Grid {
    pub(super) area: Area,
    /// Whether the lowest and the highest section shown are the world's own. Under and over
    /// those there's open room, where no block can be.
    ends: (bool, bool),
    /// The section above the world's highest one.
    top: i32,
}

/// Where something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// In the section with this number.
    Room(usize),
    /// Under the world, and over it.
    Under,
    Over,
    /// Where the picture shows nothing.
    Nowhere,
}

impl Grid {
    pub(super) fn new(area: Area, dimension: &Dimension) -> Self {
        let top = dimension.lowest() + i32::from(dimension.sections());
        Self {
            area,
            ends: (area.lowest() == dimension.lowest(), area.top() == top),
            top,
        }
    }

    /// The section above the world's highest one, where that's higher than what's shown.
    pub(super) fn higher(&self) -> Option<i32> {
        (!self.ends.1).then_some(self.top)
    }

    /// The chunk of a section between what's shown and the world's top.
    pub(super) fn chunk_under(&self, at: SectionPos) -> Option<usize> {
        let top = self.higher()?;
        (self.area.top()..top)
            .contains(&at.y)
            .then(|| self.chunk(at.chunk))?
    }

    /// Every chunk's number, the nearest to the middle first.
    pub(super) fn nearest(&self) -> Vec<usize> {
        let (width, middle) = (self.width(), self.width() / 2);
        let mut all: Vec<usize> = (0..width * width).collect();
        all.sort_by_key(|chunk| {
            let (x, z) = (chunk % width, chunk / width);
            x.abs_diff(middle).pow(2) + z.abs_diff(middle).pow(2)
        });
        all
    }

    pub(super) fn height(&self) -> usize {
        usize::from(self.area.sections())
    }

    fn width(&self) -> usize {
        2 * usize::from(self.area.radius().get()) + 1
    }

    /// A chunk's number, along x first and then z.
    pub(super) fn chunk(&self, at: ChunkPos) -> Option<usize> {
        let (center, reach) = (self.area.center(), i64::from(self.area.radius().get()));
        let along = |at: i32, center: i32| {
            let steps = usize::try_from(i64::from(at) - i64::from(center) + reach).ok()?;
            (steps < self.width()).then_some(steps)
        };
        Some(along(at.z(), center.z())? * self.width() + along(at.x(), center.x())?)
    }

    /// Every chunk in its number's order; `None` past what a number holds.
    pub(super) fn chunks(self) -> impl Iterator<Item = Option<ChunkPos>> {
        let (center, reach) = (self.area.center(), i32::from(self.area.radius().get()));
        let all = (-reach..=reach).flat_map(move |z| (-reach..=reach).map(move |x| (x, z)));
        all.map(move |(x, z)| ChunkPos::new(center.x().checked_add(x)?, center.z().checked_add(z)?))
    }

    pub(super) fn place(&self, at: SectionPos) -> Place {
        let Some(chunk) = self.chunk(at.chunk) else {
            return Place::Nowhere;
        };
        if at.y < self.area.lowest() {
            return if self.ends.0 {
                Place::Under
            } else {
                Place::Nowhere
            };
        }
        if at.y >= self.area.top() {
            return if self.ends.1 {
                Place::Over
            } else {
                Place::Nowhere
            };
        }
        let y = usize::try_from(at.y - self.area.lowest()).unwrap_or(0);
        Place::Room(chunk * self.height() + y)
    }

    /// Which section has this number.
    pub(super) fn section(&self, room: usize) -> Option<SectionPos> {
        let (height, width) = (self.height(), self.width());
        let (center, reach) = (self.area.center(), i32::from(self.area.radius().get()));
        let along = |steps: usize, center: i32| {
            center.checked_add(i32::try_from(steps).ok()?.checked_sub(reach)?)
        };
        let x = along(room / height % width, center.x())?;
        let z = along(room / height / width, center.z())?;
        Some(SectionPos {
            chunk: ChunkPos::new(x, z)?,
            y: self.area.lowest() + i32::try_from(room % height).ok()?,
        })
    }

    /// What's at a side of a section.
    pub(super) fn beside(&self, room: usize, side: Side) -> Place {
        let (height, width) = (self.height(), self.width());
        let (y, x, z) = (room % height, room / height % width, room / height / width);
        let found = match side {
            Side::West => (x > 0).then(|| room - height),
            Side::East => (x + 1 < width).then_some(room + height),
            Side::North => (z > 0).then(|| room - height * width),
            Side::South => (z + 1 < width).then_some(room + height * width),
            Side::Down if y == 0 && self.ends.0 => return Place::Under,
            Side::Up if y + 1 == height && self.ends.1 => return Place::Over,
            Side::Down => (y > 0).then(|| room - 1),
            Side::Up => (y + 1 < height).then_some(room + 1),
        };
        found.map_or(Place::Nowhere, Place::Room)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::area::Radius;
    use super::*;
    use crate::script::Position;

    fn grid(lowest: i32, sections: u16, x: f64, y: f64) -> Grid {
        let dimension = Dimension::new("test:high".parse().unwrap(), lowest, sections).unwrap();
        let bot = Position::try_new(x, y, -40.0).unwrap();
        Grid::new(Area::around(bot, &dimension, Radius::Two, None), &dimension)
    }

    /// Every section has a number of its own, and what's beside it is beside it.
    #[test]
    fn a_sections_number_says_where_it_is() {
        let grid = grid(-4, 24, 100.0, 64.0);
        let rooms = 25 * 24;
        for room in 0..rooms {
            let at = grid.section(room).unwrap();
            assert_eq!(grid.place(at), Place::Room(room));
            assert_eq!(grid.chunk(at.chunk), Some(room / grid.height()));
            assert_eq!(
                grid.chunks().nth(room / grid.height()),
                Some(Some(at.chunk))
            );
            for (side, (x, y, z)) in Side::ALL.into_iter().zip([
                (-1, 0, 0),
                (1, 0, 0),
                (0, 0, -1),
                (0, 0, 1),
                (0, -1, 0),
                (0, 1, 0),
            ]) {
                let chunk = ChunkPos::new(at.chunk.x() + x, at.chunk.z() + z).unwrap();
                let beside = SectionPos { chunk, y: at.y + y };
                assert_eq!(
                    grid.beside(room, side),
                    grid.place(beside),
                    "{at:?} {side:?}"
                );
            }
        }
    }

    /// Light falls into the bot's own chunk first, and last into the corners.
    #[test]
    fn the_nearest_chunks_come_first() {
        let order = grid(-4, 24, 100.0, 64.0).nearest();
        assert_eq!(order.len(), 25);
        assert_eq!(order[..5], [12, 7, 11, 13, 17]);
        assert_eq!(order[21..], [0, 4, 20, 24]);
    }

    /// Only where the picture's end is the world's there's room behind it.
    #[test]
    fn a_picture_ends_in_the_open_only_where_the_world_does() {
        let ends = |grid: Grid| {
            let chunk = grid.area.center();
            let at = |y| grid.place(SectionPos { chunk, y });
            [at(grid.area.lowest() - 1), at(grid.area.top())]
        };

        assert_eq!(ends(grid(-4, 24, 0.0, 64.0)), [Place::Under, Place::Over]);
        assert_eq!(
            ends(grid(0, 64, 0.0, 500.0)),
            [Place::Nowhere, Place::Nowhere]
        );
        assert_eq!(ends(grid(0, 64, 0.0, 10.0)), [Place::Under, Place::Nowhere]);
        assert_eq!(
            ends(grid(0, 64, 0.0, 1020.0)),
            [Place::Nowhere, Place::Over]
        );
    }
}
