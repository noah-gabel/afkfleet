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
use core::pin::{Pin, pin};
use core::task::{Context, Waker};
use core::time::Duration;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::app::{App, Main};
use azalea::connection::RawConnection;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::core::tick::GameTick;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::Messages;
use azalea::ecs::observer::On;
use azalea::entity::indexing::EntityIdIndex;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::{Health, PlayerMetadataBundle};
use azalea::entity::{
    EntityBundle, EntityDataItem, EntityDataValue, EntityMetadataItems, HasClientLoaded,
    LocalEntity,
};
use azalea::local_player::WorldHolder;
use azalea::login::IsAuthenticated;
use azalea::packet::game::SendGamePacketEvent;
use azalea::player::GameProfileComponent;
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::common::c_custom_payload::ClientboundCustomPayload;
use azalea::protocol::packets::config::{ClientboundConfigPacket, ClientboundFinishConfiguration};
use azalea::protocol::packets::game::s_client_command::Action as ClientCommand;
use azalea::protocol::packets::game::{
    ClientboundAwardStats, ClientboundContainerSetContent, ClientboundGamePacket,
    ClientboundKeepAlive, ClientboundLogin, ClientboundOpenScreen, ClientboundOpenSignEditor,
    ClientboundSetEntityData, ClientboundSetHealth, ClientboundSetHeldSlot,
    ClientboundStartConfiguration, ServerboundGamePacket, ServerboundPlayerLoaded,
};
use azalea::registry::builtin::{EntityKind, ItemKind, MenuKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::ItemStack;
use azalea::world::{WorldName, Worlds};
use azalea::{
    BlockPos, Client, ClientInformation, Event, FormattedText, InGameState, JoinedClientBundle,
    Vec3,
};
use fleet_core::mc::{
    MenuCommand, MenuError, SessionError, SessionEvent, SessionEvents as _, SessionHandle as _,
};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::menu::{ClickFate, MenuAction, Rename, SignAnswer, WindowId};
use fleet_core::script::{Input, Key, MouseButton};
use fleet_testkit::log_capture;
use rstest::rstest;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::Level;

use super::app::{build_app, event_channel};
use super::driver::ClientSlot;
use super::driver::{EventSource, GameTicks, game_ticks, session_loop};
use super::session::{McSession, Parts, REPLY_PATIENCE};
use crate::actions::Chatted;
use crate::actions::Turn;
use crate::command_tree::MessageCommands;
use crate::config::McConfig;
use crate::events::{EventSink, LivenessStamps, McEvents, RespawnWatchPlugin, bridge};
use crate::host::McHostPool;
use crate::menu::Games;
use crate::script::Held;
use crate::signing::{Signing, SigningPlugin, SigningState};
use crate::testing::{Wire, login, respawn, sent, teleport};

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
    /// The session's loop, which hears of each game tick behind it.
    told: Told,
    /// The window of the screen the server opened last.
    window: i32,
    /// Where the session's chat signing is.
    signing: Arc<watch::Sender<SigningState>>,
    /// What lives as long as the session.
    _kept: Kept,
}

/// A game profile, any: azalea's handlers only copy its UUID. Its type is
/// left to inference, so fleet-mc names nothing of azalea's `auth` module
/// but `sessionserver` and `certs` (`.claude/rules/rust.md`).
fn any_profile<T: Default>() -> T {
    T::default()
}

type Kept = (McHostPool, watch::Sender<()>, Box<dyn Any>);

/// What the session's loop takes in, and where it takes it to.
struct Told {
    sink: EventSink,
    events: Noted,
    ticks: Option<GameTicks>,
    stop: oneshot::Receiver<()>,
}

impl Told {
    /// Runs the session's loop until it has taken everything azalea told it,
    /// as it does between two frames.
    fn is_taken(&mut self) {
        let (mut reports, mut app_exit) = (None, None);
        let taking = session_loop(
            &self.sink,
            &mut self.events,
            &mut self.ticks,
            &mut reports,
            &mut app_exit,
            &mut self.stop,
            None,
        );
        // Without tokio's budget: a test may run many frames in one poll.
        let mut taking = pin!(tokio::task::unconstrained(taking));
        let waits = taking
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        assert!(waits.is_pending(), "the session's loop ended: {waits:?}");
    }
}

/// azalea's events, with where the tick stamp stood each time the loop came
/// back for more: it takes one thing at a time, so no move of it is missed.
struct Noted {
    events: mpsc::UnboundedReceiver<Event>,
    stamps: Arc<LivenessStamps>,
    ticks: Vec<Instant>,
}

impl EventSource for Noted {
    fn recv(&mut self) -> impl Future<Output = Option<Event>> {
        self.ticks.push(self.stamps.read().last_tick);
        self.events.recv()
    }
}

/// The bot in `world`, in the game and loaded.
fn spawn_the_bot(app: &mut App, world: WorldName) -> Entity {
    app.world_mut()
        .spawn((
            EntityBundle::new(uuid::Uuid::nil(), BOT, FEET, EntityKind::Player, world),
            PlayerMetadataBundle::default(),
            LocalEntity,
            HasClientLoaded,
            GameMode::Survival,
            JoinedClientBundle::default(),
            // What azalea's handler of a login reads.
            GameProfileComponent(any_profile()),
            ClientInformation::default(),
        ))
        .id()
}

impl Scene {
    fn in_the_game() -> Self {
        Self::with_patience(NO_END)
    }

    /// The same with an online account on a server that takes signed chat alone,
    /// whose chat isn't signed yet. azalea asks nobody for certificates: that takes
    /// an account, which the scene's bot has none of.
    fn with_chat_to_sign() -> Self {
        Self::of(NO_END, true)
    }

    /// A chat line waits for a reply at most `patience`.
    fn with_patience(patience: Duration) -> Self {
        Self::of(patience, false)
    }

    /// [`with_patience`](Self::with_patience), with an `online` account or without.
    fn of(patience: Duration, online: bool) -> Self {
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
        let (signing_tx, signing) = watch::channel(SigningState::new(online));
        let signing_tx = Arc::new(signing_tx);
        let (commands_tx, commands) = watch::channel(MessageCommands::default());
        let handed = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&handed);
        let (from_azalea, azaleas) = event_channel();
        let mut app = build_app(
            Arc::clone(&stamps),
            from_azalea,
            SigningPlugin {
                online,
                state: Arc::clone(&signing_tx),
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
        let bot = spawn_the_bot(&mut app, overworld);
        app.world_mut()
            .entity_mut(bot)
            .insert((WorldHolder::new(bot, Arc::clone(&world)), Health(20.0)));
        if online {
            app.world_mut().entity_mut(bot).insert(IsAuthenticated);
        }
        // So that a packet about the bot's own entity finds it.
        let mut ids = app.world_mut().get_mut::<EntityIdIndex>(bot).unwrap();
        ids.insert(BOT, bot);
        let wire = Wire::connect(app.world_mut(), bot);
        let ticks = game_ticks(&app);
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());
        let client = Client::new(bot, ecs);
        let slot = Arc::new(ClientSlot::default());
        slot.set(client.clone());
        let config = McConfig::default();
        let pool = McHostPool::new(&config);
        let games = client.ecs.read().resource::<Games>().clone();
        let (stop, stopped) = oneshot::channel();
        let (ended, driver_ended) = watch::channel(());
        let told = Told {
            sink,
            events: Noted {
                events: azaleas,
                stamps: Arc::clone(&stamps),
                ticks: Vec::new(),
            },
            ticks,
            stop: stopped,
        };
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
            games,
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
            told,
            window: 0,
            signing: signing_tx,
            _kept: (pool, ended, Box::new(world)),
        };
        scene.frames(3);
        scene.handed();
        scene.written();
        scene
    }

    /// Frames as azalea's runner runs them, each with a game tick, and behind
    /// each the session's loop.
    fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            {
                let mut world = self.client.ecs.write();
                world.run_schedule(Main);
                world.run_schedule(GameTick);
            }
            self.told.is_taken();
        }
    }

    /// How often the tick stamp moves in one frame with its game tick.
    fn moves_of_the_tick_stamp(&mut self) -> usize {
        self.told.events.ticks = vec![self.session.liveness().last_tick];
        self.frames(1);
        self.told.events.ticks.dedup();
        self.told.events.ticks.len() - 1
    }

    /// The server sends `packet`, and a frame reads it.
    fn receives(&mut self, packet: &ClientboundGamePacket) {
        self.receives_all([sent(packet)]);
    }

    /// The server sends `packets`, and one frame reads them all.
    fn receives_all(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) {
        self.client
            .ecs
            .write()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .extend(packets.into_iter().map(Vec::into_boxed_slice));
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

    /// The configuration is over: azalea has the bot in the game again, and
    /// the next server hasn't placed it in a world yet.
    fn waits_for_the_next_login(&mut self) {
        self.receives_all([sent(&ClientboundConfigPacket::FinishConfiguration(
            ClientboundFinishConfiguration,
        ))]);
        assert!(self.client.component::<InGameState>().is_ok());
    }

    /// The configuration is over, and the next server's login comes.
    fn joins_the_next_world(&mut self) {
        self.waits_for_the_next_login();
        self.receives(&login(BOT));
        assert!(self.client.component::<InGameState>().is_ok());
    }

    /// The server says where the bot stands, so that it's placed in its world.
    fn is_placed(&mut self) {
        self.receives(&teleport(FEET));
        self.frames(1);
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

    /// The server says which hotbar slot is selected, as one does at a join
    /// and one that takes a selection back.
    fn holds(&mut self, slot: u32) {
        self.receives(&ClientboundGamePacket::SetHeldSlot(
            ClientboundSetHeldSlot { slot },
        ));
    }

    /// The server says what's in the bot's inventory: stone in each of the
    /// hotbar slots `filled`, and nothing anywhere else.
    fn has_stone_in(&mut self, filled: &[usize]) {
        let mut items = vec![ItemStack::Empty; 46];
        for slot in filled {
            items[36 + slot] = ItemStack::new(ItemKind::Stone, 1);
        }
        self.receives(&ClientboundGamePacket::ContainerSetContent(
            ClientboundContainerSetContent {
                container_id: 0,
                state_id: 1,
                items,
                carried_item: ItemStack::Empty,
            },
        ));
    }

    /// The server says how much health the bot has.
    fn has_health(&mut self, health: f32) {
        self.receives(&ClientboundGamePacket::SetHealth(ClientboundSetHealth {
            health,
            food: 20,
            saturation: 5.0,
        }));
    }

    /// The bot selects slot 4, and the server doesn't hear of it by itself:
    /// no game tick runs.
    async fn selects(&self) {
        assert_eq!(Way::HotbarSlot.ask(self).of(&self.session).await, Ok(()));
    }

    /// The same for the hotbar slot `slot`.
    async fn selects_slot(&self, slot: u8) {
        let select = GameAction::SelectHotbarSlot {
            slot: slot.try_into().unwrap(),
        };
        assert_eq!(within(self.session.perform(select)).await, Ok(()));
    }

    /// The server's reply to a statistics request.
    fn answers_a_request(&mut self) {
        self.receives(&reply());
    }

    /// A text on its way, as far as it comes by itself: every job the
    /// session has queued for it has run. `None` if it's done.
    async fn starts(&self, text: Way) -> Option<Asked> {
        self.starts_to(text.ask(self)).await
    }

    /// The same for a call that's more than a way's own.
    async fn starts_to(&self, ask: Ask) -> Option<Asked> {
        let session = self.session.clone();
        let mut asked: Asked = Box::pin(async move { ask.of(&session).await });
        if polled(&mut asked).await.is_some() {
            return None;
        }
        // The host thread runs its jobs in order: this one after the text's.
        let _ = self.session.observe().await;
        Some(asked)
    }

    /// The hotbar slot the bot has selected, whether or not the server knows.
    fn selected(&self) -> u8 {
        let world = self.client.ecs.read();
        world
            .get::<Inventory>(self.bot)
            .unwrap()
            .selected_hotbar_slot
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

/// `asked` as far as it is by now: still waiting, or its answer.
async fn now(mut asked: Asked) -> Result<Asked, Result<(), SessionError>> {
    match polled(&mut asked).await {
        Some(answer) => Err(answer),
        None => Ok(asked),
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
            Self::ChatLine => Ask::Chat("hello there", None),
            Self::Command => Ask::Chat("/login a-password", None),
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
            Self::Swing | Self::LeftClick | Self::Drop | Self::DropStack | Self::HotbarSlot => {
                Ask::Action(self.action())
            }
            Self::Respawn => Ask::Respawn,
        }
    }

    /// The action the way is.
    fn action(self) -> GameAction {
        match self {
            Self::Swing => GameAction::SwingArm,
            Self::LeftClick => GameAction::Tap(Input::Mouse(MouseButton::Left)),
            Self::Drop => GameAction::Tap(Input::Key(Key::Drop)),
            Self::DropStack => GameAction::Tap(Input::Key(Key::DropStack)),
            Self::HotbarSlot => GameAction::SelectHotbarSlot {
                slot: 4.try_into().unwrap(),
            },
            other => panic!("{other:?} is no action"),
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
    /// A text, and the hotbar slot it's meant for: a mode's, not a user's.
    Chat(&'static str, Option<HotbarSlot>),
    Menu(MenuCommand),
    Action(GameAction),
    Respawn,
}

impl Ask {
    /// The same text, of a mode that had `slot` in the bot's hand.
    fn meant_for(self, slot: u8) -> Self {
        match self {
            Self::Chat(text, _) => Self::Chat(text, Some(slot.try_into().unwrap())),
            other => other,
        }
    }

    async fn of(self, session: &McSession) -> Result<(), SessionError> {
        match self {
            Self::Chat(text, meant) => session.send_chat(text.parse().unwrap(), meant).await,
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

    let sent = crate::actions::chat(&scene.client, "hello there", Turn::FIRST, || {
        Err("unsigned")
    });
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

    let sent = crate::actions::chat(&scene.client, "hello there", Turn::FIRST, || {
        Err("unsigned")
    });

    assert!(matches!(sent, Err(SessionError::NotInWorld)), "{sent:?}");
}

/// Whoever counts a session's game ticks counts how often the tick stamp
/// moves, as the slow tests do. So each tick moves it once, wherever the bot
/// is, and the world stamp goes along with it in a world alone.
#[rstest]
#[case::in_a_world(|_: &mut Scene| (), true)]
#[case::between_two_worlds(Scene::is_configured_anew, false)]
#[case::given_no_next_world(
    |scene: &mut Scene| {
        scene.is_configured_anew();
        scene.waits_for_the_next_login();
    },
    false
)]
#[tokio::test]
async fn a_game_tick_moves_the_tick_stamp_once(
    #[case] goes: fn(&mut Scene),
    #[case] in_a_world: bool,
) {
    let mut scene = Scene::in_the_game();
    goes(&mut scene);

    let moves = [(); 3].map(|()| scene.moves_of_the_tick_stamp());

    assert_eq!(moves, [1; 3]);
    let stamps = scene.session.liveness();
    assert_eq!(stamps.last_in_world == stamps.last_tick, in_a_world);
}

/// A server that moves the bot and then falls silent leaves it out of any
/// world, where azalea reports no tick of it. The session goes on ticking, so
/// it isn't one that hung (P18.49): what's missing is the server's packets.
#[tokio::test]
async fn a_bot_that_waits_between_two_worlds_still_ticks() {
    let mut scene = Scene::in_the_game();
    scene.is_configured_anew();
    let before = scene.session.liveness();

    scene.frames(1);

    let after = scene.session.liveness();
    assert!(after.last_tick > before.last_tick);
    assert_eq!(after.last_in_world, before.last_in_world);
    assert_eq!(after.last_packet, before.last_packet);
}

/// The configuration is over, the server goes on sending and gives the bot no
/// next world: the session ticks and hears from the server, and only that it's
/// in no world tells it from a healthy one.
#[tokio::test]
async fn a_bot_given_no_next_world_is_known_to_be_in_none() {
    let mut scene = Scene::in_the_game();
    let in_the_world = scene.session.liveness();
    scene.frames(1);
    let left = scene.session.liveness();
    scene.is_configured_anew();
    scene.waits_for_the_next_login();

    scene.receives(&ClientboundGamePacket::KeepAlive(ClientboundKeepAlive {
        id: 1,
    }));
    scene.frames(1);
    let waiting = scene.session.liveness();
    scene.receives(&login(BOT));
    scene.frames(1);
    let placed = scene.session.liveness();

    assert!(left.last_in_world > in_the_world.last_in_world);
    assert!(waiting.last_tick > left.last_tick);
    assert!(waiting.last_packet > left.last_packet);
    assert_eq!(waiting.last_in_world, left.last_in_world);
    assert!(placed.last_in_world > waiting.last_in_world);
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

// --- What still waits as a proxy moves the bot (P18.37) ---

/// The bot is moved: the last server's replies never come, since a proxy drops
/// them, and the next server has slot 0 for the bot.
fn is_moved(scene: &mut Scene) {
    scene.is_configured_anew();
    scene.waits_for_the_next_login();
    let held = ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 0 });
    scene.receives_all([sent(&login(BOT)), sent(&held)]);
}

/// A text that waits for the server's reply is for that server. A proxy that
/// moves the bot drops the reply, and nothing is owed any more in the next game:
/// the text isn't sent there all the same. The next server would run it, with
/// its own item in the slot the text is meant for.
#[rstest]
#[tokio::test]
async fn a_text_that_waits_for_a_reply_as_a_move_begins_isnt_sent_to_the_next_server(
    #[values(Way::Close, Way::AnvilName)] before: Way,
    #[values(None, Some(0))] meant: Option<u8>,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects_slot(0).await;
    scene.opens_for(before);
    assert_eq!(before.ask(&scene).of(&scene.session).await, Ok(()));
    let asked = scene.starts_to(text_for(&scene, meant)).await;
    let before_the_move = scene.handed();

    is_moved(&mut scene);
    let answer = within(asked.expect("the text waits for the server's reply")).await;

    let handed = scene.handed();
    assert_eq!(count(&before_the_move, Way::Command), 0);
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(answer, Err(SessionError::NotInWorld));
}

/// Its caller hears so as the configuration starts, not only at the next login:
/// that may take as long as the next server does.
#[tokio::test]
async fn a_text_that_waits_for_a_reply_is_refused_as_soon_as_a_move_begins() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let asked = scene.starts(Way::Command).await;

    scene.is_configured_anew();
    let asked = asked.expect("the text waits for the server's reply");
    let answer = tokio::time::timeout(Duration::from_secs(2), asked).await;

    assert_eq!(answer, Ok(Err(SessionError::NotInWorld)));
}

/// `chat.send(…); hotbar.select(4); chat.send("/ah sell …")`, and the bot is
/// moved before the server has said that it read the first line. The selection
/// was for the last server's items, and so is the line behind it.
#[rstest]
#[tokio::test]
async fn a_selection_that_waits_as_a_move_begins_isnt_made_on_the_next_server(
    #[values(None, Some(4))] meant: Option<u8>,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));
    let selection = scene.starts(Way::HotbarSlot).await;
    let line = scene.starts_to(text_for(&scene, meant)).await;
    scene.handed();

    is_moved(&mut scene);
    let selection = within(selection.expect("the selection waits behind the line")).await;
    let mut line = line.expect("the line waits behind the selection");
    let mut early = polled(&mut line).await;
    let _ = scene.session.observe().await;
    scene.frames(1);
    let handed = scene.paper_answers();
    if early.is_none() {
        early = Some(within(line).await);
    }
    let later = scene.handed();

    assert_eq!(selection, Err(SessionError::NotInWorld));
    assert_eq!(early, Some(Err(SessionError::NotInWorld)));
    assert!(named_slots(&handed).is_empty(), "{handed:?}");
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(count(&later, Way::Command), 0, "{later:?}");
}

/// A line that waits for its signature as the move begins was given to the last
/// server too.
#[tokio::test]
async fn a_line_that_waits_for_its_signature_as_a_move_begins_isnt_sent_to_the_next_server() {
    let mut scene = Scene::in_the_game();
    let joined = Some(tokio::time::Instant::now());
    let signs = |signing| {
        scene.signing.send_replace(SigningState {
            signing,
            in_game_since: joined,
        });
    };
    signs(Signing::Pending);
    let line = scene.starts(Way::ChatLine).await;

    is_moved(&mut scene);
    scene.signing.send_replace(SigningState {
        signing: Signing::Ready,
        in_game_since: joined,
    });
    let answer = within(line.expect("the line waits for its signature")).await;

    let handed = scene.handed();
    assert_eq!(count(&handed, Way::ChatLine), 0, "{handed:?}");
    assert_eq!(answer, Err(SessionError::NotInWorld));
}

/// It hears of the move as it begins, however long the signature takes, and so does
/// the selection behind it: neither has anything left to wait for. The bot's chat may
/// never be signed here, so no word of the signing ends the wait.
#[rstest]
#[tokio::test]
async fn a_line_that_waits_for_its_signature_is_refused_as_soon_as_a_move_begins(
    #[values(true, false)] through_a_configuration: bool,
) {
    let mut scene = Scene::with_chat_to_sign();
    let line = scene.starts(Way::ChatLine).await;
    let selection = scene.starts(Way::HotbarSlot).await;
    let line = line.expect("the line waits for its signature");
    let selection = now(selection.expect("a selection is a job of the host's")).await;
    let selection = selection.expect("the selection waits behind the line");

    if through_a_configuration {
        scene.is_configured_anew();
    } else {
        scene.receives(&login_where_chat_is_signed());
    }
    // The next frame says so to whoever waits.
    scene.frames(1);
    let soon = Duration::from_secs(2);
    let (line, selection) = tokio::join!(
        tokio::time::timeout(soon, line),
        tokio::time::timeout(soon, selection)
    );

    let handed = scene.handed();
    assert_eq!(scene.signing.borrow().signing, Signing::Pending);
    assert_eq!(
        [line, selection],
        [const { Ok(Err(SessionError::NotInWorld)) }; 2]
    );
    assert_eq!(count(&handed, Way::ChatLine), 0, "{handed:?}");
    assert!(!named_slots(&handed).contains(&4), "{handed:?}");
}

/// The login of a server that takes signed chat alone.
fn login_where_chat_is_signed() -> ClientboundGamePacket {
    match login(BOT) {
        ClientboundGamePacket::Login(login) => ClientboundGamePacket::Login(ClientboundLogin {
            enforces_secure_chat: true,
            ..login
        }),
        other => other,
    }
}

/// A server or a proxy may move the bot without a configuration: a login comes
/// into the running game. It's another world with other items all the same.
#[tokio::test]
async fn a_text_that_waits_as_a_login_comes_into_the_running_game_isnt_sent_there() {
    let mut scene = Scene::with_patience(Duration::from_millis(200));
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let asked = scene.starts(Way::Command).await;

    scene.receives(&login(BOT));
    let answer = within(asked.expect("the text waits for the server's reply")).await;

    let handed = scene.handed();
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(answer, Err(SessionError::NotInWorld));
}

/// What's asked for on the next server goes out there.
#[tokio::test]
async fn a_text_and_a_selection_from_behind_a_move_are_for_the_next_server() {
    let mut scene = Scene::in_the_game();
    scene.holds(3);
    is_moved(&mut scene);
    scene.handed();

    let text = within(Way::Command.ask(&scene).of(&scene.session)).await;
    let selection = scene.starts(Way::HotbarSlot).await;
    scene.paper_answers();
    let selection = within(selection.expect("the selection waits behind the text")).await;

    assert_eq!([text, selection], [Ok(()); 2]);
}

/// How far a proxy has moved the bot.
#[derive(Debug, Clone, Copy)]
enum Moving {
    /// The configuration has begun.
    Configured,
    /// It's over, and the next server hasn't placed the bot yet.
    InTheGap,
    /// The next server's login came, and the hotbar slot it has for the bot: 0.
    There,
}

impl Moving {
    /// The bot is moved as far.
    fn moves(self, scene: &mut Scene) {
        match self {
            Self::Configured => scene.is_configured_anew(),
            Self::InTheGap => {
                scene.is_configured_anew();
                scene.waits_for_the_next_login();
            }
            Self::There => is_moved(scene),
        }
    }
}

/// A line that waited in the bot's own chat queue as a proxy began to move the
/// bot, or whose hook ran on over the move, reaches the session only behind the
/// move's start. The next server may have the bot on the very slot it's meant
/// for: it isn't sent all the same, since another item lies there.
#[rstest]
#[tokio::test]
async fn a_text_from_before_a_move_that_comes_behind_its_start_isnt_sent(
    #[values(Moving::Configured, Moving::InTheGap, Moving::There)] moving: Moving,
    #[values(None, Some(0))] meant: Option<u8>,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects_slot(0).await;
    let seen = scene.session.game();

    moving.moves(&mut scene);
    scene.handed();
    let text = "/ah sell 5".parse().unwrap();
    let meant = meant.map(|slot| slot.try_into().unwrap());
    let answer = within(scene.session.send_chat_in(seen, text, meant)).await;
    scene.frames(3);

    let handed = scene.handed();
    assert_eq!(answer, Err(SessionError::NotInWorld));
    assert!(!runs_a_command(&handed), "{handed:?}");
}

/// Nor is a hotbar slot selected there, or named to the next server.
#[rstest]
#[tokio::test]
async fn a_selection_from_before_a_move_that_comes_behind_its_start_isnt_made(
    #[values(Moving::Configured, Moving::InTheGap, Moving::There)] moving: Moving,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    let seen = scene.session.game();
    let select = GameAction::SelectHotbarSlot {
        slot: 4.try_into().unwrap(),
    };

    moving.moves(&mut scene);
    scene.handed();
    let answer = within(scene.session.perform_in(seen, select)).await;
    scene.frames(3);

    let handed = scene.handed();
    assert_eq!(answer, Err(SessionError::NotInWorld));
    assert!(!named_slots(&handed).contains(&4), "{handed:?}");
}

/// Nor is anything dropped or hit there: a hook runs on over a move, and its press
/// comes behind the start.
#[rstest]
#[tokio::test]
async fn a_press_from_before_a_move_that_comes_behind_its_start_isnt_made(
    #[values(Moving::Configured, Moving::InTheGap, Moving::There)] moving: Moving,
    #[values(Way::Drop, Way::DropStack, Way::Swing, Way::LeftClick)] press: Way,
) {
    let mut scene = Scene::in_the_game();
    let seen = scene.session.game();

    moving.moves(&mut scene);
    scene.handed();
    let answer = within(scene.session.perform_in(seen, press.action())).await;
    scene.frames(3);

    let handed = scene.handed();
    assert_eq!(answer, Err(SessionError::NotInWorld));
    assert_eq!(count(&handed, press), 0, "{handed:?}");
}

/// What a hook presses that saw the next server is done there.
#[rstest]
#[tokio::test]
async fn a_press_for_the_game_the_bot_is_in_is_made(
    #[values(Way::Drop, Way::DropStack, Way::Swing, Way::LeftClick)] press: Way,
) {
    let mut scene = Scene::in_the_game();
    is_moved(&mut scene);
    scene.handed();
    let seen = scene.session.game();

    let answer = within(scene.session.perform_in(seen, press.action())).await;
    scene.frames(3);

    let handed = scene.handed();
    assert_eq!(answer, Ok(()));
    assert_eq!(count(&handed, press), 1, "{handed:?}");
}

/// The bot's own inventory opens for whoever asked in this game: the way to the host
/// thread may take as long as the move.
#[tokio::test]
async fn an_inventory_asked_for_before_a_move_doesnt_open_behind_it() {
    let mut scene = Scene::in_the_game();
    let session = scene.session.clone();
    let asked = session.menu(MenuCommand::OpenInventory);

    is_moved(&mut scene);
    let too_late = within(asked).await;
    let open = scene.open_window();
    let in_time = scene.session.menu(MenuCommand::OpenInventory).await;

    assert_eq!(too_late, Err(SessionError::NotInWorld.into()));
    assert_eq!(open, None);
    assert_eq!(in_time, Ok(()));
}

/// In the game it was asked for in, each is done as ever, and so is an action
/// that doesn't wait.
#[tokio::test]
async fn what_is_asked_for_in_the_game_the_bot_is_in_is_done() {
    let mut scene = Scene::in_the_game();
    is_moved(&mut scene);
    scene.handed();
    let seen = scene.session.game();
    let select = GameAction::SelectHotbarSlot {
        slot: 4.try_into().unwrap(),
    };

    let swing = within(scene.session.perform_in(seen, GameAction::SwingArm)).await;
    let text = "/ah sell 5".parse().unwrap();
    let line = within(scene.session.send_chat_in(seen, text, None)).await;
    let selection = scene.session.clone();
    let mut selection: Asked = Box::pin(async move { selection.perform_in(seen, select).await });
    let waits = polled(&mut selection).await;
    let _ = scene.session.observe().await;
    let handed = scene.paper_answers();
    let selection = within(selection).await;

    assert_eq!([swing, line, selection], [Ok(()); 3]);
    assert_eq!(waits, None, "behind the line");
    assert!(runs_a_command(&handed), "{handed:?}");
    assert_eq!(count(&handed, Way::Swing), 1, "{handed:?}");
}

/// Each move is one game further, and a respawn or a change of dimension on one
/// server is none.
#[tokio::test]
async fn the_sessions_game_is_another_one_from_a_moves_start_on() {
    let mut scene = Scene::in_the_game();
    let first = scene.session.game();

    scene.receives(&respawn());
    let after_a_respawn = scene.session.game();
    scene.is_configured_anew();
    let configured = scene.session.game();
    scene.joins_the_next_world();
    let there = scene.session.game();

    assert_eq!(after_a_respawn, first);
    assert_ne!(configured, first);
    assert_eq!(there, configured);
}

/// Until the next server has placed the bot there's nothing to see: what's left
/// of the last server is no picture of the next one, and a hook that saw it
/// would ask for the next server what it only knows of the last.
#[rstest]
#[tokio::test]
async fn nothing_is_seen_on_the_way_to_the_next_server(
    #[values(Moving::Configured, Moving::InTheGap, Moving::There)] moving: Moving,
) {
    let mut scene = Scene::in_the_game();
    scene.is_placed();
    let before = scene.session.observe().await.map(drop);

    moving.moves(&mut scene);
    let on_the_way = scene.session.observe().await.map(drop);

    assert_eq!(before, Ok(()));
    assert_eq!(on_the_way, Err(SessionError::NotInWorld));
}

/// Whether the bot had the server run a command.
fn runs_a_command(handed: &[ServerboundGamePacket]) -> bool {
    let command = |packet: &_| matches!(packet, ServerboundGamePacket::ChatCommand(_));
    handed.iter().any(command)
}

/// Longer than a server's answer takes, and shorter than anything that waits
/// for the bot's chat: the live case of a frozen server (`slow_trading`'s
/// `closing`) needs the command out some seconds into the freeze.
#[test]
fn a_text_waits_a_second_at_most() {
    assert_eq!(REPLY_PATIENCE, Duration::from_secs(1));
}

// --- A text and the hotbar slot in the bot's hand (P18.36) ---

/// How many of `packets` are what `way` sends.
fn count(packets: &[ServerboundGamePacket], way: Way) -> usize {
    packets.iter().filter(|packet| way.sends(packet)).count()
}

/// How many statistics requests are among `packets`.
fn questions(packets: &[ServerboundGamePacket]) -> usize {
    (packets.iter())
        .filter(|packet| asks_for_statistics(packet))
        .count()
}

/// The hotbar slots `packets` name, in order.
fn named_slots(packets: &[ServerboundGamePacket]) -> Vec<u16> {
    let named = packets.iter().filter_map(|packet| match packet {
        ServerboundGamePacket::SetCarriedItem(held) => Some(held.slot),
        _ => None,
    });
    named.collect()
}

/// Where the first packet `is` finds is among `packets`.
fn place(
    packets: &[ServerboundGamePacket],
    is: impl Fn(&ServerboundGamePacket) -> bool,
) -> Option<usize> {
    packets.iter().position(is)
}

/// A command that uses the item in the hand is run with the slot the server
/// has selected. It takes the slot's name and the command from two queues, so
/// the text waits for its word that it has read the name.
#[rstest]
#[tokio::test]
async fn a_text_right_behind_a_selection_waits_until_the_server_has_read_the_slot(
    #[values(Way::Command, Way::ChatLine)] text: Way,
) {
    let mut scene = Scene::in_the_game();
    scene.selects().await;

    let asked = scene.starts(text).await;
    let read = scene.paper_answers();

    assert_eq!(count(&read, text), 0, "it overtakes the slot: {read:?}");
    let named = place(&read, |packet| Way::HotbarSlot.sends(packet));
    let question = place(&read, asks_for_statistics);
    assert!(named.is_some() && named < question, "{read:?}");
    let asked = asked.expect("the text waits for the server's reply");
    assert_eq!(within(asked).await, Ok(()));
    let handed = scene.handed();
    assert_eq!(count(&handed, text), 1, "sent once: {handed:?}");
}

/// Once the server has said so, no later text waits or asks, however many
/// come, nor does one behind a selection of the slot it has already.
#[tokio::test]
async fn a_text_with_no_new_slot_before_it_costs_nothing() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    let first = scene.starts(Way::Command).await;
    scene.paper_answers();
    let first = within(first.expect("it waits for the slot's reply")).await;
    scene.frames(3);
    scene.handed();

    let second = within(Way::Command.ask(&scene).of(&scene.session)).await;
    let after_the_second = scene.handed();
    scene.selects().await;
    scene.frames(3);
    let third = within(Way::Command.ask(&scene).of(&scene.session)).await;
    let after_the_third = scene.handed();

    assert_eq!([first, second, third], [Ok(()); 3]);
    for sent in [after_the_second, after_the_third] {
        assert_eq!(count(&sent, Way::Command), 1, "{sent:?}");
        assert_eq!(count(&sent, Way::HotbarSlot), 0, "{sent:?}");
        assert!(!sent.iter().any(asks_for_statistics), "{sent:?}");
    }
}

/// A script closes a screen, selects a slot and sends a command, in one hook:
/// the slot goes out while the close's reply is still to come, so the text
/// waits for one round trip, not for two.
#[tokio::test]
async fn a_text_behind_a_close_and_a_selection_waits_for_both_together() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.selects().await;

    let asked = scene.starts(Way::Command).await;
    let first_trip = scene.handed();
    // The close's reply, and the slot's.
    scene.answers_a_request();
    let _ = scene.session.observe().await;
    let after_the_closes = scene.handed();
    scene.answers_a_request();
    let answer = within(asked.expect("the text waits for the server's replies")).await;

    let named = place(&first_trip, |packet| Way::HotbarSlot.sends(packet));
    let questions = first_trip
        .iter()
        .filter(|packet| asks_for_statistics(packet));
    assert!(named.is_some(), "{first_trip:?}");
    assert_eq!(questions.count(), 2, "{first_trip:?}");
    assert_eq!(count(&after_the_closes, Way::Command), 0);
    assert_eq!(answer, Ok(()));
    assert_eq!(count(&scene.handed(), Way::Command), 1);
}

/// Where a server that keeps a hand never says so, nobody knows what the
/// command would meet: it isn't sent, and its caller hears why. It asked once:
/// nobody waits for a reply to a second question. Once the word is there, the
/// next one goes out.
#[rstest]
#[tokio::test]
async fn a_text_isnt_sent_where_the_server_never_says_that_it_read_the_slot(
    #[values(Way::Command, Way::ChatLine)] text: Way,
) {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.holds(0);
    scene.selects().await;

    let refused = within(text.ask(&scene).of(&scene.session)).await;
    scene.frames(3);
    let handed = scene.handed();
    scene.answers_a_request();
    let next = within(text.ask(&scene).of(&scene.session)).await;

    assert_eq!(refused, Err(SessionError::SlotUnconfirmed));
    assert_eq!(count(&handed, text), 0, "{handed:?}");
    assert_eq!(questions(&handed), 1, "{handed:?}");
    assert_eq!(next, Ok(()));
    assert_eq!(count(&scene.handed(), text), 1);
}

/// A statistics reply that got lost leaves every later one a request behind
/// (P18.37). A text behind a selection asks once more then, and goes out: it
/// isn't refused until the bot reconnects.
#[tokio::test]
async fn a_text_behind_a_selection_gets_over_a_lost_reply() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::Close);
    // The reply to this close never comes.
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.handed();
    scene.selects().await;
    let mut asked = scene.starts(Way::Command).await;
    let mut trips = 0;

    let answer = within(async {
        while let Some(text) = &mut asked {
            if let Some(answer) = polled(text).await {
                return answer;
            }
            let read = scene.handed();
            for _ in read.iter().filter(|packet| asks_for_statistics(packet)) {
                trips += 1;
                scene.answers_a_request();
            }
            // A job's round trip, so the loop doesn't spin.
            let _ = scene.session.observe().await;
        }
        Ok(())
    })
    .await;

    assert_eq!(answer, Ok(()));
    assert_eq!(
        trips, 2,
        "its own question, and one more for the lost reply"
    );
}

/// When a server takes a selection back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TakenBack {
    BeforeTheText,
    WhileItWaits,
    /// The same, on a server that reads the selection only then, seconds after
    /// it was made.
    WhileItWaitsAndLate,
}

/// A plugin may take a selection back: the server names the old slot again,
/// before or after the text was asked for. A script's text was meant for the slot
/// the script selected, so it isn't sent, and its caller hears why.
#[rstest]
#[tokio::test]
async fn a_text_isnt_sent_where_the_server_took_the_selection_back(
    #[values(
        TakenBack::BeforeTheText,
        TakenBack::WhileItWaits,
        TakenBack::WhileItWaitsAndLate
    )]
    when: TakenBack,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    if when == TakenBack::WhileItWaitsAndLate {
        scene.frames(100);
    }
    let answer = if when == TakenBack::BeforeTheText {
        scene.frames(1);
        scene.holds(0);
        within(command_for(&scene, 4).of(&scene.session)).await
    } else {
        let asked = scene.starts_to(command_for(&scene, 4)).await;
        scene.holds(0);
        scene.answers_a_request();
        within(asked.expect("the text waits for the server's reply")).await
    };
    scene.frames(3);

    assert_eq!(answer, Err(SessionError::AnotherSlot));
    assert_eq!(count(&scene.handed(), Way::Command), 0);
}

/// A user's text is meant for no slot: it goes out with the one the bot has,
/// once the server's word is there.
#[rstest]
#[tokio::test]
async fn a_users_text_goes_out_where_the_server_took_the_selection_back(
    #[values(TakenBack::BeforeTheText, TakenBack::WhileItWaits)] when: TakenBack,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    if when == TakenBack::BeforeTheText {
        scene.frames(1);
        scene.holds(0);
    }
    let mut asked = scene.starts(Way::Command).await;
    if when == TakenBack::WhileItWaits {
        scene.holds(0);
    }

    let mut sent = Vec::new();
    let answer = within(async {
        while let Some(text) = &mut asked {
            if let Some(answer) = polled(text).await {
                return answer;
            }
            sent.extend(scene.paper_answers());
            let _ = scene.session.observe().await;
        }
        Ok(())
    })
    .await;
    sent.extend(scene.handed());

    assert_eq!(answer, Ok(()));
    assert_eq!(
        named_slots(&sent).last(),
        Some(&0),
        "the server has the bot's: {sent:?}"
    );
    assert_eq!(count(&sent, Way::Command), 1, "sent once: {sent:?}");
}

/// `/login a-password`, meant for the slot `meant`: a mode's, or a user's for
/// none.
fn text_for(scene: &Scene, meant: Option<u8>) -> Ask {
    match meant {
        Some(slot) => command_for(scene, slot),
        None => Way::Command.ask(scene),
    }
}

/// `/login a-password`, of a mode that had `slot` in the bot's hand.
fn command_for(scene: &Scene, slot: u8) -> Ask {
    Way::Command.ask(scene).meant_for(slot)
}

/// Once the fleet selected a slot, a text that was asked for with one slot in
/// the bot's hand isn't sent with another, and costs no question.
#[tokio::test]
async fn a_text_meant_for_another_slot_than_the_bots_isnt_sent() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    scene.frames(1);
    scene.holds(3);
    scene.frames(3);
    scene.handed();

    let for_another = within(command_for(&scene, 4).of(&scene.session)).await;
    let nothing = scene.handed();

    assert_eq!(for_another, Err(SessionError::AnotherSlot));
    assert_eq!(nothing, []);
}

/// Where the fleet never selected one, the slot is nobody's question: a lobby's
/// plugin that puts the bot on a slot of its own costs a script that never
/// touches the hotbar no line.
#[tokio::test]
async fn a_text_goes_out_where_the_server_moved_a_slot_nobody_selected() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.holds(3);
    scene.frames(3);
    scene.handed();

    let answer = within(command_for(&scene, 0).of(&scene.session)).await;

    assert_eq!(answer, Ok(()));
    let handed = scene.handed();
    assert_eq!(handed.len(), 1, "the command alone: {handed:?}");
}

/// A text may wait in the bot's chat queue while a proxy moves the bot: one
/// that's meant for a slot the fleet selected before the move isn't sent with
/// the slot the next server gives.
#[tokio::test]
async fn a_text_for_a_slot_from_before_a_move_isnt_sent_with_the_next_servers() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    scene.frames(1);
    scene.is_configured_anew();
    scene.joins_the_next_world();
    scene.holds(0);
    scene.handed();

    let answer = within(command_for(&scene, 4).of(&scene.session)).await;

    assert_eq!(answer, Err(SessionError::AnotherSlot));
    assert_eq!(count(&scene.handed(), Way::Command), 0);
}

// --- A world whose server keeps no hand (P18.36, the review's finding 1) ---

/// Where a session's own log lines come from.
const THE_SESSION: &str = "fleet_mc::connector::session";

/// The line a session logs once where the server keeps no hand.
const NO_HAND: &str = "keeps no hotbar slot";

/// The bot selects slot 4 in a lobby that says nothing, and its first text has
/// waited for the server's word: whatever that text was, and with the packets
/// it took.
async fn in_a_lobby_after_the_first_text(
    patience: Duration,
) -> (Scene, Result<(), SessionError>, Vec<ServerboundGamePacket>) {
    log_capture::install().unwrap();
    let scene = Scene::with_patience(patience);
    scene.selects().await;
    let first = within(command_for(&scene, 4).of(&scene.session)).await;
    let handed = scene.handed();
    (scene, first, handed)
}

/// A login lobby may name no held slot and answer no statistics request: it
/// keeps no hand, so no command is run with an item there. The bot has to log
/// in all the same, whatever a mode selected before. The first text waits its
/// second for the server's word, and no later one waits or asks.
#[rstest]
#[tokio::test]
async fn a_text_goes_out_in_a_lobby_that_says_nothing_of_a_hand(
    #[values(None, Some(4))] meant: Option<u8>,
) {
    let patience = Duration::from_millis(50);
    let (scene, first, first_packets) = in_a_lobby_after_the_first_text(patience).await;

    let ask = || match meant {
        Some(slot) => command_for(&scene, slot),
        None => Way::Command.ask(&scene),
    };
    let second = within(ask().of(&scene.session)).await;
    let second_packets = scene.handed();

    assert_eq!(first, Ok(()));
    let named = place(&first_packets, |packet| Way::HotbarSlot.sends(packet));
    let sent = place(&first_packets, |packet| Way::Command.sends(packet));
    assert!(named.is_some() && named < sent, "{first_packets:?}");
    assert_eq!(questions(&first_packets), 1, "{first_packets:?}");
    assert_eq!(second, Ok(()));
    assert_eq!(second_packets.len(), 1, "alone: {second_packets:?}");
    assert_eq!(
        log_capture::count_at(THE_SESSION, Level::INFO, NO_HAND),
        1,
        "one line a session"
    );
}

/// Nor does a selection wait behind a text there, or ask.
#[tokio::test]
async fn a_selection_behind_a_text_waits_for_nothing_in_such_a_lobby() {
    let (mut scene, first, _) = in_a_lobby_after_the_first_text(Duration::from_millis(50)).await;

    let zero = GameAction::SelectHotbarSlot {
        slot: HotbarSlot::FIRST,
    };
    let selected = within(scene.session.perform(zero)).await;
    scene.frames(1);
    let handed = scene.handed();

    assert_eq!([first, selected], [Ok(()); 2]);
    assert_eq!(questions(&handed), 0, "{handed:?}");
}

/// A mode's text for another slot isn't sent there either.
#[tokio::test]
async fn a_text_for_another_slot_isnt_sent_in_such_a_lobby() {
    let (scene, first, _) = in_a_lobby_after_the_first_text(Duration::from_millis(50)).await;

    let for_another = within(command_for(&scene, 2).of(&scene.session)).await;

    assert_eq!(first, Ok(()));
    assert_eq!(for_another, Err(SessionError::AnotherSlot));
    assert_eq!(scene.handed(), []);
}

/// What shows that a server keeps a hand after all.
#[derive(Debug, Clone, Copy)]
enum Shows {
    /// It names the held slot.
    Slot,
    /// It answers a request.
    Reply,
    /// It sent one of the two, or a packet without a name, and azalea couldn't
    /// read it.
    UnreadSlot,
    UnreadReply,
    UnreadUnnamed,
    /// The bot is in another world.
    World,
}

/// From then on nothing goes out without the server's word: that ends a
/// lobby's rule at once.
#[rstest]
#[tokio::test]
async fn a_server_that_shows_a_hand_after_all_is_waited_for_again(
    #[values(
        Shows::Slot,
        Shows::Reply,
        Shows::UnreadSlot,
        Shows::UnreadReply,
        Shows::UnreadUnnamed,
        Shows::World
    )]
    shows: Shows,
) {
    /// `packet` with a body that ends after its first byte.
    fn cut_short(packet: &ClientboundGamePacket) -> Vec<u8> {
        let mut bytes = sent(packet);
        bytes.pop();
        bytes
    }
    let (mut scene, first, _) = in_a_lobby_after_the_first_text(Duration::from_millis(50)).await;
    let held = ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 0 });
    match shows {
        Shows::Slot => scene.holds(0),
        Shows::Reply => scene.answers_a_request(),
        Shows::UnreadSlot => scene.receives_all([cut_short(&held)]),
        Shows::UnreadReply => scene.receives_all([cut_short(&reply())]),
        Shows::UnreadUnnamed => scene.receives_all([vec![0xff, 0x7f]]),
        Shows::World => {
            scene.is_configured_anew();
            scene.joins_the_next_world();
        }
    }
    let two = GameAction::SelectHotbarSlot {
        slot: 2.try_into().unwrap(),
    };
    assert_eq!(within(scene.session.perform(two)).await, Ok(()));
    scene.handed();

    let asked = scene.starts_to(command_for(&scene, 2)).await;
    let handed = scene.handed();

    assert_eq!(first, Ok(()));
    assert!(asked.is_some(), "it waits: {handed:?}");
    assert_eq!(questions(&handed), 1, "{handed:?}");
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
}

/// A server that answers late is no lobby: its first answer proves the slot, or
/// the text isn't sent.
#[tokio::test]
async fn a_server_that_keeps_a_hand_is_never_taken_for_a_lobby() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.holds(0);
    scene.selects().await;

    let mut refused = Vec::new();
    for _ in 0..3 {
        refused.push(within(command_for(&scene, 4).of(&scene.session)).await);
    }

    assert_eq!(refused, [Err(SessionError::SlotUnconfirmed); 3]);
    assert_eq!(count(&scene.handed(), Way::Command), 0);
}

// --- Between a configuration's end and the next login (P18.36, the second
// review's findings 1, 2 and 4) ---

/// The bot was moved, and the next server hasn't placed it yet.
fn between_two_worlds(patience: Duration) -> Scene {
    let mut scene = Scene::with_patience(patience);
    scene.holds(0);
    scene.is_configured_anew();
    scene.waits_for_the_next_login();
    scene.handed();
    scene
}

/// The server that has the bot next may take its time, and it says nothing
/// until then: that's no lobby. It has a slot of its own for the bot, and may
/// run the command before it reads the bot's. A text that needs the slot isn't
/// sent, and nothing is asked: a proxy may drop what comes that early, and the
/// lost reply would leave every later one of the game a question behind.
#[rstest]
#[tokio::test]
async fn before_the_next_login_a_text_behind_a_selection_waits_and_isnt_sent(
    #[values(None, Some(4))] meant: Option<u8>,
) {
    let scene = between_two_worlds(Duration::from_millis(50));
    scene.selects().await;

    let mut answers = Vec::new();
    for _ in 0..2 {
        let ask = match meant {
            Some(slot) => command_for(&scene, slot),
            None => Way::Command.ask(&scene),
        };
        answers.push(within(ask.of(&scene.session)).await);
    }
    let handed = scene.handed();

    assert_eq!(answers, [Err(SessionError::SlotUnconfirmed); 2]);
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(questions(&handed), 0, "{handed:?}");
}

/// The login wakes such a text: it asks the server that has the bot now, and
/// goes out with its word.
#[tokio::test]
async fn a_text_that_waited_for_the_login_goes_out_with_the_servers_word() {
    let mut scene = between_two_worlds(NO_END);
    // Named before slot 4 is, so the server may have either.
    let two = GameAction::SelectHotbarSlot {
        slot: 2.try_into().unwrap(),
    };
    assert_eq!(scene.session.perform(two).await, Ok(()));
    scene.frames(1);
    scene.selects().await;
    let asked = scene.starts_to(command_for(&scene, 4)).await;
    let mut asked = asked.expect("the text waits for the login");
    let before = scene.handed();

    let held = ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 4 });
    scene.receives_all([sent(&login(BOT)), sent(&held)]);
    let early = polled(&mut asked).await;
    let _ = scene.session.observe().await;
    let behind_the_login = scene.paper_answers();
    let answer = within(asked).await;

    assert_eq!(questions(&before), 0, "{before:?}");
    assert_eq!(early, None);
    assert_eq!(questions(&behind_the_login), 1, "{behind_the_login:?}");
    assert_eq!(
        count(&behind_the_login, Way::Command),
        0,
        "{behind_the_login:?}"
    );
    assert_eq!(answer, Ok(()));
}

/// Nor does a selection behind a text ask there. It goes out after its wait, as
/// it does where nobody answers.
#[tokio::test]
async fn before_the_next_login_a_selection_behind_a_text_asks_for_nothing() {
    let mut scene = between_two_worlds(Duration::from_millis(50));

    let text = within(Way::Command.ask(&scene).of(&scene.session)).await;
    let selection = within(Way::HotbarSlot.ask(&scene).of(&scene.session)).await;
    scene.frames(1);
    let handed = scene.handed();

    assert_eq!([text, selection], [Ok(()); 2]);
    assert_eq!(questions(&handed), 0, "{handed:?}");
    assert_eq!(count(&handed, Way::HotbarSlot), 1, "{handed:?}");
}

/// The server reads a text from before its login behind it, so a selection that
/// comes after the login still waits for it.
#[tokio::test]
async fn a_selection_after_the_login_waits_for_a_text_from_before_it() {
    let mut scene = between_two_worlds(NO_END);
    let text = within(Way::Command.ask(&scene).of(&scene.session)).await;
    scene.receives(&login(BOT));
    scene.holds(0);
    scene.handed();

    let selection = scene.starts(Way::HotbarSlot).await;
    let selection = now(selection.expect("a selection is a job of the host's")).await;
    let asked = scene.handed();
    scene.answers_a_request();
    let answer = match selection {
        Ok(waits) => (true, within(waits).await),
        Err(answer) => (false, answer),
    };

    assert_eq!(text, Ok(()));
    assert_eq!(questions(&asked), 1, "{asked:?}");
    assert_eq!(answer, (true, Ok(())));
}

/// The one way to a click or a close there is the bot's own inventory: no
/// server's screen can be open. Each has a question behind it, so it doesn't
/// open before the login.
#[tokio::test]
async fn before_the_next_login_the_bots_inventory_doesnt_open() {
    let mut scene = between_two_worlds(NO_END);

    let before = scene.session.menu(MenuCommand::OpenInventory).await;
    scene.receives(&login(BOT));
    let after = scene.session.menu(MenuCommand::OpenInventory).await;

    assert_eq!(before, Err(SessionError::NotInWorld.into()));
    assert_eq!(after, Ok(()));
}

/// azalea names slot 0 before the login, if it named another one last. The
/// server says which slot it saved for the bot, and reads that name behind its
/// own word: it has slot 0 then. So its word proves nothing yet.
#[tokio::test]
async fn a_slot_azalea_named_before_the_login_is_no_proof_of_the_servers() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    scene.frames(1);
    scene.is_configured_anew();
    scene.waits_for_the_next_login();
    scene.frames(1);
    let before = scene.handed();

    let held = ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 4 });
    scene.receives_all([sent(&login(BOT)), sent(&held)]);
    scene.selects().await;
    let asked = scene.starts_to(command_for(&scene, 4)).await;
    let behind_the_login = scene.paper_answers();
    let answer = match asked {
        Some(asked) => (true, within(asked).await),
        None => (false, Ok(())),
    };

    let last = named_slots(&before).last().copied();
    assert_eq!(last, Some(0), "azalea's own: {before:?}");
    assert_eq!(
        named_slots(&behind_the_login),
        [4],
        "it's news: {behind_the_login:?}"
    );
    assert_eq!(
        count(&behind_the_login, Way::Command),
        0,
        "{behind_the_login:?}"
    );
    assert_eq!(answer, (true, Ok(())));
}

// --- A slot from before a move, and azalea's own (P18.36, the third review's
// finding 1) ---

/// The fleet selected `slot`, and the bot was moved: the next server hasn't
/// placed it yet. azalea's new inventory has slot 0 selected.
async fn moved_with(slot: u8, patience: Duration) -> Scene {
    let mut scene = Scene::with_patience(patience);
    scene.holds(3);
    scene.selects_slot(slot).await;
    scene.frames(1);
    scene.is_configured_anew();
    scene.waits_for_the_next_login();
    scene.handed();
    scene
}

/// A text that waited in the bot's chat queue has its turn before the next
/// login. The slot the bot shows is azalea's own, and the next server may have
/// any: the text waits for the login, and isn't sent if that takes too long.
#[rstest]
#[tokio::test]
async fn before_the_next_login_a_text_for_a_slot_from_before_waits_and_isnt_sent(
    #[values(0, 4)] slot: u8,
) {
    let scene = moved_with(slot, Duration::from_millis(50)).await;

    let answer = within(command_for(&scene, slot).of(&scene.session)).await;

    let handed = scene.handed();
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(questions(&handed), 0, "{handed:?}");
    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));
}

/// Nor is one that waited for the last server's word as the move began: it was
/// for that server, so it doesn't wait for the login (P18.37).
#[tokio::test]
async fn a_text_that_waits_as_a_move_begins_isnt_sent_before_the_next_login() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.holds(3);
    scene.selects_slot(0).await;
    let asked = scene.starts_to(command_for(&scene, 0)).await;
    scene.is_configured_anew();
    scene.waits_for_the_next_login();

    let answer = within(asked.expect("the text waits for the server's reply")).await;

    let handed = scene.handed();
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(questions(&handed), 1, "the last server's: {handed:?}");
    assert_eq!(answer, Err(SessionError::NotInWorld));
}

/// The login says nothing of the slot, and the server's word for it may be read
/// a frame later. Until then the slot is azalea's own: the text asks, and names
/// no slot to a server that has one for the bot. The reply comes behind the
/// server's word, and the text goes out only with the slot it's meant for.
#[rstest]
#[case::the_same_slot(0, Ok(()))]
#[case::another_slot(5, Err(SessionError::AnotherSlot))]
#[tokio::test]
async fn between_the_login_and_the_servers_slot_a_text_waits_for_its_word(
    #[case] held: u32,
    #[case] expected: Result<(), SessionError>,
    #[values(true, false)] asked_before_the_login: bool,
) {
    let mut scene = moved_with(0, NO_END).await;
    let asked = if asked_before_the_login {
        let asked = scene.starts_to(command_for(&scene, 0)).await;
        scene.receives(&login(BOT));
        asked
    } else {
        scene.receives(&login(BOT));
        scene.starts_to(command_for(&scene, 0)).await
    };
    let asked = now(asked.expect("a text is a job of the host's")).await;
    let _ = scene.session.observe().await;
    let behind_the_login = scene.handed();

    scene.holds(held);
    scene.answers_a_request();
    let answer = match asked {
        Ok(waits) => (true, within(waits).await),
        Err(answer) => (false, answer),
    };
    let handed = scene.handed();

    assert_eq!(questions(&behind_the_login), 1, "{behind_the_login:?}");
    assert!(
        named_slots(&behind_the_login).is_empty(),
        "{behind_the_login:?}"
    );
    assert_eq!(answer, (true, expected));
    let sent = usize::from(expected.is_ok());
    assert_eq!(count(&handed, Way::Command), sent, "{handed:?}");
}

/// The next server is a lobby that keeps no hand: it leaves the question open,
/// so a login there isn't held for good. The first text waits its second, and no
/// later one waits or asks. A hook that ran before the bot was placed saw the
/// last world's slot, and its text goes out too: the one the bot shows is
/// azalea's own, and no command is run with an item there.
#[rstest]
#[tokio::test]
async fn behind_a_move_a_text_gets_through_a_lobby_that_says_nothing_of_a_hand(
    #[values(0, 4)] slot: u8,
) {
    let mut scene = moved_with(4, Duration::from_millis(50)).await;
    scene.receives(&login(BOT));
    scene.handed();

    let first = within(command_for(&scene, slot).of(&scene.session)).await;
    let first_packets = scene.handed();
    let second = within(command_for(&scene, slot).of(&scene.session)).await;
    let second_packets = scene.handed();

    assert_eq!(first, Ok(()));
    assert_eq!(questions(&first_packets), 1, "{first_packets:?}");
    assert!(named_slots(&first_packets).is_empty(), "{first_packets:?}");
    assert_eq!(count(&first_packets, Way::Command), 1, "{first_packets:?}");
    assert_eq!(second, Ok(()));
    assert_eq!(second_packets.len(), 1, "alone: {second_packets:?}");
}

/// The next server gives the slot a text from before the move is meant for, as
/// servers do that share a player's inventory. It costs nothing, unless
/// azalea named slot 0 before the login: the server may read that behind its own
/// word, so the bot names its slot again and asks.
#[rstest]
#[case::azalea_named_none(0, 0)]
#[case::azalea_named_slot_0(4, 1)]
#[tokio::test]
async fn a_text_from_before_a_move_goes_out_with_the_same_slot_once_its_sure(
    #[case] slot: u8,
    #[case] asks: usize,
) {
    let mut scene = moved_with(slot, NO_END).await;
    let held = ClientboundSetHeldSlot { slot: slot.into() };
    let held = ClientboundGamePacket::SetHeldSlot(held);
    scene.receives_all([sent(&login(BOT)), sent(&held)]);
    scene.handed();

    let asked = scene.starts_to(command_for(&scene, slot)).await;
    let first = scene.paper_answers();
    let answer = match asked {
        Some(asked) => within(asked).await,
        None => Ok(()),
    };

    assert_eq!(answer, Ok(()));
    assert_eq!(questions(&first), asks, "{first:?}");
    assert_eq!(count(&first, Way::Command), 1 - asks, "{first:?}");
}

// --- Slots with nothing in them (P18.36, the user's rule of 2026-12-28) ---

/// Where the server doesn't say in time that it read the slot's name, no wrong
/// item can be used if there is none: with nothing in the slot the server has
/// by its last word, nor in the one the bot has, the text goes out once its
/// wait is over. Anything else in the way, and it isn't sent.
#[rstest]
#[case::nothing_in_both(Some(0), Some([1, 2].as_slice()), &[4], Ok(()))]
#[case::something_in_the_old_one(
    Some(0), Some([0].as_slice()), &[4], Err(SessionError::SlotUnconfirmed)
)]
#[case::something_in_the_new_one(
    Some(0), Some([4].as_slice()), &[4], Err(SessionError::SlotUnconfirmed)
)]
#[case::something_in_one_between(
    Some(0), Some([6].as_slice()), &[6, 4], Err(SessionError::SlotUnconfirmed)
)]
#[case::nobody_knows_whats_in_them(Some(0), None, &[4], Err(SessionError::SlotUnconfirmed))]
#[tokio::test]
async fn a_text_goes_out_unconfirmed_only_where_no_slot_in_question_holds_anything(
    #[case] held: Option<u32>,
    #[case] filled: Option<&[usize]>,
    #[case] selects: &[u8],
    #[case] expected: Result<(), SessionError>,
) {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    if let Some(filled) = filled {
        scene.has_stone_in(filled);
    }
    if let Some(held) = held {
        scene.holds(held);
    }
    for slot in selects {
        let slot = (*slot).try_into().unwrap();
        let select = GameAction::SelectHotbarSlot { slot };
        assert_eq!(scene.session.perform(select).await, Ok(()));
        // Its name goes out.
        scene.frames(2);
    }

    let asked = scene.starts_to(command_for(&scene, 4)).await;
    let at_once = scene.handed();
    let answer = within(asked.expect("the text waits for the server's word")).await;

    assert_eq!(count(&at_once, Way::Command), 0, "{at_once:?}");
    assert_eq!(answer, expected);
    let sent = scene.handed();
    assert_eq!(count(&sent, Way::Command), usize::from(expected.is_ok()));
    assert_eq!(questions(&sent), 0, "nothing more is asked: {sent:?}");
}

/// The bot's own command may fill the slots: `/kit`, and then a selection and
/// `/ah sell` on a server that stands still. It answered before, so it's no
/// lobby, and it runs the first command before the second.
#[rstest]
#[case::it_answered_before(true, Err(SessionError::SlotUnconfirmed))]
#[case::it_never_answers(false, Ok(()))]
#[tokio::test]
async fn slots_arent_empty_for_sure_behind_a_text_the_server_may_still_run(
    #[case] answered: bool,
    #[case] second: Result<(), SessionError>,
) {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.has_stone_in(&[]);
    scene.holds(0);
    if answered {
        scene.answers_a_request();
    }
    let kit = within(Way::Command.ask(&scene).of(&scene.session)).await;
    scene.selects().await;
    scene.frames(2);
    let first = scene.handed();

    let answer = within(command_for(&scene, 4).of(&scene.session)).await;

    assert_eq!(kit, Ok(()));
    assert_eq!(count(&first, Way::Command), 1, "{first:?}");
    assert_eq!(answer, second);
    let sent = count(&scene.handed(), Way::Command);
    assert_eq!(sent, usize::from(second.is_ok()));
}

/// The bot's own copy says that a slot is empty as soon as the bot dropped what
/// was in it, and for an item it swaps with the other hand's even before that.
/// The server may still have the item until it has read as much. Nor does a
/// screen the bot closed say for sure what went back into its slots.
#[rstest]
#[case::a_drop(Some(Key::DropStack))]
#[case::a_swap(Some(Key::SwapOffhand))]
#[case::a_close(None)]
#[tokio::test]
async fn a_slot_isnt_empty_for_sure_until_the_server_has_read_what_the_bot_did(
    #[case] press: Option<Key>,
) {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    let loaded = SendGamePacketEvent::new(scene.bot, ServerboundPlayerLoaded);
    scene.client.ecs.write().trigger(loaded);
    let filled: &[usize] = if press == Some(Key::DropStack) {
        &[4]
    } else {
        &[]
    };
    scene.has_stone_in(filled);
    scene.holds(0);
    scene.selects().await;
    scene.frames(2);
    if let Some(key) = press {
        let tap = GameAction::Tap(Input::Key(key));
        assert_eq!(scene.session.perform(tap).await, Ok(()));
    } else {
        scene.opens_for(Way::Close);
        assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
        // Its own inventory again, which the server told before it read that.
        scene.has_stone_in(&[]);
    }
    scene.frames(2);
    let copy = {
        let world = scene.client.ecs.read();
        let inventory = world.get::<Inventory>(scene.bot).unwrap();
        [36, 40_usize].map(|slot| inventory.inventory_menu.slot(slot).cloned())
    };

    let answer = within(command_for(&scene, 4).of(&scene.session)).await;

    assert_eq!(copy, [Some(ItemStack::Empty), Some(ItemStack::Empty)]);
    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));
    assert_eq!(count(&scene.handed(), Way::Command), 0);
}

// --- A reply that never came, and another world (P18.36, P18.37) ---

/// A lobby answers nothing, and a proxy moves the bot to a server that does:
/// the new game's replies are counted from its own first request. A click there
/// reads its fate at its reply, and so does every later one.
#[tokio::test]
async fn a_click_in_the_next_world_reads_its_fate_whatever_the_last_one_never_answered() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));
    // Behind the text it asks, and hears nothing.
    let selection = Way::HotbarSlot.ask(&scene).of(&scene.session);
    assert_eq!(within(selection).await, Ok(()));
    let unanswered = scene.handed();

    scene.is_configured_anew();
    scene.joins_the_next_world();
    scene.opens_for(Way::AnvilName);
    assert_eq!(Way::AnvilName.ask(&scene).of(&scene.session).await, Ok(()));
    scene.answers_a_request();
    let pending = {
        let world = scene.client.ecs.read();
        crate::menu::reply_owed(&world, scene.bot).is_some()
    };

    assert!(questions(&unanswered) > 0, "{unanswered:?}");
    assert!(!pending, "the click's reply was taken for a lost one's");
    assert_eq!(scene.fate().await, ClickFate::Ok);
}

/// A click whose reply can't come any more, since its game is over, has its
/// fate at once: its screen is gone.
#[tokio::test]
async fn a_click_that_waits_when_a_configuration_starts_is_replaced_at_once() {
    let mut scene = Scene::in_the_game();
    scene.opens_for(Way::AnvilName);
    assert_eq!(Way::AnvilName.ask(&scene).of(&scene.session).await, Ok(()));

    scene.is_configured_anew();
    let fate = tokio::time::timeout(Duration::from_secs(2), scene.fate()).await;

    assert_eq!(fate, Ok(ClickFate::Replaced));
}

/// A Paper server doesn't take a slot's name from a dead player, and says
/// nothing of it: the reply behind the name means nothing then. So the slot is
/// named again, and the text waits until a reply finds the bot alive.
#[tokio::test]
async fn a_text_behind_a_slot_that_was_read_from_a_dead_bot_waits_on() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    let asked = scene.starts(Way::Command).await;
    let mut asked = asked.expect("the text waits for the server's reply");
    scene.handed();

    scene.has_health(0.0);
    scene.answers_a_request();
    let while_dead = polled(&mut asked).await;
    let _ = scene.session.observe().await;
    let named_again = scene.handed();
    scene.has_health(20.0);
    scene.answers_a_request();
    let answer = match while_dead {
        Some(answer) => answer,
        None => within(asked).await,
    };

    assert_eq!(while_dead, None);
    assert_eq!(count(&named_again, Way::Command), 0, "{named_again:?}");
    let named = place(&named_again, |packet| Way::HotbarSlot.sends(packet));
    let question = place(&named_again, asks_for_statistics);
    assert!(named.is_some() && named < question, "{named_again:?}");
    assert_eq!(answer, Ok(()));
    assert_eq!(count(&scene.handed(), Way::Command), 1);
}

/// A script sees which slot it has then, and a text it sends is meant for that
/// one.
#[tokio::test]
async fn after_the_server_took_a_selection_back_a_text_for_the_old_slot_goes_out() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    scene.frames(1);
    scene.holds(0);
    let for_the_selection = within(command_for(&scene, 4).of(&scene.session)).await;

    let mut asked = scene.starts_to(command_for(&scene, 0)).await;
    let answer = within(async {
        while let Some(text) = &mut asked {
            if let Some(answer) = polled(text).await {
                return answer;
            }
            scene.paper_answers();
            let _ = scene.session.observe().await;
        }
        Ok(())
    })
    .await;

    assert_eq!(for_the_selection, Err(SessionError::AnotherSlot));
    assert_eq!(answer, Ok(()));
}

/// Two words may cross: the bot names slot 4, and the server, which hasn't read
/// that yet, names 0 by itself. The bot takes over 0, and the reply behind its
/// 4 says that the server has read it: the server has 4 then, until it reads
/// the bot's next name. So that name is news.
#[tokio::test]
async fn a_text_behind_a_name_that_crossed_the_servers_own_waits_for_its_word() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    // Its name goes out, and a request behind it.
    drop(scene.starts(Way::Command).await);
    scene.handed();

    // Both before the bot's next tick, which names 0.
    let zero = ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 0 });
    scene.receives_all([sent(&zero), sent(&reply())]);
    let handed = scene.handed();
    let asked = scene.starts_to(command_for(&scene, 0)).await;
    let read = scene.paper_answers();

    let named = handed.iter().filter_map(|packet| match packet {
        ServerboundGamePacket::SetCarriedItem(held) => Some(held.slot),
        _ => None,
    });
    assert_eq!(named.collect::<Vec<_>>(), [0], "{handed:?}");
    assert_eq!(
        count(&read, Way::Command),
        0,
        "it overtakes the slot: {read:?}"
    );
    let asked = asked.expect("the text waits for the server's reply");
    assert_eq!(within(asked).await, Ok(()));
}

/// A server that selects a slot by itself later is a server's own business:
/// a text goes out at once, as before.
#[tokio::test]
async fn a_slot_the_server_selects_holds_no_text() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.holds(3);
    scene.frames(3);
    scene.handed();

    let asked = within(Way::Command.ask(&scene).of(&scene.session)).await;

    assert_eq!(asked, Ok(()));
    let handed = scene.handed();
    assert_eq!(handed.len(), 1, "the command alone: {handed:?}");
}

/// After a death a vanilla server says nothing of the slot it has selected,
/// and it isn't always the bot's (ADR-0063, B4). A text that comes before the
/// bot's own tick names it.
#[tokio::test]
async fn a_text_after_a_death_waits_until_the_server_has_read_the_slot_again() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.selects().await;
    let first = scene.starts(Way::Command).await;
    scene.paper_answers();
    let first = within(first.expect("it waits for the slot's reply")).await;
    scene.frames(1);
    scene.receives(&respawn());
    scene.handed();

    let asked = scene.starts(Way::Command).await;
    let read = scene.paper_answers();

    assert_eq!(first, Ok(()));
    assert_eq!(count(&read, Way::Command), 0, "{read:?}");
    assert_eq!(count(&read, Way::HotbarSlot), 1, "{read:?}");
    let asked = asked.expect("the text waits for the server's reply");
    assert_eq!(within(asked).await, Ok(()));
}

/// In another world nothing that was selected before it counts: the server
/// names its slot there, and a text costs nothing.
#[tokio::test]
async fn a_selection_before_a_configuration_holds_no_text_after_it() {
    let mut scene = Scene::in_the_game();
    scene.selects().await;
    scene.frames(1);
    scene.is_configured_anew();
    scene
        .client
        .ecs
        .write()
        .entity_mut(scene.bot)
        .insert(JoinedClientBundle::default());
    scene.handed();

    let asked = within(Way::Command.ask(&scene).of(&scene.session)).await;

    assert_eq!(asked, Ok(()));
    let handed = scene.handed();
    assert_eq!(handed.len(), 1, "the command alone: {handed:?}");
}

/// `menu.close(); chat.send(…); hotbar.select(n)`: the text waits for the
/// close's reply, and is meant for the slot before. So the selection waits
/// behind the text, and until the server has said that it has read it: a
/// server may take the slot's name ahead of a command that went out before.
#[tokio::test]
async fn a_selection_behind_a_text_that_waits_goes_out_once_the_server_has_read_the_text() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let text = scene.starts(Way::Command).await;
    let selection = scene.starts(Way::HotbarSlot).await;
    let selection = now(selection.expect("a selection is a job of the host's")).await;
    let selection = selection.expect("the selection waits behind the text");
    scene.frames(3);
    let before_the_reply = scene.handed();

    // The close's reply: the text goes out, and nothing of the selection.
    scene.answers_a_request();
    let text = within(text.expect("the text waits for the close's reply")).await;
    let selection = now(selection).await;
    let selection = selection.expect("the selection waits for the server's word");
    let _ = scene.session.observe().await;
    scene.frames(3);
    let behind_the_text = scene.handed();
    // The reply behind the text.
    scene.answers_a_request();
    let selection = within(selection).await;
    scene.frames(3);
    let at_last = scene.handed();

    assert_eq!(count(&before_the_reply, Way::HotbarSlot), 0);
    assert_eq!(text, Ok(()));
    let sent = place(&behind_the_text, |packet| Way::Command.sends(packet));
    let question = place(&behind_the_text, asks_for_statistics);
    assert!(sent.is_some() && sent < question, "{behind_the_text:?}");
    assert_eq!(count(&behind_the_text, Way::HotbarSlot), 0);
    assert_eq!(selection, Ok(()));
    assert_eq!(count(&at_last, Way::HotbarSlot), 1, "{at_last:?}");
}

/// The same behind a text that waits for the bot's chat to be signed.
#[tokio::test]
async fn a_selection_behind_a_line_that_waits_for_its_signature_waits_too() {
    let mut scene = Scene::in_the_game();
    let joined = Some(tokio::time::Instant::now());
    let signs = |signing| {
        scene.signing.send_replace(SigningState {
            signing,
            in_game_since: joined,
        });
    };
    signs(Signing::Pending);
    let line = scene.starts(Way::ChatLine).await;
    let selection = scene.starts(Way::HotbarSlot).await;
    let selection = now(selection.expect("a selection is a job of the host's")).await;
    let selection = selection.expect("the selection waits behind the line");
    let too_early = scene.handed();

    signs(Signing::Ready);
    let line = within(line.expect("the line waits for its signature")).await;
    let sent = scene.handed();
    let selection = now(selection).await;
    let selection = selection.expect("the selection waits for the server's word");
    let _ = scene.session.observe().await;
    scene.answers_a_request();
    let selection = within(selection).await;

    assert_eq!(too_early, []);
    assert_eq!(line, Ok(()));
    assert_eq!(count(&sent, Way::ChatLine), 1, "{sent:?}");
    assert_eq!(selection, Ok(()));
}

/// A text behind that selection keeps its place behind it: it's meant for the
/// new slot.
#[tokio::test]
async fn texts_and_a_selection_between_them_keep_their_order() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.opens_for(Way::Close);
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    let mut waiting: Vec<Asked> = Vec::new();
    for way in [Way::Command, Way::HotbarSlot, Way::ChatLine] {
        waiting.extend(scene.starts(way).await);
    }
    let mut sent = Vec::new();

    within(async {
        while !waiting.is_empty() {
            let read = scene.handed();
            for _ in read.iter().filter(|packet| asks_for_statistics(packet)) {
                scene.answers_a_request();
            }
            sent.extend(read);
            let mut still = Vec::new();
            for mut asked in core::mem::take(&mut waiting) {
                match polled(&mut asked).await {
                    Some(answer) => assert_eq!(answer, Ok(())),
                    None => still.push(asked),
                }
            }
            waiting = still;
            let _ = scene.session.observe().await;
        }
    })
    .await;
    sent.extend(scene.handed());

    let of = |way: Way| place(&sent, |packet| way.sends(packet));
    let (command, slot, line) = (of(Way::Command), of(Way::HotbarSlot), of(Way::ChatLine));
    assert!(
        command.is_some() && command < slot && slot < line,
        "{sent:?}"
    );
}

/// Where the bot sleeps, or `None` where it's awake, as the server tells it.
fn sleeps_at(bed: Option<BlockPos>) -> ClientboundGamePacket {
    const SLEEPING_POS: u8 = 14;
    ClientboundGamePacket::SetEntityData(ClientboundSetEntityData {
        id: BOT,
        packed_items: EntityMetadataItems(vec![EntityDataItem {
            index: SLEEPING_POS,
            value: EntityDataValue::OptionalBlockPos(bed),
        }]),
    })
}

const BED: BlockPos = BlockPos::new(3, 64, -1);

/// Nor does it take one from a sleeping player (`isImmobile`), and it says as
/// little of it. A reply that a frame reads together with the bot's waking up
/// may have been sent before.
#[rstest]
#[tokio::test]
async fn a_text_behind_a_slot_that_was_read_from_a_sleeping_bot_waits_on(
    #[values(false, true)] wakes_in_the_replys_frame: bool,
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.receives(&sleeps_at(Some(BED)));
    scene.selects().await;
    let asked = scene.starts(Way::Command).await;
    let mut asked = asked.expect("the text waits for the server's reply");
    scene.handed();

    if wakes_in_the_replys_frame {
        scene.receives_all([sent(&reply()), sent(&sleeps_at(None))]);
    } else {
        scene.answers_a_request();
    }
    let while_asleep = polled(&mut asked).await;
    let _ = scene.session.observe().await;
    let named_again = scene.handed();
    if !wakes_in_the_replys_frame {
        scene.receives(&sleeps_at(None));
    }
    let answer = match while_asleep {
        Some(answer) => answer,
        None => {
            within(async {
                loop {
                    if let Some(answer) = polled(&mut asked).await {
                        return answer;
                    }
                    scene.paper_answers();
                    scene.answers_a_request();
                    let _ = scene.session.observe().await;
                }
            })
            .await
        }
    };

    assert_eq!(while_asleep, None);
    assert_eq!(count(&named_again, Way::Command), 0, "{named_again:?}");
    let named = place(&named_again, |packet| Way::HotbarSlot.sends(packet));
    assert!(named.is_some(), "{named_again:?}");
    assert_eq!(answer, Ok(()));
}

/// A name the server got while the bot slept did nothing, and a reply after it
/// woke up says nothing of it: the bot names its slot anew once it's awake.
#[tokio::test]
async fn a_slot_named_in_a_bed_is_named_again_out_of_it() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.receives(&sleeps_at(Some(BED)));
    scene.selects().await;
    scene.frames(2);
    let in_the_bed = scene.handed();

    // The text asks behind the name from the bed, and the bot wakes up.
    let asked = scene.starts(Way::Command).await;
    let mut asked = asked.expect("the text waits for the server's reply");
    scene.receives(&sleeps_at(None));
    // The reply to that question: only the bed's name is before it.
    scene.answers_a_request();
    let too_early = polled(&mut asked).await;
    let _ = scene.session.observe().await;
    let out_of_it = scene.handed();
    scene.answers_a_request();
    scene.answers_a_request();
    let answer = match too_early {
        Some(answer) => answer,
        None => within(asked).await,
    };

    assert_eq!(count(&in_the_bed, Way::HotbarSlot), 1, "{in_the_bed:?}");
    assert_eq!(too_early, None);
    assert_eq!(count(&out_of_it, Way::Command), 0, "{out_of_it:?}");
    assert_eq!(count(&out_of_it, Way::HotbarSlot), 1, "{out_of_it:?}");
    assert_eq!(answer, Ok(()));
}

/// Only a name that goes out can overtake the text. The slot the server has
/// already goes out in none, and a selection long after the text overtakes
/// nothing: here no time counts as short.
#[rstest]
#[case::of_the_slot_it_has(Duration::from_secs(20), 4)]
#[case::long_after_the_text(Duration::ZERO, 0)]
#[tokio::test]
async fn a_selection_that_cant_overtake_a_text_costs_nothing(
    #[case] patience: Duration,
    #[case] held: u32,
) {
    let mut scene = Scene::with_patience(patience);
    scene.holds(held);
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));
    scene.handed();

    let selected = within(Way::HotbarSlot.ask(&scene).of(&scene.session)).await;

    assert_eq!(selected, Ok(()));
    let handed = scene.handed();
    assert!(!handed.iter().any(asks_for_statistics), "{handed:?}");
}

/// A server that never answers holds no selection for longer than a text's own
/// wait, counted from when the text went out.
#[tokio::test]
async fn a_selection_behind_a_text_goes_out_after_the_wait_where_the_server_never_answers() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));

    let selected = within(Way::HotbarSlot.ask(&scene).of(&scene.session)).await;
    scene.frames(3);

    assert_eq!(selected, Ok(()));
    let handed = scene.handed();
    assert!(
        handed.iter().any(asks_for_statistics),
        "it asked: {handed:?}"
    );
    assert_eq!(count(&handed, Way::HotbarSlot), 1, "{handed:?}");
}

// --- What goes on by itself as a proxy moves the bot (P18.37) ---

const CART: MinecraftEntityId = MinecraftEntityId(77);

impl Scene {
    /// The server shows the bot a minecart within its reach, and hears that the
    /// bot's client has loaded.
    fn has_a_minecart_beside_it(&mut self) {
        let mut world = self.client.ecs.write();
        let cart = world
            .spawn(EntityBundle::new(
                uuid::Uuid::from_u128(77),
                CART,
                FEET + Vec3::new(1.0, 0.0, 0.0),
                EntityKind::Minecart,
                WorldName::new("minecraft:overworld"),
            ))
            .id();
        world
            .get_mut::<EntityIdIndex>(self.bot)
            .unwrap()
            .insert(CART, cart);
        world.entity_mut(self.bot).insert(HasClientLoaded);
    }

    /// The minecarts the bot clicked since the last call, in order.
    fn clicked(&self) -> Vec<MinecraftEntityId> {
        self.handed()
            .into_iter()
            .filter_map(|packet| match packet {
                ServerboundGamePacket::Interact(click) => Some(click.entity_id),
                _ => None,
            })
            .collect()
    }
}

/// A mount with no minecart in reach looks for one for ten seconds. Asked for on the
/// last server, it gets the bot into none on the next one, however the bot came
/// there.
#[rstest]
#[case::a_move(is_moved)]
#[case::a_login_into_the_running_game(|scene: &mut Scene| scene.receives(&login(BOT)))]
#[tokio::test]
async fn a_search_for_a_minecart_ends_with_the_server_it_was_asked_on(
    #[case] moves: impl FnOnce(&mut Scene),
) {
    let mut scene = Scene::in_the_game();
    let seen = scene.session.game();
    let mounted = within(scene.session.perform_in(seen, GameAction::Mount)).await;
    scene.frames(3);

    moves(&mut scene);
    scene.is_placed();
    scene.has_a_minecart_beside_it();
    scene.frames(3);

    assert_eq!((mounted, scene.clicked()), (Ok(()), vec![]));
}

/// A search asked for on the next server goes on there, also one that takes the place
/// of the last server's.
#[rstest]
#[tokio::test]
async fn a_search_for_a_minecart_asked_for_behind_a_move_finds_one_there(
    #[values(false, true)] one_before: bool,
) {
    let mut scene = Scene::in_the_game();
    if one_before {
        within(scene.session.perform(GameAction::Mount))
            .await
            .unwrap();
    }
    is_moved(&mut scene);
    scene.is_placed();
    let seen = scene.session.game();

    let mounted = within(scene.session.perform_in(seen, GameAction::Mount)).await;
    scene.frames(3);
    scene.has_a_minecart_beside_it();
    scene.frames(3);

    assert_eq!((mounted, scene.clicked()), (Ok(()), vec![CART]));
}

/// A respawn is no move: the bot is on the same server, and still wants in.
#[tokio::test]
async fn a_search_for_a_minecart_goes_on_over_a_respawn() {
    let mut scene = Scene::in_the_game();
    let mounted = within(scene.session.perform(GameAction::Mount)).await;

    scene.receives(&respawn());
    scene.is_placed();
    scene.has_a_minecart_beside_it();
    scene.frames(3);

    assert_eq!((mounted, scene.clicked()), (Ok(()), vec![CART]));
}

// --- A translator's server that doesn't answer (ADR-0075, L14) ---

/// What a Bedrock bot's translator tells of its server, on its channel.
fn servers_answers(told: u8) -> ClientboundGamePacket {
    ClientboundGamePacket::CustomPayload(ClientboundCustomPayload {
        identifier: "afkfleet:translator".into(),
        data: vec![2, told].into(),
    })
}

const ANSWERS: u8 = 1;
const ANSWERS_NEVER: u8 = 2;

/// At a server that never answers, the translator answers the bot's questions
/// itself once no menu is open. Such a reply says nothing of a slot: a command
/// behind a selection could overtake it, and the auction house would list the
/// wrong item. So it isn't sent, not even the next one, and nothing is asked.
#[rstest]
#[tokio::test]
async fn a_text_behind_a_selection_isnt_sent_where_the_translator_answers_for_the_server(
    #[values(Way::Command, Way::ChatLine)] text: Way,
) {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.holds(0);
    scene.receives(&servers_answers(ANSWERS_NEVER));
    scene.selects().await;
    // The question behind a close, and the translator's own reply.
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.answers_a_request();

    let mut refused = Vec::new();
    for _ in 0..2 {
        refused.push(within(text.ask(&scene).of(&scene.session)).await);
        scene.frames(1);
    }
    let handed = scene.handed();

    assert_eq!(refused, [Err(SessionError::SlotUnconfirmed); 2]);
    assert_eq!(count(&handed, text), 0, "{handed:?}");
    assert_eq!(questions(&handed), 1, "the close's alone: {handed:?}");
}

/// A server that answers after all: from then on its word counts again, and a
/// text that waits asks for it at once.
#[tokio::test]
async fn a_text_goes_out_once_the_translators_server_answers_after_all() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.receives(&servers_answers(ANSWERS_NEVER));
    scene.selects().await;
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.answers_a_request();
    scene.handed();
    let asked = scene.starts(Way::Command).await;
    let asked = asked.expect("the text waits");
    let before = scene.handed();

    scene.receives(&servers_answers(ANSWERS));
    let asked = now(asked).await.expect("it waits for the server's word");
    let _ = scene.session.observe().await;
    let handed = scene.paper_answers();
    let answer = within(asked).await;

    assert_eq!(questions(&before), 0, "{before:?}");
    assert_eq!(questions(&handed), 1, "{handed:?}");
    assert_eq!(count(&handed, Way::Command), 0, "{handed:?}");
    assert_eq!(answer, Ok(()));
    assert_eq!(count(&scene.handed(), Way::Command), 1);
}

/// Nor does such a reply say that the server has read a line: a selection
/// behind it waits its second, as where nobody answers, and isn't made at once.
#[tokio::test]
async fn a_selection_behind_a_text_waits_its_time_where_the_translator_answers_for_the_server() {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.receives(&servers_answers(ANSWERS_NEVER));
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));
    // The question behind a close, and the translator's own reply.
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));

    let selection = scene.starts(Way::HotbarSlot).await;
    scene.answers_a_request();
    let selection = selection.expect("a selection is a job of the host's");
    let waits = tokio::time::timeout(Duration::from_millis(200), selection).await;
    scene.frames(3);

    assert!(waits.is_err(), "{waits:?}");
    assert_eq!(count(&scene.handed(), Way::HotbarSlot), 0);
}

/// Such a server is no lobby without a hotbar, whatever it leaves unsaid.
#[tokio::test]
async fn a_translators_server_that_never_answers_is_no_lobby() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.receives(&servers_answers(ANSWERS_NEVER));
    scene.selects().await;
    tokio::time::sleep(Duration::from_millis(60)).await;

    let answer = within(Way::Command.ask(&scene).of(&scene.session)).await;

    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));
    assert_eq!(count(&scene.handed(), Way::Command), 0);
}

/// Nor is a selection made ahead of a line there, as in a lobby that has no hand
/// to change.
#[tokio::test]
async fn a_selection_behind_a_text_waits_where_a_translators_server_says_nothing() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.receives(&servers_answers(ANSWERS_NEVER));
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(Way::Command.ask(&scene).of(&scene.session).await, Ok(()));

    let selection = scene.starts(Way::HotbarSlot).await;

    assert!(selection.is_some_and(|_| count(&scene.handed(), Way::HotbarSlot) == 0));
    assert_eq!(scene.selected(), 0);
}

/// Nor does such a reply say that the server has read a drop: the slot that's
/// empty in the bot's copy may still hold the stack there.
#[tokio::test]
async fn a_slot_isnt_empty_for_sure_by_the_translators_own_reply() {
    let mut scene = Scene::with_patience(Duration::from_millis(50));
    let loaded = SendGamePacketEvent::new(scene.bot, ServerboundPlayerLoaded);
    scene.client.ecs.write().trigger(loaded);
    scene.has_stone_in(&[4]);
    scene.holds(0);
    scene.receives(&servers_answers(ANSWERS_NEVER));
    scene.selects().await;
    scene.frames(2);
    let tap = GameAction::Tap(Input::Key(Key::DropStack));
    assert_eq!(scene.session.perform(tap).await, Ok(()));
    scene.frames(2);
    scene.opens_an_anvil();
    assert_eq!(Way::Close.ask(&scene).of(&scene.session).await, Ok(()));
    scene.answers_a_request();
    scene.has_stone_in(&[]);

    let answer = within(command_for(&scene, 4).of(&scene.session)).await;

    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));
}

/// What is no such message changes nothing: another channel's, another
/// message's, or one that's too short or too long.
#[rstest]
#[case::another_channel("afkfleet:other", &[2, 2])]
#[case::another_message("afkfleet:translator", &[4])]
#[case::too_short("afkfleet:translator", &[2])]
#[case::too_long("afkfleet:translator", &[2, 2, 0])]
#[case::no_such_word("afkfleet:translator", &[2, 3])]
#[case::empty("afkfleet:translator", &[])]
#[tokio::test]
async fn what_isnt_the_translators_word_on_its_server_changes_nothing(
    #[case] channel: &str,
    #[case] data: &[u8],
) {
    let mut scene = Scene::in_the_game();
    scene.holds(0);
    scene.receives(&ClientboundGamePacket::CustomPayload(
        ClientboundCustomPayload {
            identifier: channel.into(),
            data: data.to_vec().into(),
        },
    ));
    scene.selects().await;

    let asked = scene.starts(Way::Command).await;
    scene.paper_answers();

    let answer = within(asked.expect("the text waits for the server's reply")).await;
    assert_eq!(answer, Ok(()));
}
