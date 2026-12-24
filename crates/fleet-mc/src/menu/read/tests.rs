//! An item's data in one form at every level, in a slot and in a
//! merchant's offer, and its enchantments by identifier (Plan.md P17.16).

use std::collections::HashMap;
use std::io::Cursor;

use azalea::Identifier;
use azalea::buf::{AzBuf as _, AzBufVar as _, Ctx};
use azalea::codec::Codec as _;
use azalea::protocol::packets::ProtocolPacket as _;
use azalea::protocol::packets::game::c_merchant_offers::{
    DataComponentExactPredicate, ItemCost, MerchantOffer,
};
use azalea::protocol::packets::game::{
    ClientboundContainerSetSlot, ClientboundGamePacket, ClientboundMerchantOffers,
};
use azalea::protocol::read::{ReadPacketError, deserialize_packet};
use azalea::protocol::simdnbt::Mutf8String;
use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
use azalea::registry::Holder;
use azalea::registry::builtin::{DataComponentKind, ItemKind};
use azalea::registry::data::{self, Enchantment, TrimMaterialKind, TrimPatternKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::components;
use azalea::registry::item::template::ItemStackTemplate;
use azalea::registry::item::{ItemStack, ItemStackData};
use fleet_core::script::menu::{Enchantments, Item, ItemData, ServerText};
use rstest::rstest;

use super::MOST_LISTED;
use crate::menu::canon::ITEM_BYTES;

/// A world's registries on a vanilla server.
fn vanilla() -> Ctx<'static> {
    Ctx::new(&*VANILLA_REGISTRIES)
}

/// `stack` as a vanilla server sends it.
fn wire(stack: &ItemStack) -> Vec<u8> {
    let mut bytes = Vec::new();
    stack.azalea_write(vanilla(), &mut bytes).unwrap();
    bytes
}

/// `bytes` read as azalea reads a slot in a world.
fn decoded(bytes: &[u8]) -> ItemStack {
    ItemStack::azalea_read(vanilla(), &mut Cursor::new(bytes)).unwrap()
}

/// The data of `stack` as fleet-mc reads it in a slot.
fn data(stack: &ItemStack) -> ItemData {
    super::item(stack).unwrap().data().clone()
}

/// The data of the result of `offer` as fleet-mc reads a merchant's offer.
fn data_in_an_offer(offer: &MerchantOffer) -> ItemData {
    super::offer(offer).unwrap().result().data().clone()
}

/// `packet` as a vanilla server sends it in a world: its ID, then its body
/// written with the world's registries.
fn sent(packet: &ClientboundGamePacket) -> Vec<u8> {
    let mut bytes = Vec::new();
    packet.id().azalea_write_var(vanilla(), &mut bytes).unwrap();
    packet.write(vanilla(), &mut bytes).unwrap();
    bytes
}

/// `stack` sent in a slot packet, as azalea's connection reads it back.
fn read_in_a_slot(stack: &ItemStack) -> ItemStack {
    let packet = ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: 1,
        state_id: 1,
        slot: 0,
        item_stack: stack.clone(),
    });
    let read = read_packet(&sent(&packet)).unwrap();
    let ClientboundGamePacket::ContainerSetSlot(slot) = read else {
        panic!("{read:?}");
    };
    slot.item_stack
}

/// `stack` sent as the result of a merchant's one offer, as azalea's
/// connection reads the offer back.
fn read_in_an_offer(stack: &ItemStack) -> MerchantOffer {
    let offer = MerchantOffer {
        base_cost_a: ItemCost {
            item: ItemKind::Emerald,
            count: 1,
            components: DataComponentExactPredicate {
                expected: Vec::new(),
            },
        },
        result: stack.clone(),
        cost_b: None,
        out_of_stock: false,
        uses: 0,
        max_uses: 16,
        xp: 2,
        special_price_diff: 0,
        price_multiplier: 0.05,
        demand: 0,
    };
    let packet = ClientboundGamePacket::MerchantOffers(ClientboundMerchantOffers {
        container_id: 1,
        offers: vec![offer],
        villager_level: 1,
        villager_xp: 0,
        show_progress: false,
        can_restock: false,
    });
    let read = read_packet(&sent(&packet)).unwrap();
    let ClientboundGamePacket::MerchantOffers(offers) = read else {
        panic!("{read:?}");
    };
    let [offer] = <[MerchantOffer; 1]>::try_from(offers.offers).unwrap();
    offer
}

fn levels(enchantments: &[(Enchantment, i32)]) -> HashMap<Enchantment, i32> {
    enchantments.iter().cloned().collect()
}

/// A book with five stored enchantments: a map with no order of its own.
fn book() -> ItemStackTemplate {
    ItemStackTemplate::from(ItemKind::EnchantedBook).with_component(
        components::StoredEnchantments {
            enchantments: levels(&[
                (Enchantment::Sharpness, 5),
                (Enchantment::Unbreaking, 3),
                (Enchantment::Mending, 1),
                (Enchantment::Looting, 3),
                (Enchantment::FireAspect, 2),
            ]),
        },
    )
}

/// Stairs with four block state properties, another map.
fn stairs() -> ItemStackTemplate {
    ItemStackTemplate::from(ItemKind::OakStairs).with_component(components::BlockState {
        properties: [
            ("facing", "east"),
            ("half", "top"),
            ("shape", "outer_left"),
            ("waterlogged", "true"),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect(),
    })
}

fn stack(template: ItemStackTemplate) -> ItemStack {
    ItemStack::from(ItemStackData {
        kind: template.kind,
        count: template.count,
        component_patch: template.component_patch,
    })
}

fn shulker_box(items: Vec<ItemStackTemplate>) -> ItemStackTemplate {
    ItemStackTemplate::from(ItemKind::ShulkerBox).with_component(components::Container {
        items: items.into_iter().map(Some).collect(),
    })
}

fn bundle(items: Vec<ItemStackTemplate>) -> ItemStackTemplate {
    ItemStackTemplate::from(ItemKind::Bundle).with_component(components::BundleContents { items })
}

/// The same bytes, read again and again as a slot is: each read is a new
/// map with an order of its own, at every level.
#[rstest]
#[case::a_book(book())]
#[case::stairs(stairs())]
#[case::a_book_in_a_shulker_box(shulker_box(vec![book(), stairs()]))]
#[case::a_book_in_a_bundle(bundle(vec![book()]))]
#[case::a_book_in_a_bundle_in_a_shulker_box(shulker_box(vec![bundle(vec![book(), stairs()])]))]
fn the_same_bytes_read_again_are_the_same_data_at_every_level(#[case] item: ItemStackTemplate) {
    let bytes = wire(&stack(item));
    let first = data(&decoded(&bytes));

    for _ in 0..16 {
        assert_eq!(data(&decoded(&bytes)), first);
    }
    assert!(!first.is_empty());
}

/// A server's custom data is a compound whose keys have no order: the same
/// keys and values in another order are the same item.
#[test]
fn a_compounds_keys_in_another_order_are_the_same_data() {
    let custom = |json: serde_json::Value| {
        ItemStack::new(ItemKind::Paper, 1)
            .with_component(components::CustomData::codec_read(&json).unwrap())
    };
    let one = custom(serde_json::json!({"listing": 1042, "seller": "AfkBot2", "price": 5.5}));
    let other = custom(serde_json::json!({"price": 5.5, "seller": "AfkBot2", "listing": 1042}));
    let different = custom(serde_json::json!({"price": 5.5, "seller": "AfkBot2", "listing": 1043}));

    assert_eq!(data(&one), data(&other));
    assert_ne!(data(&one), data(&different));
}

/// Items that name a value of a server's data registry, sent as a vanilla
/// server sends them in a slot and as a merchant's offer, and read back as
/// azalea's connection reads every game packet once the bot has a world:
/// with the world's registries (azalea-client's `read_packets`). The data
/// fleet-mc makes of them needs no registry, so it's the same in the slot
/// and in the offer, the same read twice, the same as what was sent, and
/// never a panic.
#[rstest]
#[case::a_goat_horn(ItemStack::new(ItemKind::GoatHorn, 1).with_component(
    components::Instrument { value: Holder::Reference(data::Instrument::SingGoatHorn) },
))]
#[case::a_trimmed_helmet(ItemStack::new(ItemKind::IronHelmet, 1).with_component(
    components::Trim {
        material: Holder::Reference(TrimMaterialKind::Amethyst),
        pattern: Holder::Reference(TrimPatternKind::Coast),
    },
))]
#[case::a_painting(ItemStack::new(ItemKind::Painting, 1).with_component(
    components::PaintingVariant { variant: Holder::Reference(data::PaintingVariant::Aztec) },
))]
#[case::an_enchanted_book(stack(book()))]
fn an_item_naming_a_data_registry_is_the_same_data_in_a_slot_and_in_an_offer(
    #[case] item: ItemStack,
) {
    let in_a_slot = read_in_a_slot(&item);
    let in_an_offer = read_in_an_offer(&item);

    assert_eq!(data(&in_a_slot), data(&in_a_slot), "read twice");
    assert_eq!(
        data_in_an_offer(&in_an_offer),
        data(&in_a_slot),
        "in an offer and in a slot"
    );
    assert_eq!(data(&in_a_slot), data(&item), "as it was sent");
}

/// A data pack's enchantment is named by its own identifier (P17.16
/// replaces `minecraft:unknown`).
#[test]
fn a_data_packs_enchantment_reads_as_itself() {
    let lifesteal = Enchantment::from(Identifier::new("example:lifesteal"));
    let sword =
        ItemStack::new(ItemKind::DiamondSword, 1).with_component(components::Enchantments {
            levels: levels(&[(lifesteal, 3), (Enchantment::Sharpness, 5)]),
        });

    let read = super::item(&sword).unwrap();
    let mut named: Vec<_> = read
        .enchantments()
        .iter()
        .map(|(id, level)| (id.as_str().to_owned(), level))
        .collect();
    named.sort();

    assert_eq!(
        named,
        [
            ("example:lifesteal".to_owned(), 3),
            ("minecraft:sharpness".to_owned(), 5)
        ]
    );
}

/// So many enchantments of a server's own, which sort before vanilla's.
fn a_servers_own(count: usize) -> impl Iterator<Item = (Enchantment, i32)> {
    (0..count).map(|number| {
        let id = Identifier::new(format!("example:e{number:06}"));
        (Enchantment::from(id), 7)
    })
}

/// A sword with the enchantments, and a book that stores them.
fn sword_and_book(listed: &[(Enchantment, i32)]) -> [ItemStack; 2] {
    [
        ItemStack::new(ItemKind::DiamondSword, 1).with_component(components::Enchantments {
            levels: levels(listed),
        }),
        ItemStack::new(ItemKind::EnchantedBook, 1).with_component(components::StoredEnchantments {
            enchantments: levels(listed),
        }),
    ]
}

/// The enchantments a script and a page read of `stack`, on it or stored:
/// both read the same.
fn read_enchantments(stack: &ItemStack) -> Vec<(String, u8)> {
    let of = |item: &Item| {
        (item.enchantments().iter())
            .chain(item.stored_enchantments().iter())
            .map(|(id, level)| (id.as_str().to_owned(), level))
            .collect::<Vec<_>>()
    };
    let script = of(&super::item(stack).unwrap());
    assert_eq!(of(super::live_item(stack).unwrap().item()), script);
    script
}

/// A server's own enchantment is read by its name up to the longest an
/// identifier has, and past that it's one without a name, however long.
#[rstest]
#[case::the_longest(fleet_core::script::Identifier::MAX_LEN, true)]
#[case::one_longer(fleet_core::script::Identifier::MAX_LEN + 1, false)]
#[case::the_longest_a_packet_carries(32_767, false)]
fn an_enchantments_name_is_read_up_to_an_identifiers_length(
    #[case] long: usize,
    #[case] is_read: bool,
) {
    let name = format!("example:{:e>1$}", "", long - "example:".len());
    let enchantment = Enchantment::from(Identifier::new(name.clone()));

    let read = sword_and_book(&[(enchantment, 3)]).map(|stack| read_enchantments(&stack));

    let expected = if is_read {
        name
    } else {
        "minecraft:unknown".to_owned()
    };
    assert_eq!(read, [vec![(expected.clone(), 3)], vec![(expected, 3)]]);
}

/// Every one vanilla has, and a few of a server's own among them: the first
/// sixteen by ID, as fleet-core keeps them, whatever the order they came in.
#[rstest]
#[case::as_many_as_are_read_one_by_one(MOST_LISTED - Enchantment::ALL.len(), Enchantment::ALL.len())]
#[case::as_many_as_are_kept(4, 12)]
#[case::one_more_than_are_kept(1, 16)]
#[case::all_of_vanillas_and_more(20, Enchantment::ALL.len())]
fn the_first_enchantments_by_id_are_kept(#[case] own: usize, #[case] of_vanilla: usize) {
    let listed: Vec<_> = (Enchantment::ALL.iter().take(of_vanilla))
        .map(|enchantment| (enchantment.clone(), 1))
        .chain(a_servers_own(own))
        .collect();
    let mut first: Vec<_> = (listed.iter())
        .map(|(enchantment, level)| {
            let level = u8::try_from(*level).unwrap();
            (enchantment.into_ident().to_string(), level)
        })
        .collect();
    first.sort();
    first.truncate(Enchantments::MAX);

    for stack in sword_and_book(&listed) {
        assert_eq!(read_enchantments(&stack), first);
    }
}

/// A server that registers a hundred thousand and lists them all: a look
/// reads vanilla's among them alone, each by its own key, so its cost
/// doesn't grow with the list, and what's kept is the same at every look
/// and in every copy of the item.
#[rstest]
#[case::one_more_than_are_read_one_by_one(MOST_LISTED - 1)]
#[case::a_hundred_thousand(100_000)]
fn far_more_enchantments_than_an_item_has_are_vanillas_alone(#[case] own: usize) {
    let listed: Vec<_> = a_servers_own(own)
        .chain([(Enchantment::Unbreaking, 3), (Enchantment::Sharpness, 5)])
        .collect();

    for stack in sword_and_book(&listed) {
        assert_eq!(
            read_enchantments(&stack),
            [
                ("minecraft:sharpness".to_owned(), 5),
                ("minecraft:unbreaking".to_owned(), 3),
            ]
        );
    }
}

/// An item past its limit (Plan.md P17.20): a mebibyte of custom data, a
/// million numbers. It reads its kind, count, name and lore as ever, and
/// its data is bytes no other read gives, within the limit.
#[test]
fn an_item_past_its_limit_reads_as_ever_but_for_its_data() {
    let numbers = NbtTag::List(NbtList::Byte(vec![1; 1 << 20]));
    let custom =
        NbtCompound::from_values(vec![(Mutf8String::from_string("numbers".into()), numbers)]);
    let stack = ItemStack::new(ItemKind::Diamond, 3)
        .with_component(components::CustomName { name: "Big".into() })
        .with_component(components::Lore {
            lines: vec!["one".into(), "two".into()],
        })
        .with_component(components::CustomData(custom));

    let first = super::item(&stack).unwrap();
    let second = super::item(&stack).unwrap();

    assert_eq!(first.id().as_str(), "minecraft:diamond");
    assert_eq!(first.count().get(), 3);
    assert_eq!(first.name().as_str(), "Big");
    let lore: Vec<&str> = first
        .lore()
        .lines()
        .iter()
        .map(ServerText::as_str)
        .collect();
    assert_eq!(lore, ["one", "two"]);
    assert!(first.data().len() <= ITEM_BYTES, "{:?}", first.data());
    assert_ne!(first.data(), second.data());
}

// --- An enchantment past the server's registry (Plan.md P17.16) ---

/// How many enchantments a vanilla server has, and its last one's name.
fn vanilla_enchantments() -> (u32, String) {
    let map = &VANILLA_REGISTRIES.contents.enchantment.map;
    let last = map.keys().last().unwrap().to_string();
    (u32::try_from(map.len()).unwrap(), last)
}

/// A slot packet's bytes as a connection reads them, its ID first: a
/// diamond sword enchanted at level 3 with the server's enchantment
/// number `enchantment`. Written byte by byte as a server sends it.
fn enchanted_sword_slot(enchantment: u32) -> Vec<u8> {
    let ctx = Ctx::default();
    let packet = ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: 0,
        state_id: 0,
        slot: 0,
        item_stack: ItemStack::Empty,
    });
    let mut bytes = Vec::new();
    packet.id().azalea_write_var(ctx, &mut bytes).unwrap();
    // The window, its state and the slot.
    0_i32.azalea_write_var(ctx, &mut bytes).unwrap();
    1_u32.azalea_write_var(ctx, &mut bytes).unwrap();
    36_u16.azalea_write(ctx, &mut bytes).unwrap();
    // The item: its count and kind, then a patch of one component with data.
    1_i32.azalea_write_var(ctx, &mut bytes).unwrap();
    ItemKind::DiamondSword
        .azalea_write(ctx, &mut bytes)
        .unwrap();
    1_u32.azalea_write_var(ctx, &mut bytes).unwrap();
    0_u32.azalea_write_var(ctx, &mut bytes).unwrap();
    DataComponentKind::Enchantments
        .azalea_write(ctx, &mut bytes)
        .unwrap();
    // One enchantment: its number, then its level.
    1_u32.azalea_write_var(ctx, &mut bytes).unwrap();
    enchantment.azalea_write_var(ctx, &mut bytes).unwrap();
    3_i32.azalea_write_var(ctx, &mut bytes).unwrap();
    bytes
}

/// `bytes` read as azalea's connection reads a packet in a vanilla
/// server's world.
fn read_packet(bytes: &[u8]) -> Result<ClientboundGamePacket, Box<ReadPacketError>> {
    deserialize_packet::<ClientboundGamePacket>(vanilla(), &mut Cursor::new(bytes))
}

/// The server's last enchantment number: the slot reads, and the sword's
/// enchantment is named by its identifier.
#[test]
fn a_slot_naming_an_enchantment_of_the_servers_registry_is_read() {
    let (enchantments, last) = vanilla_enchantments();

    let packet = read_packet(&enchanted_sword_slot(enchantments - 1)).unwrap();

    let ClientboundGamePacket::ContainerSetSlot(slot) = packet else {
        panic!("{packet:?}");
    };
    let sword = super::item(&slot.item_stack).unwrap();
    let named: Vec<_> = (sword.enchantments().iter())
        .map(|(id, level)| (id.as_str().to_owned(), level))
        .collect();
    assert_eq!(named, [(last, 3)]);
}

/// A number past the server's registry: azalea's reader refuses the whole
/// packet, and its connection drops what it can't read, so the slot never
/// reaches `menu::read_packets` and no item names an enchantment fleet-mc
/// can't name.
#[test]
fn a_slot_naming_an_enchantment_past_the_servers_registry_is_never_read() {
    let (enchantments, _) = vanilla_enchantments();

    let read = read_packet(&enchanted_sword_slot(enchantments));

    let error = read.unwrap_err().to_string();
    assert!(error.contains("isn't in our registry"), "{error}");
}
