//! Way A: the join and the world rebuilt from what azalea holds.
//!
//! What azalea doesn't keep is either left out or made up, and each place says so: the light,
//! the block entities, the entities' data, most of an enchantment, the enabled features, the
//! dimension's look, the commands, the recipes and everything on the screen around the world.

use std::sync::Arc;

use azalea::buf::{AzBuf, AzBufVar, Ctx};
use azalea::codec::Codec;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::core::heightmap_kind::HeightmapKind;
use azalea::core::identifier::Identifier;
use azalea::ecs::prelude::*;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::Health;
use azalea::entity::{EntityKindComponent, EntityUuid, LocalEntity, LookDirection, Physics, PlayerAbilities, Position};
use azalea::local_player::{Experience, Hunger, PermissionLevel, TabList, WorldHolder};
use azalea::protocol::common::bitset::BitSet;
use azalea::protocol::common::player_spawn_info::CommonPlayerSpawnInfo;
use azalea::protocol::packets::config::{
    ClientboundConfigPacket, ClientboundRegistryData, ClientboundUpdateEnabledFeatures, ClientboundUpdateTags,
};
use azalea::protocol::packets::game::c_game_event::EventType;
use azalea::protocol::packets::game::c_level_chunk_with_light::ClientboundLevelChunkPacketData;
use azalea::protocol::packets::game::c_light_update::ClientboundLightUpdatePacketData;
use azalea::protocol::packets::game::c_player_abilities::PlayerAbilitiesFlags;
use azalea::protocol::packets::game::c_player_info_update::{ActionEnumSet, PlayerInfoEntry};
use azalea::protocol::packets::game::{
    ClientboundAddEntity, ClientboundContainerSetContent, ClientboundEntityEvent, ClientboundGameEvent,
    ClientboundGamePacket, ClientboundLevelChunkWithLight, ClientboundLogin, ClientboundOpenScreen,
    ClientboundPlayerAbilities, ClientboundPlayerInfoUpdate, ClientboundSetChunkCacheCenter,
    ClientboundSetExperience, ClientboundSetHealth, ClientboundSetHeldSlot,
};
use azalea::protocol::packets::Packet;
use azalea::protocol::write::serialize_packet;
use azalea::registry::data::DimensionKind;
use azalea::registry::holder::{RegistryType, dimension_type};
use azalea::world::WorldName;
use simdnbt::owned::NbtTag;

use crate::cache::Here;
use crate::wire::{Raw, encode};

fn entries<T: Codec + Clone>(registry: &RegistryType<T>) -> Vec<(Identifier, Option<NbtTag>)> {
    registry.map.iter().map(|(id, value)| (id.clone(), value.codec_write::<NbtTag>().ok())).collect()
}

/// The configuration phase. azalea keeps the tags and most registries as they came; three it
/// keeps parsed, and what it writes of them is not what it read.
pub fn configuration(world: &World, entity: Entity) -> Vec<Raw> {
    let holder = world.get::<WorldHolder>(entity).unwrap().shared.clone();
    let holder = holder.read();
    let contents = &holder.registries.contents;
    let mut registries = vec![
        (Identifier::new("minecraft:dimension_type"), entries(&contents.dimension_type)),
        (Identifier::new("minecraft:enchantment"), entries(&contents.enchantment)),
        (Identifier::new("minecraft:worldgen/biome"), entries(&contents.biome)),
        (Identifier::new("minecraft:recipe"), entries(&contents.recipe)),
    ];
    registries.extend(contents.extra.iter().map(|(id, registry)| (id.clone(), entries(registry))));
    let mut out = vec![encode::<ClientboundConfigPacket>(
        Ctx::default(),
        // Made up: azalea doesn't keep what the server enabled.
        ClientboundUpdateEnabledFeatures { features: vec![Identifier::new("minecraft:vanilla")] },
    )];
    for (registry_id, entries) in registries {
        if !entries.is_empty() {
            out.push(encode::<ClientboundConfigPacket>(
                Ctx::default(),
                ClientboundRegistryData { registry_id, entries },
            ));
        }
    }
    out.push(encode::<ClientboundConfigPacket>(
        Ctx::new(&holder.registries),
        ClientboundUpdateTags { tags: holder.registries.tags.clone() },
    ));
    out
}

pub fn replay(world: &mut World, entity: Entity, here: &Here) -> Vec<Raw> {
    let holder = world.get::<WorldHolder>(entity).unwrap().clone();
    let shared = holder.shared.read();
    let registries = shared.registries.clone();
    let ctx = Ctx::new(&registries);
    let mut out: Vec<Raw> = Vec::new();
    let mut send = |packet: ClientboundGamePacket| out.push(Raw::from(serialize_packet(ctx, &packet).unwrap()));

    let own = *world.get::<MinecraftEntityId>(entity).unwrap();
    let dimension = world.get::<WorldName>(entity).unwrap().0.clone();
    // Made up from the world's name: which type of dimension it is, azalea forgets. A server's
    // own world ("world_farm") has a name that is no type's, so its height decides.
    let types = &registries.contents.dimension_type.map;
    let kind = types.get_index_of(&dimension).or_else(|| {
        types.values().position(|kind: &dimension_type::DimensionKindElement| {
            kind.min_y == shared.chunks.min_y() && kind.height == shared.chunks.height()
        })
    });
    send(ClientboundLogin {
        entity_id: own,
        hardcore: false,                     // not kept
        levels: vec![dimension.clone()],     // not kept
        max_players: 20,                     // not kept
        chunk_radius: holder.partial.read().chunks.view_range().saturating_sub(3),
        simulation_distance: 10,             // not kept
        reduced_debug_info: false,           // not kept
        show_death_screen: true,             // not kept
        do_limited_crafting: false,          // not kept
        common: CommonPlayerSpawnInfo {
            dimension_type: {
                let mut id = Vec::new();
                (kind.unwrap_or(0) as u32).azalea_write_var(ctx, &mut id).unwrap();
                DimensionKind::azalea_read(ctx, &mut std::io::Cursor::new(&id)).unwrap()
            },
            dimension,
            game_type: world.get::<GameMode>(entity).copied().unwrap_or_default(),
            previous_game_type: None.into(),
            is_flat: false,                  // not kept: where the sky turns dark
            last_death_location: None,       // not kept
            portal_cooldown: 0,              // not kept
            sea_level: 63,                   // not kept
        },
        online_mode: false,                  // not kept
        enforces_secure_chat: false,
    }.into_variant());

    if let Some(abilities) = world.get::<PlayerAbilities>(entity) {
        send(ClientboundPlayerAbilities {
            flags: PlayerAbilitiesFlags {
                invulnerable: abilities.invulnerable,
                flying: abilities.flying,
                can_fly: abilities.can_fly,
                instant_break: abilities.instant_break,
            },
            flying_speed: abilities.flying_speed,
            walking_speed: abilities.walking_speed,
        }.into_variant());
    }
    if let Some(level) = world.get::<PermissionLevel>(entity) {
        send(ClientboundEntityEvent { entity_id: own, event_id: 24 + **level }.into_variant());
    }
    send(ClientboundSetHeldSlot { slot: here.slot.into() }.into_variant());
    if let Some(players) = world.get::<TabList>(entity) {
        send(ClientboundPlayerInfoUpdate {
            // Not kept: who is listed, the order, the hats and the chat keys.
            actions: ActionEnumSet {
                add_player: true,
                initialize_chat: false,
                update_game_mode: true,
                update_listed: true,
                update_latency: true,
                update_display_name: true,
                update_list_order: false,
                update_hat: false,
            },
            entries: players.values().map(|player| PlayerInfoEntry {
                profile: player.profile.clone(),
                game_mode: player.gamemode,
                listed: true,
                latency: player.latency,
                display_name: player.display_name.clone(),
                ..PlayerInfoEntry::default()
            }).collect(),
        }.into_variant());
    }
    send(ClientboundGameEvent { event: EventType::WaitForLevelChunks, param: 0. }.into_variant());
    {
        let partial = holder.partial.read();
        let center = partial.chunks.view_center();
        send(ClientboundSetChunkCacheCenter { x: center.x, z: center.z }.into_variant());
    }
    send(here.teleport().into_variant());

    let partial = holder.partial.read();
    let center = partial.chunks.view_center();
    let mut chunks: Vec<_> = partial.chunks.chunks().enumerate()
        .filter_map(|(index, chunk)| Some((partial.chunks.chunk_pos_from_index(index), chunk.clone()?)))
        .collect();
    chunks.sort_by_key(|(pos, _)| (pos.x - center.x).abs().max((pos.z - center.z).abs()));
    for (pos, chunk) in chunks {
        let chunk = chunk.read();
        let mut buffer = Vec::new();
        for section in &chunk.sections {
            section.azalea_write(ctx, &mut buffer).unwrap();
        }
        // Not kept: the light. Made up as full sky light everywhere, so that a player sees
        // something: a cave is as bright as the day.
        let sections = chunk.sections.len() + 2;
        let sky = vec![vec![0xff_u8; 2048].into_boxed_slice(); sections];
        let all = |on: bool| {
            let mut data = vec![0_u8; sections.div_ceil(8)];
            for section in 0..sections {
                if on {
                    data[section / 8] |= 1 << (section % 8);
                }
            }
            BitSet { data: data.into() }
        };
        send(ClientboundLevelChunkWithLight {
            x: pos.x,
            z: pos.z,
            chunk_data: ClientboundLevelChunkPacketData {
                heightmaps: chunk.heightmaps.iter()
                    .filter(|(kind, _)| matches!(kind, HeightmapKind::MotionBlocking
                        | HeightmapKind::WorldSurface | HeightmapKind::MotionBlockingNoLeaves))
                    .map(|(kind, map)| (*kind, map.data.data.clone().into()))
                    .collect(),
                buffer: Arc::new(buffer.into_boxed_slice()),
                block_entities: Vec::new(),  // not kept: signs, chests, heads, banners
            },
            light_data: ClientboundLightUpdatePacketData {
                sky_y_mask: all(true),
                block_y_mask: all(false),
                empty_sky_y_mask: all(false),
                empty_block_y_mask: all(true),
                sky_updates: Arc::new(sky.into_boxed_slice()),
                block_updates: Arc::new(Vec::new().into_boxed_slice()),
            },
        }.into_variant());
    }
    drop(partial);
    drop(shared);

    // The entities, without their data: azalea turns it into a type of its own for each kind of
    // entity and has no way back. An item on the ground without its data has no item, a frame no
    // picture, and none has a name.
    let mut query = world.query_filtered::<(&MinecraftEntityId, &EntityUuid, &EntityKindComponent, &Position,
        &LookDirection, &Physics), Without<LocalEntity>>();
    for (id, uuid, kind, position, look, physics) in query.iter(world) {
        let angle = |degrees: f32| (degrees * 256. / 360.) as i32 as i8;
        send(ClientboundAddEntity {
            id: *id,
            uuid: **uuid,
            entity_type: **kind,
            position: **position,
            movement: physics.velocity.into(),
            x_rot: angle(look.x_rot()),
            y_rot: angle(look.y_rot()),
            y_head_rot: angle(look.y_rot()),
            data: 0,                         // not kept: an item frame's side, a block's state
        }.into_variant());
    }

    if let (Some(health), Some(hunger)) = (world.get::<Health>(entity), world.get::<Hunger>(entity)) {
        send(ClientboundSetHealth { health: **health, food: hunger.food, saturation: hunger.saturation }.into_variant());
    }
    if let Some(experience) = world.get::<Experience>(entity) {
        send(ClientboundSetExperience {
            experience_progress: experience.progress,
            experience_level: experience.level,
            total_experience: experience.total,
        }.into_variant());
    }
    let inventory = world.get::<Inventory>(entity).unwrap();
    send(ClientboundContainerSetContent {
        container_id: 0,
        state_id: 0,
        items: inventory.inventory_menu.slots().into(),
        carried_item: if inventory.container_menu.is_none() { inventory.carried.clone() } else { Default::default() },
    }.into_variant());
    out
}

/// The open window, as far as azalea holds it: a furnace's progress or a trader's offers it
/// doesn't.
pub fn window(world: &World, entity: Entity) -> Vec<Raw> {
    let holder = world.get::<WorldHolder>(entity).unwrap().shared.clone();
    let holder = holder.read();
    let ctx = Ctx::new(&holder.registries);
    let inventory = world.get::<Inventory>(entity).unwrap();
    let Some(menu) = &inventory.container_menu else { return Vec::new() };
    vec![
        encode::<ClientboundGamePacket>(ctx, ClientboundOpenScreen {
            container_id: inventory.id,
            menu_type: menu.kind().unwrap(),
            title: inventory.container_menu_title.as_deref().cloned().unwrap_or_default(),
        }),
        encode::<ClientboundGamePacket>(ctx, ClientboundContainerSetContent {
            container_id: inventory.id,
            state_id: inventory.state_id,
            items: menu.slots().into(),
            carried_item: inventory.carried.clone(),
        }),
    ]
}
