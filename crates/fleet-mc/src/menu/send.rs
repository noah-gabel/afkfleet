//! What a script does in a screen or a sign editor, sent on the host
//! thread (Plan.md P16.9, P16.10; ADR-0036, M3, M7, M8, M16, R1;
//! ADR-0050, B5 to B7; ADR-0051).
//!
//! **An action goes out only after [`ClickGate::send`] allowed it at the
//! moment of sending**, against the screen as it is then, with the slots
//! azalea predicts it to change. Then, in the same job: one packet with
//! that prediction and the state the server last gave the window, the
//! statistics request right behind it (R1), and azalea's copy of the
//! inventory as predicted, as a vanilla client shows it.
//!
//! **The gate decides before anything is predicted** (Plan.md P17.20): a
//! copy of it is asked first, with the same screen, so an action it refuses
//! is refused in the gate's own order and never predicted, and a click it
//! lets out is on slots the screen has. A server may open another screen
//! between the hook and the host job; a click on a slot the new screen
//! lacks is then `screen_changed`, whatever its kind. And no prediction
//! runs for a slot azalea's copy of the screen lacks: azalea's prediction
//! of a shift-click reads the clicked slot back with an `unwrap`.
//!
//! **azalea's prediction is put right in three places** (azalea 0.17.0,
//! read at the pinned commit, `d8efbb83a8`; `pins` holds each against
//! azalea alone):
//! - a number key swaps with the hotbar slot it names; azalea reads the
//!   key as a slot of the screen;
//! - a right click on a stack leaves the half it didn't take; azalea
//!   leaves the whole stack;
//! - a stack emptied by a drop is empty; azalea leaves it at count 0.
//!
//! **A shift-click is predicted as vanilla moves it** (`quick`), on the
//! screens fleet-mc can follow exactly. On a result slot and on every other
//! screen it keeps azalea's prediction and goes out through
//! [`ClickGate::send_unsure`], so a correction of it reads `unclear`, never
//! `rejected` (ADR-0052). So does one whose prediction compared an item
//! with data that isn't its components' own, past a limit (`canon`).
//!
//! **The plan comes before the gate itself counts the action:** nothing is
//! pending and no barrier counted for an action that isn't sent, or the
//! gate's count would run one ahead of the server's replies.
//!
//! **A screen that shows no slot (a jukebox's, a lectern's) takes no
//! action.** fleet-core makes none for one (`Click::on` finds no slot there,
//! and a button, a trade and a name are each for kinds of their own), and
//! the gate doesn't know such a screen: its guard lets a button or a name
//! out onto any kind. One that came all the same is refused by the plan, as
//! `bad_value`.
//!
//! [`ClickGate::send`]: fleet_core::script::menu::ClickGate::send
//! [`ClickGate::send_unsure`]: fleet_core::script::menu::ClickGate::send_unsure

use azalea::client_inventory::ClientsideCloseContainerEvent;
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::PlayerAbilities;
use azalea::entity::inventory::Inventory;
use azalea::inventory::Menu;
use azalea::inventory::operations::{
    ClickOperation, PickupClick, QuickMoveClick, SwapClick, ThrowClick,
};
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::Packet as _;
use azalea::protocol::packets::game::s_client_command::{
    Action as ClientCommand, ServerboundClientCommand,
};
use azalea::protocol::packets::game::s_container_click::HashedStack;
use azalea::protocol::packets::game::{
    ServerboundContainerButtonClick, ServerboundContainerClick, ServerboundContainerClose,
    ServerboundGamePacket, ServerboundRenameItem, ServerboundSelectTrade, ServerboundSignUpdate,
};
use azalea::registry::item::ItemStack;
use azalea::{BlockPos, Client};
use fleet_core::mc::{MenuCommand, MenuError, SessionError};
use fleet_core::script::menu::{
    ClickKind, MenuAction, MenuRefusal, Screen, ScreenId, ScreenKind, SignAnswer, SignEditor,
    SignSide, StateId,
};
use tracing::debug;

use super::{Menus, Open, quick, read};
use crate::events::MenuReport;

/// Carries `command` out on the host thread, or says why not.
///
/// # Errors
/// As [`SessionHandle::menu`](fleet_core::mc::SessionHandle::menu) says.
pub(crate) fn command(client: &Client, command: MenuCommand) -> Result<(), MenuError> {
    perform(&mut client.ecs.write(), client.entity, command)
}

/// [`command`] for `bot` in `world`.
pub(super) fn perform(
    world: &mut World,
    bot: Entity,
    command: MenuCommand,
) -> Result<(), MenuError> {
    if world.get::<Menus>(bot).is_none() || world.get::<Inventory>(bot).is_none() {
        return Err(SessionError::NotInWorld.into());
    }
    match command {
        MenuCommand::Act(action) => act(world, bot, &action),
        MenuCommand::Close(seen) => close(world, bot, seen),
        MenuCommand::OpenInventory => open_inventory(world, bot),
        MenuCommand::AnswerSign { editor, answer } => answer_sign(world, bot, &editor, answer),
    }
}

/// What an action sends and what azalea's copy becomes.
struct Planned {
    packet: ServerboundGamePacket,
    /// azalea's copy of the inventory as predicted; `None` when nothing
    /// is predicted.
    after: Option<Inventory>,
    /// The slots the prediction changes.
    predicted: Vec<u16>,
    /// Whether the prediction is what the server does when the action goes
    /// through; when it may not be, a correction of it is `unclear`.
    sure: bool,
}

/// An action onto the open screen: guarded, sent with its barrier, and
/// azalea's copy updated as predicted.
fn act(world: &mut World, bot: Entity, action: &MenuAction) -> Result<(), MenuError> {
    let abilities = world
        .get::<PlayerAbilities>(bot)
        .cloned()
        .unwrap_or_default();
    let menus = world.get::<Menus>(bot).ok_or(SessionError::NotInWorld)?;
    let inventory = world
        .get::<Inventory>(bot)
        .ok_or(SessionError::NotInWorld)?;
    // The fate before it is the actor's to read first: no more than one is
    // ever unread (ADR-0051).
    if menus.reports.fate_unread() {
        return Err(MenuRefusal::ClickPending.into());
    }
    let now = read::screen(menus, inventory);
    let at = menus.now();
    // The gate decides first, on a copy of itself and with the screen as it
    // is now, in its own order of refusals: nothing is predicted for an
    // action it refuses, and a click it lets out is on slots the screen has.
    // Its refusals depend on its state, the action and the screen alone, so
    // the gate itself lets out below what its copy let out here.
    menus.gate.clone().send(action, now.as_ref(), &[], at)?;
    // Then the plan, before the gate itself counts anything: every refusal
    // after the gate's `send` would leave an action pending and a barrier
    // counted that never went out. Its copy let the action out, so a screen
    // is open; `NoMenu` is what the copy says of none.
    let screen = now.as_ref().ok_or(MenuRefusal::NoMenu)?;
    let planned = plan(action, screen, inventory, &abilities)?;
    let gate = &mut world
        .get_mut::<Menus>(bot)
        .ok_or(SessionError::NotInWorld)?
        .into_inner()
        .gate;
    if planned.sure {
        gate.send(action, Some(screen), &planned.predicted, at)?;
    } else {
        gate.send_unsure(action, Some(screen), &planned.predicted, at)?;
    }
    debug!(kind = action_kind(action), slot = ?action.slot(), "an action onto the screen");
    world.trigger(SendGamePacketEvent::new(bot, planned.packet));
    world.trigger(SendGamePacketEvent::new(bot, barrier()));
    if let Some(after) = planned.after
        && let Some(mut inventory) = world.get_mut::<Inventory>(bot)
    {
        *inventory = after;
    }
    Ok(())
}

/// The statistics request behind every action and every close, which the
/// server answers after everything before it (ADR-0036, R1).
pub(super) fn barrier() -> ServerboundClientCommand {
    ServerboundClientCommand {
        action: ClientCommand::RequestStats,
    }
}

/// The action's kind, for the log.
const fn action_kind(action: &MenuAction) -> &'static str {
    match action {
        MenuAction::Click(click) => click.kind().as_str(),
        MenuAction::Button(_) => "button",
        MenuAction::Trade(_) => "trade",
        MenuAction::Rename(_) => "rename",
    }
}

/// What `action` sends onto `screen`, and for a click, azalea's copy as
/// predicted.
///
/// A screen that shows no slot (a jukebox's, a lectern's) takes no action:
/// [`MenuRefusal::BadValue`], what the hook reads of a screen of the wrong
/// kind for what was asked. azalea's copy of it isn't laid out as the
/// server's, and the gate doesn't know it: its guard lets a button or a
/// name out onto a screen of any kind. None comes today, since fleet-core
/// makes none for such a screen: `Click::on` finds no slot there, and a
/// button, a trade and a name are each for kinds of their own.
fn plan(
    action: &MenuAction,
    screen: &Screen,
    inventory: &Inventory,
    abilities: &PlayerAbilities,
) -> Result<Planned, MenuRefusal> {
    if !screen.kind().shows_slots() {
        return Err(MenuRefusal::BadValue);
    }
    let window = screen.id().window().get();
    Ok(match action {
        MenuAction::Click(click) => {
            let operation = operation(click.kind(), click.slot());
            // The gate's copy let the click out, so `screen` has the slots
            // it touches; azalea's copy has as many slots as fleet-core counts
            // for every screen that shows them (`menu`'s tests), so this
            // refuses only a click the two counted apart.
            let (after, sure) = predict(
                inventory,
                screen.kind(),
                click.kind(),
                click.slot(),
                abilities,
            )
            .ok_or(MenuRefusal::BadValue)?;
            let changed = changed(inventory.menu(), after.menu());
            let packet = ServerboundContainerClick {
                container_id: window,
                state_id: screen.state().get(),
                slot_num: i16::try_from(click.slot()).map_err(|_| MenuRefusal::BadValue)?,
                button_num: operation.button_num(),
                click_type: operation.click_type(),
                changed_slots: changed
                    .iter()
                    .map(|(slot, stack)| (*slot, HashedStack::from_item_stack(stack)))
                    .collect(),
                carried_item: HashedStack::from_item_stack(&after.carried),
            };
            Planned {
                packet: packet.into_variant(),
                predicted: changed.into_iter().map(|(slot, _)| slot).collect(),
                after: Some(after),
                sure,
            }
        }
        MenuAction::Button(press) => Planned {
            packet: ServerboundContainerButtonClick {
                container_id: window,
                button_id: u32::from(press.button()),
            }
            .into_variant(),
            after: None,
            predicted: Vec::new(),
            sure: true,
        },
        MenuAction::Trade(choice) => Planned {
            packet: ServerboundSelectTrade {
                item: u32::from(choice.index()),
            }
            .into_variant(),
            after: None,
            predicted: Vec::new(),
            sure: true,
        },
        MenuAction::Rename(rename) => Planned {
            packet: ServerboundRenameItem {
                name: rename.name().as_str().to_owned(),
            }
            .into_variant(),
            after: None,
            predicted: Vec::new(),
            sure: true,
        },
    })
}

/// azalea's operation for a click of `kind` on `slot`, as a vanilla
/// client sends it.
pub(super) fn operation(kind: ClickKind, slot: u16) -> ClickOperation {
    match kind {
        ClickKind::Left => PickupClick::Left { slot: Some(slot) }.into(),
        ClickKind::Right => PickupClick::Right { slot: Some(slot) }.into(),
        ClickKind::Shift => QuickMoveClick::Left { slot }.into(),
        ClickKind::NumberKey(key) => SwapClick {
            source_slot: slot,
            target_slot: key.get(),
        }
        .into(),
        ClickKind::Drop => ThrowClick::Single { slot }.into(),
        ClickKind::DropStack => ThrowClick::All { slot }.into(),
    }
}

/// The prediction of a click of `kind` on `slot` of a `screen` screen, on
/// a copy of `inventory`: azalea's, put right where it's wrong, and a
/// shift-click as vanilla moves it (see the module docs). The `bool` says
/// whether it's sure: a shift-click fleet-mc can't follow exactly keeps
/// azalea's prediction, which may not be what the server does, and one that
/// compared an item past a limit may have merged where it didn't.
///
/// `None`, and nothing predicted, when azalea's copy of the open screen
/// lacks the slot, or for a number key the hotbar slot it names, whatever
/// the click's kind: azalea's prediction of a shift-click reads the clicked
/// slot back with an `unwrap` (`Inventory::simulate_click`).
pub(super) fn predict(
    inventory: &Inventory,
    screen: ScreenKind,
    kind: ClickKind,
    slot: u16,
    abilities: &PlayerAbilities,
) -> Option<(Inventory, bool)> {
    let index = usize::from(slot);
    let menu = inventory.menu();
    menu.slot(index)?;
    let hotbar = match kind {
        ClickKind::NumberKey(key) => {
            let hotbar = menu.hotbar_slots_range().start() + usize::from(key.get());
            menu.slot(hotbar)?;
            Some(hotbar)
        }
        _ => None,
    };
    let mut after = inventory.clone();
    if let Some(hotbar) = hotbar {
        swap(after.menu_mut(), index, hotbar);
        return Some((after, true));
    }
    if kind == ClickKind::Shift
        && let Some(sure) = quick::quick_move(screen, after.menu_mut(), index)
    {
        return Some((after, sure));
    }
    after.simulate_click(&operation(kind, slot), abilities);
    if kind == ClickKind::Right {
        leave_the_other_half(inventory, &mut after, index);
    }
    for at in 0..after.menu().len() {
        if let Some(stack) = after.menu_mut().slot_mut(at) {
            empty_at_zero(stack);
        }
    }
    empty_at_zero(&mut after.carried);
    Some((after, kind != ClickKind::Shift))
}

/// Swaps two slots of `menu`, as a number key swaps a slot with the hotbar.
fn swap(menu: &mut Menu, one: usize, other: usize) {
    let (Some(first), Some(second)) = (menu.slot(one).cloned(), menu.slot(other).cloned()) else {
        return;
    };
    if let Some(slot) = menu.slot_mut(one) {
        *slot = second;
    }
    if let Some(slot) = menu.slot_mut(other) {
        *slot = first;
    }
}

/// A right click on a stack with an empty cursor takes half of it, and the
/// other half stays; azalea predicts the cursor and leaves the slot whole.
fn leave_the_other_half(before: &Inventory, after: &mut Inventory, index: usize) {
    if before.carried.is_present() || after.menu().slot(index) != before.menu().slot(index) {
        return;
    }
    let (Some(ItemStack::Present(was)), ItemStack::Present(taken)) =
        (before.menu().slot(index), &after.carried)
    else {
        return;
    };
    let left = was.count.saturating_sub(taken.count);
    let remaining = if left > 0 {
        let mut kept = was.clone();
        kept.count = left;
        ItemStack::Present(kept)
    } else {
        ItemStack::Empty
    };
    if let Some(slot) = after.menu_mut().slot_mut(index) {
        *slot = remaining;
    }
}

/// A stack with nothing left in it is empty.
fn empty_at_zero(stack: &mut ItemStack) {
    if stack.as_present().is_some_and(|data| data.count <= 0) {
        *stack = ItemStack::Empty;
    }
}

/// The slots `after` changed from `before`, with what each holds now.
fn changed(before: &Menu, after: &Menu) -> Vec<(u16, ItemStack)> {
    before
        .slots()
        .into_iter()
        .zip(after.slots())
        .enumerate()
        .filter(|(_, (was, now))| was != now)
        .filter_map(|(at, (_, now))| Some((u16::try_from(at).ok()?, now)))
        .collect()
}

/// The bot closes `seen`, as Esc does: guarded by its screen, with the
/// barrier behind it, never a fate of its own, and an action pending on it
/// is `replaced`. Until the barrier's reply, a screen the server opens is
/// closed too (`super::close_too`; ADR-0036, R1).
fn close(world: &mut World, bot: Entity, seen: ScreenId) -> Result<(), MenuError> {
    {
        let mut menus = world
            .get_mut::<Menus>(bot)
            .ok_or(SessionError::NotInWorld)?;
        menus.gate.send_close(seen)?;
        menus.screen = None;
        menus.reports.menu(MenuReport::Closed(seen));
    }
    // The close for the window the hook saw (0 for the inventory) and the
    // barrier behind it, then azalea's copy closed as the client closes it.
    world.trigger(SendGamePacketEvent::new(
        bot,
        ServerboundContainerClose {
            container_id: seen.window().get(),
        },
    ));
    world.trigger(SendGamePacketEvent::new(bot, barrier()));
    world.trigger(ClientsideCloseContainerEvent { entity: bot });
    // azalea's close copied the bot's slots back as the last frame put them
    // right, and no packet has come since: they're no longer kept.
    if let Some(mut menus) = world.get_mut::<Menus>(bot) {
        menus.kept = None;
    }
    Ok(())
}

/// The bot opens its own inventory, as E does: nothing goes to the server.
fn open_inventory(world: &mut World, bot: Entity) -> Result<(), MenuError> {
    {
        let mut menus = world
            .get_mut::<Menus>(bot)
            .ok_or(SessionError::NotInWorld)?;
        let id = menus.gate.open_inventory()?;
        menus.desk.ended();
        menus.screen = Some(Open {
            id,
            kind: ScreenKind::Inventory,
            title: String::new(),
            state: StateId::new(0),
            offers: Vec::new(),
        });
        menus.reports.menu(MenuReport::Opened(id));
    }
    // As any screen does (ADR-0036, M8).
    super::let_go_now(world, bot);
    Ok(())
}

/// Answers the sign editor the hook saw, through the desk alone.
fn answer_sign(
    world: &mut World,
    bot: Entity,
    seen: &SignEditor,
    answer: SignAnswer,
) -> Result<(), MenuError> {
    let update = world
        .get_mut::<Menus>(bot)
        .ok_or(SessionError::NotInWorld)?
        .desk
        .answer(seen, answer)?;
    let at = update.at();
    let packet = ServerboundSignUpdate {
        pos: BlockPos::new(at.x, at.y, at.z),
        lines: update.lines().map(str::to_owned),
        slot: match update.side() {
            SignSide::Front => SignTextSlot::Front,
            SignSide::Back => SignTextSlot::Back,
        },
    };
    debug!(cancelled = update.cancelled(), "a sign answered");
    world.trigger(SendGamePacketEvent::new(bot, packet));
    Ok(())
}
