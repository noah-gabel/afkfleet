//! What a packet nobody could read leaves in doubt, whether or not anybody watches then
//! (Plan.md P18.9; ADR-0080, R3).
//!
//! Nothing says what such a packet held. One with blocks may have told what's truly behind a
//! block that went, where the bot's world still has what a server with anti-xray made up. One
//! about an entity's looks may have said that it's invisible. The bot's world looks the same an
//! hour later, so the doubt must last as long as what it's about: [`LostBlocks`] on the bot, and
//! [`LostLooks`] on each entity it knew.
//!
//! - **Every chunk the bot has is in doubt then,** whatever opened or closed in it before or
//!   does later: the packet may have told of the opening too. So nothing has to be known of it
//!   but that it came, and no way of a block or a chunk leads out of the doubt but one.
//! - **A chunk in doubt is missing** until the server sends it again; whoever is, is left out
//!   until their looks are told again or they leave.
//! - **A single chunk is in doubt where the bot's world isn't what the server said last.** azalea
//!   takes a frame's packets by their kind: what takes a chunk or the world away, then the
//!   chunks, then the blocks. Where the server said it in another order the world is wrong, and
//!   so it is where a chunk comes that azalea can't store and the old one stays.
//!
//! A bot with nothing in doubt has none of both, and a frame of it costs a look at its packets'
//! kinds. Packets nobody can read are rare: what's known of them are texts.
//!
//! A bot that stands still gets no chunk again, so its view may lack them until it reconnects.
//! Nothing in the view says so, but the log does ([`warn_once`]).

use std::collections::BTreeSet;
use std::io::Cursor;

use azalea::buf::Ctx;
use azalea::core::position::ChunkPos as AzaleasChunkPos;
use azalea::ecs as bevy_ecs;
use azalea::ecs::change_detection::DetectChangesMut as _;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::MessageReader;
use azalea::ecs::query::With;
use azalea::ecs::system::{Commands, Local, Query, Res};
use azalea::local_player::WorldHolder;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::{
    ClientboundGamePacket, ClientboundLevelChunkWithLight, ClientboundSetEntityData,
};
use azalea::world::Chunk;
use fleet_core::id::BotId;
use fleet_core::live_view::ChunkPos;
use tracing::{Span, warn};

use crate::live::may_have_moved;
use crate::script::block;
use crate::unread::{UNNAMED, Unread};

/// The place of an entity's flags among what a server says of it, its invisibility's too.
pub(super) const FLAGS: u8 = 0;

/// The most chunks noted one by one. The farthest a server lets one see is 32 chunks, which are
/// 4,225; only a server that sends chunks from anywhere comes past it, and then all are in doubt.
const MOST_CHUNKS: usize = 8 * 1024;

/// On a bot: the chunks whose blocks may be made up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Component)]
pub(super) struct LostBlocks {
    /// Whether it's every chunk but these, or these alone.
    all: bool,
    these: BTreeSet<ChunkPos>,
}

/// On an entity: something the server said of its looks was lost. It may be invisible.
#[derive(Debug, Clone, Copy, Component)]
pub(super) struct LostLooks;

impl LostBlocks {
    /// A packet nobody could read may have told what's true of any block.
    pub(super) const fn all() -> Self {
        Self {
            all: true,
            these: BTreeSet::new(),
        }
    }

    /// Whether the blocks of the chunk `at` may be made up.
    pub(super) fn holds(&self, at: ChunkPos) -> bool {
        self.all != self.these.contains(&at)
    }

    /// From now on those of the chunk `at` may be, or can't be any more.
    fn set(&mut self, at: ChunkPos, is_doubted: bool) {
        if is_doubted != self.all && self.these.len() >= MOST_CHUNKS {
            *self = Self::all();
        }
        if is_doubted == self.all {
            self.these.remove(&at);
        } else {
            self.these.insert(at);
        }
    }
}

/// What a frame's packets leave in doubt, read in the order they came.
struct Frame {
    lost: LostBlocks,
    /// The chunks in which something changed, and those that came.
    changed: BTreeSet<ChunkPos>,
    came: BTreeSet<ChunkPos>,
}

impl Frame {
    /// The next packet of the frame. `is_kept` says whether azalea keeps the chunk it has in the
    /// place of one that comes.
    fn read(
        &mut self,
        packet: &ClientboundGamePacket,
        is_kept: impl Fn(&ClientboundLevelChunkWithLight, bool) -> bool,
    ) {
        match packet {
            // All of the next world comes behind it, and azalea puts into that what came before.
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::Respawn(_) => {
                self.lost = LostBlocks {
                    all: false,
                    these: self.came.clone(),
                };
            }
            ClientboundGamePacket::LevelChunkWithLight(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.x, chunk.z) {
                    let is_kept = is_kept(chunk, self.came.contains(&at));
                    // An older change goes over the chunk.
                    self.lost.set(at, is_kept || self.changed.contains(&at));
                    self.came.insert(at);
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.pos.x, chunk.pos.z) {
                    // One that came right before is there again.
                    self.lost.set(at, self.lost.all || self.came.contains(&at));
                }
            }
            ClientboundGamePacket::BlockUpdate(update) => {
                self.changed.insert(ChunkPos::holding(block(update.pos)));
            }
            ClientboundGamePacket::SectionBlocksUpdate(update) => {
                let at = ChunkPos::new(update.section_pos.x, update.section_pos.z);
                self.changed.extend(at);
            }
            _ => {}
        }
    }
}

/// The name of a whole chunk's packet.
const CHUNK: &str = "level_chunk_with_light";

/// Whether a packet of this name, `None` for one nobody could name, may have told what's truly
/// behind a block that went, that the server says no more of a chunk, or all of a chunk anew:
/// then the old one is still there, and what it made up with it.
fn tells_blocks(name: Option<&str>) -> bool {
    matches!(
        name,
        None | Some("block_update" | "section_blocks_update" | "forget_level_chunk" | CHUNK)
    )
}

/// Whether the view lacks something behind one: every chunk, or all of it while nobody knows
/// where the bot is.
fn is_missed(name: Option<&str>) -> bool {
    tells_blocks(name) || may_have_moved(name)
}

/// Whether one may have told that an entity is invisible.
fn tells_looks(name: Option<&str>) -> bool {
    matches!(name, None | Some("set_entity_data"))
}

/// Warns of the first packet that the view lacks something behind, a part of it or all: one line
/// for each App, which is one connection. It says the packet's name and nothing of what it held.
/// A human can act on it, unlike on the counts of every packet nobody could read, which are `info`
/// (ADR-0062).
///
/// `span` is the session's: nothing that runs in the App is in it by itself.
pub(super) fn warn_once(bot_id: BotId, span: Span) -> impl FnMut(Res<Unread>, Local<bool>) {
    move |unread, mut is_said| {
        if *is_said {
            return;
        }
        let mut names = unread.counts().map(|(name, _)| name);
        if let Some(name) = names.find(|name| is_missed(*name)) {
            *is_said = true;
            warn!(
                parent: &span,
                %bot_id,
                packet = name.unwrap_or(UNNAMED),
                "azalea couldn't read a packet that the live view needs: it may lack a part of \
                 the world, or all of it, until the bot reconnects"
            );
        }
    }
}

/// Whether azalea can't store `chunk`, and what it has in its place, if `has` or already before
/// the frame, stays there. It says so in a line of its log alone, so the chunk is read here as
/// it reads it: only where there's another, which is rare.
fn is_kept(world: &WorldHolder, chunk: &ClientboundLevelChunkWithLight, has: bool) -> bool {
    let at = AzaleasChunkPos::new(chunk.x, chunk.z);
    let shared = world.shared.read();
    if !has && shared.chunks.get(&at).is_none() {
        return false;
    }
    let read = Chunk::read_with_dimension_height(
        Ctx::default(),
        &mut Cursor::new(&chunk.chunk_data.buffer),
        shared.chunks.height(),
        shared.chunks.min_y(),
        &chunk.chunk_data.heightmaps,
    );
    read.is_err() || !world.partial.read().chunks.in_range(&at)
}

/// Follows which chunks are in doubt, whether or not anybody watches: before azalea stores the
/// frame's chunks.
pub(super) fn hear_blocks(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut bots: Query<(Entity, &WorldHolder, Option<&mut LostBlocks>)>,
    mut commands: Commands,
) {
    let packets: Vec<_> = packets.read().collect();
    let has_chunk = |bot| {
        packets.iter().any(|received| {
            received.entity == bot
                && matches!(
                    &*received.packet,
                    ClientboundGamePacket::LevelChunkWithLight(_)
                )
        })
    };
    // Nobody knows whether such a packet came before the frame's chunks or behind them.
    let mut unread = unread.into_inner().counts();
    let is_lost = unread.any(|(name, _)| tells_blocks(name));
    for (bot, world, known) in &mut bots {
        if is_lost {
            commands.entity(bot).insert(LostBlocks::all());
            continue;
        }
        if known.is_none() && !has_chunk(bot) {
            continue;
        }
        let mut frame = Frame {
            lost: known.as_deref().cloned().unwrap_or_default(),
            changed: BTreeSet::new(),
            came: BTreeSet::new(),
        };
        for received in packets.iter().filter(|received| received.entity == bot) {
            frame.read(&received.packet, |chunk, has| is_kept(world, chunk, has));
        }
        match known {
            Some(_) if frame.lost == LostBlocks::default() => {
                commands.entity(bot).remove::<LostBlocks>();
            }
            Some(mut known) => {
                known.set_if_neq(frame.lost);
            }
            None if frame.lost != LostBlocks::default() => {
                commands.entity(bot).insert(frame.lost);
            }
            None => {}
        }
    }
}

/// Follows whose looks are in doubt, whether or not anybody watches.
pub(super) fn hear_looks(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    bots: Query<(Entity, &WorldHolder)>,
    doubted: Query<(), With<LostLooks>>,
    mut commands: Commands,
) {
    if doubted.is_empty() {
        packets.clear();
    }
    for received in packets.read() {
        let id = match &*received.packet {
            // Somebody else by that number, or the same one told from the beginning.
            ClientboundGamePacket::AddEntity(entity) => entity.id,
            ClientboundGamePacket::SetEntityData(data) if tells_flags(data) => data.id,
            _ => continue,
        };
        let known = bots.get(received.entity).ok();
        let entity = known.and_then(|(_, world)| {
            let world = world.shared.read();
            world.entity_by_id.get(&id).copied()
        });
        if let Some(entity) = entity.filter(|entity| doubted.contains(*entity)) {
            commands.entity(entity).try_remove::<LostLooks>();
        }
    }
    let mut unread = unread.into_inner().counts();
    if unread.any(|(name, _)| tells_looks(name)) {
        for (bot, world) in &bots {
            // Whoever came in this frame is among them. The bot sees itself in any case.
            let world = world.shared.read();
            let others = world.entity_by_id.values().filter(|entity| **entity != bot);
            for entity in others {
                commands.entity(*entity).try_insert(LostLooks);
            }
        }
    }
}

/// Whether the server says with it whether an entity is invisible.
fn tells_flags(data: &ClientboundSetEntityData) -> bool {
    data.packed_items.iter().any(|item| item.index == FLAGS)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn chunk(x: i32) -> ChunkPos {
        ChunkPos::new(x, -3).unwrap()
    }

    #[rstest]
    #[case::which_one(None, [true, true])]
    #[case::a_block(Some("block_update"), [true, false])]
    #[case::some_of_a_section(Some("section_blocks_update"), [true, false])]
    #[case::looks(Some("set_entity_data"), [false, true])]
    #[case::a_chunk_that_goes(Some("forget_level_chunk"), [true, false])]
    #[case::a_chunk(Some("level_chunk_with_light"), [true, false])]
    #[case::a_sound(Some("sound"), [false, false])]
    fn a_name_says_what_was_lost(#[case] name: Option<&str>, #[case] tells: [bool; 2]) {
        assert_eq!([tells_blocks(name), tells_looks(name)], tells);
    }

    #[rstest]
    #[case::of_all(LostBlocks::all(), [true, false, true, false])]
    #[case::of_none(LostBlocks::default(), [false, false, true, false])]
    fn a_chunk_is_in_doubt_as_it_was_said_last(
        #[case] mut lost: LostBlocks,
        #[case] holds: [bool; 4],
    ) {
        for x in [1, 2, 3] {
            lost.set(chunk(x), false);
        }
        lost.set(chunk(2), true);

        assert_eq!([0, 1, 2, 3].map(|x| lost.holds(chunk(x))), holds);
    }

    /// At the bound more is in doubt, never less.
    #[rstest]
    #[case::that_came_since(LostBlocks::all(), false)]
    #[case::that_are_wrong(LostBlocks::default(), true)]
    fn past_the_bound_all_are_in_doubt(#[case] mut lost: LostBlocks, #[case] is_doubted: bool) {
        let most = i32::try_from(MOST_CHUNKS).unwrap();
        for x in 0..most {
            lost.set(chunk(x), is_doubted);
        }
        assert_eq!([0, most - 1].map(|x| lost.holds(chunk(x))), [is_doubted; 2]);

        lost.set(chunk(most), is_doubted);

        let held = [0, most - 1, most].map(|x| lost.holds(chunk(x)));
        assert_eq!(held, [true, true, is_doubted]);
    }
}
