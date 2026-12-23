//! Way B: what the server sent, kept so that a joining client can be sent it again.
//!
//! Bytes are kept as they came wherever one packet replaces the last (chunks, abilities, the
//! commands, a boss bar's name), and so is each item of an entity's data and equipment. Only
//! what else is a *change* is kept decoded and written new: an entity's position and
//! attributes, the blocks and the light that changed in a chunk.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use azalea::block::BlockState;
use azalea::buf::{AzBuf, AzBufVar, Ctx};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::position::{BlockPos, ChunkPos, ChunkSectionBlockPos, ChunkSectionPos, Vec3};
use azalea::entity::vec_delta_codec::VecDeltaCodec;
use azalea::entity::{EntityDataItem, EntityDataValue, LookDirection};
use azalea::protocol::common::bitset::BitSet;
use azalea::protocol::common::player_spawn_info::CommonPlayerSpawnInfo;
use azalea::protocol::packets::ProtocolPacket;
use azalea::protocol::packets::config::ClientboundConfigPacket;
use azalea::protocol::packets::game::c_boss_event::Operation;
use azalea::protocol::packets::game::c_entity_position_sync::PositionPath;
use azalea::protocol::packets::game::c_game_event::EventType;
use azalea::protocol::packets::game::c_light_update::ClientboundLightUpdatePacketData;
use azalea::protocol::packets::game::c_section_blocks_update::BlockStateWithPosition;
use azalea::protocol::packets::game::c_update_attributes::AttributeSnapshot;
use azalea::protocol::packets::game::{
    ClientboundAddEntity, ClientboundGameEvent, ClientboundGamePacket, ClientboundLightUpdate,
    ClientboundLogin, ClientboundPlayerInfoRemove, ClientboundPlayerPosition, ClientboundRotateHead,
    ClientboundSectionBlocksUpdate,
    ClientboundUpdateAttributes, c_player_info_update, c_set_objective, c_set_player_team,
};
use azalea::protocol::common::movements::{PositionMoveRotation, RelativeMovements};
use azalea::registry::builtin::EntityKind;
use azalea::registry::holder::Registries;
use uuid::Uuid;
use azalea::registry::item::ItemStack;
use azalea::registry::item::components::EquipmentSlot;

use crate::wire::{Raw, encode, wire_len};

#[derive(Default)]
pub struct Cache {
    pub registries: Registries,
    /// The configuration phase, in the server's order.
    pub config: Vec<(&'static str, Raw)>,
    pub login: Option<ClientboundLogin>,
    pub spawn: Option<CommonPlayerSpawnInfo>,
    /// Last one wins, by what the packet is about. The number is the order they came in.
    keyed: BTreeMap<String, (u64, Raw)>,
    seq: u64,
    pub chunks: HashMap<(i32, i32), CachedChunk>,
    pub entities: BTreeMap<i32, CachedEntity>,
    /// Who is on the player list, and when each entry came. And the removals, by when.
    pub listed: BTreeMap<Uuid, u64>,
    delisted: BTreeMap<u64, Vec<Uuid>>,
    pub inventory: CachedWindow,
    pub window: Option<(i32, Raw, CachedWindow)>,
    /// For each entity's first data and first equipment: whether what would be sent again is the
    /// server's packet, byte for byte.
    pub resliced: Vec<bool>,
    /// Whether the last bundle delimiter opened a bundle.
    pub in_bundle: bool,
}

pub struct CachedChunk {
    pub raw: Raw,
    pub block_entities_sent: usize,
    pub blocks: HashMap<BlockPos, BlockState>,
    pub block_entities: HashMap<BlockPos, Raw>,
    pub biomes: Option<Raw>,
    pub light: LightChanges,
}

/// The light sections that changed since the chunk came, sky and block. `None` is a section
/// the server said is empty.
#[derive(Default)]
pub struct LightChanges {
    sky: BTreeMap<usize, Option<Box<[u8]>>>,
    block: BTreeMap<usize, Option<Box<[u8]>>>,
}

#[derive(Default)]
pub struct CachedWindow {
    pub content: Option<Raw>,
    pub slots: BTreeMap<String, (u64, Raw)>,
    pub state_id: u32,
}

#[derive(Default)]
pub struct CachedEntity {
    pub add: Option<ClientboundAddEntity>,
    spawned: u64,
    pub base: VecDeltaCodec,
    pub look: LookDirection,
    pub head: Option<i8>,
    pub data: BTreeMap<u8, EntityDataItem>,
    pub equipment: Vec<(EquipmentSlot, ItemStack)>,
    /// The same two as the server wrote them, which is how they're sent again: azalea doesn't
    /// write a styled name or an item with a text on it as it read it.
    data_items: Items,
    equipment_items: Items,
    pub attributes: Vec<AttributeSnapshot>,
    pub effects: BTreeMap<String, Raw>,
    pub other: BTreeMap<&'static str, Raw>,
}

/// What an entity's data or its equipment is made of: the server's own bytes for each item, by
/// its number, and the bytes before the first (the packet's number and the entity's).
#[derive(Default)]
struct Items {
    head: Box<[u8]>,
    items: BTreeMap<u8, Box<[u8]>>,
}

impl Items {
    /// Takes the items out of a packet, each in the place of the one it replaces.
    fn take(&mut self, ctx: Ctx<'_>, raw: &Raw, equipment: bool) {
        let mut cursor = std::io::Cursor::new(&raw[..]);
        u32::azalea_read_var(ctx, &mut cursor).unwrap();
        i32::azalea_read_var(ctx, &mut cursor).unwrap();
        self.head = raw[..cursor.position() as usize].into();
        loop {
            let number = u8::azalea_read(ctx, &mut cursor).unwrap();
            if !equipment && number == 0xff {
                return;
            }
            let from = cursor.position() as usize;
            if equipment {
                ItemStack::azalea_read(ctx, &mut cursor).unwrap();
            } else {
                EntityDataValue::azalea_read(ctx, &mut cursor).unwrap();
            }
            let item = raw[from..cursor.position() as usize].into();
            // A slot's highest bit only says that another one follows.
            self.items.insert(if equipment { number & 127 } else { number }, item);
            if equipment && number & 128 == 0 {
                return;
            }
        }
    }

    fn packet(&self, equipment: bool) -> Option<Raw> {
        let (last, _) = self.items.last_key_value()?;
        let mut bytes = self.head.to_vec();
        for (number, item) in &self.items {
            bytes.push(if equipment && number != last { number | 128 } else { *number });
            bytes.extend(item);
        }
        if !equipment {
            bytes.push(0xff);
        }
        Some(Raw::from(bytes))
    }

    fn bytes(&self) -> usize {
        self.head.len() + self.items.values().map(|item| item.len() + 1).sum::<usize>()
    }
}

fn sections(mask: &BitSet) -> Vec<usize> {
    (0..mask.data.len() * 8)
        .filter(|i| mask.data[i / 8] & (1 << (i % 8)) != 0)
        .collect()
}

fn mask(sections: impl Iterator<Item = usize>) -> BitSet {
    let mut data = Vec::new();
    for section in sections {
        if data.len() <= section / 8 {
            data.resize(section / 8 + 1, 0);
        }
        data[section / 8] |= 1 << (section % 8);
    }
    BitSet { data: data.into() }
}

impl LightChanges {
    fn merge(&mut self, p: &ClientboundLightUpdatePacketData) {
        for (into, set, empty, updates) in [
            (&mut self.sky, &p.sky_y_mask, &p.empty_sky_y_mask, &p.sky_updates),
            (&mut self.block, &p.block_y_mask, &p.empty_block_y_mask, &p.block_updates),
        ] {
            for (section, update) in sections(set).into_iter().zip(updates.iter()) {
                into.insert(section, Some(update.clone()));
            }
            for section in sections(empty) {
                into.insert(section, None);
            }
        }
    }

    fn packet(&self, x: i32, z: i32) -> Option<Raw> {
        if self.sky.is_empty() && self.block.is_empty() {
            return None;
        }
        let set = |map: &BTreeMap<usize, Option<Box<[u8]>>>, filled: bool| {
            mask(map.iter().filter(|(_, v)| v.is_some() == filled).map(|(k, _)| *k))
        };
        let updates = |map: &BTreeMap<usize, Option<Box<[u8]>>>| {
            std::sync::Arc::new(map.values().flatten().cloned().collect::<Vec<_>>().into_boxed_slice())
        };
        Some(encode::<ClientboundGamePacket>(
            Ctx::default(),
            ClientboundLightUpdate {
                x,
                z,
                light_data: ClientboundLightUpdatePacketData {
                    sky_y_mask: set(&self.sky, true),
                    block_y_mask: set(&self.block, true),
                    empty_sky_y_mask: set(&self.sky, false),
                    empty_block_y_mask: set(&self.block, false),
                    sky_updates: updates(&self.sky),
                    block_updates: updates(&self.block),
                },
            },
        ))
    }

    fn bytes(&self) -> usize {
        self.sky.values().chain(self.block.values()).flatten().map(|b| b.len() + 48).sum()
    }
}

/// The server's resource pack as an offer. The bot has answered for the session already, and a
/// vanilla client that declines a required pack is made to leave. One byte is changed: azalea
/// doesn't write a prompt's text as it read it.
pub fn offered(raw: &Raw) -> Raw {
    let mut cursor = std::io::Cursor::new(&raw[..]);
    let ctx = Ctx::default();
    u32::azalea_read_var(ctx, &mut cursor).unwrap();
    Uuid::azalea_read(ctx, &mut cursor).unwrap();
    // The address and the hash.
    String::azalea_read(ctx, &mut cursor).unwrap();
    String::azalea_read(ctx, &mut cursor).unwrap();
    let mut bytes = raw.to_vec();
    bytes[cursor.position() as usize] = 0;
    Raw::from(bytes)
}

fn chunk_of(pos: &BlockPos) -> (i32, i32) {
    (pos.x >> 4, pos.z >> 4)
}

impl Cache {
    fn put(&mut self, key: impl Into<String>, raw: &Raw) {
        self.seq += 1;
        self.keyed.insert(key.into(), (self.seq, raw.clone()));
    }

    fn drop_keys(&mut self, prefix: &str) {
        self.keyed.retain(|key, _| !key.starts_with(prefix));
    }

    /// One packet of the configuration phase.
    pub fn config_packet(&mut self, raw: &Raw, packet: &ClientboundConfigPacket) {
        use ClientboundConfigPacket as P;
        match packet {
            P::RegistryData(p) => self.registries.contents.append(
                p.registry_id.clone(),
                p.entries.iter().cloned().map(|(id, tag)| (id, tag.map(Into::into))).collect(),
            ),
            P::UpdateTags(p) => self.registries.tags.extend(&p.tags),
            // The bot answered these; they mean nothing to the next client.
            P::KeepAlive(_) | P::Ping(_) | P::FinishConfiguration(_) | P::CookieRequest(_)
            | P::StoreCookie(_) | P::Transfer(_) | P::Disconnect(_) | P::ResetChat(_)
            // The bot said it knows no packs, so every entry came with its data.
            | P::SelectKnownPacks(_) => return,
            P::ResourcePackPush(_) => return self.config.push((packet.name(), offered(raw))),
            _ => {}
        }
        self.config.push((packet.name(), raw.clone()));
    }

    /// The server sends the bot back into the configuration phase: everything comes anew.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn leave_world(&mut self, own_id: i32) {
        self.chunks.clear();
        self.entities.retain(|id, _| *id == own_id);
        self.window = None;
        self.drop_keys("border");
        self.drop_keys("weather");
    }

    /// One packet of the game phase.
    pub fn game_packet(&mut self, raw: &Raw, packet: &ClientboundGamePacket) {
        use ClientboundGamePacket as P;
        match packet {
            P::BundleDelimiter(_) => self.in_bundle = !self.in_bundle,
            P::Login(p) => {
                self.keyed.clear();
                self.listed.clear();
                self.delisted.clear();
                self.leave_world(p.entity_id.0);
                self.entities.clear();
                self.entities.insert(p.entity_id.0, CachedEntity::default());
                self.inventory = CachedWindow::default();
                self.spawn = Some(p.common.clone());
                self.login = Some(p.clone());
            }
            P::Respawn(p) => {
                let own = self.login.as_ref().unwrap().entity_id.0;
                self.leave_world(own);
                if p.data_to_keep & 2 == 0 {
                    self.entities.insert(own, CachedEntity::default());
                }
                self.spawn = Some(p.common.clone());
            }

            // Chunks: the last whole chunk, and what changed it since.
            P::LevelChunkWithLight(p) => {
                self.chunks.insert(
                    (p.x, p.z),
                    CachedChunk {
                        raw: raw.clone(),
                        block_entities_sent: p.chunk_data.block_entities.len(),
                        blocks: HashMap::new(),
                        block_entities: HashMap::new(),
                        biomes: None,
                        light: LightChanges::default(),
                    },
                );
            }
            P::ForgetLevelChunk(p) => {
                self.chunks.remove(&(p.pos.x, p.pos.z));
            }
            P::BlockUpdate(p) => self.block(p.pos, p.block_state),
            P::SectionBlocksUpdate(p) => {
                for change in &p.states {
                    self.block(
                        BlockPos::new(
                            p.section_pos.x * 16 + i32::from(change.pos.x),
                            p.section_pos.y * 16 + i32::from(change.pos.y),
                            p.section_pos.z * 16 + i32::from(change.pos.z),
                        ),
                        change.state,
                    );
                }
            }
            P::BlockEntityData(p) => {
                if let Some(chunk) = self.chunks.get_mut(&chunk_of(&p.pos)) {
                    chunk.block_entities.insert(p.pos, raw.clone());
                }
            }
            P::LightUpdate(p) => {
                if let Some(chunk) = self.chunks.get_mut(&(p.x, p.z)) {
                    chunk.light.merge(&p.light_data);
                }
            }
            P::ChunksBiomes(_) => self.put("chunks_biomes", raw),

            // Entities.
            P::AddEntity(p) => {
                self.entities.insert(
                    p.id.0,
                    CachedEntity {
                        base: VecDeltaCodec::new(p.position),
                        look: LookDirection::new(
                            f32::from(p.y_rot) * 360. / 256.,
                            f32::from(p.x_rot) * 360. / 256.,
                        ),
                        head: Some(p.y_head_rot),
                        add: Some(p.clone()),
                        spawned: self.seq,
                        ..CachedEntity::default()
                    },
                );
            }
            P::RemoveEntities(p) => {
                for id in &p.entity_ids {
                    self.entities.remove(&id.0);
                }
            }
            P::MoveEntityPos(p) => self.moved(p.entity_id, |e| p.delta.decode(&e.base), None),
            P::MoveEntityPosRot(p) => {
                self.moved(p.entity_id, |e| p.delta.decode(&e.base), Some(p.look_direction.into()));
            }
            P::MoveEntityRot(p) => self.moved(
                p.entity_id,
                |e| PositionPath::Linear(e.base.base()),
                Some(p.look_direction.into()),
            ),
            P::EntityPositionSync(p) => {
                self.moved(p.id, |_| p.position.clone(), Some(p.look_direction));
            }
            P::TeleportEntity(p) => {
                self.moved(p.id, |_| PositionPath::Linear(p.change.pos), Some(p.change.look_direction));
            }
            P::RotateHead(p) => self.entity(p.entity_id, |e| e.head = Some(p.y_head_rot)),
            P::SetEntityMotion(p) => self.entity(p.id, |e| {
                e.other.insert("motion", raw.clone());
            }),
            P::SetEntityData(p) => {
                if let Some(e) = self.entities.get_mut(&p.id.0) {
                    let first = e.data.is_empty();
                    for item in &p.packed_items.0 {
                        e.data.insert(item.index, item.clone());
                    }
                    e.data_items.take(Ctx::new(&self.registries), raw, false);
                    if first {
                        self.resliced.push(e.data_items.packet(false).as_ref() == Some(raw));
                    }
                }
            }
            P::SetEquipment(p) => {
                if let Some(e) = self.entities.get_mut(&p.entity_id.0) {
                    let first = e.equipment.is_empty();
                    for (slot, item) in &p.slots.slots {
                        e.equipment.retain(|(have, _)| have != slot);
                        e.equipment.push((*slot, item.clone()));
                    }
                    e.equipment_items.take(Ctx::new(&self.registries), raw, true);
                    if first {
                        self.resliced.push(e.equipment_items.packet(true).as_ref() == Some(raw));
                    }
                }
            }
            P::UpdateAttributes(p) => self.entity(p.entity_id, |e| {
                for value in &p.values {
                    e.attributes.retain(|have| have.attribute != value.attribute);
                    e.attributes.push(value.clone());
                }
            }),
            P::UpdateMobEffect(p) => self.entity(p.entity_id, |e| {
                e.effects.insert(format!("{:?}", p.mob_effect), raw.clone());
            }),
            P::RemoveMobEffect(p) => self.entity(p.entity_id, |e| {
                e.effects.remove(&format!("{:?}", p.effect));
            }),
            P::SetPassengers(p) => self.entity(p.vehicle, |e| {
                e.other.insert("passengers", raw.clone());
            }),
            P::SetEntityLink(p) => self.entity(p.source_id, |e| {
                e.other.insert("link", raw.clone());
            }),
            // The bot's own operator level is an entity event on itself.
            P::EntityEvent(p) if (24..=28).contains(&p.event_id) => self.put("op_level", raw),

            // The inventory and the open window.
            P::OpenScreen(p) => {
                self.window = Some((p.container_id, raw.clone(), CachedWindow::default()));
            }
            P::ContainerClose(_) => self.window = None,
            P::ContainerSetContent(p) => {
                if let Some(window) = self.window_mut(p.container_id) {
                    window.content = Some(raw.clone());
                    window.slots.clear();
                    window.state_id = p.state_id;
                }
            }
            P::ContainerSetSlot(p) => {
                self.seq += 1;
                let seq = self.seq;
                if let Some(window) = self.window_mut(p.container_id.max(0)) {
                    window.slots.insert(format!("slot {} {}", p.container_id, p.slot), (seq, raw.clone()));
                    window.state_id = p.state_id;
                }
            }
            P::ContainerSetData(p) => {
                self.seq += 1;
                let seq = self.seq;
                if let Some(window) = self.window_mut(p.container_id) {
                    window.slots.insert(format!("data {}", p.id), (seq, raw.clone()));
                }
            }
            P::SetPlayerInventory(p) => {
                self.seq += 1;
                let seq = self.seq;
                self.inventory.slots.insert(format!("player {}", p.slot), (seq, raw.clone()));
            }
            P::MerchantOffers(_) => {
                self.seq += 1;
                let seq = self.seq;
                if let Some((_, _, window)) = &mut self.window {
                    window.slots.insert("offers".into(), (seq, raw.clone()));
                }
            }

            // The tab list: a latency tick replaces the last one, everything else adds up.
            P::PlayerInfoUpdate(p) => {
                let only_latency = p.actions
                    == c_player_info_update::ActionEnumSet {
                        add_player: false,
                        initialize_chat: false,
                        update_game_mode: false,
                        update_listed: false,
                        update_latency: true,
                        update_display_name: false,
                        update_list_order: false,
                        update_hat: false,
                    };
                if only_latency {
                    self.put("players latency", raw);
                } else {
                    let seq = self.seq;
                    self.put(format!("players {seq:020}"), raw);
                    if p.actions.add_player {
                        self.listed.extend(p.entries.iter().map(|entry| (entry.profile.uuid, self.seq)));
                    }
                }
            }
            P::PlayerInfoRemove(p) => {
                let seq = self.seq;
                self.put(format!("players {seq:020}"), raw);
                self.delisted.insert(self.seq, p.profile_ids.clone());
                self.listed.retain(|id, _| !p.profile_ids.contains(id));
            }

            // The scoreboard, the boss bars.
            P::SetObjective(p) => match p.method {
                c_set_objective::Method::Remove => {
                    self.drop_keys(&format!("objective {} ", p.objective_name));
                    self.drop_keys(&format!("score {} ", p.objective_name));
                }
                c_set_objective::Method::Add { .. } => {
                    self.put(format!("objective {} add", p.objective_name), raw);
                }
                c_set_objective::Method::Change { .. } => {
                    self.put(format!("objective {} change", p.objective_name), raw);
                }
            },
            P::SetScore(p) => self.put(format!("score {} {}", p.objective_name, p.owner), raw),
            P::ResetScore(p) => {
                let (owner, of) = (p.owner.clone(), p.objective_name.clone());
                self.keyed.retain(|key, _| {
                    !(key.starts_with("score ") && key.ends_with(&format!(" {owner}"))
                        && of.as_ref().is_none_or(|of| key.starts_with(&format!("score {of} "))))
                });
            }
            P::SetDisplayObjective(p) => self.put(format!("display {:?}", p.slot), raw),
            P::SetPlayerTeam(p) => match p.method {
                c_set_player_team::Method::Remove => self.drop_keys(&format!("team {} ", p.name)),
                c_set_player_team::Method::Add(_) => self.put(format!("team {} add", p.name), raw),
                c_set_player_team::Method::Change(_) => {
                    self.put(format!("team {} change", p.name), raw);
                }
                _ => {
                    let seq = self.seq;
                    self.put(format!("team {} members {seq:020}", p.name), raw);
                }
            },
            P::BossEvent(p) => {
                let kind = match p.operation {
                    Operation::Remove => return self.drop_keys(&format!("boss {} ", p.id)),
                    Operation::Add(_) => "add",
                    Operation::UpdateProgress(_) => "progress",
                    Operation::UpdateName(_) => "name",
                    Operation::UpdateStyle(_) => "style",
                    Operation::UpdateProperties(_) => "properties",
                };
                self.put(format!("boss {} {kind}", p.id), raw);
            }

            P::GameEvent(p) => match p.event {
                EventType::ChangeGameMode => {
                    let mode = azalea::core::game_type::GameMode::from_id(p.param as i32);
                    if let Some(spawn) = &mut self.spawn {
                        spawn.previous_game_type = Some(spawn.game_type).into();
                        spawn.game_type = mode;
                    }
                }
                EventType::StartRaining | EventType::StopRaining => self.put("weather rain", raw),
                EventType::RainLevelChange => self.put("weather rain level", raw),
                EventType::ThunderLevelChange => self.put("weather thunder level", raw),
                EventType::ImmediateRespawn => self.put("rule immediate_respawn", raw),
                EventType::LimitedCrafting => self.put("rule limited_crafting", raw),
                _ => {}
            },
            P::UpdateTags(p) => {
                self.registries.tags.extend(&p.tags);
                self.put("update_tags", raw);
            }
            P::InitializeBorder(_) => {
                self.drop_keys("border");
                self.put("border a", raw);
            }
            P::SetBorderCenter(_) | P::SetBorderLerpSize(_) | P::SetBorderSize(_)
            | P::SetBorderWarningDelay(_) | P::SetBorderWarningDistance(_) => {
                self.put(format!("border {}", packet.name()), raw);
            }
            P::MapItemData(p) => self.put(format!("map {}", p.map_id), raw),
            P::RecipeBookAdd(_) | P::RecipeBookRemove(_) | P::UpdateAdvancements(_)
            | P::Waypoint(_) | P::ResourcePackPop(_) => {
                let seq = self.seq;
                self.put(format!("log {} {seq:020}", packet.name()), raw);
            }
            P::ResourcePackPush(_) => {
                let seq = self.seq;
                self.put(format!("log {} {seq:020}", packet.name()), &offered(raw));
            }
            // One replaces the last.
            P::ChangeDifficulty(_) | P::Commands(_) | P::PlayerAbilities(_)
            | P::RecipeBookSettings(_) | P::ServerData(_) | P::SetChunkCacheCenter(_)
            | P::SetChunkCacheRadius(_) | P::SetDefaultSpawnPosition(_) | P::SetExperience(_)
            | P::SetHealth(_) | P::SetHeldSlot(_) | P::SetSimulationDistance(_) | P::SetTime(_)
            | P::TabList(_) | P::TickingState(_) | P::UpdateRecipes(_) | P::CustomChatCompletions(_)
            | P::ServerLinks(_) | P::CustomReportDetails(_) | P::GameRuleValues(_)
            | P::PostEffects(_) | P::SelectAdvancementsTab(_) => self.put(packet.name(), raw),
            // Everything else is a moment (a sound, a particle, a hurt animation) or is answered
            // by whoever holds the bot (a ping, a teleport).
            _ => {}
        }
    }

    fn window_mut(&mut self, id: i32) -> Option<&mut CachedWindow> {
        if id == 0 {
            return Some(&mut self.inventory);
        }
        self.window.as_mut().filter(|(open, _, _)| *open == id).map(|(_, _, window)| window)
    }

    fn block(&mut self, pos: BlockPos, state: BlockState) {
        if let Some(chunk) = self.chunks.get_mut(&chunk_of(&pos)) {
            chunk.blocks.insert(pos, state);
            chunk.block_entities.remove(&pos);
        }
    }

    fn entity(&mut self, id: MinecraftEntityId, change: impl FnOnce(&mut CachedEntity)) {
        if let Some(entity) = self.entities.get_mut(&id.0) {
            change(entity);
        }
    }

    fn moved(
        &mut self,
        id: MinecraftEntityId,
        to: impl FnOnce(&CachedEntity) -> PositionPath,
        look: Option<LookDirection>,
    ) {
        self.entity(id, |e| {
            let to = to(e).end_position();
            e.base.set_base(to);
            if let Some(look) = look {
                e.look = look;
            }
        });
    }

    /// Everything a client that joins now must be sent after the configuration phase, in order.
    /// The open window comes apart: a client can show it only once its world is there.
    pub fn replay(&self, here: &Here) -> Replay {
        let ctx = Ctx::new(&self.registries);
        let mut out = Vec::new();
        let written = RefCell::new(BTreeSet::new());
        let game = |packet: ClientboundGamePacket| -> Raw {
            written.borrow_mut().insert(packet.name());
            std::sync::Arc::from(azalea::protocol::write::serialize_packet(ctx, &packet).unwrap())
        };
        let mut login = self.login.clone().unwrap();
        login.common = self.spawn.clone().unwrap();
        // This leg signs nothing. A vanilla client may say at the join that chat can't be verified.
        login.enforces_secure_chat = false;
        let own = login.entity_id;
        out.push(game(ClientboundGamePacket::Login(login)));
        let mut keyed: Vec<_> = self.keyed.iter().filter(|(k, _)| *k != "set_held_slot").collect();
        keyed.sort_by_key(|(_, (seq, _))| *seq);
        let after_spawn = self.delisted_after_spawn();
        for (_, (seq, raw)) in keyed {
            match self.delisted.get(seq) {
                Some(ids) if ids.iter().any(|id| after_spawn.get(id) == Some(seq)) => {
                    let profile_ids: Vec<_> = ids.iter().copied().filter(|id| after_spawn.get(id) != Some(seq)).collect();
                    if !profile_ids.is_empty() {
                        out.push(game(ClientboundGamePacket::PlayerInfoRemove(ClientboundPlayerInfoRemove { profile_ids })));
                    }
                }
                _ => out.push(raw.clone()),
            }
        }
        out.push(game(ClientboundGamePacket::SetHeldSlot(
            azalea::protocol::packets::game::ClientboundSetHeldSlot { slot: here.slot.into() },
        )));
        out.push(game(ClientboundGamePacket::GameEvent(ClientboundGameEvent {
            event: EventType::WaitForLevelChunks,
            param: 0.,
        })));
        out.push(game(ClientboundGamePacket::PlayerPosition(here.teleport())));

        let mut chunks: Vec<_> = self.chunks.iter().collect();
        let at = ChunkPos::from(&here.position);
        chunks.sort_by_key(|((x, z), _)| (x - at.x).abs().max((z - at.z).abs()));
        // First every chunk with its light, then what changed in them. The server tells a client
        // of light only where the client can't work it out, so light older than a change must not
        // come after it, nor a chunk's own light after a change next door.
        for ((x, z), chunk) in &chunks {
            out.push(chunk.raw.clone());
            out.extend(chunk.light.packet(*x, *z));
        }
        for (_, chunk) in chunks {
            let mut sections: BTreeMap<(i32, i32, i32), Vec<BlockStateWithPosition>> = BTreeMap::new();
            for (pos, state) in &chunk.blocks {
                sections.entry((pos.x >> 4, pos.y >> 4, pos.z >> 4)).or_default().push(
                    BlockStateWithPosition { pos: ChunkSectionBlockPos::from(*pos), state: *state },
                );
            }
            for ((x, y, z), states) in sections {
                out.push(game(ClientboundGamePacket::SectionBlocksUpdate(
                    ClientboundSectionBlocksUpdate { section_pos: ChunkSectionPos { x, y, z }, states },
                )));
            }
            out.extend(chunk.biomes.clone());
            out.extend(chunk.block_entities.values().cloned());
        }

        // Every spawn first: an entity's data or its passengers can name another entity.
        for entity in self.entities.values() {
            if let Some(add) = &entity.add {
                let mut add = add.clone();
                add.position = entity.base.base();
                add.y_rot = (entity.look.y_rot() * 256. / 360.) as i32 as i8;
                add.x_rot = (entity.look.x_rot() * 256. / 360.) as i32 as i8;
                add.y_head_rot = entity.head.unwrap_or(add.y_rot);
                out.push(game(ClientboundGamePacket::AddEntity(add)));
            }
        }
        for (id, entity) in &self.entities {
            let id = MinecraftEntityId(*id);
            out.extend(entity.data_items.packet(false));
            if !entity.attributes.is_empty() {
                out.push(game(ClientboundGamePacket::UpdateAttributes(ClientboundUpdateAttributes {
                    entity_id: id,
                    values: entity.attributes.clone(),
                })));
            }
            if id != own {
                out.extend(entity.equipment_items.packet(true));
            }
            if let (Some(head), true) = (entity.head, id != own) {
                out.push(game(ClientboundGamePacket::RotateHead(ClientboundRotateHead {
                    entity_id: id,
                    y_head_rot: head,
                })));
            }
            out.extend(entity.effects.values().cloned());
            out.extend(entity.other.values().cloned());
        }
        out.extend(self.inventory.replay());
        Replay { packets: out, written: written.into_inner(), delist: after_spawn.into_keys().collect() }
    }

    /// The players whose entity stands in the world and whose entry left the list after it came,
    /// with when it left: a plugin's shopkeepers. A vanilla client shows no player's entity that
    /// has no entry at its spawn, and takes the skin from the entry a moment later.
    fn delisted_after_spawn(&self) -> BTreeMap<Uuid, u64> {
        let mut out = BTreeMap::new();
        for entity in self.entities.values() {
            let Some(add) = entity.add.as_ref().filter(|add| add.entity_type == EntityKind::Player) else { continue };
            let left = self.delisted.iter().rev().find(|(_, ids)| ids.contains(&add.uuid)).map(|(seq, _)| *seq);
            if let Some(left) = left.filter(|left| *left > entity.spawned && !self.listed.contains_key(&add.uuid)) {
                out.insert(add.uuid, left);
            }
        }
        out
    }

    /// The open window, if there is one.
    pub fn replay_window(&self) -> Vec<Raw> {
        let Some((_, open, window)) = &self.window else {
            return Vec::new();
        };
        let mut out = vec![open.clone()];
        out.extend(window.replay());
        out
    }

    /// What the cache holds: raw bytes, the same bytes compressed one packet at a time, and
    /// the parts of it.
    pub fn sizes(&self) -> Sizes {
        let mut sizes = Sizes::default();
        let mut add = |part: &'static str, bytes: usize, packed: usize| {
            let entry = sizes.parts.entry(part).or_insert((0, 0, 0));
            *entry = (entry.0 + 1, entry.1 + bytes, entry.2 + packed);
        };
        let packed = |raw: &Raw| wire_len(raw, Some(256));
        for (_, raw) in &self.config {
            add("configuration", raw.len(), packed(raw));
        }
        for chunk in self.chunks.values() {
            add("chunks", chunk.raw.len(), packed(&chunk.raw));
            let changes = chunk.blocks.len() * 24
                + chunk.light.bytes()
                + chunk.block_entities.values().map(|r| r.len() + 40).sum::<usize>();
            add("chunk changes", changes, changes);
        }
        for entity in self.entities.values() {
            // The attributes are kept decoded, so theirs is an estimate: 64 bytes each.
            let bytes = 256
                + entity.data_items.bytes()
                + entity.attributes.len() * 64
                + entity.equipment_items.bytes()
                + entity.effects.values().chain(entity.other.values()).map(|r| r.len()).sum::<usize>();
            add("entities", bytes, bytes);
        }
        for (key, (_, raw)) in &self.keyed {
            let part = match key.split(' ').next().unwrap() {
                "commands" => "commands",
                "update_recipes" => "recipes",
                "log" => "recipe book, advancements, packs",
                "players" => "tab list",
                _ => "everything else",
            };
            add(part, raw.len(), packed(raw));
        }
        for raw in self.inventory.replay().iter().chain(&self.replay_window()) {
            add("inventory and window", raw.len(), packed(raw));
        }
        sizes
    }

    pub fn block_entities(&self) -> usize {
        self.chunks.values().map(|c| c.block_entities_sent + c.block_entities.len()).sum()
    }
}

#[derive(Default, Debug)]
pub struct Sizes {
    /// By part: how many, raw bytes, compressed bytes.
    pub parts: BTreeMap<&'static str, (usize, usize, usize)>,
}

impl Sizes {
    pub fn total(&self) -> (usize, usize) {
        self.parts.values().fold((0, 0), |sum, part| (sum.0 + part.1, sum.1 + part.2))
    }
}

impl CachedWindow {
    pub fn replay(&self) -> Vec<Raw> {
        let mut out: Vec<Raw> = self.content.iter().cloned().collect();
        let mut slots: Vec<_> = self.slots.values().collect();
        slots.sort_by_key(|(seq, _)| *seq);
        out.extend(slots.into_iter().map(|(_, raw)| raw.clone()));
        out
    }
}

/// What a client that joins is sent.
pub struct Replay {
    pub packets: Vec<Raw>,
    /// Which kinds of packet azalea's encoder wrote; the others are the server's own bytes.
    pub written: BTreeSet<&'static str>,
    /// Whose entry in the player list goes again once the client's world is there.
    pub delist: Vec<Uuid>,
}

/// Where the bot is, by what it last told the server.
#[derive(Clone, Debug)]
pub struct Here {
    pub position: Vec3,
    pub look: LookDirection,
    pub on_ground: bool,
    pub slot: u8,
    pub teleport_id: u32,
}

impl Here {
    pub fn teleport(&self) -> ClientboundPlayerPosition {
        ClientboundPlayerPosition {
            id: self.teleport_id,
            change: PositionMoveRotation {
                pos: self.position,
                delta: Vec3::ZERO,
                look_direction: self.look,
            },
            relative: RelativeMovements::all_absolute(),
        }
    }
}

/// What the cache believes of the world, to hold against what the server sends afresh.
pub struct Belief {
    /// By chunk, sky or block, and section: the light, `None` for a section said to be empty.
    pub light: BTreeMap<(i32, i32, bool, usize), Option<Box<[u8]>>>,
    pub block_entities: BTreeMap<(i32, i32, i32), String>,
    pub entities: BTreeMap<i32, (Vec3, BTreeMap<u8, EntityDataItem>, Vec<String>)>,
    /// The chunks with a block that changed since they came.
    pub changed: Vec<(i32, i32)>,
}

impl Cache {
    pub fn belief(&self) -> Belief {
        let ctx = Ctx::new(&self.registries);
        let mut belief = Belief { light: BTreeMap::new(), block_entities: BTreeMap::new(), entities: BTreeMap::new(), changed: Vec::new() };
        for ((x, z), chunk) in &self.chunks {
            if !chunk.blocks.is_empty() {
                belief.changed.push((*x, *z));
            }
            let Ok(ClientboundGamePacket::LevelChunkWithLight(p)) = crate::wire::decode(ctx, &chunk.raw) else { panic!() };
            let mut light = LightChanges::default();
            light.merge(&p.light_data);
            light.sky.extend(chunk.light.sky.clone());
            light.block.extend(chunk.light.block.clone());
            for (section, data) in light.sky {
                belief.light.insert((*x, *z, true, section), data);
            }
            for (section, data) in light.block {
                belief.light.insert((*x, *z, false, section), data);
            }
            for entity in &p.chunk_data.block_entities {
                let at = (x * 16 + i32::from(entity.packed_xz >> 4), i32::from(entity.y as i16), z * 16 + i32::from(entity.packed_xz & 15));
                belief.block_entities.insert(at, format!("{:?} {:?}", entity.kind, entity.tag.0));
            }
            for (pos, raw) in &chunk.block_entities {
                let Ok(ClientboundGamePacket::BlockEntityData(p)) = crate::wire::decode(ctx, raw) else { panic!() };
                belief.block_entities.insert((pos.x, pos.y, pos.z), format!("{:?} {:?}", p.block_entity_type, match p.tag {
                    simdnbt::owned::Nbt::Some(tag) => Some(tag.as_compound()),
                    simdnbt::owned::Nbt::None => None,
                }));
            }
        }
        for (id, entity) in &self.entities {
            let mut equipment: Vec<_> = entity.equipment.iter().map(|item| format!("{item:?}")).collect();
            equipment.sort();
            belief.entities.insert(*id, (entity.base.base(), entity.data.clone(), equipment));
        }
        belief
    }
}
