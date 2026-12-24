//! Which of the bot's own slots are known, and where azalea's copy of each
//! is the server's latest: what a bot's live facts are read from (Plan.md
//! P18.7; ADR-0063).
//!
//! **While a container is open, window 0 goes stale.** The server tells the
//! bot's 36 slots in the container's window then, and azalea copies them
//! back only at its close. So a slot is read from the open container, and
//! what the container doesn't show isn't known:
//!
//! - **The armor and the offhand** are in no container's window. A vanilla
//!   26.4.1 server says nothing of them until the container closes, and
//!   then tells what changed. (A Paper server does tell them, in window 0,
//!   while a container is open; the bot can't know which server it's on
//!   before it's told, so they're not known there either.)
//! - **A lectern's window** has its book alone, and the server says nothing
//!   of the bot's slots while it's open.
//! - **A mount's screen**, and one whose opening azalea couldn't read, are
//!   windows the bot doesn't have: what's told in them is lost.
//!
//! **A slot is known only once the server told it:** azalea starts with
//! empty slots, in window 0 and in every container it opens, and an empty
//! slot nobody told would be a guess. It starts again at the end of every
//! configuration, before the next server has said anything, so what the last
//! one told ends at the configuration's start. One the server told in a
//! packet azalea couldn't read (ADR-0062) isn't known either, and since such
//! a packet says only its name, no slot it may have been is.

use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::registry::item::ItemStack;
use fleet_core::live::{LiveSlot, SlotValue};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::ScreenKind;

use super::read::live_item;
use super::{BOTS_SLOTS, Menus, WINDOW_0_FIRST, servers_bots_slots};

/// A set of the bot's own slots, by window 0's numbers: a bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Slots(u64);

impl Slots {
    /// Its 36 slots, which a container shows too: 9 to 44.
    const MAIN: Self = Self(((1 << BOTS_SLOTS) - 1) << WINDOW_0_FIRST);
    /// All of its own: the armor, the 36 and the offhand, 5 to 45.
    const ALL: Self = Self(((1 << LiveSlot::COUNT) - 1) << LiveSlot::FIRST.get());

    /// The slot `index` of window 0; nothing for one that isn't the bot's.
    fn one(index: usize) -> Self {
        u32::try_from(index)
            .ok()
            .and_then(|index| 1_u64.checked_shl(index))
            .map_or(Self::default(), |bit| Self(bit & Self::ALL.0))
    }

    const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    fn holds(self, slot: LiveSlot) -> bool {
        self.0 & Self::one(usize::from(slot.get())).0 != 0
    }
}

/// Where the bot's 36 slots are told while a container is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToldIn {
    /// In the container's window, after its own slots, as azalea's copy of
    /// it has them.
    Container,
    /// In its window too, but azalea lays it out otherwise: fleet-mc keeps
    /// them, in azalea's window 0 (`super::settle`).
    Kept,
    /// Nowhere: its window has none of them.
    Nowhere,
    /// In a window the bot doesn't have.
    Unseen,
}

/// The container that's open, and which of the bot's 36 slots it told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpenContainer {
    told_in: ToldIn,
    told: Slots,
}

/// Which of azalea's copies has a slot as the server last told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Copy {
    /// Window 0, the bot's own inventory.
    Window0,
    /// The open container's.
    Container,
}

/// Which of the bot's own slots the server told, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct OwnSlots {
    /// Whether a whole content came since the bot entered its world: the
    /// server says which hotbar slot is selected right before the first.
    entered: bool,
    /// The slots of window 0 that are the server's latest while no container
    /// is open.
    window_0: Slots,
    open: Option<OpenContainer>,
}

impl OwnSlots {
    /// The bot enters a world, or the server configures it anew: nothing of
    /// the last one's inventory counts.
    pub(super) fn entered_a_world(&mut self) {
        *self = Self::default();
    }

    /// The server opened a screen of `kind`.
    pub(super) fn opened(&mut self, kind: ScreenKind) {
        self.open_in(if kind.shows_slots() {
            ToldIn::Container
        } else if servers_bots_slots(kind).is_some() {
            ToldIn::Kept
        } else {
            ToldIn::Nowhere
        });
    }

    /// The server opened a window the bot doesn't have.
    pub(super) fn opened_unseen(&mut self) {
        self.open_in(ToldIn::Unseen);
    }

    /// A container that opens in place of another: azalea copies nothing of
    /// the one before into window 0, which is as it was at its opening.
    fn open_in(&mut self, told_in: ToldIn) {
        if self
            .open
            .is_some_and(|before| before.told_in == ToldIn::Container)
        {
            self.forget_container();
        }
        self.closed();
        self.open = Some(OpenContainer {
            told_in,
            told: Slots::default(),
        });
    }

    /// The container closed, whoever closed it: azalea copied the bot's 36
    /// slots out of it into window 0, the ones the server told and the empty
    /// ones it didn't alike.
    pub(super) fn closed(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        self.window_0 = match open.told_in {
            // Window 0 is as it was before, and the server tells what
            // changed.
            ToldIn::Nowhere => self.window_0,
            ToldIn::Container | ToldIn::Kept | ToldIn::Unseen => {
                self.window_0.without(Slots::MAIN).and(open.told)
            }
        };
    }

    /// Window 0's whole content came, `whole` if it has every slot.
    pub(super) fn told_window_0(&mut self, whole: bool) {
        if whole {
            self.entered = true;
            self.window_0 = Slots::ALL;
        }
    }

    /// The open container's whole content came, `whole` if it has the bot's
    /// 36 slots.
    pub(super) fn told_container(&mut self, whole: bool) {
        if let Some(open) = &mut self.open {
            open.told = match open.told_in {
                ToldIn::Container | ToldIn::Kept if whole => Slots::MAIN,
                _ => Slots::default(),
            };
        }
    }

    /// Slot `index` of window 0 came, by itself, and is in every copy of it.
    pub(super) fn told_slot(&mut self, index: usize) {
        self.window_0 = self.window_0.and(Slots::one(index));
        self.told_in_container(index);
    }

    /// The open container's slot that is the bot's slot `index` of window 0
    /// came by itself.
    pub(super) fn told_in_container(&mut self, index: usize) {
        if let Some(open) = &mut self.open
            && matches!(open.told_in, ToldIn::Container | ToldIn::Kept)
        {
            open.told = open.told.and(Slots(Slots::one(index).0 & Slots::MAIN.0));
        }
    }

    /// The server sent the packet `name`, and azalea couldn't read it: what
    /// it may have told isn't known.
    pub(super) fn lost(&mut self, name: Option<&str>) {
        match name {
            Some("login" | "respawn") => self.entered_a_world(),
            Some("open_screen" | "mount_screen_open") => self.opened_unseen(),
            // While a container is open, a whole content is the
            // container's.
            Some("container_set_content") if self.open.is_some() => self.forget_container(),
            // The open one is closed on the server: what its window told is
            // the past.
            Some("container_close") => self.forget_container(),
            // Any of the bot's own: a Paper server tells a slot of window 0
            // while a container is open too.
            Some("container_set_content" | "container_set_slot" | "set_player_inventory")
            | None => {
                self.window_0 = Slots::default();
                self.forget_container();
            }
            // Of the cursor, a furnace's progress, a merchant's trades or a
            // sign.
            Some(_) => {}
        }
    }

    fn forget_container(&mut self) {
        if let Some(open) = &mut self.open {
            open.told = Slots::default();
        }
    }

    /// Where `slot` is as the server last told it; `None` if it isn't known.
    fn copy_of(&self, slot: LiveSlot) -> Option<Copy> {
        let (told, copy) = match self.open {
            None => (self.window_0, Copy::Window0),
            Some(open) => (
                open.told,
                match open.told_in {
                    ToldIn::Container => Copy::Container,
                    ToldIn::Kept | ToldIn::Nowhere | ToldIn::Unseen => Copy::Window0,
                },
            ),
        };
        told.holds(slot).then_some(copy)
    }
}

/// What is known of the bot's own slots right now, for its live facts.
pub(crate) struct Known {
    /// The selected hotbar slot.
    pub(crate) held: HotbarSlot,
    /// Each slot that's known, with its item or as empty.
    pub(crate) slots: Vec<(LiveSlot, SlotValue)>,
}

/// Reads `bot`'s own slots, each where it is the server's latest. Only a
/// slot that holds something is looked into. `None` while the server hasn't
/// said which hotbar slot is selected: then no slot is known.
pub(crate) fn own_slots(world: &World, bot: Entity) -> Option<Known> {
    let (menus, inventory) = (world.get::<Menus>(bot)?, world.get::<Inventory>(bot)?);
    let own = &menus.own;
    if !own.entered {
        return None;
    }
    let held = HotbarSlot::try_from(inventory.selected_hotbar_slot).ok()?;
    let slots = LiveSlot::all()
        .filter_map(|slot| {
            let stack = stack(inventory, own.copy_of(slot)?, slot)?;
            // A stack that can't be read as an item isn't an empty slot.
            let value = match stack {
                ItemStack::Empty => SlotValue::Empty,
                ItemStack::Present(_) => SlotValue::Item(live_item(stack)?),
            };
            Some((slot, value))
        })
        .collect();
    Some(Known { held, slots })
}

/// `slot` in azalea's `copy`.
fn stack(inventory: &Inventory, copy: Copy, slot: LiveSlot) -> Option<&ItemStack> {
    let index = usize::from(slot.get());
    match copy {
        Copy::Window0 => inventory.inventory_menu.slot(index),
        Copy::Container => {
            let menu = inventory.container_menu.as_deref()?;
            menu.slot(menu.player_slots_range().start() + index.checked_sub(WINDOW_0_FIRST)?)
        }
    }
}
