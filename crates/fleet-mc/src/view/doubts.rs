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
//!
//! A bot with no such packet has none of both, and a frame of it costs a look at whether one
//! came. They're rare: what's known to be unreadable are packets with texts, and one with blocks
//! holds nothing but numbers.
//!
//! A bot that stands still gets no chunk again, so its view may lack them until it reconnects.
//! Nothing in the view says so, but the log does ([`warn_once`]).

use std::collections::BTreeSet;

use azalea::ecs as bevy_ecs;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::MessageReader;
use azalea::ecs::query::With;
use azalea::ecs::system::{Commands, Local, Query, Res};
use azalea::local_player::WorldHolder;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::{ClientboundGamePacket, ClientboundSetEntityData};
use fleet_core::id::BotId;
use fleet_core::live_view::ChunkPos;
use tracing::{Span, warn};

use crate::live::may_have_moved;
use crate::unread::{UNNAMED, Unread};

/// The place of an entity's flags among what a server says of it, its invisibility's too.
pub(super) const FLAGS: u8 = 0;

/// The most chunks noted one by one. The farthest a server lets one see is 32 chunks, which are
/// 4,225; only a server that sends chunks from anywhere comes past it, and then all are in doubt
/// again.
const MOST_CHUNKS: usize = 8 * 1024;

/// On a bot: a packet nobody could read may have told what's true of any block, so the blocks of
/// every chunk may be made up but those of the chunks that came since, which are these.
#[derive(Debug, Default, Component)]
pub(super) struct LostBlocks(BTreeSet<ChunkPos>);

/// On an entity: something the server said of its looks was lost. It may be invisible.
#[derive(Debug, Clone, Copy, Component)]
pub(super) struct LostLooks;

impl LostBlocks {
    /// Whether the blocks of the chunk `at` may be made up.
    pub(super) fn holds(&self, at: ChunkPos) -> bool {
        !self.0.contains(&at)
    }

    /// The server sent the chunk `at` whole.
    fn come(&mut self, at: ChunkPos) {
        if self.0.len() >= MOST_CHUNKS {
            self.0.clear();
        }
        self.0.insert(at);
    }

    /// The bot has forgotten the chunk `at`: it's there again only once it came again.
    fn forget(&mut self, at: ChunkPos) {
        self.0.remove(&at);
    }
}

/// Whether a packet of this name, `None` for one nobody could name, may have told what's truly
/// behind a block that went, or that the server says no more of a chunk. It tells the first block
/// by block, in no chunk: where nobody could read one there's none, or still the one before.
fn tells_blocks(name: Option<&str>) -> bool {
    matches!(
        name,
        None | Some("block_update" | "section_blocks_update" | "forget_level_chunk")
    )
}

/// The name of a whole chunk's packet: the chunk stays as it was, or missing.
const CHUNK: &str = "level_chunk_with_light";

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

/// Follows which chunks are in doubt, whether or not anybody watches.
pub(super) fn hear_blocks(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut doubted: Query<&mut LostBlocks>,
    bots: Query<Entity, With<WorldHolder>>,
    mut commands: Commands,
) {
    if doubted.is_empty() {
        packets.clear();
    }
    for received in packets.read() {
        let Ok(mut lost) = doubted.get_mut(received.entity) else {
            continue;
        };
        match &*received.packet {
            // All of the next world comes behind it.
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::Respawn(_) => {
                commands.entity(received.entity).remove::<LostBlocks>();
            }
            ClientboundGamePacket::LevelChunkWithLight(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.x, chunk.z) {
                    lost.come(at);
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.pos.x, chunk.pos.z) {
                    lost.forget(at);
                }
            }
            _ => {}
        }
    }
    // Behind the frame's packets: nobody knows whether a chunk of them came before it.
    let mut unread = unread.into_inner().counts();
    if unread.any(|(name, _)| tells_blocks(name)) {
        for bot in &bots {
            commands.entity(bot).insert(LostBlocks::default());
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
    #[case::a_chunk(Some("level_chunk_with_light"), [false, false])]
    #[case::a_sound(Some("sound"), [false, false])]
    fn a_name_says_what_was_lost(#[case] name: Option<&str>, #[case] tells: [bool; 2]) {
        assert_eq!([tells_blocks(name), tells_looks(name)], tells);
    }

    #[test]
    fn only_the_chunks_that_came_since_are_in_no_doubt() {
        let mut lost = LostBlocks::default();
        for x in [1, 2, 3] {
            lost.come(chunk(x));
        }
        lost.forget(chunk(2));

        assert_eq!(
            [0, 1, 2, 3].map(|x| lost.holds(chunk(x))),
            [true, false, true, false]
        );
    }

    /// At the bound more is in doubt, never less.
    #[test]
    fn past_the_bound_all_are_in_doubt() {
        let most = i32::try_from(MOST_CHUNKS).unwrap();
        let mut lost = LostBlocks::default();
        for x in 0..most {
            lost.come(chunk(x));
        }
        assert_eq!([0, most - 1].map(|x| lost.holds(chunk(x))), [false; 2]);

        lost.come(chunk(most));

        let held = [0, most - 1, most].map(|x| lost.holds(chunk(x)));
        assert_eq!(held, [true, true, false]);
    }
}
