//! A bot's screens, clicks and sign editors on its App, with azalea's own
//! packet handlers and the session's real bridge behind them (Plan.md
//! P16.8 to P16.10; ADR-0051).

use core::num::NonZeroUsize;
use core::time::Duration;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::FormattedText;
use azalea::InGameState;
use azalea::app::App;
use azalea::connection::RawConnection;
use azalea::core::tick::GameTick;
use azalea::ecs::change_detection::{DetectChanges as _, Tick};
use azalea::ecs::entity::Entity;
use azalea::ecs::observer::On;
use azalea::entity::inventory::Inventory;
use azalea::entity::{LocalEntity, PlayerAbilities};
use azalea::inventory::Menu;
use azalea::inventory::operations::ClickType;
use azalea::local_player::WorldHolder;
use azalea::packet::game::{ReceiveGamePacketEvent, SendGamePacketEvent, process_packet};
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::game::c_merchant_offers::{
    DataComponentExactPredicate, ItemCost, MerchantOffer,
};
use azalea::protocol::packets::game::s_client_command::Action as ClientCommand;
use azalea::protocol::packets::game::s_container_click::HashedStack;
use azalea::protocol::packets::game::{
    ClientboundAwardStats, ClientboundContainerClose, ClientboundContainerSetContent,
    ClientboundContainerSetSlot, ClientboundGamePacket, ClientboundMerchantOffers,
    ClientboundOpenScreen, ClientboundOpenSignEditor, ClientboundSetCursorItem,
    ClientboundSetPlayerInventory, ClientboundSetPlayerTeam, ClientboundStartConfiguration,
    ServerboundContainerClick, ServerboundGamePacket, c_set_player_team,
};
use azalea::protocol::simdnbt::Mutf8String;
use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
use azalea::registry::builtin::{ItemKind, MenuKind, Potion};
use azalea::registry::holder::Registries;
use azalea::registry::item::{ItemStack, components};
use azalea::world::{WorldName, Worlds};
use azalea::{BlockPos, Event};
use fleet_core::mc::{MenuCommand, MenuError, MenuView, SessionError, SessionEvent};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::menu::{
    ButtonPress, Click, ClickFate, ClickKind, ClickResult, MenuAction, MenuRefusal, PerTick,
    Rename, Screen, ScreenKind, ShiftBatch, SignAnswer, SignRefusal, SignSide, TradeChoice,
};
use fleet_core::script::{Input, Key, MouseButton};
use fleet_testkit::log_capture;
use fleet_testkit::stopwatch::ManualStopwatch;
use rstest::rstest;
use tracing::Level;

use super::send::perform;
use super::{MenuPlugin, Menus};
use crate::events::{EventSink, LivenessStamps, McEvents, bridge};
use crate::script::{Held, ScriptPlugin};
use crate::testing::{Written, mark, sent, sent_with};
use crate::unread::{Unread, UnreadPlugin};

/// A chest's window, as a server numbers it.
const CHEST: i32 = 1;
/// Where the bot's own 36 slots start in a chest of three rows.
const CHEST_PLAYER: u16 = 27;
/// Where its hotbar starts there.
const CHEST_HOTBAR: u16 = 54;
/// Window 0's first hotbar slot.
const HOTBAR_1: u16 = 36;

/// An App with azalea's inventory plugin, fleet-mc's script and menu
/// plugins, the session's real bridge with `Joined` read, and a bot that
/// records every packet it sends. Its menus' clock stands still but for
/// [`Scene::wait`], so no wait depends on how fast the machine is.
struct Scene {
    app: App,
    bot: Entity,
    clock: ManualStopwatch,
    _sink: EventSink,
    events: McEvents,
    /// Keeps the bot's world alive: azalea's `Worlds` holds it only weakly.
    _world: Box<dyn core::any::Any>,
    sent: Arc<Mutex<Vec<ServerboundGamePacket>>>,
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
        app.add_message::<azalea::packet::game::DeathEvent>()
            .add_message::<azalea::packet::config::ReceiveConfigPacketEvent>()
            .add_message::<azalea::packet::login::ReceiveLoginPacketEvent>();
        app.add_plugins((
            // azalea's own reader, for what comes as bytes (`Scene::frame`).
            azalea::connection::ConnectionPlugin,
            UnreadPlugin {
                placed: super::placed,
            },
            azalea::client_inventory::InventoryPlugin,
            ScriptPlugin(sink.control()),
            MenuPlugin(sink.control()),
        ));
        let mut worlds = Worlds::new();
        let overworld = WorldName::new("minecraft:overworld");
        let world = worlds.get_or_insert(overworld.clone(), 384, -64, &Registries::default());
        app.insert_resource(worlds);
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                Inventory::default(),
                PlayerAbilities::default(),
                overworld,
                RawConnection::new_networkless(ConnectionProtocol::Game),
                InGameState,
            ))
            .id();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&sent);
        app.add_observer(move |packet: On<SendGamePacketEvent>| {
            seen.lock().unwrap().push(packet.event().packet.clone());
        });
        app.update();
        let clock = ManualStopwatch::standing();
        super::set_clock(app.world_mut(), bot, clock.clone());
        let mut scene = Self {
            app,
            bot,
            clock,
            _sink: sink,
            events,
            _world: Box::new(world),
            sent,
        };
        assert_eq!(scene.events(), [SessionEvent::Joined]);
        scene
    }

    /// The server sends `packet`: azalea's own handler runs, then the
    /// frame that reads it, as in a session.
    fn receives(&mut self, packet: ClientboundGamePacket) {
        process_packet(self.app.world_mut(), self.bot, &packet);
        self.app.world_mut().write_message(ReceiveGamePacketEvent {
            entity: self.bot,
            packet: Arc::new(packet),
        });
        self.app.update();
    }

    /// A frame in which the server's `packets` come as bytes: azalea's own
    /// reader reads them, or can't.
    fn frame(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) {
        self.app
            .world_mut()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .extend(packets.into_iter().map(Vec::into_boxed_slice));
        self.app.update();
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

    fn opens(&mut self, window: i32, kind: MenuKind, title: &str) {
        self.receives(ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: window,
            menu_type: kind,
            title: FormattedText::from(title),
        }));
    }

    fn content(&mut self, window: i32, state: u32, items: Vec<ItemStack>, carried: ItemStack) {
        self.receives(ClientboundGamePacket::ContainerSetContent(
            ClientboundContainerSetContent {
                container_id: window,
                state_id: state,
                items,
                carried_item: carried,
            },
        ));
    }

    fn slot(&mut self, window: i32, state: u32, slot: u16, item: ItemStack) {
        self.receives(ClientboundGamePacket::ContainerSetSlot(
            ClientboundContainerSetSlot {
                container_id: window,
                state_id: state,
                slot,
                item_stack: item,
            },
        ));
    }

    fn cursor(&mut self, item: ItemStack) {
        self.receives(ClientboundGamePacket::SetCursorItem(
            ClientboundSetCursorItem { contents: item },
        ));
    }

    fn closes(&mut self) {
        self.receives(ClientboundGamePacket::ContainerClose(
            ClientboundContainerClose {
                container_id: CHEST,
            },
        ));
    }

    /// The barrier's reply.
    fn stats(&mut self) {
        self.receives(ClientboundGamePacket::AwardStats(ClientboundAwardStats {
            stats: HashMap::new(),
        }));
    }

    /// A chest of three rows in window 1 at state 1: 5 diamonds in slot 0,
    /// 3 emeralds in slot 1, 64 cobblestone in the first hotbar slot.
    fn chest(&mut self) -> Screen {
        self.opens(CHEST, MenuKind::Generic9x3, "Chest");
        let mut items = vec![ItemStack::Empty; 63];
        items[0] = ItemStack::new(ItemKind::Diamond, 5);
        items[1] = ItemStack::new(ItemKind::Emerald, 3);
        items[usize::from(CHEST_HOTBAR)] = ItemStack::new(ItemKind::Cobblestone, 64);
        self.content(CHEST, 1, items, ItemStack::Empty);
        self.screen()
    }

    fn view(&mut self) -> MenuView {
        super::view(self.app.world_mut(), self.bot)
    }

    fn screen(&mut self) -> Screen {
        self.view().screen.expect("a screen is open")
    }

    fn command(&mut self, command: MenuCommand) -> Result<(), MenuError> {
        perform(self.app.world_mut(), self.bot, command)
    }

    fn click(&mut self, screen: &Screen, kind: ClickKind, slot: u16) -> Result<(), MenuError> {
        let click = Click::on(screen, kind, slot).unwrap();
        self.command(MenuCommand::Act(MenuAction::Click(click)))
    }

    fn tick(&mut self) {
        self.app.world_mut().run_schedule(GameTick);
    }

    fn events(&mut self) -> Vec<SessionEvent> {
        self.events.queued()
    }

    /// What the bot sent since the last call.
    fn sent(&self) -> Vec<ServerboundGamePacket> {
        core::mem::take(&mut *self.sent.lock().unwrap())
    }

    fn inventory(&self) -> Inventory {
        self.app.world().get::<Inventory>(self.bot).unwrap().clone()
    }

    fn held(&self) -> Held {
        self.app.world().get::<Held>(self.bot).unwrap().clone()
    }

    /// Moves the menus' clock on by `by`: nothing else moves it.
    fn wait(&self, by: Duration) {
        self.clock.advance(by);
    }
}

/// Whether no key and no button is down.
fn holds_nothing(held: &Held) -> bool {
    held.keys.is_empty() && held.taps.is_empty() && !held.left && held.right.is_none()
}

/// The click packet and the barrier behind it, or a failure that shows
/// what was sent instead.
fn click_and_barrier(sent: &[ServerboundGamePacket]) -> &ServerboundGamePacket {
    let [click, ServerboundGamePacket::ClientCommand(barrier)] = sent else {
        panic!("not one packet and its barrier: {sent:?}");
    };
    assert_eq!(barrier.action, ClientCommand::RequestStats);
    click
}

fn item_id(screen: &Screen, slot: u16) -> Option<String> {
    screen
        .slot(slot)
        .and_then(|slot| slot.item())
        .map(|item| item.id().as_str().to_owned())
}

fn count(screen: &Screen, slot: u16) -> Option<u32> {
    screen
        .slot(slot)
        .and_then(|slot| slot.item())
        .map(|item| item.count().get())
}

// --- The readers and the events (Plan.md P16.8) ---

#[test]
fn a_screen_the_server_opens_is_read_with_its_kind_title_slots_and_state() {
    let mut scene = Scene::new();

    let screen = scene.chest();

    assert_eq!(screen.kind(), ScreenKind::Generic9x3);
    assert_eq!(screen.title().as_str(), "Chest");
    assert_eq!(screen.state().get(), 1);
    assert_eq!(item_id(&screen, 0).as_deref(), Some("minecraft:diamond"));
    assert_eq!(count(&screen, 0), Some(5));
    assert_eq!(
        item_id(&screen, CHEST_HOTBAR).as_deref(),
        Some("minecraft:cobblestone")
    );
    assert_eq!(screen.cursor(), None);
    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuOpened(screen.id()),
            SessionEvent::MenuUpdated(screen.id())
        ]
    );
}

#[test]
fn each_window_keeps_the_state_the_server_last_gave_it() {
    let mut scene = Scene::new();
    // A slot of the bot's inventory before any screen: azalea takes its
    // state for every window from here on, as group A measured.
    scene.slot(0, 7, 20, ItemStack::new(ItemKind::Stick, 1));
    let chest = scene.chest();

    // The bot's own inventory changes while the chest is open: a hotbar
    // slot of window 0, at a later state of window 0's own.
    scene.slot(0, 9, HOTBAR_1, ItemStack::new(ItemKind::Dirt, 1));

    assert_eq!(scene.screen().state().get(), 1, "the chest's own state");
    assert_eq!(
        scene.inventory().state_id,
        7,
        "azalea's one state ID, the bot's inventory's"
    );
    assert_ne!(scene.screen(), chest, "the hotbar shows in the chest too");
    assert_eq!(
        item_id(&scene.screen(), CHEST_HOTBAR).as_deref(),
        Some("minecraft:dirt")
    );
}

#[test]
fn a_click_on_a_chest_carries_the_chests_state_after_the_bots_inventory_changed() {
    let mut scene = Scene::new();
    scene.chest();
    scene.slot(0, 9, HOTBAR_1, ItemStack::new(ItemKind::Dirt, 1));
    let chest = scene.screen();
    scene.sent();
    let azaleas = scene.inventory().state_id;

    scene.click(&chest, ClickKind::Left, 0).unwrap();

    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!(click.container_id, CHEST);
    assert_eq!(click.state_id, 1);
    assert_ne!(azaleas, 1, "azalea would have sent another");
}

#[test]
fn a_new_screen_with_the_title_and_window_of_the_one_before_is_a_new_screen() {
    let mut scene = Scene::new();
    let first = scene.chest();
    scene.events();

    let second = scene.chest();

    assert_ne!(first.id(), second.id());
    assert_eq!(first.id().window(), second.id().window());
    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuClosed(first.id()),
            SessionEvent::MenuOpened(second.id()),
            SessionEvent::MenuUpdated(second.id()),
        ]
    );
    assert_eq!(
        scene.click(&first, ClickKind::Left, 0),
        Err(MenuError::Refused(MenuRefusal::ScreenChanged))
    );
    assert_eq!(scene.sent(), []);
}

#[test]
fn the_cursor_comes_from_its_own_packet_and_from_a_whole_content() {
    let mut scene = Scene::new();
    scene.chest();

    scene.cursor(ItemStack::new(ItemKind::Diamond, 2));
    let after_cursor = scene.screen().cursor().map(|item| item.count().get());
    scene.content(
        CHEST,
        2,
        vec![ItemStack::Empty; 63],
        ItemStack::new(ItemKind::Emerald, 1),
    );
    let after_content = scene
        .screen()
        .cursor()
        .map(|item| item.id().as_str().to_owned());

    assert_eq!(after_cursor, Some(2));
    assert_eq!(after_content.as_deref(), Some("minecraft:emerald"));
    assert_eq!(
        scene.inventory().carried,
        ItemStack::new(ItemKind::Emerald, 1)
    );
}

#[rstest]
#[case::hotbar(0, HOTBAR_1, Some(CHEST_HOTBAR))]
#[case::main(9, 9, Some(CHEST_PLAYER))]
#[case::helmet(39, 5, None)]
#[case::boots(36, 8, None)]
#[case::offhand(40, 45, None)]
fn a_slot_of_the_bots_inventory_shows_in_window_0_and_in_the_open_screen(
    #[case] slot: u32,
    #[case] in_window_0: u16,
    #[case] in_chest: Option<u16>,
) {
    let mut scene = Scene::new();
    scene.chest();
    let gold = ItemStack::new(ItemKind::GoldIngot, 4);

    scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory {
            slot,
            contents: gold.clone(),
        },
    ));

    let inventory = scene.inventory();
    assert_eq!(
        inventory.inventory_menu.slot(usize::from(in_window_0)),
        Some(&gold)
    );
    if let Some(in_chest) = in_chest {
        assert_eq!(
            item_id(&scene.screen(), in_chest).as_deref(),
            Some("minecraft:gold_ingot")
        );
    }
    assert_eq!(
        scene
            .view()
            .inventory
            .slot(in_window_0)
            .and_then(|slot| slot.item())
            .map(|item| item.count().get()),
        Some(4)
    );
}

/// A Paper server tells the bot's armor and offhand in window 0 while a
/// screen of its own is open, and says nothing of them after the close
/// (`tests/minecraft/screens.rs`): what a script reads is what it said last.
#[rstest]
#[case::helmet(5)]
#[case::chestplate(6)]
#[case::leggings(7)]
#[case::boots(8)]
#[case::offhand(45)]
fn what_the_bot_wears_reaches_a_script_when_it_changed_behind_a_screen(#[case] slot: u16) {
    let mut scene = Scene::new();
    let mut worn = window_0(&bots_slots());
    worn[usize::from(slot)] = ItemStack::new(ItemKind::Elytra, 1);
    scene.content(0, 1, worn, ItemStack::Empty);
    let chest = scene.chest();
    scene.events();

    scene.slot(0, 2, slot, ItemStack::new(ItemKind::Torch, 3));
    let open = scene.view();
    let told = scene.events();
    scene.closes();

    let holds = |view: &MenuView| {
        let item = view.inventory.slot(slot)?.item()?.clone();
        Some((item.id().as_str().to_owned(), item.count().get()))
    };
    let torches = Some(("minecraft:torch".to_owned(), 3));
    assert_eq!(holds(&open), torches, "while the chest is open");
    assert_eq!(holds(&scene.view()), torches, "after its close");
    assert_eq!(open.screen, Some(chest), "the chest shows neither");
    assert_eq!(told, [], "and nothing of it is an update");
}

#[test]
fn an_items_name_lore_and_components_are_read_as_the_client_shows_them() {
    let mut scene = Scene::new();
    scene.opens(CHEST, MenuKind::Generic9x1, "Listings");
    let named = ItemStack::new(ItemKind::Emerald, 1)
        .with_component(components::CustomName {
            name: FormattedText::from("Create"),
        })
        .with_component(components::ItemName {
            name: FormattedText::from("Not shown"),
        })
        .with_component(components::Lore {
            lines: vec![
                FormattedText::from("Price: $1,000.00"),
                FormattedText::from("Seller: AfkBot2"),
            ],
        });
    let button = ItemStack::new(ItemKind::Arrow, 1).with_component(components::ItemName {
        name: FormattedText::from("Next page"),
    });
    let potion = ItemStack::new(ItemKind::Potion, 1).with_component(components::PotionContents {
        potion: Some(Potion::TurtleMaster),
        custom_color: None,
        custom_effects: Vec::new(),
        custom_name: None,
    });
    let sword =
        ItemStack::new(ItemKind::DiamondSword, 1).with_component(components::Damage { amount: 61 });
    let mut items = vec![ItemStack::Empty; 45];
    items[0] = named;
    items[1] = button;
    items[2] = potion;
    items[3] = sword;

    scene.content(CHEST, 1, items, ItemStack::Empty);
    let screen = scene.screen();
    let item = |slot: u16| screen.slot(slot).unwrap().item().unwrap().clone();

    assert_eq!(item(0).name().as_str(), "Create");
    let lore: Vec<_> = item(0)
        .lore()
        .lines()
        .iter()
        .map(|line| line.as_str().to_owned())
        .collect();
    assert_eq!(lore, ["Price: $1,000.00", "Seller: AfkBot2"]);
    assert_eq!(item(1).name().as_str(), "Next page");
    assert_eq!(
        item(2)
            .potion()
            .map(|potion| potion.as_str().to_owned())
            .as_deref(),
        Some("minecraft:turtle_master")
    );
    assert_eq!(item(3).durability(), Some(1561 - 61));
    assert!(!item(0).data().is_empty());
    assert_ne!(item(0).data(), item(1).data());
}

#[test]
fn an_items_data_is_the_same_whatever_order_its_components_came_in() {
    let name = components::CustomName {
        name: FormattedText::from("Create"),
    };
    let lore = components::Lore {
        lines: vec![FormattedText::from("Price: 5")],
    };
    let one = ItemStack::new(ItemKind::Emerald, 1)
        .with_component(name.clone())
        .with_component(lore.clone());
    let other = ItemStack::new(ItemKind::Emerald, 1)
        .with_component(lore)
        .with_component(name);
    let different = ItemStack::new(ItemKind::Emerald, 1).with_component(components::CustomName {
        name: FormattedText::from("Create "),
    });
    let data = |stack: &ItemStack| super::canon::data(&stack.as_present().unwrap().component_patch);

    assert_eq!(data(&one), data(&other));
    assert_ne!(data(&one), data(&different));
    assert_eq!(
        data(&ItemStack::new(ItemKind::Emerald, 1)),
        fleet_core::script::menu::ItemData::default()
    );
}

#[test]
fn a_merchants_trades_are_read_with_the_cost_it_asks_now() {
    let mut scene = Scene::new();
    scene.opens(2, MenuKind::Merchant, "Farmer");
    let offer = MerchantOffer {
        base_cost_a: ItemCost {
            item: ItemKind::Emerald,
            count: 10,
            components: DataComponentExactPredicate {
                expected: Vec::new(),
            },
        },
        result: ItemStack::new(ItemKind::Bread, 6),
        cost_b: None,
        out_of_stock: false,
        uses: 0,
        max_uses: 16,
        xp: 2,
        special_price_diff: -1,
        price_multiplier: 0.05,
        demand: 4,
    };

    scene.receives(ClientboundGamePacket::MerchantOffers(
        ClientboundMerchantOffers {
            container_id: 2,
            offers: vec![offer],
            villager_level: 1,
            villager_xp: 0,
            show_progress: true,
            can_restock: true,
        },
    ));
    let screen = scene.screen();

    let [trade] = screen.offers() else {
        panic!("{:?}", screen.offers());
    };
    // 10, raised by floor(10 * 4 * 0.05) = 2, lowered by 1.
    assert_eq!(trade.cost().count().get(), 11);
    assert_eq!(trade.result().id().as_str(), "minecraft:bread");
    assert!(trade.second_cost().is_none());
}

#[test]
fn a_close_ends_the_screen_and_azaleas_copy() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.events();

    scene.closes();

    assert_eq!(scene.view().screen, None);
    assert!(scene.inventory().container_menu.is_none());
    assert_eq!(scene.events(), [SessionEvent::MenuClosed(chest.id())]);
}

// --- The jukebox's screen (Plan.md P17.16) ---

/// Every screen azalea 0.17.0 knows, in its registry's order: its name is
/// fleet-core's kind's, and its slots are as many as fleet-core counts,
/// the bot's 36 right after the screen's own. The jukebox is the one
/// exception: azalea lays it out as 1 slot of its own, where the server
/// sends 27 (measured on vanilla 26.4), so azalea's fix of it fails here.
/// The lectern's 1 and 36 agree with fleet-core's count, and still aren't
/// the server's window, which has the book alone (measured on vanilla
/// 26.4.1, P17.20): `the_screens_azalea_lays_out_otherwise_…` holds the
/// two that show no slot.
#[test]
fn every_screen_azalea_knows_is_fleet_cores_by_name_and_slots_but_the_jukebox() {
    let mut named = vec![ScreenKind::Inventory];

    for kind in (0_u32..).map_while(MenuKind::from_u32) {
        let ours = super::read::screen_kind(kind);
        let menu = Menu::from_kind(kind);
        let own = if kind == MenuKind::Jukebox {
            1
        } else {
            usize::from(ours.own_slots())
        };

        assert_eq!(kind.to_str(), format!("minecraft:{}", ours.as_str()));
        assert_eq!(menu.len(), own + 36, "{kind}'s slots");
        assert_eq!(
            *menu.player_slots_range().start(),
            own,
            "{kind}'s own slots"
        );
        named.push(ours);
    }

    assert_eq!(named, ScreenKind::ALL);
    assert_eq!(ScreenKind::Jukebox.own_slots(), 27);
    let inventory = Menu::Player(azalea::inventory::Player::default());
    assert_eq!(inventory.len(), usize::from(ScreenKind::Inventory.slots()));
    assert_eq!(
        *inventory.player_slots_range().start(),
        usize::from(ScreenKind::Inventory.player_start())
    );
}

/// The jukebox's window.
const JUKEBOX: i32 = 2;

/// The bot's 36 slots as a screen shows them, the hotbar last: `n + 1`
/// stone in the `n`-th.
fn bots_slots() -> Vec<ItemStack> {
    (1..=36)
        .map(|n| ItemStack::new(ItemKind::Stone, n))
        .collect()
}

/// Window 0 with `slots` as the bot's 36.
fn window_0(slots: &[ItemStack]) -> Vec<ItemStack> {
    let mut items = vec![ItemStack::Empty; 9];
    items.extend_from_slice(slots);
    items.push(ItemStack::Empty);
    items
}

/// The bot's 36 slots in azalea's copy of window 0.
fn own_slots(scene: &Scene) -> Vec<ItemStack> {
    scene.inventory().inventory_menu.slots()[9..45].to_vec()
}

/// The server's whole content of the jukebox's screen: 27 discs in the
/// chest above it, then the bot's `slots`.
fn jukebox_content(slots: &[ItemStack]) -> ClientboundGamePacket {
    let mut items: Vec<ItemStack> = (1..=27)
        .map(|n| ItemStack::new(ItemKind::MusicDiscCat, n))
        .collect();
    items.extend_from_slice(slots);
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: JUKEBOX,
        state_id: 1,
        items,
        carried_item: ItemStack::Empty,
    })
}

/// The bot holds `bots_slots()`, then opens a jukebox whose content shows
/// them with slot 5 changed to 5 dirt: what the server says the bot holds.
fn jukebox(scene: &mut Scene) -> Vec<ItemStack> {
    scene.content(0, 1, window_0(&bots_slots()), ItemStack::Empty);
    scene.opens(JUKEBOX, MenuKind::Jukebox, "Chest");
    let mut slots = bots_slots();
    slots[5] = ItemStack::new(ItemKind::Dirt, 5);
    scene.receives(jukebox_content(&slots));
    slots
}

/// The server sends `packets` in one frame: azalea's handlers run on each,
/// then fleet-mc's frame reads them all, as in a session.
fn frame(scene: &mut Scene, packets: Vec<ClientboundGamePacket>) {
    for packet in &packets {
        process_packet(scene.app.world_mut(), scene.bot, packet);
    }
    for packet in packets {
        scene.app.world_mut().write_message(ReceiveGamePacketEvent {
            entity: scene.bot,
            packet: Arc::new(packet),
        });
    }
    scene.app.update();
}

/// The jukebox's screen, new in 26.4: its kind and title, no slot, no
/// click; what was open before ends, and the bot's close closes it.
#[test]
fn a_jukebox_shows_its_kind_and_title_and_no_slot_and_takes_no_click() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.events();
    scene.sent();

    jukebox(&mut scene);
    let screen = scene.screen();

    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuClosed(chest.id()),
            SessionEvent::MenuOpened(screen.id()),
            SessionEvent::MenuUpdated(screen.id())
        ]
    );
    assert_eq!(screen.kind(), ScreenKind::Jukebox);
    assert_eq!(screen.title().as_str(), "Chest");
    assert_eq!(screen.own().count() + screen.player().count(), 0);
    assert_eq!(
        Click::on(&screen, ClickKind::Left, 0),
        Err(MenuRefusal::BadValue)
    );
    assert!(scene.click(&chest, ClickKind::Left, 0).is_err());
    // Trades for its window, which fleet-core reads only into a
    // merchant's screen.
    scene.receives(ClientboundGamePacket::MerchantOffers(
        ClientboundMerchantOffers {
            container_id: JUKEBOX,
            offers: vec![MerchantOffer {
                base_cost_a: ItemCost {
                    item: ItemKind::Emerald,
                    count: 1,
                    components: DataComponentExactPredicate {
                        expected: Vec::new(),
                    },
                },
                result: ItemStack::new(ItemKind::MusicDiscCat, 1),
                cost_b: None,
                out_of_stock: false,
                uses: 0,
                max_uses: 12,
                xp: 1,
                special_price_diff: 0,
                price_multiplier: 0.05,
                demand: 0,
            }],
            villager_level: 1,
            villager_xp: 0,
            show_progress: false,
            can_restock: false,
        },
    ));
    assert_eq!(scene.screen().offers(), []);
    assert_eq!(
        TradeChoice::on(&scene.screen(), 0),
        Err(MenuRefusal::BadValue)
    );
    assert_eq!(scene.sent(), []);

    assert_eq!(scene.command(MenuCommand::Close(screen.id())), Ok(()));
    assert_eq!(scene.view().screen, None);
    assert!(matches!(
        &scene.sent()[..],
        [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == JUKEBOX
    ));
}

/// azalea lays the jukebox's screen out as 1 slot and the bot's 36, where
/// the server sends 27 and the bot's 36: fleet-mc keeps azalea's copy of
/// the bot's slots as the server has them while it's open, whatever comes.
#[test]
fn azaleas_copy_of_the_bots_slots_is_the_servers_while_a_jukebox_is_open() {
    let mut scene = Scene::new();
    let mut slots = jukebox(&mut scene);

    assert_eq!(own_slots(&scene), slots, "after the whole content");
    let inventory = scene.inventory();
    let menu = inventory.container_menu.as_ref().unwrap();
    assert_eq!(menu.slot(0_usize), Some(&ItemStack::Empty));
    assert_eq!(menu.slots()[menu.player_slots_range()], slots[..]);
    assert_eq!(
        inventory.held_item(),
        &slots[27],
        "the hand: the first hotbar slot"
    );

    // A slot of the bot's in the jukebox's numbering, one of the chest's,
    // a hotbar slot of window 0 and a `SetPlayerInventory`.
    scene.slot(JUKEBOX, 2, 27 + 3, ItemStack::new(ItemKind::Emerald, 3));
    slots[3] = ItemStack::new(ItemKind::Emerald, 3);
    scene.slot(JUKEBOX, 3, 4, ItemStack::new(ItemKind::MusicDiscCat, 64));
    scene.slot(0, 2, HOTBAR_1 + 1, ItemStack::new(ItemKind::Diamond, 2));
    slots[28] = ItemStack::new(ItemKind::Diamond, 2);
    scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory {
            slot: 10,
            contents: ItemStack::new(ItemKind::GoldIngot, 10),
        },
    ));
    slots[1] = ItemStack::new(ItemKind::GoldIngot, 10);

    assert_eq!(own_slots(&scene), slots);
    let inventory = scene.inventory();
    let menu = inventory.container_menu.as_ref().unwrap();
    assert_eq!(menu.slots()[menu.player_slots_range()], slots[..]);
}

/// However the jukebox's screen ends, azalea's copy of the bot's slots is
/// what the server last said: azalea's own close copies its copy of the
/// screen back into window 0.
#[rstest]
#[case::the_servers_close(|scene: &mut Scene| scene.receives(ClientboundGamePacket::ContainerClose(
    ClientboundContainerClose { container_id: JUKEBOX },
)))]
#[case::the_bots_close(|scene: &mut Scene| {
    let open = scene.screen().id();
    scene.command(MenuCommand::Close(open)).unwrap();
})]
#[case::a_sign_editor(|scene: &mut Scene| sign_editor(scene, true))]
#[case::another_screen(|scene: &mut Scene| scene.opens(3, MenuKind::Generic9x3, "Chest"))]
#[case::a_death(|scene: &mut Scene| {
    scene.app.world_mut().write_message(azalea::packet::game::DeathEvent {
        entity: scene.bot,
        packet: None,
    });
    scene.app.update();
})]
#[case::a_world_change(|scene: &mut Scene| scene.reads_only(crate::testing::respawn()))]
fn azaleas_copy_of_the_bots_slots_is_the_servers_after_a_jukebox_ends(
    #[case] ends: fn(&mut Scene),
) {
    let mut scene = Scene::new();
    let mut slots = jukebox(&mut scene);
    scene.slot(JUKEBOX, 2, 27 + 30, ItemStack::new(ItemKind::Emerald, 3));
    slots[30] = ItemStack::new(ItemKind::Emerald, 3);

    ends(&mut scene);
    scene.app.update();

    assert_ne!(
        scene.view().screen.map(|screen| screen.kind()),
        Some(ScreenKind::Jukebox)
    );
    assert_eq!(own_slots(&scene), slots);
}

/// The bot's own close ends the keeping at once: what it does next in its
/// own inventory isn't undone at the end of the next frame.
#[test]
fn after_the_bots_own_close_of_a_jukebox_its_slots_are_no_longer_kept() {
    let mut scene = Scene::new();
    let slots = jukebox(&mut scene);
    let open = scene.screen().id();
    scene.command(MenuCommand::Close(open)).unwrap();
    scene.command(MenuCommand::OpenInventory).unwrap();
    let inventory = scene.screen();

    scene.click(&inventory, ClickKind::Left, 9).unwrap();
    scene.app.update();

    assert_eq!(
        scene.inventory().inventory_menu.slot(9_usize),
        Some(&ItemStack::Empty)
    );
    assert_eq!(scene.inventory().carried, slots[0], "on the cursor");
}

/// In one frame: the jukebox's slot, its close, then a slot of window 0.
/// The slot after the close is the server's last word; every other is the
/// jukebox's.
#[test]
fn a_slot_the_server_sends_after_a_jukebox_closes_in_the_same_frame_is_kept() {
    let mut scene = Scene::new();
    let mut slots = jukebox(&mut scene);

    frame(
        &mut scene,
        vec![
            ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                container_id: JUKEBOX,
                state_id: 2,
                slot: 27,
                item_stack: ItemStack::new(ItemKind::Emerald, 1),
            }),
            ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                container_id: JUKEBOX,
                state_id: 3,
                slot: 28,
                item_stack: ItemStack::new(ItemKind::Emerald, 2),
            }),
            ClientboundGamePacket::ContainerClose(ClientboundContainerClose {
                container_id: JUKEBOX,
            }),
            ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                container_id: 0,
                state_id: 4,
                slot: 9,
                item_stack: ItemStack::new(ItemKind::GoldIngot, 9),
            }),
        ],
    );
    slots[0] = ItemStack::new(ItemKind::GoldIngot, 9);
    slots[1] = ItemStack::new(ItemKind::Emerald, 2);

    assert_eq!(scene.view().screen, None);
    assert_eq!(own_slots(&scene), slots);
}

/// When azalea's inventory was last written: Bevy's tick of its last
/// change.
fn inventory_written(scene: &Scene) -> Tick {
    scene
        .app
        .world()
        .entity(scene.bot)
        .get_ref::<Inventory>()
        .unwrap()
        .last_changed()
}

/// A server chooses how large the bot's stacks are, so a frame in which no
/// packet came copies none of them while a jukebox is open: azalea's
/// inventory isn't written at all, and its copy stays the server's.
#[test]
fn a_frame_without_a_packet_copies_nothing_while_a_jukebox_is_open() {
    let mut scene = Scene::new();
    let slots = jukebox(&mut scene);
    scene.app.update();
    let written = inventory_written(&scene);

    scene.app.update();
    scene.app.update();

    assert_eq!(
        inventory_written(&scene),
        written,
        "azalea's inventory was written in a frame without a packet"
    );
    assert_eq!(own_slots(&scene), slots);
    let inventory = scene.inventory();
    let menu = inventory.container_menu.as_ref().unwrap();
    assert_eq!(menu.slots()[menu.player_slots_range()], slots[..]);
}

// --- The lectern's screen (Plan.md P17.20) ---

/// fleet-mc's one list of the screens azalea lays out otherwise than the
/// server, which it matches on azalea's `Menu`, is fleet-core's: the
/// screens that show no slot.
#[test]
fn the_screens_azalea_lays_out_otherwise_are_the_ones_that_show_no_slot() {
    for kind in (0_u32..).map_while(MenuKind::from_u32) {
        assert_eq!(
            super::laid_out_otherwise(&Menu::from_kind(kind)),
            !super::read::screen_kind(kind).shows_slots(),
            "{kind}"
        );
    }
}

/// The lectern's window.
const LECTERN: i32 = 4;

/// The server's whole content of a lectern's screen, as a vanilla 26.4.1
/// server sends it: its book alone.
fn lectern_content() -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: LECTERN,
        state_id: 1,
        items: vec![ItemStack::new(ItemKind::WrittenBook, 1)],
        carried_item: ItemStack::Empty,
    })
}

/// The bot holds `bots_slots()`, then opens a lectern: what the server
/// says the bot holds.
fn lectern(scene: &mut Scene) -> Vec<ItemStack> {
    scene.content(0, 1, window_0(&bots_slots()), ItemStack::Empty);
    scene.opens(LECTERN, MenuKind::Lectern, "Lectern");
    scene.receives(lectern_content());
    bots_slots()
}

/// A lectern's screen: its kind and title, no slot, no click; the bot's
/// close closes it.
#[test]
fn a_lectern_shows_its_kind_and_title_and_no_slot_and_takes_no_click() {
    let mut scene = Scene::new();
    lectern(&mut scene);
    let screen = scene.screen();
    scene.sent();

    assert_eq!(screen.kind(), ScreenKind::Lectern);
    assert_eq!(screen.title().as_str(), "Lectern");
    assert_eq!(screen.own().count() + screen.player().count(), 0);
    assert_eq!(
        Click::on(&screen, ClickKind::Left, 0),
        Err(MenuRefusal::BadValue)
    );
    assert_eq!(scene.command(MenuCommand::Close(screen.id())), Ok(()));
    assert_eq!(scene.view().screen, None);
    assert!(matches!(
        &scene.sent()[..],
        [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == LECTERN
    ));
}

/// azalea lays a lectern's screen out as its book and the bot's 36, where
/// the server's window has the book alone: fleet-mc keeps azalea's copy of
/// the bot's slots, the hand among them, as the server has them while it's
/// open, whatever comes.
#[test]
fn azaleas_copy_of_the_bots_slots_is_the_servers_while_a_lectern_is_open() {
    let mut scene = Scene::new();
    let mut slots = lectern(&mut scene);

    assert_eq!(own_slots(&scene), slots, "after the whole content");
    let inventory = scene.inventory();
    let menu = inventory.container_menu.as_ref().unwrap();
    assert_eq!(menu.slot(0_usize), Some(&ItemStack::Empty));
    assert_eq!(menu.slots()[menu.player_slots_range()], slots[..]);
    assert_eq!(
        inventory.held_item(),
        &slots[27],
        "the hand: the first hotbar slot"
    );

    // A hotbar slot of window 0 and a `SetPlayerInventory`.
    scene.slot(0, 2, HOTBAR_1 + 1, ItemStack::new(ItemKind::Diamond, 2));
    slots[28] = ItemStack::new(ItemKind::Diamond, 2);
    scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory {
            slot: 10,
            contents: ItemStack::new(ItemKind::GoldIngot, 10),
        },
    ));
    slots[1] = ItemStack::new(ItemKind::GoldIngot, 10);

    assert_eq!(own_slots(&scene), slots);
    let inventory = scene.inventory();
    let menu = inventory.container_menu.as_ref().unwrap();
    assert_eq!(menu.slots()[menu.player_slots_range()], slots[..]);
}

/// However the lectern's screen ends, azalea's copy of the bot's slots is
/// what the server last said: azalea's own close copies its copy of the
/// screen back into window 0.
#[rstest]
#[case::the_servers_close(|scene: &mut Scene| scene.receives(ClientboundGamePacket::ContainerClose(
    ClientboundContainerClose { container_id: LECTERN },
)))]
#[case::the_bots_close(|scene: &mut Scene| {
    let open = scene.screen().id();
    scene.command(MenuCommand::Close(open)).unwrap();
})]
#[case::a_sign_editor(|scene: &mut Scene| sign_editor(scene, true))]
#[case::another_screen(|scene: &mut Scene| scene.opens(5, MenuKind::Generic9x3, "Chest"))]
#[case::a_death(|scene: &mut Scene| {
    scene.app.world_mut().write_message(azalea::packet::game::DeathEvent {
        entity: scene.bot,
        packet: None,
    });
    scene.app.update();
})]
#[case::a_world_change(|scene: &mut Scene| scene.reads_only(crate::testing::respawn()))]
fn azaleas_copy_of_the_bots_slots_is_the_servers_after_a_lectern_ends(
    #[case] ends: fn(&mut Scene),
) {
    let mut scene = Scene::new();
    let mut slots = lectern(&mut scene);
    scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory {
            slot: 30,
            contents: ItemStack::new(ItemKind::Emerald, 3),
        },
    ));
    // Slot 30 of the inventory is the 22nd of the bot's 36 in a screen.
    slots[21] = ItemStack::new(ItemKind::Emerald, 3);

    ends(&mut scene);
    scene.app.update();

    assert_ne!(
        scene.view().screen.map(|screen| screen.kind()),
        Some(ScreenKind::Lectern)
    );
    assert_eq!(own_slots(&scene), slots);
}

/// A frame in which no packet came copies none of the bot's slots while a
/// lectern is open, as while a jukebox is.
#[test]
fn a_frame_without_a_packet_copies_nothing_while_a_lectern_is_open() {
    let mut scene = Scene::new();
    let slots = lectern(&mut scene);
    scene.app.update();
    let written = inventory_written(&scene);

    scene.app.update();
    scene.app.update();

    assert_eq!(
        inventory_written(&scene),
        written,
        "azalea's inventory was written in a frame without a packet"
    );
    assert_eq!(own_slots(&scene), slots);
}

// --- Clicks (Plan.md P16.9) ---

#[test]
fn a_click_goes_out_with_azaleas_prediction_and_its_barrier_right_behind() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.sent();

    scene.click(&chest, ClickKind::Left, 0).unwrap();

    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!(click.slot_num, 0);
    assert_eq!(click.changed_slots.keys().copied().collect::<Vec<_>>(), [0]);
    assert!(click.carried_item.0.is_some(), "the diamonds on the cursor");
    // azalea's copy shows the prediction, as a vanilla client's screen does.
    assert_eq!(
        scene.screen().cursor().map(|item| item.count().get()),
        Some(5)
    );
    assert_eq!(item_id(&scene.screen(), 0), None);
}

#[rstest]
#[case::a_slot(|scene: &mut Scene| scene.slot(CHEST, 2, 0, ItemStack::new(ItemKind::Dirt, 1)), MenuRefusal::ContentChanged)]
#[case::the_cursor(|scene: &mut Scene| scene.cursor(ItemStack::new(ItemKind::Dirt, 1)), MenuRefusal::ContentChanged)]
#[case::a_whole_content(|scene: &mut Scene| scene.content(CHEST, 2, vec![ItemStack::Empty; 63], ItemStack::Empty), MenuRefusal::ContentChanged)]
#[case::a_new_screen(|scene: &mut Scene| { scene.chest(); }, MenuRefusal::ScreenChanged)]
#[case::a_close(Scene::closes, MenuRefusal::NoMenu)]
#[case::the_bots_slot_without_a_state(
    |scene: &mut Scene| scene.receives(ClientboundGamePacket::SetPlayerInventory(
        ClientboundSetPlayerInventory { slot: 9, contents: ItemStack::new(ItemKind::Dirt, 1) },
    )),
    MenuRefusal::SlotChanged
)]
fn a_click_onto_a_screen_that_changed_since_its_hook_saw_it_is_never_sent(
    #[case] change: fn(&mut Scene),
    #[case] refusal: MenuRefusal,
) {
    let mut scene = Scene::new();
    let seen = scene.chest();
    change(&mut scene);
    scene.sent();

    let clicked = scene.click(&seen, ClickKind::Left, CHEST_PLAYER);

    assert_eq!(clicked, Err(MenuError::Refused(refusal)));
    assert_eq!(scene.sent(), []);
}

// --- What azalea couldn't read (ADR-0062) ---

/// An auction's next page in the chest's window, at state 2: `item` in slot
/// 0, whose lore has [`mark`]'s place for a text.
fn next_page(item: ItemKind) -> ClientboundGamePacket {
    let mut items = vec![ItemStack::Empty; 63];
    items[0] = ItemStack::new(item, 1).with_component(components::Lore {
        lines: vec![mark()],
    });
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: CHEST,
        state_id: 2,
        items,
        carried_item: ItemStack::Empty,
    })
}

/// A screen's opening in `window`, whose title is [`mark`]'s place.
fn titled(window: i32) -> ClientboundGamePacket {
    ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
        container_id: window,
        menu_type: MenuKind::Generic9x3,
        title: mark(),
    })
}

/// A slot of the chest, whose item's lore has [`mark`]'s place for a text.
fn a_slot() -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: CHEST,
        state_id: 2,
        slot: 0,
        item_stack: ItemStack::new(ItemKind::Dirt, 1).with_component(components::Lore {
            lines: vec![mark()],
        }),
    })
}

/// A line of a server's sidebar, whose team's prefix is [`mark`]'s place.
fn sidebar_line() -> ClientboundGamePacket {
    ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
        name: "line1".to_owned(),
        method: c_set_player_team::Method::Change(c_set_player_team::Parameters {
            display_name: "line1".into(),
            player_prefix: mark(),
            player_suffix: "".into(),
            nametag_visibility: c_set_player_team::NameTagVisibility::Always,
            collision_rule: c_set_player_team::CollisionRule::Always,
            color: None,
            options: 0,
        }),
    })
}

/// `packet` with a text azalea can't read.
fn unread(packet: &ClientboundGamePacket) -> Vec<u8> {
    sent_with(packet, &Written::Sprite.nbt())
}

/// `packet` with the text it can.
fn read(packet: &ClientboundGamePacket) -> Vec<u8> {
    sent_with(packet, &Written::Plain.nbt())
}

/// The barrier's reply.
fn reply() -> Vec<u8> {
    sent(&ClientboundGamePacket::AwardStats(ClientboundAwardStats {
        stats: HashMap::new(),
    }))
}

const UNSURE: Result<(), MenuError> = Err(MenuError::Refused(MenuRefusal::ScreenUnsure));

/// **The worst of the texts azalea can't read** (`events::pins`; Plan.md
/// P18.3): a page of a menu it dropped whole. The bot is still shown the
/// page before, and what a script clicks there isn't what the server has
/// there now, so nothing goes out. The same page with a text azalea reads is
/// refused as ever, by what changed.
#[rstest]
#[case::read(Written::Plain, Err(MenuError::Refused(MenuRefusal::ContentChanged)))]
#[case::an_icon(Written::Sprite, UNSURE)]
#[case::a_players_head(Written::Head, UNSURE)]
fn a_click_on_the_page_before_one_azalea_couldnt_read_is_refused(
    #[case] text: Written,
    #[case] click: Result<(), MenuError>,
) {
    let mut scene = Scene::new();
    let seen = scene.chest();
    scene.sent();

    scene.frame([sent_with(&next_page(ItemKind::Dirt), &text.nbt())]);
    let clicked = scene.click(&seen, ClickKind::Left, 0);

    assert_eq!(clicked, click);
    assert_eq!(scene.sent(), []);
}

/// The pin the guard above stands on: azalea still drops such a page, and
/// the bot is still shown the one before.
///
/// Red at an azalea commit that reads such a text: the pin's bump to it then
/// takes the text out here and above, and keeps the guard.
#[rstest]
fn azalea_still_shows_the_page_before_when_it_cant_read_the_next(
    #[values(Written::Sprite, Written::Head)] text: Written,
) {
    let mut scene = Scene::new();
    scene.chest();

    scene.frame([sent_with(&next_page(ItemKind::Dirt), &text.nbt())]);

    assert_eq!(
        item_id(&scene.screen(), 0).as_deref(),
        Some("minecraft:diamond")
    );
}

/// A page whose text has a dark shadow is read since the pinned commit
/// (ADR-0064): the bot is shown it, and a click on it goes out.
#[test]
fn a_page_with_a_dark_shadow_is_shown_and_a_click_on_it_goes_out() {
    let mut scene = Scene::new();
    scene.chest();
    scene.sent();

    scene.frame([sent_with(
        &next_page(ItemKind::Dirt),
        &Written::DarkShadow.nbt(),
    )]);
    let shown = scene.screen();
    let clicked = scene.click(&shown, ClickKind::Left, 0);

    assert_eq!(item_id(&shown, 0).as_deref(), Some("minecraft:dirt"));
    assert_eq!(clicked, Ok(()));
    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("not a click: {sent:?}");
    };
    assert_eq!((click.container_id, click.state_id), (CHEST, 2));
}

/// The user's case, measured on a server with a sidebar: 896 teams azalea
/// couldn't read in 180 seconds, with a screen open. Those were dark shadows,
/// which it reads now (ADR-0064); an icon in a line is lost the same way.
/// Not one of them is about the screen, so a click goes out all the while.
#[test]
fn a_sidebar_azalea_cant_read_never_keeps_a_click_from_going_out() {
    const TEAMS: u32 = 896;
    let mut scene = Scene::new();
    let screen = scene.chest();
    scene.sent();
    let mut heard = 0;

    for _ in 0..TEAMS {
        scene.frame([unread(&sidebar_line())]);
        scene.wait(Duration::from_secs(180) / TEAMS);
        scene.tick();
        let unread = scene.app.world().resource::<Unread>();
        heard += unread.counts().map(|(_, count)| count).sum::<u32>();
    }
    let clicked = scene.click(&screen, ClickKind::Left, 0);

    assert_eq!(heard, TEAMS, "azalea can read them now");
    assert_eq!(clicked, Ok(()));
    click_and_barrier(&scene.sent());
}

/// A packet azalea can't even name could have been the screen's.
#[test]
fn a_packet_azalea_cant_name_makes_the_screen_unsure() {
    let mut scene = Scene::new();
    let screen = scene.chest();

    scene.frame([vec![0xff, 0x7f]]);

    assert_eq!(scene.click(&screen, ClickKind::Left, 0), UNSURE);
}

/// No screen is open before the game, or while the server configures the bot
/// anew: a packet of those phases that azalea has no name for (a proxy's own,
/// say) is none of a screen's, and the game that follows starts sure.
#[test]
fn a_packet_without_a_name_before_the_game_makes_nothing_unsure() {
    let mut scene = Scene::new();
    let bot = scene.bot;
    let phase = |scene: &mut Scene, phase| {
        let mut bot = scene.app.world_mut().entity_mut(bot);
        bot.get_mut::<RawConnection>().unwrap().state = phase;
        if phase == ConnectionProtocol::Game {
            bot.insert(InGameState);
        } else {
            bot.remove::<InGameState>();
        }
    };

    phase(&mut scene, ConnectionProtocol::Configuration);
    scene.frame([vec![0xff, 0x7f]]);
    let heard = scene.app.world().resource::<Unread>().counts().count();
    phase(&mut scene, ConnectionProtocol::Game);
    let own = own_inventory(&mut scene);

    assert_eq!(heard, 1);
    assert_eq!(scene.click(&own, ClickKind::Left, 45), Ok(()));
}

/// Sure again after the whole content came, whichever frame it came in, and
/// only if nothing was lost after it.
#[rstest]
#[case::in_the_same_frame(vec![vec![unread(&next_page(ItemKind::Dirt)), read(&next_page(ItemKind::Dirt))]], Ok(()))]
#[case::a_frame_later(vec![vec![unread(&next_page(ItemKind::Dirt))], vec![read(&next_page(ItemKind::Dirt))]], Ok(()))]
#[case::lost_after_it(vec![vec![read(&next_page(ItemKind::Dirt)), unread(&next_page(ItemKind::Dirt))]], UNSURE)]
#[case::only_a_slot(vec![vec![unread(&next_page(ItemKind::Dirt)), read(&a_slot())]], UNSURE)]
fn a_whole_content_makes_the_screen_sure_again(
    #[case] frames: Vec<Vec<Vec<u8>>>,
    #[case] click: Result<(), MenuError>,
) {
    let mut scene = Scene::new();
    scene.chest();

    for frame in frames {
        scene.frame(frame);
    }
    let shown = scene.screen();

    assert_eq!(scene.click(&shown, ClickKind::Left, 0), click);
}

/// The opening itself lost: the server has another screen open than the
/// bot, or one the bot has none of. Its content doesn't help, since the bot
/// doesn't know the screen; the next opening does.
#[rstest]
#[case::while_a_screen_was_open(true)]
#[case::while_none_was(false)]
fn after_a_lost_opening_only_the_next_opening_makes_it_sure_again(#[case] open: bool) {
    let mut scene = Scene::new();
    if open {
        scene.chest();
    }
    scene.events();

    // In the window the chest had: a server may number them so.
    scene.frame([unread(&titled(CHEST)), read(&next_page(ItemKind::Dirt))]);

    let events = scene.events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SessionEvent::MenuOpened(_))),
        "no script hears of it: {events:?}"
    );
    if !open {
        assert_eq!(scene.view().screen, None, "the bot has none open");
        scene.command(MenuCommand::OpenInventory).unwrap();
    }
    let shown = scene.screen();
    let click = Click::on(&shown, ClickKind::Left, 0).unwrap();
    let click = MenuCommand::Act(MenuAction::Click(click));
    assert_eq!(scene.command(click), UNSURE);

    scene.frame([read(&titled(CHEST)), read(&next_page(ItemKind::Dirt))]);
    let shown = scene.screen();
    assert_eq!(scene.click(&shown, ClickKind::Left, 0), Ok(()));
}

/// A script can always leave: the close goes out, with its barrier.
#[test]
fn an_unsure_screen_can_be_closed() {
    let mut scene = Scene::new();
    let screen = scene.chest();
    scene.frame([unread(&next_page(ItemKind::Dirt))]);
    scene.sent();

    assert_eq!(scene.command(MenuCommand::Close(screen.id())), Ok(()));

    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClose(close) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!(close.container_id, CHEST);
}

/// Before the answer, what was lost may have been the server's correction;
/// after it, it's no part of the click.
#[rstest]
#[case::before_the_answer(vec![unread(&a_slot()), reply()], ClickFate::Unclear)]
#[case::after_the_answer(vec![reply(), unread(&a_slot())], ClickFate::Ok)]
#[case::a_team_before_the_answer(vec![unread(&sidebar_line()), reply()], ClickFate::Ok)]
fn a_clicks_fate_says_when_its_answer_may_be_what_was_lost(
    #[case] frame: Vec<Vec<u8>>,
    #[case] fate: ClickFate,
) {
    let mut scene = Scene::new();
    let screen = scene.chest();
    scene.click(&screen, ClickKind::Left, 0).unwrap();
    scene.events();

    scene.frame(frame);

    let fates: Vec<ClickFate> = fates(&mut scene)
        .into_iter()
        .map(|result| result.fate)
        .collect();
    assert_eq!(fates, [fate]);
}

/// A batch spread over ticks ends as at any other end of what its hook saw:
/// its barrier goes out, and nothing more of it.
#[test]
fn a_batch_ends_with_its_barrier_when_something_of_the_screen_is_lost() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    scene.sent();
    scene.events();

    scene.frame([unread(&a_slot())]);
    let at_the_end = scene.sent();
    for _ in 0..4 {
        scene.wait(TICK);
        scene.tick();
    }
    let after = scene.sent();
    scene.stats();

    assert_eq!(moves(&at_the_end), (vec![], true), "the barrier alone");
    assert_eq!(after, []);
    assert_eq!(
        fates(&mut scene),
        [ClickResult {
            screen: screen.id(),
            slot: Some(54),
            fate: ClickFate::Unclear
        }]
    );
}

/// Trades aren't part of a screen's content, so one that came again says
/// nothing of the trades that were lost: the ones before are gone.
#[test]
fn a_merchants_lost_trades_leave_none_to_take() {
    let offers = |result: ItemStack| {
        ClientboundGamePacket::MerchantOffers(ClientboundMerchantOffers {
            container_id: CHEST,
            offers: vec![MerchantOffer {
                base_cost_a: ItemCost {
                    item: ItemKind::Emerald,
                    count: 1,
                    components: DataComponentExactPredicate {
                        expected: Vec::new(),
                    },
                },
                result,
                cost_b: None,
                out_of_stock: false,
                uses: 0,
                max_uses: 12,
                xp: 1,
                special_price_diff: 0,
                price_multiplier: 0.05,
                demand: 0,
            }],
            villager_level: 1,
            villager_xp: 0,
            show_progress: true,
            can_restock: true,
        })
    };
    let content = || {
        ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: CHEST,
            state_id: 1,
            items: vec![ItemStack::Empty; 39],
            carried_item: ItemStack::Empty,
        })
    };
    let mut scene = Scene::new();
    scene.opens(CHEST, MenuKind::Merchant, "Trader");
    scene.receives(content());
    scene.receives(offers(ItemStack::new(ItemKind::Bread, 6)));
    let seen = scene.screen();
    assert_eq!(seen.offers().len(), 1);
    let trade =
        |seen: &Screen| MenuCommand::Act(MenuAction::Trade(TradeChoice::on(seen, 0).unwrap()));
    let named =
        ItemStack::new(ItemKind::Bread, 1).with_component(components::CustomName { name: mark() });

    scene.frame([unread(&offers(named))]);
    let unsure = scene.command(trade(&seen));
    scene.frame([sent(&content())]);
    let sure_again = scene.command(trade(&seen));

    assert_eq!(unsure, UNSURE);
    assert_eq!(scene.screen().offers().len(), 0);
    assert!(
        matches!(
            sure_again,
            Err(MenuError::Refused(refusal)) if refusal != MenuRefusal::ScreenUnsure
        ),
        "{sure_again:?}"
    );
}

/// A chest of six rows in window 1 at state 1, with 3 dirt in slot 80: one
/// of the bot's slots there, past a chest of three rows' last, 62.
fn double_chest(scene: &mut Scene) -> Screen {
    scene.opens(CHEST, MenuKind::Generic9x6, "Large Chest");
    let mut items = vec![ItemStack::Empty; 90];
    items[80] = ItemStack::new(ItemKind::Dirt, 3);
    scene.content(CHEST, 1, items, ItemStack::Empty);
    scene.screen()
}

/// The bot's own inventory, opened, with 3 dirt in its offhand, 45: past a
/// hopper's last slot, 40.
fn own_inventory(scene: &mut Scene) -> Screen {
    let mut items = vec![ItemStack::Empty; 46];
    items[45] = ItemStack::new(ItemKind::Dirt, 3);
    scene.content(0, 1, items, ItemStack::Empty);
    scene.command(MenuCommand::OpenInventory).unwrap();
    scene.screen()
}

/// The server opens a chest of three rows in window 2.
fn opens_a_smaller_chest(scene: &mut Scene) {
    scene.opens(2, MenuKind::Generic9x3, "Chest");
}

/// The server opens a hopper in window 1.
fn opens_a_hopper(scene: &mut Scene) {
    scene.opens(CHEST, MenuKind::Hopper, "Hopper");
}

/// A click its hook made on a screen the server replaced before the host
/// job ran, on a slot the new screen lacks: the gate refuses it as the
/// screen changed, nothing goes out, and nothing predicts it. azalea
/// 0.17.0's prediction of a shift-click reads the clicked slot back with an
/// `unwrap` (`Inventory::simulate_click`), so a shift-click predicted on a
/// slot past the open menu's end panicked before the gate could refuse it
/// (Plan.md P17.20). Its other kinds return on a missing slot; their cases
/// hold that none of them is predicted either.
#[rstest]
#[case::a_shift_click_onto_a_smaller_chest(
    double_chest,
    ClickKind::Shift,
    80,
    opens_a_smaller_chest
)]
#[case::a_shift_click_in_the_inventory_under_a_hopper(
    own_inventory,
    ClickKind::Shift,
    45,
    opens_a_hopper
)]
#[case::a_left_click(double_chest, ClickKind::Left, 80, opens_a_smaller_chest)]
#[case::a_right_click(double_chest, ClickKind::Right, 80, opens_a_smaller_chest)]
#[case::a_number_key(double_chest, ClickKind::NumberKey(HotbarSlot::try_from(0).unwrap()), 80, opens_a_smaller_chest)]
#[case::a_drop(double_chest, ClickKind::Drop, 80, opens_a_smaller_chest)]
#[case::a_drop_of_the_stack(double_chest, ClickKind::DropStack, 80, opens_a_smaller_chest)]
fn a_click_on_a_slot_the_new_screen_lacks_is_refused_as_its_screen_changed(
    #[case] seen: fn(&mut Scene) -> Screen,
    #[case] kind: ClickKind,
    #[case] slot: u16,
    #[case] opens: fn(&mut Scene),
) {
    let mut scene = Scene::new();
    let seen = seen(&mut scene);
    let click = MenuAction::Click(Click::on(&seen, kind, slot).unwrap());
    opens(&mut scene);
    let before = scene.inventory();
    scene.sent();

    let clicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        scene.command(MenuCommand::Act(click))
    }));

    let Ok(clicked) = clicked else {
        panic!("the click panicked before the gate refused it");
    };
    assert_eq!(clicked, Err(MenuError::Refused(MenuRefusal::ScreenChanged)));
    assert_eq!(scene.sent(), []);
    let after = scene.inventory();
    assert_eq!(after.menu().slots(), before.menu().slots(), "predicted");
    assert_eq!(after.carried, before.carried, "predicted");
}

/// No prediction runs for a slot azalea's copy of the open screen lacks,
/// whatever the click's kind: azalea's copy is a chest of three rows, and
/// the click is on slot 80, as of a chest of six.
#[rstest]
#[case::left(ClickKind::Left)]
#[case::right(ClickKind::Right)]
#[case::shift(ClickKind::Shift)]
#[case::a_number_key(ClickKind::NumberKey(HotbarSlot::try_from(0).unwrap()))]
#[case::drop(ClickKind::Drop)]
#[case::drop_stack(ClickKind::DropStack)]
fn no_click_is_predicted_on_a_slot_the_open_screen_lacks(#[case] kind: ClickKind) {
    let inventory = Inventory {
        id: CHEST,
        container_menu: Some(Box::new(Menu::from_kind(MenuKind::Generic9x3))),
        ..Inventory::default()
    };

    let predicted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        super::send::predict(
            &inventory,
            ScreenKind::Generic9x6,
            kind,
            80,
            &PlayerAbilities::default(),
        )
        .is_some()
    }));

    assert_eq!(predicted.ok(), Some(false), "predicted, or panicked");
}

/// What came between a click and its barrier's reply, and the fate that
/// makes it.
#[rstest]
#[case::nothing(|_: &mut Scene| {}, ClickFate::Ok)]
#[case::a_predicted_slot(|scene: &mut Scene| scene.slot(CHEST, 2, 0, ItemStack::new(ItemKind::Diamond, 5)), ClickFate::Rejected)]
#[case::the_cursor(|scene: &mut Scene| scene.cursor(ItemStack::Empty), ClickFate::Rejected)]
#[case::a_resync(|scene: &mut Scene| scene.content(CHEST, 2, vec![ItemStack::Empty; 63], ItemStack::Empty), ClickFate::Rejected)]
#[case::another_slot(|scene: &mut Scene| scene.slot(CHEST, 2, 5, ItemStack::new(ItemKind::Dirt, 1)), ClickFate::Ok)]
#[case::a_close(Scene::closes, ClickFate::Replaced)]
#[case::a_new_screen(|scene: &mut Scene| scene.opens(2, MenuKind::Generic9x1, "Confirm"), ClickFate::Replaced)]
fn a_clicks_fate_is_what_came_before_its_barriers_reply(
    #[case] between: fn(&mut Scene),
    #[case] fate: ClickFate,
) {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.click(&chest, ClickKind::Left, 0).unwrap();
    between(&mut scene);
    scene.events();

    scene.stats();

    let clicked: Vec<_> = scene
        .events()
        .into_iter()
        .filter(|event| matches!(event, SessionEvent::Clicked(_)))
        .collect();
    assert_eq!(
        clicked,
        [SessionEvent::Clicked(ClickResult {
            screen: chest.id(),
            slot: Some(0),
            fate
        })]
    );
}

#[test]
fn a_click_without_a_reply_in_five_seconds_is_unanswered_and_its_screen_takes_no_more() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.click(&chest, ClickKind::Left, 0).unwrap();
    scene.events();

    scene.wait(Duration::from_millis(4_900));
    scene.tick();
    let early = scene.events();
    scene.wait(Duration::from_millis(100));
    scene.tick();
    let unanswered = scene.events();
    let next = scene.screen();
    let again = scene.click(&next, ClickKind::Left, 1);
    scene.stats();
    let late = scene.events();

    assert_eq!(early, []);
    assert_eq!(
        unanswered,
        [SessionEvent::Clicked(ClickResult {
            screen: chest.id(),
            slot: Some(0),
            fate: ClickFate::Unanswered
        })]
    );
    assert_eq!(again, Err(MenuError::Refused(MenuRefusal::Unanswered)));
    assert_eq!(late, [], "a late reply answers nothing");
}

/// A click of the chest's that isn't confirmed.
fn unanswered(scene: &mut Scene, chest: &Screen, kind: ClickKind, slot: u16) {
    scene.click(chest, kind, slot).unwrap();
    scene.wait(Duration::from_secs(5));
    scene.tick();
    assert!(scene.events().contains(&SessionEvent::Clicked(ClickResult {
        screen: chest.id(),
        slot: Some(slot),
        fate: ClickFate::Unanswered
    })));
}

/// What the bot shows of the slots that an unconfirmed click touched is a
/// guess: what the click would do. A screen the server opens anew shows the
/// server's own word, whether it did the click or not, and until its content
/// comes it shows nothing. So a script sells from that alone
/// (docs/scripting.md, "A click that isn't confirmed").
#[rstest]
#[case::it_took_the_stack(None)]
#[case::it_didnt_take_it(Some(64))]
fn a_screen_opened_anew_shows_the_servers_word_after_an_unconfirmed_click(
    #[case] there: Option<i32>,
) {
    let mut scene = Scene::new();
    let chest = scene.chest();
    unanswered(&mut scene, &chest, ClickKind::Shift, CHEST_HOTBAR);
    let guess = count(&scene.screen(), CHEST_HOTBAR);

    scene.command(MenuCommand::Close(chest.id())).unwrap();
    // The server answers after all, the click's question and the close's.
    scene.stats();
    scene.stats();
    scene.opens(CHEST, MenuKind::Generic9x3, "Chest");
    let before_its_content = count(&scene.screen(), CHEST_HOTBAR);
    let mut items = vec![ItemStack::Empty; 63];
    if let Some(there) = there {
        items[usize::from(CHEST_HOTBAR)] = ItemStack::new(ItemKind::Cobblestone, there);
    }
    scene.content(CHEST, 1, items, ItemStack::Empty);

    assert_eq!(guess, None, "as if it had worked");
    assert_eq!(before_its_content, None);
    assert_eq!(
        count(&scene.screen(), CHEST_HOTBAR).map(i64::from),
        there.map(i64::from)
    );
}

/// The stack that an unconfirmed click took stays on the cursor, where a
/// script sees it, and nothing of ours clicks it away, throws it out or
/// closes its screen.
#[test]
fn an_unconfirmed_clicks_stack_stays_on_the_cursor_and_its_screen_open() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    unanswered(&mut scene, &chest, ClickKind::Left, 0);
    scene.sent();

    for _ in 0..40 {
        scene.wait(Duration::from_secs(1));
        scene.tick();
        scene.app.update();
    }

    let open = scene.screen();
    assert_eq!(open.id(), chest.id());
    assert_eq!(open.cursor().map(|item| item.count().get()), Some(5));
    assert_eq!(scene.sent(), []);
    assert_eq!(scene.events(), []);
}

#[test]
fn no_action_goes_out_while_one_is_pending_or_its_fate_is_unread() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.click(&chest, ClickKind::Left, 0).unwrap();
    let after_first = scene.screen();
    scene.sent();

    let pending = scene.click(&after_first, ClickKind::Left, 1);
    scene.stats();
    let unread = scene.click(&after_first, ClickKind::Left, 1);
    let fates = scene.events();
    let read = scene.click(&after_first, ClickKind::Left, 1);

    assert_eq!(pending, Err(MenuError::Refused(MenuRefusal::ClickPending)));
    assert_eq!(unread, Err(MenuError::Refused(MenuRefusal::ClickPending)));
    assert!(
        fates
            .iter()
            .any(|event| matches!(event, SessionEvent::Clicked(_)))
    );
    assert_eq!(read, Ok(()));
    assert_eq!(scene.sent().len(), 2, "only the last, with its barrier");
}

/// azalea's prediction, as fleet-mc sends it, for each kind of click in a
/// chest: what the slot and the cursor hold after it.
#[rstest]
#[case::left_picks_the_stack_up(ClickKind::Left, 0, None, Some(5))]
#[case::right_picks_half_up(ClickKind::Right, 0, Some(2), Some(3))]
#[case::shift_moves_it_to_the_bot(ClickKind::Shift, 0, None, None)]
#[case::a_number_key_swaps_with_that_hotbar_slot(ClickKind::NumberKey(HotbarSlot::try_from(0).unwrap()), 0, Some(64), None)]
#[case::drop_throws_one(ClickKind::Drop, 0, Some(4), None)]
#[case::drop_stack_throws_them_all(ClickKind::DropStack, 0, None, None)]
fn each_kind_of_click_is_predicted_as_a_vanilla_client_predicts_it(
    #[case] kind: ClickKind,
    #[case] slot: u16,
    #[case] left_in_slot: Option<u32>,
    #[case] on_cursor: Option<u32>,
) {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.sent();

    scene.click(&chest, kind, slot).unwrap();

    let after = scene.screen();
    assert_eq!(count(&after, slot), left_in_slot);
    assert_eq!(after.cursor().map(|item| item.count().get()), on_cursor);
    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert!(click.changed_slots.contains_key(&slot), "{click:?}");
}

#[test]
fn a_number_key_swaps_the_slot_with_the_hotbar_slot_it_names() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.sent();

    scene
        .click(
            &chest,
            ClickKind::NumberKey(HotbarSlot::try_from(0).unwrap()),
            0,
        )
        .unwrap();

    let after = scene.screen();
    assert_eq!(item_id(&after, 0).as_deref(), Some("minecraft:cobblestone"));
    assert_eq!(
        item_id(&after, CHEST_HOTBAR).as_deref(),
        Some("minecraft:diamond")
    );
    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!(click.button_num, 0, "the key, not a slot");
    let mut changed: Vec<_> = click.changed_slots.keys().copied().collect();
    changed.sort_unstable();
    assert_eq!(changed, [0, CHEST_HOTBAR]);
}

#[test]
fn a_click_in_the_bots_own_inventory_goes_to_window_0_with_its_state() {
    let mut scene = Scene::new();
    let mut items = vec![ItemStack::Empty; 46];
    items[usize::from(HOTBAR_1)] = ItemStack::new(ItemKind::Cobblestone, 64);
    scene.content(0, 4, items, ItemStack::Empty);

    scene.command(MenuCommand::OpenInventory).unwrap();
    let inventory = scene.screen();
    scene.sent();
    scene.click(&inventory, ClickKind::Left, HOTBAR_1).unwrap();

    assert_eq!(inventory.kind(), ScreenKind::Inventory);
    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!((click.container_id, click.state_id), (0, 4));
}

#[test]
fn the_inventory_opens_only_with_no_screen_open() {
    let mut scene = Scene::new();
    scene.chest();

    assert_eq!(
        scene.command(MenuCommand::OpenInventory),
        Err(MenuError::Refused(MenuRefusal::ScreenOpen))
    );
}

#[test]
fn a_close_goes_out_and_an_action_pending_on_the_screen_is_replaced() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.click(&chest, ClickKind::Left, 0).unwrap();
    scene.sent();
    scene.events();

    scene.command(MenuCommand::Close(chest.id())).unwrap();
    let sent = scene.sent();
    scene.stats();

    assert!(
        matches!(sent.as_slice(), [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == CHEST),
        "{sent:?}"
    );
    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuClosed(chest.id()),
            SessionEvent::Clicked(ClickResult {
                screen: chest.id(),
                slot: Some(0),
                fate: ClickFate::Replaced
            })
        ]
    );
    assert_eq!(
        scene.command(MenuCommand::Close(chest.id())),
        Err(MenuError::Refused(MenuRefusal::NoMenu))
    );
}

#[test]
fn every_key_and_button_is_let_go_of_when_a_screen_opens_and_none_goes_down_while_it_is_open() {
    let mut scene = Scene::new();
    let forward = GameAction::Press(Input::Key(Key::Forward));
    let left = GameAction::Press(Input::Mouse(MouseButton::Left));
    for action in [forward, left] {
        assert_eq!(
            crate::script::act(scene.app.world_mut(), scene.bot, action),
            Ok(())
        );
    }
    let before = scene.held();

    let chest = scene.chest();
    let opened = scene.held();
    for action in [forward, left, GameAction::Tap(Input::Key(Key::Jump))] {
        assert_eq!(
            crate::script::act(scene.app.world_mut(), scene.bot, action),
            Ok(())
        );
    }
    let while_open = scene.held();
    scene.command(MenuCommand::Close(chest.id())).unwrap();
    assert_eq!(
        crate::script::act(scene.app.world_mut(), scene.bot, forward),
        Ok(())
    );

    assert!(!holds_nothing(&before));
    assert!(holds_nothing(&opened), "{opened:?}");
    assert!(holds_nothing(&while_open), "{while_open:?}");
    assert!(!holds_nothing(&scene.held()), "down again once it's closed");
    assert!(
        !scene
            .sent()
            .iter()
            .any(|packet| matches!(packet, ServerboundGamePacket::PlayerAction(_))),
        "nothing was in use, so no release went out"
    );
}

#[rstest]
#[case::a_button(MenuKind::Enchantment, |screen: &Screen| MenuAction::Button(ButtonPress::on(screen, 1).unwrap()))]
#[case::a_name(MenuKind::Anvil, |screen: &Screen| MenuAction::Rename(Rename::on(screen, (&"Sword".parse::<fleet_core::chat::ChatMessage>().unwrap()).try_into().unwrap()).unwrap()))]
fn a_screens_own_actions_go_out_with_their_barrier(
    #[case] kind: MenuKind,
    #[case] action: fn(&Screen) -> MenuAction,
) {
    let mut scene = Scene::new();
    scene.opens(3, kind, "Table");
    let screen = scene.screen();
    scene.sent();

    scene.command(MenuCommand::Act(action(&screen))).unwrap();

    let sent = scene.sent();
    let packet = click_and_barrier(&sent);
    match packet {
        ServerboundGamePacket::ContainerButtonClick(button) => {
            assert_eq!((button.container_id, button.button_id), (3, 1));
        }
        ServerboundGamePacket::RenameItem(rename) => assert_eq!(rename.name, "Sword"),
        other => panic!("{other:?}"),
    }
}

/// Shows the open screen as a screen of `kind`, the same opening: what no
/// server can do, since a screen's kind comes with its opening.
fn shown_as(scene: &mut Scene, kind: ScreenKind) {
    let mut menus = scene
        .app
        .world_mut()
        .get_mut::<super::Menus>(scene.bot)
        .unwrap();
    menus.screen.as_mut().expect("a screen is open").kind = kind;
}

/// An action onto a screen that shows no slot is refused as a value that
/// screen doesn't take, before the gate itself counts anything: nothing is
/// pending, no barrier is counted, so the next action goes out and the one
/// reply after it is its fate. fleet-core's constructors make no action for
/// such a screen, and the gate's own guard lets a button or a name out onto
/// any kind, so the action is made on its own screen, which is then shown
/// as one that shows no slot.
#[rstest]
#[case::a_button_on_a_jukebox(MenuKind::Enchantment, ScreenKind::Jukebox, |screen: &Screen| MenuAction::Button(ButtonPress::on(screen, 1).unwrap()))]
#[case::a_name_on_a_lectern(MenuKind::Anvil, ScreenKind::Lectern, |screen: &Screen| MenuAction::Rename(Rename::on(screen, (&"Sword".parse::<fleet_core::chat::ChatMessage>().unwrap()).try_into().unwrap()).unwrap()))]
fn an_action_onto_a_screen_that_shows_no_slot_is_refused_and_never_counted(
    #[case] kind: MenuKind,
    #[case] unshown: ScreenKind,
    #[case] action: fn(&Screen) -> MenuAction,
) {
    let mut scene = Scene::new();
    scene.opens(3, kind, "Table");
    let screen = scene.screen();
    let action = action(&screen);
    scene.events();
    scene.sent();
    shown_as(&mut scene, unshown);

    let refused = scene.command(MenuCommand::Act(action.clone()));
    let sent_refused = scene.sent();
    shown_as(&mut scene, screen.kind());
    let again = scene.command(MenuCommand::Act(action));
    let sent_again = scene.sent();
    scene.stats();
    let clicked: Vec<_> = scene
        .events()
        .into_iter()
        .filter(|event| matches!(event, SessionEvent::Clicked(_)))
        .collect();

    assert_eq!(refused, Err(MenuError::Refused(MenuRefusal::BadValue)));
    assert_eq!(sent_refused, []);
    assert_eq!(again, Ok(()), "the refused action is pending");
    click_and_barrier(&sent_again);
    assert_eq!(
        clicked,
        [SessionEvent::Clicked(ClickResult {
            screen: screen.id(),
            slot: None,
            fate: ClickFate::Ok
        })],
        "the reply answered a barrier counted for the refused action"
    );
}

#[test]
fn a_trade_goes_out_by_its_place_with_its_barrier() {
    let mut scene = Scene::new();
    scene.opens(2, MenuKind::Merchant, "Farmer");
    let offer = MerchantOffer {
        base_cost_a: ItemCost {
            item: ItemKind::Emerald,
            count: 1,
            components: DataComponentExactPredicate {
                expected: Vec::new(),
            },
        },
        result: ItemStack::new(ItemKind::Bread, 6),
        cost_b: None,
        out_of_stock: false,
        uses: 0,
        max_uses: 16,
        xp: 2,
        special_price_diff: 0,
        price_multiplier: 0.05,
        demand: 0,
    };
    scene.receives(ClientboundGamePacket::MerchantOffers(
        ClientboundMerchantOffers {
            container_id: 2,
            offers: vec![offer.clone(), offer],
            villager_level: 1,
            villager_xp: 0,
            show_progress: true,
            can_restock: true,
        },
    ));
    let screen = scene.screen();
    scene.sent();

    scene
        .command(MenuCommand::Act(MenuAction::Trade(
            TradeChoice::on(&screen, 1).unwrap(),
        )))
        .unwrap();

    let sent = scene.sent();
    let ServerboundGamePacket::SelectTrade(trade) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    assert_eq!(trade.item, 1);
}

// --- Shift-clicks as vanilla moves them (Plan.md P17.16) ---

/// One slot's stack: the slot, the item, how many.
type Stack = (usize, ItemKind, i32);

/// A screen of `kind` in window 2 at state 1 whose slots hold `items` and
/// nothing else; with no kind, the bot's own inventory, whose window 0
/// holds them.
fn holding(scene: &mut Scene, kind: Option<MenuKind>, items: &[Stack]) -> Screen {
    let len = kind.map_or(46, |kind| Menu::from_kind(kind).len());
    let mut stacks = vec![ItemStack::Empty; len];
    for (slot, item, count) in items {
        stacks[*slot] = ItemStack::new(*item, *count);
    }
    if let Some(kind) = kind {
        scene.opens(2, kind, "Screen");
        scene.content(2, 1, stacks, ItemStack::Empty);
    } else {
        scene.content(0, 1, stacks, ItemStack::Empty);
        scene.command(MenuCommand::OpenInventory).unwrap();
    }
    scene.screen()
}

/// Every stack in azalea's copy of the open screen.
fn held_in(scene: &Scene) -> Vec<Stack> {
    scene
        .inventory()
        .menu()
        .slots()
        .iter()
        .enumerate()
        .filter_map(|(slot, stack)| stack.as_present().map(|data| (slot, data.kind, data.count)))
        .collect()
}

/// The slots whose stack differs between `before` and `after`.
fn differing(before: &[Stack], after: &[Stack]) -> Vec<u16> {
    let mut slots: Vec<u16> = before
        .iter()
        .chain(after)
        .map(|(slot, _, _)| u16::try_from(*slot).unwrap())
        .filter(|slot| {
            let at = |held: &[Stack]| {
                held.iter()
                    .find(|(at, _, _)| *at == usize::from(*slot))
                    .copied()
            };
            at(before) != at(after)
        })
        .collect();
    slots.sort_unstable();
    slots.dedup();
    slots
}

/// A shift-click moves its stack as vanilla does: onto stacks of the same
/// item first, each up to the item's own maximum, then into one empty slot
/// a round, in vanilla's order, until nothing more moves; what doesn't fit
/// stays. The click carries exactly the slots that changed.
#[rstest]
#[case::from_a_chest_onto_the_bots_stacks_last_first(
    Some(MenuKind::Generic9x3),
    0,
    &[(0, ItemKind::EnderPearl, 16), (30, ItemKind::EnderPearl, 10), (40, ItemKind::EnderPearl, 15)],
    &[(30, ItemKind::EnderPearl, 16), (40, ItemKind::EnderPearl, 16), (62, ItemKind::EnderPearl, 9)],
)]
#[case::from_the_bot_onto_a_chests_stack_then_its_first_empty_slot(
    Some(MenuKind::Generic9x3),
    54,
    &[(1, ItemKind::Cobblestone, 60), (3, ItemKind::Dirt, 1), (54, ItemKind::Cobblestone, 64)],
    &[(0, ItemKind::Cobblestone, 60), (1, ItemKind::Cobblestone, 64), (3, ItemKind::Dirt, 1)],
)]
#[case::what_doesnt_fit_stays(
    Some(MenuKind::Generic9x1),
    9,
    &[
        (0, ItemKind::Dirt, 64), (1, ItemKind::Dirt, 64), (2, ItemKind::Dirt, 64),
        (3, ItemKind::Dirt, 64), (4, ItemKind::Cobblestone, 62), (5, ItemKind::Dirt, 64),
        (6, ItemKind::Dirt, 64), (7, ItemKind::Dirt, 64), (8, ItemKind::Dirt, 64),
        (9, ItemKind::Cobblestone, 64),
    ],
    &[
        (0, ItemKind::Dirt, 64), (1, ItemKind::Dirt, 64), (2, ItemKind::Dirt, 64),
        (3, ItemKind::Dirt, 64), (4, ItemKind::Cobblestone, 64), (5, ItemKind::Dirt, 64),
        (6, ItemKind::Dirt, 64), (7, ItemKind::Dirt, 64), (8, ItemKind::Dirt, 64),
        (9, ItemKind::Cobblestone, 62),
    ],
)]
#[case::from_a_dispenser_to_the_bots_last_slot(
    Some(MenuKind::Generic3x3),
    0,
    &[(0, ItemKind::Arrow, 64)],
    &[(44, ItemKind::Arrow, 64)],
)]
#[case::from_the_bot_into_a_hopper(
    Some(MenuKind::Hopper),
    5,
    &[(2, ItemKind::Arrow, 3), (5, ItemKind::Arrow, 64)],
    &[(0, ItemKind::Arrow, 3), (2, ItemKind::Arrow, 64)],
)]
#[case::from_the_inventory_onto_the_hotbar(
    None,
    10,
    &[(10, ItemKind::Stone, 40), (37, ItemKind::Stone, 60)],
    &[(36, ItemKind::Stone, 36), (37, ItemKind::Stone, 64)],
)]
#[case::from_the_hotbar_into_the_inventory(
    None,
    36,
    &[(20, ItemKind::Stone, 63), (36, ItemKind::Stone, 10)],
    &[(9, ItemKind::Stone, 9), (20, ItemKind::Stone, 64)],
)]
#[case::a_helmet_onto_the_bots_head(
    None,
    20,
    &[(20, ItemKind::IronHelmet, 1)],
    &[(5, ItemKind::IronHelmet, 1)],
)]
#[case::one_pumpkin_onto_the_head_and_the_rest_onto_the_hotbar(
    None,
    20,
    &[(20, ItemKind::CarvedPumpkin, 64)],
    &[(5, ItemKind::CarvedPumpkin, 1), (36, ItemKind::CarvedPumpkin, 63)],
)]
#[case::into_a_crafting_tables_grid_first(
    Some(MenuKind::Crafting),
    10,
    &[(10, ItemKind::Stick, 5)],
    &[(1, ItemKind::Stick, 5)],
)]
#[case::from_a_merchants_hotbar_into_the_inventory(
    Some(MenuKind::Merchant),
    30,
    &[(4, ItemKind::Emerald, 60), (30, ItemKind::Emerald, 5)],
    &[(3, ItemKind::Emerald, 1), (4, ItemKind::Emerald, 64)],
)]
fn a_shift_click_moves_its_stack_as_vanilla_does(
    #[case] kind: Option<MenuKind>,
    #[case] slot: u16,
    #[case] before: &[Stack],
    #[case] after: &[Stack],
) {
    let mut scene = Scene::new();
    let screen = holding(&mut scene, kind, before);
    scene.sent();

    scene.click(&screen, ClickKind::Shift, slot).unwrap();

    assert_eq!(held_in(&scene), after);
    let sent = scene.sent();
    let ServerboundGamePacket::ContainerClick(click) = click_and_barrier(&sent) else {
        panic!("{sent:?}");
    };
    let mut changed: Vec<u16> = click.changed_slots.keys().copied().collect();
    changed.sort_unstable();
    assert_eq!(changed, differing(before, after));
}

/// A shift-click fleet-mc follows exactly reads `rejected` when the server
/// corrects it. One it can't follow (a furnace's sorts by fuel and recipe,
/// and a shulker box's rule has no source fleet-mc can name) reads
/// `unclear`: its items may have moved elsewhere (ADR-0052).
#[rstest]
#[case::a_chest(MenuKind::Generic9x3, 27, ClickFate::Rejected)]
#[case::the_bots_inventory_in_a_crafting_table(MenuKind::Crafting, 10, ClickFate::Rejected)]
#[case::a_furnace(MenuKind::Furnace, 3, ClickFate::Unclear)]
#[case::a_shulker_box(MenuKind::ShulkerBox, 27, ClickFate::Unclear)]
fn a_corrected_shift_click_is_rejected_only_where_its_prediction_is_exact(
    #[case] kind: MenuKind,
    #[case] slot: u16,
    #[case] fate: ClickFate,
) {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(kind),
        &[(usize::from(slot), ItemKind::Coal, 10)],
    );
    scene.events();

    scene.click(&screen, ClickKind::Shift, slot).unwrap();
    // The server puts the stack back where it was.
    scene.slot(2, 2, slot, ItemStack::new(ItemKind::Coal, 10));
    scene.stats();

    let fates: Vec<ClickFate> = scene
        .events()
        .into_iter()
        .filter_map(|event| match event {
            SessionEvent::Clicked(result) => Some(result.fate),
            _ => None,
        })
        .collect();
    assert_eq!(fates, [fate]);
}

// --- A batch of shift-clicks (Plan.md P17.25; ADR-0058) ---

/// A game tick, which a batch's groups are at least apart.
const TICK: Duration = Duration::from_millis(50);

/// Lets a batch out from `slot` of `screen` the hook saw: `per_tick` moves
/// a tick, or all at once.
fn batch(
    scene: &mut Scene,
    screen: &Screen,
    slot: u16,
    per_tick: Option<i64>,
) -> Result<(), MenuError> {
    let per_tick = per_tick.map(|n| PerTick::try_from(n).unwrap());
    let batch = ShiftBatch::on(screen, slot, per_tick).unwrap();
    scene.command(MenuCommand::Act(MenuAction::ShiftBatch(Box::new(batch))))
}

/// The slots `sent`'s quick-moves came from and whether a barrier came
/// after them, or a failure that shows what was sent instead.
fn moves(sent: &[ServerboundGamePacket]) -> (Vec<u16>, bool) {
    let mut slots = Vec::new();
    let mut barrier = false;
    for packet in sent {
        match packet {
            ServerboundGamePacket::ContainerClick(click)
                if !barrier
                    && click.click_type == ClickType::QuickMove
                    && click.button_num == 0 =>
            {
                slots.push(u16::try_from(click.slot_num).unwrap());
            }
            ServerboundGamePacket::ClientCommand(command)
                if !barrier && command.action == ClientCommand::RequestStats =>
            {
                barrier = true;
            }
            _ => panic!("not quick-moves and a barrier after them: {sent:?}"),
        }
    }
    (slots, barrier)
}

/// The fates the session reported since the last read of its events.
fn fates(scene: &mut Scene) -> Vec<ClickResult> {
    scene
        .events()
        .into_iter()
        .filter_map(|event| match event {
            SessionEvent::Clicked(result) => Some(result),
            _ => None,
        })
        .collect()
}

/// A chest of six rows in window 2, empty, and the bot's 36 slots each
/// holding 64 cobblestone: a full inventory of one item.
fn full_inventory(scene: &mut Scene) -> Screen {
    let stacks: Vec<Stack> = (54..90)
        .map(|slot| (slot, ItemKind::Cobblestone, 64))
        .collect();
    let screen = holding(scene, Some(MenuKind::Generic9x6), &stacks);
    scene.sent();
    scene.events();
    screen
}

/// S3, S4: a batch that fits one group goes out in the job that lets it
/// out, each move predicted on the screen the move before it left, each
/// packet with the slots its own move changes and the window's state, and
/// its one barrier behind them; azalea's copy ends as the last prediction.
#[rstest]
#[case::all_at_once(None)]
#[case::per_tick_past_its_size(Some(3))]
fn a_batch_that_fits_one_group_goes_out_at_once_each_move_predicted_on_the_last(
    #[case] per_tick: Option<i64>,
) {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (0, ItemKind::Cobblestone, 60),
            (27, ItemKind::Cobblestone, 64),
            (30, ItemKind::Cobblestone, 64),
            (31, ItemKind::Dirt, 1),
            (40, ItemKind::Cobblestone, 64),
        ],
    );
    scene.sent();
    scene.events();

    batch(&mut scene, &screen, 27, per_tick).unwrap();
    let sent = scene.sent();
    scene.tick();
    let after = scene.sent();
    scene.stats();

    assert_eq!(moves(&sent), (vec![27, 30, 40], true));
    let changed: Vec<Vec<u16>> = sent
        .iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::ContainerClick(click) => {
                assert_eq!(click.state_id, 1);
                assert_eq!(click.container_id, 2);
                assert!(click.carried_item.0.is_none(), "nothing on the cursor");
                let mut slots: Vec<u16> = click.changed_slots.keys().copied().collect();
                slots.sort_unstable();
                Some(slots)
            }
            _ => None,
        })
        .collect();
    assert_eq!(changed, [vec![0, 1, 27], vec![1, 2, 30], vec![2, 3, 40]]);
    assert_eq!(after, [], "nothing is left for a tick");
    assert_eq!(
        held_in(&scene),
        [
            (0, ItemKind::Cobblestone, 64),
            (1, ItemKind::Cobblestone, 64),
            (2, ItemKind::Cobblestone, 64),
            (3, ItemKind::Cobblestone, 60),
            (31, ItemKind::Dirt, 1),
        ]
    );
    assert_eq!(
        fates(&mut scene),
        [ClickResult {
            screen: screen.id(),
            slot: Some(27),
            fate: ClickFate::Ok
        }]
    );
}

/// S4: 36 stacks at `per_tick` 10 are four groups: the first in the job
/// that lets the batch out, then one a game tick, the barrier right behind
/// the last; one fate.
#[test]
fn a_batch_of_several_groups_goes_out_a_group_a_tick_and_its_barrier_after_the_last() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);

    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    let in_the_job = moves(&scene.sent());
    let mut groups = Vec::new();
    for _ in 0..3 {
        scene.wait(TICK);
        scene.tick();
        groups.push(moves(&scene.sent()));
    }
    scene.wait(TICK);
    scene.tick();
    let after = scene.sent();
    scene.stats();

    assert_eq!(in_the_job, ((54..64).collect(), false));
    assert_eq!(
        groups,
        [
            ((64..74).collect::<Vec<u16>>(), false),
            ((74..84).collect(), false),
            ((84..90).collect(), true),
        ]
    );
    assert_eq!(after, []);
    assert_eq!(
        held_in(&scene),
        (0..36)
            .map(|slot| (slot, ItemKind::Cobblestone, 64))
            .collect::<Vec<Stack>>()
    );
    assert_eq!(
        fates(&mut scene),
        [ClickResult {
            screen: screen.id(),
            slot: Some(54),
            fate: ClickFate::Ok
        }]
    );
}

/// The log says how many moves of a batch went out together, each group on
/// a line of its own. The live cases on the Paper harness read it there
/// (fleet-integration's `slow_trading::batches`): when the packets reach the
/// server can't say it, since the machine's own pauses lie in between.
#[rstest]
#[case::all_at_once(None, &[36])]
#[case::ten_a_tick(Some(10), &[10, 10, 10, 6])]
fn the_log_says_how_many_moves_of_a_batch_went_out_together(
    #[case] per_tick: Option<i64>,
    #[case] groups: &[usize],
) {
    const SEND: &str = "fleet_mc::menu::send";
    log_capture::install().unwrap();
    let said = |line: &str| log_capture::count_at(SEND, Level::DEBUG, line);
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);

    batch(&mut scene, &screen, 54, per_tick).unwrap();
    let mut sent = vec![moves(&scene.sent()).0.len()];
    for _ in 1..groups.len() {
        scene.wait(TICK);
        scene.tick();
        sent.push(moves(&scene.sent()).0.len());
    }
    scene.wait(TICK);
    scene.tick();

    assert_eq!(sent, groups);
    assert_eq!(said("an action onto the screen"), 1);
    let first = format!("kind=shift_click_all slot=Some(54) packets={} ", groups[0]);
    assert_eq!(said(&first), 1, "{first}");
    assert_eq!(said("a group of a batch's moves"), groups.len() - 1);
    let mut left = 36 - groups[0];
    for group in &groups[1..] {
        left -= group;
        let later = format!("moves={group} left={left} ");
        assert_eq!(said(&later), 1, "{later}");
    }
}

/// S4: the first group goes out in the job, whenever the next game tick
/// comes, and azalea may run a game tick sooner than a tick after the last
/// one: a later group goes out at the first game tick at least 50 ms after
/// the group before it.
#[test]
fn a_group_never_goes_out_sooner_than_a_tick_after_the_one_before() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    let first = moves(&scene.sent());
    let nearly = TICK.checked_sub(Duration::from_millis(1)).unwrap();

    let mut later = Vec::new();
    for _ in 0..2 {
        scene.tick();
        scene.wait(nearly);
        scene.tick();
        let too_soon = scene.sent();
        scene.wait(Duration::from_millis(1));
        scene.tick();
        later.push((too_soon, moves(&scene.sent())));
    }

    assert_eq!(first, ((54..64).collect(), false));
    assert_eq!(
        later,
        [
            (vec![], ((64..74).collect::<Vec<u16>>(), false)),
            (vec![], ((74..84).collect(), false)),
        ]
    );
}

/// S4: the first group is held to what the hook saw, as a click is: it goes
/// out in the job that lets the batch out, with the state the hook saw, so
/// nothing the server sends after the job comes between the two.
#[test]
fn a_paced_batchs_first_group_goes_out_in_its_job_onto_what_the_hook_saw() {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (27, ItemKind::Cobblestone, 64),
            (28, ItemKind::Cobblestone, 64),
            (29, ItemKind::Cobblestone, 64),
        ],
    );
    scene.sent();

    batch(&mut scene, &screen, 27, Some(2)).unwrap();
    let in_the_job = scene.sent();
    scene.slot(2, 5, 27, ItemStack::Empty);
    scene.wait(TICK);
    scene.tick();
    let later = scene.sent();

    assert_eq!(moves(&in_the_job), (vec![27, 28], false));
    let states: Vec<u32> = in_the_job
        .iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::ContainerClick(click) => Some(click.state_id),
            _ => None,
        })
        .collect();
    assert_eq!(states, [screen.state().get(); 2]);
    assert_eq!(moves(&later), (vec![29], true));
}

/// S3: between the hook and the job the server changed a slot the batch
/// moves: it's refused as a click on that slot is, whether or not it's
/// spread over ticks, and nothing of it goes out, in the job or later.
#[rstest]
#[case::the_clicked_slot_all_at_once(None, 27)]
#[case::the_clicked_slot_paced(Some(1), 27)]
#[case::another_of_its_slots_paced(Some(1), 28)]
fn a_batch_on_a_slot_that_changed_before_its_job_is_refused_and_sends_nothing(
    #[case] per_tick: Option<i64>,
    #[case] changed: u16,
) {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (27, ItemKind::Cobblestone, 64),
            (28, ItemKind::Cobblestone, 64),
        ],
    );
    scene.sent();
    scene.events();
    // In the window's own state: the state alone never tells them apart.
    scene.slot(2, 1, changed, ItemStack::new(ItemKind::Diamond, 64));

    let refused = batch(&mut scene, &screen, 27, per_tick);
    let mut sent = scene.sent();
    for _ in 0..3 {
        scene.wait(TICK);
        scene.tick();
        sent.extend(scene.sent());
    }

    assert_eq!(refused, Err(MenuError::Refused(MenuRefusal::SlotChanged)));
    assert_eq!(sent, []);
    assert_eq!(fates(&mut scene), []);
}

/// No group goes out that the gate wouldn't count a barrier behind: were a
/// batch kept whose barrier it no longer owes, its moves would go out with
/// nothing to decide their fate.
#[test]
fn a_kept_batch_whose_barrier_isnt_owed_sends_nothing_more() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(18)).unwrap();
    scene.sent();
    let mut menus = scene
        .app
        .world_mut()
        .get_mut::<super::Menus>(scene.bot)
        .unwrap();
    let at = menus.now();
    assert!(menus.gate.end_batch(at, true), "owed until now");

    let mut sent = Vec::new();
    for _ in 0..2 {
        scene.wait(TICK);
        scene.tick();
        sent.extend(scene.sent());
    }

    assert_eq!(sent, []);
}

/// S5: a correction doesn't stop a batch. Each later move is read again on
/// the screen as it is then: it goes out, with the window's state then,
/// only if its slot still holds an item like the clicked stack, whatever
/// its count; a slot that doesn't is passed over and takes no move of the
/// group's.
#[test]
fn a_correction_doesnt_stop_a_batch_and_each_later_move_is_read_again() {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (27, ItemKind::Cobblestone, 64),
            (28, ItemKind::Cobblestone, 64),
            (29, ItemKind::Cobblestone, 64),
            (30, ItemKind::Cobblestone, 64),
        ],
    );
    scene.sent();
    scene.events();
    batch(&mut scene, &screen, 27, Some(1)).unwrap();
    let first = moves(&scene.sent());

    // The server's sell plugin cancels the move and sends the window again:
    // the stack is back, slot 29 holds dirt now and slot 30 ten cobblestone.
    let mut corrected = vec![ItemStack::Empty; 63];
    corrected[27] = ItemStack::new(ItemKind::Cobblestone, 64);
    corrected[28] = ItemStack::new(ItemKind::Cobblestone, 64);
    corrected[29] = ItemStack::new(ItemKind::Dirt, 64);
    corrected[30] = ItemStack::new(ItemKind::Cobblestone, 10);
    scene.content(2, 7, corrected, ItemStack::Empty);
    scene.wait(TICK);
    scene.tick();
    let second = scene.sent();
    scene.wait(TICK);
    scene.tick();
    let third = moves(&scene.sent());
    scene.stats();

    assert_eq!(first, (vec![27], false));
    assert_eq!(moves(&second), (vec![28], false));
    assert!(
        matches!(second.as_slice(), [ServerboundGamePacket::ContainerClick(click)] if click.state_id == 7),
        "{second:?}"
    );
    assert_eq!(third, (vec![30], true), "29 is passed over");
    assert_eq!(
        held_in(&scene),
        [
            (0, ItemKind::Cobblestone, 64),
            (1, ItemKind::Cobblestone, 10),
            (27, ItemKind::Cobblestone, 64),
            (29, ItemKind::Dirt, 64),
        ]
    );
    assert_eq!(
        fates(&mut scene)
            .into_iter()
            .map(|result| result.fate)
            .collect::<Vec<_>>(),
        [ClickFate::Rejected]
    );
}

/// S5: a batch whose every later move was passed over sends its barrier
/// alone, and nothing after it.
#[test]
fn a_batch_whose_later_moves_are_all_passed_over_ends_with_its_barrier() {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (27, ItemKind::Cobblestone, 64),
            (28, ItemKind::Cobblestone, 64),
        ],
    );
    scene.sent();
    batch(&mut scene, &screen, 27, Some(1)).unwrap();
    scene.sent();

    scene.slot(2, 2, 28, ItemStack::Empty);
    scene.wait(TICK);
    scene.tick();
    let last = scene.sent();
    scene.wait(TICK);
    scene.tick();
    let after = scene.sent();

    assert_eq!(moves(&last), (vec![], true));
    assert_eq!(after, []);
}

/// S5: every way a screen ends ends a batch spread over ticks: nothing more
/// of it goes out but its one barrier, and its fate is `replaced`.
#[rstest]
#[case::the_server_closes_it(Scene::closes)]
#[case::another_screen_opens(|scene: &mut Scene| scene.opens(OTHER, MenuKind::Generic9x1, "Confirm"))]
#[case::a_sign_editor_opens(|scene: &mut Scene| sign_editor(scene, true))]
#[case::the_bot_dies(|scene: &mut Scene| {
    scene.app.world_mut().write_message(azalea::packet::game::DeathEvent {
        entity: scene.bot,
        packet: None,
    });
    scene.app.update();
})]
#[case::the_world_changes(|scene: &mut Scene| scene.reads_only(crate::testing::respawn()))]
fn a_screen_that_ends_mid_batch_ends_it_with_its_barrier(#[case] ends: fn(&mut Scene)) {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    scene.sent();
    scene.events();

    ends(&mut scene);
    let at_the_end = scene.sent();
    for _ in 0..4 {
        scene.wait(TICK);
        scene.tick();
    }
    let after = scene.sent();
    scene.stats();

    assert_eq!(moves(&at_the_end), (vec![], true), "the barrier alone");
    assert_eq!(after, []);
    assert_eq!(
        fates(&mut scene),
        [ClickResult {
            screen: screen.id(),
            slot: Some(54),
            fate: ClickFate::Replaced
        }]
    );
}

/// A batch that ends in the very frame in which the server starts to
/// configure the bot anew: its barrier is a game packet, and the bot isn't in
/// the game any more, so it stays here (Plan.md P18.33).
#[test]
fn a_batch_that_ends_as_a_configuration_starts_sends_no_barrier() {
    let mut scene = Scene::new();
    let bot = scene.bot;
    // azalea's handler leaves the world the bot was in.
    let overworld = WorldName::new("minecraft:overworld");
    let world = scene.app.world().resource::<Worlds>().get(&overworld);
    let world = WorldHolder::new(bot, world.unwrap());
    scene.app.world_mut().entity_mut(bot).insert(world);
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    scene.sent();

    scene
        .app
        .world_mut()
        .write_message(azalea::packet::game::DeathEvent {
            entity: bot,
            packet: None,
        });
    scene.frame([sent(&ClientboundGamePacket::StartConfiguration(
        ClientboundStartConfiguration,
    ))]);

    let after = scene.app.world().entity(bot);
    assert!(!after.contains::<InGameState>());
    assert!(after.get::<Menus>().unwrap().batch.is_none(), "it ended");
    let sent = scene.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [ServerboundGamePacket::ConfigurationAcknowledged(_)]
        ),
        "azalea's own answer alone: {sent:?}"
    );
}

/// S5: the bot's own close ends a batch spread over ticks: its barrier goes
/// out first, then the close and the close's barrier, so the replies count
/// in the order the gate counted them.
#[test]
fn the_bots_own_close_mid_batch_sends_its_barrier_before_the_close() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    scene.sent();
    scene.events();

    scene.command(MenuCommand::Close(screen.id())).unwrap();
    let sent = scene.sent();
    let closed = scene.events();
    scene.wait(TICK);
    scene.tick();
    let after = scene.sent();
    scene.stats();
    let batchs = fates(&mut scene);
    scene.stats();
    let after_the_closes_reply = scene.events();

    assert!(
        matches!(
            sent.as_slice(),
            [
                ServerboundGamePacket::ClientCommand(first),
                ServerboundGamePacket::ContainerClose(close),
                ServerboundGamePacket::ClientCommand(second),
            ] if first.action == ClientCommand::RequestStats
                && close.container_id == 2
                && second.action == ClientCommand::RequestStats
        ),
        "{sent:?}"
    );
    assert_eq!(closed, [SessionEvent::MenuClosed(screen.id())]);
    assert_eq!(after, []);
    assert_eq!(
        batchs,
        [ClickResult {
            screen: screen.id(),
            slot: Some(54),
            fate: ClickFate::Replaced
        }]
    );
    assert_eq!(
        after_the_closes_reply,
        [],
        "the close's reply answers nothing"
    );
}

/// S1: a batch is one action: nothing else goes out onto the screen while
/// it's spread over ticks.
#[test]
fn nothing_else_goes_out_while_a_batch_is_spread_over_ticks() {
    let mut scene = Scene::new();
    let screen = full_inventory(&mut scene);
    batch(&mut scene, &screen, 54, Some(10)).unwrap();
    scene.sent();
    let now = scene.screen();

    let clicked = scene.click(&now, ClickKind::Left, 0);

    assert_eq!(clicked, Err(MenuError::Refused(MenuRefusal::ClickPending)));
    assert_eq!(scene.sent(), []);
}

/// S4: the 50 ms are between the groups of one batch. The next batch's
/// first group goes out in its own job, as a click after a batch does: what
/// holds the two apart is the click limit and the first one's fate.
#[test]
fn a_batchs_first_group_goes_out_in_its_job_right_after_another_batchs_last() {
    let mut scene = Scene::new();
    let screen = holding(
        &mut scene,
        Some(MenuKind::Generic9x3),
        &[
            (27, ItemKind::Cobblestone, 64),
            (28, ItemKind::Cobblestone, 64),
            (29, ItemKind::Dirt, 64),
            (30, ItemKind::Dirt, 64),
        ],
    );
    scene.sent();
    batch(&mut scene, &screen, 27, Some(1)).unwrap();
    scene.sent();
    scene.wait(TICK);
    scene.tick();
    let last = moves(&scene.sent());
    scene.stats();
    scene.events();
    let now = scene.screen();

    batch(&mut scene, &now, 29, Some(1)).unwrap();
    let first = moves(&scene.sent());

    assert_eq!(last, (vec![28], true));
    assert_eq!(first, (vec![29], false));
}

/// S3: a batch is sure only if every move of it is: one whose move compared
/// an item past its limit reads `unclear` when corrected, though only its
/// first group did, or only a later one.
#[rstest]
#[case::its_first_group(past_its_limit(ItemKind::Coal, 1), ItemStack::new(ItemKind::Dirt, 64))]
#[case::a_later_group(ItemStack::new(ItemKind::Dirt, 64), past_its_limit(ItemKind::Coal, 1))]
fn a_batch_with_a_move_it_cant_be_sure_of_reads_unclear_when_corrected(
    #[case] at_first: ItemStack,
    #[case] then: ItemStack,
) {
    let mut scene = Scene::new();
    let screen = chest_of(
        &mut scene,
        &[
            (0, at_first),
            (27, ItemStack::new(ItemKind::Coal, 10)),
            (28, ItemStack::new(ItemKind::Coal, 10)),
        ],
    );
    scene.sent();
    scene.events();

    batch(&mut scene, &screen, 27, Some(1)).unwrap();
    let first = moves(&scene.sent());
    scene.slot(2, 2, 0, then);
    scene.wait(TICK);
    scene.tick();
    let second = moves(&scene.sent());
    scene.stats();

    assert_eq!(first, (vec![27], false));
    assert_eq!(second, (vec![28], true));
    assert_eq!(
        fates(&mut scene)
            .into_iter()
            .map(|result| result.fate)
            .collect::<Vec<_>>(),
        [ClickFate::Unclear]
    );
}

// --- Sign editors (Plan.md P16.10; ADR-0036, M16) ---

fn sign_editor(scene: &mut Scene, front: bool) {
    scene.receives(ClientboundGamePacket::OpenSignEditor(
        ClientboundOpenSignEditor {
            pos: BlockPos::new(3, 64, -2),
            slot: if front {
                SignTextSlot::Front
            } else {
                SignTextSlot::Back
            },
        },
    ));
}

/// The user's server's price sign: the price alone on its first line.
fn price() -> fleet_core::script::menu::SignText {
    let template =
        fleet_core::script::menu::SignTemplate::try_from(fleet_core::script::menu::SignDraft {
            key: "price".to_owned(),
            lines: vec!["{price}".to_owned()],
            values: vec![fleet_core::script::ValueDraft {
                name: "price".to_owned(),
                kind: fleet_core::script::ValueKind::Integer {
                    min: 1,
                    max: 1_000_000,
                },
            }],
        })
        .unwrap();
    template
        .render(&[("price", fleet_core::script::Given::Integer(1_500))])
        .unwrap()
}

#[test]
fn a_sign_editor_is_reported_and_answered_once_through_the_desk() {
    let mut scene = Scene::new();
    sign_editor(&mut scene, false);
    let editor = scene.view().sign.expect("an editor waits");
    let events = scene.events();
    scene.sent();

    let answered = scene.command(MenuCommand::AnswerSign {
        editor,
        answer: SignAnswer::Write(price()),
    });
    let again = scene.command(MenuCommand::AnswerSign {
        editor,
        answer: SignAnswer::Cancel,
    });

    assert_eq!(events, [SessionEvent::SignOpened(editor)]);
    assert_eq!(editor.side(), SignSide::Back);
    assert_eq!(answered, Ok(()));
    assert_eq!(again, Err(MenuError::Sign(SignRefusal::Answered)));
    let sent = scene.sent();
    let [ServerboundGamePacket::SignUpdate(update)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    assert_eq!(update.pos, BlockPos::new(3, 64, -2));
    assert_eq!(update.slot, SignTextSlot::Back);
    assert_eq!(update.lines, ["1500", "", "", ""]);
    assert_eq!(scene.view().sign, None);
}

/// Outside the game state nothing of a screen goes out, whatever the bot
/// still has open (Plan.md P18.33). azalea takes the bot's inventory away
/// together with the state; this one keeps it, so that the state alone
/// decides.
#[rstest]
#[case::a_click(MenuKind::Generic9x3, |scene: &mut Scene| {
    let screen = scene.screen();
    let click = Click::on(&screen, ClickKind::Left, 0).unwrap();
    MenuCommand::Act(MenuAction::Click(click))
})]
#[case::an_items_name(MenuKind::Anvil, |scene: &mut Scene| {
    let name = "Sword".parse::<fleet_core::chat::ChatMessage>().unwrap();
    let name = Rename::on(&scene.screen(), (&name).try_into().unwrap()).unwrap();
    MenuCommand::Act(MenuAction::Rename(name))
})]
#[case::a_close(MenuKind::Generic9x3, |scene: &mut Scene| MenuCommand::Close(scene.screen().id()))]
#[case::a_signs_text(MenuKind::Generic9x3, |scene: &mut Scene| {
    sign_editor(scene, true);
    MenuCommand::AnswerSign {
        editor: scene.view().sign.unwrap(),
        answer: SignAnswer::Write(price()),
    }
})]
#[case::the_own_inventory(MenuKind::Generic9x3, |scene: &mut Scene| {
    scene.closes();
    MenuCommand::OpenInventory
})]
fn outside_the_game_state_nothing_of_a_screen_goes_out(
    #[case] kind: MenuKind,
    #[case] command: fn(&mut Scene) -> MenuCommand,
) {
    let mut scene = Scene::new();
    scene.opens(CHEST, kind, "Chest");
    let command = command(&mut scene);
    let before = scene.view();
    scene.sent();
    let bot = scene.bot;
    let world = scene.app.world_mut();
    world.entity_mut(bot).remove::<InGameState>();

    let refused = scene.command(command);

    assert_eq!(refused, Err(MenuError::Session(SessionError::NotInWorld)));
    assert_eq!(scene.sent(), []);
    assert_eq!(scene.view(), before, "and nothing of it is done here");
}

/// The bytes of the sign at (3, 64, -2), a packed position.
const SIGN_AT: [u8; 8] = [0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xE0, 0x40];

/// A world's registries on a vanilla server, for the packets' bytes.
fn vanilla() -> azalea::buf::Ctx<'static> {
    azalea::buf::Ctx::new(&*azalea::registry::holder::default::VANILLA_REGISTRIES)
}

/// A sign editor's opening as its bytes come: the sign's position, then
/// its side as one varint, 0 the back and 1 the front (Plan.md P17.16).
#[rstest]
#[case::the_back(0x00, SignSide::Back)]
#[case::the_front(0x01, SignSide::Front)]
fn a_sign_editors_side_is_the_last_byte_of_its_opening(#[case] byte: u8, #[case] side: SignSide) {
    use azalea::buf::AzBuf as _;
    let mut bytes = SIGN_AT.to_vec();
    bytes.push(byte);
    let packet =
        ClientboundOpenSignEditor::azalea_read(vanilla(), &mut std::io::Cursor::new(&bytes[..]))
            .unwrap();
    let mut scene = Scene::new();

    scene.receives(ClientboundGamePacket::OpenSignEditor(packet));

    let editor = scene.view().sign.unwrap();
    assert_eq!(editor.side(), side);
    assert_eq!(
        editor.at(),
        fleet_core::script::BlockPosition { x: 3, y: 64, z: -2 }
    );
}

/// A sign's answer as its bytes go: the sign's position, its four lines,
/// then the side it answers, 1 the front and 0 the back (Plan.md P17.16).
#[rstest]
#[case::the_front(true, 0x01)]
#[case::the_back(false, 0x00)]
fn a_signs_answer_ends_in_the_side_it_answers(#[case] front: bool, #[case] side: u8) {
    use azalea::buf::AzBuf as _;
    let mut scene = Scene::new();
    sign_editor(&mut scene, front);
    let editor = scene.view().sign.unwrap();
    scene.sent();

    scene
        .command(MenuCommand::AnswerSign {
            editor,
            answer: SignAnswer::Write(price()),
        })
        .unwrap();

    let sent = scene.sent();
    let [ServerboundGamePacket::SignUpdate(update)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let mut bytes = Vec::new();
    update.azalea_write(vanilla(), &mut bytes).unwrap();
    let mut expected = SIGN_AT.to_vec();
    expected.extend([0x04, b'1', b'5', b'0', b'0', 0x00, 0x00, 0x00, side]);
    assert_eq!(bytes, expected);
}

#[test]
fn a_cancelled_sign_gets_four_empty_lines() {
    let mut scene = Scene::new();
    sign_editor(&mut scene, true);
    let editor = scene.view().sign.unwrap();
    scene.sent();

    scene
        .command(MenuCommand::AnswerSign {
            editor,
            answer: SignAnswer::Cancel,
        })
        .unwrap();

    let sent = scene.sent();
    let [ServerboundGamePacket::SignUpdate(update)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    assert_eq!(update.lines, ["", "", "", ""]);
}

#[test]
fn a_sign_editor_takes_the_open_screens_place() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    scene.events();
    scene.sent();

    sign_editor(&mut scene, true);

    let view = scene.view();
    assert_eq!(view.screen, None);
    assert!(scene.inventory().container_menu.is_none());
    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuClosed(chest.id()),
            SessionEvent::SignOpened(view.sign.unwrap())
        ]
    );
    assert_eq!(scene.sent(), [], "nothing goes to the server");
}

/// An editor the script doesn't answer is never answered, whatever ends it
/// (ADR-0036, M16).
#[rstest]
#[case::a_screen_opening(|scene: &mut Scene| scene.opens(2, MenuKind::Generic9x3, "Chest"))]
#[case::a_close(Scene::closes)]
#[case::time(|scene: &mut Scene| for _ in 0..200 { scene.tick(); })]
#[case::a_world_change(|scene: &mut Scene| scene.reads_only(crate::testing::respawn()))]
fn an_editor_the_script_doesnt_answer_is_never_answered(#[case] then: fn(&mut Scene)) {
    let mut scene = Scene::new();
    sign_editor(&mut scene, true);
    let editor = scene.view().sign.unwrap();
    scene.sent();

    then(&mut scene);

    assert!(
        !scene
            .sent()
            .iter()
            .any(|packet| matches!(packet, ServerboundGamePacket::SignUpdate(_))),
        "an answer went out by itself"
    );
    if scene.view().sign.is_none() {
        assert_eq!(
            scene.command(MenuCommand::AnswerSign {
                editor,
                answer: SignAnswer::Cancel
            }),
            Err(MenuError::Sign(SignRefusal::NoSign))
        );
    }
}

#[test]
fn a_death_ends_the_screen_and_the_editor() {
    let mut scene = Scene::new();
    let chest = scene.chest();
    sign_editor(&mut scene, true);
    scene.chest();
    scene.events();

    scene
        .app
        .world_mut()
        .write_message(azalea::packet::game::DeathEvent {
            entity: scene.bot,
            packet: None,
        });
    scene.app.update();

    assert_eq!(scene.view().screen, None);
    assert_eq!(scene.view().sign, None);
    assert!(
        scene
            .events()
            .iter()
            .any(|event| matches!(event, SessionEvent::MenuClosed(id) if *id != chest.id()))
    );
}

// --- A screen that opens before the reply to the bot's own close (Plan.md
// P17.19; ADR-0036, R1) ---

/// Another window: a screen a command or a plugin opens.
const OTHER: i32 = 3;

fn open_screen(window: i32, kind: MenuKind, title: &str) -> ClientboundGamePacket {
    ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
        container_id: window,
        menu_type: kind,
        title: FormattedText::from(title),
    })
}

/// The server's whole content of a chest of three rows in `window`: an
/// emerald in its first slot, then the bot's `slots`.
fn chest_content(window: i32, slots: &[ItemStack]) -> ClientboundGamePacket {
    let mut items = vec![ItemStack::Empty; 27];
    items[0] = ItemStack::new(ItemKind::Emerald, 1);
    items.extend_from_slice(slots);
    ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
        container_id: window,
        state_id: 1,
        items,
        carried_item: ItemStack::Empty,
    })
}

/// The bot holds `bots_slots()`, and closed a chest that showed them; its
/// close and the barrier behind it went out, and no reply came yet.
fn closed_by_the_bot(scene: &mut Scene) {
    scene.content(0, 1, window_0(&bots_slots()), ItemStack::Empty);
    scene.receives(open_screen(CHEST, MenuKind::Generic9x3, "Chest"));
    scene.receives(chest_content(CHEST, &bots_slots()));
    let chest = scene.screen();
    scene.command(MenuCommand::Close(chest.id())).unwrap();
    scene.sent();
    scene.events();
}

/// The server ran a command that opened a screen before it read the bot's
/// close, a coin's toss on vanilla 26.4.1 when both come between two of
/// its ticks: if it ran it first, the close closed that screen, whichever
/// window it named; if not, the screen is open. Either way the bot closes
/// it too, and the server has none open once it read both closes: neither
/// has the bot, nor azalea's copy, which keeps the bot's slots, and the
/// script never hears of it.
#[rstest]
#[case::a_chest_with_its_content(OTHER, vec![
    open_screen(OTHER, MenuKind::Generic9x3, "Auction House"),
    chest_content(OTHER, &bots_slots()),
])]
#[case::a_chest_whose_content_comes_later(OTHER, vec![
    open_screen(OTHER, MenuKind::Generic9x3, "Auction House"),
])]
#[case::a_jukebox(JUKEBOX, vec![
    open_screen(JUKEBOX, MenuKind::Jukebox, "Chest"),
    jukebox_content(&bots_slots()),
])]
#[case::a_lectern(LECTERN, vec![
    open_screen(LECTERN, MenuKind::Lectern, "Lectern"),
    lectern_content(),
])]
fn a_screen_that_opens_before_the_reply_to_the_bots_close_is_closed_too(
    #[case] window: i32,
    #[case] packets: Vec<ClientboundGamePacket>,
) {
    let mut scene = Scene::new();
    closed_by_the_bot(&mut scene);

    frame(&mut scene, packets);
    let sent = scene.sent();
    // Anything later for its window is a closed window's.
    scene.receives(chest_content(window, &[]));
    scene.slot(window, 2, 0, ItemStack::new(ItemKind::Diamond, 1));
    // The two closes' replies.
    scene.stats();
    scene.stats();
    scene.tick();

    assert_eq!(scene.view().screen, None);
    assert_eq!(scene.inventory().id, 0);
    assert!(scene.inventory().container_menu.is_none());
    assert_eq!(own_slots(&scene), bots_slots());
    assert_eq!(scene.events(), []);
    let [
        ServerboundGamePacket::ContainerClose(close),
        ServerboundGamePacket::ClientCommand(barrier),
    ] = sent.as_slice()
    else {
        panic!("not the close and its barrier: {sent:?}");
    };
    assert_eq!(close.container_id, window);
    assert_eq!(barrier.action, ClientCommand::RequestStats);
    assert_eq!(scene.sent(), []);
}

/// Two screens in one frame before the reply: each is closed too, with a
/// close and a barrier of its own, and azalea's copy, the second's, is
/// closed once.
#[test]
fn two_screens_that_open_in_one_frame_before_the_reply_are_both_closed_too() {
    let mut scene = Scene::new();
    closed_by_the_bot(&mut scene);

    frame(
        &mut scene,
        vec![
            open_screen(OTHER, MenuKind::Generic9x3, "Auction House"),
            chest_content(OTHER, &bots_slots()),
            open_screen(OTHER + 1, MenuKind::Generic9x3, "Confirm"),
        ],
    );
    let sent = scene.sent();
    scene.stats();
    scene.stats();
    scene.stats();

    let closes: Vec<i32> = sent
        .iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::ContainerClose(close) => Some(close.container_id),
            _ => None,
        })
        .collect();
    assert_eq!(closes, [OTHER, OTHER + 1]);
    assert_eq!(sent.len(), 4, "each close with its barrier: {sent:?}");
    assert_eq!(scene.view().screen, None);
    assert_eq!(scene.inventory().id, 0);
    assert!(scene.inventory().container_menu.is_none());
    assert_eq!(own_slots(&scene), bots_slots());
    assert_eq!(scene.events(), []);
}

/// The server read the bot's close before it opened the screen: the
/// close's reply came first, so the screen is open on both sides, and
/// stays.
#[test]
fn a_screen_that_opens_after_the_reply_to_the_bots_close_is_open_and_stays() {
    let mut scene = Scene::new();
    closed_by_the_bot(&mut scene);

    scene.stats();
    frame(
        &mut scene,
        vec![
            open_screen(OTHER, MenuKind::Generic9x3, "Auction House"),
            chest_content(OTHER, &bots_slots()),
        ],
    );
    scene.wait(Duration::from_secs(60));
    scene.tick();

    let screen = scene.screen();
    assert_eq!(screen.id().window().get(), OTHER);
    assert_eq!(screen.title().as_str(), "Auction House");
    assert_eq!(item_id(&screen, 0).as_deref(), Some("minecraft:emerald"));
    assert_eq!(scene.inventory().id, OTHER);
    assert_eq!(scene.sent(), []);
    let events = scene.events();
    assert_eq!(events.first(), Some(&SessionEvent::MenuOpened(screen.id())));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SessionEvent::MenuClosed(_))),
        "{events:?}"
    );
    assert_eq!(scene.click(&screen, ClickKind::Left, 0), Ok(()));
    let sent = scene.sent();
    assert!(
        matches!(click_and_barrier(&sent), ServerboundGamePacket::ContainerClick(click) if click.container_id == OTHER)
    );
    scene.stats();
    assert_eq!(
        scene.events(),
        [SessionEvent::Clicked(ClickResult {
            screen: screen.id(),
            slot: Some(0),
            fate: ClickFate::Ok
        })]
    );
}

/// The bot opened its own inventory and clicked in it while its close was
/// on its way, and a screen opens before that close's reply: the inventory
/// ends with it, and the click is `replaced`, as at any close.
#[test]
fn an_action_pending_when_a_screen_is_closed_too_is_replaced() {
    let mut scene = Scene::new();
    closed_by_the_bot(&mut scene);
    scene.command(MenuCommand::OpenInventory).unwrap();
    let inventory = scene.screen();
    scene.click(&inventory, ClickKind::Left, 9).unwrap();
    scene.sent();
    scene.events();

    scene.receives(open_screen(OTHER, MenuKind::Generic9x3, "Auction House"));
    let sent = scene.sent();
    // The chest's close's reply, the click's, the second close's.
    scene.stats();
    scene.stats();
    scene.stats();

    assert_eq!(scene.view().screen, None);
    assert!(scene.inventory().container_menu.is_none());
    assert!(
        matches!(sent.as_slice(), [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == OTHER),
        "{sent:?}"
    );
    assert_eq!(
        scene.events(),
        [
            SessionEvent::MenuClosed(inventory.id()),
            SessionEvent::Clicked(ClickResult {
                screen: inventory.id(),
                slot: Some(9),
                fate: ClickFate::Replaced
            })
        ]
    );
}

/// The bot's close of its own inventory is the same packet, and a server's
/// close handler closes whatever is open: a screen that opens before its
/// reply is closed too.
#[test]
fn a_screen_that_opens_before_the_reply_to_the_bots_close_of_its_inventory_is_closed_too() {
    let mut scene = Scene::new();
    scene.content(0, 1, window_0(&bots_slots()), ItemStack::Empty);
    scene.command(MenuCommand::OpenInventory).unwrap();
    let inventory = scene.screen();
    scene.command(MenuCommand::Close(inventory.id())).unwrap();
    let closed = scene.sent();
    scene.events();

    scene.receives(open_screen(OTHER, MenuKind::Generic9x3, "Auction House"));
    let sent = scene.sent();

    assert!(
        matches!(closed.as_slice(), [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == 0),
        "{closed:?}"
    );
    assert!(
        matches!(sent.as_slice(), [ServerboundGamePacket::ContainerClose(close), ServerboundGamePacket::ClientCommand(_)] if close.container_id == OTHER),
        "{sent:?}"
    );
    assert_eq!(scene.view().screen, None);
    assert_eq!(own_slots(&scene), bots_slots());
    assert_eq!(scene.events(), []);
}

/// A sign editor isn't a screen to the server: its close handler never ends
/// one, so an editor that opens before the reply to the bot's close is
/// reported and answered as always.
#[test]
fn a_sign_editor_that_opens_before_the_reply_to_the_bots_close_is_answered() {
    let mut scene = Scene::new();
    closed_by_the_bot(&mut scene);

    sign_editor(&mut scene, true);
    let editor = scene.view().sign.expect("an editor waits");
    let events = scene.events();
    let sent = scene.sent();
    let answered = scene.command(MenuCommand::AnswerSign {
        editor,
        answer: SignAnswer::Write(price()),
    });

    assert_eq!(events, [SessionEvent::SignOpened(editor)]);
    assert_eq!(sent, []);
    assert_eq!(answered, Ok(()));
    assert!(matches!(
        scene.sent().as_slice(),
        [ServerboundGamePacket::SignUpdate(_)]
    ));
}

// --- Items past a limit, and a read's budget (Plan.md P17.20) ---

/// `count` of `kind` whose custom data is a list of 64 Ki numbers: past an
/// item's limit.
fn past_its_limit(kind: ItemKind, count: i32) -> ItemStack {
    let numbers = NbtTag::List(NbtList::Byte(vec![1; 64 << 10]));
    let custom = NbtCompound::from_values(vec![(Mutf8String::from_string("a".into()), numbers)]);
    ItemStack::new(kind, count).with_component(components::CustomData(custom))
}

/// `count` of `kind` whose custom data is a text of `bytes` bytes.
fn with_text(kind: ItemKind, count: i32, bytes: usize) -> ItemStack {
    let text = NbtTag::String(Mutf8String::from_string("x".repeat(bytes)));
    let custom = NbtCompound::from_values(vec![(Mutf8String::from_string("a".into()), text)]);
    ItemStack::new(kind, count).with_component(components::CustomData(custom))
}

/// `count` of `kind` named `name`.
fn named(kind: ItemKind, count: i32, name: &str) -> ItemStack {
    ItemStack::new(kind, count).with_component(components::CustomName { name: name.into() })
}

/// A chest of three rows in window 2 at state 1 with `items` in its slots.
fn chest_of(scene: &mut Scene, items: &[(usize, ItemStack)]) -> Screen {
    scene.opens(2, MenuKind::Generic9x3, "Chest");
    let mut stacks = vec![ItemStack::Empty; 63];
    for (slot, item) in items {
        stacks[*slot] = item.clone();
    }
    scene.content(2, 1, stacks, ItemStack::Empty);
    scene.screen()
}

/// Every slot of a screen holds an item within its limits, 90 of them past
/// a read's budget together: every slot reads, and their data stays within
/// the budget.
#[test]
fn a_screen_whose_items_together_pass_a_reads_budget_stays_within_it() {
    let mut scene = Scene::new();
    scene.opens(2, MenuKind::Generic9x6, "Chest");
    let heavy = with_text(ItemKind::Paper, 1, super::canon::READ_BYTES / 60);
    scene.content(2, 1, vec![heavy; 90], ItemStack::Empty);

    let screen = scene.screen();

    let items: Vec<_> = (screen.own().chain(screen.player()))
        .filter_map(|slot| slot.item())
        .collect();
    assert_eq!(items.len(), 90);
    assert!(
        items
            .iter()
            .all(|item| item.id().as_str() == "minecraft:paper")
    );
    let total: usize = items.iter().map(|item| item.data().len()).sum();
    assert!(total <= super::canon::READ_BYTES, "{total}");
}

/// The jukebox's screen shows no slot, so reading it makes no slot's data.
#[test]
fn a_jukeboxs_screen_makes_no_slots_data() {
    let mut scene = Scene::new();
    jukebox(&mut scene);
    let world = scene.app.world();
    let menus = world.get::<super::Menus>(scene.bot).unwrap();
    let inventory = world.get::<Inventory>(scene.bot).unwrap();
    let before = super::canon::made();

    let screen = super::read::screen(menus, inventory).unwrap();

    assert_eq!(screen.kind(), ScreenKind::Jukebox);
    assert_eq!(super::canon::made(), before);
}

/// A shift-click of 64 ender pearls, which stack to 16, from a chest onto
/// the bot's 33 pearls of other names and its three empty slots: four
/// rounds compare the same 33 stacks, and each one's data is made once.
#[test]
fn a_shift_click_makes_each_slots_data_once() {
    let mut menu = Menu::from_kind(MenuKind::Generic9x3);
    *menu.slot_mut(0_usize).unwrap() = ItemStack::new(ItemKind::EnderPearl, 64);
    for slot in 27_usize..60 {
        *menu.slot_mut(slot).unwrap() = named(ItemKind::EnderPearl, 1, &slot.to_string());
    }
    let before = super::canon::made();

    let sure = super::quick::quick_move(ScreenKind::Generic9x3, &mut menu, 0);

    assert_eq!(sure, Some(true));
    assert_eq!(super::canon::made() - before, 1 + 33);
    let count = |slot: usize| menu.slot(slot).unwrap().count();
    assert_eq!([0_usize, 60, 61, 62].map(count), [16; 4]);
}

/// A chest of six rows in window 2, empty, and the bot's 36 slots each
/// holding `stack`.
fn full_of(scene: &mut Scene, stack: &ItemStack) -> Screen {
    scene.opens(2, MenuKind::Generic9x6, "Chest");
    let mut stacks = vec![ItemStack::Empty; 90];
    stacks[54..].fill(stack.clone());
    scene.content(2, 1, stacks, ItemStack::Empty);
    scene.sent();
    scene.screen()
}

/// The moves of a group are predicted on one copy of the screen, and each
/// slot's data is made at most once for all of them: once a stack here,
/// beside the reading of the screen before them.
#[test]
fn a_group_of_a_batch_makes_each_slots_data_once() {
    let mut scene = Scene::new();
    let screen = full_of(&mut scene, &named(ItemKind::SlimeBlock, 64, "Slime Block"));
    let before = super::canon::made();

    batch(&mut scene, &screen, 54, None).unwrap();

    assert_eq!(moves(&scene.sent()), ((54..90).collect(), true));
    assert_eq!(super::canon::made() - before, 36 + 36);
}

/// The stacks a screen's reading has room for, a group has room for: 36
/// whose data takes most of a read's budget together all go out.
#[test]
fn a_batch_whose_stacks_fit_a_reads_budget_goes_out_whole() {
    let mut scene = Scene::new();
    let heavy = with_text(ItemKind::SlimeBlock, 64, super::canon::READ_BYTES / 40);
    let screen = full_of(&mut scene, &heavy);

    batch(&mut scene, &screen, 54, None).unwrap();

    assert_eq!(moves(&scene.sent()), ((54..90).collect(), true));
}

/// No move of a batch goes out on azalea's own prediction: `quick` follows
/// a shift-click from every slot of every screen that takes a batch.
#[test]
fn every_screen_that_takes_a_batch_is_followed_from_every_slot() {
    let mut takes = 0;
    for kind in (0_u32..).map_while(MenuKind::from_u32) {
        let screen = super::read::screen_kind(kind);
        if !screen.takes_shift_batches() {
            continue;
        }
        takes += 1;
        for slot in 0..Menu::from_kind(kind).len() {
            let mut menu = Menu::from_kind(kind);
            *menu.slot_mut(slot).unwrap() = ItemStack::new(ItemKind::Cobblestone, 64);

            let sure = super::quick::quick_move(screen, &mut menu, slot);

            assert_eq!(sure, Some(true), "{kind:?} {slot}");
        }
    }
    assert_eq!(takes, 8);
}

/// A packet's bytes, as they go out.
fn bytes_of(packet: &ServerboundContainerClick) -> Vec<u8> {
    use azalea::buf::AzBuf as _;
    let mut bytes = Vec::new();
    packet.azalea_write(vanilla(), &mut bytes).unwrap();
    bytes
}

/// A group's packets are, byte for byte, what single shift-clicks send one
/// after the other, each predicted on the copy the one before it left: the
/// slots each changes, first to last, and the cursor. Stacks that merge,
/// stacks that split over two slots, one that fills an empty slot, and
/// items of the same kind that aren't like each other.
#[rstest]
#[case::from_the_bots_slots(9)]
#[case::from_the_screens_own(0)]
fn a_groups_packets_are_single_predictions_chained(#[case] slot: u16) {
    let slime = |count| named(ItemKind::SlimeBlock, count, "Slime Block");
    let other = |count| named(ItemKind::SlimeBlock, count, "Another");
    let mut stacks = vec![ItemStack::Empty; 45];
    for (at, stack) in [
        (0, slime(60)),
        (1, other(3)),
        (2, slime(50)),
        (3, slime(64)),
        (4, ItemStack::new(ItemKind::Dirt, 7)),
        (9, slime(64)),
        (12, slime(17)),
        (13, other(9)),
        (20, slime(1)),
        (36, slime(40)),
        (44, slime(64)),
    ] {
        stacks[at] = stack;
    }
    let mut scene = Scene::new();
    scene.opens(2, MenuKind::Generic9x1, "Sell");
    scene.content(2, 6, stacks, ItemStack::new(ItemKind::Emerald, 2));
    let screen = scene.screen();
    scene.sent();
    let mut inventory = scene.inventory();
    let from: Vec<u16> = ShiftBatch::on(&screen, slot, None)
        .unwrap()
        .slots()
        .collect();

    let mut chained = Vec::new();
    for slot in &from {
        let (after, sure) = super::send::predict(
            &inventory,
            ScreenKind::Generic9x1,
            ClickKind::Shift,
            *slot,
            &PlayerAbilities::default(),
        )
        .unwrap();
        assert!(sure);
        let changed_slots = (0_u16..45)
            .filter(|at| {
                inventory.menu().slot(usize::from(*at)) != after.menu().slot(usize::from(*at))
            })
            .map(|at| {
                let now = after.menu().slot(usize::from(at)).unwrap();
                (at, HashedStack::from_item_stack(now))
            })
            .collect();
        chained.push(ServerboundContainerClick {
            container_id: 2,
            state_id: 6,
            slot_num: i16::try_from(*slot).unwrap(),
            button_num: 0,
            click_type: ClickType::QuickMove,
            changed_slots,
            carried_item: HashedStack::from_item_stack(&after.carried),
        });
        inventory = after;
    }
    batch(&mut scene, &screen, slot, None).unwrap();

    let sent = scene.sent();
    assert_eq!(moves(&sent), (from, true));
    let sent: Vec<Vec<u8>> = sent
        .iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::ContainerClick(click) => Some(bytes_of(click)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, chained.iter().map(bytes_of).collect::<Vec<_>>());
    assert_eq!(scene.inventory().menu().slots(), inventory.menu().slots());
}

/// A shift-click whose prediction compares the stack with an item past its
/// limit can't tell whether the server merges them: it goes out unsure,
/// and the server's correction reads `unclear`, never `rejected`.
#[test]
fn a_shift_click_compared_with_an_item_past_its_limit_is_unclear_when_corrected() {
    let mut scene = Scene::new();
    let screen = chest_of(
        &mut scene,
        &[
            (0, past_its_limit(ItemKind::Coal, 1)),
            (27, ItemStack::new(ItemKind::Coal, 10)),
        ],
    );
    scene.events();

    scene.click(&screen, ClickKind::Shift, 27).unwrap();
    scene.slot(2, 2, 27, ItemStack::new(ItemKind::Coal, 10));
    scene.stats();

    let fates: Vec<ClickFate> = scene
        .events()
        .into_iter()
        .filter_map(|event| match event {
            SessionEvent::Clicked(result) => Some(result.fate),
            _ => None,
        })
        .collect();
    assert_eq!(fates, [ClickFate::Unclear]);
}

/// An item past its limit has data no other read gives, so the click guard
/// refuses a click on it: the hook's read and the one at sending differ.
#[test]
fn a_click_on_an_item_past_its_limit_is_refused_as_its_slot_changed() {
    let mut scene = Scene::new();
    let screen = chest_of(&mut scene, &[(0, past_its_limit(ItemKind::Coal, 1))]);
    scene.sent();

    let clicked = scene.click(&screen, ClickKind::Left, 0);

    assert_eq!(clicked, Err(MenuError::Refused(MenuRefusal::SlotChanged)));
    assert_eq!(scene.sent(), []);
}
