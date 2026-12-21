//! No glide from a seat, none from a jump in lava, and none from a jump in
//! the air (ADR-0026, ADR-0042, ADR-0055).
//!
//! A passenger can't glide: vanilla's `LivingEntity.canGlide` asks
//! `!isPassenger()`. azalea 0.17.0's glide check
//! (`process_fall_flying_activation`, in its movement plugin) leaves that
//! out (`TODO: && !isPassenger()`) and asks only whether the bot's physics
//! have it off the ground. A seated bot is off it: its seat reaches into the
//! block under the minecart, which doesn't hold a body already inside it,
//! so azalea's physics drop the bot from its seat each tick until the seat
//! keeping puts it back. With an elytra on, a seated bot started a glide the
//! moment its jump key went down, and told the server so, which no vanilla
//! client does.
//!
//! **A bot in lava** is off the ground too, and azalea's check leaves out a
//! bot in water but not one in lava. No glide starts from a script's keys
//! (`script::tick`), yet a jump in lava reaches azalea at once, which swims
//! the bot up: with an elytra on, a new jump there started a glide.
//!
//! **A step mode's jump** (`GameAction::Jump`, the on-respawn plan's among
//! them) is azalea's own `Client::jump`: its `jump_listener` puts the jump
//! down for one game tick, wherever the bot is. A step mode that jumps
//! every 250 ms jumps again while the bot is still in the air, and with an
//! elytra on azalea started a glide there (P17.20). Under azalea 0.16.0 a
//! jump in the air did nothing; a glide reads no key, and a step mode has
//! no leash.
//!
//! So for that check alone a bot the server has as a passenger, and a bot
//! whose jump is down in lava or [in the air](in_the_air), counts as on the
//! ground: [`hold_up`] marks it so right before the check, and
//! [`let_down`] puts back what azalea's physics said right after it,
//! before anything reads it again. In the air is the rule `script::tick`
//! holds a script's new jump back by, so both judge it alike. Everything
//! else is left alone: a bot on the ground, in water or on a climbable,
//! which azalea's check leaves out itself, a bot whose jump is up, and the
//! jump itself, which still goes out to the server, as a player's does,
//! and still reaches azalea's physics as before the bump: it jumps a bot
//! on the ground, swims one in water or lava up, and in the air does what
//! it did under azalea 0.16.0.
//!
//! **Judged where nothing comes between.** azalea reads the jump in its
//! game tick, not when a step mode's action runs: its runner reads the
//! packets in `PreUpdate`, puts the jump down in `Update`, then runs the
//! game tick, all under one lock of the World. [`hold_up`] runs inside that
//! tick, right before the check, and judges what the check reads: azalea
//! updates whether the bot is on a climbable in `Update`, and its ground
//! and its fluids after the check, so between the two nothing changes
//! them.

use azalea::ecs::entity::Entity;
use azalea::ecs::query::{Has, With};
use azalea::ecs::resource::Resource;
use azalea::ecs::system::{Query, ResMut};
use azalea::entity::{Jumping, LocalEntity, OnClimbable, Physics};
// The `Resource` derive names its crate as `bevy_ecs`, which fleet-mc only
// has through azalea.
use azalea::ecs as bevy_ecs;

use super::Riding;

/// The bots [`hold_up`] marked as on the ground for azalea's glide check,
/// each with what azalea had as its last value of it: one entry a bot at
/// most, and empty again after [`let_down`].
#[derive(Resource, Debug, Default)]
pub(super) struct HeldUp(Vec<(Entity, bool)>);

/// What [`hold_up`] reads and writes of a bot: its physics, whether the
/// server has it as a passenger, its jump, and whether it's on a climbable.
type Judged = (
    Entity,
    &'static mut Physics,
    Has<Riding>,
    Option<&'static Jumping>,
    Option<&'static OnClimbable>,
);

/// Whether the bot is in the air, where a new jump can start a glide: not
/// on the ground, not in water or lava, not on a climbable. A bot without
/// azalea's physics is none: azalea moves no such bot. In lava a jump
/// swims the bot up, and azalea's glide check is held off for it
/// ([`hold_up`]). Powder snow counts as air, though a jump down lifts a
/// bot whose feet are in it (see `script::tick`'s docs).
///
/// The one rule for both kinds of jump: `script::tick` holds a script's new
/// jump back by it, and [`hold_up`] holds azalea's glide check off by it
/// for a jump that reached azalea, a step mode's.
#[must_use]
pub(crate) fn in_the_air(physics: Option<&Physics>, climbable: Option<&OnClimbable>) -> bool {
    physics.is_some_and(|physics| {
        !(physics.on_ground() || physics.is_in_water() || physics.is_in_lava())
    }) && !climbable.is_some_and(|climbing| **climbing)
}

/// Marks every bot the server has as a passenger, and every bot whose jump
/// is down in lava or [in the air](in_the_air), as on the ground, if
/// azalea's physics have it off it. Runs right before azalea's glide check.
pub(super) fn hold_up(mut held: ResMut<HeldUp>, mut bots: Query<Judged, With<LocalEntity>>) {
    for (bot, mut physics, riding, jumping, climbable) in &mut bots {
        let jumping = jumping.is_some_and(|jumping| **jumping);
        // In lava the jump swims the bot up; in the air it can do nothing
        // else azalea's check would see.
        let jump_held_off =
            jumping && (physics.is_in_lava() || in_the_air(Some(&*physics), climbable));
        if (riding || jump_held_off) && !physics.on_ground() {
            held.0.push((bot, physics.last_on_ground()));
            physics.set_on_ground(true);
        }
    }
}

/// Puts back what azalea's physics said of each bot [`hold_up`] marked.
/// Runs right after azalea's glide check.
pub(super) fn let_down(mut held: ResMut<HeldUp>, mut bots: Query<&mut Physics>) {
    for (bot, last_on_ground) in held.0.drain(..) {
        if let Ok(mut physics) = bots.get_mut(bot) {
            physics.set_on_ground(false);
            physics.set_last_on_ground(last_on_ground);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use azalea::app::App;
    use azalea::core::entity_id::MinecraftEntityId;
    use azalea::core::position::Vec3;
    use azalea::core::tick::GameTick;
    use azalea::ecs::schedule::IntoScheduleConfigs as _;
    use azalea::ecs::system::Res;
    use azalea::entity::dimensions::calculate_dimensions;
    use azalea::entity::{EntityBundle, Pose};
    use azalea::registry::builtin::EntityKind;
    use azalea::world::WorldName;
    use std::sync::{Arc, Mutex};

    /// What a system between the two saw of the bot: on the ground, and its
    /// last value of it.
    type Seen = Arc<Mutex<Vec<(bool, bool)>>>;

    /// An App with the two systems and one between them that records what
    /// it sees, and a bot whose physics have it off the ground, its last
    /// value of it `last`, riding if `riding`.
    fn scene(riding: bool, last: bool) -> (App, Entity, Seen) {
        let mut app = App::new();
        let seen = Seen::default();
        let between = Arc::clone(&seen);
        app.init_resource::<HeldUp>().add_systems(
            GameTick,
            (
                hold_up,
                move |bots: Query<&Physics>, held: Res<HeldUp>| {
                    assert!(held.0.len() <= 1);
                    for physics in &bots {
                        between
                            .lock()
                            .unwrap()
                            .push((physics.on_ground(), physics.last_on_ground()));
                    }
                },
                let_down,
            )
                .chain(),
        );
        let dimensions = calculate_dimensions(EntityKind::Player, Pose::Standing);
        let mut physics = Physics::new(&dimensions, Vec3::ZERO);
        physics.set_last_on_ground(last);
        let bot = app.world_mut().spawn((LocalEntity, physics)).id();
        if riding {
            app.world_mut().entity_mut(bot).insert(Riding {
                vehicle: MinecraftEntityId(2),
            });
        }
        (app, bot, seen)
    }

    fn ground(app: &App, bot: Entity) -> (bool, bool) {
        let physics = app.world().get::<Physics>(bot).unwrap();
        (physics.on_ground(), physics.last_on_ground())
    }

    #[test]
    fn a_passenger_is_on_the_ground_between_the_two_and_as_before_after_them() {
        for last in [false, true] {
            let (mut app, bot, seen) = scene(true, last);

            app.world_mut().run_schedule(GameTick);

            assert_eq!(*seen.lock().unwrap(), [(true, false)]);
            assert_eq!(ground(&app, bot), (false, last));
            assert_eq!(app.world().resource::<HeldUp>().0, Vec::new());
        }
    }

    #[test]
    fn a_bot_on_foot_is_left_alone() {
        let (mut app, bot, seen) = scene(false, true);

        app.world_mut().run_schedule(GameTick);

        assert_eq!(*seen.lock().unwrap(), [(false, true)]);
        assert_eq!(ground(&app, bot), (false, true));
    }

    #[test]
    fn a_passenger_already_on_the_ground_is_left_alone() {
        let (mut app, bot, seen) = scene(true, false);
        app.world_mut()
            .get_mut::<Physics>(bot)
            .unwrap()
            .set_on_ground(true);

        app.world_mut().run_schedule(GameTick);

        assert_eq!(*seen.lock().unwrap(), [(true, false)]);
        assert_eq!(ground(&app, bot), (true, false));
        assert_eq!(app.world().resource::<HeldUp>().0, Vec::new());
    }

    /// Puts the bot in lava, its jump down or up.
    fn in_lava(app: &mut App, bot: Entity, jumping: bool) {
        app.world_mut()
            .get_mut::<Physics>(bot)
            .unwrap()
            .lava_fluid_height = 0.4;
        app.world_mut().entity_mut(bot).insert(Jumping(jumping));
    }

    /// A bot on foot in lava whose jump is down is held up as a passenger
    /// is: azalea's glide check leaves out water, not lava.
    #[test]
    fn a_bot_in_lava_whose_jump_is_down_is_on_the_ground_between_the_two_and_as_before_after_them()
    {
        for last in [false, true] {
            let (mut app, bot, seen) = scene(false, last);
            in_lava(&mut app, bot, true);

            app.world_mut().run_schedule(GameTick);

            assert_eq!(*seen.lock().unwrap(), [(true, false)]);
            assert_eq!(ground(&app, bot), (false, last));
            assert_eq!(app.world().resource::<HeldUp>().0, Vec::new());
        }
    }

    /// A bot on foot in the air whose jump is down, a step mode's jump, is
    /// held up as a passenger is: azalea's glide check would start a glide
    /// there (P17.20).
    #[test]
    fn a_bot_whose_jump_is_down_in_the_air_is_on_the_ground_between_the_two_and_as_before_after_them()
     {
        for last in [false, true] {
            let (mut app, bot, seen) = scene(false, last);
            app.world_mut().entity_mut(bot).insert(Jumping(true));

            app.world_mut().run_schedule(GameTick);

            assert_eq!(*seen.lock().unwrap(), [(true, false)]);
            assert_eq!(ground(&app, bot), (false, last));
            assert_eq!(app.world().resource::<HeldUp>().0, Vec::new());
        }
    }

    /// A bot whose jump is down in water or on a climbable, off the
    /// ground, is left alone: azalea's glide check leaves both out itself,
    /// and the jump swims or climbs.
    #[rstest::rstest]
    #[case::in_water(true, false)]
    #[case::on_a_climbable(false, true)]
    fn a_bot_whose_jump_is_down_in_water_or_on_a_climbable_is_left_alone(
        #[case] in_water: bool,
        #[case] climbing: bool,
    ) {
        let (mut app, bot, seen) = scene(false, true);
        app.world_mut()
            .get_mut::<Physics>(bot)
            .unwrap()
            .was_touching_water = in_water;
        app.world_mut()
            .entity_mut(bot)
            .insert((Jumping(true), climbable(climbing)));

        app.world_mut().run_schedule(GameTick);

        assert_eq!(*seen.lock().unwrap(), [(false, true)]);
        assert_eq!(ground(&app, bot), (false, true));
    }

    /// The one rule for both kinds of jump: in the air is off the ground,
    /// out of water and lava, and off a climbable; a bot without physics is
    /// never in it.
    #[rstest::rstest]
    #[case::in_the_air(Some(Footing::Air), false, true)]
    #[case::on_the_ground(Some(Footing::Ground), false, false)]
    #[case::in_water(Some(Footing::Water), false, false)]
    #[case::in_lava(Some(Footing::Lava), false, false)]
    #[case::on_a_climbable(Some(Footing::Air), true, false)]
    #[case::on_the_ground_and_a_climbable(Some(Footing::Ground), true, false)]
    #[case::without_physics(None, false, false)]
    fn in_the_air_is_off_the_ground_out_of_fluids_and_off_a_climbable(
        #[case] footing: Option<Footing>,
        #[case] climbing: bool,
        #[case] expected: bool,
    ) {
        let physics = footing.map(|footing| {
            let dimensions = calculate_dimensions(EntityKind::Player, Pose::Standing);
            let mut physics = Physics::new(&dimensions, Vec3::ZERO);
            match footing {
                Footing::Air => {}
                Footing::Ground => physics.set_on_ground(true),
                Footing::Water => physics.was_touching_water = true,
                Footing::Lava => physics.lava_fluid_height = 0.4,
            }
            physics
        });
        let climbable = climbable(climbing);

        assert_eq!(in_the_air(physics.as_ref(), Some(&climbable)), expected);
    }

    /// azalea's `OnClimbable`, `climbing` or not: it has no constructor, so
    /// one comes from the components azalea gives every entity.
    fn climbable(climbing: bool) -> OnClimbable {
        let mut climbable = EntityBundle::new(
            uuid::Uuid::nil(),
            MinecraftEntityId(1),
            Vec3::ZERO,
            EntityKind::Player,
            WorldName::new("minecraft:overworld"),
        )
        .on_climbable;
        *climbable = climbing;
        climbable
    }

    /// Where [`in_the_air`]'s table has the bot.
    #[derive(Debug, Clone, Copy)]
    enum Footing {
        Air,
        Ground,
        Water,
        Lava,
    }

    /// A bot in lava whose jump is up gives azalea's glide check nothing
    /// to start a glide from: it's left alone.
    #[test]
    fn a_bot_in_lava_whose_jump_is_up_is_left_alone() {
        let (mut app, bot, seen) = scene(false, true);
        in_lava(&mut app, bot, false);

        app.world_mut().run_schedule(GameTick);

        assert_eq!(*seen.lock().unwrap(), [(false, true)]);
        assert_eq!(ground(&app, bot), (false, true));
    }

    /// A bot whose entity went between the two: nothing to put back, and
    /// nothing kept.
    #[test]
    fn a_bot_gone_between_the_two_is_forgotten() {
        let (mut app, bot, _) = scene(true, false);
        app.add_systems(
            GameTick,
            (move |mut commands: azalea::ecs::system::Commands| {
                commands.entity(bot).despawn();
            })
            .after(hold_up)
            .before(let_down),
        );

        app.world_mut().run_schedule(GameTick);

        assert!(app.world().get_entity(bot).is_err());
        assert_eq!(app.world().resource::<HeldUp>().0, Vec::new());
    }
}
