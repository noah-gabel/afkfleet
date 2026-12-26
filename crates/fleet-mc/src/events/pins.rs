//! The packets azalea 0.17.0 drops for a text it can't read, each pinned
//! against azalea alone (Plan.md P18.3), and what a bot then believes.
//!
//! A vanilla client shows these texts, and azalea's reader refuses them:
//! **an icon**, a sprite or a player's head, whose fields the server writes
//! without the kind azalea asks for.
//!
//! azalea then drops the whole packet, whatever else it holds, with an
//! `error` line of its own ("Error reading packet"). The session gets no
//! event and no counter of azalea's: fleet-mc hears of it from that line
//! ([`crate::unread`], ADR-0062), and knows its name and nothing it held.
//!
//! A test here fails when azalea reads such a text, and the pin's bump then
//! takes that text out of these tests' values. No commit of azalea's reads
//! [`Written::Sprite`] or [`Written::Head`] so far: since
//! `a75613c6a9e305c0975bdc73c2aaee80fe94002d` ("fix `ObjectComponent`
//! parsing") it looks for an icon's fields where a server writes them, but
//! still asks for the kind, which a server leaves out
//! ([`azalea_asks_for_an_icons_kind`]).
//!
//! **A shadow whose colour's alpha is 128 or more was the third such text**
//! until the pinned commit, `b6c40c373424ebbf5bf721a81862f6570651f5f3` ("use
//! proper codec for reading shadow colors"; ADR-0064). The tests of it hold
//! that azalea reads it now.
//!
//! The worst of it is held where the clicks are: a lost page leaves the page
//! before in the bot's screen
//! (`menu::tests::azalea_still_shows_the_page_before_when_it_cant_read_the_next`),
//! and no click goes out onto it
//! (`menu::tests::a_click_on_the_page_before_one_azalea_couldnt_read_is_refused`).

use std::io::Cursor;

use azalea::buf::{AzBuf as _, Ctx};
use azalea::core::color::ArgbColor;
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
use super::render::render;
use crate::testing::{Dress, Written, mark, read_as_azalea, sent_with, translation};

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

/// Every place a server's text has in a packet, by name, with what a bot
/// loses when azalea drops it.
fn places() -> Vec<(&'static str, Reads)> {
    vec![
        // The open screen keeps the content before, or none at all: a script reads
        // and clicks slots that hold something else by now (the module's docs).
        ("a_contents_item_with_a_name", game(content(named()))),
        ("a_contents_item_with_lore", game(content(with_lore()))),
        ("a_slots_item_with_a_name", game(slot(named()))),
        ("a_slots_item_with_lore", game(slot(with_lore()))),
        (
            "the_cursors_item",
            game(ClientboundSetCursorItem { contents: named() }),
        ),
        (
            "a_slot_of_the_bots_inventory",
            game(ClientboundSetPlayerInventory {
                slot: 9,
                contents: named(),
            }),
        ),
        // A merchant's screen shows no trade.
        ("a_trades_item", game(trades(named()))),
        // No screen opens for the bot, though it's open on the server: `menu` stays
        // without one and `on_menu_open` never runs.
        (
            "a_screens_title",
            game(ClientboundOpenScreen {
                container_id: 1,
                menu_type: MenuKind::Generic9x3,
                title: mark(),
            }),
        ),
        // The line is in no chat view, no history and no `on_chat`: a command's
        // answer, a payment's receipt.
        (
            "a_system_message",
            game(ClientboundSystemChat {
                content: mark(),
                overlay: false,
            }),
        ),
        (
            "a_players_message",
            game(player_chat(mark(), "AfkBot2".into())),
        ),
        (
            "a_players_name_in_chat",
            game(player_chat("hello".into(), mark())),
        ),
        (
            "a_message_without_a_player",
            game(ClientboundDisguisedChat {
                message: mark(),
                chat_type: chat_type("AfkBot2".into()),
            }),
        ),
        // The bot learns only that the connection closed (`…_ends_as_a_closed_…`).
        ("a_kick", game(ClientboundDisconnect { reason: mark() })),
        (
            "a_kick_before_the_world",
            config(ClientboundDisconnect { reason: mark() }),
        ),
        // The bot never answers the server's resource pack. A vanilla server waits
        // for the answer before it lets a player into the world, so the bot doesn't
        // get in: its connect timeout ends each try.
        ("a_resource_packs_prompt", game(resource_pack())),
        (
            "a_resource_packs_prompt_before_the_world",
            config(resource_pack()),
        ),
        // Only the message: azalea sees the bot's death from its health too.
        (
            "a_death_message",
            game(ClientboundPlayerCombatKill {
                player_id: MinecraftEntityId(1),
                message: mark(),
            }),
        ),
        // The sidebar: nothing reads it yet, and its reader (Plan.md P18.11) can't
        // before azalea does.
        ("a_sidebars_title", game(objective())),
        ("a_sidebars_score", game(score())),
        ("a_sidebars_team", game(team())),
        // Nothing in fleet-mc reads these.
        ("a_title", game(ClientboundSetTitleText { text: mark() })),
        (
            "a_subtitle",
            game(ClientboundSetSubtitleText { text: mark() }),
        ),
        (
            "the_action_bar",
            game(ClientboundSetActionBarText { text: mark() }),
        ),
        ("a_boss_bar", game(boss_bar())),
        (
            "the_tab_lists_header",
            game(ClientboundTabList {
                header: mark(),
                footer: "".into(),
            }),
        ),
        ("a_tab_lists_entry", game(tab_entry())),
        (
            "the_servers_description",
            game(ClientboundServerData {
                motd: mark(),
                icon_bytes: None,
            }),
        ),
    ]
}

/// The places whose packet azalea reads with `text` in it.
fn read_with(text: Written) -> Vec<&'static str> {
    let text = text.nbt();
    places()
        .into_iter()
        .filter(|(_, reads)| reads(&text).is_ok())
        .map(|(place, _)| place)
        .collect()
}

fn every_place() -> Vec<&'static str> {
    places().into_iter().map(|(place, _)| place).collect()
}

#[rstest]
fn azalea_drops_a_packet_for_a_text_it_cant_read(
    #[values(Written::Sprite, Written::Head)] text: Written,
) {
    assert_eq!(read_with(Written::Plain), every_place(), "the packets");

    assert_eq!(read_with(text), [""; 0], "azalea reads it now");
}

/// The colour is an ARGB number in a signed int, so a shadow whose alpha is
/// 128 or more is negative. azalea read it as an unsigned one until
/// `b6c40c3734` and dropped each of these packets for it, 896 of 1,863 teams
/// in three minutes on a server with a sidebar (Plan.md P18.3, P18.21).
#[test]
fn azalea_reads_a_packet_whatever_its_shadows_colour() {
    assert_eq!(read_with(Written::DarkShadow), every_place());
}

/// The team holds the sidebar's line in its prefix.
#[test]
fn a_teams_prefix_with_a_dark_shadow_arrives_whole() {
    let sent = sent_with(&game_packet(team()), &Written::DarkShadow.nbt());

    let ClientboundGamePacket::SetPlayerTeam(team) = read_as_azalea(&sent).unwrap() else {
        panic!("not a team");
    };
    let c_set_player_team::Method::Change(parameters) = team.method else {
        panic!("not a change: {:?}", team.method);
    };

    assert_eq!(team.name, "line1");
    assert_eq!(render(&parameters.player_prefix).text, "x");
    let shadow = parameters.player_prefix.get_base().style.shadow_color;
    assert_eq!(shadow, Some(ArgbColor::new(255, 0, 0, 0)));
}

/// An icon's kind, `atlas` for a sprite, is a key azalea can't do without.
/// A Paper 26.4.1 server writes a sprite as `{"sprite":…}` alone, as the
/// harness recorded it (`spikes/s5-hud/src/repair.rs`).
#[rstest]
#[case::a_sprite(
    r#"{"object":"atlas","sprite":"block/stone"}"#,
    r#"{"sprite":"block/stone"}"#
)]
#[case::a_players_head(
    r#"{"object":"player","player":{"name":"AfkBot2"}}"#,
    r#"{"player":{"name":"AfkBot2"}}"#
)]
fn azalea_asks_for_an_icons_kind(#[case] with_its_kind: &str, #[case] as_sent: &str) {
    let read = |json: &str| serde_json::from_str::<FormattedText>(json).is_ok();

    assert!(read(with_its_kind));
    assert!(!read(as_sent), "azalea reads it now");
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
/// Vanilla's own kicks are a bare key; only a server that dresses its texts
/// sends one with an icon beside it. One with a dark shadow keeps its key.
#[rstest]
#[case::a_duplicate_login(
    "multiplayer.disconnect.duplicate_login",
    DisconnectClass::Conflict { kind: ConflictKind::DuplicateLogin }
)]
#[case::a_ban(
    "multiplayer.disconnect.banned",
    DisconnectClass::Permanent { kind: PermanentKind::Banned }
)]
fn azalea_reports_a_kick_with_an_icon_as_a_closed_connection(
    #[case] key: &str,
    #[case] class: DisconnectClass,
) {
    let read = [
        kick_with(key, Dress::Plain, ""),
        kick_with(key, Dress::DarkShadow, r#","shadow_color":-16777216"#),
    ];
    let dropped = kick_with(
        key,
        Dress::Icon,
        r#","extra":[{"sprite":"minecraft:block/stone"}]"#,
    );

    for ends in read {
        assert_eq!(ends.map(|reason| reason.classify()), [class; 2]);
    }
    assert_eq!(dropped, [const { DisconnectReason::ConnectionClosed }; 2]);
    assert_eq!(
        dropped.map(|reason| reason.classify()),
        [DisconnectClass::Transient; 2]
    );
}

/// How a kick with the reason `key` ends the session, in the world and at
/// the login: the reason is dressed as `dress` says, which `json` says for
/// the login's text.
fn kick_with(key: &str, dress: Dress, json: &str) -> [DisconnectReason; 2] {
    [
        ends_as(kicked(&translation(key, dress))),
        ends_as(refused(&format!(r#"{{"translate":"{key}"{json}}}"#))),
    ]
}
