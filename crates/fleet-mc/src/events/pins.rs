//! The packets azalea 0.17.0 drops for a text it can't read, each pinned
//! against azalea alone (Plan.md P18.3), and what a bot then believes.
//!
//! A vanilla client shows these texts, and azalea's reader refuses them:
//!
//! - **a shadow whose colour's alpha is 128 or more**: the server writes
//!   the ARGB number in a signed int, so it's negative, and azalea reads it
//!   as an unsigned one;
//! - **an icon**, a sprite or a player's head: the server writes its fields
//!   without the kind azalea asks for.
//!
//! azalea then drops the whole packet, whatever else it holds, with an
//! `error` line of its own ("Error reading packet"). The session gets no
//! event and no counter of azalea's: fleet-mc hears of it from that line
//! ([`crate::unread`], ADR-0062), and knows its name and nothing it held.
//!
//! A test here fails when azalea reads such a text, and the pin's bump then
//! takes that text out of these tests' values:
//!
//! - [`Written::DarkShadow`] at azalea's commit
//!   `b6c40c373424ebbf5bf721a81862f6570651f5f3` ("use proper codec for
//!   reading shadow colors");
//! - [`Written::Sprite`] and [`Written::Head`] at none so far. Its
//!   `a75613c6a9e305c0975bdc73c2aaee80fe94002d` ("fix `ObjectComponent`
//!   parsing") reads an icon's fields where a server writes them, but still
//!   asks for the kind, which a server leaves out
//!   ([`azalea_asks_for_an_icons_kind`]).
//!
//! The worst of it is held where the clicks are: a lost page leaves the page
//! before in the bot's screen
//! (`menu::tests::azalea_still_shows_the_page_before_when_it_cant_read_the_next`),
//! and no click goes out onto it
//! (`menu::tests::a_click_on_the_page_before_one_azalea_couldnt_read_is_refused`).

use std::io::Cursor;

use azalea::buf::{AzBuf as _, Ctx};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::objectives::ObjectiveCriteria;
use azalea::protocol::packets::config::ClientboundConfigPacket;
use azalea::protocol::packets::game::c_boss_event::{
    AddOperation, BossBarColor, BossBarOverlay, Operation, Properties, Style,
};
use azalea::protocol::packets::game::c_merchant_offers::{
    DataComponentExactPredicate, ItemCost, MerchantOffer,
};
use azalea::protocol::packets::game::c_player_chat::{
    ChatTypeBound, FilterMask, PackedLastSeenMessages, PackedSignedMessageBody,
};
use azalea::protocol::packets::game::c_player_info_update::{ActionEnumSet, PlayerInfoEntry};
use azalea::protocol::packets::game::c_set_objective;
use azalea::protocol::packets::game::c_set_player_team::{
    self, CollisionRule, NameTagVisibility, Parameters,
};
use azalea::protocol::packets::game::{
    ClientboundBlockEntityData, ClientboundBossEvent, ClientboundContainerSetContent,
    ClientboundContainerSetSlot, ClientboundDisconnect, ClientboundDisguisedChat,
    ClientboundGamePacket, ClientboundMerchantOffers, ClientboundOpenScreen, ClientboundPlayerChat,
    ClientboundPlayerCombatKill, ClientboundPlayerInfoUpdate, ClientboundResourcePackPush,
    ClientboundServerData, ClientboundSetActionBarText, ClientboundSetCursorItem,
    ClientboundSetObjective, ClientboundSetPlayerInventory, ClientboundSetPlayerTeam,
    ClientboundSetScore, ClientboundSetSubtitleText, ClientboundSetTitleText,
    ClientboundSystemChat, ClientboundTabList,
};
use azalea::protocol::packets::login::ClientboundLoginPacket;
use azalea::protocol::packets::{Packet, ProtocolPacket};
use azalea::registry::Holder;
use azalea::registry::builtin::{BlockEntityKind, ItemKind, MenuKind};
use azalea::registry::data::ChatKind;
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::{ItemStack, components};
use azalea::{BlockPos, Event, FormattedText};
use fleet_core::disconnect::{ConflictKind, DisconnectClass, DisconnectReason, PermanentKind};
use rstest::rstest;

use super::map::{Mapped, Terminal, map_event};
use crate::testing::{Written, mark, read_as_azalea, sent_with, translation};

const SOMEONE: &str = "0123e567-89ab-4def-8123-456789abcdef";

/// Reads a packet with a text in the place of its [`mark`], as azalea's
/// connection does in the packet's state: `Err` says why it's dropped.
type Reads = Box<dyn Fn(&[u8]) -> Result<(), String>>;

fn reads<P: ProtocolPacket + core::fmt::Debug + 'static>(packet: P) -> Reads {
    Box::new(move |text| read_as_azalea::<P>(&sent_with(&packet, text)).map(drop))
}

fn game_packet(packet: impl Packet<ClientboundGamePacket>) -> ClientboundGamePacket {
    packet.into_variant()
}

fn game(packet: impl Packet<ClientboundGamePacket>) -> Reads {
    reads(game_packet(packet))
}

fn config(packet: impl Packet<ClientboundConfigPacket>) -> Reads {
    reads(packet.into_variant())
}

fn named() -> ItemStack {
    ItemStack::new(ItemKind::Diamond, 1).with_component(components::CustomName { name: mark() })
}

fn with_lore() -> ItemStack {
    ItemStack::new(ItemKind::Diamond, 1).with_component(components::Lore {
        lines: vec!["Price".into(), mark()],
    })
}

fn content(item: ItemStack) -> ClientboundContainerSetContent {
    ClientboundContainerSetContent {
        container_id: 1,
        state_id: 1,
        items: vec![ItemStack::Empty, item, ItemStack::new(ItemKind::Dirt, 1)],
        carried_item: ItemStack::Empty,
    }
}

fn slot(item: ItemStack) -> ClientboundContainerSetSlot {
    ClientboundContainerSetSlot {
        container_id: 1,
        state_id: 1,
        slot: 13,
        item_stack: item,
    }
}

fn trades(result: ItemStack) -> ClientboundMerchantOffers {
    ClientboundMerchantOffers {
        container_id: 1,
        offers: vec![MerchantOffer {
            base_cost_a: ItemCost {
                item: ItemKind::Emerald,
                count: 1,
                components: DataComponentExactPredicate {
                    expected: Vec::new(),
                },
            },
            result,
            cost_b: None,
            out_of_stock: false,
            uses: 0,
            max_uses: 12,
            xp: 1,
            special_price_diff: 0,
            price_multiplier: 0.05,
            demand: 0,
        }],
        villager_level: 1,
        villager_xp: 0,
        show_progress: false,
        can_restock: false,
    }
}

/// A player's message, whose text or sender's name is the server's own.
fn player_chat(text: FormattedText, name: FormattedText) -> ClientboundPlayerChat {
    ClientboundPlayerChat {
        global_index: 0,
        sender: SOMEONE.parse().unwrap(),
        index: 0,
        signature: None,
        body: PackedSignedMessageBody {
            content: "hello".to_owned(),
            timestamp: 0,
            salt: 0,
            last_seen: PackedLastSeenMessages { entries: vec![] },
        },
        unsigned_content: Some(text),
        filter_mask: FilterMask::PassThrough,
        chat_type: chat_type(name),
    }
}

fn chat_type(name: FormattedText) -> ChatTypeBound {
    ChatTypeBound {
        chat_type: Holder::Reference(ChatKind::Chat),
        name,
        target_name: None,
    }
}

fn resource_pack() -> ClientboundResourcePackPush {
    ClientboundResourcePackPush {
        id: SOMEONE.parse().unwrap(),
        url: "https://example.com/pack.zip".to_owned(),
        hash: String::new(),
        required: true,
        prompt: Some(mark()),
    }
}

fn boss_bar() -> ClientboundBossEvent {
    ClientboundBossEvent {
        id: SOMEONE.parse().unwrap(),
        operation: Operation::Add(AddOperation {
            name: mark(),
            progress: 1.0,
            style: Style {
                color: BossBarColor::White,
                overlay: BossBarOverlay::Progress,
            },
            properties: Properties {
                darken_screen: false,
                play_music: false,
                create_world_fog: false,
            },
        }),
    }
}

fn team() -> ClientboundSetPlayerTeam {
    ClientboundSetPlayerTeam {
        name: "line1".to_owned(),
        method: c_set_player_team::Method::Change(Parameters {
            display_name: "line1".into(),
            player_prefix: mark(),
            player_suffix: "".into(),
            nametag_visibility: NameTagVisibility::Always,
            collision_rule: CollisionRule::Always,
            color: None,
            options: 0,
        }),
    }
}

fn objective() -> ClientboundSetObjective {
    ClientboundSetObjective {
        objective_name: "hud".to_owned(),
        method: c_set_objective::Method::Change {
            display_name: mark(),
            render_type: ObjectiveCriteria::Integer,
            number_format: None,
        },
    }
}

fn score() -> ClientboundSetScore {
    ClientboundSetScore {
        owner: "line1".to_owned(),
        objective_name: "hud".to_owned(),
        score: 1,
        display: Some(mark()),
        number_format: None,
    }
}

/// A tab list's entry gets a display name.
fn tab_entry() -> ClientboundPlayerInfoUpdate {
    let mut entry = PlayerInfoEntry {
        display_name: Some(Box::new(mark())),
        ..PlayerInfoEntry::default()
    };
    entry.profile.uuid = SOMEONE.parse().unwrap();
    ClientboundPlayerInfoUpdate {
        actions: ActionEnumSet {
            add_player: false,
            initialize_chat: false,
            update_game_mode: false,
            update_listed: false,
            update_latency: false,
            update_display_name: true,
            update_list_order: false,
            update_hat: false,
        },
        entries: vec![entry],
    }
}

/// Every place a server's text has in a packet, with what a bot loses when
/// azalea drops it.
#[rstest]
// The open screen keeps the content before, or none at all: a script reads
// and clicks slots that hold something else by now (the module's docs).
#[case::a_contents_item_with_a_name(game(content(named())))]
#[case::a_contents_item_with_lore(game(content(with_lore())))]
#[case::a_slots_item_with_a_name(game(slot(named())))]
#[case::a_slots_item_with_lore(game(slot(with_lore())))]
#[case::the_cursors_item(game(ClientboundSetCursorItem { contents: named() }))]
#[case::a_slot_of_the_bots_inventory(game(ClientboundSetPlayerInventory { slot: 9, contents: named() }))]
// A merchant's screen shows no trade.
#[case::a_trades_item(game(trades(named())))]
// No screen opens for the bot, though it's open on the server: `menu` stays
// without one and `on_menu_open` never runs.
#[case::a_screens_title(game(ClientboundOpenScreen {
    container_id: 1,
    menu_type: MenuKind::Generic9x3,
    title: mark(),
}))]
// The line is in no chat view, no history and no `on_chat`: a command's
// answer, a payment's receipt.
#[case::a_system_message(game(ClientboundSystemChat { content: mark(), overlay: false }))]
#[case::a_players_message(game(player_chat(mark(), "AfkBot2".into())))]
#[case::a_players_name_in_chat(game(player_chat("hello".into(), mark())))]
#[case::a_message_without_a_player(game(ClientboundDisguisedChat {
    message: mark(),
    chat_type: chat_type("AfkBot2".into()),
}))]
// The bot learns only that the connection closed (`…_ends_as_a_closed_…`).
#[case::a_kick(game(ClientboundDisconnect { reason: mark() }))]
#[case::a_kick_before_the_world(config(ClientboundDisconnect { reason: mark() }))]
// The bot never answers the server's resource pack. A vanilla server waits
// for the answer before it lets a player into the world, so the bot doesn't
// get in: its connect timeout ends each try.
#[case::a_resource_packs_prompt(game(resource_pack()))]
#[case::a_resource_packs_prompt_before_the_world(config(resource_pack()))]
// Only the message: azalea sees the bot's death from its health too.
#[case::a_death_message(game(ClientboundPlayerCombatKill { player_id: MinecraftEntityId(1), message: mark() }))]
// The sidebar: nothing reads it yet, and its reader (Plan.md P18.11) can't
// before azalea does.
#[case::a_sidebars_title(game(objective()))]
#[case::a_sidebars_score(game(score()))]
#[case::a_sidebars_team(game(team()))]
// Nothing in fleet-mc reads these.
#[case::a_title(game(ClientboundSetTitleText { text: mark() }))]
#[case::a_subtitle(game(ClientboundSetSubtitleText { text: mark() }))]
#[case::the_action_bar(game(ClientboundSetActionBarText { text: mark() }))]
#[case::a_boss_bar(game(boss_bar()))]
#[case::the_tab_lists_header(game(ClientboundTabList { header: mark(), footer: "".into() }))]
#[case::a_tab_lists_entry(game(tab_entry()))]
#[case::the_servers_description(game(ClientboundServerData { motd: mark(), icon_bytes: None }))]
fn azalea_drops_a_packet_for_a_text_it_cant_read(
    #[case] reads: Reads,
    #[values(Written::DarkShadow, Written::Sprite, Written::Head)] text: Written,
) {
    assert_eq!(reads(&Written::Plain.nbt()), Ok(()), "the packet itself");

    let read = reads(&text.nbt());

    assert!(read.is_err(), "azalea reads it now");
}

/// An icon's kind, `atlas` for a sprite, is a key azalea can't do without.
/// A Paper 26.4.1 server writes a sprite as `{"sprite":…}` alone, as the
/// harness recorded it (`spikes/s5-hud/src/repair.rs`). At the pin azalea
/// also wants both inside a compound of their own, which `a75613c` ends:
/// this test then takes the two keys out of it, and still fails if the kind
/// became optional.
#[test]
fn azalea_asks_for_an_icons_kind() {
    let read = |json: &str| serde_json::from_str::<FormattedText>(json).is_ok();

    assert!(read(
        r#"{"object":{"object":"atlas","sprite":"block/stone"}}"#
    ));
    assert!(!read(r#"{"object":{"sprite":"block/stone"}}"#));
}

/// A sign's text stays NBT to azalea, so no text of a sign loses its
/// packet; a chunk holds its signs the same way.
#[rstest]
fn azalea_reads_a_sign_whatever_its_text(
    #[values(Written::DarkShadow, Written::Sprite, Written::Head)] text: Written,
) {
    let ctx = Ctx::new(&*VANILLA_REGISTRIES);
    let mut bytes = Vec::new();
    BlockPos::new(3, 64, -2)
        .azalea_write(ctx, &mut bytes)
        .unwrap();
    BlockEntityKind::Sign.azalea_write(ctx, &mut bytes).unwrap();
    // `{"front_text":{"messages":[text]}}`, whose list holds compounds.
    bytes.extend_from_slice(b"\x0a\x0a\x00\x0afront_text");
    bytes.extend_from_slice(b"\x09\x00\x08messages\x0a\x00\x00\x00\x01");
    bytes.extend_from_slice(&text.nbt()[1..]);
    bytes.extend_from_slice(&[0, 0]);

    let sign = ClientboundBlockEntityData::azalea_read(ctx, &mut Cursor::new(&bytes)).unwrap();

    assert!(sign.tag.compound("front_text").is_some(), "{sign:?}");
}

/// What azalea reports when the server kicks the bot with `reason`: with
/// a packet azalea drops, the server closes the connection next, and
/// azalea reports a disconnect without a reason (`map`'s module docs).
fn ends_as(reason: Result<FormattedText, String>) -> DisconnectReason {
    match map_event(&Event::Disconnect(reason.ok())) {
        Mapped::Terminal(Terminal::Disconnected(reason)) => reason,
        other => panic!("expected a disconnect, got {other:?}"),
    }
}

/// The reason of a kick in the world.
fn kicked(reason: &[u8]) -> Result<FormattedText, String> {
    let kick = ClientboundDisconnect { reason: mark() };
    match read_as_azalea(&sent_with(&game_packet(kick), reason))? {
        ClientboundGamePacket::Disconnect(kick) => Ok(kick.reason),
        other => panic!("expected a kick, got {other:?}"),
    }
}

/// The reason of a kick at the login, which is JSON text there.
fn refused(json: &str) -> Result<FormattedText, String> {
    let length = u8::try_from(json.len()).unwrap();
    assert!(length < 0x80, "one byte holds the length");
    let bytes = [&[0, length], json.as_bytes()].concat();
    match read_as_azalea(&bytes)? {
        ClientboundLoginPacket::LoginDisconnect(kick) => Ok(kick.reason),
        other => panic!("expected a kick, got {other:?}"),
    }
}

/// A kick is classified by its key, and one azalea drops has none: of a
/// duplicate login or a ban azalea reports only a closed connection. The
/// bridge makes that a kick whose reason couldn't be read
/// ([`super::kick`], ADR-0062), which waits long and stops the bot at the
/// third in a row: neither a human who plays nor a ban is known from it.
/// Vanilla's own kicks are a bare key without a shadow; only a server that
/// dresses its texts sends one with it.
#[rstest]
#[case::a_duplicate_login(
    "multiplayer.disconnect.duplicate_login",
    DisconnectClass::Conflict { kind: ConflictKind::DuplicateLogin }
)]
#[case::a_ban(
    "multiplayer.disconnect.banned",
    DisconnectClass::Permanent { kind: PermanentKind::Banned }
)]
fn azalea_reports_a_kick_with_a_dark_shadow_as_a_closed_connection(
    #[case] key: &str,
    #[case] class: DisconnectClass,
) {
    let dressed = format!(r#"{{"translate":"{key}","shadow_color":-16777216}}"#);

    let plain = [
        ends_as(kicked(&translation(key, false))),
        ends_as(refused(&format!(r#"{{"translate":"{key}"}}"#))),
    ];
    let dark = [
        ends_as(kicked(&translation(key, true))),
        ends_as(refused(&dressed)),
    ];

    assert_eq!(plain.map(|reason| reason.classify()), [class; 2]);
    assert_eq!(dark, [const { DisconnectReason::ConnectionClosed }; 2]);
    assert_eq!(
        dark.map(|reason| reason.classify()),
        [DisconnectClass::Transient; 2]
    );
}
