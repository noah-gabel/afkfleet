//! The live view: the blocks and entities around a bot, as they travel from its agent to the app
//! that draws them (Plan.md P18.9; ADR-0076; spike S3).
//!
//! - An [`Encoder`] sits where the bot's world is. It reads the world through a [`Scene`] only
//!   when a message is made, and remembers which blocks changed and what it told.
//! - What it tells is a **picture**: a [`Message::Begin`], then messages in order, each with the
//!   picture's number and its own place in it ([`Packet`]). Nobody between the agent and the app
//!   reads them.
//! - A [`Viewer`] takes them. It follows a picture from its beginning, and one that joins late or
//!   misses a message ignores everything until the next begins. A new picture is one for
//!   everyone, and [`caps::PICTURE_EVERY`] bounds how often.
//! - **Late, never wrong.** A message carries values, never steps; a name counts as told only
//!   once its message went out; what isn't known is missing, which is never the same as air; and
//!   at a bound the rest waits or is counted as left out.
//! - **Only what a player could see** (ADR-0076, F10): from where the bot stands, or under open
//!   sky. What no open side shows travels as one mark, [`Code::HIDDEN`]: neither a cave nobody
//!   found nor a fake ore of a server's anti-xray is ever told, and no mob or chest in there is
//!   counted. What's open is the agent's to find: `space` does.
//! - Everything a server can make large has a bound in [`caps`], and the bytes a second are held
//!   by a [`ByteBudget`].
//!
//! It's pure: deflating and inflating are the agent's and the client's, and the time is handed
//! in. A [`Viewer`] is the reference for the app's own reader, and what tests of the whole way
//! compare the world with. Every text here that a Minecraft server chose is cleaned and bounded
//! (security rule 7). No `Debug` of an [`Encoder`], a [`Viewer`] or a [`Draft`] prints a part of
//! the world: where a bot stands is only for who manages it (ADR-0063). A decoded [`Message`]'s
//! does, so whoever holds one never logs it.

mod area;
mod ask;
mod budget;
mod bytes;
pub mod caps;
mod encoder;
mod message;
mod name;
mod section;
mod space;
#[cfg(test)]
mod tests;
mod thing;
mod viewer;

pub use area::{Area, Cell, ChunkPos, Dimension, Radius, SectionPos};
pub use ask::{Fate, ViewAsk};
pub use budget::ByteBudget;
pub use encoder::{Draft, Encoder, Listed, OpenSpace, Scene, Ticket};
pub use message::{BlockEntities, Change, Changed, Message, Moves, Packet};
pub use name::{Code, Name, NameError, OutlineBox};
pub use section::{Block, Blocks, Section, StateId};
pub use thing::{Angle, BlockEntity, Bot, DetailError, Details, Entity, Moved, Spot};
pub use viewer::{Seen, Standing, Viewer};

/// A part of a message, for a [`FormError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// A whole number.
    Number,
    /// The dimension's name or height.
    Dimension,
    /// The part of the dimension that is shown.
    Area,
    /// A name.
    Name,
    /// A box of an outline.
    OutlineBox,
    /// A code that no name was told for.
    Code,
    /// A chunk.
    Chunk,
    /// A section.
    Section,
    /// A cell of a section.
    Cell,
    /// The bot's position or its look.
    Position,
    /// The flags of a message of positions.
    Flags,
    /// An entity.
    Entity,
    /// A block entity.
    BlockEntity,
    /// An entity's name.
    Text,
    /// An open place.
    Details,
}

/// Why bytes are no message of the live view, or one that doesn't fit the picture. It never holds
/// any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FormError {
    /// The message is longer than [`caps::MAX_INFLATED`].
    #[error("the message has {bytes} bytes; the limit is {max}", max = caps::MAX_INFLATED)]
    TooLong {
        /// Its length.
        bytes: usize,
    },
    /// The message ends before its last part, or claims more of a part than its bytes can hold.
    #[error("the message ends early")]
    CutShort,
    /// The message goes on behind its last part.
    #[error("{bytes} bytes are left behind the message")]
    LeftOver {
        /// How many.
        bytes: usize,
    },
    /// The picture is of another release's form.
    #[error("the picture has version {version} of the form; this is {own}", own = caps::VERSION)]
    OtherVersion {
        /// Its version.
        version: u8,
    },
    /// A kind of message this release doesn't know and may not skip.
    #[error("message kind {kind} is unknown")]
    UnknownKind {
        /// The kind.
        kind: u8,
    },
    /// There are more of a part than its bound allows.
    #[error("{count} of {part:?} are too many")]
    TooMany {
        /// Which part.
        part: Part,
        /// How many the message claims.
        count: u32,
    },
    /// A part has a value its form doesn't allow.
    #[error("a value of {part:?} isn't allowed")]
    NotAllowed {
        /// Which part.
        part: Part,
    },
    /// A part names something the picture doesn't have.
    #[error("a value of {part:?} doesn't fit the picture")]
    DoesNotFit {
        /// Which part.
        part: Part,
    },
}
