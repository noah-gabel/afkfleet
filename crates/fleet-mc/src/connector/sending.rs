//! What a session sends in the game, each way it can, and that outside the
//! game state it sends nothing and says so (Plan.md P18.33); and that a text
//! stays behind what the bot did in a screen before it.
//!
//! The calls go through the session's own handle and its host thread, onto the
//! session's real App: azalea's reader reads the server's packets, azalea's
//! handlers take them and azalea's sending writes the bot's, on a connection
//! to a peer on loopback that reads as a server does.

use core::any::Any;
use core::future::{Future, ready};
use core::num::NonZeroUsize;
use core::pin::Pin;
use core::time::Duration;
use std::collections::HashMap;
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
    ClientboundAwardStats, ClientboundGamePacket, ClientboundOpenScreen, ClientboundOpenSignEditor,
    ClientboundStartConfiguration, ServerboundGamePacket,
};
use azalea::registry::builtin::{EntityKind, MenuKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::world::{WorldName, Worlds};
use azalea::{BlockPos, Client, Event, FormattedText, InGameState, JoinedClientBundle, Vec3};
use fleet_core::mc::{
    MenuCommand, MenuError, SessionError, SessionEvent, SessionEvents as _, SessionHandle as _,
};
use fleet_core::mode::GameAction;
use fleet_core::script::menu::{ClickFate, MenuAction, Rename, SignAnswer, WindowId};
use fleet_core::script::{Input, Key, MouseButton};
use fleet_testkit::log_capture;
use rstest::rstest;
use tokio::sync::{oneshot, watch};
use tracing::Level;

use super::app::{build_app, event_channel};
use super::driver::ClientSlot;
use super::session::{McSession, Parts, REPLY_PATIENCE};
use crate::actions::Chatted;
use crate::command_tree::MessageCommands;
use crate::config::McConfig;
use crate::events::{EventSink, LivenessStamps, McEvents, RespawnWatchPlugin, bridge};
use crate::host::McHostPool;
use crate::script::Held;
use crate::signing::{SigningPlugin, SigningState};
use crate::testing::{Wire, sent};

const BOT: MinecraftEntityId = MinecraftEntityId(7);
const FEET: Vec3 = Vec3::new(2.5, 64.0, -1.5);
/// Longer than any test waits for anything: a chat line that's held goes out
/// for a reply alone.
const NO_END: Duration = Duration::from_secs(600);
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
    events: McEvents,
    /// The window of the screen the server opened last.
    window: i32,
    /// What lives as long as the session.
    _kept: Kept,
}

type Kept = (
    McHostPool,
    EventSink,
    oneshot::Receiver<()>,
    watch::Sender<()>,
    Box<dyn Any>,
);

impl Scene {
    fn in_the_game() -> Self {
        Self::with_patience(NO_END)
    }

    /// A chat line waits for a reply at most `patience`.
    fn with_patience(patience: Duration) -> Self {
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
            reply_patience: patience,
        });
        let mut scene = Self {
            session,
            client,
            bot,
            wire,
            handed,
            events,
            window: 0,
            _kept: (pool, sink, stopped, ended, Box::new(world)),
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
            Way::AnvilName | Way::Close => self.opens_an_anvil(),
            _ => {}
        }
        self.handed();
        self.written();
    }

    /// The server opens an anvil's screen, in the next window.
    fn opens_an_anvil(&mut self) {
        self.window += 1;
        self.receives(&ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: self.window,
            menu_type: MenuKind::Anvil,
            title: FormattedText::from("Anvil"),
        }));
    }

    /// The server reads what the bot sent since it last did, and answers as
    /// Paper 26.4.1 was measured to (P18.33): a command it finds there it
    /// runs ahead of the statistics request written before it. The command
    /// opens a screen, a request gets its reply. Returns what it read.
    fn paper_answers(&mut self) -> Vec<ServerboundGamePacket> {
        let read = self.handed();
        for _ in read.iter().filter(|packet| Way::Command.sends(packet)) {
            self.opens_an_anvil();
        }
        for _ in read.iter().filter(|packet| asks_for_statistics(packet)) {
            self.answers_a_request();
        }
        read
    }

    /// The server's reply to a statistics request.
    fn answers_a_request(&mut self) {
        self.receives(&reply());
    }

    /// A text on its way, as far as it comes by itself: every job the
    /// session has queued for it has run. `None` if it's done.
    async fn starts(&self, text: Way) -> Option<Asked> {
        let session = self.session.clone();
        let ask = text.ask(self);
        let mut asked: Asked = Box::pin(async move { ask.of(&session).await });
        if polled(&mut asked).await.is_some() {
            return None;
        }
        // The host thread runs its jobs in order: this one after the text's.
        let _ = self.session.observe().await;
        Some(asked)
    }

    /// The window of the screen the bot has open.
    fn open_window(&self) -> Option<WindowId> {
        let view = crate::menu::view(&self.client.ecs.read(), self.bot);
        view.screen.map(|screen| screen.id().window())
    }

    /// The fate of the bot's next click.
    async fn fate(&mut self) -> ClickFate {
        within(async {
            loop {
                if let Some(SessionEvent::Clicked(result)) = self.events.next().await {
                    return result.fate;
                }
            }
        })
        .await
    }
}

/// A call of the session's that isn't answered yet.
type Asked = Pin<Box<dyn Future<Output = Result<(), SessionError>> + Send>>;

/// Polls `asked` once: its answer, if it has one.
async fn polled(asked: &mut Asked) -> Option<Result<(), SessionError>> {
    tokio::select! {
        biased;
        answer = asked => Some(answer),
        () = ready(()) => None,
    }
}

/// Awaits `future`, for no longer than a failing test may take.
async fn within<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(20), future)
        .await
        .expect("it didn't happen in time")
}

/// The reply to a statistics request: nothing changed since the last one.
fn reply() -> ClientboundGamePacket {
    ClientboundGamePacket::AwardStats(ClientboundAwardStats {
        stats: HashMap::new(),
    })
}

/// Whether `packet` is the request behind every action and every close,
/// whose reply says that the server has read them.
fn asks_for_statistics(packet: &ServerboundGamePacket) -> bool {
    matches!(
        packet,
        ServerboundGamePacket::ClientCommand(asked) if asked.action == ClientCommand::RequestStats
    )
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

    let sent = crate::actions::chat(&scene.client, "hello there", true, || Err("unsigned"));
    scene.frames(3);

    assert!(matches!(sent, Ok(Chatted::Refused("unsigned"))), "{sent:?}");
    assert_eq!(scene.chat_queued(), 0);
    assert!(!(scene.handed().iter()).any(|packet| Way::ChatLine.sends(packet)));
}

/// Outside the game state that's what the caller hears, whatever else speaks
/// against the text: a server the bot has left says nothing about signing.
#[test]
fn outside_the_game_state_no_other_reason_is_asked_for() {
    let mut scene = Scene::in_the_game();
    scene.is_configured_anew();

    let sent = crate::actions::chat(&scene.client, "hello there", true, || Err("unsigned"));

    assert!(matches!(sent, Err(SessionError::NotInWorld)), "{sent:?}");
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

// --- A text behind what the bot did in a screen (ADR-0036, R1; P18.33) ---

/// A server may run a command ahead of what the bot wrote right before it.
/// So a text waits for the server's word that it has read the bot's last
/// close or click: the reply to the statistics request behind it.
#[rstest]
#[tokio::test]
async fn a_text_right_behind_a_close_or_a_click_waits_until_the_server_has_read_it(
    #[values(Way::Close, Way::AnvilName)] before: Way,
    #[values(Way::Command, Way::ChatLine)] text: Way,
) {
    let mut scene = Scene::in_the_game();
    scene.opens_for(before);
    assert_eq!(before.ask(&scene).of(&scene.session).await, Ok(()));

    let asked = scene.starts(text).await;
    let read = scene.paper_answers();

    assert!(
        !read.iter().any(|packet| text.sends(packet)),
        "the text overtakes the close or the click: {read:?}"
    );
    let asked = asked.expect("the text waits for the server's reply");
    assert_eq!(within(asked).await, Ok(()));
    let handed = scene.handed();
    let sent = handed.iter().filter(|packet| text.sends(packet)).count();
    assert_eq!(sent, 1, "sent once: {handed:?}");
}

/// A script closes a screen and asks for the next one with a command, in one
/// hook or from `on_menu_close`: the command's screen is the bot's. A
/// command the server ran ahead of the close's reply had its screen closed
/// too (`menu::close_too`), and the script heard of none.
#[tokio::test]
async fn the_screen_of_a_command_right_behind_a_close_is_the_bots() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));

    let asked = scene.starts(Way::Command).await;
    scene.paper_answers();
    if let Some(asked) = asked {
        assert_eq!(within(asked).await, Ok(()));
    }
    scene.paper_answers();

    assert_eq!(scene.open_window(), Some(WindowId::new(scene.window)));
    let sent = scene.handed();
    assert!(
        !sent.iter().any(|packet| Way::Close.sends(packet)),
        "{sent:?}"
    );
}

/// A click and a command behind it: the click keeps the fate the server
/// gave it. A command the server ran ahead of the click's reply made it
/// `replaced`, whatever the server had made of the click.
#[tokio::test]
async fn a_click_right_before_a_command_keeps_its_fate() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::AnvilName);
    assert_eq!(Way::AnvilName.ask(&scene).of(&scene.session).await, Ok(()));

    let asked = scene.starts(Way::Command).await;
    scene.paper_answers();
    if let Some(asked) = asked {
        assert_eq!(within(asked).await, Ok(()));
    }
    scene.paper_answers();

    assert_eq!(scene.fate().await, ClickFate::Ok);
}

/// A click and a close right behind it owe two replies. The first one wakes
/// a line that waits, and it's held again: only when no reply is owed any
/// more does it go out, once.
#[tokio::test]
async fn a_text_behind_a_click_and_a_close_waits_for_the_last_reply_owed() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::AnvilName);
    assert_eq!(Way::AnvilName.ask(&scene).of(&scene.session).await, Ok(()));
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let asked = scene.starts(Way::Command).await;
    let mut asked = asked.expect("the text waits for the server's replies");
    scene.handed();

    // The click's reply: the line asks again, in a job of its own.
    scene.answers_a_request();
    let after_the_first = polled(&mut asked).await;
    let _ = scene.session.observe().await;
    let early = scene.handed();
    // The close's reply.
    scene.answers_a_request();
    let answer = within(asked).await;

    assert_eq!(
        after_the_first, None,
        "it still waits for the close's reply"
    );
    assert!(
        !early.iter().any(|packet| Way::Command.sends(packet)),
        "sent after the first of two replies: {early:?}"
    );
    assert_eq!(answer, Ok(()));
    let handed = scene.handed();
    let sent = (handed.iter().filter(|packet| Way::Command.sends(packet))).count();
    assert_eq!(sent, 1, "sent once: {handed:?}");
}

/// A server that never answers doesn't hold the bot's chat: the line goes
/// out once its wait is over, one time.
#[tokio::test]
async fn a_text_goes_out_after_its_wait_where_the_server_never_answers() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));

    let asked = within(Way::ChatLine.ask(&scene).of(&scene.session)).await;
    scene.frames(3);

    assert_eq!(asked, Ok(()));
    let handed = scene.handed();
    let sent = (handed.iter().filter(|packet| Way::ChatLine.sends(packet))).count();
    assert_eq!(sent, 1, "sent once: {handed:?}");
}

/// Nor does one that opens a screen at every close it reads: each is closed
/// too, with a request of its own behind it, so there's always a reply to
/// come. The line's one wait ends all the same: a wait that began anew at
/// each reply would never.
#[tokio::test]
async fn a_server_that_opens_a_screen_at_every_close_doesnt_hold_a_text_for_good() {
    let mut scene = Scene::with_patience(Duration::from_millis(200));
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let mut asked = scene.starts(Way::ChatLine).await;

    let answer = within(async {
        while let Some(text) = &mut asked {
            if let Some(answer) = polled(text).await {
                return answer;
            }
            // Read, and answered with a screen of its own ahead of the reply.
            let read = scene.handed();
            for _ in read.iter().filter(|packet| Way::Close.sends(packet)) {
                scene.opens_an_anvil();
                scene.answers_a_request();
                let world = scene.client.ecs.read();
                let owed = crate::menu::reply_owed(&world, scene.bot);
                assert!(owed.is_some(), "the server owes the next reply by now");
            }
            // A job's round trip, so the loop doesn't spin.
            let _ = scene.session.observe().await;
        }
        Ok(())
    })
    .await;

    assert_eq!(answer, Ok(()));
}

/// The server takes the bot out of the game while a line waits: the state is
/// asked again in the job that would send it, so the line is refused as in no
/// world, and never sent.
#[tokio::test]
async fn a_text_that_waits_when_a_configuration_starts_is_refused_and_not_sent() {
    log_capture::install().unwrap();
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let asked = scene.starts(Way::Command).await;
    scene.handed();

    // The reply comes, and the game state ends before the line's job runs.
    scene.answers_a_request();
    scene.is_configured_anew();
    let answer = within(asked.expect("the text waits for the server's reply")).await;
    scene.frames(3);

    assert_eq!(answer, Err(SessionError::NotInWorld));
    assert!(!(scene.handed().iter()).any(|packet| Way::Command.sends(packet)));
    assert_eq!(log_capture::count_at(AZALEAS_SENDING, Level::ERROR, ""), 0);
}

/// Longer than a server's answer takes, and shorter than anything that waits
/// for the bot's chat: the live case of a frozen server (`slow_trading`'s
/// `closing`) needs the command out some seconds into the freeze.
#[test]
fn a_text_waits_a_second_at_most() {
    assert_eq!(REPLY_PATIENCE, Duration::from_secs(1));
}
