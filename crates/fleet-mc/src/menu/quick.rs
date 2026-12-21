//! A shift-click as vanilla moves it (Plan.md P17.16; ADR-0052).
//!
//! azalea 0.17.0 predicts a shift-click with three gaps: a stack it merges
//! into another takes that stack's place and its count is lost, every
//! item's stack counts as 64, and it goes through the bot's slots first
//! to last and falls back to the hotbar, where vanilla doesn't. A
//! prediction that isn't what the server does reads `rejected` though the
//! items moved. So fleet-mc predicts a shift-click itself, as vanilla
//! does it, on the screens it can follow exactly from a source it names:
//!
//! - **A chest, a barrel, a dispenser, a dropper and a hopper**
//!   (`generic_9x1` to `generic_9x6`, `generic_3x3`, `hopper`): from the
//!   screen's own slots into the bot's, last first; from the bot's into the
//!   screen's own, first first. The Minecraft Wiki's Inventory page and
//!   Pumpkin's `generic_container_screen_handler.rs` (at commit
//!   `7e0ed4779940e208aa300d0c9a6b10dba6ee0253`, as every Pumpkin file
//!   below).
//! - **The bot's own inventory:** from the crafting grid and the armour
//!   into the inventory and hotbar; else a piece of armour onto its empty
//!   armour slot, an offhand item onto the empty offhand, the inventory
//!   onto the hotbar, the hotbar into the inventory, the offhand into
//!   both. Pumpkin's `player_screen_handler.rs`; an armour slot holds 1
//!   (its `slot.rs`).
//! - **A crafting table:** from the bot's slots into the grid first, then
//!   the inventory onto the hotbar or back; from the grid into the bot's.
//!   Pumpkin's `crafting_screen_handler.rs`.
//! - **A merchant:** from the payment into the bot's slots, the inventory
//!   onto the hotbar, the hotbar into the inventory. Pumpkin's
//!   `merchant_screen_handler.rs` and Paper's `MerchantMenu.java.patch`.
//!
//! Each move fills the stacks of the same item and components first, each
//! up to what the item and the slot hold, then the first empty slot that
//! takes it, and ends; the click repeats while its slot still holds the
//! same item and something moved. That is vanilla's `moveItemStackTo` and
//! its `QUICK_MOVE` loop, as Paper's `AbstractContainerMenu.java.patch`
//! and Pumpkin's `screen_handler.rs` show them.
//!
//! A result slot and every other screen keep azalea's prediction and go
//! out unsure: a correction of them is `unclear` (ADR-0052).
//!
//! An item's data is made at most once a click, for the clicked slot and
//! each slot it's compared with, from one read's budget ([`Datas`],
//! `canon`). The moves of one group of a batch are done one after the other
//! on one menu, so they share one [`Datas`]: each slot's data is made at
//! most once for all of them, from one read's budget (ADR-0058). A
//! comparison with data that isn't an item's own (past a limit) moves
//! nothing onto that stack, and the click goes out unsure: the server may
//! have merged them (Plan.md P17.20).

use azalea::inventory::Menu;
use azalea::registry::item::components::{
    Damage, DataComponentTrait, EquipmentSlot, Equippable, MaxDamage, MaxStackSize, Unbreakable,
};
use azalea::registry::item::{ItemComponentsExt as _, ItemStack, ItemStackData};
use fleet_core::script::menu::{Item, ScreenKind};

use super::canon::{self, Budget, Made};
use super::read;

/// The most any slot holds, and the most an item's stack size may be: 99.
const MOST_A_SLOT_HOLDS: i32 = 99;

/// The bot's own inventory's slots, as window 0 numbers them.
mod window_0 {
    /// The crafting result.
    pub(super) const RESULT: usize = 0;
    /// The head's armour slot; the chest's, the legs' and the feet's follow.
    pub(super) const HEAD: usize = 5;
    /// The inventory's first slot.
    pub(super) const INVENTORY: usize = 9;
    /// The hotbar's first slot.
    pub(super) const HOTBAR: usize = 36;
    /// The offhand.
    pub(super) const OFFHAND: usize = 45;
}

/// Slots a move goes through: `start..end`, the last first when
/// `backwards`.
#[derive(Debug, Clone, Copy)]
struct Run {
    start: usize,
    end: usize,
    backwards: bool,
}

impl Run {
    const fn first_first(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            backwards: false,
        }
    }

    const fn last_first(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            backwards: true,
        }
    }

    /// Its slots in the order the move tries them.
    fn slots(self) -> Vec<usize> {
        let mut slots: Vec<usize> = (self.start..self.end).collect();
        if self.backwards {
            slots.reverse();
        }
        slots
    }
}

/// Each slot's data on one menu, made the first time a shift-click needs
/// it, all from one read's budget: for one shift-click, or for several done
/// one after the other on that menu, which nothing else changes meanwhile.
pub(super) struct Datas {
    slots: Vec<Option<Made>>,
    budget: Budget,
}

impl Datas {
    /// None made yet, with a whole read's budget.
    pub(super) fn new(menu: &Menu) -> Self {
        Self {
            slots: vec![None; menu.len()],
            budget: Budget::read(),
        }
    }

    /// The item in slot `slot` of `menu` as a script reads it; `None` for an
    /// empty slot.
    pub(super) fn item(&mut self, menu: &Menu, slot: usize) -> Option<Item> {
        read::item_with(menu.slot(slot)?, |stack| self.of(slot, stack).data)
    }

    /// `stack`'s data, which slot `slot` holds: made once. While they're
    /// kept a slot's stack only changes its count, or a clicked one is put
    /// down in it ([`put`](Self::put)).
    fn of(&mut self, slot: usize, stack: &ItemStackData) -> Made {
        if let Some(Some(made)) = self.slots.get(slot) {
            return made.clone();
        }
        let made = canon::data_within(&stack.component_patch, &mut self.budget);
        if let Some(kept) = self.slots.get_mut(slot) {
            *kept = Some(made.clone());
        }
        made
    }

    /// Slot `slot` now holds the clicked stack, whose data is `made`.
    fn put(&mut self, slot: usize, made: &Made) {
        if let Some(kept) = self.slots.get_mut(slot) {
            *kept = Some(made.clone());
        }
    }
}

/// What a shift-click did.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Moved {
    /// Whether every comparison was between items' own data: the server
    /// moves it just so.
    pub(super) sure: bool,
    /// The slots it changed, first to last.
    pub(super) changed: Vec<usize>,
}

/// A shift-click being done.
struct Moving<'a> {
    datas: &'a mut Datas,
    /// The clicked stack's data.
    data: Made,
    done: Moved,
}

impl Moving<'_> {
    /// Whether `target`, in slot `slot`, is the item that moves: never when
    /// the data of either isn't an item's own, and then the click isn't
    /// sure.
    fn joins(&mut self, slot: usize, target: &ItemStackData) -> bool {
        let made = self.datas.of(slot, target);
        if !made.exact || !self.data.exact {
            self.done.sure = false;
            return false;
        }
        made.data == self.data.data
    }

    /// Slot `slot` holds something else now, or another count of it.
    fn wrote(&mut self, slot: usize) {
        self.done.changed.push(slot);
    }
}

/// [`quick_move_with`] for a click of its own: whether it's sure.
#[cfg(test)]
pub(super) fn quick_move(kind: ScreenKind, menu: &mut Menu, slot: usize) -> Option<bool> {
    let mut datas = Datas::new(menu);
    quick_move_with(kind, menu, slot, &mut datas).map(|moved| moved.sure)
}

/// A shift-click on `slot` of a `kind` screen, as vanilla moves it, done on
/// `menu` with the items' data from `datas`: what it did, or `None`, with
/// `menu` untouched, when fleet-mc can't follow it exactly (a result slot,
/// or a screen this module doesn't name).
pub(super) fn quick_move_with(
    kind: ScreenKind,
    menu: &mut Menu,
    slot: usize,
    datas: &mut Datas,
) -> Option<Moved> {
    if !follows(kind, slot) || menu.slot(slot).is_none() {
        return None;
    }
    Some(move_all(kind, menu, slot, datas))
}

/// The rounds of a shift-click on `slot`, which holds a stack or nothing.
fn move_all(kind: ScreenKind, menu: &mut Menu, slot: usize, datas: &mut Datas) -> Moved {
    let done = Moved {
        sure: true,
        changed: Vec::new(),
    };
    let Some(ItemStack::Present(clicked)) = menu.slot(slot) else {
        return done;
    };
    let data = datas.of(slot, clicked);
    let mut moving = Moving { datas, data, done };
    // A round fills one slot or more, or ends the click; a screen has
    // fewer slots than this.
    for _ in 0..=menu.len() {
        let Some(ItemStack::Present(clicked)) = menu.slot(slot).cloned() else {
            break;
        };
        let moved = runs(kind, menu, slot, &clicked)
            .into_iter()
            .any(|run| move_into(kind, menu, slot, run, &mut moving));
        let same = menu
            .slot(slot)
            .is_some_and(|now| now.as_present().is_some_and(|now| now.kind == clicked.kind));
        if !moved || !same {
            break;
        }
    }
    let mut done = moving.done;
    done.changed.sort_unstable();
    done.changed.dedup();
    done
}

/// Whether fleet-mc follows a shift-click on `slot` of a `kind` screen
/// exactly.
const fn follows(kind: ScreenKind, slot: usize) -> bool {
    match kind {
        ScreenKind::Generic9x1
        | ScreenKind::Generic9x2
        | ScreenKind::Generic9x3
        | ScreenKind::Generic9x4
        | ScreenKind::Generic9x5
        | ScreenKind::Generic9x6
        | ScreenKind::Generic3x3
        | ScreenKind::Hopper => true,
        ScreenKind::Inventory | ScreenKind::Crafting => slot != window_0::RESULT,
        ScreenKind::Merchant => slot != 2,
        _ => false,
    }
}

/// Where a shift-click on `slot`, which holds `clicked`, moves it this
/// round: the runs tried in turn until one moves something.
fn runs(kind: ScreenKind, menu: &Menu, slot: usize, clicked: &ItemStackData) -> Vec<Run> {
    let own = usize::from(kind.own_slots());
    let all = usize::from(kind.slots());
    match kind {
        ScreenKind::Inventory => vec![inventory_run(menu, slot, clicked)],
        ScreenKind::Crafting if slot < own => vec![Run::first_first(own, all)],
        ScreenKind::Crafting => {
            // The hotbar is the last 9 of the bot's slots.
            let hotbar = all - 9;
            let other = if slot < hotbar {
                Run::first_first(hotbar, all)
            } else {
                Run::first_first(own, hotbar)
            };
            vec![Run::first_first(1, own), other]
        }
        ScreenKind::Merchant => {
            let hotbar = all - 9;
            vec![if slot < own {
                Run::first_first(own, all)
            } else if slot < hotbar {
                Run::first_first(hotbar, all)
            } else {
                Run::first_first(own, hotbar)
            }]
        }
        _ if slot < own => vec![Run::last_first(own, all)],
        _ => vec![Run::first_first(0, own)],
    }
}

/// Where a shift-click on `slot` of the bot's own inventory moves
/// `clicked` this round.
fn inventory_run(menu: &Menu, slot: usize, clicked: &ItemStackData) -> Run {
    let empty = |at: usize| menu.slot(at).is_some_and(ItemStack::is_empty);
    let everywhere = Run::first_first(window_0::INVENTORY, window_0::OFFHAND);
    if slot < window_0::INVENTORY {
        return everywhere;
    }
    if let Some(armour) = equipped_at(clicked).filter(|at| *at != window_0::OFFHAND)
        && empty(armour)
    {
        return Run::first_first(armour, armour + 1);
    }
    if equipped_at(clicked) == Some(window_0::OFFHAND) && empty(window_0::OFFHAND) {
        return Run::first_first(window_0::OFFHAND, window_0::OFFHAND + 1);
    }
    if (window_0::INVENTORY..window_0::HOTBAR).contains(&slot) {
        Run::first_first(window_0::HOTBAR, window_0::OFFHAND)
    } else if (window_0::HOTBAR..window_0::OFFHAND).contains(&slot) {
        Run::first_first(window_0::INVENTORY, window_0::HOTBAR)
    } else {
        everywhere
    }
}

/// The slot of window 0 that `stack` is worn in, by its equippable
/// component: an armour slot or the offhand; `None` for the hand.
fn equipped_at(stack: &ItemStackData) -> Option<usize> {
    let offset = match component::<Equippable>(stack)?.slot {
        EquipmentSlot::Head => 0,
        EquipmentSlot::Chest => 1,
        EquipmentSlot::Legs => 2,
        EquipmentSlot::Feet => 3,
        EquipmentSlot::Offhand => return Some(window_0::OFFHAND),
        EquipmentSlot::Mainhand | EquipmentSlot::Body | EquipmentSlot::Saddle => return None,
    };
    Some(window_0::HEAD + offset)
}

/// One move of `from`'s stack through `run`, as vanilla's
/// `moveItemStackTo`: onto every stack of the same item and components up
/// to what it holds, then into the first empty slot that takes it, noted in
/// `click`. Returns whether anything moved.
fn move_into(
    kind: ScreenKind,
    menu: &mut Menu,
    from: usize,
    run: Run,
    click: &mut Moving<'_>,
) -> bool {
    let Some(ItemStack::Present(mut moving)) = menu.slot(from).cloned() else {
        return false;
    };
    let before = moving.count;
    let mut moved = false;
    if stackable(&moving) {
        for to in run.slots() {
            if moving.count <= 0 {
                break;
            }
            if to == from {
                continue;
            }
            let most = holds(kind, to, &moving);
            let Some(ItemStack::Present(target)) = menu.slot(to) else {
                continue;
            };
            // A full stack, or another item, is passed over before its
            // components are read: that costs as much as the server put into
            // them.
            if target.count >= most || target.kind != moving.kind || !click.joins(to, target) {
                continue;
            }
            let Some(ItemStack::Present(target)) = menu.slot_mut(to) else {
                continue;
            };
            let taken = most.saturating_sub(target.count).min(moving.count);
            target.count = target.count.saturating_add(taken);
            moving.count = moving.count.saturating_sub(taken);
            click.wrote(to);
            moved = true;
        }
    }
    if moving.count > 0
        && let Some(to) = run.slots().into_iter().find(|to| {
            *to != from
                && menu.slot(*to).is_some_and(ItemStack::is_empty)
                && takes(kind, *to, &moving)
        })
    {
        let placed = holds(kind, to, &moving).min(moving.count);
        if let Some(slot) = menu.slot_mut(to) {
            let mut stack = moving.clone();
            stack.count = placed;
            *slot = ItemStack::Present(stack);
            click.datas.put(to, &click.data);
            moving.count = moving.count.saturating_sub(placed);
            click.wrote(to);
            moved = true;
        }
    }
    let changed = moving.count != before || moving.count <= 0;
    if changed && let Some(slot) = menu.slot_mut(from) {
        *slot = if moving.count > 0 {
            ItemStack::Present(moving)
        } else {
            ItemStack::Empty
        };
        click.wrote(from);
    }
    moved
}

/// How many of `stack` slot `slot` of a `kind` screen holds: the item's
/// stack size, and 1 in an armour slot of the bot's own inventory.
fn holds(kind: ScreenKind, slot: usize, stack: &ItemStackData) -> i32 {
    let armour =
        kind == ScreenKind::Inventory && (window_0::HEAD..window_0::INVENTORY).contains(&slot);
    if armour { 1 } else { stack_size(stack) }
}

/// Whether slot `slot` of a `kind` screen takes `stack` when it's empty:
/// an armour slot only the armour worn there.
fn takes(kind: ScreenKind, slot: usize, stack: &ItemStackData) -> bool {
    let armour =
        kind == ScreenKind::Inventory && (window_0::HEAD..window_0::INVENTORY).contains(&slot);
    !armour || equipped_at(stack) == Some(slot)
}

/// How many of `stack` make a stack: its component's, between 1 and 99,
/// 1 when its patch removes it, else the item's own.
fn stack_size(stack: &ItemStackData) -> i32 {
    match patched::<MaxStackSize>(stack) {
        Patched::Set(size) => size.count.clamp(1, MOST_A_SLOT_HOLDS),
        Patched::Removed => 1,
        Patched::Kept => stack.kind.max_stack_size().clamp(1, MOST_A_SLOT_HOLDS),
    }
}

/// Whether `stack` stacks: more than 1 makes a stack, and it isn't a
/// damaged item that takes damage.
fn stackable(stack: &ItemStackData) -> bool {
    let damageable = component::<MaxDamage>(stack).is_some()
        && component::<Unbreakable>(stack).is_none()
        && component::<Damage>(stack).is_some();
    let damaged = damageable && component::<Damage>(stack).is_some_and(|damage| damage.amount > 0);
    stack_size(stack) > 1 && !damaged
}

/// What an item's patch does to one of its components.
enum Patched<'a, T> {
    /// It sets it.
    Set(&'a T),
    /// It removes it.
    Removed,
    /// It leaves the item's own.
    Kept,
}

/// What `stack`'s patch does to its component `T`.
fn patched<T: DataComponentTrait>(stack: &ItemStackData) -> Patched<'_, T> {
    match stack
        .component_patch
        .iter()
        .find(|(kind, _)| **kind == T::KIND)
    {
        None => Patched::Kept,
        Some((_, None)) => Patched::Removed,
        Some((_, Some(_))) => stack
            .component_patch
            .get::<T>()
            .map_or(Patched::Removed, Patched::Set),
    }
}

/// `stack`'s component `T`, as vanilla reads it: the patch's, none when
/// the patch removes it, else the item's own.
fn component<T: DataComponentTrait>(stack: &ItemStackData) -> Option<&T> {
    match patched::<T>(stack) {
        Patched::Set(component) => Some(component),
        Patched::Removed => None,
        Patched::Kept => stack.get_component::<T>(),
    }
}
