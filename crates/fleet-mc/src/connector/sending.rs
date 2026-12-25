//! What a session sends in the game, each way it can, and that outside the
//! game state it sends nothing and says so (Plan.md P18.33).
//!
//! The calls go through the session's own handle and its host thread, onto the
//! session's real App: azalea's reader reads the server's packets, azalea's
//! handlers take them and azalea's sending writes the bot's, on a connection
//! to a peer on loopback that reads as a server does.

use core::any::Any;
use core::num::NonZeroUsize;
use core::time::Duration;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::app::Main;
use azalea::connection::RawConnection;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::core::tick::GameTick;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::Messages;
use azalea::ecs::observer::On;
use azalea::entity::metadata::{Health, PlayerMetadataBundle};
use azalea::entity::{EntityBundle, HasClientLoaded, LocalEntity};
use azalea::local_player::WorldHolder;
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::game::s_client_command::Action as ClientCommand;
use azalea::protocol::packets::game::{
    ClientboundGamePacket, ClientboundOpenScreen, ClientboundOpenSignEditor,
    ClientboundStartConfiguration, ServerboundGamePacket,
};
use azalea::registry::builtin::{EntityKind, MenuKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::world::{WorldName, Worlds};
use azalea::{BlockPos, Client, Event, FormattedText, InGameState, JoinedClientBundle, Vec3};
use fleet_core::mc::{MenuCommand, MenuError, SessionError, SessionHandle as _};
use fleet_core::mode::GameAction;
use fleet_core::script::menu::{MenuAction, Rename, SignAnswer};
use fleet_core::script::{Input, Key, MouseButton};
use fleet_testkit::log_capture;
use rstest::rstest;
use tokio::sync::{oneshot, watch};
use tracing::Level;

use super::app::{build_app, event_channel};
use super::driver::ClientSlot;
use super::session::{McSession, Parts};
use crate::command_tree::MessageCommands;
use crate::config::McConfig;
use crate::events::{EventSink, LivenessStamps, McEvents, RespawnWatchPlugin, bridge};
use crate::host::McHostPool;
use crate::script::Held;
use crate::signing::{SigningPlugin, SigningState};
use crate::testing::{Wire, sent};

const BOT: MinecraftEntityId = MinecraftEntityId(7);
const FEET: Vec3 = Vec3::new(2.5, 64.0, -1.5);
/// Where azalea writes a packet's line when it doesn't send it.
const AZALEAS_SENDING: &str = "azalea_client::plugins::packet::game::events";

/// A session's handle on its host thread, its real App, and its bot, which is
/// in the game and connected to a peer.
struct Scene {
    session: McSession,
    client: Client,
    bot: Entity,
    wire: Wire,
    /// Every game packet handed to azalea's sending.
    handed: Arc<Mutex<Vec<ServerboundGamePacket>>>,
    /// What lives as long as the session.
    _kept: Kept,
}

type Kept = (
    McHostPool,
    EventSink,
    McEvents,
    oneshot::Receiver<()>,
    watch::Sender<()>,
    Box<dyn Any>,
);

impl Scene {
    fn in_the_game() -> Self {
        let bot_id = "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap();
        let stamps = Arc::new(LivenessStamps::new(Instant::now()));
        let (sink, events) = bridge(
            bot_id,
            NonZeroUsize::new(16).unwrap(),
            Arc::default(),
            Arc::clone(&stamps),
        );
        sink.forward(&Event::Spawn);
        let control = sink.control();
        let (signing_tx, signing) = watch::channel(SigningState::new(false));
        let (commands_tx, commands) = watch::channel(MessageCommands::default());
        let handed = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&handed);
        let mut app = build_app(
            Arc::clone(&stamps),
            event_channel().0,
            SigningPlugin {
                online: false,
                state: Arc::new(signing_tx),
                commands: Arc::new(commands_tx),
            },
            RespawnWatchPlugin(control.clone()),
            move |app| {
                app.add_observer(move |packet: On<SendGamePacketEvent>| {
                    seen.lock().unwrap().push(packet.event().packet.clone());
                });
            },
        );
        let overworld = WorldName::new("minecraft:overworld");
        let world = app.world_mut().resource_mut::<Worlds>().get_or_insert(
            overworld.clone(),
            384,
            -64,
            &VANILLA_REGISTRIES,
        );
        let bot = app
            .world_mut()
            .spawn((
                EntityBundle::new(uuid::Uuid::nil(), BOT, FEET, EntityKind::Player, overworld),
                PlayerMetadataBundle::default(),
                LocalEntity,
                HasClientLoaded,
                GameMode::Survival,
                JoinedClientBundle::default(),
            ))
            .id();
        app.world_mut()
            .entity_mut(bot)
            .insert((WorldHolder::new(bot, Arc::clone(&world)), Health(20.0)));
        let wire = Wire::connect(app.world_mut(), bot);
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());
        let client = Client::new(bot, ecs);
        let slot = Arc::new(ClientSlot::default());
        slot.set(client.clone());
        let config = McConfig::default();
        let pool = McHostPool::new(&config);
        let (stop, stopped) = oneshot::channel();
        let (ended, driver_ended) = watch::channel(());
        let session = McSession::new(Parts {
            bot_id,
            host: pool.spawn(bot_id).unwrap(),
            slot,
            stamps,
            control,
            stop,
            driver_ended,
            app_exit_timeout: Duration::ZERO,
            signing,
            commands,
            chat_signing_timeout: config.chat_signing_timeout,
        });
        let mut scene = Self {
            session,
            client,
            bot,
            wire,
            handed,
            _kept: (pool, sink, events, stopped, ended, Box::new(world)),
        };
        scene.frames(3);
        scene.handed();
        scene.written();
        scene
    }

    /// Frames as azalea's runner runs them, each with a game tick.
    fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            let mut world = self.client.ecs.write();
            world.run_schedule(Main);
            world.run_schedule(GameTick);
        }
    }

    /// The server sends `packet`, and a frame reads it.
    fn receives(&mut self, packet: &ClientboundGamePacket) {
        self.client
            .ecs
            .write()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .push(sent(packet).into_boxed_slice());
        self.frames(1);
    }

    /// The server configures the bot anew, as a proxy does that moves it to
    /// another of its servers: azalea takes the bot out of the game state.
    fn is_configured_anew(&mut self) {
        self.receives(&ClientboundGamePacket::StartConfiguration(
            ClientboundStartConfiguration,
        ));
        assert!(self.client.component::<InGameState>().is_err());
    }

    /// What was handed to azalea's sending since the last call.
    fn handed(&self) -> Vec<ServerboundGamePacket> {
        core::mem::take(&mut *self.handed.lock().unwrap())
    }

    /// What the server got since the last call.
    fn written(&mut self) -> Vec<Vec<u8>> {
        let mut world = self.client.ecs.write();
        self.wire.written(&mut world, self.bot)
    }

    /// How many chat lines azalea still has to send.
    fn chat_queued(&self) -> usize {
        let world = self.client.ecs.read();
        world
            .resource::<Messages<azalea::client_chat::SendChatEvent>>()
            .len()
    }

    /// The server opens what `way` needs open.
    fn opens_for(&mut self, way: Way) {
        match way {
            Way::SignText => self.receives(&ClientboundGamePacket::OpenSignEditor(
                ClientboundOpenSignEditor {
                    pos: BlockPos::new(3, 64, -2),
                    slot: SignTextSlot::Front,
                },
            )),
            Way::AnvilName | Way::Close => {
                self.receives(&ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
                    container_id: 3,
                    menu_type: MenuKind::Anvil,
                    title: FormattedText::from("Anvil"),
                }));
            }
            _ => {}
        }
        self.handed();
        self.written();
    }
}

/// A way a session makes azalea send a packet.
#[derive(Debug, Clone, Copy)]
enum Way {
    ChatLine,
    Command,
    SignText,
    AnvilName,
    Close,
    Swing,
    LeftClick,
    Drop,
    DropStack,
    HotbarSlot,
    Respawn,
}

impl Way {
    /// What the call does, as the runtime asks for it: whatever the bot sees
    /// at the moment of the call is what a script saw before it.
    fn ask(self, scene: &Scene) -> Ask {
        let view = || crate::menu::view(&scene.client.ecs.read(), scene.bot);
        match self {
            Self::ChatLine => Ask::Chat("hello there"),
            Self::Command => Ask::Chat("/login a-password"),
            Self::SignText => Ask::Menu(MenuCommand::AnswerSign {
                editor: view().sign.expect("a sign editor is open"),
                answer: SignAnswer::Cancel,
            }),
            Self::AnvilName => {
                let screen = view().screen.expect("an anvil is open");
                let name = "Sword".parse::<fleet_core::chat::ChatMessage>().unwrap();
                let name = Rename::on(&screen, (&name).try_into().unwrap()).unwrap();
                Ask::Menu(MenuCommand::Act(MenuAction::Rename(name)))
            }
            Self::Close => Ask::Menu(MenuCommand::Close(
                view().screen.expect("an anvil is open").id(),
            )),
            Self::Swing => Ask::Action(GameAction::SwingArm),
            Self::LeftClick => Ask::Action(GameAction::Tap(Input::Mouse(MouseButton::Left))),
            Self::Drop => Ask::Action(GameAction::Tap(Input::Key(Key::Drop))),
            Self::DropStack => Ask::Action(GameAction::Tap(Input::Key(Key::DropStack))),
            Self::HotbarSlot => Ask::Action(GameAction::SelectHotbarSlot {
                slot: 4.try_into().unwrap(),
            }),
            Self::Respawn => Ask::Respawn,
        }
    }

    /// Whether `packet` is what the way sends.
    fn sends(self, packet: &ServerboundGamePacket) -> bool {
        use ServerboundGamePacket as P;
        match self {
            Self::ChatLine => matches!(packet, P::Chat(chat) if chat.message == "hello there"),
            Self::Command => {
                matches!(packet, P::ChatCommand(chat) if chat.command == "login a-password")
            }
            Self::SignText => matches!(packet, P::SignUpdate(_)),
            Self::AnvilName => matches!(packet, P::RenameItem(rename) if rename.name == "Sword"),
            Self::Close => matches!(packet, P::ContainerClose(_)),
            Self::Swing | Self::LeftClick => matches!(packet, P::Punch(_)),
            Self::Drop | Self::DropStack => matches!(packet, P::PlayerAction(_)),
            Self::HotbarSlot => matches!(packet, P::SetCarriedItem(held) if held.slot == 4),
            Self::Respawn => matches!(
                packet,
                P::ClientCommand(asked) if asked.action == ClientCommand::PerformRespawn
            ),
        }
    }
}

/// A call of the session's.
enum Ask {
    Chat(&'static str),
    Menu(MenuCommand),
    Action(GameAction),
    Respawn,
}

impl Ask {
    async fn of(self, session: &McSession) -> Result<(), SessionError> {
        match self {
            Self::Chat(text) => session.send_chat(text.parse().unwrap()).await,
            Self::Menu(command) => match session.menu(command).await {
                Ok(()) => Ok(()),
                Err(MenuError::Session(error)) => Err(error),
                Err(other) => panic!("{other:?}"),
            },
            Self::Action(action) => session.perform(action).await,
            Self::Respawn => session.respawn().await,
        }
    }
}

/// So the test below is about something: in the game each of them goes out.
#[rstest]
#[case::a_chat_line(Way::ChatLine)]
#[case::a_command(Way::Command)]
#[case::a_signs_text(Way::SignText)]
#[case::an_items_name_in_an_anvil(Way::AnvilName)]
#[case::a_close(Way::Close)]
#[case::a_swing(Way::Swing)]
#[case::a_left_click(Way::LeftClick)]
#[case::a_drop(Way::Drop)]
#[case::a_drop_of_the_stack(Way::DropStack)]
#[case::a_hotbar_slot(Way::HotbarSlot)]
#[case::a_respawn(Way::Respawn)]
#[tokio::test]
async fn in_the_game_each_way_sends_its_packet(#[case] way: Way) {
    let mut scene = Scene::in_the_game();
    scene.opens_for(way);

    let asked = way.ask(&scene).of(&scene.session).await;
    scene.frames(3);

    assert_eq!(asked, Ok(()));
    let handed = scene.handed();
    let sent = handed.iter().filter(|packet| way.sends(packet)).count();
    assert_eq!(sent, 1, "{handed:?}");
    assert_ne!(scene.written(), Vec::<Vec<u8>>::new());
}

/// While the server configures the bot anew, nothing of the game may go out,
/// and azalea would drop it with a line that quotes it: so each way is
/// refused as in no world, and nothing gets as far as azalea.
#[rstest]
#[case::a_chat_line(Way::ChatLine)]
#[case::a_command(Way::Command)]
#[case::a_signs_text(Way::SignText)]
#[case::an_items_name_in_an_anvil(Way::AnvilName)]
#[case::a_close(Way::Close)]
#[case::a_swing(Way::Swing)]
#[case::a_left_click(Way::LeftClick)]
#[case::a_drop(Way::Drop)]
#[case::a_drop_of_the_stack(Way::DropStack)]
#[case::a_hotbar_slot(Way::HotbarSlot)]
#[case::a_respawn(Way::Respawn)]
#[tokio::test]
async fn outside_the_game_state_each_way_is_refused_and_nothing_is_sent(#[case] way: Way) {
    log_capture::install().unwrap();
    let mut scene = Scene::in_the_game();
    scene.opens_for(way);
    let ask = way.ask(&scene);
    scene.is_configured_anew();
    scene.handed();
    scene.written();

    let asked = ask.of(&scene.session).await;
    let queued = scene.chat_queued();
    scene.frames(3);

    assert_eq!(asked, Err(SessionError::NotInWorld));
    assert_eq!(queued, 0, "azalea was handed a chat line");
    assert_eq!(scene.handed(), []);
    assert_eq!(scene.written(), Vec::<Vec<u8>>::new());
    assert_eq!(
        log_capture::count_at(AZALEAS_SENDING, Level::ERROR, ""),
        0,
        "azalea wrote a line about a packet it didn't send"
    );
}

/// Letting go outside the game state: the bot holds nothing afterwards, as
/// the runtime asked, and there's nothing the server would have to hear of
/// it.
#[rstest]
#[case::everything(GameAction::ReleaseAll)]
#[case::the_right_button(GameAction::Release(Input::Mouse(MouseButton::Right)))]
#[tokio::test]
async fn letting_go_outside_the_game_state_works_and_sends_nothing(#[case] action: GameAction) {
    log_capture::install().unwrap();
    let mut scene = Scene::in_the_game();
    let press = GameAction::Press(Input::Mouse(MouseButton::Right));
    scene.session.perform(press).await.unwrap();
    let held = |scene: &Scene| scene.client.component::<Held>().unwrap().right.is_some();
    assert!(held(&scene));
    scene.is_configured_anew();
    scene.handed();

    let let_go = scene.session.perform(action).await;
    scene.frames(3);

    assert_eq!(let_go, Ok(()));
    assert!(!held(&scene));
    assert_eq!(scene.handed(), []);
    assert_eq!(log_capture::count_at(AZALEAS_SENDING, Level::ERROR, ""), 0);
}

/// `Ok` means the line is on the bot's connection. azalea's own way only
/// queues it for the next frame, and a frame reads the server's packets
/// before it sends: a configuration that starts right then would have had
/// azalea print the line and drop it, reported as sent.
#[rstest]
#[case::a_chat_line(Way::ChatLine)]
#[case::a_command(Way::Command)]
#[case::a_swing(Way::Swing)]
#[tokio::test]
async fn a_line_right_before_a_configuration_is_on_the_wire_before_it(#[case] way: Way) {
    log_capture::install().unwrap();
    let mut scene = Scene::in_the_game();

    let asked = way.ask(&scene).of(&scene.session).await;
    let written = scene.written();
    scene.is_configured_anew();
    scene.frames(3);

    assert_eq!(asked, Ok(()));
    assert_eq!(written.len(), 1);
    let handed = scene.handed();
    let sent = handed.iter().filter(|packet| way.sends(packet)).count();
    assert_eq!(sent, 1, "sent once: {handed:?}");
    assert_eq!(log_capture::count_at(AZALEAS_SENDING, Level::ERROR, ""), 0);
}

/// A text the session refuses for a reason of its own, as one it can't sign:
/// nothing goes out, and the reason is what the caller hears.
#[test]
fn a_refused_text_isnt_sent_and_its_reason_comes_back() {
    let mut scene = Scene::in_the_game();

    let sent = crate::actions::chat(&scene.client, "hello there", || Err("unsigned"));
    scene.frames(3);

    assert_eq!(sent, Ok(Err("unsigned")));
    assert_eq!(scene.chat_queued(), 0);
    assert!(!(scene.handed().iter()).any(|packet| Way::ChatLine.sends(packet)));
}

/// Outside the game state that's what the caller hears, whatever else speaks
/// against the text: a server the bot has left says nothing about signing.
#[test]
fn outside_the_game_state_no_other_reason_is_asked_for() {
    let mut scene = Scene::in_the_game();
    scene.is_configured_anew();

    let sent = crate::actions::chat(&scene.client, "hello there", || Err("unsigned"));

    assert_eq!(sent, Err(SessionError::NotInWorld));
}

/// Back in the game, the bot sends again.
#[tokio::test]
async fn a_line_goes_out_again_once_the_configuration_is_over() {
    let mut scene = Scene::in_the_game();
    scene.is_configured_anew();
    let ask = || Way::ChatLine.ask(&scene);
    let refused = ask().of(&scene.session).await;
    scene
        .client
        .ecs
        .write()
        .entity_mut(scene.bot)
        .insert(JoinedClientBundle::default());
    scene.handed();

    let asked = Way::ChatLine.ask(&scene).of(&scene.session).await;
    scene.frames(1);

    assert_eq!(refused, Err(SessionError::NotInWorld));
    assert_eq!(asked, Ok(()));
    let handed = scene.handed();
    assert!(handed.iter().any(|packet| Way::ChatLine.sends(packet)));
}
