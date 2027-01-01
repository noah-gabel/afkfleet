//! The messages of a picture, and their bytes.
//!
//! # The bytes
//! A message is a kind (1 byte), the picture's number and the message's place in it (4 bytes
//! each, little-endian), then the kind's own part. Below, `var` is a LEB128 number, `int` a
//! zigzagged one, `n × …` a `var` that says how many follow, and `text` a `var` with its length
//! in bytes, then UTF-8.
//!
//! | Kind | Message | Its part |
//! |---|---|---|
//! | 1 | [`Begin`](Message::Begin) | version (1 byte), dimension, area |
//! | 2 | [`Enter`](Message::Enter) | dimension, area |
//! | 3 | [`Area`](Message::Area) | area |
//! | 4 | [`Names`](Message::Names) | n × name |
//! | 5 | [`Chunk`](Message::Chunk) | chunk, n × (height `int`, section) |
//! | 6 | [`ChunksGone`](Message::ChunksGone) | n × chunk |
//! | 7 | [`Changes`](Message::Changes) | n × (chunk, height `int`, cells) |
//! | 8 | [`Moves`](Message::Moves) | bot, flags (1 byte: 1 jumped, 2 whole), left out `var`, n × gone id `int`, n × entity, n × (id `int`, spot) |
//! | 9 | [`BlockEntities`](Message::BlockEntities) | left out `var`, n × gone block, n × (block, code, details) |
//! | from 128 on | a later release's | a reader that doesn't know it skips it |
//!
//! - **dimension:** its name `text`, at most 128 characters, its lowest section `int`, how many
//!   sections `var`. A name that is no whole identifier reads as `minecraft:unknown`
//! - **area:** the chunk in the middle, the radius (1 byte), the lowest section shown `int`, how
//!   many sections (1 byte)
//! - **chunk:** x `int`, z `int`; **block:** x `int`, y `int`, z `int`
//! - **name:** `text`, at most 256 bytes, n × box of 6 signed bytes in 1/32 of a block: the
//!   lowest corner's x, y, z, then the highest's. An empty one stands for what nobody could name,
//!   and one with a character other than `a-z 0-9 _ - . / : [ ] = ,` is read as an empty one:
//!   its code is taken, and its blocks are missing
//! - **code** (`var`): 0 missing, 1 air, 2 hidden, then the picture's names from 3 on, in the
//!   order they were told. Hidden is a block that no open side shows from where the bot is
//! - **section:** a `var`: 1, then the one code of every block; or 2 to 256, as many codes, and a
//!   byte a block saying which; or 0, and two bytes a block, little-endian, with its own code.
//!   Blocks run along x first, then z, then y
//! - **cells:** a `var`: 0, then the whole section; or how many blocks follow, each its cell
//!   (2 bytes, little-endian: y, z, x, four bits each) and its code, the cells rising
//! - **bot:** its id `int`, x, y, z (8 bytes each), yaw and pitch in degrees (4 bytes each), all
//!   little-endian decimals
//! - **entity:** id `int`, code of its kind, name `text` (empty for none), width and height `var`
//!   in 1/64 of a block, spot, details. The name is a server's text, at most 64 characters; its
//!   reader cleans it itself and takes what's left (none, if nothing is)
//! - **spot:** x, y, z `int` in 1/64 of a block, then body, head and pitch in 1/256 of a turn (1
//!   byte each)
//! - **details:** n × (tag 1 byte, how many bytes `var`, the bytes), the tags rising
//!
//! **A count, a length or a height past its bound is refused, and so is a form that isn't this
//! one;** a release that needs more raises the version. **What characters a text may hold is
//! never a reason to refuse it:** that can change from release to release, and a server picks
//! some of these texts, so that one name would keep an app from every picture.
//!
//! Each message is deflated alone, by whoever sends it.

use super::area::{Area, Cell, ChunkPos, Dimension, SectionPos};
use super::bytes::{Reader, Writer};
use super::caps::{
    FIRST_SKIPPABLE, MAX_BLOCK_ENTITIES, MAX_CHUNKS, MAX_ENTITIES, MAX_INFLATED,
    MAX_NAMES_A_MESSAGE, MAX_SECTIONS, VERSION,
};
use super::name::{Code, Name};
use super::section::Section;
use super::thing::{BlockEntity, Bot, Entity, Moved, put_block, read_block};
use super::{FormError, Part};
use crate::script::BlockPosition;

/// The most sections in a picture, and so in one message.
const ALL_SECTIONS: usize = MAX_CHUNKS * MAX_SECTIONS as usize;

/// One thing a picture is told. **Each carries values, never steps:** what a place or a thing is
/// now, so telling one twice changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// A picture begins: nothing told before it counts any more, names included.
    Begin {
        /// The dimension it shows.
        dimension: Dimension,
        /// What part of it.
        area: Area,
    },
    /// The bot is in another dimension, or in another world of the same name: every chunk is
    /// missing and nothing else is there until it's told. The names stay.
    Enter {
        /// The dimension it's in now.
        dimension: Dimension,
        /// What part of it is shown.
        area: Area,
    },
    /// Another part of the dimension is shown: the chunks outside are missing, and all of them
    /// where the heights changed.
    Area(Area),
    /// What the picture's next codes stand for, in order.
    Names(Vec<Name>),
    /// A chunk, whole: the sections that hold more than air, the lowest first. Every other
    /// section that is shown is air. A hidden one isn't: it's told as hidden.
    Chunk {
        /// Which chunk.
        at: ChunkPos,
        /// Its sections by their height.
        sections: Vec<(i32, Section)>,
    },
    /// These chunks aren't there any more: missing, which is not air.
    ChunksGone(Vec<ChunkPos>),
    /// Blocks that changed in chunks told before, came to light there or are hidden now.
    Changes(Vec<Change>),
    /// The bot, and the entities that came, went or moved.
    Moves(Moves),
    /// The block entities that came, went or changed.
    BlockEntities(BlockEntities),
    /// A message of a later release that a reader may skip.
    Skipped {
        /// Its kind, from [`FIRST_SKIPPABLE`] on.
        kind: u8,
    },
}

/// What changed in one section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Which section.
    pub at: SectionPos,
    /// What's in it now.
    pub now: Changed,
}

/// A section's blocks after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// All of them.
    Whole(Section),
    /// Those that changed, at least one, their cells rising.
    Cells(Vec<(Cell, Code)>),
}

/// The bot, and the entities that came, went or moved.
#[derive(Debug, Clone, PartialEq)]
pub struct Moves {
    /// The bot, always.
    pub bot: Bot,
    /// The bot was put where it is, by its server or by coming into this world: the camera is
    /// set there and doesn't glide.
    pub jumped: bool,
    /// Every chunk that's there has been told in this picture, and the agent has looked at all
    /// that's open around the bot. An app that already shows an older picture may keep it until
    /// then.
    pub whole: bool,
    /// How many entities are to be seen from where the bot is beyond the ones a picture holds.
    /// One that's hidden isn't counted.
    pub left_out: u32,
    /// The entities that aren't there any more.
    pub gone: Vec<i32>,
    /// Entities that are new, or that differ in more than their place.
    pub seen: Vec<Entity<Code>>,
    /// Entities that did nothing but move.
    pub moved: Vec<Moved>,
}

/// The block entities that came, went or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntities {
    /// How many are to be seen beyond the ones a picture holds, as for entities.
    pub left_out: u32,
    /// The blocks that have none any more.
    pub gone: Vec<BlockPosition>,
    /// Those that are new or changed.
    pub seen: Vec<BlockEntity<Code>>,
}

/// A message and its place: the picture's number, and how many messages of it went before. A
/// viewer takes a message only if it's the next of the picture it follows.
#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    /// The picture's number. It says nothing but which picture: a later one's may be lower.
    pub picture: u32,
    /// The message's place in the picture; [`Message::Begin`] has 0.
    pub place: u32,
    /// The message.
    pub message: Message,
}

const JUMPED: u8 = 1;
const WHOLE: u8 = 2;

impl Packet {
    /// The packet's bytes, not yet deflated.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.byte(self.message.kind());
        out.bytes(&self.picture.to_le_bytes());
        out.bytes(&self.place.to_le_bytes());
        self.message.put(&mut out);
        out.into_bytes()
    }

    /// Reads a packet from its inflated bytes. **Any bytes give a packet or an error,** and what
    /// it holds in memory is bounded by how many there are.
    ///
    /// # Errors
    /// [`FormError`], for bytes that aren't exactly one message of this form.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormError> {
        if bytes.len() > MAX_INFLATED {
            return Err(FormError::TooLong { bytes: bytes.len() });
        }
        let mut from = Reader::new(bytes);
        let kind = from.byte()?;
        let picture = u32::from_le_bytes(from.array()?);
        let place = u32::from_le_bytes(from.array()?);
        let message = Message::read(kind, &mut from)?;
        Ok(Self {
            picture,
            place,
            message,
        })
    }
}

impl Message {
    const fn kind(&self) -> u8 {
        match self {
            Self::Begin { .. } => 1,
            Self::Enter { .. } => 2,
            Self::Area(_) => 3,
            Self::Names(_) => 4,
            Self::Chunk { .. } => 5,
            Self::ChunksGone(_) => 6,
            Self::Changes(_) => 7,
            Self::Moves(_) => 8,
            Self::BlockEntities(_) => 9,
            Self::Skipped { kind } => *kind,
        }
    }

    fn put(&self, out: &mut Writer) {
        match self {
            Self::Begin { dimension, area } => {
                out.byte(VERSION);
                dimension.put(out);
                area.put(out);
            }
            Self::Enter { dimension, area } => {
                dimension.put(out);
                area.put(out);
            }
            Self::Area(area) => area.put(out),
            Self::Names(names) => {
                out.count(names.len());
                for name in names {
                    name.put(out);
                }
            }
            Self::Chunk { at, sections } => {
                at.put(out);
                out.count(sections.len());
                for (y, section) in sections {
                    out.signed(*y);
                    section.put(out);
                }
            }
            Self::ChunksGone(chunks) => {
                out.count(chunks.len());
                for at in chunks {
                    at.put(out);
                }
            }
            Self::Changes(changes) => {
                out.count(changes.len());
                for change in changes {
                    change.put(out);
                }
            }
            Self::Moves(moves) => moves.put(out),
            Self::BlockEntities(them) => them.put(out),
            Self::Skipped { .. } => {}
        }
    }

    /// The message of this kind, to the last byte.
    fn read(kind: u8, from: &mut Reader<'_>) -> Result<Self, FormError> {
        let message = match kind {
            1 => {
                let version = from.byte()?;
                if version != VERSION {
                    return Err(FormError::OtherVersion { version });
                }
                Self::Begin {
                    dimension: Dimension::read(from)?,
                    area: Area::read(from)?,
                }
            }
            2 => Self::Enter {
                dimension: Dimension::read(from)?,
                area: Area::read(from)?,
            },
            3 => Self::Area(Area::read(from)?),
            4 => Self::Names(from.list(Part::Name, MAX_NAMES_A_MESSAGE, 2, Name::read)?),
            5 => {
                let at = ChunkPos::read(from)?;
                let most = usize::from(MAX_SECTIONS);
                let sections = from.list(Part::Section, most, 3, |from| {
                    Ok((from.signed()?, Section::read(from)?))
                })?;
                if !sections.is_sorted_by(|(one, _), (next, _)| one < next) {
                    return Err(FormError::NotAllowed { part: Part::Chunk });
                }
                Self::Chunk { at, sections }
            }
            6 => Self::ChunksGone(from.list(Part::Chunk, MAX_CHUNKS, 2, ChunkPos::read)?),
            7 => Self::Changes(from.list(Part::Section, ALL_SECTIONS, 6, Change::read)?),
            8 => Self::Moves(Moves::read(from)?),
            9 => Self::BlockEntities(BlockEntities::read(from)?),
            kind if kind >= FIRST_SKIPPABLE => return Ok(Self::Skipped { kind }),
            kind => return Err(FormError::UnknownKind { kind }),
        };
        from.end()?;
        Ok(message)
    }
}

impl Change {
    pub(super) fn put(&self, out: &mut Writer) {
        self.at.chunk.put(out);
        out.signed(self.at.y);
        match &self.now {
            Changed::Whole(section) => {
                out.count(0);
                section.put(out);
            }
            Changed::Cells(cells) => {
                out.count(cells.len());
                for (cell, code) in cells {
                    out.bytes(&cell.get().to_le_bytes());
                    code.put(out);
                }
            }
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let at = SectionPos {
            chunk: ChunkPos::read(from)?,
            y: from.signed()?,
        };
        let refused = FormError::NotAllowed { part: Part::Cell };
        let cells = from.list(Part::Cell, Cell::COUNT, 3, |from| {
            let cell = Cell::new(u16::from_le_bytes(from.array()?)).ok_or(refused)?;
            Ok((cell, Code::read(from)?))
        })?;
        if !cells.is_sorted_by(|(one, _), (next, _)| one < next) {
            return Err(refused);
        }
        let now = if cells.is_empty() {
            Changed::Whole(Section::read(from)?)
        } else {
            Changed::Cells(cells)
        };
        Ok(Self { at, now })
    }
}

impl Moves {
    fn put(&self, out: &mut Writer) {
        self.bot.put(out);
        let jumped = if self.jumped { JUMPED } else { 0 };
        let whole = if self.whole { WHOLE } else { 0 };
        out.byte(jumped | whole);
        out.var(self.left_out);
        out.count(self.gone.len());
        for id in &self.gone {
            out.signed(*id);
        }
        out.count(self.seen.len());
        for entity in &self.seen {
            entity.put(out);
        }
        out.count(self.moved.len());
        for moved in &self.moved {
            moved.put(out);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let bot = Bot::read(from)?;
        let flags = from.byte()?;
        if flags & !(JUMPED | WHOLE) != 0 {
            return Err(FormError::NotAllowed { part: Part::Flags });
        }
        Ok(Self {
            bot,
            jumped: flags & JUMPED != 0,
            whole: flags & WHOLE != 0,
            left_out: from.var()?,
            gone: from.list(Part::Entity, MAX_ENTITIES, 1, Reader::signed)?,
            // An id, a kind, no name, two sizes, a spot of 6 bytes and no details.
            seen: from.list(Part::Entity, MAX_ENTITIES, 12, Entity::read)?,
            moved: from.list(Part::Entity, MAX_ENTITIES, 7, Moved::read)?,
        })
    }
}

impl BlockEntities {
    fn put(&self, out: &mut Writer) {
        out.var(self.left_out);
        out.count(self.gone.len());
        for at in &self.gone {
            put_block(*at, out);
        }
        out.count(self.seen.len());
        for one in &self.seen {
            one.put(out);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        Ok(Self {
            left_out: from.var()?,
            gone: from.list(Part::BlockEntity, MAX_BLOCK_ENTITIES, 3, read_block)?,
            seen: from.list(Part::BlockEntity, MAX_BLOCK_ENTITIES, 5, BlockEntity::read)?,
        })
    }
}
