//! A bot's live facts on its App, with azalea's own packet handlers and
//! fleet-mc's menus behind them (Plan.md P18.7; ADR-0063).

use core::num::NonZeroUsize;
use core::time::Duration;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::app::App;
use azalea::client_inventory::SetSelectedHotbarSlotEvent;
use azalea::connection::RawConnection;
use azalea::core::attribute_modifier_operation::AttributeModifierOperation;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::GameMode;
use azalea::core::tick::GameTick;
use azalea::ecs::entity::Entity;
use azalea::ecs::observer::On;
use azalea::ecs::system::RunSystemOnce as _;
use azalea::entity::indexing::{EntityIdIndex, EntityUuidIndex};
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::Health as Points;
use azalea::entity::{
    HasClientLoaded, InLoadedChunk, LocalEntity, LookDirection, PlayerAbilities, Position,
};
use azalea::loading::player_loaded_packet;
use azalea::local_player::{Hunger, WorldHolder};
use azalea::packet::game::{
    DeathEvent, ReceiveGamePacketEvent, SendGamePacketEvent, WorldLoadedEvent, process_packet,
};
use azalea::player::GameProfileComponent;
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::config::{ClientboundConfigPacket, ClientboundFinishConfiguration};
use azalea::protocol::packets::game::c_update_attributes::AttributeSnapshot;
use azalea::protocol::packets::game::s_player_action::Action as PlayerAction;
use azalea::protocol::packets::game::{
    ClientboundAwardStats, ClientboundContainerClose, ClientboundContainerSetContent,
    ClientboundContainerSetSlot, ClientboundGamePacket, ClientboundMountScreenOpen,
    ClientboundOpenScreen, ClientboundOpenSignEditor, ClientboundRespawn, ClientboundSetHealth,
    ClientboundSetHeldSlot, ClientboundSetPlayerInventory, ClientboundStartConfiguration,
    ClientboundUpdateAttributes, ServerboundGamePacket,
};
use azalea::registry::builtin::{Attribute, ItemKind, MenuKind};
use azalea::registry::data::Enchantment;
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::components::{self, AttributeModifier};
use azalea::registry::item::{ItemStack, ItemStackData};
use azalea::world::{WorldName, Worlds};
use azalea::{ClientInformation, Event, FormattedText, InGameState, Vec3};
use fleet_core::live::{
    Food, Health, LiveFacts, LivePart, LiveParts, LiveSlot, LiveUpdate, MaxHealth, SlotValue,
    Vitals,
};
use fleet_core::mc::{MenuCommand, MenuView};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::menu::{Click, ClickGate, ClickKind, MenuAction, PerTick, ShiftBatch};
use fleet_core::script::{Input, Key};
use fleet_testkit::stopwatch::ManualStopwatch;
use rstest::rstest;

mod orders;

use super::{LivePlugin, read};
use crate::events::{EventSink, LivenessStamps, McEvents, bridge};
use crate::menu::MenuPlugin;
use crate::script::ScriptPlugin;
use crate::testing::{Written, login, mark, respawn, sent, sent_with, teleport};
use crate::unread::UnreadPlugin;

const BOT: MinecraftEntityId = MinecraftEntityId(7);
const FEET: Vec3 = Vec3::new(2.5, 64.0, -1.5);
/// A container's window, as a server numbers it.
const WINDOW: i32 = 3;
/// Another one's.
const OTHER: i32 = 4;
/// Where the bot's 36 slots start in a chest of three rows.
const CHEST_PLAYER: u16 = 27;

/// A game profile, any: azalea's handlers only copy its UUID. Its type is
/// left to inference, so fleet-mc names nothing of azalea's `auth` module
/// but `sessionserver` and `certs` (`.claude/rules/rust.md`).
fn any_profile<T: Default>() -> T {
    T::default()
}

/// An App with fleet-mc's plugins that the facts are read behind, and a bot
/// that has entered the game and heard nothing yet. azalea's own defaults
/// are there: 20 food, 1 health and an inventory of empty slots. The bot has
/// what azalea's own handlers need of a session, a world change's included.
struct Scene {
    app: App,
    bot: Entity,
    /// What an action's wait is measured by: it moves only as a test says.
    clock: ManualStopwatch,
    _sink: EventSink,
    events: McEvents,
    /// Keeps the bot's world alive: azalea's `Worlds` holds it only weakly.
    _world: Box<dyn core::any::Any>,
}

impl Scene {
    fn new() -> Self {
        let (sink, events) = bridge(
            "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
            NonZeroUsize::new(16).unwrap(),
            Arc::default(),
            Arc::new(LivenessStamps::new(Instant::now())),
        );
        sink.forward(&Event::Spawn);
        let mut app = App::new();
        app.add_message::<DeathEvent>()
            .add_message::<azalea::packet::config::ReceiveConfigPacketEvent>()
            .add_message::<azalea::packet::login::ReceiveLoginPacketEvent>()
            .add_message::<WorldLoadedEvent>()
            .init_resource::<EntityUuidIndex>();
        app.add_plugins((
            azalea::connection::ConnectionPlugin,
            UnreadPlugin {
                placed: crate::connector::placed,
            },
            azalea::client_inventory::InventoryPlugin,
            ScriptPlugin(sink.control()),
            MenuPlugin(sink.control()),
            LivePlugin,
        ));
        let mut worlds = Worlds::new();
        let overworld = WorldName::new("minecraft:overworld");
        let world = worlds.get_or_insert(overworld.clone(), 384, -64, &VANILLA_REGISTRIES);
        app.insert_resource(worlds);
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                InLoadedChunk,
                BOT,
                Position::new(FEET),
                LookDirection::new(90.0, -12.5),
                overworld,
                Inventory::default(),
                PlayerAbilities::default(),
                RawConnection::new_networkless(ConnectionProtocol::Game),
                InGameState,
                Points(1.0),
                Hunger::default(),
                (
                    GameProfileComponent(any_profile()),
                    ClientInformation::default(),
                    EntityIdIndex::default(),
                ),
            ))
            .id();
        app.world_mut()
            .entity_mut(bot)
            .insert(WorldHolder::new(bot, Arc::clone(&world)));
        app.update();
        let clock = ManualStopwatch::standing();
        crate::menu::set_clock(app.world_mut(), bot, clock.clone());
        Self {
            app,
            bot,
            clock,
            _sink: sink,
            events,
            _world: Box::new(world),
        }
    }

    /// A bot the server has told everything: 13.5 health, 17 food, its
    /// attributes, its place, and an inventory that [`own`] describes.
    fn told() -> Self {
        let mut scene = Self::new();
        scene.reads_only(login(BOT));
        scene.receives(held(0));
        scene.content(0, own());
        scene.reads_only(health(13.5, 17));
        scene.reads_only(attributes(BOT, &[(Attribute::MovementSpeed, 0.1, vec![])]));
        scene.placed();
        scene
    }

    /// The server says where the bot is, and a game tick passes, in which
    /// the bot's client has loaded.
    fn placed(&mut self) {
        self.reads_only(teleport(FEET));
        self.loads();
        self.app.world_mut().run_schedule(GameTick);
    }

    /// The server sends `packet`: azalea's own handler runs, then the frame
    /// that reads it, as in a session.
    fn receives(&mut self, packet: ClientboundGamePacket) {
        process_packet(self.app.world_mut(), self.bot, &packet);
        self.reads_only(packet);
    }

    /// Only fleet-mc's frame reads `packet`: for one azalea's handler needs
    /// more of a session than this App has.
    fn reads_only(&mut self, packet: ClientboundGamePacket) {
        self.app.world_mut().write_message(ReceiveGamePacketEvent {
            entity: self.bot,
            packet: Arc::new(packet),
        });
        self.app.update();
    }

    /// A frame in which the server's `packets` come as bytes: azalea's own
    /// reader reads them, or can't, and its own handlers take what it read.
    fn frame(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) {
        self.app
            .world_mut()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .extend(packets.into_iter().map(Vec::into_boxed_slice));
        self.app.update();
    }

    /// The server sends bytes azalea's reader can't read.
    fn cant_read(&mut self, bytes: Vec<u8>) {
        self.frame([bytes]);
    }

    fn opens(&mut self, kind: MenuKind) {
        self.receives(opening(kind));
    }

    fn content(&mut self, window: i32, items: Vec<ItemStack>) {
        self.receives(content(window, items));
    }

    fn slot(&mut self, window: i32, slot: u16, item: ItemStack) {
        self.receives(slot_of(window, slot, item));
    }

    fn closes(&mut self) {
        self.receives(closing());
    }

    /// The bot closes the open screen itself, and the server hasn't
    /// answered yet.
    fn bot_closes(&mut self) {
        let open = self.view().screen.expect("a screen is open").id();
        self.command(MenuCommand::Close(open));
    }

    /// The bot selects a hotbar slot, and a game tick passes, in which azalea
    /// tells the server if it isn't the last one it told.
    fn selects(&mut self, slot: u8) {
        let entity = self.bot;
        let world = self.app.world_mut();
        world.trigger(SetSelectedHotbarSlotEvent { entity, slot });
        world.run_schedule(GameTick);
    }

    /// The bot's client has loaded, and azalea's own system says so to the
    /// server: once, until a respawn or the session's end. So a server the
    /// bot is moved to never hears it.
    fn loads(&mut self) {
        let world = self.app.world_mut();
        world.run_system_once(player_loaded_packet).unwrap();
    }

    /// The hotbar slots the bot names to the server from now on.
    fn named(&mut self) -> Arc<Mutex<Vec<u16>>> {
        let named = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&named);
        self.app.add_observer(move |sent: On<SendGamePacketEvent>| {
            if let ServerboundGamePacket::SetCarriedItem(held) = &sent.packet {
                heard.lock().unwrap().push(held.slot);
            }
        });
        named
    }

    /// The bot taps `key`, as a script has it.
    fn taps(&mut self, key: Key) {
        let tap = GameAction::Tap(Input::Key(key));
        crate::script::act(self.app.world_mut(), self.bot, tap).unwrap();
    }

    /// How many the live facts know in the hotbar's slot `slot`, and how many
    /// a script reads there; an empty slot is 0.
    fn counts(&self, of_hotbar: u16) -> (Option<u32>, u32) {
        let index = 36 + of_hotbar;
        let known = match self.facts().slot(slot(index)) {
            SlotValue::NotKnown => None,
            SlotValue::Empty => Some(0),
            SlotValue::Item(item) => Some(item.item().count().get()),
        };
        let inventory = self.view().inventory;
        let script = inventory.slot(index).and_then(|slot| slot.item());
        (known, script.map_or(0, |item| item.count().get()))
    }

    /// The hotbar slot the bot has selected, which it acts with and a script
    /// reads.
    fn selected(&self) -> u8 {
        let world = self.app.world();
        (world.get::<Inventory>(self.bot).unwrap()).selected_hotbar_slot
    }

    fn command(&mut self, command: MenuCommand) {
        crate::menu::perform(self.app.world_mut(), self.bot, command).unwrap();
    }

    /// The bot dies: azalea closes what it has open and sends nothing.
    fn dies(&mut self) {
        let entity = self.bot;
        self.app.world_mut().write_message(DeathEvent {
            entity,
            packet: None,
        });
        self.app.update();
    }

    /// A click of `kind` on slot `slot` of the open screen.
    fn clicks(&mut self, kind: ClickKind, slot: u16) {
        let screen = self.view().screen.expect("a screen is open");
        let click = Click::on(&screen, kind, slot).unwrap();
        self.command(MenuCommand::Act(MenuAction::Click(click)));
    }

    /// A game tick, `after` the last thing that happened.
    fn ticks(&mut self, after: Duration) {
        self.clock.advance(after);
        self.app.world_mut().run_schedule(GameTick);
    }

    /// A chest whose content shows the bot's 36 slots as they are.
    fn chest(&mut self) {
        self.opens(MenuKind::Generic9x3);
        self.content(WINDOW, chest(27, &own()[9..45]));
    }

    fn facts(&self) -> LiveFacts {
        read(self.app.world(), self.bot, LiveParts::ALL)
    }

    fn view(&self) -> MenuView {
        crate::menu::view(self.app.world(), self.bot)
    }
}

/// The bot's window 0: a worn helmet, gravel in slot 9, dirt in the first
/// hotbar slot, torches in the offhand; the rest is empty.
fn own() -> Vec<ItemStack> {
    let mut items = vec![ItemStack::Empty; 46];
    items[5] = ItemStack::new(ItemKind::IronHelmet, 1);
    items[9] = ItemStack::new(ItemKind::Gravel, 9);
    items[36] = ItemStack::new(ItemKind::Dirt, 36);
    items[45] = ItemStack::new(ItemKind::Torch, 45);
    items
}

/// A container's content: `of_its_own` slots with stone, then the bot's.
fn chest(of_its_own: usize, bots: &[ItemStack]) -> Vec<ItemStack> {
    let mut items = vec![ItemStack::new(ItemKind::Stone, 1); of_its_own];
    items.extend_from_slice(bots);
    items
}

/// Another inventory than [`own`]: as many stone in each slot as its number.
fn other() -> Vec<ItemStack> {
    (0..46)
        .map(|index| ItemStack::new(ItemKind::Stone, index))
        .collect()
}

fn diamonds(count: i32) -> ItemStack {
    ItemStack::new(ItemKind::Diamond, count)
}

fn opening(kind: MenuKind) -> ClientboundGamePacket {
    opening_in(WINDOW, kind)
}

fn opening_in(window: i32, kind: MenuKind) -> ClientboundGamePacket {
    ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
        container_id: window,
        menu_type: kind,
        title: FormattedText::from("Chest"),
    })
}

/// A mount's screen, which azalea leaves out: the bot has no such window.
fn mounts_opening(window: i32) -> ClientboundGamePacket {
    ClientboundGamePacket::MountScreenOpen(ClientboundMountScreenOpen {
        container_id: window,
        inventory_columns: 5,
        entity_id: MinecraftEntityId(11),
    })
}

fn content(window: i32, items: Vec<ItemStack>) -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: window,
        state_id: 1,
        items,
        carried_item: ItemStack::Empty,
    })
}

fn slot_of(window: i32, slot: u16, item: ItemStack) -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: window,
        state_id: 9,
        slot,
        item_stack: item,
    })
}

/// A slot of the bot's inventory as a packet of its own numbers it.
fn slot_by_itself(slot: u32, item: ItemStack) -> ClientboundGamePacket {
    ClientboundGamePacket::SetPlayerInventory(ClientboundSetPlayerInventory {
        slot,
        contents: item,
    })
}

fn closing() -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerClose(ClientboundContainerClose {
        container_id: WINDOW,
    })
}

/// The reply to the statistics request behind a click or a close.
fn reply() -> ClientboundGamePacket {
    ClientboundGamePacket::AwardStats(ClientboundAwardStats {
        stats: HashMap::new(),
    })
}

fn sign_editor() -> ClientboundGamePacket {
    ClientboundGamePacket::OpenSignEditor(ClientboundOpenSignEditor {
        pos: azalea::BlockPos::new(3, 64, -2),
        slot: azalea::protocol::common::sign_text_slot::SignTextSlot::Front,
    })
}

fn held(slot: u32) -> ClientboundGamePacket {
    ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot })
}

/// A respawn that keeps what `data_to_keep` says: nothing after a death, the
/// attributes out of the End, and all of the bot's data into another
/// dimension.
fn respawn_keeping(data_to_keep: u8) -> ClientboundGamePacket {
    let ClientboundGamePacket::Respawn(packet) = respawn() else {
        unreachable!("a respawn is one");
    };
    ClientboundGamePacket::Respawn(ClientboundRespawn {
        data_to_keep,
        ..packet
    })
}

/// The server configures the bot anew, as a proxy does that moves it to
/// another server.
fn start_configuration() -> Vec<u8> {
    sent(&ClientboundGamePacket::StartConfiguration(
        ClientboundStartConfiguration,
    ))
}

/// The configuration's end, after which the new server's login comes.
fn finish_configuration() -> Vec<u8> {
    sent(&ClientboundConfigPacket::FinishConfiguration(
        ClientboundFinishConfiguration,
    ))
}

fn health(health: f32, food: u32) -> ClientboundGamePacket {
    ClientboundGamePacket::SetHealth(ClientboundSetHealth {
        health,
        food,
        saturation: 0.0,
    })
}

/// What the server says of an entity's attributes: each with its base and
/// its modifiers.
fn attributes(
    entity_id: MinecraftEntityId,
    values: &[(Attribute, f64, Vec<AttributeModifier>)],
) -> ClientboundGamePacket {
    ClientboundGamePacket::UpdateAttributes(ClientboundUpdateAttributes {
        entity_id,
        values: values
            .iter()
            .map(|(attribute, base, modifiers)| AttributeSnapshot {
                attribute: *attribute,
                base: *base,
                modifiers: modifiers.clone(),
            })
            .collect(),
    })
}

fn most_health(base: f64, modifiers: Vec<AttributeModifier>) -> ClientboundGamePacket {
    attributes(BOT, &[(Attribute::MaxHealth, base, modifiers)])
}

fn modifier(name: &str, amount: f64, operation: AttributeModifierOperation) -> AttributeModifier {
    AttributeModifier {
        id: azalea::Identifier::new(name),
        amount,
        operation,
    }
}

/// An item whose lore has [`mark`]'s place for a text azalea can't read.
fn marked(item: ItemKind) -> ItemStack {
    ItemStack::new(item, 1).with_component(components::Lore {
        lines: vec![mark()],
    })
}

/// `packet` cut off after its ID: azalea reads which one it is, and nothing
/// of what it says.
fn cut(packet: &ClientboundGamePacket) -> Vec<u8> {
    let mut bytes = sent(packet);
    let of_the_id = if bytes[0] & 0x80 == 0 { 1 } else { 2 };
    bytes.truncate(of_the_id);
    bytes
}

/// `packet` with an icon in its text, which azalea can't read.
fn unread(packet: &ClientboundGamePacket) -> Vec<u8> {
    sent_with(packet, &Written::Sprite.nbt())
}

fn slot(index: u16) -> LiveSlot {
    LiveSlot::try_new(index).unwrap()
}

/// What the facts say of slot `index`: `None` if it isn't known, an empty
/// text for an empty slot.
fn at(facts: &LiveFacts, index: u16) -> Option<String> {
    match facts.slot(slot(index)) {
        SlotValue::NotKnown => None,
        SlotValue::Empty => Some(String::new()),
        SlotValue::Item(item) => Some(format!(
            "{} {}",
            item.item().count(),
            item.item().id().as_str()
        )),
    }
}

/// The slots that are known.
fn known(facts: &LiveFacts) -> Vec<u16> {
    LiveSlot::all()
        .filter(|slot| *facts.slot(*slot) != SlotValue::NotKnown)
        .map(LiveSlot::get)
        .collect()
}

/// The bot's 36 slots.
fn main_slots() -> Vec<u16> {
    (9..=44).collect()
}

fn every_slot() -> Vec<u16> {
    LiveSlot::all().map(LiveSlot::get).collect()
}

fn vitals(health: f32, most: Option<f32>, food: u8) -> Vitals {
    Vitals {
        health: Some(Health::try_new(health).unwrap()),
        max_health: most.map(|most| MaxHealth::try_new(most).unwrap()),
        food: Some(Food::try_new(food).unwrap()),
    }
}

// --- What isn't known is absent ---

/// azalea has defaults for all of it: 1 health, 20 food, 41 empty slots.
#[test]
fn a_bot_that_heard_nothing_knows_nothing() {
    let mut scene = Scene::new();
    assert_eq!(scene.facts(), LiveFacts::new());

    scene.reads_only(login(BOT));

    assert_eq!(scene.facts(), LiveFacts::new());
}

#[test]
fn a_bot_the_server_told_everything_knows_everything() {
    let scene = Scene::told();

    let facts = scene.facts();

    assert_eq!(facts.vitals(), Some(vitals(13.5, Some(20.0), 17)));
    let place = facts.place().unwrap();
    assert!((place.position().x() - FEET.x).abs() < f64::EPSILON);
    assert!((place.position().y() - FEET.y).abs() < f64::EPSILON);
    assert!((place.position().z() - FEET.z).abs() < f64::EPSILON);
    assert!((place.yaw() - 90.0).abs() < f32::EPSILON);
    assert!((place.pitch() + 12.5).abs() < f32::EPSILON);
    assert_eq!(place.dimension().as_str(), "minecraft:overworld");
    assert!(facts.inventory_is_whole());
    assert_eq!(at(&facts, 5).unwrap(), "1 minecraft:iron_helmet");
    assert_eq!(at(&facts, 9).unwrap(), "9 minecraft:gravel");
    assert_eq!(at(&facts, 10).unwrap(), "");
    assert_eq!(at(&facts, 36).unwrap(), "36 minecraft:dirt");
    assert_eq!(at(&facts, 45).unwrap(), "45 minecraft:torch");
}

#[rstest]
#[case::nothing(LiveParts::NONE)]
#[case::the_vitals(LiveParts::of([LivePart::Vitals]))]
#[case::the_place(LiveParts::of([LivePart::Place]))]
#[case::the_inventory(LiveParts::of([LivePart::Inventory]))]
#[case::the_vitals_and_the_place(LiveParts::of([LivePart::Vitals, LivePart::Place]))]
fn only_the_parts_that_are_asked_for_are_answered(#[case] parts: LiveParts) {
    let scene = Scene::told();

    let facts = read(scene.app.world(), scene.bot, parts);

    assert_eq!(facts, scene.facts().only(parts));
}

/// A world change: a proxy's other server, a portal, a death's respawn. The
/// other world's place, health and slots aren't this one's.
#[rstest]
#[case::a_login(login(BOT))]
#[case::a_respawn(respawn())]
fn a_bot_between_worlds_knows_nothing_until_it_is_told_again(
    #[case] packet: ClientboundGamePacket,
) {
    let mut scene = Scene::told();

    scene.reads_only(packet);

    assert_eq!(scene.facts(), LiveFacts::new());
}

/// A proxy moves the bot to another server, through azalea's own reader and
/// handlers. While it's configured it's in no world. **At the
/// configuration's end azalea puts it back into the game with its defaults,
/// an inventory of empty slots among them, before the new server has said
/// anything:** nothing of the bot is known until that server says it.
#[rstest]
#[case::frame_by_frame(vec![vec![start_configuration()], vec![finish_configuration()]])]
#[case::in_one_frame(vec![vec![start_configuration(), finish_configuration()]])]
#[case::after_a_last_word_of_the_old_server(vec![
    vec![sent(&content(0, own())), sent(&health(3.0, 2)), start_configuration()],
    vec![finish_configuration()],
])]
#[case::with_a_chest_open(vec![
    vec![sent(&opening(MenuKind::Generic9x3)), sent(&content(WINDOW, chest(27, &own()[9..45])))],
    vec![start_configuration()],
    vec![finish_configuration()],
])]
fn a_bot_the_server_configures_anew_knows_nothing(#[case] frames: Vec<Vec<Vec<u8>>>) {
    let mut scene = Scene::told();

    for frame in frames {
        scene.frame(frame);
        if scene.app.world().get::<InGameState>(scene.bot).is_none() {
            assert_eq!(scene.facts(), LiveFacts::new(), "while it's configured");
        }
    }

    // What makes it a trap: the bot is in the game, with azalea's defaults.
    let bot = scene.app.world().entity(scene.bot);
    assert!(bot.contains::<InGameState>());
    let inventory = bot.get::<Inventory>().unwrap();
    assert!(
        inventory
            .inventory_menu
            .slots()
            .iter()
            .all(ItemStack::is_empty)
    );
    assert_eq!(scene.facts(), LiveFacts::new());

    // The new server's own word, as it comes: its login says none of it.
    scene.frame([sent(&login(BOT))]);
    assert_eq!(scene.facts(), LiveFacts::new());
    scene.frame([
        sent(&held(2)),
        sent(&content(0, vec![ItemStack::Empty; 46])),
    ]);
    assert_eq!(scene.facts().vitals(), None);
    assert_eq!(known(&scene.facts()), every_slot());
    assert_eq!(scene.facts().held(), Some(HotbarSlot::try_from(2).unwrap()));
    scene.frame([sent(&health(20.0, 20))]);
    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, None, 20)));
}

#[test]
fn a_bot_azalea_no_longer_has_knows_nothing() {
    let mut scene = Scene::told();
    let bot = scene.bot;

    scene.app.world_mut().despawn(bot);

    assert_eq!(scene.facts(), LiveFacts::new());
}

/// The health comes before the teleport that says where the bot is.
#[test]
fn a_bot_the_server_hasnt_placed_yet_knows_its_health_and_no_place() {
    let mut scene = Scene::new();
    scene.reads_only(login(BOT));

    scene.reads_only(health(8.0, 3));

    assert_eq!(scene.facts().vitals(), Some(vitals(8.0, None, 3)));
    assert_eq!(scene.facts().place(), None);
    scene.placed();
    assert!(scene.facts().place().is_some());
}

// --- Health, its maximum and food ---

#[test]
fn a_dead_bots_health_is_a_real_0() {
    let mut scene = Scene::told();

    scene.reads_only(health(0.0, 0));

    assert_eq!(scene.facts().vitals(), Some(vitals(0.0, Some(20.0), 0)));
}

/// A server chooses the numbers. One that is none, or that no bot can have,
/// is left out alone.
#[rstest]
#[case::no_number(f32::NAN, 20, None, Some(20))]
#[case::endless(f32::INFINITY, 20, None, Some(20))]
#[case::below_0(-1.0, 20, None, Some(20))]
#[case::more_food_than_there_is(20.0, 21, Some(20.0), None)]
#[case::the_most_food_there_is_to_say(20.0, u32::MAX, Some(20.0), None)]
#[case::more_health_than_ten_hearts(400.0, 0, Some(400.0), Some(0))]
fn a_health_or_a_food_that_is_none_is_left_out(
    #[case] points: f32,
    #[case] food: u32,
    #[case] known_health: Option<f32>,
    #[case] known_food: Option<u8>,
) {
    let mut scene = Scene::told();

    scene.reads_only(health(points, food));

    let vitals = scene.facts().vitals().unwrap();
    assert_eq!(vitals.health.map(Health::get), known_health);
    assert_eq!(vitals.food.map(Food::get), known_food);
}

/// Vanilla's order: what's added, then the multiples of the base with it,
/// then each multiple of the whole, however the server lists them.
#[test]
fn a_maximum_is_its_base_with_its_modifiers() {
    use AttributeModifierOperation::{AddMultipliedBase, AddMultipliedTotal, AddValue};
    let mut scene = Scene::told();

    scene.reads_only(most_health(
        20.0,
        vec![
            modifier("example:total", 0.5, AddMultipliedTotal),
            modifier("example:base", 0.25, AddMultipliedBase),
            modifier("example:value", 4.0, AddValue),
            modifier("example:base_too", 0.25, AddMultipliedBase),
            modifier("example:total_too", 1.0, AddMultipliedTotal),
        ],
    ));

    // (20 + 4) * (1 + 0.25 + 0.25) * (1 + 0.5) * (1 + 1)
    assert_eq!(scene.facts().vitals(), Some(vitals(13.5, Some(108.0), 17)));
}

#[rstest]
#[case::nothing(0.0)]
#[case::below_nothing(-20.0)]
#[case::no_number(f64::NAN)]
#[case::endless(f64::INFINITY)]
#[case::more_than_an_f32_holds(f64::MAX)]
fn a_maximum_that_is_none_is_left_out(#[case] base: f64) {
    let mut scene = Scene::told();

    scene.reads_only(most_health(base, vec![]));

    assert_eq!(scene.facts().vitals(), Some(vitals(13.5, None, 17)));
}

#[test]
fn another_entitys_maximum_is_not_the_bots() {
    let mut scene = Scene::told();

    scene.reads_only(attributes(
        MinecraftEntityId(8),
        &[(Attribute::MaxHealth, 300.0, vec![])],
    ));

    assert_eq!(scene.facts().vitals(), Some(vitals(13.5, Some(20.0), 17)));
}

/// A server names an attribute only when it isn't at its default, so the
/// maximum is known once the bot heard of its attributes at all: 20, a
/// player's, unless the server says another.
#[test]
fn a_maximum_the_server_leaves_out_is_a_players_20() {
    let mut scene = Scene::new();
    scene.reads_only(login(BOT));
    scene.reads_only(health(20.0, 20));
    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, None, 20)));

    scene.reads_only(attributes(BOT, &[(Attribute::MovementSpeed, 0.1, vec![])]));

    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, Some(20.0), 20)));
}

/// What a respawn keeps, as a vanilla client keeps it: with the first bit
/// every attribute, without it their bases alone, and the server then tells
/// what differs.
#[rstest]
#[case::everything_kept(1, Some(40.0), Some(40.0))]
#[case::the_bases_kept(0, None, Some(30.0))]
fn a_maximum_through_a_respawn(
    #[case] data_to_keep: u8,
    #[case] at_once: Option<f32>,
    #[case] once_told: Option<f32>,
) {
    let mut scene = Scene::told();
    scene.reads_only(most_health(
        30.0,
        vec![modifier(
            "example:value",
            10.0,
            AttributeModifierOperation::AddValue,
        )],
    ));

    scene.reads_only(respawn_keeping(data_to_keep));
    scene.reads_only(health(20.0, 20));
    let after_the_health = scene.facts().vitals();
    scene.reads_only(attributes(BOT, &[(Attribute::MovementSpeed, 0.1, vec![])]));

    assert_eq!(after_the_health, Some(vitals(20.0, at_once, 20)));
    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, once_told, 20)));
}

/// What a packet azalea couldn't read may have changed isn't known
/// (ADR-0062), and all the rest is as it was.
#[rstest]
#[case::the_health(
    cut(&health(1.0, 1)),
    Some(Vitals { max_health: vitals(20.0, Some(20.0), 20).max_health, ..Vitals::default() }),
    true
)]
#[case::the_attributes(
    cut(&attributes(BOT, &[])),
    Some(vitals(13.5, None, 17)),
    true
)]
#[case::a_respawn(cut(&respawn()), None, false)]
#[case::a_login(cut(&login(BOT)), None, false)]
#[case::one_without_a_name(vec![0xff, 0x7f], None, false)]
#[case::a_place(cut(&teleport(FEET)), Some(vitals(13.5, Some(20.0), 17)), false)]
#[case::a_configurations_start([start_configuration(), vec![0]].concat(), None, false)]
#[case::the_held_slot(cut(&held(0)), Some(vitals(13.5, Some(20.0), 17)), true)]
fn what_a_packet_nobody_read_may_have_changed_is_not_known(
    #[case] bytes: Vec<u8>,
    #[case] left: Option<Vitals>,
    #[case] place_is_left: bool,
) {
    let mut scene = Scene::told();

    scene.cant_read(bytes);

    let facts = scene.facts();
    assert_eq!(facts.vitals(), left);
    assert_eq!(facts.place().is_some(), place_is_left);
}

/// The packets of one frame count in the order they came.
#[rstest]
#[case::before_the_next_word(vec![cut(&health(1.0, 1)), sent(&health(3.0, 2))], Some(3.0))]
#[case::after_the_last_word(vec![sent(&health(3.0, 2)), cut(&health(1.0, 1))], None)]
fn a_health_nobody_read_has_its_place_in_the_frame(
    #[case] packets: Vec<Vec<u8>>,
    #[case] known_health: Option<f32>,
) {
    let mut scene = Scene::told();

    scene.frame(packets);

    let vitals = scene.facts().vitals().unwrap();
    assert_eq!(vitals.health.map(Health::get), known_health);
}

/// A server names an attribute only when it changed. So one that says
/// nothing of the maximum doesn't bring back one that was lost: only its
/// own name does, or another login.
#[test]
fn a_maximum_nobody_read_is_known_once_it_is_named() {
    let speed = || attributes(BOT, &[(Attribute::MovementSpeed, 0.1, vec![])]);
    let mut scene = Scene::told();
    scene.cant_read(cut(&attributes(BOT, &[])));

    scene.reads_only(speed());
    let after_another = scene.facts().vitals();
    scene.reads_only(most_health(24.0, vec![]));
    let after_its_name = scene.facts().vitals();
    scene.cant_read(cut(&attributes(BOT, &[])));
    scene.reads_only(login(BOT));
    scene.reads_only(health(20.0, 20));
    scene.reads_only(speed());

    assert_eq!(after_another, Some(vitals(13.5, None, 17)));
    assert_eq!(after_its_name, Some(vitals(13.5, Some(24.0), 17)));
    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, Some(20.0), 20)));
}

/// Nobody read whether the respawn kept the maximum's modifiers. Without
/// any it's the same either way.
#[rstest]
#[case::with_modifiers(10.0, None)]
#[case::without_any(0.0, Some(30.0))]
fn a_maximum_through_a_respawn_nobody_read(#[case] more: f64, #[case] once_told: Option<f32>) {
    let more = modifier("example:value", more, AttributeModifierOperation::AddValue);
    let speed = || attributes(BOT, &[(Attribute::MovementSpeed, 0.1, vec![])]);
    let mut scene = Scene::told();
    scene.reads_only(most_health(30.0, vec![more]));

    scene.cant_read(cut(&respawn()));
    scene.reads_only(health(20.0, 20));
    let after_the_health = scene.facts().vitals();
    scene.reads_only(speed());
    let once_told_anew = scene.facts().vitals();
    // One that keeps the bases alone: they were never in doubt.
    scene.reads_only(respawn());
    scene.reads_only(health(20.0, 20));
    scene.reads_only(speed());

    assert_eq!(after_the_health, Some(vitals(20.0, None, 20)));
    assert_eq!(once_told_anew, Some(vitals(20.0, once_told, 20)));
    assert_eq!(scene.facts().vitals(), Some(vitals(20.0, Some(30.0), 20)));
}

/// Nobody read which world the bot went to, or where in its world it was
/// put. A later teleport may count from there, so only the next world the
/// server puts it into brings its place back.
#[rstest]
#[case::another_world(cut(&respawn()))]
#[case::a_place(cut(&teleport(FEET)))]
fn a_place_nobody_read_is_known_again_in_the_next_world(#[case] bytes: Vec<u8>) {
    let mut scene = Scene::told();
    scene.cant_read(bytes);

    scene.placed();
    let after_a_teleport = scene.facts().place().cloned();
    scene.reads_only(respawn());
    scene.placed();

    assert_eq!(after_a_teleport, None);
    assert!(scene.facts().place().is_some());
}

// --- The inventory ---

/// The held slot, by its number, and how many slots are known with it.
fn held_and_known(facts: &LiveFacts) -> (Option<u8>, usize) {
    (facts.held().map(HotbarSlot::get), known(facts).len())
}

#[test]
fn the_selected_hotbar_slot_is_known_with_the_inventory() {
    let mut scene = Scene::told();

    scene.selects(4);

    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// After a death a server that keeps nothing makes the player anew: with the
/// first hotbar slot selected, or, where a death keeps the inventory, with
/// the one from before. Measured on vanilla 26.4.1, which says neither, nor
/// which of the two it is. Another world that keeps something keeps the slot
/// too.
#[rstest]
#[case::a_death_with_another_slot_selected(4, 0, (None, 0))]
#[case::a_death_with_the_first_one_selected(0, 0, (Some(0), 41))]
#[case::out_of_the_end(4, 1, (Some(4), 41))]
#[case::another_dimension(4, 3, (Some(4), 41))]
fn the_held_slot_through_a_respawn(
    #[case] selected: u8,
    #[case] data_to_keep: u8,
    #[case] then: (Option<u8>, usize),
) {
    let mut scene = Scene::told();
    scene.selects(selected);

    scene.frame([
        sent(&respawn_keeping(data_to_keep)),
        sent(&content(0, own())),
        sent(&health(20.0, 20)),
    ]);

    assert_eq!(held_and_known(&scene.facts()), then);
}

/// How long nobody knows: until the server names the slot, as Paper does
/// after a death and every server at a login, or until the bot names one
/// itself. The bot's client hasn't loaded yet here, so it says nothing of the
/// slot it has selected already.
#[rstest]
#[case::the_server_names_it(|scene: &mut Scene| scene.receives(held(4)), (Some(4), 41))]
#[case::the_server_names_another(|scene: &mut Scene| scene.receives(held(0)), (Some(0), 41))]
#[case::the_bot_selects_another(|scene: &mut Scene| scene.selects(6), (Some(6), 41))]
#[case::the_bot_selects_the_same(|scene: &mut Scene| scene.selects(4), (None, 0))]
#[case::another_content(|scene: &mut Scene| scene.content(0, own()), (None, 0))]
#[case::a_slot_no_hotbar_has(|scene: &mut Scene| scene.receives(held(9)), (None, 0))]
fn a_held_slot_nobody_knows_is_known_once_it_is_named(
    #[case] names: fn(&mut Scene),
    #[case] then: (Option<u8>, usize),
) {
    let mut scene = Scene::told();
    scene.selects(4);
    scene.frame([sent(&respawn_keeping(0)), sent(&content(0, own()))]);

    names(&mut scene);

    assert_eq!(held_and_known(&scene.facts()), then);
}

/// The packets of one frame count in the order they came, an unread one that
/// names the held slot among them (ADR-0062).
#[rstest]
#[case::named_after_a_respawn(vec![sent(&respawn_keeping(0)), sent(&held(4))], Some(4))]
#[case::named_before_a_respawn(vec![sent(&held(4)), sent(&respawn_keeping(0))], None)]
#[case::nobody_read_it(vec![cut(&held(4))], None)]
#[case::nobody_read_which_packet_it_was(vec![vec![0xff, 0x7f]], None)]
#[case::named_after_one_nobody_read(vec![cut(&held(2)), sent(&held(4))], Some(4))]
#[case::nobody_read_the_last(vec![sent(&held(4)), cut(&held(2))], None)]
fn the_held_slot_is_what_the_frames_packets_named_last(
    #[case] mut packets: Vec<Vec<u8>>,
    #[case] then: Option<u8>,
) {
    let mut scene = Scene::told();
    packets.push(sent(&content(0, own())));

    scene.frame(packets);

    assert_eq!(scene.facts().held().map(HotbarSlot::get), then);
}

/// After a death a vanilla server says nothing of the slot it selected, and
/// neither does azalea of the one the bot had before. So the bot names it, as
/// soon as the server hears what it does, and once: from then on its slot, the
/// server's and the one the facts know are the same.
#[test]
fn a_bot_names_its_slot_once_after_a_death_whose_slot_the_server_did_not_name() {
    let mut scene = Scene::told();
    scene.selects(4);
    let named = scene.named();
    scene.frame([
        sent(&respawn_keeping(0)),
        sent(&content(0, own())),
        sent(&health(20.0, 20)),
    ]);
    scene.ticks(Duration::ZERO);
    let before_it_loaded = named.lock().unwrap().clone();

    scene.loads();
    for _ in 0..3 {
        scene.ticks(Duration::ZERO);
    }

    assert_eq!(before_it_loaded, Vec::<u16>::new());
    assert_eq!(*named.lock().unwrap(), [4]);
    assert_eq!(scene.selected(), 4);
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// The bot says nothing it needn't: not where the server named the slot, nor
/// where both have the same one anyway. A slot the server names that isn't
/// the bot's is the bot's from then on, and azalea says so.
#[rstest]
#[case::a_death_on_paper(4, 0, Some(4), &[], 4)]
#[case::a_death_after_which_the_server_names_another(4, 0, Some(2), &[2], 2)]
#[case::a_death_with_the_first_slot_selected(0, 0, None, &[], 0)]
#[case::out_of_the_end(4, 1, None, &[], 4)]
#[case::another_dimension(4, 3, Some(4), &[], 4)]
#[case::another_dimension_without_a_word(4, 3, None, &[], 4)]
fn a_bot_names_no_slot_the_server_has_already(
    #[case] selected: u8,
    #[case] data_to_keep: u8,
    #[case] servers: Option<u32>,
    #[case] sent_too: &[u16],
    #[case] then: u8,
) {
    let mut scene = Scene::told();
    scene.selects(selected);
    let named = scene.named();
    let mut frame = vec![
        sent(&respawn_keeping(data_to_keep)),
        sent(&content(0, own())),
    ];
    frame.extend(servers.map(|slot| sent(&held(slot))));

    scene.frame(frame);
    scene.loads();
    for _ in 0..3 {
        scene.ticks(Duration::ZERO);
    }

    assert_eq!(*named.lock().unwrap(), sent_too);
    assert_eq!(scene.selected(), then);
    assert_eq!(held_and_known(&scene.facts()), (Some(then), 41));
}

/// A slot named in a packet azalea couldn't read, or one that may have been,
/// is nobody's knowledge (ADR-0062): the bot names its own again.
#[rstest]
#[case::the_held_slot(cut(&held(2)))]
#[case::a_respawn(cut(&respawn_keeping(0)))]
#[case::a_packet_without_a_name(vec![0xff, 0x7f])]
fn a_bot_names_its_slot_once_after_a_packet_nobody_read(#[case] packet: Vec<u8>) {
    let mut scene = Scene::told();
    scene.selects(4);
    let named = scene.named();

    scene.frame([packet, sent(&content(0, own()))]);
    for _ in 0..3 {
        scene.ticks(Duration::ZERO);
    }

    assert_eq!(*named.lock().unwrap(), [4]);
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// A slot the bot selects goes out in its next game tick, once: azalea and
/// fleet-mc never both name it.
#[test]
fn a_slot_the_bot_selects_is_named_once() {
    let mut scene = Scene::told();
    let named = scene.named();

    scene.selects(4);
    let in_its_tick = named.lock().unwrap().clone();
    for _ in 0..3 {
        scene.ticks(Duration::ZERO);
    }

    assert_eq!(in_its_tick, [4]);
    assert_eq!(*named.lock().unwrap(), [4]);
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// The server names a slot, and before the next game tick the bot goes back
/// to the one it named last. azalea takes that for named, and the server
/// would go on with its own: the bot names it.
#[test]
fn a_bot_that_goes_back_to_the_slot_it_named_last_names_it_again() {
    let mut scene = Scene::told();
    scene.selects(4);
    let named = scene.named();

    scene.receives(held(1));
    let the_servers = scene.facts();
    scene.selects(4);
    scene.ticks(Duration::ZERO);

    assert_eq!(held_and_known(&the_servers), (Some(1), 41));
    assert_eq!(*named.lock().unwrap(), [4]);
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// Until the bot has named the slot it went back to, the server has its own:
/// that's the one held, whatever the bot acts with.
#[test]
fn a_slot_the_bot_never_named_to_the_server_is_not_held() {
    let mut scene = Scene::told();
    scene.selects(4);

    scene.receives(held(1));
    let entity = scene.bot;
    let world = scene.app.world_mut();
    world.trigger(SetSelectedHotbarSlotEvent { entity, slot: 4 });

    assert_eq!(scene.selected(), 4);
    assert_eq!(held_and_known(&scene.facts()), (Some(1), 41));
}

/// The bot selects another slot and goes back before a game tick passed: the
/// server never hears of it, and holds what it held.
#[test]
fn a_selection_that_goes_back_within_a_tick_is_never_named() {
    let mut scene = Scene::told();
    scene.selects(4);
    let named = scene.named();

    let entity = scene.bot;
    let world = scene.app.world_mut();
    world.trigger(SetSelectedHotbarSlotEvent { entity, slot: 3 });
    let meanwhile = scene.facts();
    scene.selects(4);

    assert_eq!(held_and_known(&meanwhile), (Some(4), 41));
    assert_eq!(*named.lock().unwrap(), Vec::<u16>::new());
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// A server the bot was moved to hasn't told its inventory yet, and azalea
/// still counts the bot's client as loaded: the bot names nothing of its own
/// accord.
#[test]
fn a_bot_names_no_slot_to_a_server_that_has_not_told_its_inventory() {
    let mut scene = Scene::told();
    scene.frame([
        start_configuration(),
        finish_configuration(),
        sent(&login(BOT)),
    ]);
    scene.loads();
    // The slot azalea starts with, named to the last server too.
    let named = scene.named();

    for _ in 0..3 {
        scene.ticks(Duration::ZERO);
    }

    assert_eq!(*named.lock().unwrap(), Vec::<u16>::new());
}

/// What the bot sends of its hand, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OfTheHand {
    Names(u16),
    Drops(PlayerAction),
}

impl Scene {
    /// What the bot sends of its hand from now on.
    fn of_the_hand(&mut self) -> Arc<Mutex<Vec<OfTheHand>>> {
        let log = Arc::new(Mutex::new(Vec::new()));
        let writes = Arc::clone(&log);
        self.app.add_observer(move |sent: On<SendGamePacketEvent>| {
            let what = match &sent.packet {
                ServerboundGamePacket::SetCarriedItem(held) => OfTheHand::Names(held.slot),
                ServerboundGamePacket::PlayerAction(did) => OfTheHand::Drops(did.action),
                _ => return,
            };
            writes.lock().unwrap().push(what);
        });
        log
    }
}

/// A server says nothing of a drop it did (measured on vanilla and Paper
/// 26.4.1), so the bot's own copy changes with the key, as a vanilla client's
/// does: for the live facts and for a script alike, and at once.
#[rstest]
#[case::one_of_a_stack(Key::Drop, 64, 63)]
#[case::the_whole_stack(Key::DropStack, 64, 0)]
#[case::the_last_one(Key::Drop, 1, 0)]
#[case::a_stack_of_one(Key::DropStack, 1, 0)]
#[case::nothing(Key::Drop, 0, 0)]
#[case::nothing_at_all(Key::DropStack, 0, 0)]
fn the_drop_key_takes_out_of_the_bots_own_copy(
    #[case] key: Key,
    #[case] before: i32,
    #[case] after: u32,
) {
    let mut scene = Scene::told();
    scene.selects(4);
    let stack = if before == 0 {
        ItemStack::Empty
    } else {
        diamonds(before)
    };
    scene.slot(0, 40, stack);
    let of_the_hand = scene.of_the_hand();

    scene.taps(key);

    let action = if key == Key::Drop {
        PlayerAction::DropItem
    } else {
        PlayerAction::DropAllItems
    };
    assert_eq!(*of_the_hand.lock().unwrap(), [OfTheHand::Drops(action)]);
    assert_eq!(scene.counts(4), (Some(after), after));
    // The rest of the inventory is as it was.
    assert_eq!(scene.counts(0), (Some(36), 36));
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// A Paper server tells the slot again of a drop a plugin cancelled, and one
/// that fills it up tells the new stack: its word takes the prediction's
/// place.
#[rstest]
#[case::a_drop_a_plugin_cancelled(64)]
#[case::an_item_picked_up_since(12)]
fn what_the_server_tells_of_a_slot_takes_a_drops_place(#[case] told: u32) {
    let mut scene = Scene::told();
    scene.slot(0, 36, diamonds(64));
    scene.taps(Key::Drop);
    let dropped = scene.counts(0);

    scene.slot(0, 36, diamonds(told.try_into().unwrap()));

    assert_eq!(dropped, (Some(63), 63));
    assert_eq!(scene.counts(0), (Some(told), told));
}

/// Measured on vanilla and Paper 26.4.1: none of these drops anything on the
/// server, which says nothing of it. The key goes out all the same, as from
/// a vanilla client.
#[rstest]
#[case::a_spectator(|scene: &mut Scene| {
    let world = scene.app.world_mut();
    world.entity_mut(scene.bot).insert(GameMode::Spectator);
})]
#[case::a_dead_bot(|scene: &mut Scene| scene.receives(health(0.0, 17)))]
fn the_drop_key_takes_nothing_where_the_server_drops_nothing(#[case] so: fn(&mut Scene)) {
    let mut scene = Scene::told();
    so(&mut scene);
    let of_the_hand = scene.of_the_hand();

    scene.taps(Key::Drop);

    assert_eq!(
        *of_the_hand.lock().unwrap(),
        [OfTheHand::Drops(PlayerAction::DropItem)]
    );
    assert_eq!(scene.counts(0), (Some(36), 36));
}

/// A drop nobody knows the server does: the copy, which a script reads, stays
/// as it is, and the slot isn't known until it's told again.
fn a_drop_is_not_believed(scene: &mut Scene) {
    let before = scene.counts(0);
    let of_the_hand = scene.of_the_hand();

    scene.taps(Key::Drop);

    let after = scene.counts(0);
    scene.slot(0, 36, diamonds(5));
    let told = scene.counts(0);
    assert_eq!(
        *of_the_hand.lock().unwrap(),
        [OfTheHand::Drops(PlayerAction::DropItem)]
    );
    assert_eq!(before, (Some(36), 36));
    assert_eq!(after, (None, 36));
    assert_eq!(told, (Some(5), 5));
}

/// Until the server hears that the bot's client has loaded, it's its own
/// whether it drops: after a death neither vanilla nor Paper does, and after a
/// change of dimension vanilla does and Paper doesn't (measured on 26.4.1).
#[rstest]
#[case::after_a_death(respawn_keeping(0))]
#[case::in_another_dimension(respawn_keeping(3))]
fn a_drop_before_the_server_heard_of_the_load_is_not_believed(
    #[case] respawn: ClientboundGamePacket,
) {
    let mut scene = Scene::told();
    scene.frame([
        sent(&respawn),
        sent(&content(0, own())),
        sent(&health(20.0, 20)),
    ]);

    a_drop_is_not_believed(&mut scene);
}

/// azalea says once that the bot's client has loaded, and not again to a
/// server the bot is moved to, nor after a respawn it couldn't read. A server
/// that never hears it does nothing for a while, and then does what the bot
/// says (measured on vanilla and Paper 26.4.1 by such a respawn).
#[rstest]
#[case::moved_by_a_proxy(vec![
    start_configuration(),
    finish_configuration(),
    sent(&login(BOT)),
    sent(&held(0)),
])]
#[case::a_login_without_a_configuration(vec![sent(&login(BOT)), sent(&held(0))])]
#[case::a_respawn_nobody_read(vec![cut(&respawn_keeping(0)), sent(&held(0))])]
fn a_drop_on_a_server_that_never_hears_of_the_load_is_not_believed(
    #[case] mut frame: Vec<Vec<u8>>,
) {
    let mut scene = Scene::told();
    frame.extend([sent(&content(0, own())), sent(&health(20.0, 20))]);
    scene.frame(frame);
    let world = scene.app.world();
    assert!(world.get::<HasClientLoaded>(scene.bot).is_some());
    scene.loads();
    scene.ticks(Duration::ZERO);

    a_drop_is_not_believed(&mut scene);
}

/// From the respawn after it on, azalea says it again, and drops are known.
#[test]
fn a_drop_is_known_again_once_a_server_heard_of_the_load() {
    let mut scene = Scene::told();
    scene.frame([
        start_configuration(),
        finish_configuration(),
        sent(&login(BOT)),
        sent(&respawn_keeping(3)),
        sent(&held(0)),
        sent(&content(0, own())),
        sent(&health(20.0, 20)),
    ]);
    scene.loads();

    scene.taps(Key::Drop);

    assert_eq!(scene.counts(0), (Some(35), 35));
}

/// The server drops from the slot it has selected itself, and azalea names a
/// new one only in the next game tick. So one that's selected right before
/// the drop is named right before it, and once.
#[test]
fn a_drop_right_behind_a_selection_is_from_the_selected_slot() {
    let mut scene = Scene::told();
    scene.slot(0, 40, diamonds(64));
    let of_the_hand = scene.of_the_hand();

    let entity = scene.bot;
    let world = scene.app.world_mut();
    world.trigger(SetSelectedHotbarSlotEvent { entity, slot: 4 });
    scene.taps(Key::Drop);
    let at_once = (scene.counts(0), scene.counts(4));
    scene.ticks(Duration::ZERO);

    assert_eq!(at_once, ((Some(36), 36), (Some(63), 63)));
    assert_eq!(
        *of_the_hand.lock().unwrap(),
        [
            OfTheHand::Names(4),
            OfTheHand::Drops(PlayerAction::DropItem)
        ]
    );
    assert_eq!(held_and_known(&scene.facts()), (Some(4), 41));
}

/// The server selects slot 1, and reads only then that the bot selected 4: it
/// has 4 from there on, and the bot has 1, the last it heard of. So the one
/// azalea named last says as much of the server's slot as the server's own
/// word, and the bot names its own right before it drops.
#[test]
fn a_drop_after_the_servers_word_crossed_the_bots_is_from_the_slot_the_bot_holds() {
    let mut scene = Scene::told();
    scene.selects(4);
    scene.slot(0, 37, diamonds(64));
    scene.receives(held(1));
    let of_the_hand = scene.of_the_hand();

    scene.taps(Key::Drop);
    let at_once = of_the_hand.lock().unwrap().clone();
    scene.ticks(Duration::ZERO);

    let sent = [
        OfTheHand::Names(1),
        OfTheHand::Drops(PlayerAction::DropItem),
    ];
    assert_eq!(at_once, sent);
    assert_eq!(*of_the_hand.lock().unwrap(), sent);
    assert_eq!(scene.counts(1), (Some(63), 63));
    assert_eq!(held_and_known(&scene.facts()), (Some(1), 41));
}

/// The first thing a bot does after a death on a vanilla server is a drop,
/// before the game tick that would name its slot.
#[test]
fn a_drop_right_after_a_death_is_from_the_slot_the_bot_holds() {
    let mut scene = Scene::told();
    scene.selects(4);
    let mut items = own();
    items[40] = diamonds(64);
    scene.frame([
        sent(&respawn_keeping(0)),
        sent(&content(0, items)),
        sent(&health(20.0, 20)),
    ]);
    scene.loads();
    let of_the_hand = scene.of_the_hand();

    scene.taps(Key::Drop);

    assert_eq!(
        *of_the_hand.lock().unwrap(),
        [
            OfTheHand::Names(4),
            OfTheHand::Drops(PlayerAction::DropItem)
        ]
    );
    assert_eq!(scene.counts(4), (Some(63), 63));
}

/// A sign editor closes a chest on the bot alone. The server, which has it
/// open still, drops a click unread, but does what the drop key says.
#[test]
fn a_drop_behind_a_container_only_the_server_has_open_is_known() {
    let mut scene = Scene::told();
    scene.chest();
    scene.receives(sign_editor());

    scene.taps(Key::Drop);

    assert_eq!(scene.counts(0), (Some(35), 35));
}

/// A slot nobody knows isn't known for what the bot took from its own copy.
#[test]
fn a_drop_from_a_slot_nobody_knows_leaves_it_not_known() {
    let mut scene = Scene::told();
    scene.frame([unread(&slot_of(0, 36, marked(ItemKind::Dirt)))]);

    scene.taps(Key::Drop);

    assert_eq!(scene.counts(0).0, None);
}

/// azalea names its own first slot to the server it was moved to, before
/// that server has said anything. It isn't what that server has.
#[test]
fn what_azalea_names_between_two_servers_is_no_held_slot() {
    let mut scene = Scene::told();
    scene.selects(4);

    scene.frame([start_configuration(), finish_configuration()]);
    scene.app.world_mut().run_schedule(GameTick);
    let between = scene.facts();
    scene.frame([sent(&login(BOT)), sent(&content(0, own()))]);

    assert_eq!(between, LiveFacts::new());
    assert_eq!(held_and_known(&scene.facts()), (None, 0));
}

/// The trap: a server tells the bot's 36 slots in the open container's
/// window, and window 0 stays as it was at the opening.
#[test]
fn the_bots_slots_are_the_open_containers() {
    let mut scene = Scene::told();
    scene.chest();

    scene.slot(WINDOW, CHEST_PLAYER, ItemStack::Empty);
    scene.slot(
        WINDOW,
        CHEST_PLAYER + 1,
        ItemStack::new(ItemKind::Diamond, 2),
    );

    let facts = scene.facts();
    assert_eq!(at(&facts, 9).as_deref(), Some(""), "the gravel is gone");
    assert_eq!(at(&facts, 10).as_deref(), Some("2 minecraft:diamond"));
    assert_eq!(at(&facts, 36).as_deref(), Some("36 minecraft:dirt"));
    assert_eq!(facts.held(), Some(HotbarSlot::FIRST));
}

/// A container shows neither, and a vanilla server says nothing of them
/// while it's open.
#[test]
fn the_armor_and_the_offhand_are_not_known_while_a_container_is_open() {
    let mut scene = Scene::told();

    scene.chest();

    assert_eq!(known(&scene.facts()), main_slots());
}

/// What a watch is told of a chest that opens and closes (F4): five slots,
/// each alone, and nothing is forgotten.
#[test]
fn a_chest_tells_five_slots_as_not_known_and_then_as_they_are() {
    let mut scene = Scene::told();
    let before = scene.facts();

    scene.chest();
    let open = scene.facts();
    scene.closes();
    scene.slot(0, 45, ItemStack::Empty);
    let after = scene.facts();

    let five = [5, 6, 7, 8, 45];
    let told = |value: fn(&LiveFacts, LiveSlot) -> SlotValue, of: &LiveFacts| {
        five.into_iter()
            .map(slot)
            .fold(LiveUpdate::default(), |update, slot| {
                update.with_slot(slot, value(of, slot))
            })
    };
    assert_eq!(
        before.diff(&open, LiveParts::ALL),
        told(|_, _| SlotValue::NotKnown, &open)
    );
    assert_eq!(
        open.diff(&after, LiveParts::ALL),
        told(|facts, slot| facts.slot(slot).clone(), &after)
    );
    assert_eq!(at(&after, 5).as_deref(), Some("1 minecraft:iron_helmet"));
    assert_eq!(at(&after, 45).as_deref(), Some(""));
}

/// Until the server says which hotbar slot is selected nothing of the
/// inventory is known, a slot it told by itself and a whole content
/// included. At a login it says so right before the first content.
#[test]
fn no_slot_is_known_before_the_held_one_is() {
    let mut scene = Scene::new();
    scene.reads_only(login(BOT));

    scene.slot(0, 36, ItemStack::new(ItemKind::Dirt, 1));
    let one_slot = scene.facts();
    scene.content(0, own());
    let all_of_them = scene.facts();
    scene.receives(held(0));

    for before in [one_slot, all_of_them] {
        assert_eq!(held_and_known(&before), (None, 0));
        assert_eq!(before.whole(LiveParts::ALL).slots().count(), 0);
    }
    assert!(scene.facts().inventory_is_whole());
}

#[test]
fn every_slot_is_known_again_once_the_container_closed() {
    let mut scene = Scene::told();
    scene.chest();
    scene.slot(WINDOW, CHEST_PLAYER, ItemStack::Empty);

    scene.closes();
    scene.slot(0, 5, ItemStack::Empty);

    let facts = scene.facts();
    assert_eq!(known(&facts), every_slot());
    assert_eq!(at(&facts, 9).as_deref(), Some(""));
    assert_eq!(at(&facts, 5).as_deref(), Some(""));
}

/// Its own inventory is window 0 itself.
#[test]
fn every_slot_is_known_while_the_bots_own_inventory_is_open() {
    let mut scene = Scene::told();

    crate::menu::perform(scene.app.world_mut(), scene.bot, MenuCommand::OpenInventory).unwrap();

    assert!(scene.view().screen.is_some());
    assert_eq!(known(&scene.facts()), every_slot());
}

/// azalea opens a container with empty slots, and the server's content
/// comes in a packet of its own: until then nothing says what the bot holds.
#[test]
fn a_container_whose_content_hasnt_come_shows_no_empty_slots() {
    let mut scene = Scene::told();

    scene.opens(MenuKind::Generic9x3);
    assert_eq!(known(&scene.facts()), Vec::<u16>::new());

    // Closed without one, azalea's empty copy is in window 0.
    scene.closes();
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
    scene.slot(0, 9, ItemStack::new(ItemKind::Gravel, 8));
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 9, 45]);
    assert_eq!(at(&scene.facts(), 9).as_deref(), Some("8 minecraft:gravel"));
}

/// A content that ends before the bot's own slots says nothing of them.
#[test]
fn a_content_without_the_bots_slots_shows_none_of_them() {
    let mut scene = Scene::told();
    scene.opens(MenuKind::Generic9x3);

    scene.content(WINDOW, chest(27, &[]));

    assert_eq!(known(&scene.facts()), Vec::<u16>::new());
}

/// A slot told by itself is known, whatever isn't.
#[rstest]
#[case::in_the_containers_window(|scene: &mut Scene| {
    scene.slot(WINDOW, CHEST_PLAYER, ItemStack::new(ItemKind::Diamond, 1));
}, 9)]
#[case::in_the_bots_hotbar(|scene: &mut Scene| {
    scene.slot(0, 36, ItemStack::new(ItemKind::Diamond, 1));
}, 36)]
#[case::by_the_inventorys_own_packet(|scene: &mut Scene| {
    scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory {
            slot: 9,
            contents: ItemStack::new(ItemKind::Diamond, 1),
        },
    ));
}, 9)]
fn a_slot_told_by_itself_is_known(#[case] tells: fn(&mut Scene), #[case] index: u16) {
    let mut scene = Scene::told();
    scene.opens(MenuKind::Generic9x3);

    tells(&mut scene);

    assert_eq!(known(&scene.facts()), [index]);
    assert_eq!(
        at(&scene.facts(), index).as_deref(),
        Some("1 minecraft:diamond")
    );
}

// --- The packets of one frame ---

/// azalea takes all of a frame's packets before fleet-mc reads the first,
/// and what fleet-mc then does about a screen, its close above all, comes
/// after both. However they lie, a slot that's known is what the server told
/// last, and a script reads the same.
#[rstest]
// Another world's content behind a screen that ends with the old one.
#[case::a_new_worlds_content_behind_a_chest(
    Scene::chest,
    vec![respawn(), content(0, other())],
    &[(5, "5 minecraft:stone"), (9, "9 minecraft:stone"), (36, "36 minecraft:stone"), (45, "45 minecraft:stone")]
)]
#[case::behind_a_chest_whose_content_never_came(
    |scene: &mut Scene| scene.opens(MenuKind::Generic9x3),
    vec![respawn(), content(0, other())],
    &[(9, "9 minecraft:stone"), (36, "36 minecraft:stone")]
)]
#[case::behind_a_chest_the_bot_clicked_in(
    |scene: &mut Scene| {
        scene.chest();
        scene.clicks(ClickKind::Left, CHEST_PLAYER);
    },
    vec![respawn(), content(0, other())],
    &[(9, "9 minecraft:stone"), (36, "36 minecraft:stone")]
)]
// A slot of window 0 that azalea leaves out: to it a screen is open still.
#[case::a_slot_after_a_sign_editor_took_a_chests_place(
    Scene::chest,
    vec![sign_editor(), slot_of(0, 9, diamonds(3))],
    &[(5, "1 minecraft:iron_helmet"), (9, "3 minecraft:diamond"), (36, "36 minecraft:dirt")]
)]
#[case::the_armor_after_a_sign_editor(
    Scene::chest,
    vec![sign_editor(), slot_of(0, 5, diamonds(3))],
    &[(5, "3 minecraft:diamond"), (9, "9 minecraft:gravel")]
)]
#[case::a_slot_after_a_screen_that_is_closed_too(
    |scene: &mut Scene| { scene.chest(); scene.bot_closes(); },
    vec![
        opening_in(OTHER, MenuKind::Generic9x3),
        content(OTHER, chest(27, &own()[9..45])),
        slot_of(0, 9, diamonds(3)),
    ],
    &[(9, "3 minecraft:diamond"), (36, "36 minecraft:dirt")]
)]
// What a screen that's closed too says of the bot's slots.
#[case::a_slot_of_a_screen_that_is_closed_too(
    |scene: &mut Scene| { scene.chest(); scene.bot_closes(); },
    vec![
        opening_in(OTHER, MenuKind::Generic9x3),
        slot_of(OTHER, CHEST_PLAYER, diamonds(3)),
    ],
    &[(9, "3 minecraft:diamond"), (36, "36 minecraft:dirt")]
)]
#[case::a_content_without_the_bots_slots_of_one_that_is_closed_too(
    |scene: &mut Scene| { scene.chest(); scene.bot_closes(); },
    vec![opening_in(OTHER, MenuKind::Generic9x3), content(OTHER, chest(27, &[]))],
    &[(9, "9 minecraft:gravel"), (36, "36 minecraft:dirt")]
)]
// Window 0 and the open container, one after the other.
#[case::the_inventorys_content_and_then_the_chests_close(
    Scene::chest,
    vec![content(0, other()), closing()],
    &[(5, "5 minecraft:stone"), (9, "9 minecraft:stone"), (36, "36 minecraft:stone")]
)]
#[case::the_armor_and_then_the_whole_inventory(
    Scene::chest,
    vec![slot_of(0, 5, diamonds(3)), content(0, other()), closing()],
    &[(5, "5 minecraft:stone")]
)]
#[case::a_hotbar_slot_and_then_the_chests(
    Scene::chest,
    vec![slot_of(0, 36, diamonds(3)), slot_of(WINDOW, CHEST_PLAYER + 27, diamonds(4)), closing()],
    &[(36, "4 minecraft:diamond")]
)]
#[case::the_inventorys_own_packet_and_then_the_chests(
    Scene::chest,
    vec![slot_by_itself(9, diamonds(3)), slot_of(WINDOW, CHEST_PLAYER, diamonds(4)), closing()],
    &[(9, "4 minecraft:diamond")]
)]
#[case::the_chests_and_then_the_inventorys_own_packet(
    Scene::chest,
    vec![slot_of(WINDOW, CHEST_PLAYER, diamonds(4)), slot_by_itself(9, diamonds(3)), closing()],
    &[(9, "3 minecraft:diamond")]
)]
fn a_known_slot_is_what_the_frames_packets_told_last(
    #[case] before: fn(&mut Scene),
    #[case] packets: Vec<ClientboundGamePacket>,
    #[case] slots: &[(u16, &str)],
) {
    let mut scene = Scene::told();
    before(&mut scene);

    scene.frame(packets.iter().map(sent));

    let facts = scene.facts();
    let inventory = scene.view().inventory;
    let read = |index: u16| {
        let item = inventory.slot(index).unwrap().item().unwrap();
        format!("{} {}", item.count(), item.id().as_str())
    };
    for (index, told) in slots {
        assert_eq!(at(&facts, *index).as_deref(), Some(*told), "slot {index}");
        assert_eq!(read(*index), *told, "a script's slot {index}");
    }
    assert_eq!(known(&facts), every_slot());
}

/// The same with the chest still open: its copy of the bot's slots is the
/// one that's read.
#[rstest]
#[case::a_hotbar_slot_and_then_the_chests(
    vec![slot_of(0, 36, diamonds(3)), slot_of(WINDOW, CHEST_PLAYER + 27, diamonds(4))],
    36, "4 minecraft:diamond"
)]
#[case::the_chests_and_then_a_hotbar_slot(
    vec![slot_of(WINDOW, CHEST_PLAYER + 27, diamonds(4)), slot_of(0, 36, diamonds(3))],
    36, "3 minecraft:diamond"
)]
#[case::the_inventorys_own_packet_and_then_the_chests(
    vec![slot_by_itself(9, diamonds(3)), slot_of(WINDOW, CHEST_PLAYER, diamonds(4))],
    9, "4 minecraft:diamond"
)]
#[case::the_whole_inventory(vec![content(0, other())], 9, "9 minecraft:stone")]
fn a_known_slot_beside_a_chest_is_what_the_frames_packets_told_last(
    #[case] packets: Vec<ClientboundGamePacket>,
    #[case] index: u16,
    #[case] told: &str,
) {
    let mut scene = Scene::told();
    scene.chest();

    scene.frame(packets.iter().map(sent));

    let facts = scene.facts();
    assert_eq!(at(&facts, index).as_deref(), Some(told));
    assert_eq!(known(&facts), main_slots());
}

/// A world change and the new world's first screen in one frame: the end of
/// the old one's screen isn't the end of the new one's, which goes on being
/// read, and closes with what it told last.
#[test]
fn a_screen_that_opens_in_the_frame_the_one_before_ended_stays_open() {
    let mut scene = Scene::told();
    scene.chest();

    scene.frame([
        sent(&respawn()),
        sent(&content(0, own())),
        sent(&opening_in(OTHER, MenuKind::Generic9x3)),
        sent(&content(OTHER, chest(27, &other()[9..45]))),
    ]);
    let open = scene.facts();
    let shown = scene.view().screen.unwrap();
    scene.slot(OTHER, CHEST_PLAYER, diamonds(3));
    let later = scene.facts();
    scene.receives(ClientboundGamePacket::ContainerClose(
        ClientboundContainerClose {
            container_id: OTHER,
        },
    ));

    assert_eq!(known(&open), main_slots());
    assert_eq!(at(&open, 9).as_deref(), Some("9 minecraft:stone"));
    assert_eq!(shown.player().count(), 36);
    assert_eq!(at(&later, 9).as_deref(), Some("3 minecraft:diamond"));
    let facts = scene.facts();
    assert_eq!(known(&facts), every_slot());
    assert_eq!(at(&facts, 9).as_deref(), Some("3 minecraft:diamond"));
    assert_eq!(at(&facts, 10).as_deref(), Some("10 minecraft:stone"));
    assert_eq!(at(&facts, 5).as_deref(), Some("1 minecraft:iron_helmet"));
}

/// A chest whose place a sign editor and then a lectern took in one frame:
/// azalea never copied the chest's slots back, and the lectern's window
/// tells none, so window 0 is as it was before the chest.
#[test]
fn slots_azalea_never_copied_back_are_not_known() {
    let mut scene = Scene::told();
    scene.chest();
    scene.slot(WINDOW, CHEST_PLAYER, diamonds(3));

    scene.frame([
        sent(&sign_editor()),
        sent(&opening_in(OTHER, MenuKind::Lectern)),
        sent(&content(
            OTHER,
            vec![ItemStack::new(ItemKind::WrittenBook, 1)],
        )),
    ]);
    scene.receives(ClientboundGamePacket::ContainerClose(
        ClientboundContainerClose {
            container_id: OTHER,
        },
    ));

    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
    scene.content(0, own());
    assert_eq!(known(&scene.facts()), every_slot());
}

/// The server's close empties window 0 after it was told, and a screen that
/// shows none of the bot's slots, or lays them out otherwise, opens behind
/// it: window 0 is as it was told all the same, while that screen is open and
/// once it's closed.
#[rstest]
#[case::a_lectern(MenuKind::Lectern)]
#[case::a_jukebox(MenuKind::Jukebox)]
fn window_0_is_as_it_was_told_behind_the_next_screen(#[case] next: MenuKind) {
    let of_a_script = |scene: &Scene, index| {
        let inventory = scene.view().inventory;
        let item = inventory.slot(index).and_then(|slot| slot.item());
        item.map(|item| u16::try_from(item.count().get()).unwrap())
    };
    let mut scene = Scene::told();

    scene.frame([
        sent(&opening(MenuKind::Generic9x3)),
        sent(&respawn_keeping(3)),
        sent(&content(0, other())),
        sent(&closing()),
        sent(&opening_in(OTHER, next)),
    ]);
    let open: Vec<_> = (9..45).map(|index| of_a_script(&scene, index)).collect();
    scene.slot(0, 36, diamonds(36));
    scene.closes();

    let as_told: Vec<_> = (9..45).map(Some).collect();
    assert_eq!(open, as_told, "for a script, while the screen is open");
    let closed: Vec<_> = (9..45).map(|index| of_a_script(&scene, index)).collect();
    assert_eq!(closed, as_told, "for a script, once it's closed");
    let facts = scene.facts();
    assert_eq!(at(&facts, 36).as_deref(), Some("36 minecraft:diamond"));
    // A jukebox's window has the bot's slots, and told this one alone: the
    // others may have changed behind it.
    let known = (next == MenuKind::Lectern).then(|| "9 minecraft:stone".to_owned());
    assert_eq!(at(&facts, 9), known);
}

/// A jukebox, a chest that tells the bot's slots, and a third screen, all in
/// one frame: the third stands before what the chest told, not before what
/// the bot had when the jukebox opened.
#[rstest]
#[case::a_lectern(MenuKind::Lectern)]
#[case::a_jukebox(MenuKind::Jukebox)]
fn what_a_chest_between_two_screens_told_is_what_the_bot_has(#[case] next: MenuKind) {
    let of_a_script = |scene: &Scene| -> Vec<_> {
        let inventory = scene.view().inventory;
        (9..45)
            .map(|index| {
                let item = inventory.slot(index).and_then(|slot| slot.item());
                item.map(|item| u16::try_from(item.count().get()).unwrap())
            })
            .collect()
    };
    let mut scene = Scene::told();

    scene.frame([
        sent(&opening(MenuKind::Jukebox)),
        sent(&opening_in(OTHER, MenuKind::Generic9x3)),
        sent(&content(OTHER, chest(27, &other()[9..45]))),
        sent(&opening_in(OTHER + 1, next)),
    ]);
    let open = of_a_script(&scene);
    scene.closes();

    let as_told: Vec<_> = (9..45).map(Some).collect();
    assert_eq!(open, as_told, "for a script, while the screen is open");
    assert_eq!(
        of_a_script(&scene),
        as_told,
        "for a script, once it's closed"
    );
    // A jukebox's window has the bot's slots, and told none of them.
    let known = (next == MenuKind::Lectern).then(|| "9 minecraft:stone".to_owned());
    assert_eq!(at(&scene.facts(), 9), known);
}

/// A screen that opens and closes in one frame with no content: azalea has
/// copied its empty slots over window 0 before fleet-mc reads of either.
#[rstest]
#[case::a_chest(|_: &mut Scene| {}, MenuKind::Generic9x3, vec![])]
#[case::a_jukebox(|_: &mut Scene| {}, MenuKind::Jukebox, vec![])]
#[case::a_lectern(|_: &mut Scene| {}, MenuKind::Lectern, vec![])]
#[case::a_chest_that_would_be_closed_too(
    |scene: &mut Scene| { scene.chest(); scene.bot_closes(); },
    MenuKind::Generic9x3,
    vec![]
)]
#[case::a_chest_whose_place_a_sign_took(
    |_: &mut Scene| {},
    MenuKind::Generic9x3,
    vec![sent(&sign_editor())]
)]
#[case::a_lectern_whose_place_a_sign_took(
    |_: &mut Scene| {},
    MenuKind::Lectern,
    vec![sent(&sign_editor())]
)]
fn slots_a_screen_of_one_frame_took_away_are_not_known(
    #[case] before: fn(&mut Scene),
    #[case] kind: MenuKind,
    #[case] between: Vec<Vec<u8>>,
) {
    let mut scene = Scene::told();
    before(&mut scene);

    let mut packets = vec![sent(&slot_of(0, 36, diamonds(3))), sent(&opening(kind))];
    packets.extend(between);
    packets.push(sent(&closing()));
    scene.frame(packets);

    let facts = scene.facts();
    assert_eq!(known(&facts), [5, 6, 7, 8, 36, 45]);
    assert_eq!(at(&facts, 36).as_deref(), Some("3 minecraft:diamond"));
    scene.slot(0, 9, diamonds(9));
    assert_eq!(
        at(&scene.facts(), 9).as_deref(),
        Some("9 minecraft:diamond")
    );
}

/// What the server tells in a window the bot has closed, before it read the
/// close: a vanilla client and azalea leave it out, and the server never
/// tells it again. A slot it told as it already is stays known.
#[rstest]
#[case::after_the_bots_own_close(|scene: &mut Scene| { scene.chest(); scene.bot_closes(); }, WINDOW)]
#[case::after_a_sign_editor_took_its_place(
    |scene: &mut Scene| { scene.chest(); scene.receives(sign_editor()); },
    WINDOW
)]
#[case::after_a_screen_that_was_closed_too(
    |scene: &mut Scene| {
        scene.chest();
        scene.bot_closes();
        scene.receives(opening_in(OTHER, MenuKind::Generic9x3));
    },
    OTHER
)]
fn a_slot_told_in_a_window_the_bot_closed_is_not_known(
    #[case] closes: fn(&mut Scene),
    #[case] window: i32,
) {
    let mut scene = Scene::told();
    closes(&mut scene);
    let before = scene.facts();

    scene.slot(window, CHEST_PLAYER, diamonds(3));
    scene.slot(window, CHEST_PLAYER + 27, own()[36].clone());
    scene.slot(window, 0, diamonds(5));
    let after = scene.facts();
    let mut content_too = chest(27, &own()[9..45]);
    content_too[usize::from(CHEST_PLAYER) + 1] = diamonds(1);
    scene.content(window, content_too);

    assert!(before.inventory_is_whole());
    assert_eq!(known(&after), all_but(&[9]));
    assert_eq!(known(&scene.facts()), all_but(&[9, 10]));
    scene.slot(0, 9, diamonds(3));
    assert_eq!(
        at(&scene.facts(), 9).as_deref(),
        Some("3 minecraft:diamond")
    );
}

/// A change of dimension with a chest open: the server's player is the same
/// one, so it may tell what changed in the chest's window once more before it
/// closes it. azalea takes that while its own copy of the chest is open, to
/// the end of the frame with the respawn, and leaves it out after.
#[rstest]
#[case::in_the_respawns_frame(true, Some("3 minecraft:diamond"))]
#[case::in_the_next_frame(false, None)]
fn a_slot_told_in_the_old_chest_after_a_respawn_is_the_last_word(
    #[case] in_one_frame: bool,
    #[case] then: Option<&str>,
) {
    let mut scene = Scene::told();
    scene.chest();
    let mut frame = vec![sent(&respawn_keeping(3)), sent(&content(0, own()))];

    if !in_one_frame {
        scene.frame(core::mem::take(&mut frame));
        assert!(scene.facts().inventory_is_whole());
    }
    frame.extend([
        sent(&slot_of(WINDOW, CHEST_PLAYER, diamonds(3))),
        sent(&slot_of(WINDOW, CHEST_PLAYER + 27, own()[36].clone())),
        sent(&closing()),
    ]);
    scene.frame(frame);

    let facts = scene.facts();
    assert_eq!(at(&facts, 9).as_deref(), then);
    assert_eq!(at(&facts, 36).as_deref(), Some("36 minecraft:dirt"));
    let known_too = usize::from(then.is_some());
    assert_eq!(held_and_known(&facts), (Some(0), 40 + known_too));
}

/// Another server's player, or a new one's, never had the chest: what comes
/// in a window of its number isn't the chest's.
#[rstest]
#[case::after_a_login(vec![sent(&login(BOT))])]
#[case::after_a_configuration(vec![
    start_configuration(),
    finish_configuration(),
    sent(&login(BOT)),
])]
fn the_old_chests_window_says_nothing_after_a_login(#[case] mut frame: Vec<Vec<u8>>) {
    let mut scene = Scene::told();
    scene.chest();
    scene.bot_closes();
    frame.extend([sent(&held(0)), sent(&content(0, own()))]);
    scene.frame(frame);
    let before = scene.facts();

    scene.slot(WINDOW, CHEST_PLAYER, own()[9].clone());

    assert!(before.inventory_is_whole());
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

/// Nobody read the respawn, so the bot still shows the chest: its copy of the
/// bot's slots is the old one, and its close puts that into window 0.
#[test]
fn a_chests_slots_from_before_a_respawn_nobody_read_are_not_known() {
    let mut scene = Scene::told();
    scene.chest();

    scene.frame([
        cut(&respawn_keeping(3)),
        sent(&held(0)),
        sent(&content(0, other())),
    ]);
    scene.slot(WINDOW, CHEST_PLAYER, diamonds(3));
    scene.closes();

    let facts = scene.facts();
    assert_eq!(known(&facts), [5, 6, 7, 8, 9, 45]);
    assert_eq!(at(&facts, 5).as_deref(), Some("5 minecraft:stone"));
    assert_eq!(at(&facts, 9).as_deref(), Some("3 minecraft:diamond"));
}

/// The same in a window nobody saw open: azalea couldn't read which kind it
/// is, or leaves a mount's out. What comes in it may be any of the bot's 36
/// slots, and what the server tells after it counts.
#[rstest]
#[case::an_opening_nobody_read(cut(&opening_in(OTHER, MenuKind::Generic9x3)))]
#[case::a_mounts(sent(&mounts_opening(OTHER)))]
fn a_slot_told_in_a_window_nobody_saw_leaves_the_36_unknown(#[case] opens: Vec<u8>) {
    let mut scene = Scene::told();
    scene.frame([opens]);
    scene.closes();
    scene.content(0, own());
    let before = scene.facts();

    scene.frame([
        sent(&slot_of(0, 36, diamonds(1))),
        sent(&slot_of(OTHER, CHEST_PLAYER, diamonds(3))),
        sent(&slot_of(0, 37, diamonds(2))),
    ]);

    assert!(before.inventory_is_whole());
    let facts = scene.facts();
    assert_eq!(known(&facts), [5, 6, 7, 8, 37, 45]);
    assert_eq!(at(&facts, 37).as_deref(), Some("2 minecraft:diamond"));
    scene.content(0, own());
    assert!(scene.facts().inventory_is_whole());
}

/// And where nobody could read even the name of the packet that opened it.
#[rstest]
#[case::with_no_screen_open(|_: &mut Scene| {})]
#[case::with_a_chest_closed_before(|scene: &mut Scene| { scene.chest(); scene.closes(); })]
// A server numbers its windows anew for a player it makes anew, and a
// lectern's window has none of the bot's slots.
#[case::with_the_number_of_a_lectern_before(|scene: &mut Scene| {
    scene.receives(opening_in(OTHER, MenuKind::Lectern));
    scene.closes();
    scene.receives(respawn_keeping(0));
})]
fn a_slot_told_in_a_window_nobody_heard_of_leaves_the_36_unknown(#[case] before: fn(&mut Scene)) {
    let mut scene = Scene::told();
    before(&mut scene);
    scene.frame([vec![0xff, 0x7f], sent(&held(0)), sent(&content(0, own()))]);
    let told = scene.facts();

    scene.slot(OTHER, CHEST_PLAYER, diamonds(3));

    assert!(told.inventory_is_whole());
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

/// The bot still shows the chest it had, which that window took the place of:
/// what was told as the chest's isn't the last word either.
#[test]
fn a_chests_slot_is_not_known_once_a_window_nobody_heard_of_is_told_in() {
    let mut scene = Scene::told();
    scene.chest();
    scene.frame([
        vec![0xff, 0x7f],
        sent(&held(0)),
        sent(&slot_by_itself(10, diamonds(5))),
    ]);
    let told = scene.facts();

    scene.slot(OTHER, CHEST_PLAYER + 1, diamonds(3));

    assert_eq!(known(&told), [10]);
    assert_eq!(known(&scene.facts()), [0_u16; 0]);
}

/// Only the live view forgets them. azalea's close puts the chest's old slots
/// into window 0, and what the frame told of them goes there after it: a
/// script reads that, whatever nobody knows.
#[rstest]
#[case::by_itself(slot_by_itself(9, diamonds(5)))]
#[case::in_the_whole_inventory(content(0, vec![diamonds(5); 46]))]
fn a_script_reads_what_a_frame_told_whatever_an_unseen_window_told_in_it(
    #[case] told: ClientboundGamePacket,
) {
    let mut scene = Scene::told();
    scene.chest();

    scene.frame([
        sent(&mounts_opening(OTHER)),
        sent(&told),
        sent(&slot_of(OTHER, CHEST_PLAYER, diamonds(3))),
        sent(&closing()),
    ]);

    assert_eq!(of_a_script(&scene, 9), "5 minecraft:diamond");
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

/// The same of a screen that opens before the reply to the bot's own close,
/// and is closed too, with a packet beside it nobody could read the name of.
#[test]
fn what_a_screen_told_that_is_closed_too_counts_whatever_nobody_read_before_it() {
    let mut scene = Scene::told();
    scene.chest();
    scene.bot_closes();

    scene.frame([
        sent(&opening_in(OTHER, MenuKind::Generic9x3)),
        vec![0xff, 0x7f],
        sent(&held(0)),
        sent(&slot_of(OTHER, CHEST_PLAYER, diamonds(5))),
    ]);

    assert_eq!(of_a_script(&scene, 9), "5 minecraft:diamond");
    assert_eq!(
        at(&scene.facts(), 9).as_deref(),
        Some("5 minecraft:diamond")
    );
    assert_eq!(known(&scene.facts()), [9]);
}

/// Or in one the bot has open and takes for one it doesn't have: in a frame
/// with another server in it, an opening nobody could read has no exact
/// place, so it counts as after the chest's.
#[rstest]
#[case::a_slot(slot_of(WINDOW, CHEST_PLAYER, diamonds(3)))]
#[case::a_whole_content(content(WINDOW, chest(27, &[(); 36].map(|()| diamonds(3)))))]
fn what_a_chest_told_that_is_taken_for_an_unseen_one_leaves_the_36_unknown(
    #[case] told: ClientboundGamePacket,
) {
    let mut scene = Scene::told();
    scene.frame([
        start_configuration(),
        finish_configuration(),
        sent(&login(BOT)),
        sent(&held(0)),
        cut(&opening_in(OTHER, MenuKind::Generic9x3)),
        sent(&opening_in(WINDOW, MenuKind::Generic9x3)),
    ]);

    scene.frame([sent(&content(0, own())), sent(&told), sent(&closing())]);

    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

/// A click in the bot's own inventory behind a mount's screen: the server
/// drops it, and answers what's behind it as if it had done it.
#[test]
fn armor_a_click_takes_off_while_a_mounts_screen_is_open_is_not_known() {
    let mut scene = Scene::told();
    scene.command(MenuCommand::OpenInventory);
    scene.receives(mounts_opening(OTHER));

    scene.clicks(ClickKind::Shift, 5);
    scene.receives(reply());
    scene.closes();

    assert_eq!(known(&scene.facts()), [6, 7, 8, 45]);
}

/// The same behind a chest that the bot no longer shows and the server never
/// heard was closed. (After a packet nobody could read even the name of, the
/// gate lets no click out.)
#[rstest]
#[case::a_sign_editor_took_its_place(|scene: &mut Scene| scene.receives(sign_editor()))]
#[case::the_bot_died(Scene::dies)]
#[case::the_bot_changed_dimension(|scene: &mut Scene| scene.receives(respawn_keeping(3)))]
fn a_click_the_server_may_drop_for_a_screen_it_has_open_is_not_believed(
    #[case] ends: fn(&mut Scene),
) {
    let mut scene = Scene::told();
    scene.chest();
    ends(&mut scene);
    scene.command(MenuCommand::OpenInventory);
    scene.content(0, own());
    let before = scene.facts();

    scene.clicks(ClickKind::Shift, 5);
    scene.receives(reply());

    assert!(before.inventory_is_whole());
    assert_eq!(known(&scene.facts()), all_but(&[5, 10]));
}

/// Once the server closed it, or was told that the bot did, there's nothing
/// it could drop the click for.
#[rstest]
#[case::by_the_server(Scene::closes)]
#[case::by_the_bot(|scene: &mut Scene| {
    scene.bot_closes();
    scene.receives(reply());
})]
#[case::by_the_server_after_a_sign_editor(|scene: &mut Scene| {
    scene.receives(sign_editor());
    scene.closes();
})]
#[case::by_a_respawn(|scene: &mut Scene| {
    scene.dies();
    scene.frame([sent(&respawn_keeping(0)), sent(&held(0)), sent(&content(0, own()))]);
})]
fn an_answered_click_in_the_bots_inventory_is_believed_once_the_chest_is_closed(
    #[case] closes: fn(&mut Scene),
) {
    let mut scene = Scene::told();
    scene.chest();
    closes(&mut scene);
    scene.command(MenuCommand::OpenInventory);

    scene.clicks(ClickKind::Shift, 5);
    scene.receives(reply());

    let facts = scene.facts();
    assert_eq!(at(&facts, 5).as_deref(), Some(""));
    assert_eq!(known(&facts), every_slot());
}

/// And in one that ends in the frame that told in it, whatever ends it: what
/// the frame told before it is no longer the server's last word on any of the
/// 36, and what it told after it is.
#[rstest]
fn a_slot_told_in_a_window_nobody_saw_that_ends_in_the_frame_leaves_the_36_unknown(
    #[values(cut(&opening_in(OTHER, MenuKind::Generic9x3)), sent(&mounts_opening(OTHER)))]
    opens: Vec<u8>,
    #[values(closing(), sign_editor(), opening_in(OTHER + 1, MenuKind::Lectern))]
    ends: ClientboundGamePacket,
) {
    let mut scene = Scene::told();

    scene.frame([
        sent(&slot_of(0, 36, diamonds(1))),
        opens,
        sent(&slot_of(OTHER, CHEST_PLAYER + 27, diamonds(3))),
        sent(&slot_of(0, 37, diamonds(2))),
        sent(&ends),
    ]);
    scene.closes();

    let facts = scene.facts();
    assert_eq!(known(&facts), [5, 6, 7, 8, 37, 45]);
    assert_eq!(at(&facts, 37).as_deref(), Some("2 minecraft:diamond"));
}

/// A slot of window 0 outside the hotbar, told while a chest is open:
/// azalea leaves it out, as a vanilla client does.
#[test]
fn a_slot_of_window_0_that_is_left_out_beside_a_chest_is_not_known() {
    let mut scene = Scene::told();
    scene.chest();

    scene.slot(0, 9, diamonds(3));
    let open = scene.facts();
    scene.closes();
    let closed = scene.facts();
    scene.chest();

    assert_eq!(known(&open), (10..=44).collect::<Vec<u16>>());
    assert_eq!(at(&closed, 9), None);
    assert_eq!(at(&scene.facts(), 9).as_deref(), Some("9 minecraft:gravel"));
}

/// A Paper server tells the armor in window 0 while a container is open,
/// and never again after the close (`tests/minecraft/live.rs`). azalea
/// leaves such a slot out.
#[test]
fn armor_told_while_a_container_was_open_is_known_after_its_close() {
    let mut scene = Scene::told();
    scene.chest();

    scene.slot(0, 5, ItemStack::new(ItemKind::DiamondHelmet, 1));
    scene.slot(0, 45, ItemStack::new(ItemKind::Emerald, 2));
    let open = scene.facts();
    scene.closes();

    assert_eq!(known(&open), main_slots());
    let facts = scene.facts();
    assert_eq!(at(&facts, 5).as_deref(), Some("1 minecraft:diamond_helmet"));
    assert_eq!(at(&facts, 45).as_deref(), Some("2 minecraft:emerald"));
}

/// The two screens azalea lays out otherwise than the server: fleet-mc
/// keeps the bot's 36 slots itself. A jukebox's window has them, a
/// lectern's has its book alone.
#[test]
fn a_jukeboxs_window_tells_the_bots_slots() {
    let mut scene = Scene::told();
    scene.opens(MenuKind::Jukebox);
    assert_eq!(known(&scene.facts()), Vec::<u16>::new());

    scene.content(WINDOW, chest(27, &own()[9..45]));
    scene.slot(WINDOW, CHEST_PLAYER, ItemStack::new(ItemKind::Gravel, 8));

    let facts = scene.facts();
    assert_eq!(known(&facts), main_slots());
    assert_eq!(at(&facts, 9).as_deref(), Some("8 minecraft:gravel"));
    assert_eq!(at(&facts, 36).as_deref(), Some("36 minecraft:dirt"));
}

#[test]
fn a_lecterns_window_tells_none_of_the_bots_slots() {
    let mut scene = Scene::told();
    scene.opens(MenuKind::Lectern);
    scene.content(WINDOW, vec![ItemStack::new(ItemKind::WrittenBook, 1)]);

    let open = scene.facts();
    scene.closes();

    assert_eq!(known(&open), Vec::<u16>::new());
    assert_eq!(open.held(), Some(HotbarSlot::FIRST));
    let facts = scene.facts();
    assert_eq!(known(&facts), every_slot());
    assert_eq!(at(&facts, 9).as_deref(), Some("9 minecraft:gravel"));
}

/// A mount's screen, which azalea leaves out: the server tells the bot's 36
/// slots in a window the bot doesn't have.
#[test]
fn a_mounts_screen_leaves_the_bots_slots_unknown() {
    let mut scene = Scene::told();

    scene.receives(mounts_opening(WINDOW));
    let open = scene.facts();
    scene.closes();

    assert_eq!(known(&open), Vec::<u16>::new());
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

// --- What the bot's own clicks predict ---

/// The bot's last hotbar slot, where a shift-click in the chest puts the
/// stack it moves.
const MOVED_TO: u16 = 44;

/// Every slot but `left_out`.
fn all_but(left_out: &[u16]) -> Vec<u16> {
    (every_slot().into_iter())
        .filter(|slot| !left_out.contains(slot))
        .collect()
}

/// What a script reads in slot `index` of the bot's inventory: as [`at`],
/// and it's never told that a slot isn't known.
fn of_a_script(scene: &Scene, index: u16) -> String {
    let inventory = scene.view().inventory;
    let item = inventory.slot(index).and_then(|slot| slot.item());
    item.map_or_else(String::new, |item| {
        format!("{} {}", item.count(), item.id().as_str())
    })
}

/// The server says nothing of a click it did as the bot predicted it, and
/// nothing of one it dropped because its screen was gone. So once the click
/// ends without having been confirmed, nobody knows the slots it changed,
/// until the server tells them. A script reads them as before.
#[rstest]
#[case::the_server_closed_its_screen(|scene: &mut Scene| scene.closes())]
#[case::a_sign_editor_took_its_place(|scene: &mut Scene| scene.receives(sign_editor()))]
#[case::the_bot_closed_it(Scene::bot_closes)]
fn a_replaced_clicks_prediction_is_not_known(#[case] ends: fn(&mut Scene)) {
    let mut scene = Scene::told();
    scene.chest();
    scene.clicks(ClickKind::Shift, 0);
    let clicked = scene.facts();

    ends(&mut scene);
    scene.receives(reply());

    assert_eq!(
        at(&clicked, MOVED_TO).as_deref(),
        Some("1 minecraft:stone"),
        "until it's answered it's shown as the bot predicts it"
    );
    assert_eq!(known(&scene.facts()), all_but(&[MOVED_TO]));
    assert_eq!(of_a_script(&scene, MOVED_TO), "1 minecraft:stone");
    scene.slot(0, MOVED_TO, ItemStack::Empty);
    assert_eq!(at(&scene.facts(), MOVED_TO).as_deref(), Some(""));
}

/// The screen is still open, and nobody knows whether the server ever read
/// the click.
#[test]
fn an_unanswered_clicks_prediction_is_not_known() {
    let mut scene = Scene::told();
    scene.chest();
    scene.clicks(ClickKind::Shift, 0);

    scene.ticks(ClickGate::UNANSWERED_AFTER);
    let open = scene.facts();
    scene.closes();
    scene.receives(reply());

    let but_worn: Vec<u16> = (9..MOVED_TO).collect();
    assert_eq!(known(&open), but_worn);
    assert_eq!(known(&scene.facts()), all_but(&[MOVED_TO]));
}

/// A server that did otherwise says so before it answers, so an answer with
/// nothing before it says that the slots are as the bot predicted them. A
/// container the server had open before the chest is no more.
#[rstest]
#[case::in_the_first_screen(|_: &mut Scene| {})]
#[case::in_a_chest_over_another_screen(|scene: &mut Scene| {
    scene.receives(opening_in(OTHER, MenuKind::Generic9x3));
})]
fn an_answered_clicks_prediction_is_known(#[case] before: fn(&mut Scene)) {
    let mut scene = Scene::told();
    before(&mut scene);
    scene.chest();
    scene.clicks(ClickKind::Shift, 0);

    scene.receives(reply());
    let open = scene.facts();
    scene.closes();

    assert_eq!(known(&open), main_slots());
    assert_eq!(known(&scene.facts()), every_slot());
    let moved = at(&scene.facts(), MOVED_TO);
    assert_eq!(moved.as_deref(), Some("1 minecraft:stone"));
}

/// What the server tells of such a slot after the click counts, whenever
/// among the packets of the click's end it comes.
#[rstest]
#[case::before_the_close(
    vec![slot_of(WINDOW, CHEST_PLAYER + 35, diamonds(3)), closing(), reply()],
    "3 minecraft:diamond"
)]
#[case::between_the_close_and_the_answer(
    vec![closing(), slot_of(0, MOVED_TO, diamonds(3)), reply()],
    "3 minecraft:diamond"
)]
#[case::after_the_answer(
    vec![closing(), reply(), slot_of(0, MOVED_TO, diamonds(3))],
    "3 minecraft:diamond"
)]
// What azalea leaves out is compared with the prediction it has.
#[case::in_a_window_the_bot_has_closed(
    vec![
        sign_editor(),
        slot_of(WINDOW, CHEST_PLAYER + 35, ItemStack::new(ItemKind::Stone, 1)),
        reply(),
    ],
    "1 minecraft:stone"
)]
fn a_slot_told_since_a_click_is_known_whatever_becomes_of_the_click(
    #[case] packets: Vec<ClientboundGamePacket>,
    #[case] told: &str,
) {
    let mut scene = Scene::told();
    scene.chest();
    scene.clicks(ClickKind::Shift, 0);

    scene.frame(packets.iter().map(sent));

    let facts = scene.facts();
    assert_eq!(at(&facts, MOVED_TO).as_deref(), Some(told));
    assert_eq!(known(&facts), every_slot());
}

/// A batch of shift-clicks is one action with one answer, over several game
/// ticks: none of its moves was confirmed.
#[test]
fn no_move_of_a_replaced_batch_is_known() {
    let mut scene = Scene::told();
    scene.opens(MenuKind::Generic9x3);
    let mut items = vec![ItemStack::new(ItemKind::Stone, 64); 27];
    items.extend_from_slice(&own()[9..45]);
    scene.content(WINDOW, items);
    let screen = scene.view().screen.unwrap();
    let batch = ShiftBatch::on(&screen, 0, Some(PerTick::try_from(1).unwrap())).unwrap();
    scene.command(MenuCommand::Act(MenuAction::ShiftBatch(Box::new(batch))));
    scene.ticks(Duration::from_millis(50));
    let moved = scene.facts();

    scene.closes();
    scene.receives(reply());

    for slot in [43, 44] {
        assert_eq!(at(&moved, slot).as_deref(), Some("64 minecraft:stone"));
    }
    assert_eq!(known(&scene.facts()), all_but(&[43, 44]));
}

/// A click in the bot's own inventory may take the armor off. A screen that
/// the server opened before it read the click ends it, one the bot doesn't
/// have as well: nothing says of that one that the click's screen is gone.
#[rstest]
#[case::a_chest(vec![sent(&opening_in(OTHER, MenuKind::Generic9x3))])]
#[case::one_nobody_read(vec![cut(&opening_in(OTHER, MenuKind::Generic9x3))])]
#[case::a_mounts(vec![sent(&mounts_opening(OTHER))])]
fn armor_a_click_took_off_behind_a_servers_screen_is_not_known(#[case] opens: Vec<Vec<u8>>) {
    let mut scene = Scene::told();
    scene.command(MenuCommand::OpenInventory);
    scene.clicks(ClickKind::Shift, 5);
    let clicked = scene.facts();

    scene.frame(opens);
    scene.receives(reply());
    scene.closes();

    assert_eq!(at(&clicked, 5).as_deref(), Some(""));
    assert_eq!(known(&scene.facts()), [6, 7, 8, 45]);
    assert_eq!(of_a_script(&scene, 5), "");
}

/// What azalea couldn't read, and which slots nobody knows then (ADR-0062).
#[rstest]
#[case::a_slot(unread(&ClientboundGamePacket::ContainerSetSlot(
    ClientboundContainerSetSlot {
        container_id: 0,
        state_id: 9,
        slot: 9,
        item_stack: marked(ItemKind::Dirt),
    },
)), true)]
#[case::a_slot_of_the_inventorys_own_packet(unread(&ClientboundGamePacket::SetPlayerInventory(
    ClientboundSetPlayerInventory { slot: 3, contents: marked(ItemKind::Dirt) },
)), true)]
#[case::the_whole_content(unread(&content(0, vec![marked(ItemKind::Dirt); 46])), true)]
#[case::a_screens_opening(unread(&ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
    container_id: WINDOW,
    menu_type: MenuKind::Generic9x3,
    title: mark(),
})), true)]
// It may have been of the vitals too.
#[case::a_packet_without_a_name(vec![0xff, 0x7f], false)]
#[case::a_configurations_start([start_configuration(), vec![0]].concat(), false)]
#[case::the_held_slot(cut(&held(0)), true)]
fn slots_a_packet_nobody_read_may_have_changed_are_not_known(
    #[case] bytes: Vec<u8>,
    #[case] vitals_are_left: bool,
) {
    let mut scene = Scene::told();

    scene.cant_read(bytes);

    let facts = scene.facts();
    assert_eq!(known(&facts), Vec::<u16>::new());
    assert_eq!(
        facts.vitals(),
        vitals_are_left.then(|| vitals(13.5, Some(20.0), 17))
    );
    scene.receives(held(0));
    scene.content(0, own());
    scene.closes();
    scene.content(0, own());
    assert_eq!(known(&scene.facts()), every_slot());
}

/// The page of a menu azalea couldn't read: the bot's slots are the ones of
/// the page before, which nobody knows to be right. The armor isn't the
/// container's to tell.
#[test]
fn a_containers_page_nobody_read_leaves_the_bots_36_slots_unknown() {
    let mut scene = Scene::told();
    scene.chest();

    scene.cant_read(unread(&content(WINDOW, {
        let mut items = chest(27, &own()[9..45]);
        items[0] = marked(ItemKind::Dirt);
        items
    })));
    let open = scene.facts();
    scene.closes();

    assert_eq!(known(&open), Vec::<u16>::new());
    assert_eq!(known(&scene.facts()), [5, 6, 7, 8, 45]);
}

/// A sidebar's line, a title, chat: a server sends many azalea can't read.
#[test]
fn a_packet_that_isnt_about_the_bots_slots_changes_nothing() {
    let mut scene = Scene::told();

    scene.cant_read(unread(&ClientboundGamePacket::SystemChat(
        azalea::protocol::packets::game::ClientboundSystemChat {
            content: mark(),
            overlay: false,
        },
    )));

    assert_eq!(known(&scene.facts()), every_slot());
}

// --- An item ---

fn told_item(stack: ItemStack) -> fleet_core::live::LiveItem {
    let mut scene = Scene::told();
    scene.slot(0, 9, stack);
    match scene.facts().slot(slot(9)) {
        SlotValue::Item(item) => item.clone(),
        other => panic!("the item is known, not {other:?}"),
    }
}

#[test]
fn an_item_has_what_a_script_reads_and_its_uses_when_new() {
    let pickaxe = ItemStack::new(ItemKind::DiamondPickaxe, 1)
        .with_component(components::Damage { amount: 61 })
        .with_component(components::CustomName {
            name: FormattedText::from("Digger"),
        })
        .with_component(components::Lore {
            lines: vec![FormattedText::from("Mines")],
        });

    let item = told_item(pickaxe);

    assert_eq!(item.item().id().as_str(), "minecraft:diamond_pickaxe");
    assert_eq!(item.item().name().as_str(), "Digger");
    assert_eq!(item.item().lore().lines().len(), 1);
    assert_eq!(item.item().durability(), Some(1_500));
    assert_eq!(item.max_durability(), Some(1_561));
}

#[rstest]
#[case::it_doesnt_wear(ItemStack::new(ItemKind::Dirt, 1))]
#[case::it_is_unbreakable(
    ItemStack::new(ItemKind::DiamondPickaxe, 1).with_component(components::Unbreakable)
)]
fn an_item_that_doesnt_wear_has_no_uses(#[case] stack: ItemStack) {
    let item = told_item(stack);

    assert_eq!(item.max_durability(), None);
    assert_eq!(item.item().durability(), None);
}

/// Hidden bytes are a server's, up to megabytes, and a page shows nothing of
/// them: they're neither read nor a change.
#[test]
fn an_items_hidden_components_are_neither_read_nor_a_change() {
    let hidden = |amount: i32| {
        ItemStack::new(ItemKind::Dirt, 1).with_component(components::RepairCost {
            cost: u32::try_from(amount).unwrap(),
        })
    };

    let (one, other) = (told_item(hidden(1)), told_item(hidden(2)));

    assert!(one.item().data().is_empty());
    assert_eq!(one, other);
}

/// A stack azalea holds with a count no item has isn't an empty slot.
#[test]
fn a_stack_without_a_count_is_not_known() {
    let mut scene = Scene::told();
    let bot = scene.bot;
    let mut stack = ItemStackData::from(ItemKind::Dirt);
    stack.count = -1;

    *scene
        .app
        .world_mut()
        .get_mut::<Inventory>(bot)
        .unwrap()
        .inventory_menu
        .slot_mut(9_usize)
        .unwrap() = ItemStack::Present(stack);

    assert_eq!(at(&scene.facts(), 9), None);
    assert_eq!(at(&scene.facts(), 10).as_deref(), Some(""));
}

// --- What a look costs the host thread (Plan.md P18.7) ---

/// Measures one look at every part of a bot whose 41 slots are all filled:
/// with plain tools, with the most text a server can have in each, with ten
/// thousand enchantments that a server registered, and with as many as are
/// read one by one, under short names and the longest a packet carries. The
/// `load` profile runs it and prints the lines; it asserts only that the
/// look is the full one.
#[test]
fn load_a_live_looks_cost_on_the_host_thread() {
    let plain = ItemStack::new(ItemKind::DiamondPickaxe, 1)
        .with_component(components::Damage { amount: 61 });
    let line = "a line a server fills to its last character ".repeat(64);
    let hostile = plain
        .clone()
        .with_component(components::CustomName {
            name: FormattedText::from(line.clone()),
        })
        .with_component(components::Lore {
            lines: vec![FormattedText::from(line); 256],
        });

    let enchanted = |count: usize, of_letters: usize| {
        let levels: HashMap<_, _> = (0..count)
            .map(|number| azalea::Identifier::new(format!("example:e{number:0of_letters$}")))
            .map(|id| (Enchantment::from(id), 1))
            .collect();
        plain
            .clone()
            .with_component(components::Enchantments {
                levels: levels.clone().into_iter().collect(),
            })
            .with_component(components::StoredEnchantments {
                enchantments: levels.into_iter().collect(),
            })
    };
    let many = enchanted(10_000, 1);
    let short = enchanted(64, 1);
    let long = enchanted(64, 32_767 - "example:e".len());

    for (what, stack, rounds) in [
        ("plain tools", plain.clone(), 2_000_u32),
        ("the most text", hostile, 2_000),
        ("ten thousand enchantments", many, 20),
        ("64 enchantments with short names", short, 200),
        ("64 enchantments with the longest names", long, 200),
    ] {
        let mut scene = Scene::told();
        scene.content(0, vec![stack; 46]);
        let begun = Instant::now();
        for _ in 0..rounds {
            assert!(scene.facts().inventory_is_whole());
        }
        let each = begun.elapsed() / rounds;
        let weight = scene.facts().whole(LiveParts::ALL).weight();
        println!("LOAD live look: {each:.1?} a look at 41 slots of {what}, {weight} bytes to tell");
    }
}
