//! The bot's world as the live view's encoder reads it: [`Surroundings`] (Plan.md P18.9).
//!
//! Nothing is kept here: every answer is read from azalea's own copy of the world at the moment
//! it's asked for. Where azalea is ahead of what may be told, [`Openings`] and the server's word
//! at azalea's guesses ([`Guesses`](super::guesses::Guesses)) lie over it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use azalea::block::BlockState;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::position::{BlockPos, ChunkPos as AzaleasChunkPos};
use azalea::ecs::entity::Entity as EcsEntity;
use azalea::ecs::world::World;
use azalea::entity::dimensions::EntityDimensions;
use azalea::entity::metadata::{CustomName, Invisible};
use azalea::entity::{EntityKindComponent, LookDirection, Position};
use azalea::player::GameProfileComponent;
use azalea::registry::builtin::{BlockKind, EntityKind};
use azalea::world::palette::Palette;
use azalea::world::{Chunk, Section};
use fleet_core::live_view::caps::{MAX_BLOCK_ENTITIES, MAX_ENTITIES, MAX_ENTITY_NAME};
use fleet_core::live_view::{
    Angle, Block, BlockEntity, Blocks, Bot, Cell, ChunkPos, Details, Entity, Listed, Name,
    OpenSpace, Scene, SectionPos, Spot, StateId,
};
use fleet_core::script::BlockPosition;
use parking_lot::RwLock;

use super::doubts::{LostBlocks, LostLooks};
use super::openings::{Before, Newcomers, Openings};
use super::states;
use crate::events::render_within;
use crate::riding::Passengers;
use crate::script::{block, feet, identifier};

/// How many chunks from the bot's own one something can be that's told: what a picture shows to
/// every side, and one more, since a picture's middle stays behind a bot at a border.
const AROUND: i32 = 3;

/// How far up a vehicle somebody sits in it, by its height.
const SEAT: f64 = 0.75;
/// How many vehicles may ride on each other.
const MOST_STACKED: usize = 4;

/// Who sits in what, by azalea's entities.
type Seats = HashMap<EcsEntity, EcsEntity>;

/// The world around a bot, at one moment.
pub(super) struct Surroundings<'a> {
    pub(super) world: &'a World,
    pub(super) bot: EcsEntity,
    pub(super) blocks: &'a azalea::world::World,
    /// The server's word where azalea guessed.
    pub(super) said: HashMap<BlockPos, BlockState>,
    pub(super) openings: &'a Openings,
    pub(super) newcomers: &'a Newcomers,
    /// The chunks that may hold something made up.
    pub(super) lost: &'a LostBlocks,
    #[cfg(feature = "fault-injection")]
    pub(super) nothing_hides: bool,
}

/// The state as the form has it.
pub(super) fn block_of(state: BlockState) -> Block {
    match state.as_block_kind() {
        BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir => Block::Air,
        _ => Block::State(StateId(state.id())),
    }
}

/// The state the encoder asks about by its number.
fn state_of(StateId(id): StateId) -> Option<BlockState> {
    BlockState::try_from(u32::from(id)).ok()
}

/// Reads all of a section. What its palette doesn't name is missing.
fn read_section(section: &Section, blocks: &mut Blocks) {
    let states = &section.states;
    let each = blocks.as_mut_slice().iter_mut().zip(states.storage.iter());
    match &states.palette {
        Palette::SingleValue(state) => blocks.fill(block_of(*state)),
        Palette::Linear(named) | Palette::Hashmap(named) => {
            let named: Vec<Block> = named.iter().map(|state| block_of(*state)).collect();
            for (block, index) in each {
                let index = usize::try_from(index).unwrap_or(usize::MAX);
                *block = named.get(index).copied().unwrap_or_default();
            }
        }
        Palette::Global => {
            for (block, id) in each {
                let state = u32::try_from(id)
                    .ok()
                    .and_then(|id| BlockState::try_from(id).ok());
                *block = state.map_or(Block::Missing, block_of);
            }
        }
    }
}

/// What's nearest to the bot of whatever was found, and how many more there are.
fn nearest<T>(mut found: Vec<(f64, T)>, most: usize) -> (Vec<T>, u32) {
    let left_out = found.len().saturating_sub(most);
    if left_out > 0 {
        found.select_nth_unstable_by(most, |(one, _), (other, _)| one.total_cmp(other));
        found.truncate(most);
    }
    let list = found.into_iter().map(|(_, found)| found).collect();
    (list, u32::try_from(left_out).unwrap_or(u32::MAX))
}

impl Surroundings<'_> {
    /// The state at a place as the server last said it; `None` where the bot knows no chunk.
    pub(super) fn said(&self, at: BlockPos) -> Option<BlockState> {
        (self.said.get(&at).copied()).or_else(|| self.blocks.get_block_state(at))
    }

    /// A chunk the bot knows. One that may hold something made up it doesn't.
    fn chunk(&self, at: ChunkPos) -> Option<Arc<RwLock<Chunk>>> {
        let chunk = AzaleasChunkPos::new(at.x(), at.z());
        (!self.lost.holds(at))
            .then(|| self.blocks.chunks.get(&chunk))
            .flatten()
    }

    /// The chunks around the bot.
    fn around(&self) -> impl Iterator<Item = AzaleasChunkPos> {
        let middle = self
            .world
            .get::<Position>(self.bot)
            .map(|position| AzaleasChunkPos::from(BlockPos::from(**position)));
        middle.into_iter().flat_map(|middle| {
            (-AROUND..=AROUND).flat_map(move |x| {
                (-AROUND..=AROUND).map(move |z| {
                    AzaleasChunkPos::new(middle.x.saturating_add(x), middle.z.saturating_add(z))
                })
            })
        })
    }

    fn bots_feet(&self) -> Option<fleet_core::script::Position> {
        feet(self.world.get::<Position>(self.bot)?)
    }

    /// Who sits in a vehicle, and in which.
    fn seats(&self) -> Seats {
        let known = |id| self.blocks.entity_by_id.get(&id).copied();
        self.world
            .get::<Passengers>(self.bot)
            .into_iter()
            .flat_map(Passengers::seats)
            .filter_map(|(rider, vehicle)| Some((known(rider)?, known(vehicle)?)))
            .collect()
    }

    /// Where an entity is. A server says nothing of where somebody is who sits in a vehicle, so
    /// that's the vehicle's word; the bot itself knows better (`riding`).
    fn place_of(&self, entity: EcsEntity, seats: &Seats) -> Option<fleet_core::script::Position> {
        let (mut under, mut above) = (entity, 0.0);
        for _ in 0..MOST_STACKED {
            match seats.get(&under) {
                Some(vehicle) if under != self.bot => {
                    under = *vehicle;
                    let size = self.world.get::<EntityDimensions>(under)?;
                    above += SEAT * f64::from(size.height);
                }
                _ => break,
            }
        }
        let place = feet(self.world.get::<Position>(under)?)?;
        let y = place.y() + above;
        fleet_core::script::Position::try_new(place.x(), y, place.z()).ok()
    }

    /// Whether the game shows this entity to a player.
    ///
    /// **One that's invisible is left out before anything is counted,** whatever it wears or
    /// holds: the maintainer's decision for players, and for mobs and for an invisible player's
    /// armour the project's choice until armour travels (ADR-0080). One whose looks nobody knows
    /// yet is too.
    fn is_shown(&self, entity: EcsEntity, id: MinecraftEntityId, kind: EntityKind) -> bool {
        entity == self.bot
            || !self.newcomers.is_new(*id)
                && self.world.get::<LostLooks>(entity).is_none()
                && !matches!(kind, EntityKind::Interaction | EntityKind::Marker)
                && (self.world.get::<Invisible>(entity)).is_some_and(|invisible| !**invisible)
    }

    /// An entity, if `space` holds it or it's the bot itself.
    fn entity(
        &self,
        entity: EcsEntity,
        seats: &Seats,
        space: &OpenSpace<'_>,
    ) -> Option<(Spot, Found)> {
        let id = *self.world.get::<MinecraftEntityId>(entity)?;
        let kind = **self.world.get::<EntityKindComponent>(entity)?;
        let position = self.place_of(entity, seats)?;
        let size = self.world.get::<EntityDimensions>(entity)?;
        if !self.is_shown(entity, id, kind)
            || entity != self.bot && !space.holds(position, size.height)
        {
            return None;
        }
        let look = self.world.get::<LookDirection>(entity);
        let angle = |of: fn(&LookDirection) -> f32| Angle::from_degrees(look.map_or(0.0, of));
        let spot = Spot::new(
            position,
            angle(LookDirection::y_rot),
            angle(LookDirection::x_rot),
        );
        let found = Found {
            entity,
            id,
            kind,
            size: [size.width, size.height],
        };
        Some((spot, found))
    }

    /// An entity's name: a player's own, or what the server calls another.
    fn named(&self, told: Entity, of: &Found) -> Entity {
        if of.kind == EntityKind::Player {
            return match self.world.get::<GameProfileComponent>(of.entity) {
                Some(profile) => told.named(&profile.name),
                None => told,
            };
        }
        match self.world.get::<CustomName>(of.entity).map(|name| &**name) {
            Some(Some(name)) => told.named(&render_within(name, MAX_ENTITY_NAME).text),
            _ => told,
        }
    }
}

/// What's needed of an entity to tell it, before its name is looked at.
struct Found {
    entity: EcsEntity,
    id: MinecraftEntityId,
    kind: EntityKind,
    size: [f32; 2],
}

/// The square of the distance between two places, in blocks.
fn apart(one: fleet_core::script::Position, [x, y, z]: [f64; 3]) -> f64 {
    let (x, y, z) = (one.x() - x, one.y() - y, one.z() - z);
    x * x + y * y + z * z
}

impl Scene for Surroundings<'_> {
    fn bot(&self) -> Option<Bot> {
        let (position, look) = crate::live::standing(self.world, self.bot)?;
        let id = self.world.get::<MinecraftEntityId>(self.bot)?;
        Bot::new(**id, position, look.y_rot(), look.x_rot())
    }

    fn has_chunk(&self, at: ChunkPos) -> bool {
        self.chunk(at).is_some()
    }

    fn section(&self, at: SectionPos, blocks: &mut Blocks) {
        let held = self.openings.of(at);
        let lowest = self.blocks.chunks.min_y() >> 4;
        let (Some(chunk), Ok(index)) = (
            self.chunk(at.chunk),
            usize::try_from(i64::from(at.y) - i64::from(lowest)),
        ) else {
            return;
        };
        if held == Some(Before::Unknown) {
            return;
        }
        if let Some(section) = chunk.read().sections.get(index) {
            read_section(section, blocks);
        }
        for (pos, state) in &self.said {
            let pos = block(*pos);
            if SectionPos::holding(pos) == at {
                blocks.set(Cell::holding(pos), block_of(*state));
            }
        }
        if let Some(Before::Cells(cells)) = held {
            for (cell, (state, _)) in cells {
                blocks.set(*cell, block_of(*state));
            }
        }
    }

    fn block(&self, at: BlockPosition) -> Block {
        if self.lost.holds(ChunkPos::holding(at)) {
            return Block::Missing;
        }
        match self.openings.of(SectionPos::holding(at)) {
            Some(Before::Unknown) => return Block::Missing,
            Some(Before::Cells(cells)) => {
                if let Some((state, _)) = cells.get(&Cell::holding(at)) {
                    return block_of(*state);
                }
            }
            None => {}
        }
        self.said(BlockPos::new(at.x, at.y, at.z))
            .map_or(Block::Missing, block_of)
    }

    fn name(&self, state: StateId) -> Option<Name> {
        states::name(state_of(state)?)
    }

    fn is_open(&self, state: StateId) -> bool {
        #[cfg(feature = "fault-injection")]
        if self.nothing_hides {
            return true;
        }
        state_of(state).is_some_and(states::is_open)
    }

    fn lets_sky_through(&self, state: StateId) -> bool {
        #[cfg(feature = "fault-injection")]
        if self.nothing_hides {
            return true;
        }
        state_of(state).is_some_and(states::lets_sky_through)
    }

    fn entities(&self, space: &OpenSpace<'_>) -> Listed<Entity> {
        let Some(feet) = self.bots_feet() else {
            return Listed {
                list: Vec::new(),
                left_out: 0,
            };
        };
        let seats = self.seats();
        let mut entities: HashSet<EcsEntity> = self
            .around()
            .filter_map(|chunk| self.blocks.entities_by_chunk.get(&chunk))
            .flatten()
            .copied()
            .collect();
        // azalea has them where they got in, which may be far from here.
        entities.extend(seats.keys());
        let found = entities
            .into_iter()
            .filter_map(|entity| {
                let (spot, found) = self.entity(entity, &seats, space)?;
                let parts = f64::from(Spot::PARTS);
                let at = spot.at.map(|part| f64::from(part) / parts);
                Some((apart(feet, at), (spot, found)))
            })
            .collect();
        let (list, left_out) = nearest(found, MAX_ENTITIES);
        let list = list
            .into_iter()
            .map(|(spot, found)| {
                let kind = identifier(&found.kind.to_string());
                self.named(Entity::new(*found.id, kind, found.size, spot), &found)
            })
            .collect();
        Listed { list, left_out }
    }

    fn block_entities(&self, space: &OpenSpace<'_>) -> Listed<BlockEntity> {
        let mut found = Vec::new();
        let feet = self.bots_feet();
        let chunks = self.around().filter_map(|at| {
            let chunk = self.blocks.chunks.get(&at)?;
            Some((ChunkPos::new(at.x, at.z)?, chunk))
        });
        let lowest = self.blocks.chunks.min_y() >> 4;
        for (at, chunk) in chunks {
            let chunk = chunk.read();
            for (section, y) in chunk.sections.iter().zip(lowest..) {
                let section_at = SectionPos { chunk: at, y };
                for_each_block_entity(section, |cell| {
                    let at = section_at.block(cell);
                    // As it may be told: what azalea is ahead of has no block entity yet.
                    let kind = match self.block(at) {
                        Block::State(state) => state_of(state).and_then(states::block_entity),
                        Block::Missing | Block::Air => None,
                    };
                    if let (Some(kind), Some(feet), true) = (kind, feet, space.shows(at)) {
                        let middle = [at.x, at.y, at.z].map(f64::from);
                        found.push((apart(feet, middle), (at, kind)));
                    }
                });
            }
        }
        let (list, left_out) = nearest(found, MAX_BLOCK_ENTITIES);
        let list = list
            .into_iter()
            .map(|(at, kind)| BlockEntity {
                at,
                kind: identifier(&kind.to_string()),
                details: Details::default(),
            })
            .collect();
        Listed { list, left_out }
    }
}

/// Calls `found` with the cells of `section` whose blocks have a block entity. A section whose
/// palette names none costs a look at its palette.
fn for_each_block_entity(section: &Section, mut found: impl FnMut(Cell)) {
    let has = |state: &BlockState| states::block_entity(*state).is_some();
    let states = &section.states;
    let cells = Cell::all().zip(states.storage.iter());
    match &states.palette {
        Palette::SingleValue(state) => {
            if has(state) {
                Cell::all().for_each(found);
            }
        }
        Palette::Linear(named) | Palette::Hashmap(named) => {
            let named: Vec<bool> = named.iter().map(has).collect();
            if named.contains(&true) {
                for (cell, index) in cells {
                    let index = usize::try_from(index).unwrap_or(usize::MAX);
                    if named.get(index) == Some(&true) {
                        found(cell);
                    }
                }
            }
        }
        Palette::Global => {
            for (cell, id) in cells {
                let state = u32::try_from(id)
                    .ok()
                    .and_then(|id| BlockState::try_from(id).ok());
                if state.as_ref().is_some_and(has) {
                    found(cell);
                }
            }
        }
    }
}
