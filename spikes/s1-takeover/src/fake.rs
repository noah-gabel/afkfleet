//! A server of our own, on a port the system picks and never the harness's, just enough of one to try the join without the
//! harness: it lets one player in, on a flat floor, and says nothing after that but what it
//! takes to stay connected. It also has what the harness lacks and a real server may have: a
//! required resource pack before the game phase and one in it, and a shopkeeper as a plugin
//! makes one, a player's entity whose entry in the player list is gone again at once.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use azalea::block::BlockState;
use azalea::buf::{AzBuf, Ctx};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::identifier::Identifier;
use azalea::core::position::{BlockPos, Vec3};
use azalea::entity::LookDirection;
use azalea::protocol::connect::{Connection, RawReadConnection};
use azalea::protocol::packets::config::{
    ClientboundConfigPacket, ClientboundFinishConfiguration, ClientboundRegistryData, ClientboundResourcePackPush,
    ClientboundUpdateTags, ServerboundConfigPacket, s_resource_pack,
};
use azalea::protocol::common::bitset::BitSet;
use azalea::protocol::packets::game::c_light_update::ClientboundLightUpdatePacketData;
use azalea::protocol::packets::game::c_player_info_update::{ActionEnumSet, PlayerInfoEntry};
use azalea::protocol::packets::game::c_level_chunk_with_light::ClientboundLevelChunkPacketData;
use azalea::protocol::packets::game::{
    ClientboundAddEntity, ClientboundBlockUpdate, ClientboundLightUpdate, ClientboundPlayerInfoRemove,
    ClientboundPlayerInfoUpdate, ClientboundChunkBatchFinished, ClientboundChunkBatchStart, ClientboundContainerSetContent, ClientboundGamePacket,
    ClientboundKeepAlive, ClientboundLevelChunkWithLight, ClientboundLogin, ClientboundPing, ClientboundSetChunkCacheCenter,
    ClientboundSetHealth, ClientboundStartConfiguration, ServerboundGamePacket,
};
use azalea::protocol::packets::handshake::{ClientboundHandshakePacket, ServerboundHandshakePacket};
use azalea::protocol::packets::login::c_apply_options::ConnectionOpts;
use azalea::protocol::packets::login::{ClientboundLoginFinished, ServerboundLoginPacket};
use azalea::registry::holder::Registries;
use azalea::registry::holder::default::{VANILLA_REGISTRY_CONTENTS, VANILLA_TAGS};
use azalea::world::Section;
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::cache::Here;
use crate::way_a;
use crate::wire::{Raw, decode, encode, spawn_writer};

/// Listens, and answers the address to join.
pub async fn start() -> SocketAddr {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(run(listener));
    address
}

async fn run(listener: TcpListener) {
    let (stream, _) = listener.accept().await.unwrap();
    let mut conn = Connection::<ServerboundHandshakePacket, ClientboundHandshakePacket>::wrap(stream);
    conn.read(Ctx::default()).await.unwrap();
    let mut conn = conn.login();
    let ServerboundLoginPacket::Hello(hello) = conn.read(Ctx::default()).await.unwrap() else { panic!() };
    conn.write(Ctx::default(), ClientboundLoginFinished {
        game_profile: azalea::auth::game_profile::GameProfile::new(hello.profile_id, hello.name),
        session_id: uuid::Uuid::from_u128(1),
        options: ConnectionOpts { encryption: false, compression: false },
    }).await.unwrap();
    conn.read(Ctx::default()).await.unwrap();
    let (mut reader, writer) = conn.into_split_raw();
    let tx = spawn_writer(writer, Default::default());

    let registries = Registries { contents: VANILLA_REGISTRY_CONTENTS.clone(), tags: VANILLA_TAGS.clone() };
    let ctx = Ctx::new(&registries);
    enter(&tx, &mut reader, &registries).await;
    let game = |packet: ClientboundGamePacket| {
        tx.send(Raw::from(azalea::protocol::write::serialize_packet(Ctx::new(&registries), &packet).unwrap())).unwrap();
    };
    let mut last = None;
    for id in 0.. {
        game(ClientboundGamePacket::KeepAlive(ClientboundKeepAlive { id }));
        game(ClientboundGamePacket::Ping(ClientboundPing { id: id as u32 }));
        let until = tokio::time::Instant::now() + Duration::from_secs(1);
        while let Ok(raw) = tokio::time::timeout_at(until, reader.read()).await {
            let raw = raw.unwrap();
            let packet = match decode::<ServerboundGamePacket>(ctx, &raw) {
                Ok(packet) => packet,
                Err(e) => {
                    println!("    server < not a packet: {e}");
                    UNREADABLE.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };
            use ServerboundGamePacket as P;
            match &packet {
                P::MovePlayerPos(p) => last = Some(p.pos),
                P::MovePlayerPosRot(p) => last = Some(p.pos),
                P::MovePlayerRot(_) | P::ClientTickEnd(_) | P::MovePlayerStatusOnly(_) => {}
                other => println!("    server < {other:?}"),
            }
        }
        println!("    server: the player is at {last:?}");
        if tokio::time::timeout(Duration::ZERO, RECONFIGURE.notified()).await.is_ok() {
            game(ClientboundGamePacket::StartConfiguration(ClientboundStartConfiguration));
            loop {
                let raw = reader.read().await.unwrap();
                match decode::<ServerboundGamePacket>(ctx, &raw).unwrap() {
                    ServerboundGamePacket::ConfigurationAcknowledged(_) => break,
                    other => println!("    server < before the acknowledgement {other:?}"),
                }
            }
            println!("    server: the player went back into the configuration");
            enter(&tx, &mut reader, &registries).await;
        }
    }
}

/// Tells the server to send its player back into the configuration phase.
pub static RECONFIGURE: Notify = Notify::const_new();

/// The packets that came and couldn't be read. A real server ends the connection at the first.
pub static UNREADABLE: AtomicU32 = AtomicU32::new(0);

/// The players the list holds in the end, and the one that has an entity but no entry any more.
pub const LISTED: Uuid = Uuid::from_u128(0x51);
pub const SHOPKEEPER: Uuid = Uuid::from_u128(0x52);

fn pack(id: u128) -> ClientboundResourcePackPush {
    ClientboundResourcePackPush {
        id: Uuid::from_u128(id),
        // Nobody fetches it: azalea says it has loaded a pack without looking at it.
        url: "http://127.0.0.1:9/pack.zip".into(),
        hash: String::new(),
        required: true,
        prompt: None,
    }
}

/// The configuration phase and the first of the game phase.
async fn enter(tx: &UnboundedSender<Raw>, reader: &mut RawReadConnection, registries: &Registries) {
    for (registry_id, entries) in way_a::registries(&registries.contents) {
        if !entries.is_empty() {
            tx.send(encode::<ClientboundConfigPacket>(Ctx::default(), ClientboundRegistryData { registry_id, entries })).unwrap();
        }
    }
    let ctx = Ctx::new(registries);
    tx.send(encode::<ClientboundConfigPacket>(ctx, ClientboundUpdateTags { tags: registries.tags.clone() })).unwrap();
    tx.send(encode::<ClientboundConfigPacket>(ctx, pack(1))).unwrap();
    loop {
        let raw = reader.read().await.unwrap();
        if matches!(decode::<ServerboundConfigPacket>(ctx, &raw),
            Ok(ServerboundConfigPacket::ResourcePack(p)) if p.action == s_resource_pack::Action::SuccessfullyLoaded)
        {
            break;
        }
    }
    tx.send(encode::<ClientboundConfigPacket>(ctx, ClientboundFinishConfiguration)).unwrap();
    loop {
        let raw = reader.read().await.unwrap();
        if matches!(decode::<ServerboundConfigPacket>(ctx, &raw), Ok(ServerboundConfigPacket::FinishConfiguration(_))) {
            break;
        }
    }
    let game = |packet: ClientboundGamePacket| {
        tx.send(Raw::from(azalea::protocol::write::serialize_packet(Ctx::new(registries), &packet).unwrap())).unwrap();
    };
    let overworld = Identifier::new("minecraft:overworld");
    game(ClientboundGamePacket::Login(ClientboundLogin {
        entity_id: MinecraftEntityId(7),
        hardcore: false,
        levels: vec![overworld.clone()],
        max_players: 20,
        chunk_radius: 4,
        simulation_distance: 4,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        common: way_a::spawn_info(ctx, registries, overworld, 0),
        online_mode: false,
        enforces_secure_chat: false,
    }));
    game(ClientboundGamePacket::SetChunkCacheCenter(ClientboundSetChunkCacheCenter { x: 0, z: 0 }));
    let here = Here {
        position: Vec3::new(8.5, -48., 8.5),
        look: LookDirection::default(),
        on_ground: true,
        slot: 0,
        teleport_id: 1,
    };
    game(ClientboundGamePacket::PlayerPosition(here.teleport()));
    game(ClientboundGamePacket::SetHealth(ClientboundSetHealth { health: 17.5, food: 18, saturation: 2. }));
    game(ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: 0,
        state_id: 3,
        items: vec![Default::default(); 46],
        carried_item: Default::default(),
    }));
    let mut buffer = Vec::new();
    for section in 0..24 {
        let mut chunk = Section::default();
        if section == 0 {
            let stone = BlockState::from(azalea::registry::builtin::BlockKind::Stone);
            for x in 0..16 {
                for y in 0..16 {
                    for z in 0..16 {
                        let pos = azalea::core::position::ChunkSectionBlockPos { x, y, z };
                        let _ = chunk.get_and_set_block_state(pos, stone);
                    }
                }
            }
        }
        chunk.azalea_write(ctx, &mut buffer).unwrap();
    }
    let buffer = std::sync::Arc::new(buffer.into_boxed_slice());
    game(ClientboundGamePacket::ChunkBatchStart(ClientboundChunkBatchStart));
    for x in -4..=4 {
        for z in -4..=4 {
            game(ClientboundGamePacket::LevelChunkWithLight(ClientboundLevelChunkWithLight {
                x,
                z,
                chunk_data: ClientboundLevelChunkPacketData {
                    heightmaps: Vec::new(),
                    buffer: buffer.clone(),
                    block_entities: Vec::new(),
                },
                light_data: Default::default(),
            }));
        }
    }
    game(ClientboundGamePacket::ChunkBatchFinished(ClientboundChunkBatchFinished { batch_size: 81 }));

    game(ClientboundGamePacket::ResourcePackPush(pack(2)));
    // Two chunks at the edge of the view: a lamp's light, and then the lamp is gone.
    for x in [2, 3] {
        game(ClientboundGamePacket::LightUpdate(ClientboundLightUpdate {
            x,
            z: 2,
            light_data: ClientboundLightUpdatePacketData {
                block_y_mask: BitSet { data: vec![0b100].into() },
                block_updates: std::sync::Arc::new(vec![vec![0x77; 2048].into_boxed_slice()].into_boxed_slice()),
                ..Default::default()
            },
        }));
        game(ClientboundGamePacket::BlockUpdate(ClientboundBlockUpdate {
            pos: BlockPos::new(x * 16 + 5, -47, 37),
            block_state: BlockState::from(azalea::registry::builtin::BlockKind::OakPlanks),
        }));
    }
    let entry = |uuid: Uuid, name: &str| {
        ClientboundGamePacket::PlayerInfoUpdate(ClientboundPlayerInfoUpdate {
            actions: ActionEnumSet {
                add_player: true,
                initialize_chat: false,
                update_game_mode: false,
                update_listed: true,
                update_latency: false,
                update_display_name: false,
                update_list_order: false,
                update_hat: false,
            },
            entries: vec![PlayerInfoEntry {
                profile: azalea::auth::game_profile::GameProfile::new(uuid, name.to_owned()),
                listed: true,
                ..Default::default()
            }],
        })
    };
    for (uuid, name, id) in [(LISTED, "Listed", 100), (SHOPKEEPER, "Shopkeeper", 101)] {
        game(entry(uuid, name));
        game(ClientboundGamePacket::AddEntity(ClientboundAddEntity {
            id: MinecraftEntityId(id),
            uuid,
            entity_type: azalea::registry::builtin::EntityKind::Player,
            position: Vec3::new(f64::from(id) - 90.5, -48., 12.5),
            movement: Default::default(),
            x_rot: 0,
            y_rot: 0,
            y_head_rot: 0,
            data: 0,
        }));
    }
    game(ClientboundGamePacket::PlayerInfoRemove(ClientboundPlayerInfoRemove { profile_ids: vec![SHOPKEEPER] }));
}
