//! The session's tick for a scripted mode: where the bot was put, its
//! leash, and azalea's key state (Plan.md P15.10, P15.12; ADR-0036, D9,
//! D10).
//!
//! Three systems run each game tick, in this order and **before azalea's
//! physics**, which read the key state in the same tick:
//!
//! 1. [`place`]: a bot whose teleport came after a login or a respawn, and
//!    whose client has loaded, is placed. Its position is its leash's
//!    anchor, and the bridge hears of it, which is when a world change is
//!    reported.
//! 2. [`leash`]: a bot beyond its radius that got further since the last
//!    tick lets go of every movement key, and a gliding bot of its right
//!    button too, which the runtime hears as [`LetGo::LeashGliding`].
//!    fleet-core's [`Leash`] decides.
//! 3. [`apply_keys`]: azalea's key state is written from [`Held`], if the
//!    keys changed, with the jump held back in the air.
//!
//! **No glide starts from a script's keys** (P17.15). azalea 0.17.0 starts
//! a glide when the jump key goes down in the air with an elytra on (any
//! item with the `glider` component a server hands out), and a glide reads
//! no key: only the look steers it, and only the server, a climbable or the
//! ground ends it. Releasing keys, the leash's one lever, couldn't stop it.
//! So a jump key that goes down while the bot is in the air (not on the
//! ground, not in water or lava, not on a climbable) doesn't reach azalea
//! until the bot is on any of them again, where it jumps, swims up or
//! climbs; [`apply_keys`] judges it again every tick it's held back. A
//! jump held from the ground stays down in the air, as before: azalea's
//! glide needs a jump that is new since the last tick. In the air a jump
//! does nothing else in azalea (its creative flight's toggle is always
//! off), but in **powder snow**: azalea lifts a bot whose feet are in it
//! while its jump is down, as a climbable does, yet to azalea powder snow
//! is no climbable, so here it counts as air. A jump that goes down inside
//! powder snow waits for the ground too: the bot sinks to the snow's floor,
//! jumps there, and is lifted while the key stays down, as a jump held
//! down from the ground is lifted at once. In water, on a climbable and on the
//! ground azalea's glide check
//! itself starts none. **In lava** it would: the check leaves out water but
//! not lava, and the jump reaches azalea at once there, so it swims the bot
//! up. So a bot in lava whose jump is down counts as on the ground for that
//! check alone, as a passenger does (`riding::glide`), and its jump still
//! swims it up. **A script sees the key as it pressed it:** its own picture of
//! what's held, and the snapshot's, don't change. If the bot glides anyway
//! (a glide the server started), the leash lets go of the right button
//! with the movement keys, so no firework carries it on.
//!
//! [`end_taps`] runs after the physics: the tick that saw a tapped key is
//! over, so the key goes up at the next one.

use azalea::ClientMovementState;
use azalea::ecs::entity::Entity;
use azalea::ecs::query::Has;
use azalea::ecs::query::With;
use azalea::ecs::system::Commands;
use azalea::ecs::system::Query;
use azalea::entity::metadata::FallFlying;
use azalea::entity::{HasClientLoaded, Jumping, LocalEntity, OnClimbable, Physics, Position};
use azalea::interact::StartUseItemQueued;
use azalea::packet::game::SendGamePacketEvent;
use fleet_core::mc::LetGo;
use fleet_core::script::{Key, Leash, LeashTick};
use tracing::debug;

use super::held::Held;
use super::{Arriving, GettingOut, Guarded, Placement, Reports};
use crate::actions;
use crate::riding::Riding;

/// The bot's feet as fleet-core holds a position; `None` for one that
/// isn't made of numbers, which nothing can be judged by.
#[must_use]
pub(super) fn feet(position: &Position) -> Option<fleet_core::script::Position> {
    fleet_core::script::Position::try_new(position.x, position.y, position.z).ok()
}

/// What [`place`] reads and writes of a bot.
type Arrived = (&'static Reports, &'static mut Placement, &'static Position);

/// A bot whose client has loaded.
type Loaded = (With<LocalEntity>, With<HasClientLoaded>);

/// What [`leash`] reads and writes of a bot.
type Leashed = (
    Entity,
    &'static Reports,
    &'static mut Placement,
    &'static mut Held,
    &'static Guarded,
    &'static Position,
    Option<&'static FallFlying>,
);

/// What [`apply_keys`] reads and writes of a bot.
type Keyed = (
    &'static mut Held,
    &'static mut ClientMovementState,
    &'static mut Jumping,
    Option<&'static Physics>,
    Option<&'static OnClimbable>,
);

/// Places a bot whose teleport has come and whose client has loaded: where
/// it stands is where the server put it.
pub(super) fn place(mut bots: Query<Arrived, Loaded>) {
    for (reports, mut placement, position) in &mut bots {
        if placement.arriving != Arriving::Teleported {
            continue;
        }
        let Some(at) = feet(position) else {
            continue;
        };
        placement.anchor = Some(at);
        placement.last = Some(at);
        placement.arriving = Arriving::Placed;
        debug!("the server placed the bot; its leash is anchored here");
        reports.0.placed();
    }
}

/// Lets go of every movement key of a bot that is beyond its leash's
/// radius and got further since the last game tick, and of the right
/// button of one that glides: a glide reads no key, and a held right
/// button would use a firework every 4 ticks. The runtime hears
/// [`LetGo::Leash`], or [`LetGo::LeashGliding`] when the right button went
/// up too, so its picture of what's held, and the script's, follow.
///
/// What moved the bot doesn't matter, and a bot that holds no movement key
/// has nothing to let go of: the leash stops walking, not being carried.
pub(super) fn leash(mut commands: Commands, mut bots: Query<Leashed, With<LocalEntity>>) {
    for (bot, reports, mut placement, mut held, guarded, position, gliding) in &mut bots {
        let (Some(anchor), Some(now)) = (placement.anchor, feet(position)) else {
            continue;
        };
        let before = placement.last.unwrap_or(now);
        placement.last = Some(now);
        if Leash::new(guarded.0.leash, anchor).tick(before, now) != LeashTick::Stop {
            continue;
        }
        let moved = held.release_movement();
        let used = gliding.is_some_and(|gliding| **gliding) && held.right.take().is_some();
        if used {
            // As a release of the button: a use still queued never went
            // out, and the server hears that it's up.
            commands.entity(bot).remove::<StartUseItemQueued>();
            commands.trigger(SendGamePacketEvent::new(
                bot,
                actions::release_use_item_packet(),
            ));
        }
        if moved || used {
            debug!(
                gliding = used,
                "the bot is at the end of its leash; its movement keys are up"
            );
            reports.0.let_go(if used {
                LetGo::LeashGliding
            } else {
                LetGo::Leash
            });
        }
    }
}

/// Keeps the sneak key down for a bot that is getting out of its seat,
/// each game tick until the server lets it off or the time is up. A screen
/// that opens ends it (`menu::let_go_now`).
pub(super) fn getting_out(
    mut commands: Commands,
    mut bots: Query<(Entity, &mut GettingOut, &mut Held, Has<Riding>), With<LocalEntity>>,
) {
    for (bot, mut getting_out, mut held, riding) in &mut bots {
        if !riding || getting_out.ticks_left == 0 {
            commands.entity(bot).remove::<GettingOut>();
            continue;
        }
        getting_out.ticks_left -= 1;
        held.tap(Key::Sneak);
    }
}

/// Writes azalea's key state from what's held, if that changed: where the
/// bot walks, and whether it sprints, sneaks and jumps. A jump key that
/// went down in the air waits for the ground, judged again every tick it
/// waits; see the [module docs](self).
pub(super) fn apply_keys(mut bots: Query<Keyed, With<LocalEntity>>) {
    for (mut held, mut state, mut jumping, physics, climbable) in &mut bots {
        let held_back = held.key_state().jump && !**jumping;
        if !held.changed && !held_back {
            continue;
        }
        if held.changed {
            held.changed = false;
            let keys = held.key_state();
            state.move_direction = keys.walk;
            state.trying_to_sprint = keys.sprint;
            state.trying_to_crouch = keys.crouch;
        }
        // Down already, it stays down: a jump held from the ground.
        let jump = held.key_state().jump && (**jumping || !in_the_air(physics, climbable));
        if **jumping != jump {
            **jumping = jump;
        }
    }
}

/// Whether the bot is in the air, where a new jump can start a glide: not
/// on the ground, not in water or lava, not on a climbable. A bot without
/// azalea's physics is none: azalea moves no such bot. In lava a jump
/// swims the bot up, and azalea's glide check is held off for it
/// (`riding::glide`). Powder snow counts as air, though a jump down lifts a
/// bot whose feet are in it: there a new jump waits for the ground (see the
/// module's docs).
#[must_use]
fn in_the_air(physics: Option<&Physics>, climbable: Option<&OnClimbable>) -> bool {
    physics.is_some_and(|physics| {
        !(physics.on_ground() || physics.is_in_water() || physics.is_in_lava())
    }) && !climbable.is_some_and(|climbing| **climbing)
}

/// Ends the taps: the game tick that saw them is over.
pub(super) fn end_taps(mut bots: Query<&mut Held, With<LocalEntity>>) {
    for mut held in &mut bots {
        // Not through `DerefMut` unless something was tapped: nothing
        // changed for a bot that tapped nothing.
        if !held.taps.is_empty() {
            held.end_taps();
        }
    }
}
