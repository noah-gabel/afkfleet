//! Way A: the join and the world rebuilt from what azalea holds.
//!
//! What azalea doesn't keep is either left out or made up, and each place says so: the light,
//! the block entities, the entities' data, most of an enchantment, the enabled features, the
//! dimension's look, the commands, the recipes and everything on the screen around the world.

use std::collections::{BTreeMap, BTreeSet};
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
use azalea::protocol::packets::{Packet, ProtocolPacket};
use azalea::protocol::write::serialize_packet;
use azalea::registry::data::DimensionKind;
use azalea::registry::holder::{Registries, RegistryContents, RegistryType};
use azalea::core::position::ChunkPos;
use azalea::world::{Chunk, PartialChunkStorage, WorldName};
use parking_lot::RwLock;
use simdnbt::owned::{NbtCompound, NbtTag};

use crate::cache::{Cache, Here};
use crate::wire::{Raw, decode, encode};

fn entries<T: Codec + Clone>(registry: &RegistryType<T>) -> Vec<(Identifier, Option<NbtTag>)> {
    registry.map.iter().map(|(id, value)| (id.clone(), value.codec_write::<NbtTag>().ok())).collect()
}

/// Every chunk azalea holds. Its own `chunk_pos_from_index` is wrong for a chunk on the other
/// side of a multiple of its range, so this asks for each position around the centre.
pub fn held_chunks(chunks: &PartialChunkStorage) -> Vec<(ChunkPos, Arc<RwLock<Chunk>>)> {
    let (center, reach) = (chunks.view_center(), chunks.view_range() as i32 / 2);
    let mut out = Vec::new();
    for x in -reach..=reach {
        for z in -reach..=reach {
            let pos = ChunkPos::new(center.x + x, center.z + z);
            if let Some(chunk) = chunks.limited_get(&pos) {
                out.push((pos, chunk.clone()));
            }
        }
    }
    out
}

/// The registries, in no order the server had.
pub fn registries(contents: &RegistryContents) -> Vec<(Identifier, Vec<(Identifier, Option<NbtTag>)>)> {
    let mut registries = vec![
        (Identifier::new("minecraft:dimension_type"), entries(&contents.dimension_type)),
        (Identifier::new("minecraft:enchantment"), entries(&contents.enchantment)),
        (Identifier::new("minecraft:worldgen/biome"), entries(&contents.biome)),
        (Identifier::new("minecraft:recipe"), entries(&contents.recipe)),
    ];
    registries.extend(contents.extra.iter().map(|(id, registry)| (id.clone(), entries(registry))));
    registries
}

/// The spawn's part of the login, with what azalea forgets made up.
pub fn spawn_info(ctx: Ctx<'_>, registries: &Registries, dimension: Identifier, height_from: usize) -> CommonPlayerSpawnInfo {
    let kind = registries.contents.dimension_type.map.get_index_of(&dimension).unwrap_or(height_from);
    let mut id = Vec::new();
    (kind as u32).azalea_write_var(ctx, &mut id).unwrap();
    CommonPlayerSpawnInfo {
        dimension_type: DimensionKind::azalea_read(ctx, &mut std::io::Cursor::new(&id)).unwrap(),
        dimension,
        game_type: GameMode::Survival,
        previous_game_type: None.into(),
        is_flat: false,                  // not kept: where the sky turns dark
        last_death_location: None,       // not kept
        portal_cooldown: 0,              // not kept
        sea_level: 63,                   // not kept
    }
}

/// The configuration phase. azalea keeps the tags and most registries as they came; three it
/// keeps parsed, and what it writes of them is not what it read.
pub fn configuration(world: &World, entity: Entity) -> Vec<Raw> {
    let holder = world.get::<WorldHolder>(entity).unwrap().shared.clone();
    let holder = holder.read();
    let registries = registries(&holder.registries.contents);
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
    let by_height = registries.contents.dimension_type.map.values().position(|kind| {
        kind.min_y == shared.chunks.min_y() && kind.height == shared.chunks.height()
    });
    let mut common = spawn_info(ctx, &registries, dimension.clone(), by_height.unwrap_or(0));
    common.game_type = world.get::<GameMode>(entity).copied().unwrap_or_default();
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
        common,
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
    let mut chunks = held_chunks(&partial.chunks);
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

/// How the rebuilt configuration differs from the one the server sent.
pub fn compare(server: &[(&'static str, Raw)], rebuilt: &[Raw]) -> Vec<String> {
    let read = |raws: Vec<&Raw>| {
        let id = |raw: &Raw| crate::wire::packet_id(raw);
        let registry_data = id(&encode::<ClientboundConfigPacket>(Ctx::default(), ClientboundRegistryData {
            registry_id: Identifier::new("minecraft:any"),
            entries: Vec::new(),
        }));
        let mut entries = BTreeMap::new();
        for raw in raws.into_iter().filter(|raw| id(raw) == registry_data) {
            if let Ok(ClientboundConfigPacket::RegistryData(p)) = decode::<ClientboundConfigPacket>(Ctx::default(), raw) {
                for (at, (id, tag)) in p.entries.into_iter().enumerate() {
                    entries.insert((p.registry_id.to_string(), id.to_string()), (at, tag));
                }
            }
        }
        entries
    };
    let theirs = read(server.iter().map(|(_, raw)| raw).collect());
    let ours = read(rebuilt.iter().collect());
    // By registry: the same, another place in the order, other content, missing.
    let mut counts: BTreeMap<&str, [u32; 4]> = BTreeMap::new();
    let mut lost: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut examples: BTreeMap<&str, String> = BTreeMap::new();
    for (key, (at, tag)) in &theirs {
        let count = counts.entry(&key.0).or_default();
        match ours.get(key) {
            None => count[3] += 1,
            Some((_, ours)) if !same(ours.as_ref(), tag.as_ref()) => {
                count[2] += 1;
                examples.entry(&key.0).or_insert_with(|| {
                    let short = |tag: Option<&NbtTag>| format!("{tag:?}").chars().take(420).collect::<String>();
                    format!("{}: the server's {} | rebuilt {}", key.1, short(tag.as_ref()), short(ours.as_ref()))
                });
                if let (Some(NbtTag::Compound(tag)), Some(NbtTag::Compound(ours))) = (tag, ours) {
                    for (name, value) in tag.iter() {
                        let name = name.to_string();
                        match ours.get(name.as_str()) {
                            None => _ = lost.entry(&key.0).or_default().insert(name),
                            Some(ours) if !same(Some(ours), Some(value)) => {
                                lost.entry(&key.0).or_default().insert(format!("{name} (changed)"));
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
            Some((other, _)) if other != at => count[1] += 1,
            Some(_) => count[0] += 1,
        }
    }
    let mut out: Vec<String> = counts.iter().filter(|(_, count)| count[1..].iter().any(|n| *n > 0))
        .map(|(registry, [good, moved, changed, missing])| format!(
            "{registry}: {good} the same, {moved} in another place, {changed} changed, {missing} missing; gone or changed: {:?}",
            lost.get(registry)))
        .collect();
    out.extend(examples.values().map(|example| format!("an example, {example}")));
    let whole = counts.values().filter(|count| count[1..].iter().all(|n| *n == 0)).count();
    out.push(format!("registries that came back whole: {whole} of {}", counts.len()));
    out.push(format!("the server's other packets: {:?}",
        server.iter().map(|(name, _)| *name).filter(|name| *name != "registry_data").collect::<Vec<_>>()));
    out
}

/// Two tags with the same content, whatever the order of a compound's keys.
fn same(a: Option<&NbtTag>, b: Option<&NbtTag>) -> bool {
    match (a, b) {
        (Some(NbtTag::Compound(a)), Some(NbtTag::Compound(b))) => same_compound(a, b),
        (Some(NbtTag::List(a)), Some(NbtTag::List(b))) => match (a.compounds(), b.compounds()) {
            (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_compound(a, b)),
            _ => a == b,
        },
        (a, b) => a == b,
    }
}

fn same_compound(a: &NbtCompound, b: &NbtCompound) -> bool {
    a.iter().count() == b.iter().count()
        && a.iter().all(|(name, value)| same(Some(value), b.get(name.to_string().as_str())))
}

/// What a rebuilt world lacks, against the cache at the same moment.
pub fn gap(registries: &Registries, rebuilt: &[Raw], cache: &Cache) -> Vec<String> {
    let ctx = Ctx::new(registries);
    let belief = cache.belief();
    let (mut light_same, mut light_other, mut counts_wrong, mut blind, mut sections_seen) = (0, 0, 0, 0, 0);
    let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
    for raw in rebuilt {
        let packet = decode::<ClientboundGamePacket>(ctx, raw).unwrap();
        *kinds.entry(packet.name()).or_default() += 1;
        let ClientboundGamePacket::LevelChunkWithLight(p) = packet else { continue };
        let sections = p.light_data.sky_updates.len();
        for section in 0..sections {
            for (sky, ours) in [(true, Some(&p.light_data.sky_updates[section])), (false, None)] {
                // `None` and an empty section are both dark; a section the server doesn't
                // mention is dark for the blocks and bright for the sky.
                let theirs = belief.light.get(&(p.x, p.z, sky, section));
                let same = match (theirs, ours) {
                    (Some(Some(theirs)), Some(ours)) => theirs == ours,
                    (Some(Some(theirs)), None) => theirs.iter().all(|b| *b == 0),
                    (Some(None), Some(_)) => false,
                    (Some(None) | None, None) | (None, Some(_)) => true,
                };
                if same { light_same += 1 } else { light_other += 1 }
            }
        }
        let mut cursor = std::io::Cursor::new(&**p.chunk_data.buffer);
        while (cursor.position() as usize) < p.chunk_data.buffer.len() {
            let section = azalea::world::Section::azalea_read(ctx, &mut cursor).unwrap();
            let blocks = (0..4096).filter(|i| !section.states.get_at_index(*i).is_air()).count();
            sections_seen += 1;
            if usize::from(section.block_count) != blocks {
                counts_wrong += 1;
                blind += u32::from(section.block_count == 0);
            }
        }
    }
    let theirs: BTreeMap<&str, u32> = cache.replay(&Here {
        position: azalea::core::position::Vec3::ZERO, look: LookDirection::default(), on_ground: false, slot: 0, teleport_id: 0,
    }).packets.iter().fold(BTreeMap::new(), |mut all, raw| {
        *all.entry(decode::<ClientboundGamePacket>(ctx, raw).unwrap().name()).or_default() += 1;
        all
    });
    let missing: Vec<_> = theirs.iter().filter(|(name, _)| !kinds.contains_key(*name)).collect();
    vec![
        format!("light sections: {light_same} as the server's, {light_other} not"),
        format!("chunk sections: {sections_seen}, with a wrong count of blocks {counts_wrong}, of them counted as empty {blind}"),
        format!("block entities lost: {}", belief.block_entities.len()),
        format!("entities whose data is lost: {} ({} values)", belief.entities.values().filter(|(_, data, _)| !data.is_empty()).count(),
            belief.entities.values().map(|(_, data, _)| data.len()).sum::<usize>()),
        format!("packets the rebuilt join doesn't have at all: {missing:?}"),
    ]
}
