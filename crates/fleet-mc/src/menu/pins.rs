//! azalea 0.17.0's gaps that `menu` puts right, each pinned against azalea
//! alone (Plan.md P17.16): its prediction of a click on its own
//! `Inventory`, its packet handlers through `process_packet` with no plugin
//! of fleet-mc's. A test here fails when azalea closes its gap; then the
//! correction `menu` or `send` makes for it can go.

use std::io::Cursor;

use azalea::FormattedText;
use azalea::app::App;
use azalea::buf::{AzBuf as _, Ctx};
use azalea::client_inventory::InventoryPlugin;
use azalea::ecs::entity::Entity;
use azalea::entity::inventory::Inventory;
use azalea::entity::{LocalEntity, PlayerAbilities};
use azalea::inventory::Menu;
use azalea::inventory::operations::{
    ClickOperation, PickupClick, QuickMoveClick, SwapClick, ThrowClick,
};
use azalea::packet::game::process_packet;
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::game::{
    ClientboundContainerClose, ClientboundContainerSetContent, ClientboundContainerSetSlot,
    ClientboundGamePacket, ClientboundOpenScreen, ClientboundOpenSignEditor,
    ClientboundSetCursorItem, ClientboundSetPlayerInventory,
};
use azalea::registry::builtin::{ItemKind, MenuKind};
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::registry::item::{ItemStack, ItemStackData};

/// A chest of three rows open in window 1 whose slots hold `items`.
fn chest(items: &[(usize, ItemKind, i32)]) -> Inventory {
    let mut menu = Menu::from_kind(MenuKind::Generic9x3);
    for (slot, item, count) in items {
        *menu.slot_mut(*slot).unwrap() = ItemStack::new(*item, *count);
    }
    Inventory {
        id: 1,
        container_menu: Some(Box::new(menu)),
        ..Inventory::default()
    }
}

/// azalea's own prediction of `operation` on `inventory`.
fn clicked(mut inventory: Inventory, operation: impl Into<ClickOperation>) -> Inventory {
    inventory.simulate_click(&operation.into(), &PlayerAbilities::default());
    inventory
}

fn at(inventory: &Inventory, slot: usize) -> ItemStack {
    inventory.menu().slot(slot).unwrap().clone()
}

/// A bot with azalea's inventory plugin and nothing of fleet-mc's.
fn azalea_alone() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(InventoryPlugin);
    let bot = app
        .world_mut()
        .spawn((
            LocalEntity,
            Inventory::default(),
            PlayerAbilities::default(),
        ))
        .id();
    app.update();
    (app, bot)
}

/// azalea's handler reads `packet`, as in a session.
fn reads(app: &mut App, bot: Entity, packet: &ClientboundGamePacket) -> Inventory {
    process_packet(app.world_mut(), bot, packet);
    app.update();
    app.world().get::<Inventory>(bot).unwrap().clone()
}

/// A chest of three rows opens in window 1.
fn opens_a_chest(app: &mut App, bot: Entity) {
    reads(
        app,
        bot,
        &ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: 1,
            menu_type: MenuKind::Generic9x3,
            title: FormattedText::from("Chest"),
        }),
    );
}

fn slot_packet(window: i32, state: u32, slot: u16, item: ItemStack) -> ClientboundGamePacket {
    ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
        container_id: window,
        state_id: state,
        slot,
        item_stack: item,
    })
}

// --- Its prediction (`send`'s module docs) ---

/// A number key swaps the slot with the hotbar slot it names; azalea reads
/// the key as a slot of the screen.
#[test]
fn azalea_reads_a_number_key_as_a_slot_of_the_screen() {
    let before = chest(&[
        (0, ItemKind::Diamond, 5),
        (1, ItemKind::Emerald, 3),
        (55, ItemKind::Cobblestone, 64),
    ]);

    let after = clicked(
        before,
        SwapClick {
            source_slot: 0,
            target_slot: 1,
        },
    );

    // Vanilla swaps the diamonds with the hotbar's second slot, 55.
    assert_eq!(at(&after, 0), ItemStack::new(ItemKind::Emerald, 3));
    assert_eq!(at(&after, 1), ItemStack::new(ItemKind::Diamond, 5));
    assert_eq!(at(&after, 55), ItemStack::new(ItemKind::Cobblestone, 64));
}

/// A right click on a stack with an empty cursor takes half of it and
/// leaves the other half; azalea leaves the whole stack.
#[test]
fn azalea_leaves_a_right_clicked_stack_whole() {
    let before = chest(&[(0, ItemKind::Diamond, 5)]);

    let after = clicked(before, PickupClick::Right { slot: Some(0) });

    assert_eq!(after.carried, ItemStack::new(ItemKind::Diamond, 3));
    // Vanilla leaves the other half, 2.
    assert_eq!(at(&after, 0), ItemStack::new(ItemKind::Diamond, 5));
}

/// A stack a drop empties is empty; azalea leaves it at count 0.
#[test]
fn azalea_leaves_a_stack_a_drop_emptied_at_count_0() {
    let before = chest(&[(0, ItemKind::Diamond, 1)]);

    let after = clicked(before, ThrowClick::Single { slot: 0 });

    // Vanilla leaves it empty.
    assert_eq!(
        at(&after, 0),
        ItemStack::Present(ItemStackData::new(ItemKind::Diamond, 0))
    );
}

/// A shift-click from a chest merges onto the bot's stack of the same item
/// and goes through the bot's slots last first (`quick`'s module docs);
/// azalea puts the stack it merges in place of the one it joins, and goes
/// first first.
#[test]
fn azalea_puts_a_shift_clicked_stack_in_place_of_the_one_it_joins() {
    let before = chest(&[(0, ItemKind::Dirt, 32), (27, ItemKind::Dirt, 40)]);

    let after = clicked(before, QuickMoveClick::Left { slot: 0 });

    assert_eq!(at(&after, 0), ItemStack::Empty);
    // Vanilla leaves 64 there and the other 8 in the bot's last slot, 62.
    assert_eq!(at(&after, 27), ItemStack::new(ItemKind::Dirt, 32));
    assert_eq!(at(&after, 62), ItemStack::Empty);
}

// --- Its handlers (`menu`'s module docs) ---

/// Each window keeps its own state, from its content and its slots; azalea
/// keeps one for every window, from a slot of the open one alone.
#[test]
fn azalea_keeps_one_state_for_every_window_from_a_slot_alone() {
    let (mut app, bot) = azalea_alone();
    let window_0 = reads(&mut app, bot, &slot_packet(0, 4, 9, ItemStack::Empty));
    opens_a_chest(&mut app, bot);

    let content = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 1,
            state_id: 7,
            items: vec![ItemStack::Empty; 63],
            carried_item: ItemStack::Empty,
        }),
    );
    let slot = reads(&mut app, bot, &slot_packet(1, 9, 0, ItemStack::Empty));

    assert_eq!(window_0.state_id, 4);
    // Vanilla gives the chest the content's state, 7, and window 0 keeps 4.
    assert_eq!(content.state_id, 4);
    assert_eq!(slot.state_id, 9);
}

/// The cursor a whole content or `SetCursorItem` carries is the cursor;
/// azalea drops both.
#[test]
fn azalea_drops_the_cursor_the_server_sets() {
    let (mut app, bot) = azalea_alone();
    opens_a_chest(&mut app, bot);

    let content = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 1,
            state_id: 1,
            items: vec![ItemStack::Empty; 63],
            carried_item: ItemStack::new(ItemKind::Diamond, 1),
        }),
    );
    let cursor = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::SetCursorItem(ClientboundSetCursorItem {
            contents: ItemStack::new(ItemKind::Emerald, 2),
        }),
    );

    // Vanilla's cursor is the content's, then `SetCursorItem`'s.
    assert_eq!(content.carried, ItemStack::Empty);
    assert_eq!(cursor.carried, ItemStack::Empty);
}

/// `SetPlayerInventory` sets a slot of the bot's inventory; azalea drops it.
#[test]
fn azalea_drops_a_slot_of_the_bots_inventory_the_server_sets() {
    let (mut app, bot) = azalea_alone();

    let after = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::SetPlayerInventory(ClientboundSetPlayerInventory {
            slot: 9,
            contents: ItemStack::new(ItemKind::Dirt, 3),
        }),
    );

    // Vanilla puts it into window 0's slot 9.
    assert_eq!(after.inventory_menu.slot(9_usize), Some(&ItemStack::Empty));
}

/// A hotbar slot of window 0 shows in the open screen too; azalea puts it
/// into window 0 alone.
#[test]
fn azalea_leaves_window_0s_hotbar_out_of_the_open_screen() {
    let (mut app, bot) = azalea_alone();
    opens_a_chest(&mut app, bot);

    let after = reads(
        &mut app,
        bot,
        &slot_packet(0, 2, 36, ItemStack::new(ItemKind::Dirt, 3)),
    );

    assert_eq!(
        after.inventory_menu.slot(36_usize),
        Some(&ItemStack::new(ItemKind::Dirt, 3))
    );
    // Vanilla shows it in the chest's first hotbar slot, 54, too.
    assert_eq!(
        after.container_menu.as_ref().unwrap().slot(54_usize),
        Some(&ItemStack::Empty)
    );
}

/// azalea lays a lectern's screen out as its book and the bot's 36 slots,
/// where a vanilla 26.4.1 server's window has the book alone (Plan.md
/// P17.20): the server's whole content leaves azalea's copy of the bot's
/// slots as the opening made them, empty, and azalea's close copies that
/// copy into window 0.
#[test]
fn azalea_lays_a_lecterns_screen_out_with_the_bots_slots_and_its_close_copies_them() {
    let (mut app, bot) = azalea_alone();
    let mut window_0 = vec![ItemStack::Empty; 46];
    if let Some(hotbar) = window_0.get_mut(36) {
        *hotbar = ItemStack::new(ItemKind::Dirt, 5);
    }
    reads(
        &mut app,
        bot,
        &ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 0,
            state_id: 1,
            items: window_0,
            carried_item: ItemStack::Empty,
        }),
    );
    reads(
        &mut app,
        bot,
        &ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: 1,
            menu_type: MenuKind::Lectern,
            title: FormattedText::from("Lectern"),
        }),
    );

    let open = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 1,
            state_id: 1,
            items: vec![ItemStack::new(ItemKind::WrittenBook, 1)],
            carried_item: ItemStack::Empty,
        }),
    );
    let closed = reads(
        &mut app,
        bot,
        &ClientboundGamePacket::ContainerClose(ClientboundContainerClose { container_id: 1 }),
    );

    let menu = open.container_menu.as_ref().unwrap();
    assert_eq!(menu.len(), 37);
    assert_eq!(*menu.player_slots_range().start(), 1);
    assert_eq!(
        menu.slot(0_usize),
        Some(&ItemStack::new(ItemKind::WrittenBook, 1))
    );
    assert_eq!(
        menu.slot(28_usize),
        Some(&ItemStack::Empty),
        "its first hotbar slot"
    );
    // Vanilla's client never had a copy: the dirt stays in its hand.
    assert_eq!(
        closed.inventory_menu.slot(36_usize),
        Some(&ItemStack::Empty)
    );
}

// --- Its packets ---

/// A sign editor's side is one varint, 0 the back and 1 the front, and a
/// vanilla server sends no other; azalea reads any other as the back.
#[test]
fn azalea_reads_a_sign_editors_side_other_than_0_or_1_as_the_back() {
    // The sign at (3, 64, -2), then the side.
    let bytes = [0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xE0, 0x40, 0x02];

    let read = ClientboundOpenSignEditor::azalea_read(
        Ctx::new(&*VANILLA_REGISTRIES),
        &mut Cursor::new(&bytes[..]),
    );

    assert_eq!(read.unwrap().slot, SignTextSlot::Back);
}
