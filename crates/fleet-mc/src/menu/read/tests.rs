//! An item's data in one form at every level, inside a world and outside
//! one, and its enchantments by identifier (Plan.md P17.16).

use std::collections::HashMap;
use std::io::Cursor;

use azalea::Identifier;
use azalea::buf::{AzBuf as _, Ctx};
use azalea::codec::Codec as _;
use azalea::protocol::packets::game::c_merchant_offers::{
    DataComponentExactPredicate, ItemCost, MerchantOffer,
};
use azalea::protocol::simdnbt::Mutf8String;
use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
use azalea::registry::Holder;
use azalea::registry::builtin::ItemKind;
use azalea::registry::data::{self, Enchantment, TrimMaterialKind, TrimPatternKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::components;
use azalea::registry::item::template::ItemStackTemplate;
use azalea::registry::item::{ItemStack, ItemStackData};
use fleet_core::script::menu::{ItemData, ServerText};
use rstest::rstest;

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

/// The data of `stack` as fleet-mc reads it as a merchant's offer, which
/// azalea reads outside the world.
fn data_in_an_offer(stack: &ItemStack) -> ItemData {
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
    super::offer(&offer).unwrap().result().data().clone()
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

/// Items that name a value of a server's data registry: the same data,
/// read twice, in a slot and in a merchant's offer, which azalea reads
/// outside the world, and never a panic.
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
fn an_item_naming_a_data_registry_is_the_same_data_inside_a_world_and_outside(
    #[case] item: ItemStack,
) {
    assert_eq!(data(&item), data(&item), "read twice");
    assert_eq!(
        data_in_an_offer(&item),
        data(&item),
        "in an offer and in a slot"
    );
}

/// A data pack's enchantment is named by its own identifier, in a world or
/// not (P17.16 replaces `minecraft:unknown`).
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
