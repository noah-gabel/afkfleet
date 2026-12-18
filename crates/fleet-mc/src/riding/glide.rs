//! No glide from a seat, and none from a jump in lava (ADR-0026, ADR-0042).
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
//! So for that check alone a bot the server has as a passenger, and a bot
//! in lava whose jump is down, counts as on the ground: [`hold_up`] marks
//! it so right before the check, and [`let_down`] puts back what azalea's
//! physics said right after it, before anything reads it again. Everything
//! else is left alone: a bot on foot out of lava, a bot in lava whose jump
//! is up, and the jump itself, which still goes out to the server, as a
//! player's does, and still swims a bot in lava up.

use azalea::ecs::entity::Entity;
use azalea::ecs::query::{Has, With};
use azalea::ecs::resource::Resource;
use azalea::ecs::system::{Query, ResMut};
use azalea::entity::{Jumping, LocalEntity, Physics};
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
/// server has it as a passenger, and its jump.
type Judged = (
    Entity,
    &'static mut Physics,
    Has<Riding>,
    Option<&'static Jumping>,
);

/// Marks every bot the server has as a passenger, and every bot in lava
/// whose jump is down, as on the ground, if azalea's physics have it off
/// it. Runs right before azalea's glide check.
pub(super) fn hold_up(mut held: ResMut<HeldUp>, mut bots: Query<Judged, With<LocalEntity>>) {
    for (bot, mut physics, riding, jumping) in &mut bots {
        let swimming_up = physics.is_in_lava() && jumping.is_some_and(|jumping| **jumping);
        if (riding || swimming_up) && !physics.on_ground() {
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
    use azalea::entity::Pose;
    use azalea::entity::dimensions::calculate_dimensions;
    use azalea::registry::builtin::EntityKind;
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
