//! What the bot sees of its inventory, its screen and its sign editor, as
//! fleet-core's types (Plan.md P16.8; ADR-0036, M1, M2, M11, M18;
//! ADR-0050, B1 to B4).
//!
//! An item's text is the server's: its name and each line of its lore are
//! rendered within a budget a little larger than what's kept, then
//! cleaned and cut by fleet-core. Its components reach a script only as
//! IDs and numbers; the whole of them is
//! [`ItemData`](fleet_core::script::menu::ItemData), in the one form
//! [`canon`] gives it. Nothing here needs the world's registries: azalea
//! read the server's numbers through them, and a value they name reaches
//! this module as its identifier, in a slot and in a merchant's offer alike
//! (Plan.md P17.16).
//!
//! A server chooses how large an item is and fills every slot, so each read
//! here pays for its items' data from one [`Budget`]: the bot's inventory,
//! the open screen with its cursor, a merchant's offers. An item past its
//! own limits, or past what's left of its read's, reads as ever but for its
//! data, which is bytes no other read gives (see [`canon`]): a script sees
//! its kind, count, name, lore, durability, potion and enchantments, and a
//! click on it is refused as `slot_changed`. The cursor is read before the
//! slots, so a full screen never takes its share, and a screen that shows
//! no slot (a jukebox's, a lectern's) makes no slot's data at all (Plan.md
//! P17.20).

use core::num::NonZeroU32;
use std::collections::HashMap;

use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::protocol::packets::game::c_merchant_offers::MerchantOffer;
use azalea::registry::builtin::MenuKind;
use azalea::registry::data::Enchantment;
use azalea::registry::item::{ItemComponentsExt as _, ItemStack, ItemStackData, components};
use fleet_core::live::LiveItem;
use fleet_core::mc::MenuView;
use fleet_core::script::Identifier;
use fleet_core::script::menu::{
    BotInventory, Item, ItemData, Lore, Screen, ScreenKind, TradeOffer,
};

use super::Menus;
use super::canon::{self, Budget};
use crate::events::render_within;
use crate::script::{UNKNOWN, floor, identifier, uses_left, uses_when_new};

/// How many characters of an item's name are rendered before it's
/// cleaned: twice what's kept, so formatting the cleaning drops leaves
/// room, and no more.
const NAME_CHARS: usize = 2 * Item::MAX_NAME;
/// The same for a line of lore.
const LINE_CHARS: usize = 2 * Lore::MAX_LINE;
/// The same for a screen's title.
pub(crate) const TITLE_CHARS: usize = 2 * Screen::MAX_TITLE;
/// How many enchantments of an item are read one by one, more than vanilla
/// has: fleet-core then keeps the first by ID.
const MOST_LISTED: usize = 64;

/// The kind of screen azalea's `menu` registry names. The jukebox's, new in
/// 26.4, and the lectern's show no slot and take no click: azalea lays the
/// jukebox's out as 1 slot of its own where the server sends 27 (P17.16),
/// and the lectern's as its book and the bot's 36 where the server sends
/// the book alone (P17.20). `menu` keeps azalea's copy of the bot's slots
/// right while either is open.
pub(super) const fn screen_kind(kind: MenuKind) -> ScreenKind {
    match kind {
        MenuKind::Generic9x1 => ScreenKind::Generic9x1,
        MenuKind::Generic9x2 => ScreenKind::Generic9x2,
        MenuKind::Generic9x3 => ScreenKind::Generic9x3,
        MenuKind::Generic9x4 => ScreenKind::Generic9x4,
        MenuKind::Generic9x5 => ScreenKind::Generic9x5,
        MenuKind::Generic9x6 => ScreenKind::Generic9x6,
        MenuKind::Generic3x3 => ScreenKind::Generic3x3,
        MenuKind::Crafter3x3 => ScreenKind::Crafter3x3,
        MenuKind::Anvil => ScreenKind::Anvil,
        MenuKind::Beacon => ScreenKind::Beacon,
        MenuKind::BlastFurnace => ScreenKind::BlastFurnace,
        MenuKind::BrewingStand => ScreenKind::BrewingStand,
        MenuKind::Crafting => ScreenKind::Crafting,
        MenuKind::Enchantment => ScreenKind::Enchantment,
        MenuKind::Furnace => ScreenKind::Furnace,
        MenuKind::Grindstone => ScreenKind::Grindstone,
        MenuKind::Hopper => ScreenKind::Hopper,
        MenuKind::Lectern => ScreenKind::Lectern,
        MenuKind::Loom => ScreenKind::Loom,
        MenuKind::Merchant => ScreenKind::Merchant,
        MenuKind::ShulkerBox => ScreenKind::ShulkerBox,
        MenuKind::Smithing => ScreenKind::Smithing,
        MenuKind::Smoker => ScreenKind::Smoker,
        MenuKind::CartographyTable => ScreenKind::CartographyTable,
        MenuKind::Stonecutter => ScreenKind::Stonecutter,
        MenuKind::Jukebox => ScreenKind::Jukebox,
    }
}

/// Window 0's crafting result and grid, which a bot's inventory leaves out.
const CRAFTING_SLOTS: usize = 5;

/// What the bot sees of its inventory, its screen and its sign editor
/// right now: part of a hook's snapshot. A bot without azalea's inventory
/// sees an empty one. The inventory and the screen are a read each.
pub(crate) fn view(world: &World, bot: Entity) -> MenuView {
    let (Some(menus), Some(inventory)) = (world.get::<Menus>(bot), world.get::<Inventory>(bot))
    else {
        return MenuView::default();
    };
    let mut budget = Budget::read();
    let slots = inventory.inventory_menu.slots();
    MenuView {
        inventory: BotInventory::new(slots.iter().enumerate().map(|(slot, stack)| {
            (slot >= CRAFTING_SLOTS)
                .then(|| item_within(stack, &mut budget))
                .flatten()
        })),
        screen: screen(menus, inventory),
        sign: menus.desk.open().copied(),
    }
}

/// The open screen as the bot sees it, or `None` when none is open, or
/// when azalea's own picture of it isn't the screen the gate has open. One
/// read: the cursor first, then the slots of a screen that shows them.
pub(super) fn screen(menus: &Menus, inventory: &Inventory) -> Option<Screen> {
    let open = menus.screen.as_ref()?;
    let (slots, state) = if open.kind == ScreenKind::Inventory {
        if inventory.container_menu.is_some() {
            return None;
        }
        (inventory.inventory_menu.slots(), menus.inventory_state)
    } else {
        if inventory.id != open.id.window().get() {
            return None;
        }
        (inventory.container_menu.as_ref()?.slots(), open.state)
    };
    let shown: &[ItemStack] = if open.kind.shows_slots() { &slots } else { &[] };
    let mut budget = Budget::read();
    let cursor = item_within(&inventory.carried, &mut budget);
    Some(
        Screen::new(
            open.id,
            state,
            open.kind,
            &open.title,
            shown.iter().map(|stack| item_within(stack, &mut budget)),
            cursor,
        )
        .with_offers(open.offers.iter().cloned()),
    )
}

/// A merchant's trade as fleet-core keeps it, with its costs as the
/// merchant asks them now; `None` when an item in it can't be read. Its
/// items' data is paid from `budget`, the whole offers packet's.
pub(super) fn offer_within(offer: &MerchantOffer, budget: &mut Budget) -> Option<TradeOffer> {
    let cost = item_within(&ItemStack::from(asked(offer)), budget)?;
    let second = match &offer.cost_b {
        Some(second) => Some(item_within(
            &ItemStack::from(second.clone().into_item_stack()),
            budget,
        )?),
        None => None,
    };
    let result = item_within(&offer.result, budget)?;
    Some(TradeOffer::new(cost, second, result, offer.out_of_stock))
}

/// [`offer_within`] with a read of its own.
#[cfg(test)]
pub(super) fn offer(offer: &MerchantOffer) -> Option<TradeOffer> {
    offer_within(offer, &mut Budget::read())
}

/// The first cost as a vanilla client shows it: the base count raised by
/// demand and moved by a special price, between 1 and a stack.
fn asked(offer: &MerchantOffer) -> ItemStackData {
    let mut cost = offer.base_cost_a.clone().into_item_stack();
    let base = cost.count;
    // Vanilla's `max(0, floor(base * demand * multiplier))`, in double
    // precision.
    let raised =
        floor(f64::from(base.saturating_mul(offer.demand)) * f64::from(offer.price_multiplier))
            .max(0);
    let most = cost.kind.max_stack_size().max(1);
    cost.count = base
        .saturating_add(raised)
        .saturating_add(offer.special_price_diff)
        .clamp(1, most);
    cost
}

/// [`item_within`] with a read of its own.
#[cfg(test)]
pub(super) fn item(stack: &ItemStack) -> Option<Item> {
    item_within(stack, &mut Budget::read())
}

/// The item in a slot as a script reads it; `None` for an empty slot.
/// Its data is paid from `budget`, its read's.
pub(super) fn item_within(stack: &ItemStack, budget: &mut Budget) -> Option<Item> {
    item_with(stack, |stack| {
        canon::data_within(&stack.component_patch, budget).data
    })
}

/// The item in a slot as a page shows it (ADR-0063); `None` for an empty
/// slot. **Without its data:** a page shows nothing of it and compares by
/// nothing of it, so an item whose hidden components a server rewrites is no
/// change, and none of a server's bytes are encoded for a look.
pub(crate) fn live_item(stack: &ItemStack) -> Option<LiveItem> {
    let item = item_with(stack, |_| ItemData::new([]))?;
    Some(LiveItem::new(item, uses_when_new(stack.as_present()?)))
}

/// [`item_within`] whose data `data` gives: made now, or made already.
pub(super) fn item_with(
    stack: &ItemStack,
    data: impl FnOnce(&ItemStackData) -> ItemData,
) -> Option<Item> {
    let stack = stack.as_present()?;
    let count = NonZeroU32::new(u32::try_from(stack.count).ok()?)?;
    // azalea's own name of a kind it knows: always an identifier.
    let id = identifier(&stack.kind.to_string());
    // The name as the client shows it: a custom name, or else the item's
    // name, which plugins' buttons often set instead.
    let name = stack
        .get_component::<components::CustomName>()
        .map(|custom| render_within(&custom.name, NAME_CHARS).text)
        .or_else(|| {
            stack
                .get_component::<components::ItemName>()
                .map(|name| render_within(&name.name, NAME_CHARS).text)
        })
        .unwrap_or_default();
    let lore: Vec<String> = stack
        .get_component::<components::Lore>()
        .map_or_default(|lore| {
            lore.lines
                .iter()
                .take(Lore::MAX_LINES)
                .map(|line| render_within(line, LINE_CHARS).text)
                .collect()
        });
    let potion = stack
        .get_component::<components::PotionContents>()
        .and_then(|contents| contents.potion.map(|potion| potion.to_string()));
    let enchantments = stack
        .get_component::<components::Enchantments>()
        .map_or_default(|enchantments| named(&enchantments.levels));
    let stored = stack
        .get_component::<components::StoredEnchantments>()
        .map_or_default(|stored| named(&stored.enchantments));
    Some(
        Item::new(id, count, data(stack))
            .with_durability(uses_left(stack))
            .named(&name)
            .with_lore(lore)
            .with_potion(potion.as_deref())
            .with_enchantments(stored_refs(&enchantments))
            .with_stored_enchantments(stored_refs(&stored)),
    )
}

/// Reads one packet's `stacks` as a script's look and a page's do, for the
/// fuzz targets.
#[cfg(any(test, feature = "fuzzing"))]
pub(crate) fn read_items<'a>(stacks: impl IntoIterator<Item = &'a ItemStack>) {
    let mut budget = Budget::read();
    for stack in stacks {
        let _ = (item_within(stack, &mut budget), live_item(stack));
    }
}

/// Reads one packet's `offers` as a script's look does, for the fuzz
/// targets.
#[cfg(any(test, feature = "fuzzing"))]
pub(crate) fn read_offers(offers: &[MerchantOffer]) {
    let mut budget = Budget::read();
    for offer in offers {
        let _ = offer_within(offer, &mut budget);
    }
}

/// Enchantments with their identifiers, as the server named them.
///
/// **At most [`MOST_LISTED`] of them:** a server registers and lists as many
/// as it likes, and a page's look reads every slot again each time. Of an
/// item that lists more, which no honest one does, vanilla's are read, each
/// by its key, and a server's own are left out. So a read's cost has a
/// bound, and the same item always reads the same: azalea keeps them in a
/// map whose order is another in each copy.
fn named(levels: &HashMap<Enchantment, i32>) -> Vec<(String, i32)> {
    if levels.len() <= MOST_LISTED {
        (levels.iter())
            .map(|(enchantment, level)| (enchantment_name(enchantment), *level))
            .collect()
    } else {
        (Enchantment::ALL.iter())
            .filter_map(|known| {
                let level = levels.get(known)?;
                Some((enchantment_name(known), *level))
            })
            .collect()
    }
}

fn stored_refs(named: &[(String, i32)]) -> impl Iterator<Item = (&str, i32)> {
    named.iter().map(|(name, level)| (name.as_str(), *level))
}

/// An enchantment's identifier (ADR-0036, M11), a data pack's own
/// included: azalea reads the server's number through the world's
/// registries, so the value carries its identifier; a number
/// the registry doesn't know drops the whole packet and never reaches
/// fleet-mc.
///
/// A server names its own as long as a packet carries, and a look reads
/// each name anew. So the length is looked at first: one too long for an
/// identifier is unknown, as [`identifier`] has it, and its text is never
/// made.
fn enchantment_name(enchantment: &Enchantment) -> String {
    let name = enchantment.into_ident();
    let length = name.namespace().len() + 1 + name.path().len();
    let read = if length > Identifier::MAX_LEN {
        identifier(UNKNOWN)
    } else {
        identifier(&name.to_string())
    };
    read.as_str().to_owned()
}

#[cfg(test)]
mod tests;
