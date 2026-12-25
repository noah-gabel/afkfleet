//! The hotbar slot in the bot's hand, named to the server, and what the bot
//! drops from it (Plan.md P18.28, P18.30; ADR-0063, B3 and B4).
//!
//! **The bot and the server must hold the same slot:** whatever the bot does
//! with what it holds, the server does with what it has selected itself.
//! azalea names the bot's slot in the game tick after it changed, and says
//! nothing of the one it named last, whatever happened since. That leaves
//! the two apart where the server's changed and the bot's didn't:
//!
//! - **After a death on a vanilla server.** It makes the player anew with the
//!   first slot selected, or, where a death keeps the inventory, with the one
//!   from before, and says neither (measured on 26.4.1). So the bot names the
//!   one it holds, the one from before the death. A Paper server names the
//!   slot itself, before the bot's client has loaded.
//! - **Where the bot goes back within a tick:** the server names a slot, and
//!   before the next game tick the bot selects the one azalea named last.
//! - **Where the slot was in a packet azalea couldn't read** (ADR-0062).
//!
//! So [`OwnSlots::held`](super::own::OwnSlots) decides, which hears of every
//! naming: each game tick, a slot the server isn't known to have is named
//! ([`name_the_slot`]). Then it's known, so it's named once.
//!
//! **What the drop key takes** ([`drop_from_the_hand`]) leaves the bot's own
//! copy at once, as on a vanilla client. The server says nothing of a drop it
//! did, so nothing else would tell a script or the live facts (measured on
//! vanilla and Paper 26.4.1). It takes nothing where the server drops
//! nothing: from a spectator, a dead bot, and one whose client hasn't loaded.
//! Of a drop a plugin cancels, Paper tells the slot again.
//!
//! **One gap is left,** as on a vanilla client: a slot the server told
//! before it read the drop reaches the bot after it, and the bot goes on
//! with what it was told, without the drop, until the slot is told again.

use azalea::InGameState;
use azalea::client_inventory::LastSentSelectedHotbarSlot;
use azalea::core::game_type::GameMode;
use azalea::ecs::entity::Entity;
use azalea::ecs::query::{Has, With};
use azalea::ecs::system::{Commands, Query};
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::Health;
use azalea::entity::{HasClientLoaded, LocalEntity};
use azalea::inventory::Player;
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::packets::game::ServerboundSetCarriedItem;
use azalea::protocol::packets::game::s_player_action::Action as PlayerAction;
use azalea::registry::item::ItemStack;
use fleet_core::mode::HotbarSlot;
use tracing::debug;

use super::Menus;
use crate::actions::{blockless_action, loaded_in};

/// The bot's hand, as [`name_the_slot`] reads it.
type Hand = (
    Entity,
    &'static Menus,
    &'static Inventory,
    Option<&'static LastSentSelectedHotbarSlot>,
    Has<HasClientLoaded>,
);

/// Names the bot's hotbar slot to the server, if the server may have another
/// one and azalea won't say so in this tick. azalea sends packets only in the
/// game, and the server hears nothing of what the bot does before its client
/// has loaded.
pub(super) fn name_the_slot(
    mut commands: Commands,
    bots: Query<Hand, (With<LocalEntity>, With<InGameState>)>,
) {
    for (bot, menus, inventory, last_sent, has_loaded) in &bots {
        let Ok(selected) = HotbarSlot::try_from(inventory.selected_hotbar_slot) else {
            continue;
        };
        let azalea_names_it = last_sent.is_some_and(|last| last.slot != selected.get());
        if azalea_names_it || !menus.own.wants_named(selected, has_loaded) {
            continue;
        }
        debug!(
            slot = selected.get(),
            "the server may have another hotbar slot selected: named"
        );
        commands.trigger(naming(bot, selected));
    }
}

/// `bot` names `selected` as its hotbar slot.
fn naming(bot: Entity, selected: HotbarSlot) -> SendGamePacketEvent {
    let slot = selected.get().into();
    SendGamePacketEvent::new(bot, ServerboundSetCarriedItem { slot })
}

/// How much the drop key takes of what's in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dropped {
    One,
    TheStack,
}

/// Sends the drop key, and takes what the server drops for it out of the
/// bot's own copy.
///
/// The server drops from the slot it has selected itself. So the bot's is
/// named right before, if the server may have another: one that was just
/// selected, which azalea names only in the next game tick.
///
/// No screen is open here, since the keys do nothing behind one: the bot's
/// slots are in window 0 alone.
pub(crate) fn drop_from_the_hand(world: &mut World, bot: Entity, what: Dropped) {
    let drops = drops_items(world, bot);
    if drops {
        name_before_an_action(world, bot);
    }
    let action = match what {
        Dropped::One => PlayerAction::DropItem,
        Dropped::TheStack => PlayerAction::DropAllItems,
    };
    world.trigger(SendGamePacketEvent::new(bot, blockless_action(action)));
    if !drops {
        return;
    }
    let Some(mut inventory) = world.get_mut::<Inventory>(bot) else {
        return;
    };
    let selected = Player::HOTBAR_SLOTS.start() + usize::from(inventory.selected_hotbar_slot);
    let Some(stack) = inventory.inventory_menu.slot_mut(selected) else {
        return;
    };
    match stack {
        ItemStack::Present(item) if what == Dropped::One && item.count > 1 => item.count -= 1,
        _ => *stack = ItemStack::Empty,
    }
}

/// Whether the server drops anything for `bot`'s drop key (measured on
/// vanilla and Paper 26.4.1).
fn drops_items(world: &World, bot: Entity) -> bool {
    world.get::<InGameState>(bot).is_some()
        && loaded_in(world, bot)
        && world
            .get::<Health>(bot)
            .is_some_and(|health| **health > 0.0)
        && world.get::<GameMode>(bot) != Some(&GameMode::Spectator)
}

/// Names the hotbar slot `bot` holds right now, if the server may have
/// another one, and has azalea know it's done.
fn name_before_an_action(world: &mut World, bot: Entity) {
    let (Some(menus), Some(inventory)) = (world.get::<Menus>(bot), world.get::<Inventory>(bot))
    else {
        return;
    };
    let slot = inventory.selected_hotbar_slot;
    let wanted = HotbarSlot::try_from(slot)
        .ok()
        .filter(|selected| menus.own.wants_named(*selected, true));
    if let Some(selected) = wanted {
        world.trigger(naming(bot, selected));
        (world.entity_mut(bot)).insert(LastSentSelectedHotbarSlot { slot });
    }
}
