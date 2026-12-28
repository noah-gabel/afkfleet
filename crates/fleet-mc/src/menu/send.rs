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
//! read at the pinned commit, `b6c40c3734`; `pins` holds each against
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
//! **A batch of shift-clicks** (`menu.shift_click_all`; ADR-0058) is one
//! action of several quick-moves, each predicted on the screen the one
//! before it left (a group of them on one copy of azalea's), each with the
//! slots it changes and the window's state, and one barrier after the last.
//! **Its first group goes out in the job that lets it out,** onto the screen
//! the gate just compared with what the hook saw, as a click does. That is
//! all of a batch that fits one group, and its barrier goes right behind it:
//! the gate counted it when it let the batch out. What's left of any other
//! is kept on the bot (`Menus::batch`) and goes out a group a game tick
//! ([`pace`]), never sooner than a tick after the group before: azalea may
//! run a tick sooner than that. Each move of a later group is read again on
//! azalea's copy as it is then, and goes out only if its slot still holds an
//! item like the clicked stack, whatever its count. The gate owes such a
//! batch's barrier until its last move, and no group goes out unless it
//! does. Every way a screen ends ends the batch with its barrier
//! (`super::Menus::end_batch`); the bot's own close sends it before the
//! close.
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
use std::collections::VecDeque;

use azalea::registry::item::ItemStack;
use azalea::{BlockPos, Client};
use chrono::{DateTime, Utc};
use core::time::Duration;
use fleet_core::mc::{MenuCommand, MenuError, SessionError};
use fleet_core::script::menu::{
    ClickKind, Item, MenuAction, MenuRefusal, Screen, ScreenId, ScreenKind, ShiftBatch, SignAnswer,
    SignEditor, SignSide, StateId,
};
use fleet_core::time;
use tracing::{debug, warn};

use super::quick::{self, Datas};
use super::{Menus, Open, read};
use crate::actions::in_game;
use crate::events::MenuReport;

/// A game tick: no two groups of one batch's moves go out closer than this
/// (ADR-0058, S4). What keeps a batch from the action before it is that
/// action's fate and the click limit, as for a click.
const GROUP_INTERVAL: Duration = Duration::from_millis(50);

/// Carries `command` out on the host thread, or says why not.
///
/// # Errors
/// As [`SessionHandle::menu`](fleet_core::mc::SessionHandle::menu) says.
pub(crate) fn command(client: &Client, command: MenuCommand) -> Result<(), MenuError> {
    perform(&mut client.ecs.write(), client.entity, command)
}

/// [`command`] for `bot` in `world`.
pub(crate) fn perform(
    world: &mut World,
    bot: Entity,
    command: MenuCommand,
) -> Result<(), MenuError> {
    // Every one of them has azalea send a packet, a sign's text and an item's
    // name among them (Plan.md P18.33).
    in_game(world, bot, "menu")?;
    // Between a configuration and the next login only the bot's own inventory
    // could open, and each click and close in it has a barrier behind it, which
    // a proxy may drop there: it would leave every later reply of the game one
    // behind (Plan.md P18.36).
    let is_placed = (world.get::<Menus>(bot)).is_some_and(|menus| !menus.login_due());
    if !is_placed || world.get::<Inventory>(bot).is_none() {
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
    /// Its packets: one, or a batch's moves.
    packets: Vec<ServerboundGamePacket>,
    /// azalea's copy of the inventory as predicted; `None` when nothing
    /// is predicted.
    after: Option<Inventory>,
    /// The slots the prediction changes, for the gate: a batch names none.
    predicted: Vec<u16>,
    /// The slots of the screen the prediction changes.
    changed: Vec<usize>,
    /// Whether the prediction is what the server does when the action goes
    /// through; when it may not be, a correction of it is `unclear`.
    sure: bool,
    /// What's left of a batch of several groups, kept for the ticks to come.
    left: Option<Box<Paced>>,
}

/// What's left of a batch of shift-clicks of several groups after its first,
/// kept on the bot: a group goes out a game tick, and the batch's barrier
/// after the last (ADR-0058, S4, S5). It holds fewer than
/// [`ShiftBatch::MAX_MOVES`] slots and loses at least one each group.
#[derive(Debug, Clone)]
pub(super) struct Paced {
    /// The screen it's on.
    screen: ScreenId,
    /// What the hook saw in the clicked slot: a move goes out only onto a
    /// slot that still holds an item like it.
    clicked: Item,
    /// The slots still to move, in order.
    left: VecDeque<u16>,
    /// How many moves a group takes.
    per_tick: usize,
    /// When the group before went out, on the menus' clock.
    last: DateTime<Utc>,
    /// Whether every move sent so far was predicted as the server does it.
    pub(super) sure: bool,
}

/// Where a group of a batch's moves goes.
#[derive(Debug, Clone, Copy)]
struct Onto {
    kind: ScreenKind,
    /// The window, as the packets name it.
    window: i32,
    /// The state the server last gave it, which every move of the group
    /// carries (ADR-0058, S3).
    state: StateId,
}

/// A group of a batch's moves.
struct Group {
    /// A quick-move each.
    packets: Vec<ServerboundGamePacket>,
    /// azalea's copy as the last move left it; `None` when no move went.
    after: Option<Inventory>,
    /// The slots of the screen the moves changed.
    changed: Vec<usize>,
    /// Whether every move was predicted as the server does it.
    sure: bool,
}

/// What a game tick of a batch spread over ticks sends: its next group, and
/// its barrier after its last move; and azalea's copy after it.
pub(super) struct Tick {
    /// The packets, in order.
    pub(super) packets: Vec<ServerboundGamePacket>,
    /// azalea's copy as predicted; `None` when no move went.
    pub(super) after: Option<Inventory>,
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
    let planned = plan(action, screen, inventory, &abilities, at)?;
    let menus = world
        .get_mut::<Menus>(bot)
        .ok_or(SessionError::NotInWorld)?
        .into_inner();
    if planned.sure {
        menus
            .gate
            .send(action, Some(screen), &planned.predicted, at)?;
    } else {
        menus
            .gate
            .send_unsure(action, Some(screen), &planned.predicted, at)?;
    }
    // The gate counted the barrier with the action, and nothing else is
    // counted until it's sent below; or it owes the one of a batch of
    // several groups until the last of them (`pace`).
    let barrier_behind = !menus.gate.owes_batch_barrier();
    menus.own.predicted(screen.kind(), &planned.changed);
    menus.batch = planned.left;
    debug!(
        kind = action_kind(action),
        slot = ?action.slot(),
        packets = planned.packets.len(),
        "an action onto the screen"
    );
    for packet in planned.packets {
        world.trigger(SendGamePacketEvent::new(bot, packet));
    }
    if barrier_behind {
        world.trigger(SendGamePacketEvent::new(bot, barrier()));
    }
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

/// The action's kind, for the log: a batch's is the function a script
/// calls for it.
const fn action_kind(action: &MenuAction) -> &'static str {
    match action {
        MenuAction::Click(click) => click.kind().as_str(),
        MenuAction::Button(_) => "button",
        MenuAction::Trade(_) => "trade",
        MenuAction::Rename(_) => "rename",
        MenuAction::ShiftBatch(_) => "shift_click_all",
    }
}

/// What `action` sends onto `screen` now, at `at`, and for a click or a
/// batch, azalea's copy as predicted.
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
    at: DateTime<Utc>,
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
                changed_slots: hashed(after.menu(), &changed).collect(),
                carried_item: HashedStack::from_item_stack(&after.carried),
            };
            Planned {
                packets: vec![packet.into_variant()],
                predicted: (changed.iter())
                    .filter_map(|slot| u16::try_from(*slot).ok())
                    .collect(),
                changed,
                after: Some(after),
                sure,
                left: None,
            }
        }
        MenuAction::Button(press) => one(ServerboundContainerButtonClick {
            container_id: window,
            button_id: u32::from(press.button()),
        }
        .into_variant()),
        MenuAction::Trade(choice) => one(ServerboundSelectTrade {
            item: u32::from(choice.index()),
        }
        .into_variant()),
        MenuAction::Rename(rename) => one(ServerboundRenameItem {
            name: rename.name().as_str().to_owned(),
        }
        .into_variant()),
        MenuAction::ShiftBatch(batch) => plan_batch(batch, screen, inventory, at)?,
    })
}

/// One packet that predicts nothing, with its barrier behind it.
fn one(packet: ServerboundGamePacket) -> Planned {
    Planned {
        packets: vec![packet],
        after: None,
        predicted: Vec::new(),
        changed: Vec::new(),
        sure: true,
        left: None,
    }
}

/// A batch onto `screen` at `at`: its first group now, each move predicted
/// on the last, and what's left of one of several groups kept for the ticks
/// to come (ADR-0058, S3, S4). The gate counts every slot of the screen as
/// predicted, so the plan names none.
///
/// [`MenuRefusal::BadValue`] when azalea's copy lacks the clicked slot or
/// nothing would go out, as for a click the two count apart.
fn plan_batch(
    batch: &ShiftBatch,
    screen: &Screen,
    inventory: &Inventory,
    at: DateTime<Utc>,
) -> Result<Planned, MenuRefusal> {
    inventory
        .menu()
        .slot(usize::from(batch.slot()))
        .ok_or(MenuRefusal::BadValue)?;
    let mut left: VecDeque<u16> = batch.slots().collect();
    let onto = Onto {
        kind: screen.kind(),
        window: screen.id().window().get(),
        state: screen.state(),
    };
    let group = group(inventory, onto, &mut left, batch.clicked(), batch.group());
    if group.packets.is_empty() {
        return Err(MenuRefusal::BadValue);
    }
    // As the gate tells the two apart: it owes the barrier of a batch of
    // several groups. Were nothing left of one, a game tick would send the
    // barrier alone.
    let left = (!batch.fits_one_group()).then(|| {
        Box::new(Paced {
            screen: screen.id(),
            clicked: batch.clicked().clone(),
            left,
            per_tick: batch.group(),
            last: at,
            sure: group.sure,
        })
    });
    Ok(Planned {
        packets: group.packets,
        after: group.after,
        predicted: Vec::new(),
        changed: group.changed,
        sure: group.sure,
        left,
    })
}

/// Up to `most` of a batch's moves from the front of `left`, each its own
/// quick-move with the slots it changes (ADR-0058, S3, S5). The group is
/// predicted on one copy of azalea's, which each move changes in place, so
/// each is predicted on what the one before it left; and the slots' data is
/// made once for all of them, from one read's budget. A slot that no longer
/// holds an item like `clicked` is passed over and takes none of the
/// group's moves. Every screen that takes a batch is one `quick` follows
/// from every slot (`menu`'s tests), so none goes out on azalea's own
/// prediction.
fn group(
    inventory: &Inventory,
    onto: Onto,
    left: &mut VecDeque<u16>,
    clicked: &Item,
    most: usize,
) -> Group {
    let mut after = inventory.clone();
    let carried = HashedStack::from_item_stack(&after.carried);
    let mut datas = Datas::new(after.menu());
    let mut packets = Vec::new();
    let mut changed = Vec::new();
    let mut sure = true;
    while packets.len() < most
        && let Some(slot) = left.pop_front()
    {
        let at = usize::from(slot);
        let like = datas
            .item(after.menu(), at)
            .is_some_and(|item| item.is_like(clicked));
        if !like {
            continue;
        }
        // Before the move: the copy shows no move that no packet says.
        let Ok(slot_num) = i16::try_from(slot) else {
            continue;
        };
        let Some(moved) = quick::quick_move_with(onto.kind, after.menu_mut(), at, &mut datas)
        else {
            continue;
        };
        let operation = operation(ClickKind::Shift, slot);
        let packet = ServerboundContainerClick {
            container_id: onto.window,
            state_id: onto.state.get(),
            slot_num,
            button_num: operation.button_num(),
            click_type: operation.click_type(),
            changed_slots: hashed(after.menu(), &moved.changed).collect(),
            carried_item: carried.clone(),
        };
        packets.push(packet.into_variant());
        changed.extend(moved.changed);
        sure &= moved.sure;
    }
    Group {
        after: (!packets.is_empty()).then_some(after),
        packets,
        changed,
        sure,
    }
}

/// Each of `slots` as a click's packet names what `menu` holds there.
fn hashed(menu: &Menu, slots: &[usize]) -> impl Iterator<Item = (u16, HashedStack)> {
    slots.iter().filter_map(|slot| {
        let stack = menu.slot(*slot)?;
        Some((
            u16::try_from(*slot).ok()?,
            HashedStack::from_item_stack(stack),
        ))
    })
}

/// A game tick of `menus`' batch of several groups, if one is kept: its
/// next group, once a tick has passed since the one before it, onto the
/// screen as azalea's copy shows it now; and its barrier, which the gate
/// counts here, after its last move (ADR-0058, S4, S5). `None` when nothing
/// goes out this tick.
pub(super) fn pace(menus: &mut Menus, inventory: &Inventory) -> Option<Tick> {
    let at = menus.now();
    if time::elapsed(menus.batch.as_ref()?.last, at) < GROUP_INTERVAL {
        return None;
    }
    let mut paced = menus.batch.take()?;
    // A batch is kept from the gate's `send` to its barrier, so the gate
    // owes it one. If it didn't, nothing would decide what these moves did:
    // none goes out.
    if !menus.gate.owes_batch_barrier() {
        warn!("a batch of shift-clicks was kept with no barrier owed; it's dropped");
        return None;
    }
    // Every way a screen ends ends its batch first (`Menus::end_batch`), so
    // the batch's screen is the one open; if it weren't, the batch ends here
    // with its barrier all the same.
    let group = if let Some(open) = menus.screen.as_ref().filter(|open| open.id == paced.screen) {
        let onto = Onto {
            kind: open.kind,
            window: open.id.window().get(),
            state: open.state,
        };
        let per_tick = paced.per_tick;
        let group = group(inventory, onto, &mut paced.left, &paced.clicked, per_tick);
        menus.own.predicted(onto.kind, &group.changed);
        group
    } else {
        paced.left.clear();
        Group {
            packets: Vec::new(),
            after: None,
            changed: Vec::new(),
            sure: true,
        }
    };
    let mut packets = group.packets;
    paced.last = at;
    paced.sure &= group.sure;
    debug!(
        moves = packets.len(),
        left = paced.left.len(),
        "a group of a batch's moves"
    );
    if paced.left.is_empty() {
        if menus.gate.end_batch(at, paced.sure) {
            packets.push(barrier().into_variant());
        }
    } else {
        menus.batch = Some(paced);
    }
    Some(Tick {
        packets,
        after: group.after,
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
    if kind == ClickKind::Shift {
        let mut datas = Datas::new(after.menu());
        let moved = quick::quick_move_with(screen, after.menu_mut(), index, &mut datas);
        if let Some(moved) = moved {
            return Some((after, moved.sure));
        }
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

/// The slots `after` changed from `before`, first to last.
fn changed(before: &Menu, after: &Menu) -> Vec<usize> {
    (0..after.len())
        .filter(|at| before.slot(*at) != after.slot(*at))
        .collect()
}

/// The bot closes `seen`, as Esc does: guarded by its screen, with the
/// barrier behind it, never a fate of its own, and an action pending on it
/// is `replaced`. Until the barrier's reply, a screen the server opens is
/// closed too (`super::close_too`; ADR-0036, R1). A batch spread over ticks
/// ends here: its barrier goes out first (ADR-0058, S5).
fn close(world: &mut World, bot: Entity, seen: ScreenId) -> Result<(), MenuError> {
    let closing = {
        let mut menus = world
            .get_mut::<Menus>(bot)
            .ok_or(SessionError::NotInWorld)?;
        let at = menus.now();
        let closing = menus.gate.send_close(seen, at)?;
        menus.batch = None;
        menus.screen = None;
        menus.own.closed_by_the_bot();
        menus.reports.menu(MenuReport::Closed(seen));
        closing
    };
    if closing.batch_barrier {
        world.trigger(SendGamePacketEvent::new(bot, barrier()));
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
