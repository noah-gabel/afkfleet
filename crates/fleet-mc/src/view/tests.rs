//! What a watch of a bot is told of its world, on a session's real App with azalea's own
//! handlers of the server's packets (Plan.md P18.9; ADR-0076, ADR-0080).

use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use azalea::app::App;
use azalea::block::BlockState;
use azalea::buf::{AzBuf as _, Ctx};
use azalea::connection::RawConnection;
use azalea::core::delta::LpVec3;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::core::position::{ChunkPos as AzaleasChunkPos, ChunkSectionBlockPos, ChunkSectionPos};
use azalea::entity::metadata::PlayerMetadataBundle;
use azalea::entity::{
    EntityBundle, EntityDataItem, EntityDataValue, EntityMetadataItems, HasClientLoaded,
    InLoadedChunk, LocalEntity,
};
use azalea::mining::FinishMiningBlockEvent;
use azalea::packet::game::process_packet;
use azalea::player::GameProfileComponent;
use azalea::protocol::packets::game::c_level_chunk_with_light::ClientboundLevelChunkPacketData;
use azalea::protocol::packets::game::c_light_update::ClientboundLightUpdatePacketData;
use azalea::protocol::packets::game::{
    ClientboundAddEntity, ClientboundBlockChangedAck, ClientboundBlockUpdate,
    ClientboundForgetLevelChunk, ClientboundLevelChunkWithLight, ClientboundSectionBlocksUpdate,
    ClientboundSetEntityData, ClientboundStartConfiguration,
};
use azalea::protocol::packets::{ConnectionProtocol, ProtocolPacket as _};
use azalea::registry::builtin::{BlockKind, EntityKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::world::palette::Palette;
use azalea::world::{Section, Worlds};
use azalea::{BlockPos, ClientInformation, JoinedClientBundle, Vec3};
use fleet_core::live_view::caps::{MAX_BLOCK_ENTITIES, MAX_IN_FLIGHT};
use fleet_core::live_view::{Angle, Block, Fate, Radius, Scene as _, Seen, Spot, Ticket, Viewer};
use fleet_testkit::log_capture;
use fleet_testkit::stopwatch::ManualStopwatch;
use rstest::rstest;
use tracing::Level;

mod any_word;

use super::doubts::{FLAGS, LostLooks};
use super::*;
use crate::testing::{login, passengers, receive, removed, respawn, teleport};

const BOT: MinecraftEntityId = MinecraftEntityId(7);
/// The ground's highest block is at y 63.
const FEET: Vec3 = Vec3::new(8.5, 64.0, 8.5);
/// How many ticks a whole picture takes at most, with what has to be waited for.
const A_PICTURE: usize = 60;
/// How many ticks it takes until what the server of a test said is whole.
const A_WORD: usize = 6;

type At = (i32, i32, i32);

/// A game profile, any: its type is left to inference, as elsewhere in fleet-mc.
fn any_profile<T: Default>() -> T {
    T::default()
}

fn pos((x, y, z): At) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// A chunk of rock below y 64 and air above it, with these blocks.
fn chunk(x: i32, z: i32, blocks: &[(At, BlockKind)]) -> ClientboundGamePacket {
    let mut sections = vec![Section::default(); 24];
    for section in &mut sections[..8] {
        section.states.palette = Palette::SingleValue(BlockKind::Stone.into());
        section.block_count = 4096;
    }
    for (at, kind) in blocks {
        let at = pos(*at);
        if AzaleasChunkPos::from(at) == AzaleasChunkPos::new(x, z) {
            let section = usize::try_from((at.y + 64) >> 4).unwrap();
            sections[section]
                .get_and_set_block_state(ChunkSectionBlockPos::from(at), (*kind).into());
        }
    }
    let mut buffer = Vec::new();
    for section in sections {
        let ctx = Ctx::new(&*VANILLA_REGISTRIES);
        section.azalea_write(ctx, &mut buffer).unwrap();
    }
    ClientboundGamePacket::LevelChunkWithLight(ClientboundLevelChunkWithLight {
        x,
        z,
        chunk_data: ClientboundLevelChunkPacketData {
            heightmaps: Vec::new(),
            buffer: Arc::new(buffer.into_boxed_slice()),
            block_entities: Vec::new(),
        },
        light_data: ClientboundLightUpdatePacketData::default(),
    })
}

/// A chunk of one kind of block and nothing else.
fn chunk_of(kind: BlockKind) -> ClientboundLevelChunkWithLight {
    let mut section = Section::default();
    section.states.palette = Palette::SingleValue(kind.into());
    section.block_count = 4096;
    let mut buffer = Vec::new();
    let ctx = Ctx::new(&*VANILLA_REGISTRIES);
    section.azalea_write(ctx, &mut buffer).unwrap();
    let ClientboundGamePacket::LevelChunkWithLight(mut chunk) = chunk(0, 0, &[]) else {
        unreachable!("a chunk");
    };
    chunk.chunk_data.buffer = Arc::new(buffer.repeat(24).into_boxed_slice());
    chunk
}

/// The same chunk elsewhere.
fn at_chunk(chunk: &ClientboundLevelChunkWithLight, x: i32, z: i32) -> ClientboundGamePacket {
    ClientboundGamePacket::LevelChunkWithLight(ClientboundLevelChunkWithLight {
        x,
        z,
        ..chunk.clone()
    })
}

fn update(at: At, kind: BlockKind) -> ClientboundGamePacket {
    ClientboundGamePacket::BlockUpdate(ClientboundBlockUpdate {
        pos: pos(at),
        block_state: kind.into(),
    })
}

/// The server takes a chunk away.
fn forget(x: i32, z: i32) -> ClientboundGamePacket {
    ClientboundGamePacket::ForgetLevelChunk(ClientboundForgetLevelChunk {
        pos: AzaleasChunkPos::new(x, z),
    })
}

fn ack(seq: u32) -> ClientboundGamePacket {
    ClientboundGamePacket::BlockChangedAck(ClientboundBlockChangedAck { seq })
}

fn entity(id: i32, kind: EntityKind, (x, y, z): At) -> ClientboundGamePacket {
    ClientboundGamePacket::AddEntity(ClientboundAddEntity {
        id: MinecraftEntityId(id),
        uuid: uuid::Uuid::from_u128(u128::try_from(id).unwrap()),
        entity_type: kind,
        position: Vec3::new(f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5),
        movement: LpVec3::Zero,
        x_rot: 0,
        y_rot: 0,
        y_head_rot: 0,
        data: 0,
    })
}

fn data(id: i32, index: u8, value: EntityDataValue) -> ClientboundGamePacket {
    ClientboundGamePacket::SetEntityData(ClientboundSetEntityData {
        id: MinecraftEntityId(id),
        packed_items: EntityMetadataItems(vec![EntityDataItem { index, value }]),
    })
}

/// An entity's flags, its invisibility's among them.
fn flags(id: i32, flags: u8) -> ClientboundGamePacket {
    data(id, FLAGS, EntityDataValue::Byte(flags))
}

const INVISIBLE: u8 = 0x20;

/// A packet azalea can't read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lost {
    /// One it has no name for.
    Nameless,
    /// A block, one or some of a section.
    Block,
    Blocks,
    /// What changed of an entity's looks.
    Looks,
    /// A chunk, or that it's gone.
    Chunk,
    Gone,
    /// Where the bot was put, or that it's in another world.
    Place,
    World,
}

impl Lost {
    /// As the server sends it: its number, and nothing behind it.
    fn bytes(self) -> Vec<u8> {
        let packet = match self {
            Self::Nameless => return vec![0xff, 0x7f],
            Self::Block => update(TOP, BlockKind::Air),
            Self::Blocks => {
                ClientboundGamePacket::SectionBlocksUpdate(ClientboundSectionBlocksUpdate {
                    section_pos: ChunkSectionPos::new(0, 3, 0),
                    states: Vec::new(),
                })
            }
            Self::Looks => data(20, FLAGS, EntityDataValue::Byte(0)),
            Self::Chunk => chunk(0, 0, &[]),
            Self::Gone => forget(0, 0),
            Self::Place => teleport(FEET),
            Self::World => respawn(),
        };
        let (id, mut bytes) = (packet.id(), Vec::new());
        if id > 0x7f {
            bytes.push(u8::try_from(id & 0x7f).unwrap() | 0x80);
            bytes.push(u8::try_from(id >> 7).unwrap());
        } else {
            bytes.push(u8::try_from(id).unwrap());
        }
        bytes
    }
}

/// A bot on a session's real App, and somebody who watches it as the app does.
struct Stage {
    app: App,
    bot: Entity,
    clock: ManualStopwatch,
    ask: ViewAsk,
    viewer: Viewer,
    /// What the viewer saw at the places a test follows, one after the other.
    followed: BTreeMap<At, Vec<String>>,
    /// Keeps the bot's first world alive.
    _world: Box<dyn core::any::Any>,
}

impl Stage {
    /// A bot in a world with these blocks, which nobody watches yet.
    fn new(blocks: &[(At, BlockKind)]) -> Self {
        Self::within(3, blocks)
    }

    /// The same with so many chunks to each side.
    fn within(reach: i32, blocks: &[(At, BlockKind)]) -> Self {
        let mut app = crate::connector::session_app();
        let overworld = WorldName::new("minecraft:overworld");
        let world = app.world_mut().resource_mut::<Worlds>().get_or_insert(
            overworld.clone(),
            384,
            -64,
            &VANILLA_REGISTRIES,
        );
        let bot = app
            .world_mut()
            .spawn((
                EntityBundle::new(uuid::Uuid::nil(), BOT, FEET, EntityKind::Player, overworld),
                PlayerMetadataBundle::default(),
                LocalEntity,
                JoinedClientBundle::default(),
                GameMode::Survival,
                InLoadedChunk,
                HasClientLoaded,
                GameProfileComponent(any_profile()),
                ClientInformation::default(),
                RawConnection::new_networkless(ConnectionProtocol::Game),
            ))
            .id();
        app.world_mut()
            .entity_mut(bot)
            .insert(WorldHolder::new(bot, Arc::clone(&world)));
        let mut stage = Self {
            app,
            bot,
            clock: ManualStopwatch::standing(),
            ask: ViewAsk {
                watch: 1,
                radius: Radius::One,
                anew: false,
                fates: Vec::new(),
            },
            viewer: Viewer::new(),
            followed: BTreeMap::new(),
            _world: Box::new(world),
        };
        stage.frame([login(BOT)]);
        stage.arrives_within(reach, blocks);
        stage
    }

    /// The same bot, watched until the first picture is whole.
    fn watched(blocks: &[(At, BlockKind)]) -> Self {
        let mut stage = Self::new(blocks);
        stage.passes(A_PICTURE);
        assert!(stage.viewer.is_whole(), "{:?}", stage.viewer);
        stage
    }

    /// The server sends the chunks around the bot and places it.
    fn arrives(&mut self, blocks: &[(At, BlockKind)]) {
        self.arrives_within(3, blocks);
    }

    fn arrives_within(&mut self, reach: i32, blocks: &[(At, BlockKind)]) {
        for x in -reach..=reach {
            self.frame((-reach..=reach).map(|z| chunk(x, z, blocks)));
        }
        self.frame([teleport(FEET)]);
        let bot = self.bot;
        self.app
            .world_mut()
            .entity_mut(bot)
            .insert((InLoadedChunk, HasClientLoaded));
        self.app.world_mut().run_schedule(GameTick);
    }

    /// The server's packets come, and azalea goes through a frame.
    fn frame(&mut self, packets: impl IntoIterator<Item = ClientboundGamePacket>) {
        for packet in packets {
            process_packet(self.app.world_mut(), self.bot, &packet);
            receive(&mut self.app, self.bot, packet);
        }
        self.app.update();
    }

    /// A packet comes that azalea can't read.
    fn unread(&mut self, lost: Lost) {
        self.frame_without(lost, []);
    }

    /// The server's packets come, and among them one that azalea can't read: its own reader says
    /// so.
    fn frame_without(
        &mut self,
        lost: Lost,
        packets: impl IntoIterator<Item = ClientboundGamePacket>,
    ) {
        let mut connection = self
            .app
            .world_mut()
            .get_mut::<RawConnection>(self.bot)
            .unwrap();
        connection
            .injected_clientbound_packets
            .push(lost.bytes().into_boxed_slice());
        self.frame(packets);
        let heard = self.app.world().resource::<Unread>().counts().count();
        assert_eq!(heard, 1);
    }

    /// Nobody looks for so long that the watch ends, with a busy server.
    fn rests(&mut self) {
        for _ in 0..=LEASE {
            self.frame([ack(0)]);
            self.app.world_mut().run_schedule(GameTick);
        }
        assert!(self.app.world().get::<Watch>(self.bot).is_none());
        self.viewer = Viewer::new();
        self.ask.watch += 1;
        self.ask.fates.clear();
    }

    /// Whether anything in the App is in doubt.
    fn doubts(&mut self) -> bool {
        let world = self.app.world_mut();
        world.get::<LostBlocks>(self.bot).is_some()
            || world.query::<&LostLooks>().iter(world).next().is_some()
    }

    fn watch(&mut self) -> azalea::ecs::world::Mut<'_, Watch> {
        self.app.world_mut().get_mut::<Watch>(self.bot).unwrap()
    }

    /// Whoever watches looks as long as there's something to see, and takes it in.
    fn looks(&mut self) {
        loop {
            let draft = look_at(self.app.world_mut(), self.bot, &self.ask);
            self.ask.fates.clear();
            self.ask.anew = false;
            let clock = self.clock.clone();
            if let Some(mut watch) = self.app.world_mut().get_mut::<Watch>(self.bot) {
                watch.clock = Box::new(clock);
            }
            let Some(draft) = draft else { break };
            let mut names = draft.bytes().windows(MADE_UP.len());
            assert!(
                !names.any(|name| name == MADE_UP.as_bytes()),
                "a block the server made up is told"
            );
            self.viewer.take(draft.bytes()).unwrap();
            let sent: (Ticket, Fate) = (draft.ticket(), Fate::Sent);
            self.ask.fates.push(sent);
        }
        let now: Vec<(At, String)> = (self.followed.keys())
            .map(|at| (*at, self.sees(*at)))
            .collect();
        for (at, sees) in now {
            let seen = self.followed.get_mut(&at).unwrap();
            if seen.last() != Some(&sees) {
                seen.push(sees);
            }
        }
    }

    /// Ticks pass in which the server says nothing, and somebody watches.
    fn silent(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.frame([]);
            self.app.world_mut().run_schedule(GameTick);
            self.clock.advance(Duration::from_millis(50));
            self.looks();
        }
    }

    /// Ticks pass with a busy server, and somebody watches.
    fn passes(&mut self, ticks: usize) {
        for _ in 0..ticks {
            // Any packet: another world's light.
            self.frame([ack(0)]);
            self.silent(1);
        }
    }

    /// What's at a place from now on is followed.
    fn follow(&mut self, at: At) {
        let sees = self.sees(at);
        self.followed.insert(at, vec![sees]);
    }

    fn followed(&self, at: At) -> Vec<&str> {
        self.followed[&at].iter().map(String::as_str).collect()
    }

    /// What the viewer has at a place, without the block's namespace and properties.
    fn sees(&self, (x, y, z): At) -> String {
        match self.viewer.block(BlockPosition { x, y, z }) {
            Seen::Missing => "missing".to_owned(),
            Seen::Air => "air".to_owned(),
            Seen::Hidden => "hidden".to_owned(),
            Seen::Block(name) => {
                let name = name.as_str().trim_start_matches("minecraft:");
                name.split('[').next().unwrap().to_owned()
            }
        }
    }

    /// The entities the viewer has beside the bot: their numbers and names.
    fn entities(&self) -> Vec<(i32, Option<&str>)> {
        self.viewer
            .entities()
            .filter(|entity| entity.id() != *BOT)
            .map(|entity| (entity.id(), entity.name()))
            .collect()
    }

    /// The bot has mined a block, as far as azalea goes: it's gone in its world.
    fn mines(&mut self, at: At) {
        let position = pos(at);
        let entity = self.bot;
        let world = self.app.world_mut();
        // As azalea does when it tells the server: an older acknowledgement isn't about it.
        let mut guesses = world
            .get_mut::<BlockStatePredictionHandler>(entity)
            .unwrap();
        guesses.start_predicting();
        world.trigger(FinishMiningBlockEvent { entity, position });
        let holder = world.get::<WorldHolder>(entity).unwrap();
        let state = holder.shared.read().get_block_state(position);
        assert_eq!(state.map(BlockState::as_block_kind), Some(BlockKind::Air));
    }
}

/// No world here truly has one: it's what a server with anti-xray makes up. So whatever happens,
/// no message names it.
const MADE_UP: &str = "diamond_ore";
/// What such a server sends of the rock under the bot: diamonds everywhere.
const UNDER: At = (8, 62, 8);
const TOP: At = (8, 63, 8);

#[test]
fn a_picture_shows_the_surface_and_nothing_of_whats_in_the_rock() {
    let ore = (4, 62, 4);
    let bubble = (4, 50, 4);
    let stage = Stage::watched(&[
        (ore, BlockKind::DiamondOre),
        (bubble, BlockKind::CaveAir),
        ((4, 64, 4), BlockKind::Dandelion),
        ((5, 64, 4), BlockKind::Chest),
        ((6, 30, 6), BlockKind::Chest),
        // All of Minecraft's airs are one.
        ((3, 64, 4), BlockKind::CaveAir),
        ((2, 64, 4), BlockKind::VoidAir),
    ]);

    let seen = [(4, 63, 4), ore, bubble, (4, 64, 4), (4, 65, 4)].map(|at| stage.sees(at));
    assert_eq!(seen, ["stone", "hidden", "hidden", "dandelion", "air"]);
    assert_eq!([2, 3].map(|x| stage.sees((x, 64, 4))), ["air", "air"]);
    let chests: Vec<_> = (stage.viewer.block_entities())
        .map(|chest| (chest.at.x, chest.at.y, chest.at.z))
        .collect();
    assert_eq!(chests, [(5, 64, 4)]);
    assert_eq!(stage.viewer.left_out(), (0, 0));
    let bot = stage.viewer.bot().unwrap();
    assert_eq!((bot.id(), bot.position().y()), (*BOT, 64.0));
}

/// azalea breaks the block before the server has said so, and the server's true blocks come
/// some ticks behind it: nothing of what it made up is ever told.
#[test]
fn what_the_bot_mines_opens_when_the_server_has_said_what_is_behind_it() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.mines(TOP);
    stage.passes(20);
    assert_eq!(stage.followed(TOP), ["stone"], "only azalea has guessed");
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.silent(20);
    assert_eq!(stage.followed(TOP), ["stone"], "only half of it is said");
    stage.frame([update(UNDER, BlockKind::Dirt), ack(0)]);
    stage.passes(A_WORD + 6);

    assert_eq!(stage.followed(TOP), ["stone", "air"]);
    assert_eq!(stage.followed(UNDER), ["hidden", "dirt"]);
}

/// The server didn't let the bot mine: its acknowledgement alone takes azalea's guess back.
#[test]
fn a_block_the_server_keeps_was_never_gone() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.mines(TOP);
    stage.passes(3);
    stage.frame([ack(u32::MAX)]);
    stage.passes(20);

    assert_eq!(stage.followed(TOP), ["stone"]);
    assert_eq!(stage.followed(UNDER), ["hidden"]);
}

/// A lost packet can hold up the true blocks for as long as it likes: a silent server proves
/// nothing.
#[test]
fn what_opens_waits_through_a_gap_for_what_is_behind_it() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.frame([update(TOP, BlockKind::Air)]);
    stage.silent(200);
    assert_eq!(stage.followed(TOP), ["stone"]);
    stage.frame([update(UNDER, BlockKind::Dirt)]);
    stage.passes(A_WORD + 6);

    assert_eq!(stage.followed(TOP), ["stone", "air"]);
    assert_eq!(stage.followed(UNDER), ["hidden", "dirt"]);
}

/// Only what may have hidden something waits.
#[test]
fn a_change_that_opens_nothing_is_told_at_once() {
    let flower = (4, 64, 4);
    let mut stage = Stage::watched(&[(flower, BlockKind::Dandelion)]);
    stage.follow(flower);

    stage.frame([update(flower, BlockKind::Air)]);
    // As often as changes are told.
    stage.silent(5);
    assert_eq!(stage.followed(flower), ["dandelion", "air"]);
    stage.frame([update(flower, BlockKind::GoldBlock)]);
    stage.silent(5);

    assert_eq!(stage.followed(flower), ["dandelion", "air", "gold_block"]);
}

/// A block that goes and comes again before it was told never went.
#[test]
fn a_block_that_closes_again_at_once_was_never_open() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.frame([update(TOP, BlockKind::Air)]);
    stage.silent(20);
    stage.frame([update(TOP, BlockKind::GoldBlock)]);
    // At once: a closed block hides what's behind it, whatever that is.
    stage.silent(5);
    assert_eq!(stage.followed(TOP), ["stone", "gold_block"]);
    stage.passes(20);

    assert_eq!(stage.followed(TOP), ["stone", "gold_block"]);
    assert_eq!(stage.followed(UNDER), ["hidden"]);
}

/// Several words in one frame, as after a pause: the last one holds, and what was there before
/// the first is what stays meanwhile.
#[test]
fn a_block_that_changes_twice_in_a_frame_opens_all_the_same() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.frame([
        update(TOP, BlockKind::GoldBlock),
        update(TOP, BlockKind::Air),
        update(TOP, BlockKind::Torch),
    ]);
    stage.silent(20);
    stage.frame([update(UNDER, BlockKind::Dirt)]);
    stage.passes(A_WORD + 6);

    assert_eq!(stage.followed(TOP), ["stone", "torch"]);
    assert_eq!(stage.followed(UNDER), ["hidden", "dirt"]);
}

/// Behind one without a name nothing more is told at all: it may have moved the bot.
#[rstest]
#[case::which_one(Lost::Nameless, ["stone", "hidden"])]
#[case::blocks(Lost::Blocks, ["missing", "missing"])]
fn what_opens_around_something_unreadable_is_in_doubt(#[case] lost: Lost, #[case] sees: [&str; 2]) {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(lost);
    stage.passes(60);

    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), sees);
}

/// Not to somebody who begins to watch just then either.
#[test]
fn what_the_server_said_of_a_block_holds_over_azaleas_guess() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.mines(TOP);

    stage.ask.watch = 2;
    stage.viewer = Viewer::new();
    stage.passes(A_PICTURE);
    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["stone", "hidden"]);
    stage.frame([update(TOP, BlockKind::GoldBlock)]);
    stage.passes(10);

    let sees = [TOP, UNDER].map(|at| stage.sees(at));
    assert_eq!(sees, ["gold_block", "hidden"]);
}

/// What was lost may have been what's behind the next one.
#[test]
fn what_opens_right_behind_something_unreadable_is_in_doubt() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);

    stage.unread(Lost::Block);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.passes(60);

    assert_eq!(stage.followed(TOP), ["stone", "missing"]);
    assert_eq!(stage.followed(UNDER), ["hidden", "missing"]);
}

/// Or a bot that walks far behind a loss came to the bound of them, and all would be in doubt
/// again.
#[test]
fn a_chunk_that_went_isnt_kept_among_those_that_came_since() {
    let mut stage = Stage::new(&[]);
    stage.unread(Lost::Blocks);
    let is_kept = |stage: &Stage| {
        let lost = stage.app.world().get::<LostBlocks>(stage.bot).unwrap();
        !lost.holds(ChunkPos::new(1, 0).unwrap())
    };
    stage.frame([chunk(1, 0, &[])]);
    assert!(is_kept(&stage));

    stage.frame([forget(1, 0)]);

    assert!(!is_kept(&stage));
}

/// What the server said right before somebody began to look may not be whole either.
#[test]
fn a_first_picture_waits_for_what_belongs_to_the_last_word() {
    let mut stage = Stage::new(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(UNDER);
    stage.frame([update(TOP, BlockKind::Air)]);

    stage.silent(40);
    assert_eq!(stage.followed(UNDER), ["missing"]);
    stage.frame([update(UNDER, BlockKind::Dirt)]);
    stage.passes(A_PICTURE);

    assert_eq!(stage.followed(UNDER).last(), Some(&"dirt"));
    assert!(!stage.followed(UNDER).contains(&"diamond_ore"));
}

#[test]
fn a_chunk_that_goes_is_missing_and_one_that_comes_is_told() {
    let there = (20, 63, 8);
    let mut stage = Stage::watched(&[]);
    stage.follow(there);

    stage.frame([update(there, BlockKind::Air)]);
    assert!(stage.watch().openings.holds(block(pos(there))));
    stage.frame([forget(1, 0)]);
    assert!(!stage.watch().openings.holds(block(pos(there))));
    stage.passes(30);
    stage.frame([chunk(1, 0, &[(there, BlockKind::GoldBlock)])]);
    stage.passes(30);
    // The same chunk again, as a plugin sends it. It waits for its word like any that comes.
    stage.frame([chunk(1, 0, &[(there, BlockKind::Sand)])]);
    stage.passes(30);

    assert_eq!(
        stage.followed(there),
        ["stone", "missing", "gold_block", "missing", "sand"]
    );
}

/// What waited in the last world has nothing to say in the next one, not for a moment.
#[test]
fn another_dimension_is_another_picture() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre), (TOP, BlockKind::GoldBlock)]);
    stage.frame([
        entity(20, EntityKind::Cow, (4, 64, 4)),
        update(TOP, BlockKind::Air),
    ]);

    stage.frame([respawn()]);
    assert!(!stage.watch().newcomers.is_new(20));
    assert!(!stage.watch().openings.holds(block(pos(TOP))));
    stage.arrives(&[(TOP, BlockKind::Netherrack)]);
    stage.looks();
    stage.follow(TOP);
    stage.passes(A_PICTURE);

    let dimension = stage.viewer.dimension().unwrap();
    assert_eq!(dimension.name().as_str(), "minecraft:the_nether");
    assert_eq!(stage.followed(TOP).last(), Some(&"netherrack"));
    let of_the_nether: Vec<_> = (stage.followed(TOP).into_iter())
        .skip_while(|seen| *seen == "gold_block")
        .collect();
    assert!(!of_the_nether.contains(&"gold_block"), "{of_the_nether:?}");
    assert_eq!(stage.sees(UNDER), "hidden");
    assert!(stage.viewer.is_whole());
}

#[test]
fn a_teleport_is_a_jump() {
    let mut stage = Stage::watched(&[]);
    stage.passes(10);
    assert!(!stage.viewer.jumped());

    stage.frame([teleport(Vec3::new(20.5, 64.0, 8.5))]);
    stage.silent(4);

    assert!(stage.viewer.jumped());
    assert_eq!(stage.viewer.bot().unwrap().position().x(), 20.5);
}

#[test]
fn whoever_is_invisible_is_neither_told_nor_counted() {
    let mut stage = Stage::watched(&[]);

    stage.frame([
        entity(20, EntityKind::Player, (4, 64, 4)),
        flags(20, INVISIBLE),
        entity(21, EntityKind::Cow, (5, 64, 4)),
        flags(21, INVISIBLE),
        entity(22, EntityKind::Cow, (6, 64, 4)),
        entity(23, EntityKind::Interaction, (7, 64, 4)),
    ]);
    stage.passes(20);
    assert_eq!(stage.entities(), [(22, None)]);
    assert_eq!(stage.viewer.left_out(), (0, 0));

    stage.frame([flags(20, 0), flags(22, INVISIBLE)]);
    stage.passes(20);
    assert_eq!(stage.entities(), [(20, None)]);
}

/// The server says that somebody is invisible behind saying that they came.
#[test]
fn whoever_comes_waits_until_the_server_has_said_how_they_look() {
    let mut stage = Stage::watched(&[]);

    stage.frame([entity(20, EntityKind::Player, (4, 64, 4))]);
    stage.silent(100);
    assert_eq!(stage.entities(), []);
    stage.frame([flags(20, INVISIBLE)]);
    stage.passes(30);

    assert_eq!(stage.entities(), []);
}

#[rstest]
fn everybody_waits_behind_something_unreadable_until_their_looks_are_told_again(
    #[values(false, true)] rests: bool,
) {
    let mut stage = Stage::watched(&[]);
    stage.frame([20, 21, 22].map(|id| entity(id, EntityKind::Cow, (id - 15, 64, 4))));
    stage.passes(20);
    assert_eq!(stage.entities().len(), 3);
    if rests {
        stage.rests();
    }

    stage.unread(Lost::Looks);
    // However long that's ago, and however often somebody began to watch since.
    for _ in 0..2 {
        if rests {
            stage.rests();
        }
        stage.passes(A_PICTURE);
        assert_eq!(stage.entities(), []);
    }
    stage.frame([
        flags(20, 0),
        removed(&[MinecraftEntityId(21)]),
        entity(21, EntityKind::Cow, (6, 64, 4)),
        // Something else of it, its air.
        data(22, 1, EntityDataValue::Int(300)),
    ]);
    stage.passes(30);

    assert_eq!(stage.entities(), [(20, None), (21, None)]);
    stage.frame([removed(&[MinecraftEntityId(22)])]);
    stage.passes(1);
    assert!(!stage.doubts(), "whoever is gone is in no doubt");
}

/// Whose looks nobody could read is in doubt in a crowd too, however long ago it came.
#[test]
fn somebody_in_doubt_stays_so_in_a_crowd() {
    let mut stage = Stage::watched(&[]);
    stage.frame([entity(20, EntityKind::Player, (4, 64, 4))]);
    stage.unread(Lost::Looks);

    stage.frame((100..5_200).map(|id| entity(id, EntityKind::Chicken, (200, 64, 8))));
    stage.frame([entity(21, EntityKind::Cow, (5, 64, 4))]);
    stage.silent(5);
    assert_eq!(stage.entities(), [], "all of a crowd wait");
    stage.passes(30);

    assert_eq!(stage.entities(), [(21, None)]);
}

/// Somebody comes, and the packet that says they're invisible can't be read: in the same frame
/// or a later one.
#[rstest]
fn whoever_comes_with_looks_nobody_can_read_isnt_told(
    #[values(false, true)] is_watched: bool,
    #[values(false, true)] is_later: bool,
) {
    let mut stage = if is_watched {
        Stage::watched(&[])
    } else {
        Stage::new(&[])
    };
    let comes = [entity(20, EntityKind::Player, (4, 64, 4))];

    if is_later {
        stage.frame(comes);
        stage.unread(Lost::Looks);
    } else {
        stage.frame_without(Lost::Looks, comes);
    }
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.entities(), []);
}

/// A bot that stands still gets no chunk again, so its view lacks them until it reconnects, and
/// only the log can say why. One line a connection, whether or not anybody watches, and nothing
/// of what the packet held.
#[rstest]
#[case::which_one(Lost::Nameless, "unnamed")]
#[case::a_block(Lost::Block, "block_update")]
#[case::some(Lost::Blocks, "section_blocks_update")]
#[case::a_chunk(Lost::Chunk, "level_chunk_with_light")]
#[case::that_one_goes(Lost::Gone, "forget_level_chunk")]
#[case::where_it_is(Lost::Place, "player_position")]
#[case::another_world(Lost::World, "respawn")]
fn what_the_view_lacks_from_then_on_is_warned_of_once_a_connection(
    #[case] lost: Lost,
    #[case] packet: &str,
    #[values(false, true)] is_watched: bool,
) {
    const TARGET: &str = "fleet_mc::view::doubts";
    log_capture::install().unwrap();
    for connection in 1..=2 {
        let mut stage = Stage::new(&[]);
        if is_watched {
            stage.passes(A_PICTURE);
        }
        stage.unread(Lost::Looks);
        stage.passes(2);
        assert_eq!(log_capture::count(TARGET, ""), connection - 1);

        for _ in 0..3 {
            stage.unread(lost);
            stage.passes(2);
        }
        assert_eq!(log_capture::count(TARGET, ""), connection);
        for part in [
            "bot_id=018bcfe5-6800-7bab-abab-abababababab ",
            &format!("packet={packet}"),
        ] {
            let said = log_capture::count_at(TARGET, Level::WARN, part);
            assert_eq!(said, connection, "{part}");
        }
    }
}

/// Nobody watched when a block went and what the server said of the ore behind it couldn't be
/// read: whoever watches later isn't told of a diamond. What came since is as it is.
#[rstest]
#[case::one(Lost::Block)]
#[case::some(Lost::Blocks)]
fn a_first_picture_leaves_out_what_was_in_doubt_while_nobody_watched(#[case] lost: Lost) {
    let mut stage = Stage::new(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow(UNDER);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(lost);
    let there = (20, 63, 8);
    stage.frame([chunk(1, 0, &[(there, BlockKind::GoldBlock)])]);
    for _ in 0..100 {
        stage.frame([ack(0)]);
        stage.app.world_mut().run_schedule(GameTick);
    }

    stage.passes(A_PICTURE);
    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
    assert_eq!(stage.followed(TOP), ["missing"]);
    assert_eq!(stage.sees(there), "gold_block");

    // The server sends the chunk again, as it's now.
    stage.frame([chunk(
        0,
        0,
        &[(TOP, BlockKind::Air), (UNDER, BlockKind::Dirt)],
    )]);
    stage.passes(A_PICTURE);
    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["air", "dirt"]);
}

/// The watch of who looked when it happened ends, and the doubt doesn't.
#[test]
fn what_is_in_doubt_stays_so_for_whoever_watches_next() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(Lost::Blocks);
    stage.passes(30);
    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["missing"; 2]);

    stage.rests();
    stage.follow(UNDER);
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
    assert_eq!(
        stage.sees((20, 63, 8)),
        "missing",
        "nobody knows where it was"
    );
}

/// A block at a chunk's border went, and what the server said of the one behind it, in the next
/// chunk, couldn't be read. Its own chunk leaves and comes again: that one holds the truth, and
/// the next one still the fake.
#[rstest]
fn a_doubt_about_the_chunk_beside_outlives_the_blocks_own(#[values(false, true)] rests: bool) {
    let (at_border, behind) = ((15, 63, 8), (16, 63, 8));
    let blocks = [
        ((16, 64, 8), BlockKind::Stone),
        ((16, 63, 7), BlockKind::Stone),
        (behind, BlockKind::DiamondOre),
    ];
    let mut stage = Stage::watched(&blocks);
    stage.follow(behind);
    stage.frame([update(at_border, BlockKind::Air)]);
    stage.unread(Lost::Blocks);
    stage.passes(10);
    if rests {
        stage.rests();
    }

    stage.frame([forget(0, 0)]);
    stage.passes(1);
    stage.frame([chunk(0, 0, &[(at_border, BlockKind::Air)])]);
    stage.passes(A_PICTURE);

    assert_eq!(stage.sees(at_border), "air");
    let seen = stage.followed(behind);
    assert!(!seen.contains(&"diamond_ore"), "{seen:?}");
}

/// Somebody begins to watch right between a block that goes and the lost packet about what's
/// behind it.
#[test]
fn a_doubt_about_what_was_said_right_before_the_watch_holds() {
    let mut stage = Stage::new(&[(UNDER, BlockKind::DiamondOre)]);
    stage.follow(UNDER);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.silent(1);
    stage.unread(Lost::Blocks);

    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
}

/// What came again behind a loss is known only until the next one.
#[test]
fn a_chunk_that_came_between_two_losses_is_in_doubt_again() {
    let mut stage = Stage::new(&[]);
    stage.follow(UNDER);
    stage.unread(Lost::Blocks);
    stage.frame([chunk(0, 0, &[(UNDER, BlockKind::DiamondOre)])]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(Lost::Blocks);

    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
}

/// Also block by block, as the search for the sky reads it.
#[rstest]
fn a_chunk_in_doubt_is_missing_block_by_block_too(#[values(false, true)] is_lost: bool) {
    let stage = Stage::new(&[(TOP, BlockKind::GoldBlock)]);
    let world = stage.app.world();
    let holder = world.get::<WorldHolder>(stage.bot).unwrap();
    let at = block(BlockPos::new(TOP.0, TOP.1, TOP.2));
    let lost = is_lost.then(LostBlocks::all);
    let scene = Surroundings {
        world,
        bot: stage.bot,
        blocks: &holder.shared.read(),
        said: std::collections::HashMap::new(),
        openings: &Openings::default(),
        newcomers: &Newcomers::default(),
        lost: lost.as_ref(),
        #[cfg(feature = "fault-injection")]
        nothing_hides: false,
    };
    let gold = BlockState::from(BlockKind::GoldBlock);
    let seen = if is_lost {
        Block::Missing
    } else {
        scene::block_of(gold)
    };
    assert_eq!(scene.has_chunk(ChunkPos::holding(at)), !is_lost);
    assert_eq!(scene.block(at), seen);
}

/// A chunk that came before something was lost isn't taken for one that came behind it, whoever
/// begins to watch in between, and whenever a watch ends.
#[test]
fn a_chunk_that_came_before_the_loss_is_in_doubt() {
    let mut stage = Stage::new(&[]);
    stage.follow(UNDER);
    stage.frame_without(
        Lost::Blocks,
        [chunk(
            0,
            0,
            &[(TOP, BlockKind::Air), (UNDER, BlockKind::DiamondOre)],
        )],
    );

    stage.looks();
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
}

/// What's said behind a lost packet may belong to it, also to a block that goes once nobody
/// watches any more.
#[test]
fn a_block_that_goes_right_behind_the_watchs_end_is_in_doubt_too() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    for _ in 0..LEASE {
        stage.app.world_mut().run_schedule(GameTick);
    }
    stage.unread(Lost::Blocks);
    stage.app.world_mut().run_schedule(GameTick);
    assert!(stage.app.world().get::<Watch>(stage.bot).is_none());
    stage.frame([update(TOP, BlockKind::Air)]);

    stage.viewer = Viewer::new();
    stage.follow(UNDER);
    stage.ask.watch += 1;
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.followed(UNDER), ["missing"]);
}

/// A packet without a name may have been anything, the bot's own place too: nothing at all is
/// told behind it, until all of another world comes.
#[rstest]
fn another_world_is_in_no_doubt(#[values(false, true)] is_watched: bool) {
    let mut stage = Stage::new(&[]);
    if is_watched {
        stage.passes(A_PICTURE);
    }
    stage.unread(Lost::Nameless);
    stage.ask.watch += 1;
    stage.viewer = Viewer::new();
    stage.passes(A_PICTURE);
    assert_eq!(stage.viewer.dimension(), None);
    for lost in [Lost::Blocks, Lost::Looks] {
        stage.unread(lost);
    }

    stage.frame([respawn()]);
    stage.arrives(&[(TOP, BlockKind::Netherrack)]);
    stage.frame([entity(20, EntityKind::Cow, (4, 64, 4))]);
    assert!(!stage.doubts());
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.sees(TOP), "netherrack");
    assert_eq!(stage.entities(), [(20, None)]);
}

/// The server says where a boat is, and nothing more of whoever sits in it.
#[test]
fn whoever_sits_in_a_vehicle_is_where_it_is() {
    let mut stage = Stage::watched(&[]);
    let (boat, rider, on_top) = (20, 21, 22);
    stage.frame([
        entity(rider, EntityKind::Villager, (200, 64, 4)),
        entity(on_top, EntityKind::Parrot, (-200, 64, 4)),
        entity(boat, EntityKind::OakBoat, (4, 64, 4)),
        passengers(MinecraftEntityId(boat), &[MinecraftEntityId(rider), BOT]),
        passengers(MinecraftEntityId(rider), &[MinecraftEntityId(on_top)]),
    ]);
    stage.passes(30);

    let mut heights: Vec<(i32, [i32; 3])> = (stage.viewer.entities())
        .filter(|entity| entity.id() != *BOT)
        .map(|entity| (entity.id(), entity.spot().at))
        .collect();
    heights.sort_unstable();
    let parts = |y: f64| {
        let place = fleet_core::script::Position::try_new(4.5, y, 4.5).unwrap();
        Spot::new(place, Angle(0), Angle(0)).at
    };
    let seat = 64.0 + 0.75 * 0.5625;
    assert_eq!(
        heights,
        [
            (boat, parts(64.0)),
            (rider, parts(seat)),
            (on_top, parts(seat + 0.75 * 1.95))
        ]
    );
    assert_eq!(stage.viewer.bot().unwrap().position().x(), 8.5);
}

/// A number alone would say that there's a cave.
/// However many there are, and however near: they don't take the place of anybody else.
#[test]
fn whatever_is_inside_the_rock_is_neither_told_nor_counted() {
    let (cave, surface) = ((4, 50, 4), (28, 64, 8));
    let chests = (0..16).flat_map(|x| {
        (0..16).flat_map(move |z| (52..61).map(move |y| ((x, y, z), BlockKind::Chest)))
    });
    let mut blocks: Vec<(At, BlockKind)> = chests.collect();
    assert!(blocks.len() > MAX_BLOCK_ENTITIES);
    blocks.extend([
        (cave, BlockKind::CaveAir),
        ((4, 51, 4), BlockKind::CaveAir),
        (surface, BlockKind::Chest),
    ]);
    let mut stage = Stage::watched(&blocks);

    let crowd = (20..620).map(|id| entity(id, EntityKind::Zombie, cave));
    stage.frame(crowd.chain([entity(620, EntityKind::Cow, (26, 64, 8))]));
    stage.passes(30);

    assert_eq!(stage.entities(), [(620, None)]);
    assert_eq!(stage.viewer.block_entities().count(), 1);
    assert_eq!(stage.viewer.left_out(), (0, 0));
}

/// A server can fill a world with chests, and looking at each took a quarter of a second, every
/// second, on the thread the bot plays on.
#[test]
fn a_world_of_chests_is_looked_at_only_near_the_bot() {
    let mut stage = Stage::watched(&[]);
    let full = chunk_of(BlockKind::Chest);
    for (x, z) in (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))) {
        stage.frame([at_chunk(&full, x, z)]);
    }
    stage.passes(A_PICTURE);

    assert_eq!(stage.viewer.block_entities().count(), MAX_BLOCK_ENTITIES);
    // Nine chunks of 24 sections have 880,000 more; those near the 2,048th are found.
    let (_, left_out) = stage.viewer.left_out();
    assert!((1..27 * 4096).contains(&left_out), "{left_out}");
}

/// The bot mines a chest, and the server hasn't said that it's gone: it's still one.
#[test]
fn a_chest_the_bot_only_guesses_to_be_gone_is_still_one() {
    let chest = (8, 64, 9);
    let mut stage = Stage::watched(&[(chest, BlockKind::Chest)]);
    let chests = |stage: &Stage| -> usize { stage.viewer.block_entities().count() };
    assert_eq!(chests(&stage), 1);

    stage.mines(chest);
    stage.passes(25);
    assert_eq!((stage.sees(chest).as_str(), chests(&stage)), ("chest", 1));

    stage.frame([update(chest, BlockKind::Air), ack(1)]);
    stage.passes(25);
    assert_eq!((stage.sees(chest).as_str(), chests(&stage)), ("air", 0));
}

/// The bot always sees itself, whatever it's made to look like.
#[test]
fn the_bot_itself_is_always_there() {
    let mut stage = Stage::watched(&[]);

    let world = stage.app.world_mut();
    world
        .entity_mut(stage.bot)
        .insert(azalea::entity::metadata::Invisible(true));
    stage.passes(10);

    assert!(stage.viewer.entities().any(|entity| entity.id() == *BOT));
}

#[test]
fn of_a_crowd_the_nearest_are_told_and_the_rest_counted() {
    let mut stage = Stage::watched(&[]);

    stage.frame((0..600).map(|id| {
        let far = if id < 88 { 15 } else { 9 };
        entity(100 + id, EntityKind::Chicken, (far, 64, 8))
    }));
    stage.passes(30);

    // One of the 512 is the bot.
    assert_eq!(stage.viewer.left_out(), (89, 0));
    let nearest = stage.entities().iter().filter(|(id, _)| *id >= 188).count();
    assert_eq!(nearest, 511);
}

#[test]
fn a_bot_nobody_watches_has_nothing_to_keep() {
    let mut stage = Stage::new(&[]);
    let is_watched = |stage: &Stage| stage.app.world().get::<Watch>(stage.bot).is_some();
    for _ in 0..5 {
        stage.frame([
            update(TOP, BlockKind::Air),
            entity(20, EntityKind::Cow, TOP),
        ]);
        stage.app.world_mut().run_schedule(GameTick);
    }
    assert!(!is_watched(&stage), "nobody has looked yet");
    assert!(!stage.doubts());

    stage.passes(A_PICTURE);
    assert!(is_watched(&stage) && stage.viewer.is_whole());
    for _ in 0..LEASE {
        stage.app.world_mut().run_schedule(GameTick);
    }
    assert!(is_watched(&stage), "whoever watches may be slow");
    stage.app.world_mut().run_schedule(GameTick);

    assert!(!is_watched(&stage) && !stage.doubts());
}

/// Another watch begins another picture, and what had to wait still does.
#[test]
fn another_watch_begins_anew_and_knows_what_has_to_wait() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.silent(5);

    stage.ask.watch = 2;
    stage.viewer = Viewer::new();
    stage.silent(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.sees(TOP), "stone");
    assert_eq!(stage.sees(UNDER), "hidden");
}

/// The way to the app gives a watch another number after a pause and behind a look that failed:
/// at any moment, before the last picture is half told, and one look after the other.
#[test]
fn another_number_begins_another_picture_at_any_moment() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    let mut pictures = BTreeSet::new();

    for number in 2..12 {
        stage.ask.watch = number;
        let first = look_at(stage.app.world_mut(), stage.bot, &stage.ask).unwrap();
        assert_eq!(first.place(), 0);
        assert!(pictures.insert(first.picture()), "a number is there twice");
        // Said too late: it's about none of the next one's messages.
        stage.ask.fates = vec![(first.ticket(), Fate::Lost)];
    }
    stage.ask.watch = 12;
    stage.viewer = Viewer::new();
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["stone", "hidden"]);
}

/// A server that configures the bot anew takes its world for that time. What became of the last
/// messages is said once, and then too: or those that went out would count as on their way for
/// good, and a lost one as told.
#[rstest]
#[case::sent(Fate::Sent)]
#[case::lost(Fate::Lost)]
fn what_became_of_the_messages_is_heard_while_the_bot_is_in_no_world(#[case] fate: Fate) {
    let mut stage = Stage::new(&[]);
    while stage.ask.fates.len() < MAX_IN_FLIGHT {
        stage.frame([ack(0)]);
        stage.app.world_mut().run_schedule(GameTick);
        let ask = ViewAsk {
            fates: Vec::new(),
            ..stage.ask.clone()
        };
        while let Some(draft) = look_at(stage.app.world_mut(), stage.bot, &ask) {
            if fate == Fate::Sent {
                stage.viewer.take(draft.bytes()).unwrap();
            }
            stage.ask.fates.push((draft.ticket(), fate));
        }
    }

    let configuration = ClientboundStartConfiguration {};
    stage.frame([ClientboundGamePacket::StartConfiguration(configuration)]);
    assert!(look_at(stage.app.world_mut(), stage.bot, &stage.ask).is_none());
    assert_eq!(stage.watch().encoder.in_flight(), 0);
    stage.ask.fates.clear();
    let bot = stage.bot;
    let mut bot = stage.app.world_mut().entity_mut(bot);
    // As azalea does at the configuration's end.
    bot.insert(JoinedClientBundle::default());
    stage.frame([login(BOT)]);
    stage.arrives(&[(TOP, BlockKind::GoldBlock)]);
    stage.passes(A_PICTURE);

    assert!(stage.viewer.is_whole());
    assert_eq!(stage.sees(TOP), "gold_block");
}

/// Whoever looks watches, whether or not there's something to see.
#[test]
fn a_look_in_no_world_keeps_the_watch() {
    let mut stage = Stage::watched(&[]);
    let configuration = ClientboundStartConfiguration {};
    stage.frame([ClientboundGamePacket::StartConfiguration(configuration)]);

    for _ in 0..=LEASE {
        assert!(look_at(stage.app.world_mut(), stage.bot, &stage.ask).is_none());
        stage.app.world_mut().run_schedule(GameTick);
    }

    assert!(stage.app.world().get::<Watch>(stage.bot).is_some());
}

/// So much opened at once that it isn't kept: the section is missing until the server has said
/// all, and nothing of it was made up.
#[test]
fn what_opens_in_a_flood_is_missing_for_a_moment() {
    let mut stage = Stage::watched(&[((8, 61, 8), BlockKind::DiamondOre)]);
    stage.follow(TOP);
    stage.follow((8, 61, 8));
    // The bot's own chunk comes last.
    let all = (0..49).flat_map(|index| {
        let (x, z) = ((index % 7 + 4) % 7 - 3, (index / 7 + 4) % 7 - 3);
        (0..16).flat_map(move |cx| {
            (0..16).flat_map(move |cz| {
                [63, 62].map(|y| update((16 * x + cx, y, 16 * z + cz), BlockKind::Air))
            })
        })
    });
    let opened: Vec<_> = all.collect();
    assert!(opened.len() > 16 * 1024);

    stage.frame(opened);
    stage.silent(1);
    stage.frame([
        update(TOP, BlockKind::Torch),
        update((8, 61, 8), BlockKind::Dirt),
    ]);
    stage.silent(60);
    assert_eq!(stage.followed(TOP), ["stone", "missing"]);
    stage.passes(100);

    assert_eq!(stage.followed(TOP), ["stone", "missing", "torch"]);
    assert_eq!(stage.followed((8, 61, 8)), ["hidden", "dirt"]);
}

/// A whole section's packet nobody could read told of the opening itself. So nobody knows where it
/// was, and what the server puts into the hole later opens nothing in its eyes.
#[rstest]
#[case::a_torch(BlockKind::Torch)]
#[case::water(BlockKind::Water)]
fn an_opening_that_was_lost_itself_is_in_doubt(#[case] later: BlockKind) {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.unread(Lost::Blocks);
    stage.passes(20);

    stage.frame([update(TOP, later)]);
    stage.passes(A_PICTURE);

    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["missing"; 2]);
}

/// A block at a chunk's border goes, and its chunk right behind it, before the server has said
/// all. Nobody could read what it said of the chunk beside. Then the first one comes again.
#[test]
fn a_doubt_about_the_chunk_beside_needs_no_opening_to_last() {
    let (at_border, behind) = ((15, 63, 8), (16, 63, 8));
    let mut stage = Stage::watched(&[
        ((16, 64, 8), BlockKind::Stone),
        ((16, 63, 7), BlockKind::Stone),
        (behind, BlockKind::DiamondOre),
    ]);
    stage.frame([update(at_border, BlockKind::Air)]);
    stage.frame([forget(0, 0)]);
    stage.unread(Lost::Blocks);
    stage.passes(10);

    stage.frame([chunk(0, 0, &[(at_border, BlockKind::Air)])]);
    stage.passes(A_PICTURE);

    assert_eq!(stage.sees(at_border), "air");
    assert_eq!(stage.sees(behind), "missing");
}

/// What fills the hole hides what's behind it, and the doubt about that stays: glowstone is no
/// rock to Paper, so it says nothing when that goes.
#[test]
fn a_hole_that_was_filled_leaves_what_is_behind_it_in_doubt() {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(Lost::Blocks);
    stage.passes(10);
    stage.frame([update(TOP, BlockKind::Glowstone)]);
    stage.passes(10);

    stage.frame([update(TOP, BlockKind::Air)]);
    stage.passes(A_PICTURE);

    assert_eq!(stage.sees(UNDER), "missing");
}

/// The server sends the chunk again, and then nothing of it is in doubt any more: not for who
/// watches, and not for who does next.
#[rstest]
fn a_chunk_that_came_again_is_as_it_came(#[values(false, true)] rests: bool) {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.unread(Lost::Blocks);
    stage.passes(10);

    stage.frame([chunk(
        0,
        0,
        &[(TOP, BlockKind::Air), (UNDER, BlockKind::Dirt)],
    )]);
    stage.passes(20);
    if rests {
        stage.rests();
    }
    stage.passes(A_PICTURE);

    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["air", "dirt"]);
}

/// Two blocks go in one of the server's ticks, one behind the other, and the word of the second
/// comes a moment later: what it was before is as made up as anything in the rock.
#[rstest]
fn a_made_up_block_that_goes_too_is_never_told(#[values(1, 2, 3)] later: usize) {
    let mut stage = Stage::watched(&[(UNDER, BlockKind::DiamondOre)]);
    stage.frame([update(TOP, BlockKind::Air)]);
    stage.passes(later);
    stage.frame([update(UNDER, BlockKind::Air)]);
    stage.passes(20);

    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["air", "air"]);
}

/// What was seen at a chunk's border before it came again says nothing of what's there now, also
/// where nobody has looked since.
#[test]
fn what_an_older_chunk_showed_says_nothing_of_the_new_one() {
    let (hole, behind) = ((16, 62, 8), (15, 62, 8));
    let open = [
        ((16, 63, 8), BlockKind::Air),
        (hole, BlockKind::Air),
        (behind, BlockKind::Dirt),
    ];
    let mut stage = Stage::watched(&open);
    assert_eq!(stage.sees(behind), "dirt");

    stage.frame([update(hole, BlockKind::Stone)]);
    stage.frame([chunk(0, 0, &[(behind, BlockKind::DiamondOre)])]);
    for at in [hole, behind] {
        stage.frame([update(at, BlockKind::Air)]);
        // Changes are told every fifth tick.
        for _ in 0..5 {
            stage.app.world_mut().run_schedule(GameTick);
        }
    }
    stage.passes(20);

    assert_eq!([hole, behind].map(|at| stage.sees(at)), ["air", "air"]);
}

/// At the border of two chunks: a hole that ends in the bot's own, open from above, and the block
/// beside it in the next.
const SHAFT: At = (15, 63, 8);
const HOLE: At = (15, 62, 8);
const BEHIND: At = (16, 62, 8);

/// What was seen beside a chunk that wasn't there says nothing of it, also if somebody looked
/// while it was on its way.
#[test]
fn a_chunk_that_wasnt_there_showed_nothing() {
    let mut stage = Stage::watched(&[(SHAFT, BlockKind::Air), (HOLE, BlockKind::Air)]);
    stage.frame([forget(1, 0)]);
    stage.passes(10);
    assert_eq!([HOLE, BEHIND].map(|at| stage.sees(at)), ["air", "missing"]);

    // For a moment the hole was closed, and then the server wrote the chunk.
    stage.frame([chunk(1, 0, &[(BEHIND, BlockKind::DiamondOre)])]);
    stage.looks();
    // Changes are told every fifth tick.
    for _ in 0..5 {
        stage.app.world_mut().run_schedule(GameTick);
    }
    stage.frame([update(BEHIND, BlockKind::Air)]);
    stage.passes(20);

    assert_eq!([HOLE, BEHIND].map(|at| stage.sees(at)), ["air", "air"]);
}

/// Why a chunk that the server sends again isn't the one azalea has then.
#[derive(Debug, Clone, Copy)]
enum Kept {
    Unread,
    Broken,
    /// It's out of azalea's range.
    Far,
}

/// A chunk the bot has is sent again and the old one stays, with what the server made up. What
/// opens beside it then was said with the new one.
#[rstest]
fn an_old_chunk_that_stays_is_in_doubt(
    #[values(Kept::Unread, Kept::Broken, Kept::Far)] kept: Kept,
    #[values(false, true)] is_watched: bool,
) {
    let mut stage = Stage::new(&[(SHAFT, BlockKind::Air), (BEHIND, BlockKind::DiamondOre)]);
    if is_watched {
        stage.passes(A_PICTURE);
    }
    let ClientboundGamePacket::LevelChunkWithLight(mut next) =
        chunk(1, 0, &[(BEHIND, BlockKind::Dirt)])
    else {
        unreachable!("a chunk");
    };
    match kept {
        Kept::Unread => stage.unread(Lost::Chunk),
        Kept::Broken => {
            next.chunk_data.buffer = Arc::new(Box::default());
            stage.frame([ClientboundGamePacket::LevelChunkWithLight(next)]);
        }
        Kept::Far => {
            let holder = stage.app.world().get::<WorldHolder>(stage.bot).unwrap();
            let partial = Arc::clone(&holder.partial);
            let far = (0..).map(|x| AzaleasChunkPos::new(-x, 0)).find(|center| {
                let chunks = &mut partial.write().chunks;
                chunks.update_view_center(*center);
                !chunks.in_range(&AzaleasChunkPos::new(1, 0))
            });
            assert!(far.is_some());
            stage.frame([ClientboundGamePacket::LevelChunkWithLight(next)]);
        }
    }

    stage.frame([chunk(0, 0, &[SHAFT, HOLE].map(|at| (at, BlockKind::Air)))]);
    stage.passes(A_PICTURE);

    assert_eq!([HOLE, BEHIND].map(|at| stage.sees(at)), ["air", "missing"]);
}

/// azalea takes a frame's packets by their kind and not as they came. A chunk that's there though
/// the server has taken it or its world away since is in doubt.
#[rstest]
#[case::it_was_taken(forget(1, 0))]
#[case::another_world(respawn())]
fn a_chunk_that_went_in_the_frame_it_came_in_is_in_doubt(
    #[case] goes: ClientboundGamePacket,
    #[values(false, true)] is_watched: bool,
) {
    let mut stage = Stage::new(&[]);
    if is_watched {
        stage.passes(A_PICTURE);
    }
    stage.frame([chunk(1, 0, &[(BEHIND, BlockKind::DiamondOre)]), goes]);
    let open = [SHAFT, HOLE].map(|at| (at, BlockKind::Air));
    stage.frame([teleport(FEET), chunk(0, 0, &open)]);
    let bot = stage.bot;
    let mut world = stage.app.world_mut().entity_mut(bot);
    world.insert((InLoadedChunk, HasClientLoaded));
    stage.passes(A_PICTURE);
    assert_eq!([HOLE, BEHIND].map(|at| stage.sees(at)), ["air", "missing"]);

    stage.frame([chunk(1, 0, &[(BEHIND, BlockKind::Dirt)])]);
    stage.passes(20);

    assert_eq!(stage.sees(BEHIND), "dirt");
    assert!(!stage.doubts());
}

/// A block goes and its chunk comes in one frame: azalea opens the new chunk with the old word.
#[rstest]
fn a_chunk_behind_a_change_in_its_frame_is_in_doubt(#[values(false, true)] is_taken: bool) {
    let made_up = [(UNDER, BlockKind::DiamondOre)];
    let mut stage = Stage::watched(&made_up);

    let mut frame = vec![update(TOP, BlockKind::Air)];
    frame.extend(is_taken.then(|| forget(0, 0)));
    frame.push(chunk(0, 0, &made_up));
    stage.frame(frame);
    stage.passes(20);
    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["missing"; 2]);

    // The other way round the change is the newer word.
    stage.frame([chunk(0, 0, &made_up), update(TOP, BlockKind::Air)]);
    stage.frame([update(UNDER, BlockKind::Dirt)]);
    stage.passes(20);

    assert_eq!([TOP, UNDER].map(|at| stage.sees(at)), ["air", "dirt"]);
}

/// A chunk comes with a hole at its border that's as old as itself. What's true behind it, in the
/// chunk beside, is a word of its own and comes in the server's next tick.
#[test]
fn what_a_chunk_opens_beside_it_waits_for_the_servers_word() {
    let (hole, behind) = ((16, 63, 8), (15, 63, 8));
    let around = [
        ((15, 64, 8), BlockKind::Stone),
        (behind, BlockKind::DiamondOre),
    ];
    let mut stage = Stage::watched(&around);
    stage.frame([forget(1, 0)]);
    stage.passes(10);

    stage.frame([chunk(1, 0, &[(hole, BlockKind::Air)])]);
    stage.passes(2);
    stage.frame([update(behind, BlockKind::Dirt)]);
    stage.passes(20);

    assert_eq!([hole, behind].map(|at| stage.sees(at)), ["air", "dirt"]);
}

/// The same the other way round: a block closes, and the chunk beside comes with what it made up
/// behind it before the server has said so.
#[test]
fn what_a_chunk_makes_up_waits_for_the_block_that_hides_it() {
    let (hole, behind) = ((16, 63, 8), (15, 63, 8));
    let lid = ((15, 64, 8), BlockKind::Stone);
    let mut stage = Stage::watched(&[lid, (hole, BlockKind::Air)]);
    assert_eq!(stage.sees(behind), "stone");

    stage.frame([chunk(0, 0, &[lid, (behind, BlockKind::DiamondOre)])]);
    stage.passes(2);
    stage.frame([update(hole, BlockKind::Stone)]);
    stage.passes(20);

    assert_eq!([hole, behind].map(|at| stage.sees(at)), ["stone", "hidden"]);
}
