//! [`OpenSpace`]: what a [`Scene`] may tell, and what it costs to look for it.

use core::fmt;

use super::super::area::{Cell, ChunkPos, SectionPos};
use super::super::caps::{MAX_BLOCK_ENTITIES, WORK_A_LOOK};
use super::super::space::Space;
use super::super::thing::{Angle, BlockEntity, Entity, Spot};
#[cfg(doc)]
use super::super::{budget::Effort, encoder::Scene};
use crate::script::{BlockPosition, Position};

/// What looking costs, in eighths of a unit of [`Effort`]: at every block of a section, at what
/// a section is made of, at one thing that was found there, at an entity, and at a text.
const SECTION: u32 = 8 * EIGHTHS;
const GLANCE: u32 = 1;
const FOUND: u32 = 4;
const ENTITY: u32 = 3;
const TEXT: u32 = 3 * EIGHTHS;
const EIGHTHS: u32 = 8;

/// What of the world is open, and so to be told, for a [`Scene`] to ask. It counts what the
/// scene looks at for its answer: how much there is, is the server's choice.
pub struct OpenSpace<'a> {
    space: &'a Space,
    /// Where the bot is.
    from: Position,
    /// What was looked at, in eighths of a unit.
    looks: core::cell::Cell<u32>,
}

impl fmt::Debug for OpenSpace<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenSpace").finish_non_exhaustive()
    }
}

/// What a [`Scene`] found, and how many more it only counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    /// What it found, in any order.
    pub list: Vec<T>,
    /// How many more it found. What a look has no time for is neither told nor counted.
    pub left_out: u32,
}

impl<'a> OpenSpace<'a> {
    pub(super) const fn new(space: &'a Space, from: Position) -> Self {
        Self {
            space,
            from,
            looks: core::cell::Cell::new(0),
        }
    }

    /// What was looked at, in units of [`Effort`].
    pub(super) fn looks(&self) -> u32 {
        self.looks.get().div_ceil(EIGHTHS)
    }

    fn look(&self, eighths: u32) {
        self.looks.set(self.looks.get().saturating_add(eighths));
    }

    /// Whether an entity with its feet at `position`, `height` blocks high, stands in it.
    #[must_use]
    pub fn holds(&self, position: Position, height: f32) -> bool {
        let spot = Spot::new(position, Angle(0), Angle(0));
        self.space.holds(&spot, Entity::parts(height))
    }

    /// Whether the block `at` is in it or beside it.
    #[must_use]
    pub fn shows(&self, at: BlockPosition) -> bool {
        self.space.sees(at)
    }

    /// The picture's chunks, the nearest to the bot first.
    pub fn chunks(&self) -> impl Iterator<Item = ChunkPos> {
        self.space.chunks()
    }

    /// Whether there's time to look at one more entity, which is counted with it. What one look
    /// may cost ([`WORK_A_LOOK`]) is enough for several times as many as a picture holds.
    #[must_use]
    pub fn may_look_at_one(&self) -> bool {
        self.look(ENTITY);
        self.looks() <= WORK_A_LOOK
    }

    /// Notes that a text was read which a server wrote over an entity.
    pub fn reads_a_text(&self) {
        self.look(TEXT);
    }

    /// A reader's whole answer to [`Scene::block_entities`]: those that are shown, the nearest
    /// [`MAX_BLOCK_ENTITIES`] of them, **looked for from the bot outwards** and no further than
    /// one look may cost ([`WORK_A_LOOK`]).
    ///
    /// `of_section` says which cells of a section have one, and `None` if it sees without a look
    /// at each block that none does. It's asked only about sections of which something is shown,
    /// and no more once those found are all nearer. `one` is the block entity of a block.
    pub fn block_entities(
        &self,
        of_section: impl Fn(SectionPos) -> Option<Vec<Cell>>,
        one: impl Fn(BlockPosition) -> Option<BlockEntity>,
    ) -> Listed<BlockEntity> {
        let mut found: Vec<(f64, BlockPosition)> = Vec::new();
        let (mut left_out, mut farthest) = (0, f64::INFINITY);
        for (square, at) in self.space.sections(self.from) {
            if square >= farthest || self.looks() >= WORK_A_LOOK {
                break;
            }
            let shown = self.space.seen(at);
            if shown.is_none() {
                continue;
            }
            self.look(GLANCE);
            let Some(cells) = of_section(at) else {
                continue;
            };
            self.look(SECTION);
            let cells = cells.into_iter().filter(|cell| shown.has(*cell));
            found.extend(cells.map(|cell| {
                let block = at.block(cell);
                (BlockEntity::square(block, self.from), block)
            }));
            if found.len() > MAX_BLOCK_ENTITIES {
                let (_, last, _) = found
                    .select_nth_unstable_by(MAX_BLOCK_ENTITIES - 1, |one, other| {
                        one.0.total_cmp(&other.0)
                    });
                farthest = last.0;
                left_out += found.len() - MAX_BLOCK_ENTITIES;
                found.truncate(MAX_BLOCK_ENTITIES);
            }
        }
        let things = u32::try_from(found.len()).unwrap_or(u32::MAX);
        self.look(FOUND.saturating_mul(things));
        Listed {
            list: found.into_iter().filter_map(|(_, at)| one(at)).collect(),
            left_out: u32::try_from(left_out).unwrap_or(u32::MAX),
        }
    }
}
