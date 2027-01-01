//! What a packet nobody could read leaves in doubt, whether or not anybody watches then
//! (Plan.md P18.9; ADR-0080, R3).
//!
//! Nothing says what such a packet held. One with blocks may have told what's truly behind a
//! block that went, where the bot's world still has what a server with anti-xray made up. One
//! about an entity's looks may have said that it's invisible. The bot's world looks the same an
//! hour later, so the doubt must last as long as what it's about: [`LostBlocks`] on the bot, and
//! [`LostLooks`] on each entity it knew.
//!
//! - **While somebody watches** the view knows which blocks opened around then and leaves those
//!   as they were ([`Openings`](super::openings::Openings)). Its chunks get into doubt when that
//!   is forgotten: with the watch, or with the chunk itself.
//! - **While nobody watches** no change is followed, so every chunk the bot has is in doubt.
//! - **A chunk in doubt is missing** until the server sends it again; whoever is, is left out
//!   until their looks are told again or they leave.
//!
//! A bot with no such packet has none of both, and a frame of it costs a look at whether one
//! came.
//!
//! A bot that stands still gets no chunk again, so its view may lack them until it reconnects.
//! Nothing in the view says so, but the log does ([`warn_once`]).

use std::collections::BTreeSet;

use azalea::ecs as bevy_ecs;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::MessageReader;
use azalea::ecs::query::{With, Without};
use azalea::ecs::system::{Commands, Local, Query, Res};
use azalea::local_player::WorldHolder;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::{ClientboundGamePacket, ClientboundSetEntityData};
use fleet_core::id::BotId;
use fleet_core::live_view::ChunkPos;
use tracing::{Span, warn};

use super::Watch;
use crate::live::may_have_moved;
use crate::unread::{UNNAMED, Unread};

/// The place of an entity's flags among what a server says of it, its invisibility's too.
pub(super) const FLAGS: u8 = 0;

/// The most chunks noted one by one. The farthest a server lets one see is 32 chunks, which are
/// 4,225; only a server that sends chunks from anywhere comes past it, and then all are in doubt
/// again.
const MOST_CHUNKS: usize = 8 * 1024;

/// The chunks whose blocks may be made up, because what the server said of them was lost: on a
/// bot nobody watches. While somebody does, the watch has it.
#[derive(Debug, Clone, PartialEq, Eq, Component)]
pub(super) enum LostBlocks {
    /// These.
    These(BTreeSet<ChunkPos>),
    /// Every chunk but these, which came since.
    AllBut(BTreeSet<ChunkPos>),
}

impl Default for LostBlocks {
    fn default() -> Self {
        Self::These(BTreeSet::new())
    }
}

/// On an entity: something the server said of its looks was lost. It may be invisible.
#[derive(Debug, Clone, Copy, Component)]
pub(super) struct LostLooks;

impl LostBlocks {
    /// Whether the blocks of the chunk `at` may be made up.
    pub(super) fn holds(&self, at: ChunkPos) -> bool {
        match self {
            Self::These(lost) => lost.contains(&at),
            Self::AllBut(known) => !known.contains(&at),
        }
    }

    /// Whether nothing is in doubt.
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Something was lost of any chunk there is.
    pub(super) fn lose_all(&mut self) {
        *self = Self::AllBut(BTreeSet::new());
    }

    /// Something was lost of the chunk `at`.
    pub(super) fn lose(&mut self, at: ChunkPos) {
        match self {
            Self::These(lost) => {
                lost.insert(at);
                if lost.len() > MOST_CHUNKS {
                    self.lose_all();
                }
            }
            Self::AllBut(known) => {
                known.remove(&at);
            }
        }
    }

    /// The server sent the chunk `at` whole.
    pub(super) fn come(&mut self, at: ChunkPos) {
        match self {
            Self::These(lost) => {
                lost.remove(&at);
            }
            Self::AllBut(known) => {
                if known.len() >= MOST_CHUNKS {
                    known.clear();
                }
                known.insert(at);
            }
        }
    }

    /// The bot has forgotten the chunk `at`: it's there again only once it came again.
    pub(super) fn forget(&mut self, at: ChunkPos) {
        let (Self::These(chunks) | Self::AllBut(chunks)) = self;
        chunks.remove(&at);
    }

    /// Takes in what one of the server's packets makes up for.
    fn hear(&mut self, packet: &ClientboundGamePacket) {
        match packet {
            // All of the next world comes behind it.
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::Respawn(_) => {
                *self = Self::default();
            }
            ClientboundGamePacket::LevelChunkWithLight(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.x, chunk.z) {
                    self.come(at);
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.pos.x, chunk.pos.z) {
                    self.forget(at);
                }
            }
            _ => {}
        }
    }
}

/// Whether a packet of this name, `None` for one nobody could name, may have told what's truly
/// behind a block that went. A server tells that block by block, in no chunk: where nobody could
/// read one there's none, or still the one before.
pub(super) fn tells_blocks(name: Option<&str>) -> bool {
    matches!(name, None | Some("block_update" | "section_blocks_update"))
}

/// The name of a whole chunk's packet: the chunk stays as it was, or missing.
pub(super) const CHUNK: &str = "level_chunk_with_light";

/// Whether the view lacks something behind one: blocks, a chunk, or all of it while nobody knows
/// where the bot is.
fn is_missed(name: Option<&str>) -> bool {
    tells_blocks(name) || name == Some(CHUNK) || may_have_moved(name)
}

/// Whether one may have told that an entity is invisible.
fn tells_looks(name: Option<&str>) -> bool {
    matches!(name, None | Some("set_entity_data"))
}

/// Warns of the first packet that the view lacks something behind, a part of it or all: one line
/// for each App, which is one connection. It says the packet's name and nothing of what it held. A human can act on it,
/// unlike on the counts of every packet nobody could read, which are `info` (ADR-0062).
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

/// Follows what's in doubt of the blocks around a bot nobody watches.
pub(super) fn hear_blocks(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut doubted: Query<&mut LostBlocks>,
    others: Query<Entity, (With<WorldHolder>, Without<Watch>)>,
    mut commands: Commands,
) {
    if doubted.is_empty() {
        packets.clear();
    }
    for received in packets.read() {
        if let Ok(mut lost) = doubted.get_mut(received.entity) {
            lost.hear(&received.packet);
        }
    }
    let mut unread = unread.into_inner().counts();
    let is_lost = unread.any(|(name, _)| tells_blocks(name));
    for bot in &others {
        match doubted.get_mut(bot) {
            Ok(mut lost) if is_lost => lost.lose_all(),
            Ok(lost) if lost.is_empty() => {
                commands.entity(bot).remove::<LostBlocks>();
            }
            Err(_) if is_lost => {
                let mut lost = LostBlocks::default();
                lost.lose_all();
                commands.entity(bot).insert(lost);
            }
            _ => {}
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

    fn held<const N: usize>(lost: &LostBlocks, chunks: [i32; N]) -> [bool; N] {
        chunks.map(|x| lost.holds(chunk(x)))
    }

    #[rstest]
    #[case::which_one(None, [true, true])]
    #[case::a_block(Some("block_update"), [true, false])]
    #[case::some_of_a_section(Some("section_blocks_update"), [true, false])]
    #[case::looks(Some("set_entity_data"), [false, true])]
    #[case::a_chunk(Some("level_chunk_with_light"), [false, false])]
    #[case::a_sound(Some("sound"), [false, false])]
    fn a_name_says_what_was_lost(#[case] name: Option<&str>, #[case] tells: [bool; 2]) {
        assert_eq!([tells_blocks(name), tells_looks(name)], tells);
    }

    #[test]
    fn a_chunk_is_in_doubt_until_it_comes_again() {
        let mut lost = LostBlocks::default();
        assert!(lost.is_empty());
        lost.lose(chunk(1));
        lost.lose(chunk(2));
        lost.lose(chunk(3));
        lost.come(chunk(1));
        lost.forget(chunk(3));

        assert_eq!(held(&lost, [0, 1, 2, 3]), [false, false, true, false]);
        lost.come(chunk(2));
        assert!(lost.is_empty());
    }

    #[test]
    fn where_all_are_in_doubt_only_those_that_come_are_not() {
        let mut lost = LostBlocks::default();
        lost.come(chunk(1));
        lost.lose_all();
        for x in [2, 3, 4] {
            lost.come(chunk(x));
        }
        lost.lose(chunk(3));
        lost.forget(chunk(4));

        assert_eq!(held(&lost, [1, 2, 3, 4]), [true, false, true, true]);
        assert!(!lost.is_empty());
        lost.lose_all();
        assert_eq!(held(&lost, [2]), [true]);
    }

    /// At the bound more is in doubt, never less.
    #[test]
    fn past_the_bound_all_are_in_doubt() {
        let most = i32::try_from(MOST_CHUNKS).unwrap();
        let (mut some, mut all) = (LostBlocks::default(), LostBlocks::default());
        all.lose_all();
        for x in 0..most {
            some.lose(chunk(x));
            all.come(chunk(x));
        }
        assert_eq!(held(&some, [0, most - 1, most]), [true, true, false]);
        assert_eq!(held(&all, [0, most - 1, most]), [false, false, true]);

        some.lose(chunk(most));
        all.come(chunk(most));

        assert_eq!(held(&some, [0, most, most + 1]), [true; 3]);
        assert_eq!(held(&all, [0, most - 1, most]), [true, true, false]);
    }
}
