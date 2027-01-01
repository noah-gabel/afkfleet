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
use tracing::{Span, warn};

use crate::events::{LivenessStamps, PacketLivenessPlugin, RespawnWatchPlugin, UnreadKickPlugin};
use crate::hud::{self, HudPlugin};
use crate::live::{self, LivePlugin};
use crate::menu::{self, MenuPlugin};
use crate::riding::RidingPlugin;
use crate::script::ScriptPlugin;
use crate::signing::SigningPlugin;
use crate::unread::{UnreadLogPlugin, UnreadPlugin};
use crate::view::ViewPlugin;

/// The channel azalea's `LocalPlayerEvents` sends a session's events on. The
/// session loop drains it into the bounded bridge at once.
#[expect(
    clippy::disallowed_methods,
    reason = "azalea's LocalPlayerEvents takes an unbounded sender; the session loop drains it into the bounded bridge at once (ADR-0011, approved)"
)]
pub(crate) fn event_channel() -> (mpsc::UnboundedSender<Event>, mpsc::UnboundedReceiver<Event>) {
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
    let kicks = UnreadKickPlugin(respawns.0.clone());
    let unread_log = UnreadLogPlugin {
        control: respawns.0.clone(),
        span: Span::current(),
    };
    let view = ViewPlugin {
        bot_id: respawns.0.bot_id(),
        span: Span::current(),
    };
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
        // Which packets azalea couldn't read (ADR-0062).
        UnreadPlugin { placed },
        kicks,
        unread_log,
        // What azalea lacks for a bot in a minecart (ADR-0026).
        RidingPlugin,
        script,
        menus,
        // What a page shows of the bot while someone looks (ADR-0063).
        LivePlugin,
        // The server's sidebar, as a player sees it (Plan.md P18.11).
        HudPlugin,
        // Its world as pictures, while someone watches (ADR-0076).
        view,
    ));
    give_events_to_the_bot(&mut app, events);
    extra(&mut app);
    single_threaded(&mut app, executor);
    app
}

/// Whether the place among the frame's packets matters of one with this name
/// that azalea couldn't read: to the bot's screens, to its live facts, or to
/// its sidebar.
pub(crate) fn placed(name: Option<&str>) -> bool {
    menu::placed(name) || live::placed(name) || hud::placed(name)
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
pub(crate) use self::tests::session_app;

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

    /// The App of a session that plays nowhere, for the tests of what runs in it.
    pub(crate) fn session_app() -> App {
        build_app(stamps(), event_channel().0, signing(), respawns(), |_| {})
    }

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

    /// Where each of an App's schedules ran a system: its label and the
    /// thread.
    type Threads = Arc<Mutex<HashSet<(InternedScheduleLabel, std::thread::ThreadId)>>>;

    /// The tests above hand `build_app_on` an executor of their own, so they
    /// show that every schedule gets whatever executor it's handed. This
    /// one holds the executor `build_app` itself gives: every system of
    /// every schedule runs on the thread that runs the schedule, the App's
    /// own (ADR-0008 §3). Bevy 0.20 has no getter for a schedule's executor,
    /// so a probe in each schedule says where it ran: Bevy's multi-threaded
    /// executor (this build has its `multi_threaded` feature) runs a system
    /// on its process-wide pool, which every session's App would share.
    #[test]
    fn build_apps_own_executor_runs_every_schedule_on_the_apps_own_thread() {
        let threads = Threads::default();
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), |app| {
            for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
                let label = schedule.label();
                let threads = Arc::clone(&threads);
                schedule.add_systems(move || {
                    threads
                        .lock()
                        .unwrap()
                        .insert((label, std::thread::current().id()));
                });
            }
        });

        let every = run_every_schedule(&mut app);

        let here = std::thread::current().id();
        assert_ne!(every.len(), 0);
        assert_eq!(
            *threads.lock().unwrap(),
            every.iter().map(|&label| (label, here)).collect()
        );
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
    fn azaleas_bot_plugins_the_liveness_and_the_unread_plugin_are_added() {
        let app = app();

        assert!(app.is_plugin_added::<azalea::bot::BotPlugin>());
        assert!(app.is_plugin_added::<PacketLivenessPlugin>());
        assert!(app.is_plugin_added::<UnreadPlugin>());
        assert!(app.is_plugin_added::<UnreadKickPlugin>());
        assert!(app.is_plugin_added::<UnreadLogPlugin>());
    }

    /// The sidebar's own tests add its plugin themselves.
    #[test]
    fn the_sessions_app_keeps_the_sidebar_its_server_shows() {
        use azalea::chat::FormattedText;
        use azalea::core::objectives::ObjectiveCriteria;
        use azalea::protocol::common::number_formatting::NumberFormat;
        use azalea::protocol::packets::game::c_set_display_objective::DisplaySlot;
        use azalea::protocol::packets::game::{
            ClientboundGamePacket, ClientboundSetDisplayObjective, ClientboundSetObjective,
            ClientboundSetScore, c_set_objective,
        };
        use fleet_core::hud::SidebarLine;

        /// A bot's profile, whose type fleet-mc doesn't name.
        fn any<T: Default>() -> T {
            T::default()
        }
        let mut app = app();
        let profile = azalea::player::GameProfileComponent(any());
        let bot = (app
            .world_mut()
            .spawn((LocalEntity, profile, azalea::InGameState)))
        .id();
        let objective_name = "hud".to_owned();

        for packet in [
            ClientboundGamePacket::SetObjective(ClientboundSetObjective {
                objective_name: objective_name.clone(),
                method: c_set_objective::Method::Add {
                    display_name: FormattedText::from("Lobby"),
                    render_type: ObjectiveCriteria::Integer,
                    number_format: Some(NumberFormat::Blank),
                },
            }),
            ClientboundGamePacket::SetDisplayObjective(ClientboundSetDisplayObjective {
                slot: DisplaySlot::Sidebar,
                objective_name: objective_name.clone(),
            }),
            ClientboundGamePacket::SetScore(ClientboundSetScore {
                owner: "Money 5M".to_owned(),
                objective_name,
                score: 1,
                display: None,
                number_format: None,
            }),
        ] {
            crate::testing::receive(&mut app, bot, packet);
        }
        app.update();

        let seen = hud::read(app.world(), bot).lines();
        assert!(
            matches!(
                seen.as_deref(),
                Some([SidebarLine::Shown { text, .. }]) if text.as_str() == "Money 5M"
            ),
            "{seen:?}"
        );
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

    // --- A batch of shift-clicks before the tick's readers of the inventory
    // (Plan.md P17.25; ADR-0058, S4) ---

    use azalea::interact::handle_start_use_item_queued;
    use azalea::mining::handle_mining_queued;
    use azalea::packet::game::{ReceiveGamePacketEvent, process_packet};
    use azalea::protocol::packets::game::{
        ClientboundContainerSetContent, ClientboundGamePacket, ClientboundOpenScreen,
    };
    use azalea::registry::builtin::MenuKind;
    use azalea::{FormattedText, InGameState};
    use fleet_core::mc::MenuCommand;
    use fleet_core::script::menu::{MenuAction, PerTick, ShiftBatch};
    use fleet_testkit::stopwatch::ManualStopwatch;

    /// The pairs of the game tick's systems that touch the same data in an
    /// order nobody declared, by their names, once Bevy adds no sync point
    /// of its own: it puts one behind a system with commands, and what runs
    /// before and after that one looks ordered, until either side has no
    /// commands any more.
    fn undeclared_pairs() -> Vec<String> {
        fleet_testkit::log_capture::install().unwrap();
        let mut app = app();
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        let tick = schedules.get_mut(GameTick).unwrap();
        let mut settings = tick.get_build_settings();
        settings.auto_insert_apply_deferred = false;
        tick.set_build_settings(settings);

        app.world_mut().run_schedule(GameTick);

        let pairs = core::cell::RefCell::new(Vec::new());
        let _ = fleet_testkit::log_capture::find(|line| {
            if line.contains("indeterminate execution order") {
                pairs.borrow_mut().extend(
                    line.lines()
                        .filter_map(|line| line.strip_prefix(" -- "))
                        .map(str::to_owned),
                );
            }
            false
        });
        pairs.into_inner()
    }

    /// Every system of the game tick has its place among azalea's and among
    /// fleet-mc's own by a declaration, never by a sync point Bevy happened
    /// to add: the script's `guard_mining` and `hold_right` read the held
    /// item after `menu`'s `pace` moved a batch's group.
    #[test]
    fn no_place_among_azaleas_systems_hangs_on_a_sync_point_bevy_adds() {
        assert_eq!(undeclared_pairs(), Vec::<String>::new());
    }

    /// Where a probe stands in the game tick.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum At {
        /// In azalea's `MiningSystems`, which reads the held tool.
        Mining,
        /// Where azalea's `ensure_has_sent_carried_item` stands, which sends
        /// the held slot.
        HeldSlot,
        /// Where azalea's `collect_equipment_changes` stands, which applies
        /// what the held and worn items change.
        Equipment,
        /// In azalea's `PhysicsSystems`, which read the worn elytra.
        Physics,
    }

    /// What a probe saw of a batch's group in its tick: whether the slot it
    /// moves is empty, and how many packets the bot had sent since.
    type GroupSeen = Arc<Mutex<Vec<(At, bool, usize)>>>;

    /// A probe at `at`, for a batch whose next group moves slot 28.
    fn group_probe(
        at: At,
        seen: &GroupSeen,
        sent: &Kept<ServerboundGamePacket>,
    ) -> impl FnMut(Query<&Inventory, With<LocalEntity>>) + use<> {
        let (seen, sent) = (Arc::clone(seen), Arc::clone(sent));
        move |bots: Query<&Inventory, With<LocalEntity>>| {
            let sent = sent.lock().unwrap().len();
            for inventory in &bots {
                let moved = inventory.menu().slot(28_usize).unwrap().is_empty();
                seen.lock().unwrap().push((at, moved, sent));
            }
        }
    }

    /// A later group of a batch goes out where its first did: before the
    /// tick, as the job that sent the first ran before one. So in the
    /// session's real App every system of azalea's that reads the inventory
    /// in a game tick reads it as the group left it, **in the same tick**,
    /// and the group and its barrier are out before what those send.
    #[test]
    fn a_batchs_group_goes_out_before_azalea_reads_the_inventory_in_the_same_tick() {
        let seen = GroupSeen::default();
        let sent = Kept::<ServerboundGamePacket>::default();
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), |app| {
            app.add_systems(
                GameTick,
                (
                    group_probe(At::Mining, &seen, &sent).in_set(MiningSystems),
                    group_probe(At::HeldSlot, &seen, &sent).after(handle_mining_queued),
                    group_probe(At::Equipment, &seen, &sent)
                        .after(handle_start_use_item_queued)
                        .before(ai_step),
                    group_probe(At::Physics, &seen, &sent).in_set(PhysicsSystems),
                ),
            );
            let sent = Arc::clone(&sent);
            app.add_observer(move |packet: On<SendGamePacketEvent>| {
                sent.lock().unwrap().push(packet.event().packet.clone());
            });
        });
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                Inventory::default(),
                PlayerAbilities::default(),
                InGameState,
            ))
            .id();
        let clock = ManualStopwatch::standing();
        crate::menu::set_clock(app.world_mut(), bot, clock.clone());
        // A chest of three rows whose first two slots of the bot's hold dirt.
        let mut items = vec![ItemStack::Empty; 63];
        items[27..29].fill(ItemStack::new(ItemKind::Dirt, 64));
        for packet in [
            ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
                container_id: 1,
                menu_type: MenuKind::Generic9x3,
                title: FormattedText::from("Chest"),
            }),
            ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
                container_id: 1,
                state_id: 1,
                items,
                carried_item: ItemStack::Empty,
            }),
        ] {
            process_packet(app.world_mut(), bot, &packet);
            app.world_mut().write_message(ReceiveGamePacketEvent {
                entity: bot,
                packet: Arc::new(packet),
            });
        }
        app.update();
        let screen = crate::menu::view(app.world(), bot).screen.unwrap();
        let batch = ShiftBatch::on(&screen, 27, Some(PerTick::MIN)).unwrap();
        crate::menu::perform(
            app.world_mut(),
            bot,
            MenuCommand::Act(MenuAction::ShiftBatch(Box::new(batch))),
        )
        .unwrap();
        clock.advance(core::time::Duration::from_millis(50));
        sent.lock().unwrap().clear();

        app.world_mut().run_schedule(GameTick);

        let seen = seen.lock().unwrap();
        for at in [At::Mining, At::HeldSlot, At::Equipment, At::Physics] {
            let here: Vec<(bool, usize)> = seen
                .iter()
                .filter(|(probe, ..)| *probe == at)
                .map(|(_, moved, sent)| (*moved, *sent))
                .collect();
            // The group's one move, the batch's last, and the barrier.
            assert_eq!(here, [(true, 2)], "{at:?}");
        }
    }

    // --- The slot in the hand ahead of what the tick does with it (P18.28) ---

    use azalea::JoinedClientBundle;
    use azalea::core::game_type::GameMode;
    use azalea::entity::InLoadedChunk;
    use azalea::interact::StartUseItemQueued;
    use azalea::protocol::packets::game::ClientboundSetHeldSlot;
    use azalea::protocol::packets::game::s_interact::InteractionHand;
    use azalea::protocol::packets::game::s_player_action;

    /// What a server hears of the bot's hand in a game tick.
    #[derive(Debug, Clone, PartialEq)]
    enum OfTheHand {
        /// The bot's client has loaded.
        Loaded,
        /// The bot has this hotbar slot selected.
        Names(u16),
        /// It starts to mine a block.
        Mines,
        /// It uses the item it holds.
        Uses,
        /// It lets go of the use button.
        LetsGo,
    }

    /// A session's real App and its bot, on the ground in a loaded chunk, in
    /// survival, with what its server hears of its hand.
    struct HandScene {
        app: App,
        bot: Entity,
        heard: Kept<OfTheHand>,
        _world: Box<dyn core::any::Any>,
    }

    impl HandScene {
        fn new() -> Self {
            let heard = Kept::default();
            let (events, _) = event_channel();
            let mut app = build_app(stamps(), events, signing(), respawns(), |app| {
                let heard = Arc::clone(&heard);
                app.add_observer(move |packet: On<SendGamePacketEvent>| {
                    let of_the_hand = match &packet.event().packet {
                        ServerboundGamePacket::PlayerLoaded(_) => OfTheHand::Loaded,
                        ServerboundGamePacket::SetCarriedItem(named) => {
                            OfTheHand::Names(named.slot)
                        }
                        ServerboundGamePacket::PlayerAction(did)
                            if did.action == s_player_action::Action::StartDestroyBlock =>
                        {
                            OfTheHand::Mines
                        }
                        ServerboundGamePacket::PlayerAction(did)
                            if did.action == s_player_action::Action::ReleaseUseItem =>
                        {
                            OfTheHand::LetsGo
                        }
                        ServerboundGamePacket::UseItem(_) => OfTheHand::Uses,
                        _ => return,
                    };
                    heard.lock().unwrap().push(of_the_hand);
                });
            });
            let (bot, world) = a_bot_with_an_elytra_on(&mut app, Around::Stone);
            app.world_mut().entity_mut(bot).insert((
                JoinedClientBundle::default(),
                GameMode::Survival,
                InLoadedChunk,
            ));
            Self {
                app,
                bot,
                heard,
                _world: world,
            }
        }

        fn receives(&mut self, packet: ClientboundGamePacket) {
            process_packet(self.app.world_mut(), self.bot, &packet);
            crate::testing::receive(&mut self.app, self.bot, packet);
            self.app.update();
        }

        /// The server tells the bot's inventory: bread in the first hotbar
        /// slot.
        fn told_the_inventory(&mut self) {
            let mut items = vec![ItemStack::Empty; 46];
            items[36] = ItemStack::new(ItemKind::Bread, 5);
            self.receives(ClientboundGamePacket::ContainerSetContent(
                ClientboundContainerSetContent {
                    container_id: 0,
                    state_id: 1,
                    items,
                    carried_item: ItemStack::Empty,
                },
            ));
        }

        /// The bot is about to mine a block above its feet, as azalea has it
        /// between two game ticks.
        fn about_to_mine(&mut self) {
            self.app
                .world_mut()
                .entity_mut(self.bot)
                .insert(MiningQueued {
                    position: BlockPos::new(0, 71, 1),
                    direction: Face::Up,
                    force: true,
                });
        }

        fn about_to_use(&mut self) {
            self.app
                .world_mut()
                .entity_mut(self.bot)
                .insert(StartUseItemQueued {
                    hand: InteractionHand::MainHand,
                    force_block: None,
                });
        }

        fn selects(&mut self, slot: u8) {
            let mut inventory = self.app.world_mut().get_mut::<Inventory>(self.bot).unwrap();
            inventory.selected_hotbar_slot = slot;
        }

        /// What the server hears of the bot's hand in so many game ticks.
        fn hears(&mut self, ticks: usize) -> Vec<OfTheHand> {
            self.heard.lock().unwrap().clear();
            for _ in 0..ticks {
                self.app.world_mut().run_schedule(GameTick);
            }
            self.heard.lock().unwrap().clone()
        }
    }

    /// A server that made the bot's player anew doesn't say which hotbar slot
    /// it selected. The bot names its own in the tick in which its client has
    /// loaded: right behind that word, and ahead of everything the tick does
    /// with what's in the hand.
    #[test]
    fn a_slot_nobody_knows_is_named_behind_the_load_and_ahead_of_the_ticks_mining_and_use() {
        let mut scene = HandScene::new();
        let world = scene.app.world_mut();
        world.entity_mut(scene.bot).remove::<HasClientLoaded>();
        scene.told_the_inventory();
        scene.selects(4);
        // The left button is down, or the guards of mining would stop it.
        let left = GameAction::Press(Input::Mouse(MouseButton::Left));
        assert_eq!(script::act(scene.app.world_mut(), scene.bot, left), Ok(()));
        scene.about_to_mine();
        scene.about_to_use();

        let heard = scene.hears(1);

        assert_eq!(
            heard,
            [
                OfTheHand::Loaded,
                OfTheHand::Names(4),
                OfTheHand::Mines,
                OfTheHand::Uses
            ]
        );
    }

    /// The server judges the start of mining by the tool it has in the bot's
    /// hand, and places or uses what it has there. So a slot the bot selected
    /// since the last game tick is named ahead of both, and once, whether
    /// azalea or fleet-mc does it.
    #[rstest::rstest]
    #[case::a_selection_alone(false, false)]
    #[case::the_start_of_mining(true, false)]
    #[case::a_use(false, true)]
    #[case::both(true, true)]
    fn a_selected_slot_is_named_once_and_ahead_of_what_its_tick_does_with_it(
        #[case] mines: bool,
        #[case] uses: bool,
    ) {
        let mut scene = HandScene::new();
        scene.receives(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot {
            slot: 0,
        }));
        scene.told_the_inventory();
        let left = GameAction::Press(Input::Mouse(MouseButton::Left));
        assert_eq!(script::act(scene.app.world_mut(), scene.bot, left), Ok(()));
        let before = scene.hears(2);
        scene.selects(4);
        if mines {
            scene.about_to_mine();
        }
        if uses {
            scene.about_to_use();
        }

        let heard = scene.hears(3);

        assert_eq!(before, []);
        let mut expected = vec![OfTheHand::Names(4)];
        expected.extend(mines.then_some(OfTheHand::Mines));
        expected.extend(uses.then_some(OfTheHand::Uses));
        assert_eq!(heard, expected);
    }

    /// The bot holds the use button until its bread is eaten, and selects
    /// another slot: there's nothing to eat there, so the hold ends in the
    /// next game tick. The slot goes ahead of the release, as a vanilla client
    /// sends them: a server does the release with what the bot was using, and
    /// a bow would shoot.
    #[test]
    fn a_hold_that_ends_in_the_tick_lets_go_behind_the_selected_slot() {
        let mut scene = HandScene::new();
        scene.receives(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot {
            slot: 0,
        }));
        scene.told_the_inventory();
        let eats = GameAction::HoldUntilUsed;
        assert_eq!(script::act(scene.app.world_mut(), scene.bot, eats), Ok(()));
        let before = scene.hears(3);
        scene.selects(4);

        let heard = scene.hears(3);

        assert_eq!(before, [OfTheHand::Uses]);
        assert_eq!(heard, [OfTheHand::Names(4), OfTheHand::LetsGo]);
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

    // --- No glide from a step mode's jump (P17.20) ---

    use azalea::app::Main;
    use azalea::core::position::ChunkPos;
    use azalea::entity::metadata::PlayerMetadataBundle;
    use azalea::local_player::WorldHolder;
    use azalea::physics::ai_step;
    use azalea::physics::fluids::update_swimming;
    use azalea::physics::travel::travel;
    use azalea::registry::builtin::BlockKind;
    use azalea::registry::holder::Registries;
    use azalea::world::{Chunk, PartialWorld, Worlds};

    /// What the blocks around a step mode's bot are, at x 0, z 0: what
    /// azalea's own physics find it on, in or above. The bot stands at y 70.
    #[derive(Debug, Clone, Copy)]
    enum Around {
        /// Stone under its feet.
        Stone,
        /// Nothing: it falls.
        Nothing,
        /// Water from y 66 to 73, no floor: it floats.
        Water,
        /// Lava from y 66 to 73, no floor.
        Lava,
        /// Nothing, while the server has it as a passenger of a minecart the
        /// bot doesn't know yet, so no seat holds it: it falls.
        NothingWhileRiding,
    }

    /// Game ticks the bot spends where it is before its step mode jumps,
    /// so azalea's physics have found its footing.
    const SETTLE: usize = 3;
    /// Game ticks from the jump's on: a step mode's shortest interval, 250
    /// ms, is 5 of them.
    const FROM_THE_JUMP: usize = 6;

    /// What a step mode's `Jump` did in the session's real App, from the
    /// jump's game tick on.
    #[derive(Debug)]
    struct StepJump {
        /// Whether the bot glided after each game tick.
        gliding: Vec<bool>,
        /// The player commands it sent.
        commands: Vec<s_player_command::Action>,
        /// The jump flag of each input packet it sent: what the server
        /// heard of its jump key.
        jump_keys: Vec<bool>,
        /// The bot's upward velocity right before and right after azalea's
        /// `ai_step` in the jump's tick. A jump from the ground makes it 0.42,
        /// a swim adds 0.04, and in the air `ai_step` leaves it alone.
        velocity: [f64; 2],
    }

    impl StepJump {
        /// What azalea's `ai_step` added to the bot's upward velocity.
        fn rose(&self) -> f64 {
            self.velocity[1] - self.velocity[0]
        }
    }

    /// The upward velocity of a jump from the ground: vanilla's 0.42, an
    /// `f32` in azalea.
    const JUMP: f64 = 0.42_f32 as f64;
    /// What a swim up adds to it: vanilla's 0.04, an `f32` in azalea.
    const SWIM: f64 = 0.04_f32 as f64;

    /// What a test keeps of what the session's App did.
    type Kept<T> = Arc<Mutex<Vec<T>>>;

    /// Records, on `app`, every game packet the bot sends into `sent`, and
    /// the bot's upward velocity right before and right after azalea's
    /// `ai_step`, which jumps and swims, into `velocities`.
    fn record(app: &mut App, sent: Kept<ServerboundGamePacket>, velocities: &Kept<f64>) {
        app.add_observer(move |packet: On<SendGamePacketEvent>| {
            sent.lock().unwrap().push(packet.event().packet.clone());
        });
        let (before, after) = (Arc::clone(velocities), Arc::clone(velocities));
        app.add_systems(
            GameTick,
            (
                (move |bots: Query<&Physics, With<LocalEntity>>| {
                    before
                        .lock()
                        .unwrap()
                        .extend(bots.iter().map(|physics| physics.velocity.y));
                })
                .after(update_swimming)
                .before(ai_step),
                (move |bots: Query<&Physics, With<LocalEntity>>| {
                    after
                        .lock()
                        .unwrap()
                        .extend(bots.iter().map(|physics| physics.velocity.y));
                })
                .after(ai_step)
                .before(travel),
            ),
        );
    }

    /// Puts the blocks `around` names into the session's overworld, and a
    /// bot with an elytra on at x 0.5, y 70, z 0.5: what azalea's glide
    /// start reads of a joined bot, with no glide yet, nothing sent since,
    /// no flying and no effect. Returns the bot, and what keeps its world
    /// and its one chunk alive: azalea's `Worlds` and shared chunks hold
    /// them only weakly.
    fn a_bot_with_an_elytra_on(app: &mut App, around: Around) -> (Entity, Box<dyn core::any::Any>) {
        let overworld = WorldName::new("minecraft:overworld");
        let world = app.world_mut().resource_mut::<Worlds>().get_or_insert(
            overworld.clone(),
            384,
            -64,
            &Registries::default(),
        );
        let mut held = PartialWorld::default();
        held.chunks.set(
            &ChunkPos::new(0, 0),
            Some(Chunk::default()),
            &mut world.write().chunks,
        );
        let (block, from, to) = match around {
            Around::Stone => (BlockKind::Stone, 69, 69),
            Around::Water => (BlockKind::Water, 66, 73),
            Around::Lava => (BlockKind::Lava, 66, 73),
            Around::Nothing | Around::NothingWhileRiding => (BlockKind::Air, 69, 69),
        };
        for y in from..=to {
            assert!(
                held.chunks
                    .set_block_state(BlockPos::new(0, y, 0), block.into(), &world.read().chunks)
                    .is_some()
            );
        }
        let mut inventory = Inventory::default();
        *inventory.inventory_menu.slot_mut(CHEST).unwrap() = ItemStack::new(ItemKind::Elytra, 1);
        let bot = app
            .world_mut()
            .spawn((
                EntityBundle::new(
                    uuid::Uuid::nil(),
                    MinecraftEntityId(1),
                    Vec3::new(0.5, 70.0, 0.5),
                    EntityKind::Player,
                    overworld,
                ),
                // A player's metadata: what azalea's physics read of it
                // (sprinting, swimming, its pose, no glide yet), and the
                // marker azalea's `insert_bot` gives its `Bot` for, which
                // its `JumpEvent` needs.
                PlayerMetadataBundle::default(),
                LocalEntity,
                HasClientLoaded,
                ClientMovementState::default(),
                LastSentInput::default(),
                PlayerAbilities::default(),
                inventory,
            ))
            .id();
        app.world_mut()
            .entity_mut(bot)
            .insert(WorldHolder::new(bot, Arc::clone(&world)));
        if matches!(around, Around::NothingWhileRiding) {
            app.world_mut()
                .entity_mut(bot)
                .insert(crate::riding::Riding {
                    vehicle: MinecraftEntityId(2),
                });
        }
        (bot, Box::new((world, held)))
    }

    /// A step mode's `Jump` for a bot with an elytra on, where `around`
    /// puts it: the action through [`actions::perform`] on the session's
    /// real App, which writes azalea's `JumpEvent`; then frames as azalea's
    /// runner runs them, `Main` and a game tick each, with azalea's own
    /// physics on a chunk of real blocks.
    fn a_step_modes_jump_with_an_elytra_on(around: Around) -> StepJump {
        let sent = Kept::default();
        let velocities = Kept::default();
        let (events, _) = event_channel();
        let mut app = build_app(stamps(), events, signing(), respawns(), |app| {
            record(app, Arc::clone(&sent), &velocities);
        });
        let (bot, _world) = a_bot_with_an_elytra_on(&mut app, around);
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());
        let frame = || {
            let mut world = ecs.write();
            world.run_schedule(Main);
            world.run_schedule(GameTick);
        };
        for _ in 0..SETTLE {
            frame();
        }
        sent.lock().unwrap().clear();
        velocities.lock().unwrap().clear();
        let client = Client::new(bot, Arc::clone(&ecs));

        assert_eq!(actions::perform(&client, GameAction::Jump), Ok(()));
        let mut gliding = Vec::new();
        for _ in 0..FROM_THE_JUMP {
            frame();
            gliding.push(**ecs.read().get::<FallFlying>(bot).unwrap());
        }

        let sent = sent.lock().unwrap();
        let velocities = velocities.lock().unwrap();
        StepJump {
            gliding,
            commands: sent
                .iter()
                .filter_map(|packet| match packet {
                    ServerboundGamePacket::PlayerCommand(command) => Some(command.action),
                    _ => None,
                })
                .collect(),
            jump_keys: sent
                .iter()
                .filter_map(|packet| match packet {
                    ServerboundGamePacket::PlayerInput(input) => Some(input.jump),
                    _ => None,
                })
                .collect(),
            velocity: [velocities[0], velocities[1]],
        }
    }

    /// The case of the review (P17.20, round 5): a step mode that jumps
    /// every 250 ms, its bot wearing an elytra, jumps a second time while
    /// still in the air. azalea 0.17.0 starts a glide at a jump that goes
    /// down in the air, and a glide reads no key: the bot would fly along
    /// its look, away from its spot, and a step mode has no leash. The jump
    /// does what it did before the bump: nothing azalea's physics show, and
    /// the server hears the key go down and up again. No glide starts, over
    /// every tick that follows.
    #[test]
    fn a_step_modes_jump_in_the_air_starts_no_glide() {
        let jump = a_step_modes_jump_with_an_elytra_on(Around::Nothing);

        assert_eq!(jump.gliding, [false; FROM_THE_JUMP], "{jump:?}");
        assert_eq!(jump.commands, [], "{jump:?}");
        assert_eq!(jump.jump_keys, [true, false], "{jump:?}");
        assert_eq!(jump.rose(), 0.0, "{jump:?}");
    }

    /// On stone the same jump jumps, as before: azalea's `ai_step` gives
    /// the bot a jump's upward velocity, and no glide starts.
    #[test]
    fn a_step_modes_jump_on_the_ground_jumps_and_starts_no_glide() {
        let jump = a_step_modes_jump_with_an_elytra_on(Around::Stone);

        assert_eq!(jump.gliding, [false; FROM_THE_JUMP], "{jump:?}");
        assert_eq!(jump.commands, [], "{jump:?}");
        assert_eq!(jump.jump_keys, [true, false], "{jump:?}");
        assert_eq!(jump.velocity[1], JUMP, "{jump:?}");
    }

    /// In water, and in lava, the jump swims the bot up, as before: azalea
    /// leaves a bot in water out of its glide check, and fleet-mc holds the
    /// check off for one in lava whose jump is down (`riding::glide`).
    #[rstest::rstest]
    #[case::water(Around::Water)]
    #[case::lava(Around::Lava)]
    fn a_step_modes_jump_in_a_fluid_swims_up_and_starts_no_glide(#[case] around: Around) {
        let jump = a_step_modes_jump_with_an_elytra_on(around);

        assert_eq!(jump.gliding, [false; FROM_THE_JUMP], "{jump:?}");
        assert_eq!(jump.commands, [], "{jump:?}");
        assert_eq!(jump.jump_keys, [true, false], "{jump:?}");
        assert!((jump.rose() - SWIM).abs() < 1e-12, "{jump:?}");
    }

    /// A passenger's jump reaches azalea, where a script's waits for the
    /// ground (`script::tick`), and azalea's glide check doesn't ask about
    /// passengers: fleet-mc holds it off (`riding::glide`). No glide starts.
    #[test]
    fn a_step_modes_jump_as_a_passenger_starts_no_glide() {
        let jump = a_step_modes_jump_with_an_elytra_on(Around::NothingWhileRiding);

        assert_eq!(jump.gliding, [false; FROM_THE_JUMP], "{jump:?}");
        assert_eq!(jump.commands, [], "{jump:?}");
        assert_eq!(jump.jump_keys, [true, false], "{jump:?}");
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
    /// `act`, through azalea's own observers, with a bot that's in the game
    /// and the World as azalea's runner holds it.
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
        let bot = app.world_mut().spawn((LocalEntity, InGameState)).id();
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());

        let client = Client::new(bot, ecs);

        act(&client);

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
