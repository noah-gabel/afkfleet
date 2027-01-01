//! [`FakeWorld`]: what a fake session's bot has around it, for [`SessionHandle::view`].
//!
//! [`SessionHandle::view`]: fleet_core::mc::SessionHandle::view

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use fleet_core::live_view::{
    Block, BlockEntity, Blocks, Bot, Cell, ChunkPos, Dimension, Draft, Encoder, Entity, Listed,
    Name, OpenSpace, Scene, SectionPos, StateId, ViewAsk,
};
use fleet_core::script::{BlockPosition, Position};
use rand::SeedableRng as _;
use rand::rngs::StdRng;

/// Rock below height 64 and air from there on, as far as one looks, but for the blocks a test
/// sets. The bot stands on it.
#[derive(Debug, Clone, Default)]
pub struct FakeWorld {
    set: BTreeMap<(i32, i32, i32), Block>,
}

impl FakeWorld {
    /// The height of the lowest air.
    pub const GROUND: i32 = 64;
    /// What the ground is made of: no one sees through it.
    pub const ROCK: Block = Block::State(StateId(1));

    /// The world with `block` at `at`. A state is rock of a kind of its own.
    #[must_use]
    pub fn with(mut self, at: BlockPosition, block: Block) -> Self {
        self.set.insert((at.x, at.y, at.z), block);
        self
    }

    /// What's at `at`.
    #[must_use]
    pub fn at(&self, at: BlockPosition) -> Block {
        let ground = if at.y < Self::GROUND {
            Self::ROCK
        } else {
            Block::Air
        };
        *self.set.get(&(at.x, at.y, at.z)).unwrap_or(&ground)
    }

    /// The blocks that differ from `other`'s.
    fn differing<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = BlockPosition> + 'a {
        (self.set.keys().chain(other.set.keys()))
            .map(|&(x, y, z)| BlockPosition { x, y, z })
            .filter(|at| self.at(*at) != other.at(*at))
    }
}

/// The name a state of a [`FakeWorld`] has.
#[must_use]
pub fn fake_state_name(state: StateId) -> String {
    format!("test:rock[kind={}]", state.0)
}

impl Scene for FakeWorld {
    fn bot(&self) -> Option<Bot> {
        let feet = Position::try_new(0.5, f64::from(Self::GROUND), 0.5).ok()?;
        Bot::new(1, feet, 0.0, 0.0)
    }

    fn has_chunk(&self, _: ChunkPos) -> bool {
        true
    }

    fn section(&self, at: SectionPos, blocks: &mut Blocks) {
        for cell in Cell::all() {
            blocks.set(cell, self.at(at.block(cell)));
        }
    }

    fn block(&self, at: BlockPosition) -> Block {
        self.at(at)
    }

    fn name(&self, state: StateId) -> Option<Name> {
        Name::of_state(&fake_state_name(state), []).ok()
    }

    fn is_open(&self, _: StateId) -> bool {
        false
    }

    fn lets_sky_through(&self, _: StateId) -> bool {
        false
    }

    fn entities(&self, _: &OpenSpace<'_>) -> Listed<Entity> {
        Listed {
            list: Vec::new(),
            left_out: 0,
        }
    }

    fn block_entities(&self, _: &OpenSpace<'_>) -> Listed<BlockEntity> {
        Listed {
            list: Vec::new(),
            left_out: 0,
        }
    }
}

/// A fake session's view: its world, and the encoder of the watch that asked last.
#[derive(Debug, Default)]
pub(super) struct FakeView {
    world: Option<FakeWorld>,
    watch: Option<(u64, Encoder)>,
    /// Whether the bot was in no world at the last look.
    was_away: bool,
}

impl FakeView {
    /// The bot is in `world` from now on: another one for a bot that was in none, else the same
    /// with other blocks.
    pub(super) fn show(&mut self, world: FakeWorld) {
        if let Some((_, encoder)) = &mut self.watch {
            match &self.world {
                Some(before) => world
                    .differing(before)
                    .for_each(|at| encoder.mark_block(at)),
                None => enter(encoder),
            }
        }
        self.world = Some(world);
    }

    /// The next message of the view, as fleet-mc makes it. A bot that `is_away` is in no world:
    /// it hears the ask and tells nothing.
    pub(super) fn next(
        &mut self,
        ask: &ViewAsk,
        now: DateTime<Utc>,
        is_away: bool,
    ) -> Option<Draft> {
        if self.watch.as_ref().is_none_or(|(of, _)| *of != ask.watch) {
            let mut encoder = Encoder::new(ask.radius, &mut StdRng::seed_from_u64(ask.watch));
            enter(&mut encoder);
            self.watch = Some((ask.watch, encoder));
        }
        let (_, encoder) = self.watch.as_mut()?;
        encoder.hear(ask);
        let was_away = core::mem::replace(&mut self.was_away, is_away);
        let world = self.world.as_ref().filter(|_| !is_away)?;
        if was_away {
            enter(encoder);
        }
        encoder.settle();
        encoder.next(now, world)
    }
}

fn enter(encoder: &mut Encoder) {
    let overworld = "overworld".parse().ok();
    if let Some(dimension) = overworld.and_then(|name| Dimension::new(name, -4, 24)) {
        encoder.enter(dimension);
    }
}
