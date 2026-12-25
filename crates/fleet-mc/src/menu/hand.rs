//! The hotbar slot in the bot's hand, named to the server (Plan.md P18.28;
//! ADR-0063, B4).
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

use azalea::InGameState;
use azalea::client_inventory::LastSentSelectedHotbarSlot;
use azalea::ecs::entity::Entity;
use azalea::ecs::query::{Has, With};
use azalea::ecs::system::{Commands, Query};
use azalea::entity::inventory::Inventory;
use azalea::entity::{HasClientLoaded, LocalEntity};
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::packets::game::ServerboundSetCarriedItem;
use fleet_core::mode::HotbarSlot;
use tracing::debug;

use super::Menus;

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
        commands.trigger(SendGamePacketEvent::new(
            bot,
            ServerboundSetCarriedItem {
                slot: selected.get().into(),
            },
        ));
    }
}
