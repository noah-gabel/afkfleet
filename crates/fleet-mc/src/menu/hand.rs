//! The hotbar slot in the bot's hand, named to the server, and what the bot
//! drops from it (Plan.md P18.28, P18.30; ADR-0063, B3 and B4).
//!
//! **The bot and the server must hold the same slot:** whatever the bot does
//! with what it holds, the server does with what it has selected itself.
//! azalea names the bot's slot in the game tick after it changed, if it isn't
//! the one it named last. That leaves the two apart where the server's
//! changed and the bot's didn't:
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
//! **And in time:** azalea names a slot behind the tick's start of mining, and
//! an attack, a swap of the hands, a drop and a release of the use button go
//! out at once. The slot goes ahead of each ([`name_before_an_action`]). A use
//! needs none of it: it's queued, and azalea sends it behind the slot it
//! names in the same tick (`connector::app`'s tests hold that). A chat line
//! needs more than that, since a server doesn't take the two in the order they
//! went out in ([`line`](super::line)).
//!
//! **What the drop key takes** ([`drop_from_the_hand`]) leaves the bot's own
//! copy at once, as on a vanilla client. The server says nothing of a drop it
//! did, so nothing else would tell a script or the live facts (measured on
//! vanilla and Paper 26.4.1). It takes nothing where the server drops
//! nothing: from a spectator and a dead bot. Of a drop a plugin cancels,
//! Paper tells the slot again.
//!
//! **Until the server of this world heard that the bot's client has loaded,
//! nobody knows whether it drops.** After a death neither server does; after
//! a change of dimension vanilla does and Paper doesn't; and one that never
//! hears it, as one a proxy moves the bot to, waits for a while and then does
//! (measured on 26.4.1, the last by a respawn). So the copy stays as it is,
//! and the live facts don't know the slot until it's told again.
//!
//! **What's left:** where the server did something else while a drop was on
//! its way to it, the bot's count is wrong until the slot is told again.
//!
//! - **It told the slot before it read the drop:** too high. The content of a
//!   container is such a word too, which the bot used right before it dropped.
//! - **It changed the slot in the very tick in which it read the drop,** as by
//!   a block the bot placed from the stack, and tells neither: too high as
//!   well (measured on vanilla and Paper 26.4.1).
//! - **It made the bot a spectator,** and drops nothing: too low.
//! - **It selected another slot,** and drops from that one: the bot's slot is
//!   too low, and that one too high.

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
use azalea::mining::MiningQueued;
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::packets::game::ServerboundSetCarriedItem;
use azalea::protocol::packets::game::s_player_action::Action as PlayerAction;
use azalea::registry::item::ItemStack;
use fleet_core::mc::SessionError;
use fleet_core::mode::HotbarSlot;
use tracing::debug;

use super::Menus;
use crate::actions::{blockless_action, in_game};

/// The bot's hand, as [`name_the_slot`] reads it.
type Hand = (
    Entity,
    &'static Menus,
    &'static Inventory,
    Option<&'static LastSentSelectedHotbarSlot>,
    Has<HasClientLoaded>,
    Has<MiningQueued>,
);

/// Names the bot's hotbar slot to the server at the start of a game tick, if
/// the server may have another one and azalea won't say so in this tick, or
/// says it too late: behind the start of mining a block, which the server
/// judges by the tool it has in the bot's hand.
///
/// azalea sends packets only in the game. A slot nobody knows is named only
/// once the bot's client has loaded: a server that names it by itself has done
/// so by then ([`OwnSlots::wants_named`](super::own::OwnSlots::wants_named)).
pub(super) fn name_the_slot(
    mut commands: Commands,
    bots: Query<Hand, (With<LocalEntity>, With<InGameState>)>,
) {
    for (bot, menus, inventory, last_sent, has_loaded, starts_mining) in &bots {
        let Ok(selected) = HotbarSlot::try_from(inventory.selected_hotbar_slot) else {
            continue;
        };
        let wanted = if is_unsaid(selected, last_sent) {
            starts_mining
        } else {
            menus.own.wants_named(selected, has_loaded)
        };
        if !wanted {
            continue;
        }
        debug!(
            slot = selected.get(),
            "the server may have another hotbar slot selected: named"
        );
        commands.trigger(naming(bot, selected));
        commands.entity(bot).insert(said(selected));
    }
}

/// Names the hotbar slot `bot` holds right now, if the server may have
/// another one, and has azalea know it's done: for what goes out at once and
/// is done by the server with the slot it has selected itself. azalea names
/// one the bot has just selected only in the next game tick.
///
/// The server may have the slot azalea named last, whatever it named itself
/// since: the two words may have crossed. And it takes the name before it
/// heard that the bot's client has loaded too (measured on vanilla and Paper
/// 26.4.1).
pub(crate) fn name_before_an_action(world: &mut World, bot: Entity) {
    name_if(world, bot, |menus, selected| {
        menus.own.wants_named(selected, true)
    });
}

/// The same for a chat line behind a slot the fleet selected: that one is
/// named wherever the server doesn't end up with it by what was said so far.
pub(super) fn name_for_a_line(world: &mut World, bot: Entity) {
    name_if(world, bot, |menus, selected| {
        !menus.server_ends_at(selected)
    });
}

/// Names the hotbar slot `bot` holds, if azalea named another one last or
/// `wanted` says so.
fn name_if(world: &mut World, bot: Entity, wanted: impl FnOnce(&Menus, HotbarSlot) -> bool) {
    if world.get::<InGameState>(bot).is_none() {
        return;
    }
    let (Some(menus), Some(inventory)) = (world.get::<Menus>(bot), world.get::<Inventory>(bot))
    else {
        return;
    };
    let last_sent = world.get::<LastSentSelectedHotbarSlot>(bot);
    let wanted = HotbarSlot::try_from(inventory.selected_hotbar_slot)
        .ok()
        .filter(|selected| is_unsaid(*selected, last_sent) || wanted(menus, *selected));
    if let Some(selected) = wanted {
        world.trigger(naming(bot, selected));
        world.entity_mut(bot).insert(said(selected));
    }
}

/// Whether azalea names `selected` in this game tick: it named another one
/// last.
fn is_unsaid(selected: HotbarSlot, last_sent: Option<&LastSentSelectedHotbarSlot>) -> bool {
    last_sent.is_some_and(|last| last.slot != selected.get())
}

/// `bot` names `selected` as its hotbar slot.
fn naming(bot: Entity, selected: HotbarSlot) -> SendGamePacketEvent {
    let slot = selected.get().into();
    SendGamePacketEvent::new(bot, ServerboundSetCarriedItem { slot })
}

/// azalea's note that `selected` was named, so that it doesn't do so again.
fn said(selected: HotbarSlot) -> LastSentSelectedHotbarSlot {
    LastSentSelectedHotbarSlot {
        slot: selected.get(),
    }
}

/// How much the drop key takes of what's in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dropped {
    One,
    TheStack,
}

/// Sends the drop key, and takes what the server drops for it out of the
/// bot's own copy. The server drops from the slot it has selected itself, so
/// the bot's goes ahead ([`name_before_an_action`]).
///
/// No screen is open here, since the keys do nothing behind one: the bot's
/// slots are in window 0 alone.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the server doesn't have the bot in the
/// game state: then nothing goes out, and nothing is taken.
pub(crate) fn drop_from_the_hand(
    world: &mut World,
    bot: Entity,
    what: Dropped,
) -> Result<(), SessionError> {
    in_game(world, bot, "drop")?;
    let done = does_the_server_drop(world, bot);
    if done != Some(false) {
        name_before_an_action(world, bot);
    }
    let action = match what {
        Dropped::One => PlayerAction::DropItem,
        Dropped::TheStack => PlayerAction::DropAllItems,
    };
    world.trigger(SendGamePacketEvent::new(bot, blockless_action(action)));
    let mut bots = world.query::<(&mut Menus, &mut Inventory)>();
    let Ok((mut menus, mut inventory)) = bots.get_mut(world, bot) else {
        return Ok(());
    };
    let selected = Player::HOTBAR_SLOTS.start() + usize::from(inventory.selected_hotbar_slot);
    match done {
        Some(true) => {}
        Some(false) => return Ok(()),
        None => {
            if inventory.held_item().is_present() {
                menus.own.may_have_dropped(selected);
            }
            return Ok(());
        }
    }
    let Some(stack) = inventory.inventory_menu.slot_mut(selected) else {
        return Ok(());
    };
    match stack {
        ItemStack::Present(item) if what == Dropped::One && item.count > 1 => item.count -= 1,
        _ => *stack = ItemStack::Empty,
    }
    Ok(())
}

/// Whether the server drops anything for `bot`'s drop key; `None` if nobody
/// knows (see the [module docs](self)).
fn does_the_server_drop(world: &World, bot: Entity) -> Option<bool> {
    let can_drop = world
        .get::<Health>(bot)
        .is_some_and(|health| **health > 0.0)
        && world.get::<GameMode>(bot) != Some(&GameMode::Spectator);
    if !can_drop {
        return Some(false);
    }
    let heard = world.get::<Menus>(bot)?.own.server_heard_the_load();
    heard.then_some(true)
}
