//! What the fuzz targets run of azalea and of this crate (ADR-0030,
//! ADR-0064): a packet read as azalea's connection reads it, with what a
//! session then reads of its texts, items and identifiers, and azalea's
//! identifier alone.
//!
//! No other crate can name azalea, so fleet-fuzz reaches it through here, and
//! only fleet-fuzz turns on the `fuzzing` feature this module is behind: no
//! production build has it.
//!
//! Since the pinned commit an identifier is a pointer azalea counts and frees
//! itself, in unsafe code, and it's made of a server's text. So what was read
//! is copied, and the original dropped before anything looks at the copy: one
//! that shares its text wrongly is then read after the text was freed, which
//! the targets' `AddressSanitizer` sees.

use core::cmp::Ordering;
use core::fmt::Debug;
use std::hash::{BuildHasher as _, RandomState};
use std::io::Cursor;
use std::sync::Arc;

use azalea::buf::{AzBuf, Ctx};
use azalea::chat::style::{ChatFormatting, Style};
use azalea::client_chat::ChatPacket;
use azalea::core::objectives::ObjectiveCriteria;
use azalea::protocol::common::number_formatting::NumberFormat;
use azalea::protocol::packets::ProtocolPacket;
use azalea::protocol::packets::config::{
    ClientboundConfigPacket, ClientboundRegistryData, ClientboundUpdateTags,
};
use azalea::protocol::packets::game::c_merchant_offers::{
    DataComponentExactPredicate, ItemCost, MerchantOffer,
};
use azalea::protocol::packets::game::c_set_display_objective::DisplaySlot;
use azalea::protocol::packets::game::c_set_player_team::{
    CollisionRule, Method, NameTagVisibility, Parameters,
};
use azalea::protocol::packets::game::{
    ClientboundContainerSetContent, ClientboundGamePacket, ClientboundMerchantOffers,
    ClientboundOpenScreen, ClientboundResetScore, ClientboundSetDisplayObjective,
    ClientboundSetObjective, ClientboundSetPlayerTeam, ClientboundSetScore, ClientboundSystemChat,
    c_set_objective,
};
use azalea::protocol::packets::login::{ClientboundLoginDisconnect, ClientboundLoginPacket};
use azalea::protocol::read::deserialize_packet;
use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
use azalea::protocol::write::serialize_packet;
use azalea::registry::builtin::{ItemKind, MenuKind};
use azalea::registry::holder::Registries;
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::template::ItemStackTemplate;
use azalea::registry::item::{ItemStack, ItemStackData, components};
use azalea::{Event, FormattedText, Identifier};
use fleet_core::hud::{Label, SidebarLine, ValueKind};
use fleet_core::script::amount::DecimalMark;

use crate::command_tree::MessageCommands;
use crate::events::{map_event, render_within};
use crate::hud;
use crate::menu::{TITLE_CHARS, read_items, read_offers};

/// The stack a session reads its packets on, in bytes: room for the deepest
/// text azalea accepts.
pub const PACKET_STACK: usize = crate::host::HOST_STACK;

/// The states of a connection a server sends packets in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Before the server let the bot in.
    Login,
    /// While the server sends its registries and tags.
    Configuration,
    /// In a world.
    Game,
}

/// Reads one packet, `bytes`, its ID first, as azalea's connection reads it
/// in `phase`, and of it what a session reads. Returns whether azalea could
/// read it.
pub fn read_packet(phase: Phase, bytes: &[u8]) -> bool {
    match phase {
        Phase::Login => read(bytes, |packet: &ClientboundLoginPacket| {
            if let ClientboundLoginPacket::LoginDisconnect(kick) = packet {
                kicked(&kick.reason);
            }
        }),
        Phase::Configuration => read(bytes, configured),
        Phase::Game => read(bytes, played),
    }
}

/// Reads the packet of `bytes` and hands `look` a copy of it, once the packet
/// itself is gone.
fn read<P>(bytes: &[u8], look: impl FnOnce(&P)) -> bool
where
    P: ProtocolPacket + Clone + Debug,
{
    let ctx = Ctx::new(&*VANILLA_REGISTRIES);
    let Ok(packet) = deserialize_packet::<P>(ctx, &mut Cursor::new(bytes)) else {
        return false;
    };
    let copy = packet.clone();
    drop(packet);
    look(&copy);
    true
}

/// What a session makes of a kick's reason, in any state.
fn kicked(reason: &FormattedText) {
    let _ = map_event(&Event::Disconnect(Some(reason.clone())));
}

/// What a session makes of a packet of the configuration: a kick's reason,
/// and the registries and tags azalea keeps for the world.
fn configured(packet: &ClientboundConfigPacket) {
    match packet {
        ClientboundConfigPacket::Disconnect(kick) => kicked(&kick.reason),
        ClientboundConfigPacket::RegistryData(data) => {
            let mut registries = Registries::default();
            registries.contents.append(
                data.registry_id.clone(),
                data.entries
                    .iter()
                    .cloned()
                    .map(|(id, entry)| (id, entry.map(Into::into)))
                    .collect(),
            );
            let _ = registries.contents.keys(data.registry_id.clone());
        }
        ClientboundConfigPacket::UpdateTags(update) => {
            Registries::default().tags.extend(&update.tags);
        }
        _ => {}
    }
}

/// What a session makes of a packet of the game: chat, a kick, a screen and
/// the items in it, the server's commands and its sidebar.
fn played(packet: &ClientboundGamePacket) {
    let said = match packet {
        ClientboundGamePacket::SystemChat(chat) => ChatPacket::System(Arc::new(chat.clone())),
        ClientboundGamePacket::PlayerChat(chat) => ChatPacket::Player(Arc::new(chat.clone())),
        ClientboundGamePacket::DisguisedChat(chat) => ChatPacket::Disguised(Arc::new(chat.clone())),
        ClientboundGamePacket::Disconnect(kick) => return kicked(&kick.reason),
        ClientboundGamePacket::OpenScreen(open) => {
            let _ = render_within(&open.title, TITLE_CHARS);
            return;
        }
        ClientboundGamePacket::ContainerSetContent(content) => {
            return read_items(content.items.iter().chain([&content.carried_item]));
        }
        ClientboundGamePacket::ContainerSetSlot(slot) => return read_items([&slot.item_stack]),
        ClientboundGamePacket::SetCursorItem(cursor) => return read_items([&cursor.contents]),
        ClientboundGamePacket::SetPlayerInventory(slot) => return read_items([&slot.contents]),
        ClientboundGamePacket::MerchantOffers(merchant) => return read_offers(&merchant.offers),
        ClientboundGamePacket::Commands(tree) => {
            let _ = MessageCommands::of(tree).contains("home");
            return;
        }
        _ => return scoreboard(packet),
    };
    let _ = map_event(&Event::Chat(said));
}

/// What a session makes of a scoreboard's packet: the sidebar's lines, and a
/// value of each kind behind a label of ours and behind every line's first
/// word.
fn scoreboard(packet: &ClientboundGamePacket) {
    const KINDS: [ValueKind; 5] = [
        ValueKind::Amount { mark: None },
        ValueKind::Amount {
            mark: Some(DecimalMark::Comma),
        },
        ValueKind::Amount {
            mark: Some(DecimalMark::Point),
        },
        ValueKind::Count,
        ValueKind::Text,
    ];
    let Some(sidebar) = hud::behind(packet) else {
        return;
    };
    let _ = format!("{sidebar:?}");
    let lines = sidebar.lines().unwrap_or_default();
    let first_words = lines.iter().filter_map(|line| match line {
        SidebarLine::Shown { text, .. } => text.as_str().split_whitespace().next(),
        SidebarLine::Coordinates | SidebarLine::NotKnown => None,
    });
    for label in first_words.chain(["Money"]) {
        let Ok(label) = Label::try_new(label) else {
            continue;
        };
        for kind in KINDS {
            let _ = sidebar.read(&label, kind);
        }
    }
}

/// What azalea's identifier says of the text it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The part before the colon, `minecraft` without one.
    pub namespace: String,
    /// The part after it.
    pub path: String,
    /// The whole, as it's written out.
    pub whole: String,
    /// Whether every copy equalled what it was made from.
    pub copies_equal: bool,
}

impl Named {
    /// What a copy of a copy of `first` says, the two before it gone.
    fn after_copies(first: Identifier) -> Self {
        let second = first.clone();
        let mut copies_equal = first == second;
        drop(first);
        let third = second.clone();
        copies_equal &= second == third;
        drop(second);
        Self {
            namespace: third.namespace().to_owned(),
            path: third.path().to_owned(),
            whole: third.to_string(),
            copies_equal,
        }
    }
}

/// `text` as an identifier, as a packet's fields are read, or `None` when
/// azalea refuses it.
#[must_use]
pub fn identifier(text: &str) -> Option<Named> {
    text.parse().ok().map(Named::after_copies)
}

/// `text` as an identifier where azalea takes any, as in the name of a tag a
/// registry's entry holds.
#[must_use]
pub fn any_identifier(text: &str) -> Named {
    Named::after_copies(Identifier::new(text))
}

/// How two of azalea's identifiers compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compared {
    /// Whether they're equal.
    pub equal: bool,
    /// Their order.
    pub order: Ordering,
    /// Whether they hash the same, as equal ones must.
    pub same_hash: bool,
}

/// Compares the identifiers azalea makes of `one` and `other`.
#[must_use]
pub fn compare(one: &str, other: &str) -> Compared {
    let (one, other) = (Identifier::new(one), Identifier::new(other));
    let hashes = RandomState::new();
    Compared {
        equal: one == other,
        order: one.cmp(&other),
        same_hash: hashes.hash_one(&one) == hashes.hash_one(&other),
    }
}

/// Packets to start from, each as a server sends it: texts, items and names
/// with identifiers in them, in each state. The bytes start with the packet's
/// ID.
#[must_use]
pub fn seeds() -> Vec<(Phase, Vec<u8>)> {
    let item = ItemStack::from(sword());
    let game = [
        ClientboundGamePacket::SystemChat(ClientboundSystemChat {
            content: text(),
            overlay: false,
        }),
        ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
            name: "line1".to_owned(),
            method: Method::Change(Parameters {
                display_name: "line1".into(),
                player_prefix: text(),
                player_suffix: text(),
                nametag_visibility: NameTagVisibility::Always,
                collision_rule: CollisionRule::Always,
                color: None,
                options: 0,
            }),
        }),
        ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: 1,
            menu_type: MenuKind::Generic9x3,
            title: text(),
        }),
        ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 1,
            state_id: 1,
            items: vec![item.clone(), ItemStack::Empty, held(item.clone())],
            carried_item: ItemStack::Empty,
        }),
        ClientboundGamePacket::MerchantOffers(ClientboundMerchantOffers {
            container_id: 1,
            offers: vec![MerchantOffer {
                base_cost_a: ItemCost {
                    item: ItemKind::Emerald,
                    count: 1,
                    components: DataComponentExactPredicate {
                        expected: Vec::new(),
                    },
                },
                result: item,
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
            show_progress: true,
            can_restock: true,
        }),
    ];
    let configuration = [
        ClientboundConfigPacket::RegistryData(ClientboundRegistryData {
            registry_id: Identifier::new("minecraft:enchantment"),
            entries: vec![
                (Identifier::new("minecraft:sharpness"), None),
                (Identifier::new("example:harvest"), Some(enchantment())),
            ],
        }),
        // The items 1, 2 and 3 under two names.
        ClientboundConfigPacket::UpdateTags(ClientboundUpdateTags {
            tags: made(b"\x01\x0eminecraft:item\x02\x10minecraft:swords\x02\x01\x02\x0eminecraft:hoes\x01\x03"),
        }),
    ];
    let login =
        ClientboundLoginPacket::LoginDisconnect(ClientboundLoginDisconnect { reason: text() });

    let scoreboard = of_a_scoreboard();
    let game = (game.iter().chain(&scoreboard)).filter_map(|packet| sent(Phase::Game, packet));
    let configuration =
        (configuration.iter()).filter_map(|packet| sent(Phase::Configuration, packet));
    game.chain(configuration)
        .chain(sent(Phase::Login, &login))
        .collect()
}

/// `packet`'s bytes as a server sends them in `phase`.
fn sent<P: ProtocolPacket + Debug>(phase: Phase, packet: &P) -> Option<(Phase, Vec<u8>)> {
    let bytes = serialize_packet(Ctx::new(&*VANILLA_REGISTRIES), packet).ok()?;
    Some((phase, bytes.into()))
}

/// A text a server might send: a translation with a sibling, a dark shadow
/// and an item to hover over.
fn text() -> FormattedText {
    let hovered = compound([
        ("action", NbtTag::from("show_item")),
        ("id", NbtTag::from("minecraft:diamond_sword")),
        (
            "components",
            NbtTag::Compound(compound([
                ("minecraft:custom_name", NbtTag::from("Excalibur")),
                ("minecraft:item_model", NbtTag::from("example:sword")),
            ])),
        ),
    ]);
    let whole = NbtTag::Compound(compound([
        (
            "translate",
            NbtTag::from("multiplayer.disconnect.duplicate_login"),
        ),
        ("shadow_color", NbtTag::Int(-16_777_216)),
        ("font", NbtTag::from("example:small")),
        ("hover_event", NbtTag::Compound(hovered)),
        (
            "extra",
            NbtTag::List(NbtList::Compound(vec![compound([
                ("text", NbtTag::from("AfkBot1")),
                ("color", NbtTag::from("#ff5555")),
            ])])),
        ),
    ]));
    let mut bytes = Vec::new();
    whole.write(&mut bytes);
    made(&bytes)
}

/// A sidebar's line: a fallback template with its arguments, a code and a
/// style no player reads as written.
fn line() -> FormattedText {
    let hidden = compound([
        ("text", NbtTag::from("12")),
        ("obfuscated", NbtTag::Byte(1)),
        ("strikethrough", NbtTag::Byte(0)),
    ]);
    let arguments = vec![
        compound([("text", NbtTag::from("§6Money §k1§r"))]),
        compound([("text", NbtTag::from("270,30M"))]),
        hidden,
    ];
    let whole = NbtTag::Compound(compound([
        ("translate", NbtTag::from("example.line")),
        ("fallback", NbtTag::from("\u{E123} %1$s %2$s%%: %s")),
        ("font", NbtTag::from("minecraft:uniform")),
        ("with", NbtTag::List(NbtList::Compound(arguments))),
    ]));
    let mut bytes = Vec::new();
    whole.write(&mut bytes);
    made(&bytes)
}

/// The packets that build a sidebar.
fn of_a_scoreboard() -> [ClientboundGamePacket; 6] {
    let objective_name = "hud".to_owned();
    let owner = "§1".to_owned();
    let look = || Parameters {
        display_name: "line1".into(),
        player_prefix: line(),
        player_suffix: text(),
        nametag_visibility: NameTagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color: Some(ChatFormatting::Red),
        options: 0,
    };
    [
        ClientboundGamePacket::SetObjective(ClientboundSetObjective {
            objective_name: objective_name.clone(),
            method: c_set_objective::Method::Add {
                display_name: text(),
                render_type: ObjectiveCriteria::Integer,
                number_format: Some(NumberFormat::Fixed { value: line() }),
            },
        }),
        ClientboundGamePacket::SetScore(ClientboundSetScore {
            owner: owner.clone(),
            objective_name: objective_name.clone(),
            score: 5,
            display: Some(line()),
            number_format: Some(NumberFormat::Styled {
                style: Style::new(),
            }),
        }),
        ClientboundGamePacket::ResetScore(ClientboundResetScore {
            owner: owner.clone(),
            objective_name: Some(objective_name.clone()),
        }),
        ClientboundGamePacket::SetDisplayObjective(ClientboundSetDisplayObjective {
            slot: DisplaySlot::TeamRed,
            objective_name,
        }),
        ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
            name: "line1".to_owned(),
            method: Method::Add((look(), vec![owner.clone()])),
        }),
        ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
            name: "line1".to_owned(),
            method: Method::Join(vec![owner]),
        }),
    ]
}

/// The value azalea reads from a server's `bytes`, or an empty one.
fn made<T: AzBuf + Default>(bytes: &[u8]) -> T {
    let ctx = Ctx::new(&*VANILLA_REGISTRIES);
    T::azalea_read(ctx, &mut Cursor::new(bytes)).unwrap_or_default()
}

/// An enchantment of a data pack: its own tags and identifiers.
fn enchantment() -> NbtTag {
    NbtTag::Compound(compound([
        ("description", NbtTag::from("Harvest")),
        (
            "exclusive_set",
            NbtTag::from("#minecraft:exclusive_set/damage"),
        ),
        (
            "supported_items",
            NbtTag::from("#minecraft:enchantable/sword"),
        ),
        ("max_level", NbtTag::Int(5)),
    ]))
}

/// An item with a name, lore and a model of its own.
fn sword() -> ItemStackData {
    let template = ItemStackTemplate::from(ItemKind::DiamondSword)
        .with_component(components::CustomName { name: text() })
        .with_component(components::Lore {
            lines: vec![text(), FormattedText::from("Price: $1.5M")],
        });
    ItemStackData {
        kind: template.kind,
        count: template.count,
        component_patch: template.component_patch,
    }
}

/// `item` in a shulker box.
fn held(item: ItemStack) -> ItemStack {
    let ItemStack::Present(item) = item else {
        return ItemStack::Empty;
    };
    let inner = ItemStackTemplate {
        kind: item.kind,
        count: item.count,
        component_patch: item.component_patch,
    };
    let template =
        ItemStackTemplate::from(ItemKind::ShulkerBox).with_component(components::Container {
            items: vec![Some(inner)],
        });
    ItemStack::from(ItemStackData {
        kind: template.kind,
        count: template.count,
        component_patch: template.component_patch,
    })
}

/// A compound of `entries`.
fn compound<const N: usize>(entries: [(&str, NbtTag); N]) -> NbtCompound {
    let mut compound = NbtCompound::new();
    for (name, tag) in entries {
        compound.insert(name, tag);
    }
    compound
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_is_a_packet_azalea_reads() {
        let seeds = seeds();

        assert_eq!(seeds.len(), 14, "each was written");
        for (phase, bytes) in &seeds {
            assert!(read_packet(*phase, bytes), "{phase:?}: {bytes:?}");
        }
        assert_ne!(text(), FormattedText::default(), "its text was read");
        let holds = |name: &[u8]| {
            (seeds.iter()).any(|(_, bytes)| bytes.windows(name.len()).any(|part| part == name))
        };
        assert!(holds(b"minecraft:hoes"), "its tags were read");
        assert_ne!(line(), FormattedText::default(), "its line was read");
    }

    #[test]
    fn a_packet_azalea_refuses_is_said_to_be() {
        assert!(!read_packet(Phase::Game, &[0xff, 0xff, 0x03]));
        assert!(!read_packet(Phase::Login, &[]));
    }

    #[test]
    fn an_identifier_says_what_it_was_made_from() {
        let named = identifier("example:a/b");

        assert_eq!(
            named,
            Some(Named {
                namespace: "example".to_owned(),
                path: "a/b".to_owned(),
                whole: "example:a/b".to_owned(),
                copies_equal: true,
            })
        );
        assert_eq!(
            identifier("stone").map(|named| named.whole),
            Some("minecraft:stone".to_owned())
        );
        assert_eq!(identifier("Not One"), None);
        assert_eq!(any_identifier("Not One").whole, "minecraft:Not One");
    }

    #[test]
    fn an_identifier_equals_the_same_one_written_whole() {
        let compared = compare("stone", "minecraft:stone");

        assert_eq!(
            compared,
            Compared {
                equal: true,
                order: Ordering::Equal,
                same_hash: true,
            }
        );
        assert!(!compare("stone", "example:stone").equal);
    }
}
