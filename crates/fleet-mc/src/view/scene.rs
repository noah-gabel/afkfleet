//! The bot's world as the live view's encoder reads it: [`Surroundings`] (Plan.md P18.9).
//!
//! Nothing is kept here: every answer is read from azalea's own copy of the world at the moment
//! it's asked for. Where azalea is ahead of what may be told, [`Openings`] and the server's word
//! at azalea's guesses ([`Guesses`](super::guesses::Guesses)) lie over it.

use std::collections::HashMap;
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
use fleet_core::live_view::caps::{MAX_ENTITIES, MAX_ENTITY_NAME};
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
    /// What nobody could read leaves in doubt.
    pub(super) lost: Option<&'a LostBlocks>,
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

    /// Whether the chunk `at` may hold something made up beside what's open, or open it there:
    /// then it's missing.
    fn is_doubted(&self, at: ChunkPos) -> bool {
        self.openings.is_coming(at) || self.lost.is_some_and(|lost| lost.holds(at))
    }

    /// A chunk the bot knows, and in no doubt.
    fn chunk(&self, at: ChunkPos) -> Option<Arc<RwLock<Chunk>>> {
        let chunk = AzaleasChunkPos::new(at.x(), at.z());
        (!self.is_doubted(at))
            .then(|| self.blocks.chunks.get(&chunk))
            .flatten()
    }

    /// What `read` finds in a section of azalea's world; `None` where all of it is missing.
    fn in_section<T>(&self, at: SectionPos, read: impl FnOnce(&Section) -> T) -> Option<T> {
        if self.openings.of(at) == Some(Before::Unknown) {
            return None;
        }
        let lowest = self.blocks.chunks.min_y() >> 4;
        let index = usize::try_from(i64::from(at.y) - i64::from(lowest)).ok()?;
        let chunk = self.chunk(at.chunk)?;
        let chunk = chunk.read();
        chunk.sections.get(index).map(read)
    }

    /// The blocks of a section that azalea is ahead of, as they're told: what the server said
    /// where the bot only guesses, and what stood there where its word isn't whole, or `None`
    /// where nobody can say. What comes later counts.
    fn not_yet(&self, at: SectionPos) -> impl Iterator<Item = (Cell, Option<BlockState>)> {
        let said = (self.said.iter()).map(|(pos, state)| (block(*pos), Some(*state)));
        let said = said.filter(move |(pos, _)| SectionPos::holding(*pos) == at);
        let before = match self.openings.of(at) {
            Some(Before::Cells(cells)) => Some(cells),
            Some(Before::Unknown) | None => None,
        };
        let before = before.into_iter().flatten();
        said.map(|(pos, state)| (Cell::holding(pos), state))
            .chain(before.map(|(cell, (state, _))| (*cell, *state)))
    }

    /// The cells of a section whose blocks are told with a block entity; `None` where it's seen
    /// at once that there are none.
    fn with_block_entities(&self, at: SectionPos) -> Option<Vec<Cell>> {
        let now = self.in_section(at, with_block_entities)?;
        let has = |state: Option<_>| state.and_then(states::block_entity).is_some();
        let before: HashMap<Cell, bool> = self
            .not_yet(at)
            .map(|(cell, state)| (cell, has(state)))
            .collect();
        if before.is_empty() {
            return now;
        }
        let now = now.into_iter().flatten();
        let mut cells: Vec<_> = now.filter(|cell| !before.contains_key(cell)).collect();
        cells.extend(
            before
                .iter()
                .filter(|(_, has)| **has)
                .map(|(cell, _)| *cell),
        );
        Some(cells)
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
    fn named(&self, told: Entity, of: &Found, space: &OpenSpace<'_>) -> Entity {
        if of.kind == EntityKind::Player {
            return match self.world.get::<GameProfileComponent>(of.entity) {
                Some(profile) => told.named(&profile.name),
                None => told,
            };
        }
        match self.world.get::<CustomName>(of.entity).map(|name| &**name) {
            Some(Some(name)) => {
                space.reads_a_text();
                told.named(&render_within(name, MAX_ENTITY_NAME).text)
            }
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
        if self
            .in_section(at, |section| read_section(section, blocks))
            .is_some()
        {
            for (cell, state) in self.not_yet(at) {
                blocks.set(cell, state.map_or(Block::Missing, block_of));
            }
        }
    }

    fn block(&self, at: BlockPosition) -> Block {
        if self.is_doubted(ChunkPos::holding(at)) {
            return Block::Missing;
        }
        match self.openings.of(SectionPos::holding(at)) {
            Some(Before::Unknown) => return Block::Missing,
            Some(Before::Cells(cells)) => {
                if let Some((state, _)) = cells.get(&Cell::holding(at)) {
                    return state.map_or(Block::Missing, block_of);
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
        // azalea has whoever rides where they got in, which may be far from here.
        let riders = seats.keys().filter(|rider| **rider != self.bot);
        let around = space
            .chunks()
            .map(|at| AzaleasChunkPos::new(at.x(), at.z()))
            .filter_map(|at| self.blocks.entities_by_chunk.get(&at))
            .flatten()
            .filter(|entity| **entity != self.bot && !seats.contains_key(entity));
        let found = core::iter::once(&self.bot)
            .chain(riders)
            .chain(around)
            .take_while(|_| space.may_look_at_one())
            .filter_map(|entity| {
                let entity = *entity;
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
                self.named(
                    Entity::new(*found.id, kind, found.size, spot),
                    &found,
                    space,
                )
            })
            .collect();
        Listed { list, left_out }
    }

    fn block_entities(&self, space: &OpenSpace<'_>) -> Listed<BlockEntity> {
        space.block_entities(
            |at| self.with_block_entities(at),
            |at| {
                let Block::State(state) = self.block(at) else {
                    return None;
                };
                Some(BlockEntity {
                    at,
                    kind: identifier(&states::block_entity(state_of(state)?)?.to_string()),
                    details: Details::default(),
                })
            },
        )
    }
}

/// The cells of `section` whose blocks have a block entity; `None` where its palette names none.
fn with_block_entities(section: &Section) -> Option<Vec<Cell>> {
    let has = |state: &BlockState| states::block_entity(*state).is_some();
    let states = &section.states;
    let cells = Cell::all().zip(states.storage.iter());
    match &states.palette {
        Palette::SingleValue(state) => has(state).then(|| Cell::all().collect()),
        Palette::Linear(named) | Palette::Hashmap(named) => {
            let named: Vec<bool> = named.iter().map(has).collect();
            let has =
                |index| usize::try_from(index).is_ok_and(|index| named.get(index) == Some(&true));
            let cells = cells.filter(|(_, index)| has(*index)).map(|(cell, _)| cell);
            named.contains(&true).then(|| cells.collect())
        }
        Palette::Global => {
            let state = |id| BlockState::try_from(u32::try_from(id).ok()?).ok();
            let cells = cells.filter(|(_, id)| state(*id).as_ref().is_some_and(has));
            Some(cells.map(|(cell, _)| cell).collect())
        }
    }
}
