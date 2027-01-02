//! The live view's bounds, each with its reason (S3, "Caps"; ADR-0076).
//!
//! What a Minecraft server sends decides how much there is to tell, so everything it can grow
//! has a bound here. **At a bound the view is late, never wrong:** what doesn't fit waits, or is
//! counted as left out.

use core::time::Duration;

/// The version of the form, at the start of every picture. It changes when an older reader
/// would show something wrong; what a reader may skip doesn't change it
/// ([`FIRST_SKIPPABLE`]).
pub const VERSION: u8 = 1;

/// The first kind of message a reader may skip when it doesn't know it: it only adds to the
/// picture, as an animation does. A lower kind it doesn't know is an error.
pub const FIRST_SKIPPABLE: u8 = 0x80;

/// The most chunks in a picture: two to every side of the bot's, 5×5.
pub const MAX_CHUNKS: usize = 25;

/// The most sections of a chunk in a picture: an overworld's whole height. A higher world is
/// shown around the bot.
pub const MAX_SECTIONS: u8 = 24;

/// The largest message on its way to the app, deflated. The server's socket and the app hold
/// one in memory whole.
pub const MAX_MESSAGE: usize = 256 * 1024;

/// The largest message before it's deflated and after it's inflated: whoever inflates stops
/// there. A chunk whose every block differs takes 197 KB. It's 1 KiB below [`MAX_MESSAGE`]
/// because deflating adds a few bytes to what it can't make smaller: so **a message is never too
/// large to be sent, whatever a server does.**
pub const MAX_INFLATED: usize = MAX_MESSAGE - 1024;

/// The most names in a picture. Minecraft 26.4.1 has 37,840 block states and fewer than 300
/// kinds of entities and block entities, so vanilla never gets there; with the three marks it
/// stays below 65,536, so that a block takes two bytes at most. A state past it is told as
/// missing.
pub const MAX_NAMES: usize = 48 * 1024;

/// The most names in one message: at their largest they take 182 KB.
pub const MAX_NAMES_A_MESSAGE: usize = 512;

/// The longest name, in characters, all of them ASCII. The longest of vanilla's, a chiseled
/// bookshelf's with its seven properties, has about 180.
pub const MAX_NAME: usize = 256;

/// The most boxes of a block's outline. Vanilla's stairs, fences and walls take one to five; an
/// outline of more is told as the one box around them.
pub const MAX_BOXES: usize = 16;

/// The most entities in a picture, the nearest first: a large farm's animals and the items they
/// drop. The rest are counted.
pub const MAX_ENTITIES: usize = 512;

/// The most block entities in a picture, the nearest first: a storage hall's chests and signs.
/// The rest are counted as far as one look finds them ([`WORK_A_LOOK`]), from the bot outwards:
/// about 190 sections with any.
pub const MAX_BLOCK_ENTITIES: usize = 2048;

/// The longest name of an entity, in characters. A player's has 16; what a server writes over a
/// mob can be longer, and a label over a box has no room for more.
pub const MAX_ENTITY_NAME: usize = 64;

/// The most bytes in one entity's or block entity's open place: a sign's eight lines, a banner's
/// 16 layers or six pieces of equipment fit.
pub const MAX_DETAIL_BYTES: usize = 1024;

/// The most entries in one open place.
pub const MAX_DETAILS: usize = 16;

/// A section with this many changed blocks waiting is sent whole, and no more of its changes are
/// kept. It's about where that's the smaller of the two, deflated: a cave net that opens in one
/// go is 65 KB this way, and 177 KB with four times as many.
pub const WHOLE_SECTION: usize = 256;

/// The most messages an [`Encoder`](super::Encoder) makes before it hears whether the first of
/// them went out. It's what is made again after a loss, and enough for a first picture's 25
/// chunks to need no more than a few rounds.
pub const MAX_IN_FLIGHT: usize = 8;

/// The shortest time between two messages of single blocks. S3 measured 20 a second at almost
/// twice the bytes of 4.
pub const CHANGES_EVERY: Duration = Duration::from_millis(250);

/// How long the viewers keep what they had of a place that closed: a block that was open is
/// rock now, a door of stone is shut. From the moment it closes nothing of what happens behind
/// it is told; it's taken from them only after this. So a piston that opens and closes a hall
/// all the time costs no bytes, and the hall is hidden once it stays closed.
pub const HIDE_AFTER: Duration = Duration::from_secs(5);

/// How long the chunks of a picture wait for the agent to find all that's open around the bot,
/// so that none is told twice. Where a server changes so much all the time that it never is,
/// they're told as far as it was found.
pub const FOUND_WITHIN: Duration = Duration::from_secs(1);

/// The shortest time between two messages of positions; the app glides between them (S3).
pub const MOVES_EVERY: Duration = Duration::from_millis(200);

/// The shortest time between two messages of block entities, which seldom change. The block
/// itself is told with the changes.
pub const BLOCK_ENTITIES_EVERY: Duration = Duration::from_secs(1);

/// After this long without a message of positions the bot's is told again, changed or not: a
/// viewer that lost the last message before a silence learns it from the next one's place.
pub const HEARTBEAT: Duration = Duration::from_secs(5);

/// The shortest time between the beginnings of two pictures. A viewer that joins or falls behind
/// asks for one, and everyone pays for it. It begins later while the last one isn't whole
/// ([`WHOLE_WITHIN`]).
pub const PICTURE_EVERY: Duration = Duration::from_secs(5);

/// How long a picture that's asked for waits for the last one to be whole, counted from that
/// one's beginning. Without it, one viewer that falls behind all the time would keep everyone
/// else from ever seeing more than 5 seconds bring. In this time the budget carries 2.4 MB, 20
/// of S3's largest first pictures; a place that isn't whole by then may never be, because its
/// server changes it all the time or the bot flies on, and whoever joined waits no longer.
pub const WHOLE_WITHIN: Duration = Duration::from_secs(30);

/// How many bytes a second one watched bot may send, deflated: S3's busy farm needs about 5 KB.
pub const BYTES_A_SECOND: u32 = 64 * 1024;

/// How many bytes one watched bot may send at once, deflated: four of S3's largest first
/// pictures (113 KB).
pub const BURST: u32 = 512 * 1024;

/// What the smallest message costs of the budget. A flat chunk deflates to about 100 bytes, and
/// reading and deflating it costs the agent what any other does: so this bounds how many
/// messages a server can cause, to 64 a second.
pub const LEAST_COST: u32 = 1024;

/// The most parts of the open space one search for it comes to, the nearest first; what's behind
/// them counts as closed. A part is what a way through one section connects. A surface and a
/// cave net of 25 chunks have 250, so only a world made for it has more.
pub const MOST_PARTS: usize = 8 * 1024;

/// How much work a second watching one bot may be, in units of 0.5 to 0.8 µs on the PC they were
/// measured on (ADR-0076). The bot plays on the same thread, all bots share the machine's
/// processors, and what there is to look at is the server's choice. Past it nothing of blocks
/// or entities is told until there's time to see what's still open.
pub const WORK_A_SECOND: u32 = 8_000;

/// How much work watching one bot may be at once: a first picture takes about 11,000 units, and one
/// of a cave net up to twice as many, so that its last chunks come a second later.
pub const WORK_AT_ONCE: u32 = 12_000;

/// How much of a second's work looking at the entities may be. Five times a second a crowd with a
/// text over everyone would take more than all of it, and nothing else ever got a turn. So such a
/// crowd is looked at less often, every 0.4 to 0.8 s.
pub const WORK_FOR_MOVES: u32 = WORK_A_SECOND / 2;

/// How much work telling may take on in debt: what one message tells, and one of names before it.
pub const WORK_IN_DEBT: u32 = 2 * WORK_A_LOOK;

/// How much work looking at the world for one message may be, and as much again for telling what
/// was found: so no message holds up the bot's own ticks for long.
pub const WORK_A_LOOK: u32 = 1_500;

const _: () = {
    // Deflate's stored blocks add 5 bytes to every 65,535, and a zlib frame 6 more.
    assert!(MAX_INFLATED + 5 * (MAX_INFLATED / 65_535 + 1) + 6 <= MAX_MESSAGE);
    // The three marks and every name fit into two bytes.
    assert!(MAX_NAMES + 3 <= 65_536);
};
