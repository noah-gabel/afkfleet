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
//!
//! **The packets of one frame:** azalea takes all of them before fleet-mc
//! reads the first, and a close fleet-mc asks for comes after both. So what
//! each told of a slot is noted in the order they came ([`Tell`]), and once
//! the frame's closes ran, the last of them is put into azalea's copy where
//! it isn't there already ([`OwnSlots::settle`]). A slot azalea and a
//! vanilla client leave out is only compared: of a window the bot has
//! closed, before the server read the close, and of window 0 beside an open
//! container. If it isn't what azalea's copy has, it isn't known.
//!
//! **Two values here aren't the server's.** A click's prediction is shown
//! at once, as a vanilla client shows it, and the server says nothing of a
//! click it did as predicted. It corrects one it did otherwise before it
//! answers it, so an answered one's slots are the server's. One that isn't
//! on the screen it has open it drops without a word. So a click takes the
//! slots it changed with it, until the server tells them, if it ends
//! without having been confirmed (`replaced`, `unanswered`:
//! [`OwnSlots::ended`]), or if the server may have a container open that
//! the bot doesn't show. **One gap is left:** a click on a container that
//! ended in the same server tick (its chest broke) is dropped too, and
//! answered before the close comes, so it reads `ok` (measured on vanilla
//! and Paper 26.4.1).
//!
//! The other is what the drop key left, the bot's own arithmetic. A slot
//! that's known stays known through it: a server does what the key says and
//! is silent, or tells the slot again (`super::hand`, with the gaps that
//! are left). Where nobody knows whether the server does it, the copy stays
//! as it is, and the slot isn't known.

use core::ops::Range;
use std::collections::BTreeMap;
use std::sync::Arc;

use azalea::ecs::change_detection::Mut;
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::inventory::Player;
use azalea::protocol::packets::game::ClientboundGamePacket;
use azalea::registry::item::ItemStack;
use fleet_core::live::{LiveSlot, SlotValue};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{ClickFate, ScreenKind, WindowId};

use super::read::live_item;
use super::{BOTS_SLOTS, Menus, WINDOW_0_FIRST, Within, held_in, put_right, servers_bots_slots};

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

    fn holds(self, index: usize) -> bool {
        self.0 & Self::one(index).0 != 0
    }
}

/// Which slot of window 0 the slot `index` of a container of `kind` is, as
/// the server numbers it; `None` for one of the container's own.
fn of_container(kind: ScreenKind, index: usize) -> Option<usize> {
    index
        .checked_sub(first_of(kind)?)
        .filter(|of_36| *of_36 < BOTS_SLOTS)
        .map(|of_36| WINDOW_0_FIRST + of_36)
}

/// Where the bot's 36 slots start in the window of a container of `kind`,
/// as the server numbers it; `None` if it has none of them.
fn first_of(kind: ScreenKind) -> Option<usize> {
    if kind.shows_slots() {
        Some(usize::from(kind.own_slots()))
    } else {
        servers_bots_slots(kind)
    }
}

/// The bit of a respawn's data to keep that says the player itself stays, as
/// into another dimension: after a death it's made anew.
const KEEPS_THE_PLAYER: u8 = 2;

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

impl ToldIn {
    /// The one of azalea's copies that has them.
    const fn copy(self) -> Within {
        match self {
            Self::Container => Within::Screen,
            Self::Kept | Self::Nowhere | Self::Unseen => Within::Window0,
        }
    }
}

/// A container as the server opened it.
#[derive(Debug, Clone, Copy)]
struct Container {
    window: WindowId,
    kind: ScreenKind,
}

/// The container that's open, and which of the bot's 36 slots it told.
#[derive(Debug, Clone, Copy)]
struct OpenContainer {
    /// `None` for one the bot doesn't have.
    container: Option<Container>,
    told_in: ToldIn,
    told: Slots,
}

/// The container the bot had last. The server may go on telling slots in its
/// window until it has read the bot's close.
#[derive(Debug, Clone, Copy)]
struct Past {
    /// `None` for one the bot didn't have.
    container: Option<Container>,
    /// Whether the frame that opened it closes it too (`super::close_too`):
    /// what it tells until then counts.
    closes_too: bool,
}

/// What a packet of the frame told of one slot. The packet is shared, never
/// a stack copied: a server chooses how large one is.
#[derive(Debug, Clone)]
struct Tell {
    packet: Arc<ClientboundGamePacket>,
    /// Which of a whole content's items it is.
    item: usize,
    /// Whether azalea leaves it out, as a vanilla client does.
    left_out: bool,
}

impl Tell {
    fn stack(&self) -> Option<&ItemStack> {
        match &*self.packet {
            ClientboundGamePacket::ContainerSetContent(content) => content.items.get(self.item),
            ClientboundGamePacket::ContainerSetSlot(slot) => Some(&slot.item_stack),
            ClientboundGamePacket::SetPlayerInventory(slot) => Some(&slot.contents),
            _ => None,
        }
    }
}

/// Whether the server of this world heard that the bot's client has loaded.
/// Never azalea's own mark, which outlives a move to another server: azalea
/// says it once, until the next respawn or connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Load {
    #[default]
    Unheard,
    Heard,
}

/// Which of the bot's own slots the server told, and where.
#[derive(Debug, Clone, Default)]
pub(super) struct OwnSlots {
    /// Whether a whole content came since the bot entered its world: until
    /// then it has no inventory to show.
    entered: bool,
    /// The hotbar slot the server has selected: the last one it or the bot
    /// named to the other since the bot entered its world, or one that came
    /// along ([`respawned`](Self::respawned)). Never azalea's own: azalea
    /// has the bot's before it told the server, and it tells it nothing at
    /// all if that's the slot it named last, whatever the server named since.
    held: Option<HotbarSlot>,
    load: Load,
    /// The slots of window 0 that are the server's latest while no container
    /// is open.
    window_0: Slots,
    open: Option<OpenContainer>,
    past: Option<Past>,
    /// Whether the server may have a container open that the bot shows no
    /// more, or never did: it then drops the bot's clicks and says nothing.
    hidden: bool,
    /// Whether a container opened in this frame.
    opened_in_the_frame: bool,
    /// The slots the pending action's prediction changed and the server
    /// hasn't told since.
    predicted: Slots,
    /// The slots nobody knows, whatever was told of them, until the server
    /// tells them again. Only the live view asks: azalea's copies, which a
    /// script reads too, are put right by what was told all the same.
    doubted: Slots,
    /// The last packet of the frame that told each slot, by window 0's
    /// numbers, until the frame's end.
    frame: BTreeMap<usize, Tell>,
}

impl OwnSlots {
    /// The bot enters a world, or the server configures it anew: nothing of
    /// the last one's inventory counts.
    pub(super) fn entered_a_world(&mut self) {
        *self = Self::default();
    }

    /// A respawn, or another world of the same server. One that keeps
    /// nothing comes after a death: the server then makes the player anew,
    /// with the first hotbar slot selected, or, if a death keeps the
    /// inventory, with the one from before. **It says neither which of the
    /// two nor which slot** (measured on vanilla 26.4.1; Paper names the
    /// slot), so only the first slot is sure, and the bot names the one it
    /// holds (`super::hand`). One that keeps anything keeps the slot.
    ///
    /// Into another dimension it's the same player on the server, whose
    /// container may be open there still: what's told in its window counts
    /// after the respawn too, and until it's closed, no click does.
    pub(super) fn respawned(&mut self, data_to_keep: u8) {
        let held = (self.held).filter(|held| data_to_keep != 0 || *held == HotbarSlot::FIRST);
        let before = core::mem::take(self);
        self.held = held;
        if data_to_keep & KEEPS_THE_PLAYER != 0 {
            self.past = before.past;
            self.hidden = before.hidden;
        }
    }

    /// Nobody knows any more which hotbar slot the server has selected.
    pub(super) const fn held_unknown(&mut self) {
        self.held = None;
    }

    /// The server named the hotbar slot `held` as selected, or the bot named
    /// it to the server.
    pub(super) const fn held_named(&mut self, held: HotbarSlot) {
        self.held = Some(held);
    }

    /// The bot told the server that its client has loaded.
    pub(super) fn told_the_load(&mut self) {
        self.load = Load::Heard;
    }

    /// Whether the server of this world heard that the bot's client has
    /// loaded: from then on it does what the bot's keys say.
    pub(super) fn server_heard_the_load(&self) -> bool {
        self.load == Load::Heard
    }

    /// Whether the bot should name `selected`, the hotbar slot it holds, to
    /// the server: the server has another one, or nobody knows which. The
    /// latter only once it has told the inventory of this world and the bot's
    /// client `has_loaded` there: a server that names the slot by itself has
    /// done so by then.
    pub(super) fn wants_named(&self, selected: HotbarSlot, has_loaded: bool) -> bool {
        self.held
            .map_or(self.entered && has_loaded, |held| held != selected)
    }

    /// The server opened a screen of `kind` in `window`.
    pub(super) fn opened(&mut self, window: WindowId, kind: ScreenKind) {
        let told_in = if kind.shows_slots() {
            ToldIn::Container
        } else if servers_bots_slots(kind).is_some() {
            ToldIn::Kept
        } else {
            ToldIn::Nowhere
        };
        self.open_in(Some(Container { window, kind }), told_in);
    }

    /// The server opened a window the bot doesn't have. It drops a click it
    /// hadn't read by then, and nothing else says so: the click's screen is
    /// still open here.
    pub(super) fn opened_unseen(&mut self) {
        self.open_in(None, ToldIn::Unseen);
        self.hidden = true;
        self.doubt(self.predicted);
    }

    /// The server opened a screen of `kind` in `window`, which the frame
    /// closes too: it was never open here.
    pub(super) fn opened_and_closes_too(&mut self, window: WindowId, kind: ScreenKind) {
        self.closed_by_the_bot();
        self.past = Some(Past {
            container: Some(Container { window, kind }),
            closes_too: true,
        });
        self.opened_in_the_frame = true;
    }

    /// A container that opens in place of another: azalea copies nothing of
    /// the one before into window 0, which is as it was at its opening.
    fn open_in(&mut self, container: Option<Container>, told_in: ToldIn) {
        if self
            .open
            .is_some_and(|before| before.told_in == ToldIn::Container)
        {
            self.forget_container();
        }
        self.closed();
        self.hidden = false;
        self.open = Some(OpenContainer {
            container,
            told_in,
            told: Slots::default(),
        });
        self.opened_in_the_frame = true;
    }

    /// The container closed, whoever closed it: azalea copied the bot's 36
    /// slots out of it into window 0, the ones the server told and the empty
    /// ones it didn't alike. A sign editor or the bot's death closes it here
    /// alone, and the server isn't told.
    pub(super) fn closed(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        self.hidden = true;
        self.past = Some(Past {
            container: open.container,
            closes_too: false,
        });
        self.window_0 = match open.told_in {
            // Window 0 is as it was before, and the server tells what
            // changed.
            ToldIn::Nowhere => self.window_0,
            ToldIn::Container | ToldIn::Kept | ToldIn::Unseen => {
                self.window_0.without(Slots::MAIN).and(open.told)
            }
        };
    }

    /// The bot closed what it had open, its own inventory as well, and says
    /// so to the server before anything else: that closes whichever container
    /// the server has open.
    pub(super) fn closed_by_the_bot(&mut self) {
        self.closed();
        self.hidden = false;
    }

    /// The container that ended in the frame made place for another one
    /// before azalea closed its copy of it: nothing of it was copied back.
    pub(super) fn never_copied_back(&mut self) {
        self.window_0 = self.window_0.without(Slots::MAIN);
    }

    /// The server closes what's open, and azalea did so before a packet of
    /// the frame was read. If a container opened in the same frame, its
    /// copy's slots are in window 0 by now, the empty ones nobody told among
    /// them, whatever took its place since: nobody saw what was there before.
    pub(super) fn closed_by_the_server(&mut self) {
        self.closed();
        self.hidden = false;
        if let Some(past) = &mut self.past {
            past.closes_too = false;
        }
        if self.opened_in_the_frame {
            self.never_copied_back();
        }
    }

    /// An action on the open screen of `kind` went out, and azalea's copy
    /// has the slots `changed` of it as the action predicts them. Behind a
    /// container only the server has open, it's dropped.
    pub(super) fn predicted(&mut self, kind: ScreenKind, changed: &[usize]) {
        for slot in changed {
            let index = match kind {
                ScreenKind::Inventory => Some(*slot),
                _ => of_container(kind, *slot),
            };
            if let Some(index) = index {
                self.predicted = self.predicted.and(Slots::one(index));
            }
        }
        if self.hidden {
            self.doubt(self.predicted);
        }
    }

    /// The pending action ended with `fate`. Unless the server confirmed or
    /// corrected it, nobody knows the slots it changed.
    pub(super) fn ended(&mut self, fate: ClickFate) {
        let predicted = core::mem::take(&mut self.predicted);
        match fate {
            ClickFate::Replaced | ClickFate::Unanswered => self.doubt(predicted),
            ClickFate::Ok | ClickFate::Rejected | ClickFate::Unclear => {}
        }
    }

    /// The bot dropped from slot `index` of window 0, and nobody knows whether
    /// the server did it.
    pub(super) fn may_have_dropped(&mut self, index: usize) {
        self.doubt(Slots::one(index));
    }

    /// Notes what `packet` told of slot `index` of window 0.
    fn tell(
        &mut self,
        packet: &Arc<ClientboundGamePacket>,
        item: usize,
        index: usize,
        left_out: bool,
    ) {
        if Slots::ALL.holds(index) {
            self.predicted = self.predicted.without(Slots::one(index));
            self.doubted = self.doubted.without(Slots::one(index));
            let packet = Arc::clone(packet);
            self.frame.insert(
                index,
                Tell {
                    packet,
                    item,
                    left_out,
                },
            );
        }
    }

    /// Window 0's content came in `packet`, with so many `items`.
    pub(super) fn told_window_0(&mut self, packet: &Arc<ClientboundGamePacket>, items: usize) {
        if items > Player::OFFHAND_SLOT {
            self.entered = true;
            self.window_0 = Slots::ALL;
        }
        for index in (0..items).take(Player::OFFHAND_SLOT + 1) {
            self.tell(packet, index, index, false);
        }
    }

    /// Whether the container that's open is one the bot doesn't have.
    fn is_behind_an_unseen(&self) -> bool {
        (self.open).is_some_and(|open| open.told_in == ToldIn::Unseen)
    }

    /// The open container's content came in `packet`, with so many `items`.
    /// If nobody knows which one is open, that says nothing for sure of any
    /// of the 36.
    pub(super) fn told_container(&mut self, packet: &Arc<ClientboundGamePacket>, items: usize) {
        if self.is_behind_an_unseen() {
            self.doubt(Slots::MAIN);
        }
        let Some(open) = &mut self.open else {
            return;
        };
        let first = open.container.and_then(|of| first_of(of.kind));
        open.told = match (open.told_in, first) {
            (ToldIn::Container | ToldIn::Kept, Some(first)) if items >= first + BOTS_SLOTS => {
                Slots::MAIN
            }
            _ => Slots::default(),
        };
        let Some(first) = first else {
            return;
        };
        for (item, index) in (first..items).zip(WINDOW_0_FIRST..WINDOW_0_FIRST + BOTS_SLOTS) {
            self.tell(packet, item, index, false);
        }
    }

    /// Slot `index` of window 0 came in `packet`, by itself, and is in every
    /// copy of it.
    pub(super) fn told_slot(&mut self, packet: &Arc<ClientboundGamePacket>, index: usize) {
        self.window_0 = self.window_0.and(Slots::one(index));
        if let Some(open) = &mut self.open
            && matches!(open.told_in, ToldIn::Container | ToldIn::Kept)
        {
            open.told = open.told.and(Slots(Slots::one(index).0 & Slots::MAIN.0));
        }
        self.tell(packet, 0, index, false);
    }

    /// Slot `index` of window 0 came in `packet` while a container is open,
    /// where azalea leaves it out.
    pub(super) fn left_out(&mut self, packet: &Arc<ClientboundGamePacket>, index: usize) {
        self.tell(packet, 0, index, true);
    }

    /// The open container's slot `item` came in `packet` by itself, as the
    /// server numbers it, or the one's that is taken for it
    /// ([`told_container`](Self::told_container)).
    pub(super) fn told_in_container(&mut self, packet: &Arc<ClientboundGamePacket>, item: usize) {
        if self.is_behind_an_unseen() {
            self.doubt(Slots::MAIN);
        }
        let Some(open) = &mut self.open else {
            return;
        };
        let Some(index) = open.container.and_then(|of| of_container(of.kind, item)) else {
            return;
        };
        open.told = open.told.and(Slots::one(index));
        self.tell(packet, item, index, false);
    }

    /// `items` of the container in `window` came in `packet`, which the bot
    /// hasn't open. Unless it's the one it had last, nobody saw it open: a
    /// mount's, or one whose opening couldn't be read, its name included. Then
    /// this is of any of the 36 slots, whatever was known of them.
    pub(super) fn told_elsewhere(
        &mut self,
        packet: &Arc<ClientboundGamePacket>,
        window: WindowId,
        items: Range<usize>,
    ) {
        let had_last = (self.past.filter(|_| !self.is_behind_an_unseen()))
            .and_then(|past| Some((past.container?, past.closes_too)))
            .filter(|(container, _)| container.window == window);
        let Some((container, closes_too)) = had_last else {
            self.doubt(Slots::MAIN);
            return;
        };
        for item in items {
            if let Some(index) = of_container(container.kind, item) {
                if closes_too {
                    self.window_0 = self.window_0.and(Slots::one(index));
                }
                self.tell(packet, item, index, !closes_too);
            }
        }
    }

    /// What the frame's packets told so far of the bot's 36 slots, each by its
    /// place among them.
    pub(super) fn told_so_far(&self) -> impl Iterator<Item = (usize, &ItemStack)> {
        (self.frame.iter())
            .filter(|(index, tell)| Slots::MAIN.holds(**index) && !tell.left_out)
            .filter_map(|(index, tell)| Some((index.checked_sub(WINDOW_0_FIRST)?, tell.stack()?)))
    }

    /// Whether the frame's end has something to put right.
    pub(super) fn is_unsettled(&self) -> bool {
        !self.frame.is_empty() || self.opened_in_the_frame
    }

    /// The frame's end, once every close it asked for ran: each slot its
    /// packets told is in azalea's copy as the last of them told it, or it
    /// isn't known.
    pub(super) fn settle(&mut self, inventory: &mut Mut<'_, Inventory>) {
        self.opened_in_the_frame = false;
        if let Some(past) = &mut self.past {
            past.closes_too = false;
        }
        for (index, tell) in core::mem::take(&mut self.frame) {
            let one = Slots::one(index);
            // The armor and the offhand are window 0's, whatever is open,
            // and so are all of them beside a container that has none.
            let (known, copy) = match self.open {
                Some(open) if Slots::MAIN.holds(index) && open.told_in != ToldIn::Nowhere => {
                    (open.told.holds(index), open.told_in.copy())
                }
                _ => {
                    // Whatever closed since, it's put there now.
                    if !tell.left_out {
                        self.window_0 = self.window_0.and(one);
                    }
                    (self.window_0.holds(index), Within::Window0)
                }
            };
            let at = known.then(|| slot_in(inventory, copy, index)).flatten();
            if tell.left_out {
                let held = at.and_then(|at| held_in(inventory, copy, at));
                if held.is_none() || held != tell.stack() {
                    self.forget(one);
                }
            } else if let (Some(at), Some(stack)) = (at, tell.stack()) {
                put_right(inventory, copy, at, stack);
            }
        }
    }

    fn doubt(&mut self, slots: Slots) {
        self.doubted = self.doubted.and(slots);
    }

    fn forget(&mut self, slots: Slots) {
        self.window_0 = self.window_0.without(slots);
        if let Some(open) = &mut self.open {
            open.told = open.told.without(slots);
        }
    }

    /// The server sent the packet `name`, and azalea couldn't read it: what
    /// it may have told isn't known.
    pub(super) fn lost(&mut self, name: Option<&str>) {
        match name {
            Some("login" | "start_configuration") => self.entered_a_world(),
            Some("set_held_slot") => self.held = None,
            Some("open_screen" | "mount_screen_open") => self.opened_unseen(),
            // While a container is open, a whole content is the
            // container's.
            Some("container_set_content") if self.open.is_some() => {
                self.forget_container();
                self.forget_told(Slots::MAIN);
            }
            // The open one is closed on the server: what its window told is
            // the past.
            Some("container_close") => self.forget_container(),
            // Any of the bot's own: a Paper server tells a slot of window 0
            // while a container is open too.
            Some("container_set_content" | "container_set_slot" | "set_player_inventory") => {
                self.forget_all_slots();
            }
            // The held one as well. The bot goes on with the screen it has
            // open, and with azalea's copy of it. The one it had last may
            // have been another player's, whose windows' numbers are given
            // again. The server waits for the bot's client to load, and azalea
            // doesn't know that it does.
            Some("respawn") => {
                self.held = None;
                self.load = Load::Unheard;
                self.past = None;
                self.forget_all_slots();
            }
            // The held one as well.
            None => {
                self.held = None;
                self.forget_all_slots();
            }
            // Of the cursor, a furnace's progress, a merchant's trades or a
            // sign.
            Some(_) => {}
        }
    }

    fn forget_all_slots(&mut self) {
        self.window_0 = Slots::default();
        self.forget_container();
        self.forget_told(Slots::ALL);
    }

    /// Leaves out what the frame's packets told so far of `slots`.
    fn forget_told(&mut self, slots: Slots) {
        self.frame.retain(|index, _| !slots.holds(*index));
    }

    fn forget_container(&mut self) {
        if let Some(open) = &mut self.open {
            open.told = Slots::default();
        }
    }

    /// Whether nothing is in the hotbar slot `slot`, by what the bot has: the
    /// server's last word on it, and what the bot did since. False where nobody
    /// knows, and while an action that predicts the slot has no fate.
    ///
    /// **After a drop it's the bot's own arithmetic,** not the server's word:
    /// the server says nothing of a drop it did. The count is too low where the
    /// server did something else while the drop was on its way
    /// ([`hand`](super::hand)'s "What's left"), until it tells the slot again.
    /// And whatever the server changed, by itself or for what the bot did, is
    /// heard of a moment after it.
    pub(super) fn is_empty_for_sure(&self, inventory: &Inventory, slot: HotbarSlot) -> bool {
        let index = Player::HOTBAR_SLOTS.start() + usize::from(slot.get());
        let stack = (u16::try_from(index).ok())
            .and_then(|index| LiveSlot::try_new(index).ok())
            .filter(|_| self.entered && !self.predicted.holds(index))
            .and_then(|slot| self.copy_of(slot))
            .and_then(|copy| held_in(inventory, copy, slot_in(inventory, copy, index)?));
        stack == Some(&ItemStack::Empty)
    }

    /// Where `slot` is as the server last told it; `None` if it isn't known.
    fn copy_of(&self, slot: LiveSlot) -> Option<Within> {
        let (told, copy) = match self.open {
            None => (self.window_0, Within::Window0),
            Some(open) => (open.told, open.told_in.copy()),
        };
        (told.without(self.doubted))
            .holds(usize::from(slot.get()))
            .then_some(copy)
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
/// slot that holds something is looked into. `None` while nobody knows which
/// hotbar slot the server has selected: then no slot is known.
pub(crate) fn own_slots(world: &World, bot: Entity) -> Option<Known> {
    let (menus, inventory) = (world.get::<Menus>(bot)?, world.get::<Inventory>(bot)?);
    let own = &menus.own;
    let held = own.held.filter(|_| own.entered)?;
    let slots = LiveSlot::all()
        .filter_map(|slot| {
            let copy = own.copy_of(slot)?;
            let at = slot_in(inventory, copy, usize::from(slot.get()))?;
            let stack = held_in(inventory, copy, at)?;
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

/// Which slot of azalea's `copy` slot `index` of window 0 is.
fn slot_in(inventory: &Inventory, copy: Within, index: usize) -> Option<usize> {
    match copy {
        Within::Window0 => Some(index),
        Within::Screen => {
            let menu = inventory.container_menu.as_deref()?;
            Some(menu.player_slots_range().start() + index.checked_sub(WINDOW_0_FIRST)?)
        }
    }
}
