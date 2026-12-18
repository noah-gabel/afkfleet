//! A session's Bevy App, as ADR-0008 §1 and §3 decided: azalea's plugins
//! without auto-reconnect and auto-respawn, the packet-liveness and
//! chat-signing plugins, the death and respawn watch (ADR-0020, S22, S27),
//! the riding plugin (ADR-0026), a scripted mode's inputs with its leash and
//! guards (ADR-0036), the bot's event channel, and the single-threaded
//! executor on every schedule.

use std::sync::{Arc, Mutex, PoisonError};

use azalea::app::{App, PluginGroup as _};
use azalea::auto_reconnect::AutoReconnectPlugin;
use azalea::auto_respawn::AutoRespawnPlugin;
use azalea::bot::DefaultBotPlugins;
use azalea::ecs::lifecycle::Add;
use azalea::ecs::observer::On;
use azalea::ecs::schedule::{
    InternedScheduleLabel, Schedules, SingleThreadedExecutor, SystemExecutor,
};
use azalea::ecs::system::Commands;
use azalea::entity::LocalEntity;
use azalea::events::LocalPlayerEvents;
use azalea::{DefaultPlugins, Event};
use tokio::sync::mpsc;
use tracing::warn;

use crate::events::{LivenessStamps, PacketLivenessPlugin, RespawnWatchPlugin};
use crate::menu::MenuPlugin;
use crate::riding::RidingPlugin;
use crate::script::ScriptPlugin;
use crate::signing::SigningPlugin;

/// The channel azalea's `LocalPlayerEvents` sends a session's events on. The
/// session loop drains it into the bounded bridge at once.
#[expect(
    clippy::disallowed_methods,
    reason = "azalea's LocalPlayerEvents takes an unbounded sender; the session loop drains it into the bounded bridge at once (ADR-0011, approved)"
)]
pub(super) fn event_channel() -> (mpsc::UnboundedSender<Event>, mpsc::UnboundedReceiver<Event>) {
    mpsc::unbounded_channel()
}

/// Builds the App of one session. `events` becomes the bot's
/// `LocalPlayerEvents` when azalea spawns it, `signing` publishes where its
/// chat signing is, and `respawns` confirms the respawns the session asks
/// for. `extra` adds to the App before the executor is set, so whatever it
/// adds runs single-threaded too (the fault-injection hook's systems, in the
/// slow tests).
pub(super) fn build_app(
    stamps: Arc<LivenessStamps>,
    events: mpsc::UnboundedSender<Event>,
    signing: SigningPlugin,
    respawns: RespawnWatchPlugin,
    extra: impl FnOnce(&mut App),
) -> App {
    build_app_on(stamps, events, signing, respawns, extra, |_| {
        SingleThreadedExecutor::new()
    })
}

/// [`build_app`], with `executor` making each schedule's executor from the
/// schedule's label: Bevy has no getter for a schedule's executor, so the
/// tests hand in one that records what it ran.
fn build_app_on<E: SystemExecutor + 'static>(
    stamps: Arc<LivenessStamps>,
    events: mpsc::UnboundedSender<Event>,
    signing: SigningPlugin,
    respawns: RespawnWatchPlugin,
    extra: impl FnOnce(&mut App),
    executor: impl Fn(InternedScheduleLabel) -> E,
) -> App {
    // A scripted mode's inputs, its leash and its guards (ADR-0036); the
    // same bridge hears of its placements as of its respawns.
    let script = ScriptPlugin(respawns.0.clone());
    // Its screens, clicks and sign editors (ADR-0036, ADR-0050, ADR-0051).
    let menus = MenuPlugin(respawns.0.clone());
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // The bot's lifecycle is the core state machine's (ADR-0008 §1).
        DefaultBotPlugins
            .build()
            .disable::<AutoReconnectPlugin>()
            .disable::<AutoRespawnPlugin>(),
        PacketLivenessPlugin(stamps),
        signing,
        respawns,
        // What azalea lacks for a bot in a minecart (ADR-0026).
        RidingPlugin,
        script,
        menus,
    ));
    give_events_to_the_bot(&mut app, events);
    extra(&mut app);
    single_threaded(&mut app, executor);
    app
}

/// Makes `events` the bot's `LocalPlayerEvents` the moment azalea spawns the
/// bot's entity, when its `LocalEntity` is added. azalea spawns it, polls the
/// connect and reports a failed one all in the same frame, so a channel added
/// any later can miss the session's first events: on a loaded Linux host, a
/// refused connect was lost that way (found in CI, group D).
///
/// The sender is moved into the bot's component, never cloned, so the channel
/// closes when the bot's entity goes away. An App runs one session, so a
/// second local entity gets no channel, and that's logged.
fn give_events_to_the_bot(app: &mut App, events: mpsc::UnboundedSender<Event>) {
    let events = Mutex::new(Some(events));
    app.add_observer(
        move |spawned: On<Add<LocalEntity>>, mut commands: Commands| {
            let sender = events.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(sender) = sender {
                commands
                    .entity(spawned.entity)
                    .insert(LocalPlayerEvents(sender));
            } else {
                warn!("a second local entity in one session's App gets no event channel");
            }
        },
    );
}

/// Runs every schedule on the App's own thread (ADR-0008 §3): with Bevy's
/// multi-threaded executor, every App shares a process-wide pool, so one hung
/// session would freeze them all. `executor` makes a single-threaded one for
/// each schedule, whatever it had before.
fn single_threaded<E: SystemExecutor + 'static>(
    app: &mut App,
    executor: impl Fn(InternedScheduleLabel) -> E,
) {
    let mut schedules = app.world_mut().resource_mut::<Schedules>();
    for (_, schedule) in schedules.iter_mut() {
        let label = schedule.label();
        schedule.set_executor(executor(label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::time::Instant;

    use azalea::core::tick::GameTick;
    use azalea::join::ConnectionFailedEvent;
    use azalea::protocol::connect::ConnectionError;
    use tokio::sync::mpsc::error::TryRecvError;

    use crate::signing::SigningState;

    fn stamps() -> Arc<LivenessStamps> {
        Arc::new(LivenessStamps::new(Instant::now()))
    }

    fn signing() -> SigningPlugin {
        SigningPlugin {
            online: false,
            state: Arc::new(tokio::sync::watch::Sender::new(SigningState::new(false))),
            commands: Arc::new(tokio::sync::watch::Sender::new(
                crate::command_tree::MessageCommands::default(),
            )),
        }
    }

    /// The respawn watch of a bridge nobody reads.
    fn respawns() -> RespawnWatchPlugin {
        let (sink, _events) = crate::events::bridge(
            "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
            core::num::NonZeroUsize::MIN,
            Arc::default(),
            stamps(),
        );
        RespawnWatchPlugin(sink.control())
    }

    fn app() -> App {
        let (events, _) = event_channel();
        build_app(stamps(), events, signing(), respawns(), |_| {})
    }

    /// A session's App and the receiver of its bot's events.
    fn listening_app() -> (App, mpsc::UnboundedReceiver<Event>) {
        let (events, receiver) = event_channel();
        (
            build_app(stamps(), events, signing(), respawns(), |_| {}),
            receiver,
        )
    }

    // --- Every schedule single-threaded (ADR-0008 §3) ---

    use std::collections::HashSet;

    use azalea::ecs as bevy_ecs;
    use azalea::ecs::error::{BevyError, ErrorContext};
    use azalea::ecs::schedule::{
        FixedBitSet, MultiThreadedExecutor, Schedule, ScheduleLabel, SystemSchedule,
    };

    /// The labels of the schedules a [`Recorded`] ran.
    type Ran = Arc<Mutex<HashSet<InternedScheduleLabel>>>;

    /// Bevy's single-threaded executor, which notes each run of its
    /// schedule: Bevy has no getter for a schedule's executor, so a schedule
    /// that ran through this one had it.
    struct Recorded {
        label: InternedScheduleLabel,
        ran: Ran,
        inner: SingleThreadedExecutor,
    }

    impl SystemExecutor for Recorded {
        fn init(&mut self, schedule: &SystemSchedule) {
            self.inner.init(schedule);
        }

        fn run(
            &mut self,
            schedule: &mut SystemSchedule,
            world: &mut bevy_ecs::world::World,
            skip_systems: Option<&FixedBitSet>,
            error_handler: fn(BevyError, ErrorContext),
        ) {
            self.ran.lock().unwrap().insert(self.label);
            self.inner.run(schedule, world, skip_systems, error_handler);
        }

        fn set_apply_final_deferred(&mut self, value: bool) {
            self.inner.set_apply_final_deferred(value);
        }
    }

    /// A session's App whose schedules get a [`Recorded`] executor each,
    /// and what those ran.
    fn recorded_app(extra: impl FnOnce(&mut App)) -> (App, Ran) {
        let ran = Ran::default();
        let (events, _) = event_channel();
        let app = build_app_on(stamps(), events, signing(), respawns(), extra, |label| {
            Recorded {
                label,
                ran: Arc::clone(&ran),
                inner: SingleThreadedExecutor::new(),
            }
        });
        (app, ran)
    }

    /// Runs each of the App's schedules once, and returns their labels.
    fn run_every_schedule(app: &mut App) -> HashSet<InternedScheduleLabel> {
        let labels: HashSet<_> = app
            .world()
            .resource::<Schedules>()
            .iter()
            .map(|(_, schedule)| schedule.label())
            .collect();
        for &label in &labels {
            app.world_mut().run_schedule(label);
        }
        labels
    }

    /// A schedule that `extra` adds, with Bevy's default executor.
    #[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
    struct AddedLater;

    #[test]
    fn every_schedule_runs_single_threaded() {
        let (mut app, ran) = recorded_app(|_| {});

        let every = run_every_schedule(&mut app);

        assert_ne!(every.len(), 0);
        assert_eq!(*ran.lock().unwrap(), every);
    }

    #[test]
    fn what_extra_adds_runs_single_threaded_too() {
        let (mut app, ran) = recorded_app(|app| {
            for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
                schedule.set_executor(MultiThreadedExecutor::new());
            }
            app.add_schedule(Schedule::new(AddedLater));
        });

        let every = run_every_schedule(&mut app);

        assert!(every.contains(&AddedLater.intern()));
        assert_eq!(*ran.lock().unwrap(), every);
    }

    /// The labels of the schedules `world` holds.
    fn labels(world: &bevy_ecs::world::World) -> HashSet<InternedScheduleLabel> {
        world
            .resource::<Schedules>()
            .iter()
            .map(|(_, schedule)| schedule.label())
            .collect()
    }

    /// azalea's `start_ecs_runner` finishes and cleans up the plugins after
    /// `build_app` set every schedule's executor (P17.11): a schedule a
    /// plugin added then would run on Bevy's default executor. None does:
    /// once the runner is set up, the World holds the same schedules, and
    /// each still runs on the executor `build_app` gave it.
    #[test]
    fn finishing_the_plugins_at_the_runners_start_adds_no_schedule() {
        let (mut app, ran) = recorded_app(|_| {});
        let built = labels(app.world());

        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());
        let mut world = ecs.write();
        let started = labels(&world);
        for &label in &started {
            world.run_schedule(label);
        }

        assert_eq!(started, built);
        assert_eq!(*ran.lock().unwrap(), started);
    }

    #[test]
    fn auto_reconnect_and_auto_respawn_are_left_out() {
        let app = app();

        assert!(!app.is_plugin_added::<AutoReconnectPlugin>());
        assert!(!app.is_plugin_added::<AutoRespawnPlugin>());
    }

    #[test]
    fn azaleas_bot_plugins_and_the_liveness_plugin_are_added() {
        let app = app();

        assert!(app.is_plugin_added::<azalea::bot::BotPlugin>());
        assert!(app.is_plugin_added::<PacketLivenessPlugin>());
    }

    /// Bevy warns, at a schedule's first run, about every pair of systems
    /// that touch the same data in an order nobody declared. azalea's own
    /// schedules have none, so each system fleet-mc adds declares its place
    /// among azalea's: a session start that logs a WARN would be noise in
    /// every operator's log (found by fleet-agent's `slow_compose_scenario`
    /// for the riding plugin, ADR-0026).
    #[test]
    fn no_schedule_runs_systems_in_an_undeclared_order() {
        fleet_testkit::log_capture::install().unwrap();
        let mut app = app();

        app.update();
        app.world_mut().run_schedule(GameTick);

        assert_eq!(
            fleet_testkit::log_capture::find(|line| line.contains("indeterminate execution order")),
            Ok(())
        );
    }

    // --- The leash and the guards before azalea's own systems (ADR-0036,
    // D10, D11) ---

    use azalea::core::direction::Direction as Face;
    use azalea::ecs::query::{Has, With};
    use azalea::ecs::schedule::IntoScheduleConfigs as _;
    use azalea::ecs::system::Query;
    use azalea::entity::inventory::Inventory;
    use azalea::entity::{Jumping, Position};
    use azalea::mining::{MineProgress, Mining, MiningQueued, MiningSystems};
    use azalea::physics::PhysicsSystems;
    use azalea::{BlockPos, ClientMovementState, Vec3, WalkDirection};
    use fleet_core::mode::GameAction;
    use fleet_core::script::{Input, Key, MouseButton};

    use crate::script::{self, Arriving, Placement};

    /// What probes inside azalea's own system sets saw of the bot in one
    /// game tick: where azalea's physics found it walking, and what
    /// azalea's mining found queued and being mined.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct Probed {
        walking: Vec<WalkDirection>,
        mining: Vec<(bool, bool)>,
    }

    /// A game tick of the session's real App, for a bot that walks on past
    /// its leash and is about to mine, and mines, the floor it stands on.
    /// The probes are systems in azalea's `PhysicsSystems` and
    /// `MiningSystems`: they stand where azalea's own systems stand, after
    /// fleet-mc's by the same edges, and see what those systems see.
    fn probed_tick() -> Probed {
        let probed = Arc::new(Mutex::new(Probed::default()));
        let (in_physics, in_mining) = (Arc::clone(&probed), Arc::clone(&probed));
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), |app| {
            app.add_systems(
                GameTick,
                (
                    (move |bots: Query<&ClientMovementState, With<LocalEntity>>| {
                        let mut probed = in_physics.lock().unwrap();
                        probed
                            .walking
                            .extend(bots.iter().map(|state| state.move_direction));
                    })
                    .in_set(PhysicsSystems),
                    (move |bots: Query<(Has<MiningQueued>, Has<Mining>), With<LocalEntity>>| {
                        in_mining.lock().unwrap().mining.extend(bots.iter());
                    })
                    .in_set(MiningSystems),
                ),
            );
        });
        // Its feet on the block below y = 64, nine blocks from its anchor
        // and further than a tick ago.
        let floor = BlockPos::new(9, 63, 0);
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                Position::new(Vec3::new(9.5, 64.0, 0.5)),
                ClientMovementState {
                    move_direction: WalkDirection::Forward,
                    ..ClientMovementState::default()
                },
                Jumping(false),
                Inventory::default(),
                MineProgress(0.5),
                MiningQueued {
                    position: floor,
                    direction: Face::Up,
                    force: true,
                },
                Mining {
                    pos: floor,
                    dir: Face::Up,
                    force: true,
                },
            ))
            .id();
        let origin = fleet_core::script::Position::try_new(0.5, 64.0, 0.5).unwrap();
        *app.world_mut().get_mut::<Placement>(bot).unwrap() = Placement {
            anchor: Some(origin),
            last: Some(fleet_core::script::Position::try_new(9.0, 64.0, 0.5).unwrap()),
            arriving: Arriving::Placed,
        };
        for input in [Input::Key(Key::Forward), Input::Mouse(MouseButton::Left)] {
            assert_eq!(
                script::act(app.world_mut(), bot, GameAction::Press(input)),
                Ok(())
            );
        }

        app.world_mut().run_schedule(GameTick);

        let seen = probed.lock().unwrap();
        seen.clone()
    }

    /// The leash lets go of the keys before azalea's physics read them, and
    /// the mining guard takes away what azalea would mine before azalea's
    /// mining runs, **in the same game tick**. Were either of fleet-mc's
    /// systems to run after azalea's, a probe would see the bot still
    /// walking, or the floor still queued and being mined: one more tick of
    /// walking past the leash, one more tick of mining the floor.
    #[test]
    fn the_leash_and_the_guards_act_before_azaleas_physics_and_mining_in_the_same_tick() {
        let probed = probed_tick();

        assert_eq!(
            probed,
            Probed {
                walking: vec![WalkDirection::None],
                mining: vec![(false, false)],
            }
        );
    }

    // --- What each direction key gives, the vanilla way round (P17.15) ---

    use azalea::entity::{LookDirection, input_vector};

    /// What azalea's own movement makes of a direction key a script holds,
    /// for a bot that looks along yaw 0 (south, +z), as the acceleration of
    /// its first game tick on the ground. azalea's `tick_controls` turns
    /// the key state into a move vector in the session's real App; azalea's
    /// `local_player_ai_step` scales that by 0.98 (`modify_input`), and its
    /// `input_vector` turns it by the look, at 0.1, a player's speed on the
    /// ground.
    fn first_step(held: Key) -> Vec3 {
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), |_| {});
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                Position::new(Vec3::new(0.5, 64.0, 0.5)),
                ClientMovementState::default(),
                Jumping(false),
                Inventory::default(),
            ))
            .id();
        assert_eq!(
            script::act(app.world_mut(), bot, GameAction::Press(Input::Key(held))),
            Ok(())
        );

        app.world_mut().run_schedule(GameTick);

        let moving = app
            .world()
            .get::<ClientMovementState>(bot)
            .unwrap()
            .move_vector;
        input_vector(
            LookDirection::new(0.0, 0.0),
            0.1,
            Vec3::new(f64::from(moving.x) * 0.98, 0.0, f64::from(moving.y) * 0.98),
        )
    }

    /// azalea 0.16.0 had left and right swapped, so a bot holding `left`
    /// walked right; 0.17.0 has them the vanilla way round (its changelog),
    /// and so does fleet-mc's key state. Looking south (yaw 0), `left`
    /// leads toward +x (east) and `right` toward −x, 0.098 blocks in the
    /// first tick on the ground. The input packet's flags said the
    /// keyboard's keys in both versions: only where the bot goes changed,
    /// which `slow_walking_scenario`'s strafe measures on a real server.
    #[rstest::rstest]
    #[case::forward(Key::Forward, Vec3::new(0.0, 0.0, 0.098))]
    #[case::back(Key::Back, Vec3::new(0.0, 0.0, -0.098))]
    #[case::left_toward_plus_x(Key::Left, Vec3::new(0.098, 0.0, 0.0))]
    #[case::right_toward_minus_x(Key::Right, Vec3::new(-0.098, 0.0, 0.0))]
    fn at_yaw_0_each_direction_key_leads_where_a_vanilla_clients_does(
        #[case] held: Key,
        #[case] toward: Vec3,
    ) {
        let step = first_step(held);

        assert!(
            step.distance_squared_to(toward) < 1e-12,
            "{held:?} leads to {step:?}, not {toward:?}"
        );
    }

    // --- No glide from a script's jump (P17.15) ---

    use azalea::core::entity_id::MinecraftEntityId;
    use azalea::entity::metadata::FallFlying;
    use azalea::entity::{EntityBundle, Physics, PlayerAbilities};
    use azalea::movement::LastSentInput;
    use azalea::protocol::packets::game::{ServerboundGamePacket, s_player_command};
    use azalea::registry::builtin::{EntityKind, ItemKind};
    use azalea::registry::item::ItemStack;
    use azalea::registry::item::components::EquipmentSlot;
    use azalea::world::WorldName;

    /// The chest's armour slot in a player's inventory menu.
    const CHEST: usize = 6;

    /// Where the bot is, as azalea's physics have it.
    #[derive(Debug, Clone, Copy)]
    enum Footing {
        Ground,
        Air,
        /// Off the ground, in lava.
        Lava,
    }

    /// What azalea did in one game tick of the session's real App, for a
    /// bot with an elytra on whose script pressed its jump key where
    /// `footing` says: whether it glides and whether its jump is down, and
    /// the player commands it sent. Everything azalea's glide start reads
    /// is there, as azalea gives a joined bot: no glide yet, nothing sent
    /// since, no flying, no effect, no climbable, out of the water.
    fn a_jump_with_an_elytra_on(footing: Footing) -> (bool, bool, Vec<s_player_command::Action>) {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&commands);
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), move |app| {
            app.add_observer(move |packet: On<SendGamePacketEvent>| {
                if let ServerboundGamePacket::PlayerCommand(command) = &packet.event().packet {
                    seen.lock().unwrap().push(command.action);
                }
            });
        });
        let mut inventory = Inventory::default();
        *inventory.inventory_menu.slot_mut(CHEST).unwrap() = ItemStack::new(ItemKind::Elytra, 1);
        assert!(
            inventory
                .get_equipment(EquipmentSlot::Chest)
                .is_some_and(|worn| worn.kind() == ItemKind::Elytra)
        );
        let bot = app
            .world_mut()
            .spawn((
                EntityBundle::new(
                    uuid::Uuid::nil(),
                    MinecraftEntityId(1),
                    Vec3::new(0.5, 94.0, 0.5),
                    EntityKind::Player,
                    WorldName::new("minecraft:overworld"),
                ),
                LocalEntity,
                HasClientLoaded,
                ClientMovementState::default(),
                LastSentInput::default(),
                FallFlying(false),
                PlayerAbilities::default(),
                inventory,
            ))
            .id();
        let mut physics = app.world_mut().get_mut::<Physics>(bot).unwrap();
        physics.set_on_ground(matches!(footing, Footing::Ground));
        if matches!(footing, Footing::Lava) {
            physics.lava_fluid_height = 0.4;
        }
        assert_eq!(
            script::act(
                app.world_mut(),
                bot,
                GameAction::Press(Input::Key(Key::Jump))
            ),
            Ok(())
        );

        app.world_mut().run_schedule(GameTick);

        let gliding = **app.world().get::<FallFlying>(bot).unwrap();
        let jumping = **app.world().get::<Jumping>(bot).unwrap();
        let sent = commands.lock().unwrap().clone();
        (gliding, jumping, sent)
    }

    /// azalea starts a glide at a jump key that goes down in the air with
    /// an elytra on, and a glide reads no key, so the leash couldn't end
    /// it. A script's jump pressed in the air starts none: azalea's glide
    /// start, in its own system set, sees no jump, and nothing is sent.
    #[test]
    fn a_scripts_jump_pressed_in_the_air_starts_no_glide() {
        let (gliding, jumping, sent) = a_jump_with_an_elytra_on(Footing::Air);

        assert!(!gliding, "azalea started a glide");
        assert!(!jumping);
        assert_eq!(sent, []);
    }

    /// The same press on the ground is a jump, as before; azalea's glide
    /// needs the bot in the air.
    #[test]
    fn a_scripts_jump_pressed_on_the_ground_jumps_and_starts_no_glide() {
        let (gliding, jumping, sent) = a_jump_with_an_elytra_on(Footing::Ground);

        assert!(!gliding);
        assert!(jumping);
        assert_eq!(sent, []);
    }

    /// In lava the press reaches azalea at once, so the jump swims the bot
    /// up; azalea's glide check leaves out a bot in water but not one in
    /// lava, and it's held off there (`riding::glide`). The bot jumps,
    /// starts no glide, and nothing is sent for one.
    #[test]
    fn a_scripts_jump_pressed_in_lava_jumps_and_starts_no_glide() {
        let (gliding, jumping, sent) = a_jump_with_an_elytra_on(Footing::Lava);

        assert!(!gliding, "azalea started a glide");
        assert!(jumping, "the jump didn't reach azalea");
        assert_eq!(sent, []);
    }

    // --- The bot's event channel (found in CI on Linux, group D) ---

    #[test]
    fn the_bot_has_its_event_channel_as_soon_as_azalea_spawns_it() {
        let (mut app, _receiver) = listening_app();

        let bot = app.world_mut().spawn(LocalEntity).id();

        assert!(app.world().get::<LocalPlayerEvents>(bot).is_some());
    }

    #[test]
    fn a_second_local_entity_gets_no_event_channel() {
        let (mut app, _receiver) = listening_app();
        let bot = app.world_mut().spawn(LocalEntity).id();

        let second = app.world_mut().spawn(LocalEntity).id();

        assert!(app.world().get::<LocalPlayerEvents>(bot).is_some());
        assert!(app.world().get::<LocalPlayerEvents>(second).is_none());
    }

    #[test]
    fn the_channel_closes_with_the_bots_entity() {
        let (mut app, mut receiver) = listening_app();
        let bot = app.world_mut().spawn(LocalEntity).id();
        assert!(app.world().get::<LocalPlayerEvents>(bot).is_some());

        app.world_mut().despawn(bot);

        assert_eq!(receiver.try_recv().err(), Some(TryRecvError::Disconnected));
    }

    #[test]
    fn a_connect_failure_in_the_frame_that_spawned_the_bot_reaches_the_session() {
        let (mut app, mut receiver) = listening_app();
        let bot = app.world_mut().spawn(LocalEntity).id();
        app.world_mut().write_message(ConnectionFailedEvent {
            entity: bot,
            error: Arc::new(ConnectionError::Io(io::Error::from(
                io::ErrorKind::ConnectionRefused,
            ))),
        });

        app.update();

        let mut sent = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            sent.push(event);
        }
        assert!(
            sent.iter()
                .any(|event| matches!(event, Event::ConnectionFailed(_))),
            "{sent:?}"
        );
    }

    // --- A swing is 26.4's `ServerboundPunch` (P17.11) ---

    use azalea::Client;
    use azalea::buf::Ctx;
    use azalea::packet::game::SendGamePacketEvent;
    use azalea::protocol::write::serialize_packet;

    /// The bytes of 26.4's `ServerboundPunch`: its packet ID alone.
    const PUNCH: [u8; 1] = [0x2e];

    /// The bytes of every game packet the session's real App sends for
    /// `act`, through azalea's own observers, with a bot as azalea spawns it
    /// and the World as azalea's runner holds it. azalea's swing observer
    /// sends through `Commands`, which the World applies at its next flush:
    /// in a session, the runner's next schedule run.
    fn sent_while(act: impl FnOnce(&Client)) -> Vec<Vec<u8>> {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&sent);
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), move |app| {
            app.add_observer(move |packet: On<SendGamePacketEvent>| {
                let bytes = serialize_packet(Ctx::default(), &packet.event().packet).unwrap();
                seen.lock().unwrap().push(bytes.into_vec());
            });
        });
        let bot = app.world_mut().spawn(LocalEntity).id();
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());

        let client = Client::new(bot, ecs);

        act(&client);
        client.ecs.write().flush();

        sent.lock().unwrap().clone()
    }

    /// The `afk` preset's swing (ADR-0010) reaches a 26.4 server as a
    /// `ServerboundPunch`, and as nothing else.
    #[test]
    fn a_swing_sends_26_4s_punch_and_nothing_else() {
        let sent = sent_while(|client| {
            assert_eq!(actions::perform(client, GameAction::SwingArm), Ok(()));
        });

        assert_eq!(sent, [PUNCH]);
    }

    /// A script's left click with nothing under the crosshair is a
    /// `ServerboundPunch`, and nothing else.
    #[test]
    fn a_scripts_left_click_on_air_sends_26_4s_punch_and_nothing_else() {
        let sent = sent_while(|client| {
            let click = GameAction::Tap(Input::Mouse(MouseButton::Left));
            assert_eq!(script::perform(client, click), Ok(()));
        });

        assert_eq!(sent, [PUNCH]);
    }

    // --- A `Dead` re-inserted in the Respawn's frame (ADR-0020, S27) ---

    use core::time::Duration;

    use azalea::ecs::entity::Entity;
    use azalea::entity::metadata::Health;
    use azalea::entity::{Dead, HasClientLoaded};
    use fleet_core::mc::{SessionEvent, SessionEvents as _};

    use crate::actions;
    use crate::events::{EventSink, McEvents};

    /// The session's real App on a bridge the test reads, its bot joined,
    /// loaded and at full health.
    struct Scene {
        app: App,
        bot: Entity,
        sink: EventSink,
        events: McEvents,
        channel: mpsc::UnboundedReceiver<Event>,
    }

    impl Scene {
        async fn joined() -> Self {
            let (sink, mut events) = crate::events::bridge(
                "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
                core::num::NonZeroUsize::new(8).unwrap(),
                Arc::default(),
                stamps(),
            );
            let (sender, channel) = event_channel();
            let mut app = build_app(
                stamps(),
                sender,
                signing(),
                RespawnWatchPlugin(sink.control()),
                |_| {},
            );
            let bot = app
                .world_mut()
                .spawn((LocalEntity, Health(20.0), HasClientLoaded))
                .id();
            sink.forward(&Event::Spawn);
            assert_eq!(events.next().await, Some(SessionEvent::Joined));
            Self {
                app,
                bot,
                sink,
                events,
                channel,
            }
        }

        /// Sets the bot's health, as a `SetHealth` packet does: a change
        /// even to the same value.
        fn health(&mut self, health: f32) {
            *self.app.world_mut().get_mut::<Health>(self.bot).unwrap() = Health(health);
        }

        /// What azalea's Respawn handler does to the bot's entity.
        fn respawn_packet(&mut self) {
            self.app
                .world_mut()
                .entity_mut(self.bot)
                .remove::<(Dead, HasClientLoaded)>();
        }

        /// The next load, as `player_loaded_packet` does it in `GameTick`.
        fn load(&mut self) {
            self.app
                .world_mut()
                .entity_mut(self.bot)
                .insert(HasClientLoaded);
        }

        /// Hands what azalea sent on the bot's channel to the bridge, as the
        /// session loop does.
        fn forward(&mut self) {
            while let Ok(event) = self.channel.try_recv() {
                self.sink.forward(&event);
            }
        }

        /// The respawn job's call (`connector::session`), with the bot's
        /// state as the job sees it.
        fn ask(&self) {
            self.sink
                .control()
                .respawn_asked(actions::loaded_in(self.app.world(), self.bot));
        }

        fn dead(&self) -> bool {
            self.app.world().get::<Dead>(self.bot).is_some()
        }

        /// The session events queued now.
        async fn queued(&mut self) -> Vec<SessionEvent> {
            let mut queued = Vec::new();
            while let Ok(Some(event)) =
                tokio::time::timeout(Duration::from_millis(50), self.events.next()).await
            {
                queued.push(event);
            }
            queued
        }

        /// The bot died, the actor read it and asked for the respawn; then
        /// the Respawn came in the same frame as the old life's health 0,
        /// so azalea's `add_dead` put `Dead` back after the handler removed
        /// it; then the next load. Returns what was queued in that frame
        /// and at the load, and after the frame's channel, handed over last.
        async fn respawned_with_a_stale_dead(&mut self) -> [Vec<SessionEvent>; 3] {
            self.health(0.0);
            self.app.update();
            self.forward();
            assert_eq!(self.queued().await, [SessionEvent::Died]);
            self.ask();

            self.health(0.0);
            self.respawn_packet();
            self.app.update();
            let in_the_frame = self.queued().await;
            assert!(self.dead(), "add_dead put Dead back");
            self.health(20.0);
            self.app.update();
            self.load();
            let at_the_load = self.queued().await;
            self.forward();
            let after = self.queued().await;
            [in_the_frame, at_the_load, after]
        }
    }

    /// A `Dead` re-inserted in the Respawn's frame and never removed again
    /// doesn't hide the respawn: it's confirmed once, at the next load, and
    /// the old life's second death report adds nothing, even when azalea's
    /// channel is read after the load (PR #65's review; ADR-0020, S27).
    #[tokio::test]
    async fn a_dead_put_back_in_the_respawns_frame_still_confirms_the_respawn_once() {
        let mut scene = Scene::joined().await;

        let [in_the_frame, at_the_load, after] = scene.respawned_with_a_stale_dead().await;

        assert_eq!(in_the_frame, []);
        assert_eq!(at_the_load, [SessionEvent::Respawned]);
        assert_eq!(after, [], "the old life's death report");
    }

    /// The next death, with the stale `Dead` still there, is reported once,
    /// and its respawn waits for its own Respawn and load (ADR-0020, S27).
    #[tokio::test]
    async fn the_next_death_after_a_stale_dead_is_reported_and_waits_for_its_own_respawn() {
        let mut scene = Scene::joined().await;
        scene.respawned_with_a_stale_dead().await;

        scene.health(0.0);
        scene.app.update();
        scene.forward();
        let died = scene.queued().await;
        scene.ask();
        let asked = scene.queued().await;
        scene.respawn_packet();
        scene.health(20.0);
        scene.app.update();
        scene.load();
        let loaded = scene.queued().await;

        assert_eq!(died, [SessionEvent::Died]);
        assert_eq!(asked, [], "loaded, but no Respawn since this death");
        assert_eq!(loaded, [SessionEvent::Respawned]);
    }
}
