//! [`Viewer`]: puts a picture together from its messages. The app's own reader, in TypeScript,
//! follows the same rules; this one is what tests compare a world with.

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

use super::area::{Area, Cell, ChunkPos, Dimension, SectionPos};
use super::caps::{MAX_BLOCK_ENTITIES, MAX_ENTITIES, MAX_NAMES};
use super::message::{BlockEntities, Change, Changed, Message, Moves, Packet};
use super::name::{Code, Name};
use super::section::Section;
use super::thing::{BlockEntity, Bot, Entity};
use super::{FormError, Part};
use crate::script::BlockPosition;

/// Whether a [`Viewer`] has what the agent told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It joined, and no picture has begun since.
    Waiting,
    /// It took every message of its picture so far.
    Following,
    /// It missed a message, or couldn't read one: what it has is out of date, and it ignores
    /// everything until the next picture begins. Whoever holds it asks for one.
    Behind,
}

/// What a [`Viewer`] has at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen<'a> {
    /// It doesn't know what's there: never to be drawn as air.
    Missing,
    /// Air.
    Air,
    /// Rock, or whatever else the bot's own surroundings don't show. What's there wasn't told.
    Hidden,
    /// This block.
    Block(&'a Name),
}

/// A picture, put together from its messages.
///
/// It holds no more than one picture's bounds allow, whatever it's given.
pub struct Viewer {
    standing: Standing,
    picture: u32,
    /// The place of the message it needs next.
    next: u32,
    dimension: Option<Dimension>,
    area: Option<Area>,
    names: Vec<Name>,
    /// The chunks it has. A section that's shown and isn't there is air.
    chunks: BTreeMap<ChunkPos, BTreeMap<i32, Section>>,
    moves: Option<Told>,
    entities: BTreeMap<i32, Entity<Code>>,
    block_entities: BTreeMap<(i32, i32, i32), BlockEntity<Code>>,
    block_entities_left_out: u32,
}

/// What the last message of positions told beside its lists.
#[derive(Clone, Copy)]
struct Told {
    bot: Bot,
    jumped: bool,
    whole: bool,
    left_out: u32,
}

impl Default for Viewer {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Viewer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Viewer")
            .field("standing", &self.standing)
            .field("picture", &self.picture)
            .field("next", &self.next)
            .field("chunks", &self.chunks.len())
            .field("entities", &self.entities.len())
            .finish_non_exhaustive()
    }
}

/// Which keys there are once those that are `gone` left `held` and those that are `seen` came.
fn after<K: Ord + Copy, V>(
    held: &BTreeMap<K, V>,
    gone: impl Iterator<Item = K>,
    seen: impl Iterator<Item = K>,
) -> BTreeSet<K> {
    let mut after: BTreeSet<K> = held.keys().copied().collect();
    for key in gone {
        after.remove(&key);
    }
    after.extend(seen);
    after
}

const fn misfit(part: Part) -> FormError {
    FormError::DoesNotFit { part }
}

impl Viewer {
    /// A viewer that joins now.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            standing: Standing::Waiting,
            picture: 0,
            next: 0,
            dimension: None,
            area: None,
            names: Vec::new(),
            chunks: BTreeMap::new(),
            moves: None,
            entities: BTreeMap::new(),
            block_entities: BTreeMap::new(),
            block_entities_left_out: 0,
        }
    }

    /// Takes a message's inflated bytes and returns where that leaves the viewer.
    ///
    /// # Errors
    /// [`FormError`] for bytes that are no message, or one that doesn't fit the picture. A viewer
    /// that followed is behind then, and has what it had: nothing of a refused message is taken.
    pub fn take(&mut self, bytes: &[u8]) -> Result<Standing, FormError> {
        let taken = Packet::decode(bytes).and_then(|packet| self.apply(packet));
        if taken.is_err() && self.standing == Standing::Following {
            self.standing = Standing::Behind;
        }
        taken.map(|()| self.standing)
    }

    fn apply(&mut self, packet: Packet) -> Result<(), FormError> {
        let Packet {
            picture,
            place,
            message,
        } = packet;
        if let Message::Begin { dimension, area } = message {
            *self = Self {
                standing: Standing::Following,
                picture,
                next: place.wrapping_add(1),
                dimension: Some(dimension),
                area: Some(area),
                ..Self::new()
            };
            return Ok(());
        }
        if self.standing != Standing::Following {
            return Ok(());
        }
        if picture != self.picture || place != self.next {
            self.standing = Standing::Behind;
            return Ok(());
        }
        self.next = place.wrapping_add(1);
        match message {
            Message::Begin { .. } | Message::Skipped { .. } => {}
            Message::Enter { dimension, area } => {
                self.dimension = Some(dimension);
                self.area = Some(area);
                self.chunks.clear();
                self.moves = None;
                self.entities.clear();
                self.block_entities.clear();
                self.block_entities_left_out = 0;
            }
            Message::Area(area) => {
                let same = self.area.is_some_and(|before| before.same_heights(&area));
                self.chunks.retain(|at, _| same && area.has_chunk(*at));
                self.area = Some(area);
            }
            Message::Names(names) => {
                if self.names.len() + names.len() > MAX_NAMES {
                    return Err(misfit(Part::Name));
                }
                self.names.extend(names);
            }
            Message::Chunk { at, sections } => {
                let shown = |y: i32| {
                    let at = SectionPos { chunk: at, y };
                    self.area.is_some_and(|area| area.has_section(at))
                };
                if !self.area.is_some_and(|area| area.has_chunk(at))
                    || !sections.iter().all(|(y, _)| shown(*y))
                {
                    return Err(misfit(Part::Chunk));
                }
                for (_, section) in &sections {
                    self.knows(section.highest())?;
                }
                self.chunks.insert(at, sections.into_iter().collect());
            }
            Message::ChunksGone(gone) => {
                for at in gone {
                    self.chunks.remove(&at);
                }
            }
            Message::Changes(changes) => {
                for change in &changes {
                    self.fits(change)?;
                }
                for change in changes {
                    self.change(change.at, change.now);
                }
            }
            Message::Moves(moves) => self.take_moves(moves)?,
            Message::BlockEntities(them) => self.take_block_entities(them)?,
        }
        Ok(())
    }

    /// Whether the picture named this code.
    fn knows(&self, code: Code) -> Result<(), FormError> {
        match code.name() {
            Some(index) if index >= self.names.len() => Err(misfit(Part::Code)),
            _ => Ok(()),
        }
    }

    /// Whether a change is one of a section the picture has, in codes it named.
    fn fits(&self, change: &Change) -> Result<(), FormError> {
        self.knows(match &change.now {
            Changed::Whole(section) => section.highest(),
            Changed::Cells(cells) => {
                let codes = cells.iter().map(|(_, code)| *code);
                codes.max().unwrap_or(Code::MISSING)
            }
        })?;
        let shown = self.area.is_some_and(|area| area.has_section(change.at));
        if shown && self.chunks.contains_key(&change.at.chunk) {
            Ok(())
        } else {
            Err(misfit(Part::Section))
        }
    }

    fn change(&mut self, at: SectionPos, now: Changed) {
        let Some(chunk) = self.chunks.get_mut(&at.chunk) else {
            return;
        };
        let section = match now {
            Changed::Whole(section) => section,
            Changed::Cells(cells) => match chunk.get(&at.y) {
                Some(before) => before.with(&cells),
                None => Section::filled(Code::AIR).with(&cells),
            },
        };
        chunk.insert(at.y, section);
    }

    fn take_moves(&mut self, moves: Moves) -> Result<(), FormError> {
        for entity in &moves.seen {
            self.knows(*entity.kind())?;
        }
        let after = after(
            &self.entities,
            moves.gone.iter().copied(),
            moves.seen.iter().map(Entity::id),
        );
        let known = moves.moved.iter().all(|one| after.contains(&one.id));
        if after.len() > MAX_ENTITIES || !known {
            return Err(misfit(Part::Entity));
        }

        self.entities.retain(|id, _| after.contains(id));
        for entity in moves.seen {
            self.entities.insert(entity.id(), entity);
        }
        for moved in &moves.moved {
            if let Some(known) = self.entities.get_mut(&moved.id) {
                known.move_to(moved.spot);
            }
        }
        self.moves = Some(Told {
            bot: moves.bot,
            jumped: moves.jumped,
            whole: moves.whole,
            left_out: moves.left_out,
        });
        Ok(())
    }

    fn take_block_entities(&mut self, them: BlockEntities) -> Result<(), FormError> {
        for one in &them.seen {
            self.knows(one.kind)?;
        }
        let place = |at: BlockPosition| (at.x, at.y, at.z);
        let after = after(
            &self.block_entities,
            them.gone.iter().copied().map(place),
            them.seen.iter().map(|one| place(one.at)),
        );
        if after.len() > MAX_BLOCK_ENTITIES {
            return Err(misfit(Part::BlockEntity));
        }

        self.block_entities.retain(|at, _| after.contains(at));
        for one in them.seen {
            self.block_entities.insert(place(one.at), one);
        }
        self.block_entities_left_out = them.left_out;
        Ok(())
    }

    /// Whether it has what the agent told. Whatever it returns below counts only while it's
    /// [`Standing::Following`]; behind, it's the last thing known.
    #[must_use]
    pub const fn standing(&self) -> Standing {
        self.standing
    }

    /// The dimension the picture shows.
    #[must_use]
    pub const fn dimension(&self) -> Option<&Dimension> {
        self.dimension.as_ref()
    }

    /// What part of it.
    #[must_use]
    pub const fn area(&self) -> Option<Area> {
        self.area
    }

    /// Whether it has this chunk.
    #[must_use]
    pub fn has_chunk(&self, at: ChunkPos) -> bool {
        self.chunks.contains_key(&at)
    }

    /// What it has at a block's place.
    #[must_use]
    pub fn block(&self, at: BlockPosition) -> Seen<'_> {
        let section = SectionPos::holding(at);
        let shown = self.area.is_some_and(|area| area.has_section(section));
        let Some(chunk) = self.chunks.get(&section.chunk).filter(|_| shown) else {
            return Seen::Missing;
        };
        match chunk
            .get(&section.y)
            .map(|found| found.code(Cell::holding(at)))
        {
            None | Some(Code::AIR) => Seen::Air,
            Some(Code::HIDDEN) => Seen::Hidden,
            Some(code) => self.name(code).map_or(Seen::Missing, Seen::Block),
        }
    }

    /// What a code of this picture stands for: a block's or a kind's name.
    #[must_use]
    pub fn name(&self, code: Code) -> Option<&Name> {
        let name = self.names.get(code.name()?)?;
        (!name.is_unknown()).then_some(name)
    }

    /// The bot, once it was told.
    #[must_use]
    pub fn bot(&self) -> Option<Bot> {
        self.moves.map(|told| told.bot)
    }

    /// Whether the last message put the bot where it is, so that the camera doesn't glide.
    #[must_use]
    pub fn jumped(&self) -> bool {
        self.moves.is_some_and(|told| told.jumped)
    }

    /// Whether every chunk that's there was told.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.moves.is_some_and(|told| told.whole)
    }

    /// The entities, by Minecraft's number.
    pub fn entities(&self) -> impl Iterator<Item = &Entity<Code>> {
        self.entities.values()
    }

    /// The block entities.
    pub fn block_entities(&self) -> impl Iterator<Item = &BlockEntity<Code>> {
        self.block_entities.values()
    }

    /// How many entities and how many block entities are there beyond the ones it has.
    #[must_use]
    pub fn left_out(&self) -> (u32, u32) {
        let entities = self.moves.map_or(0, |told| told.left_out);
        (entities, self.block_entities_left_out)
    }
}
