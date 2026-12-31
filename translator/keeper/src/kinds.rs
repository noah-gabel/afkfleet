//! What kind of line a held-back one is, by a name of our own. A line is told by the fixed words of
//! its template in the translator's source, never by what stands between them: that part can hold a
//! player's name, chat, an ID or a block's data. Only the name goes on, and it's one of the texts below.
//!
//! The places are `ViaBedrock`'s at `a85ab109`, `ViaVersion`'s and `ViaProxy`'s at the releases that
//! `ViaProxy` 3.5.1 holds (5.13.2, 3.5.1), and the transport's at `CloudburstMC/Network` `4a2b741e`. What
//! each kind means for a long stay is in `docs/spikes/S7.md`, "The warnings".
/// A name, and the templates of the lines that belong to it: `*` stands for a part that changes.
type Kind = (&'static str, &'static [&'static str]);

/// The first that fits counts, so a template that another one covers too stands before it.
const VIABEDROCK: &[Kind] = &[
    // --- Entities: api/model/entity/, protocol/packet/EntityPackets.java, storage/EntityTracker.java
    // Entity.java:112
    (
        "unknown field in an entity's data",
        &["Unknown ActorDataIDs: *"],
    ),
    // Entity.java:117
    (
        "field of an entity's data with another type",
        &["Discarding entity data * for entity type * due to unexpected data type: *"],
    ),
    // LivingEntity.java:95
    (
        "unknown attribute of an entity",
        &["Received unknown entity attribute: * for entity type: *"],
    ),
    // EntityTracker.java:84
    (
        "entity with a unique ID that's taken",
        &["Duplicate entity unique ID: *"],
    ),
    // EntityTracker.java:91
    (
        "entity with a Java ID that's taken",
        &["Duplicate Java entity ID: *"],
    ),
    // EntityTracker.java:94
    (
        "entity with a runtime ID that's taken",
        &["Duplicate entity runtime ID: *"],
    ),
    // EntityPackets.java:116
    (
        "entity of the server's own kind, left out",
        &["Missing bedrock entity type: *"],
    ),
    // EntityPackets.java:121
    (
        "entity of an unknown kind, left out",
        &["Unknown bedrock entity type: *"],
    ),
    // EntityPackets.java:381
    ("unknown painting", &["Unknown bedrock painting motive: *"]),
    // EntityPackets.java:430
    ("unknown event of an entity", &["Unknown ActorEvent: *"]),
    // OtherPlayerPackets.java:145
    (
        "player's move for something that's no player",
        &["Received move player packet for non-player entity: *"],
    ),
    // CustomEntity.java:89, 257, 278
    (
        "entity of a resource pack that couldn't be worked out",
        &[
            "Failed to initialize custom entity variables",
            "Failed to evaluate render controller condition",
            "Failed to evaluate render controller",
        ],
    ),
    // ClientPlayerEntity.java:223
    (
        "teleport confirmed before the bot had spawned",
        &["Received teleport confirm for teleport id * but player is not spawned yet"],
    ),
    // --- Entities' looks: protocol/rewriter/EntityMetadataRewriter.java
    // :291, 306, 330, 341
    (
        "unknown variant of an animal",
        &[
            "Unknown wolf variant *, defaulting to PALE.",
            "Unknown frog variant *, defaulting to TEMPERATE.",
            "Unknown axolotl variant *, defaulting to LUCY.",
            "Unknown mooshroom variant *, defaulting to RED.",
        ],
    ),
    // :364
    (
        "variant at an entity that has none in Java",
        &["Received non-zero VARIANT * for unsupported entity *"],
    ),
    // :384
    (
        "colour at an entity that has none in Java",
        &["Received non-zero COLOR_INDEX * for unsupported entity *"],
    ),
    // :396
    (
        "owner that the bot can't see",
        &["Failed to find owner entity with id * for entity *"],
    ),
    // :402
    (
        "owner at an entity that can't have one in Java",
        &["Received OWNER for non-TAMEABLE_ANIMAL entity *"],
    ),
    // :675, 691, 707, 723
    (
        "target that the bot can't see",
        &[
            "Failed to find TARGET_A entity with id * for entity *",
            "Failed to find TARGET_B entity with id * for entity *",
            "Failed to find TARGET_C entity with id * for entity *",
            "Failed to find TARGET entity with id * for entity *",
        ],
    ),
    // :680, 696, 712
    (
        "wither's target at another entity",
        &[
            "Received TARGET_A for non-WITHER entity *",
            "Received TARGET_B for non-WITHER entity *",
            "Received TARGET_C for non-WITHER entity *",
        ],
    ),
    // :728
    (
        "guardian's target at another entity",
        &["Received TARGET for non-GUARDIAN entity * with non-zero value *"],
    ),
    // :419, 551
    (
        "armor stand's pose at another entity, or an unknown one",
        &[
            "Received POSE_INDEX for non-ARMOR_STAND entity *",
            "Unknown armor stand pose index *, defaulting to NONE.",
        ],
    ),
    // :601, 609, 614
    (
        "shulker's state at another entity",
        &[
            "Received ATTACH_FACE for non-SHULKER entity *",
            "Received PEEK_ID for non-SHULKER entity *",
            "Received ATTACH for non-SHULKER entity *",
        ],
    ),
    // :622, 630, 637
    (
        "effect cloud's state at another entity",
        &[
            "Received DATA_RADIUS for non-AREA_EFFECT_CLOUD entity *",
            "Received DATA_WAITING for non-AREA_EFFECT_CLOUD entity *",
            "Received DATA_PARTICLE for non-AREA_EFFECT_CLOUD entity *",
        ],
    ),
    // :568, 585, 593, 645, 656, 664, 737
    (
        "state of one kind of entity at another",
        &[
            "Received PUFFED_STATE for non-PUFFERFISH entity *",
            "Received GOAT_HORN_COUNT for non-GOAT entity *",
            "Received EATING_COUNTER for non-PANDA entity * with non-zero value *",
            "Received VALUE for non-EXPERIENCE_ORB entity *",
            "Received AUX_POWER for non-ARROW entity *",
            "Received INV for non-WITHER entity *",
            "Received BLOCK_TARGET for non-END_CRYSTAL entity *",
        ],
    ),
    // :804, 809, 931, 941
    (
        "property of an entity that isn't translated",
        &[
            "Received boolean property * for entity * with value *",
            "Received int property * for entity * with value *",
            "Received enum property * for entity * with value *",
            "Received float property * for entity * with value *",
        ],
    ),
    // :785, 794, 801, 822, 861, 909, 928
    (
        "property of one kind of entity at another",
        &[
            "Received can_move property for non-HAPPY_GHAST entity *",
            "Received has_nectar property for non-BEE entity *",
            "Received has_flower property for non-COPPER_GOLEM entity *",
            "Received climate_variant for unsupported entity *",
            "Received sound_variant for unsupported entity *",
            "Received chest_interaction for non-COPPER_GOLEM entity *",
            "Received oxidation_level for non-COPPER_GOLEM entity *",
        ],
    ),
    // :847, 888, 906, 925; EntityPackets.java:565
    (
        "property of an entity with an unknown value",
        &[
            "Failed to find variant * in registry * for entity *",
            "Failed to find sound variant * in registry * for entity *",
            "Received unknown chest_interaction state * for COPPER_GOLEM entity *",
            "Received unknown oxidation_level state * for COPPER_GOLEM entity *",
            "Received entity property with unknown type: *",
        ],
    ),
    // --- Chunks and blocks: storage/ChunkTracker.java, packet/WorldPackets.java, rewriter/
    // ChunkTracker.java:126
    (
        "chunk outside the distance the server named",
        &["Received chunk outside of render distance, but within load distance: *"],
    ),
    // ChunkTracker.java:333
    (
        "part of a chunk that nobody asked for",
        &["Received sub chunk that was not requested: *"],
    ),
    // ChunkTracker.java:340
    (
        "part of a chunk that's gone",
        &["Received sub chunk for unloaded chunk: *"],
    ),
    // WorldPackets.java:366
    (
        "part of a chunk that the server refused",
        &["Received sub chunk with result *"],
    ),
    // WorldPackets.java:275, 360
    (
        "chunk that couldn't be read",
        &["Error reading chunk data", "Error reading sub chunk data"],
    ),
    // api/chunk/blockstate/ValTagBlockStateUpgradeSchema.java:36, 48; BlockStateUpgrader.java:45;
    // BlockStateRewriter.java:176, 219
    (
        "gap in the translator's own table of blocks",
        &[
            "Missing block * in val tag block state upgrade schema",
            "Failed to load block state upgrade schema",
            "Missing bedrock -> java block state mapping: *",
            "Error while rewriting block state tag: *",
        ],
    ),
    // ChunkTracker.java:216, 549, 715; WorldEffectPackets.java:307, 430, 474;
    // blockentity/FlowerPotBlockEntityRewriter.java:66, 75
    (
        "block without a counterpart in Java",
        &["Missing block state: *"],
    ),
    // ChunkTracker.java:708, 737; FlowerPotBlockEntityRewriter.java:60
    (
        "block in an old or broken form",
        &[
            "Invalid block state tag: Palette=* Tag=*",
            "Missing legacy block state: *",
        ],
    ),
    // ChunkTracker.java:228, 605
    (
        "block that can't stand in water in Java",
        &["Missing waterlogged block state: *"],
    ),
    // ChunkTracker.java:231, 608
    (
        "two blocks in one place, neither of them water",
        &["Invalid layer 2 block state. L1: *, L2: *"],
    ),
    // ChunkTracker.java:643; protocol/data/JavaRegistries.java:88
    (
        "unknown biome",
        &["Missing biome: *", "Missing biome definition for *"],
    ),
    // rewriter/BlockEntityRewriter.java:132
    (
        "data for a block that holds none in Java",
        &["Missing block entity translation for *"],
    ),
    // rewriter/blockentity/: Banner:85, Beacon:54, MobSpawner:66, TrialSpawner:54, FlowerPot:81
    (
        "unknown detail of a block that holds data",
        &[
            "Unknown bedrock banner pattern: *",
            "Unknown bedrock beacon effect: *",
            "Unknown bedrock entity identifier: *",
            "Missing potted block state: *",
        ],
    ),
    // WorldPackets.java:144
    (
        "change to the world the bot is already in",
        &["Received CHANGE_DIMENSION packet for the same dimension"],
    ),
    // --- Sounds, particles, events: packet/WorldEffectPackets.java
    // :137, 161, 204, 251, 260, 750, 756
    (
        "unknown sound",
        &[
            "Unknown bedrock sound: *",
            "Unknown SoundEvent",
            "Missing level sound event mapping for *",
            "Missing * sound for *",
            "Missing block state (* level sound event): *",
        ],
    ),
    // :185, 284, 334
    (
        "unknown particle",
        &[
            "Unknown bedrock particle: *",
            "Unknown particle type: *",
            "Missing level event particle mapping for *",
        ],
    ),
    // :342, 483, 497, 659
    (
        "event in the world without a counterpart in Java",
        &[
            "Unknown LevelEvent: *",
            "Missing level event mapping for *",
            "Unhandled generic level event: *",
        ],
    ),
    // :674, 684, 695, 705, 715, 721
    (
        "event of a block that isn't handled",
        &[
            "Unhandled block event for *",
            "Unhandled chest block event: *",
            "Unhandled note block block event: *",
            "Unhandled mob spawner block event: *",
            "Unhandled end gateway block event: *",
        ],
    ),
    // :383, 388, 392
    (
        "server that paused the game or changed its speed",
        &[
            "Server paused the game. This is not supported by ViaBedrock.",
            "Server tick stepped the game. This is not supported by ViaBedrock.",
            "Server sped up the game. This is not supported by ViaBedrock.",
        ],
    ),
    // --- Menus and items: packet/InventoryPackets.java, packet/InteractionPackets.java, rewriter/Item*.java
    // InventoryPackets.java:105
    (
        "menu that the server opened over another one, turned down",
        &["Server tried to open container while another container is open"],
    ),
    // InventoryPackets.java:97, 131
    (
        "menu of a kind that isn't translated, turned down",
        &[
            "Unknown ContainerType: *",
            "Tried to open unimplemented container: *",
        ],
    ),
    // InventoryPackets.java:158
    (
        "close of a menu under another kind's name, not done",
        &["Server tried to close container, but container type was not correct"],
    ),
    // InventoryPackets.java:224
    (
        "window with buttons that couldn't be read",
        &["Error while deserializing form data: *"],
    ),
    // api/model/container/Container.java:92
    (
        "item for a slot that the menu doesn't have",
        &["Tried to set item for *, but slot was out of bounds (*)"],
    ),
    // api/model/container/Container.java:104
    (
        "menu's content with another number of slots, not taken",
        &["Tried to set items for *, but items array length was not correct (*)"],
    ),
    // InventoryPackets.java:348
    (
        "held slot of something other than the bot's inventory",
        &["Tried to set hotbar slot with wrong container id: *"],
    ),
    // InventoryPackets.java:377
    (
        "unknown armor slot",
        &["Unknown SharedTypes_Legacy_ArmorSlot: *"],
    ),
    // InteractionPackets.java:296, 307
    (
        "inventory action of an unknown kind",
        &[
            "Received inventory action for unknown container ID: *",
            "Received unsupported inventory transaction type: *",
        ],
    ),
    // ItemRewriter.java:131, 159, 208, 247; api/item/ItemUpgrader.java:52
    (
        "item without a counterpart in Java",
        &[
            "Missing item identifier for id: *",
            "Missing meta: * for item: *",
            "Missing bedrock -> java item mapping for *",
            "Could not find item *",
            "Failed to load item upgrade schema",
        ],
    ),
    // ItemDataRewriter.java:82, 93, 99
    (
        "unknown enchantment",
        &[
            "Unknown enchantment with id * and level *",
            "Enchantment entry is null for enchantment *",
        ],
    ),
    // --- Chat, commands and the screen: packet/ChatPackets.java, packet/HudPackets.java
    // ChatPackets.java:96
    (
        "chat of an unknown kind, left out",
        &["Unknown TextPacketType: *"],
    ),
    // ChatPackets.java:160, HudPackets.java:220
    (
        "text that couldn't be translated",
        &["Error while translating '*"],
    ),
    // ChatPackets.java:227
    (
        "change to a list of names that no command here uses",
        &["Received update for unknown soft enum: *"],
    ),
    // ChatPackets.java:234; storage/CommandsStorage.java:300, 308
    (
        "part of the command list that isn't handled",
        &[
            "Unknown SoftEnumUpdateType: *",
            "Unhandled command parameter type: *",
            "Invalid command parameter: *",
        ],
    ),
    // HudPackets.java:169, 238, 332, 386
    (
        "title, scoreboard or boss bar of an unknown kind",
        &[
            "Unknown SetTitlePacketPayload_TitleType: *",
            "Unknown bedrock scoreboard display slot: *",
            "Unknown ScoreboardIdentityPacketType: *",
            "Unknown BossEventUpdateType: *",
        ],
    ),
    // --- The bot itself and the join: packet/ClientPlayerPackets.java, packet/JoinPackets.java
    // ClientPlayerPackets.java:84, 144, 168; InteractionPackets.java:192; WorldPackets.java:106
    (
        "unknown state or action of the bot's own",
        &[
            "Unknown PlayerRespawnState: *",
            "Unknown PlayerActionType: *",
            "Unknown RewindType: *",
            "Unknown block face id: *",
            "Unknown SpawnPositionType: *",
        ],
    ),
    // JoinPackets.java:97, 116, 126, 150, 188, 350, 457; BedrockProtocol.java:174
    (
        "step of the join out of its order",
        &[
            "Tried to change world properties after the world was already loaded",
            "Skipping reconfigure packet as it is not supported by the client. This may cause issues.",
            "Unknown PlayStatus: *",
            "Invalid vanilla version: *",
            "Received ITEM_REGISTRY after item rewriter was already initialized",
            "Skipping LOGIN state",
        ],
    ),
    // BedrockProtocol.java:182
    (
        "packet that came before the world, left out",
        &["Received packet * outside PLAY state. Ignoring it."],
    ),
    // JoinPackets.java:360; ResourcePackPackets.java:131
    (
        "experiment that the server has switched on",
        &[
            "This server uses an unsupported experimental feature: *",
            "This server uses an experimental resource pack: *",
        ],
    ),
    // storage/GameRulesStorage.java:54
    ("unknown game rule", &["Received unknown game rule: *"]),
    // --- Resource packs: packet/ResourcePackPackets.java, storage/ResourcePackLoadStateTracker.java,
    // api/resourcepack/, JoinPackets.java:208
    (
        "resource pack that's left out or couldn't be used",
        &[
            "Skipping resource pack negotiation",
            "Received RESOURCE_PACKS_INFO after resource pack negotiation was already started/finished",
            "Failed to save resource pack: *",
            "Missing resource pack: *",
            "Received RESOURCE_PACK_CHUNK_DATA for unknown pack: *",
            "Client resource pack download/load failed",
            "Failed to load resource pack: *",
            "Failed to download resource pack: *",
            "Failed to convert resource packs",
            "Missing resource pack file: *",
            "Failed to parse * in pack *",
        ],
    ),
    // --- The connection: netty/, protocol/BedrockProtocol.java, packet/MultiStatePackets.java,
    // storage/PacketSyncStorage.java
    // BedrockProtocol.java:170
    (
        "unknown packet, left out",
        &["Received unknown packet * in state * with content: *"],
    ),
    // BatchLengthCodec.java:44, CompressionCodec.java:91, PacketCodec.java:48
    (
        "packet with a broken frame, left out",
        &[
            "Dropping packet with invalid length: *",
            "Dropping packet with unknown PacketCompressionAlgorithm: *",
            "Dropping packet with invalid sender sub client id: *",
        ],
    ),
    // MultiStatePackets.java:108
    (
        "pong that nobody waited for",
        &["Received unexpected pong with id *"],
    ),
    // PacketSyncStorage.java:51, 66
    (
        "ping that was still open when its number came round again",
        &[
            "Overwrote pending network stack latency response with id *",
            "Overwrote pending action with id *",
        ],
    ),
    // BedrockProtocol.java:205
    ("state that ends the connection", &["Illegal state: *"]),
    // --- The translator's own files: protocol/data/BedrockMappingData.java,
    // protocol/provider/impl/DiskBlobCacheProvider.java:45, 59
    (
        "file of the translator's own that couldn't be read",
        &[
            "Failed to load resource packs",
            "Failed to load skin packs",
            "Failed to open BlobDB, deleting it...",
            "Failed to close blob cache",
            "Failed to open *",
            "Failed to read *",
        ],
    ),
];

const VIAVERSION: &[Kind] = &[
    // AbstractProtocol.java:495, 497; PacketHandlers.java:148; UserConnectionImpl.java:352
    (
        "packet that failed while it was translated",
        &[
            "ERROR IN * IN REMAP OF *",
            "ERROR IN *",
            "Failed to handle packet",
            "Exception thrown by exceptionCaught of *",
        ],
    ),
    // PacketWrapperImpl.java:192
    (
        "packet's field with another type",
        &["Possible type mismatch: * -> *"],
    ),
    // ComponentUtil.java:69, 85, 115; ComponentRewriterBase.java:261; ComponentType.java:48
    (
        "text that couldn't be converted",
        &[
            "Error converting tag: *",
            "Error converting component: *",
            "Error when trying to parse json: *",
        ],
    ),
    // ViaBedrock's rewriter/ItemRewriter.java:112 and api/io/BlobDb.java:58, which use this logger
    (
        "gap in the translator's own table of items",
        &["Missing block for block item: *"],
    ),
    (
        "file of the translator's own that couldn't be read",
        &["Failed to write pending blob"],
    ),
    // MappingDataBase.java:415; StructuredDataContainer.java:285; EntityTypeUtil.java:109
    (
        "gap in ViaVersion's tables",
        &[
            "Missing * * for * * *",
            "Could not find item data serializer for type *",
            "Could not find * type id *",
        ],
    ),
    // ConnectionManagerImpl.java:56
    (
        "second connection with the same ID",
        &["Duplicate UUID on frontend connection! (*)"],
    ),
    // UpdateUtil.java:61, 68, 80, 86
    (
        "failed look for a newer ViaVersion",
        &[
            "Could not check for updates, check your connection.",
            "You are using a debug/custom version, consider updating.",
            "There is a newer plugin version available: *",
            "You are running a newer version of the plugin than is released!",
        ],
    ),
    // ViaManagerImpl.java:253, 279 to 284
    (
        "ViaVersion's advice on versions",
        &[
            "The Vanilla protocol of Minecraft *",
            "You are running an outdated Java version*",
            "ViaVersion no longer officially supports this version of Java*",
            "See https://github.com/ViaVersion/ViaVersion/releases/*",
            "Please update your Java runtime to at least Java *",
            "At some point in the future, ViaVersion will no longer be compatible *",
        ],
    ),
];

const VIAPROXY: &[Kind] = &[
    // cli/command/CommandManager.java:77
    (
        "two of ViaProxy's console commands that can be mistaken",
        &["Ambiguity between arguments * and * with inputs: *"],
    ),
    // ViaProxyConfig.java:63, 591 to 596; ViaProxyCLIConfig.java:62
    (
        "setting that ViaProxy didn't take",
        &[
            "Failed to deserialize option '*",
            "Invalid backend version. Defaulting to auto detect.",
            "=== Supported backend server versions ===",
            "===================================",
        ],
    ),
    // tasks/UpdateCheckTask.java:74, 79; tasks/SystemRequirementsCheck.java:42
    (
        "ViaProxy's advice on its version or memory",
        &[
            "You are running a dev version of ViaProxy",
            "You are running an outdated version of ViaProxy! Latest version: *",
            "ViaProxy has less than 512MB of RAM. *",
        ],
    ),
    // proxy/client2proxy/Client2ProxyHandler.java:343
    (
        "server that couldn't be reached",
        &["Error while connecting to the backend server"],
    ),
    // plugins/PluginManager.java:85, 111, 149, 163, 179, 191
    (
        "plugin that ViaProxy couldn't use",
        &[
            "Unable to load plugin '*'",
            "Failed to setup class downgrading",
            "Plugin '*' depends on '*' which is not loaded",
            "Failed to enable plugin '*'",
            "Failed to disable plugin '*'",
        ],
    ),
    // protocoltranslator/impl/ViaProxyViaCodec.java:38
    (
        "packet that failed while it was translated",
        &["ProtocolTranslator packet translation error occurred"],
    ),
    // proxy/util/ExceptionUtil.java:39
    (
        "fault in the connection that nobody handled",
        &["Caught unhandled netty exception"],
    ),
    // proxy/packethandler/ResourcePackPacketHandler.java:87
    (
        "resource pack that's left out or couldn't be used",
        &["Failed to send resource pack"],
    ),
];

/// transport-nethernet/.../NetherNetClientChannel.java:291, 336
const TRANSPORT: &[Kind] = &[(
    "connection that had to begin anew or found no way",
    &[
        "PeerConnection entered FAILED state, resetting and retrying handshake.",
        "Gathering complete for * but the local description is unavailable: *",
    ],
)];

/// Which kinds belong to which logger, as its name stands in the line's head.
const LOGGERS: &[(&str, &[Kind])] = &[
    ("ViaBedrock", VIABEDROCK),
    ("ViaVersion", VIAVERSION),
    ("ViaProxy", VIAPROXY),
    ("NetherNetClientChannel", TRANSPORT),
];

/// The name for a line of this logger's, if it's one of the known kinds.
pub(crate) fn kind(logger: &str, words: &str) -> Option<&'static str> {
    let (_, kinds) = LOGGERS.iter().find(|(known, _)| *known == logger)?;
    kinds
        .iter()
        .find(|(_, templates)| templates.iter().any(|template| fits(template, words)))
        .map(|(name, _)| *name)
}

/// Whether `words` are the template's fixed words, in their order and from end to end, with anything
/// in the place of each `*`.
fn fits(template: &str, words: &str) -> bool {
    let Some((begin, rest)) = template.split_once('*') else {
        return template == words;
    };
    let (middle, end) = rest
        .rsplit_once('*')
        .map_or((None, rest), |(middle, end)| (Some(middle), end));
    let Some(mut words) = words
        .strip_prefix(begin)
        .and_then(|words| words.strip_suffix(end))
    else {
        return false;
    };
    middle.is_none_or(|middle| {
        middle.split('*').all(|fixed| {
            words.split_once(fixed).is_some_and(|(_, behind)| {
                words = behind;
                true
            })
        })
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What a changing part can hold, all made up: a player's name, an address, a token, IDs, a block's
    /// data, and nothing at all.
    pub(crate) const CHANGING: &[&str] = &[
        "Marked_Player7",
        "play.s7-mark.example.com:19132",
        "192.0.2.77",
        "eyJhbGciOiJFUzM4NCJ9.eyJTN01BUksiOjF9.c2ln",
        "2535477777777777",
        "018bcfe5-6800-7bab-abab-000000005757",
        "CompoundTag{name:\"Marked Player7\",id:-257}",
        "",
    ];

    /// One line of each template, with `part` wherever it changes: its logger, its name and its words.
    pub(crate) fn lines(part: &str) -> impl Iterator<Item = (&'static str, &'static str, String)> {
        LOGGERS.iter().flat_map(move |(logger, kinds)| {
            kinds.iter().flat_map(move |(name, templates)| {
                templates
                    .iter()
                    .map(move |template| (*logger, *name, template.replace('*', part)))
            })
        })
    }

    #[test]
    fn each_template_is_told_as_its_own_kind_whatever_stands_in_it() {
        for part in CHANGING {
            for (logger, name, words) in lines(part) {
                assert_eq!(kind(logger, &words), Some(name), "({logger}) {words}");
            }
        }
    }

    #[test]
    fn a_line_that_only_holds_a_templates_words_has_no_kind() {
        for words in [
            "",
            "Marked_Player7",
            "Unknown",
            "Unknown something: Marked_Player7",
            // Chat with a template's words in it, which isn't how a line of that template begins.
            "<Marked_Player7> Unknown ActorEvent: 5",
            " Unknown ActorEvent: 5",
            "unknown actorevent: 5",
            // A template's beginning without its end, and its end without what comes before.
            "Unknown wolf variant Marked_Player7",
            "Unknown wolf variant , defaulting to RED.",
            "Received packet Marked_Player7",
            "Skipping LOGIN state Marked_Player7",
            // The fixed parts on both sides of a changing one can't share a letter.
            "Received packet outside PLAY state. Ignoring it.",
        ] {
            assert_eq!(kind("ViaBedrock", words), None, "{words}");
        }
    }

    #[test]
    fn a_line_counts_only_under_the_logger_that_writes_it() {
        assert_eq!(
            kind("ViaBedrock", "Unknown ActorEvent: 5"),
            Some("unknown event of an entity")
        );
        for logger in ["ViaVersion", "ViaProxy", "Marked_Player7", "viabedrock", ""] {
            assert_eq!(kind(logger, "Unknown ActorEvent: 5"), None, "{logger}");
        }
    }

    #[test]
    fn a_name_is_plain_words_of_our_own() {
        let mut names = 0;
        for (_, name, _) in lines("") {
            names += 1;
            assert!(
                (10..=70).contains(&name.len())
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphabetic() || " ',".contains(c)),
                "{name}"
            );
        }
        assert!(names > 150, "{names}");
    }

    /// Else a line could be told by nothing but what stands in it.
    #[test]
    fn a_template_begins_with_fixed_words() {
        for (_, name, words) in lines("\0") {
            let fixed = words.split('\0').next().unwrap_or_default();
            assert!(fixed.trim().len() >= 6, "{name}: {fixed:?}");
        }
    }
}
