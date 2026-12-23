//! A bot's live facts, read on the session's host thread (Plan.md P18.7;
//! ADR-0063).

use azalea::app::{App, Plugin};
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::Health as Points;
use azalea::local_player::Hunger;
use fleet_core::live::{Food, Health, LiveFacts, LiveParts, LiveSlot, Vitals};
use fleet_core::mode::HotbarSlot;

/// What is known of `parts` of `bot` right now.
#[must_use]
pub(crate) fn read(world: &World, bot: Entity, _parts: LiveParts) -> LiveFacts {
    let health = world.get::<Points>(bot).map_or(0.0, |health| **health);
    let food = world.get::<Hunger>(bot).map_or(20, |hunger| hunger.food);
    let vitals = Vitals {
        health: Health::try_new(health).ok(),
        max_health: None,
        food: u8::try_from(food)
            .ok()
            .and_then(|food| Food::try_new(food).ok()),
    };
    let facts = LiveFacts::new().with_vitals(vitals);
    let Some(inventory) = world.get::<Inventory>(bot) else {
        return facts;
    };
    let slots = inventory.inventory_menu.slots();
    let filled = LiveSlot::all().filter_map(|slot| {
        let item = crate::menu::live_item(slots.get(usize::from(slot.get()))?)?;
        Some((slot, item))
    });
    facts.with_inventory(
        HotbarSlot::try_from(inventory.selected_hotbar_slot).unwrap_or(HotbarSlot::FIRST),
        filled,
    )
}

/// What fleet-mc keeps of a bot for its live facts.
pub(crate) struct LivePlugin;

impl Plugin for LivePlugin {
    fn build(&self, _app: &mut App) {}
}

#[cfg(test)]
mod tests;
