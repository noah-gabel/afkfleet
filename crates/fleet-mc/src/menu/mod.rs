//! A scripted mode's screens, clicks and sign editors (Plan.md P16.8 to
//! P16.10; ADR-0036, M2, M3, M7, M8, M16, R1; ADR-0050, ADR-0051).
//!
//! fleet-core decides (`script::menu`): [`ClickGate`] lets one action out
//! at a time and gives each its fate, an action's guard lets it out only
//! onto the screen, state and whole items its hook saw, and [`SignDesk`]
//! answers only the editor the server opened last, once. This module feeds
//! them what the server sends and asks them before it sends anything, on
//! the session's host thread.
//!
//! - **What the server sends** ([`read_packets`], in `Update`, after
//!   azalea's own handlers ran in `PreUpdate`): a screen opened, its whole
//!   content, a slot, the cursor, a merchant's trades, a close, the
//!   barrier's reply, a sign editor, a world change; a death from azalea's
//!   `DeathEvent`. **Each window keeps its own state ID** (P16.8), from
//!   the content and slot packets a vanilla client applies to it: azalea
//!   keeps one for every window, set only from a slot packet of the window
//!   it has open (window 0 while none is) and never from a whole content.
//! - **What azalea couldn't read** ([`Unread`], ADR-0062) comes in its place
//!   among them. If it's about the bot's screens ([`lost`]), the gate lets
//!   no action out until the server opens a screen again or sends the whole
//!   content of the open one, as it says: the bot is still shown what was
//!   there before, and may close it.
//! - **What azalea leaves out is put right** on its `Inventory`, so the
//!   snapshot and the prediction start from what a vanilla client shows:
//!   the cursor that a whole content or `SetCursorItem` carries, a
//!   `SetPlayerInventory`, and a hotbar slot of window 0 in the open
//!   screen's copy of the bot's slots.
//! - **A screen azalea lays out otherwise than the server** shows no slot
//!   ([`ScreenKind::shows_slots`]; fleet-mc's own list of them on azalea's
//!   `Menu` is [`laid_out_otherwise`]). A jukebox's (26.4) has 27 slots of
//!   its own on the server and 1 in azalea 0.17.0, so azalea puts the
//!   server's slots in the wrong places; a lectern's has its book alone on
//!   a vanilla 26.4.1 server and the book and the bot's 36 in azalea, so
//!   azalea's copy of the bot's slots stays as its opening left it, empty,
//!   and its close copies that into window 0. While one is open, fleet-mc
//!   keeps the bot's 36 slots itself from what the server sends, and puts
//!   azalea's copy right at the end of each frame in which either was
//!   written, a slot only where it differs ([`settle`]), until azalea's
//!   copy of the screen is closed.
//! - **Snapshots** (`read`): the screen and the inventory as fleet-core's
//!   types.
//! - **Sending** (`send`): an action only after the gate allowed it at the
//!   moment of sending, one packet with azalea's prediction (two of its
//!   gaps put right) and the statistics request right behind it; a close,
//!   with the statistics request behind it too; a sign's answer only
//!   through the desk.
//! - **A screen that opens before the reply to the bot's own close** isn't
//!   open (ADR-0036, R1): a server's close handler closes whatever is
//!   open, whichever window the close names, so that close may have closed
//!   it on the server. The bot closes it too at the frame's end
//!   ([`close_too`]), with a barrier of its own, and has none open; the
//!   script never hears of it, as of a screen that closes before its
//!   opening was read. A sign editor isn't a screen to the server, and no
//!   close ends it.
//! - **A chat line waits for the server's reply** to the bot's close and to
//!   its action ([`reply_owed`], `actions::chat`): a server may run a
//!   command ahead of them, and the command's screen would then be one that
//!   opened before the reply.
//! - **A chat line and the slot in the bot's hand keep their order**
//!   ([`line`]): a line behind a selection waits until the server has said
//!   that it read the slot's name, and a selection behind a line until it has
//!   read the line. Neither outlives the game it was asked for in
//!   ([`games`]): a proxy may move the bot to another server meanwhile.
//! - **Keys and buttons** (M8): a screen opening lets go of all of them,
//!   and none goes down while it's open ([`screen_open`]). A sign editor
//!   holds none back: the server never sees a client's sign screen.
//! - **The hotbar slot in the bot's hand** ([`hand`]) is named to the server
//!   where the two may differ and azalea says nothing: after a death on a
//!   vanilla server above all. What the drop key takes from it leaves the
//!   bot's own copy, since the server says nothing of it.
//! - **A batch of shift-clicks of several groups** (ADR-0058): its first
//!   group goes out in the job that lets it out, as a click does (`send`);
//!   then each game tick ([`pace`]) its next group, at least a tick after
//!   the group before, and its barrier after its last move. It runs before
//!   azalea's systems that read the inventory in the tick (`connector::app`
//!   pins the order). Every way a screen ends ends it, its barrier sent then
//!   ([`Menus::end_batch`]): the server's close, another screen, a sign
//!   editor, a death, a world change; the bot's own close sends it before
//!   the close. A packet of the screen's that couldn't be read ends it too.
//! - **Unanswered** ([`expire`], every game tick): an action whose
//!   barrier had no reply in 5 s.
//!
//! The events reach the actor through the session's bridge, bounded as
//! ADR-0051 says.

mod canon;
mod games;
mod hand;
mod line;
mod lost;
mod own;
#[cfg(test)]
mod pins;
mod quick;
mod read;
mod send;
#[cfg(test)]
mod tests;
mod translator;

use core::iter::Peekable;
use std::sync::Arc;
use std::time::{Duration, Instant};

use azalea::InGameState;
use azalea::app::{App, Plugin, Update};
use azalea::core::tick::GameTick;
// The `Component` derive names its crate as `bevy_ecs`, which fleet-mc only
// has through azalea.
use azalea::client_inventory::equipment_effects::collect_equipment_changes;
use azalea::client_inventory::{ClientsideCloseContainerEvent, ensure_has_sent_carried_item};
use azalea::ecs as bevy_ecs;
use azalea::ecs::change_detection::{DetectChanges as _, Mut};
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::lifecycle::Add;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::ecs::query::{Has, With};
use azalea::ecs::schedule::IntoScheduleConfigs as _;
use azalea::ecs::system::{Commands, Query, Res};
use azalea::ecs::world::World;
use azalea::entity::LocalEntity;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::{Health, SleepingPos};
use azalea::interact::handle_start_use_item_queued;
use azalea::inventory::{Menu, Player};
use azalea::loading::player_loaded_packet;
use azalea::mining::MiningSystems;
use azalea::packet::game::{DeathEvent, ReceiveGamePacketEvent, SendGamePacketEvent};
use azalea::physics::PhysicsSystems;
use azalea::protocol::common::sign_text_slot::SignTextSlot;
use azalea::protocol::packets::game::s_client_command::Action as ClientCommandAction;
use azalea::protocol::packets::game::s_player_action::Action as PlayerAction;
use azalea::protocol::packets::game::{
    ClientboundContainerSetContent, ClientboundContainerSetSlot, ClientboundGamePacket,
    ClientboundMerchantOffers, ClientboundSetPlayerInventory, ServerboundContainerClose,
    ServerboundGamePacket,
};
use azalea::registry::item::ItemStack;
use chrono::{DateTime, Utc};
use fleet_core::mode::GameAction;
use fleet_core::script::menu::{
    ClickGate, ClickResult, Lost, Opening, Screen, ScreenId, ScreenKind, SignDesk, SignSide,
    StateId, TradeOffer, WindowId, Word,
};
use fleet_core::script::{Input, MouseButton, Stopwatch};
use tokio::sync::watch;
use tracing::debug;

pub(crate) use self::games::Games;
pub(crate) use self::hand::{Dropped, drop_from_the_hand, name_before_an_action};
use self::line::Hand;
pub(crate) use self::line::{
    HandForALine, hand_for_a_line, hands_were_swapped, selected_by_the_fleet, unread_line,
};
pub(crate) use self::lost::placed;
use self::own::OwnSlots;
pub(crate) use self::own::own_slots;
pub(crate) use self::read::view;
#[cfg(any(test, feature = "fuzzing"))]
pub(crate) use self::read::{TITLE_CHARS, read_items, read_offers};
pub(crate) use self::send::command;
#[cfg(test)]
pub(crate) use self::send::perform;
use crate::actions::in_game;
use crate::events::{BridgeControl, MenuReport, render_within};
use crate::unread::Unread;

/// The OS's monotonic clock, from the moment it's made.
#[derive(Debug)]
pub(crate) struct Monotonic(Instant);

impl Monotonic {
    pub(crate) fn new() -> Self {
        Self(Instant::now())
    }
}

impl Stopwatch for Monotonic {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

/// On the bot: its screens, its clicks and its sign editor.
#[derive(Component, Debug)]
pub(crate) struct Menus {
    /// One action at a time, and each its fate.
    gate: ClickGate,
    /// Only the editor the server opened last is answered, once.
    desk: SignDesk,
    /// The state the server last gave window 0, the bot's own inventory.
    inventory_state: StateId,
    /// What fleet-mc keeps of the open screen beside the gate.
    screen: Option<Open>,
    /// What an action's wait and a batch's pace are measured by: a monotonic
    /// clock, so a clock set back never makes an action unanswered early or
    /// late. A test hands in one that moves only as it says.
    clock: Box<dyn Stopwatch>,
    /// The session's bridge, for the events.
    reports: BridgeControl,
    /// The bot's 36 slots as the server last gave them, where azalea's copy
    /// can't hold them: from the opening of a screen azalea lays out
    /// otherwise until a frame ends with azalea's copy of it closed
    /// ([`settle`]), or until the bot closes it.
    kept: Option<Box<BotsSlots>>,
    /// Whether azalea's copy of a screen that ended in the frame is still
    /// open: it's closed once the frame's packets were read, unless one of
    /// them opened another screen, which took its place.
    closing: bool,
    /// What's left of a batch of shift-clicks after its first group, which
    /// goes out over the game ticks to come ([`pace`]); while it's kept, the
    /// gate owes its barrier.
    batch: Option<Box<send::Paced>>,
    /// Which of the bot's own slots the server told, and where, for its live
    /// facts.
    own: OwnSlots,
    /// Told of each barrier's reply, for a chat line that waits for one
    /// ([`reply_owed`], [`hand_for_a_line`]) and a selection behind a line; and
    /// of the start and the end of a move, where neither waits on ([`Games`]).
    replies: watch::Sender<()>,
    /// The slot the fleet selected, and the last chat line: which goes ahead
    /// of the other ([`line`]).
    hand: Hand,
    /// Whether a reply is the server's own word: unless a Bedrock bot's
    /// translator said that the server never answers ([`translator`]). It holds
    /// until the translator says otherwise, as it does at each change.
    server_answers: bool,
}

/// How many of the bot's slots a screen shows: its inventory's 27 and its
/// hotbar's 9.
const BOTS_SLOTS: usize = 36;
/// Where they start in window 0.
const WINDOW_0_FIRST: usize = *Player::INVENTORY_SLOTS.start();

/// The bot's slots in a screen's order: the inventory's 27, then the
/// hotbar.
type BotsSlots = [ItemStack; BOTS_SLOTS];

/// Which of the bot's 36 slots window 0's slot `index` is.
fn of_window_0(index: usize) -> Option<usize> {
    index
        .checked_sub(WINDOW_0_FIRST)
        .filter(|kept| *kept < BOTS_SLOTS)
}

/// Whether azalea 0.17.0 lays `menu` out otherwise than a vanilla 26.4.1
/// server: the jukebox's and the lectern's, the screens fleet-core shows no
/// slot of (a test holds the two lists equal).
fn laid_out_otherwise(menu: &Menu) -> bool {
    matches!(menu, Menu::Jukebox { .. } | Menu::Lectern { .. })
}

/// Where a vanilla 26.4.1 server's window of a screen azalea lays out
/// otherwise has the bot's 36 slots, if it has them: a jukebox's after its
/// 27, a lectern's nowhere (its book alone).
const fn servers_bots_slots(kind: ScreenKind) -> Option<usize> {
    match kind {
        ScreenKind::Jukebox => Some(27),
        _ => None,
    }
}

/// Which of the bot's 36 slots the open screen's slot `index` is, for a
/// screen azalea lays out otherwise, as the server numbers it.
fn of_screen(kind: ScreenKind, index: usize) -> Option<usize> {
    if kind.shows_slots() {
        return None;
    }
    index
        .checked_sub(servers_bots_slots(kind)?)
        .filter(|kept| *kept < BOTS_SLOTS)
}

/// The screen that's open, as fleet-mc keeps it.
#[derive(Debug, Clone)]
struct Open {
    id: ScreenId,
    kind: ScreenKind,
    /// The title as the server gave it, rendered within its budget;
    /// fleet-core cleans it when a snapshot is taken.
    title: String,
    /// The state the server last gave its window. The inventory's is
    /// [`Menus::inventory_state`].
    state: StateId,
    /// A merchant's trades, as it last sent them.
    offers: Vec<TradeOffer>,
}

impl Menus {
    /// Whether a screen is open: no key or button goes down then
    /// (ADR-0036, M8).
    pub(crate) const fn screen_is_open(&self) -> bool {
        self.screen.is_some()
    }

    fn new(reports: BridgeControl) -> Self {
        Self {
            gate: ClickGate::new(),
            desk: SignDesk::new(),
            inventory_state: StateId::new(0),
            screen: None,
            clock: Box::new(Monotonic::new()),
            reports,
            kept: None,
            closing: false,
            batch: None,
            own: OwnSlots::default(),
            replies: watch::Sender::new(()),
            hand: Hand::default(),
            server_answers: true,
        }
    }

    /// The bot enters a world: whatever the server said of its slots and its
    /// hand before is over. What the bot said may still be on its way there.
    ///
    /// A chat line that waits for the login asks again
    /// ([`line::Hand::entered_a_world`]).
    fn entered_a_world(&mut self) {
        self.own.entered_a_world();
        self.hand.entered_a_world();
        self.replies.send_replace(());
    }

    /// The server configures the bot anew: the game it was in is over, and so
    /// is every wait for a reply of it ([`ClickGate::starts_anew`]). A chat line
    /// or a selection that waits for one is refused at once ([`Games`]).
    fn starts_anew(&mut self) {
        let result = self.gate.starts_anew();
        if let Some(result) = result {
            self.fate(result);
        }
        self.own.entered_a_world();
        self.hand.starts_anew();
        self.replies.send_replace(());
    }

    /// Whether the bot is in the game and no server has placed it in a world
    /// yet, after a configuration.
    fn login_due(&self) -> bool {
        self.hand.login_due()
    }

    /// The pending action ended with `result`: reported, and its slots with
    /// it.
    fn fate(&mut self, result: ClickResult) {
        self.own.ended(result.fate);
        self.reports.menu(MenuReport::Clicked(result));
    }

    /// Ends a batch spread over ticks, if one is kept: nothing more of it
    /// goes out but its barrier, which the gate counts here and `commands`
    /// sends, ahead of anything counted after it (ADR-0058, S5). Not even
    /// that goes out if the frame took the bot out of the game (Plan.md
    /// P18.33).
    fn end_batch(&mut self, commands: &mut Commands, bot: Entity) {
        let Some(paced) = self.batch.take() else {
            return;
        };
        let at = self.now();
        if self.gate.end_batch(at, paced.sure) {
            debug!("a batch ended with its screen");
            commands.queue(move |world: &mut World| {
                if in_game(world, bot, "barrier").is_ok() {
                    world.trigger(SendGamePacketEvent::new(bot, send::barrier()));
                }
            });
        }
    }

    /// Keeps the bot's 36 slots from here on, since a screen opens that azalea
    /// lays out otherwise: the ones kept already, or window 0's.
    ///
    /// What the frame told before this opening is newer than either: a close
    /// may have taken it from window 0 since, and another screen in between
    /// told it in its own window.
    fn keep_all(&mut self, inventory: &Inventory) {
        let mut slots = (self.kept.take()).unwrap_or_else(|| Box::new(bots_slots(inventory)));
        for (index, stack) in self.own.told_so_far() {
            if let Some(slot) = slots.get_mut(index) {
                slot.clone_from(stack);
            }
        }
        self.kept = Some(slots);
    }

    /// Keeps `stack` as the bot's slot `index` of 36, while they're kept.
    fn keep(&mut self, index: usize, stack: &ItemStack) {
        if let Some(slot) = self
            .kept
            .as_deref_mut()
            .and_then(|kept| kept.get_mut(index))
        {
            *slot = stack.clone();
        }
    }

    /// The open screen's kind.
    fn open_kind(&self) -> Option<ScreenKind> {
        self.screen.as_ref().map(|open| open.kind)
    }

    /// Now, on the clock the gate's waits are measured by.
    fn now(&self) -> DateTime<Utc> {
        fleet_core::time::add(DateTime::<Utc>::UNIX_EPOCH, self.clock.elapsed())
    }

    /// The open screen's window, if it's one the server opened.
    fn container(&self) -> Option<WindowId> {
        self.screen
            .as_ref()
            .filter(|open| open.kind != ScreenKind::Inventory)
            .map(|open| open.id.window())
    }

    /// Whether the open screen is the bot's own inventory.
    fn inventory_open(&self) -> bool {
        self.screen
            .as_ref()
            .is_some_and(|open| open.kind == ScreenKind::Inventory)
    }

    /// Reports that the open screen's content changed.
    fn updated(&self) {
        if let Some(open) = &self.screen {
            self.reports.menu(MenuReport::Updated(open.id));
        }
    }

    /// A screen opened in `window`: a new screen, whatever was open, and a
    /// sign editor ends with it (ADR-0050, B7). The screen it replaces is
    /// reported closed.
    ///
    /// Before the reply to the bot's own close, it isn't open
    /// ([`Opening::CloseToo`]): that close may have closed it on the
    /// server. Then it's never reported, nothing is open, and the frame's
    /// end closes it too ([`close_too`]); `None` says so.
    ///
    /// A batch spread over ticks ends first, its barrier queued on
    /// `commands`.
    fn opened(
        &mut self,
        window: WindowId,
        kind: ScreenKind,
        title: String,
        commands: &mut Commands,
        bot: Entity,
    ) -> Option<ScreenId> {
        self.end_batch(commands, bot);
        self.desk.ended();
        if let Some(old) = self.screen.take() {
            self.reports.menu(MenuReport::Closed(old.id));
        }
        // azalea's copy of a screen that ended before it in the frame is
        // this one's now.
        if core::mem::take(&mut self.closing) {
            self.own.never_copied_back();
        }
        let id = match self.gate.server_opened(window) {
            Opening::Open(id) => id,
            Opening::CloseToo(window) => {
                self.own.opened_and_closes_too(window, kind);
                return None;
            }
        };
        self.screen = Some(Open {
            id,
            kind,
            title,
            state: StateId::new(0),
            offers: Vec::new(),
        });
        self.own.opened(window, kind);
        self.reports.menu(MenuReport::Opened(id));
        Some(id)
    }

    /// The open screen is gone: the server closed it, a sign editor took
    /// its place, or the bot died or changed worlds. A batch spread over
    /// ticks ends first, its barrier queued on `commands`. Returns whether it
    /// was one the server opened.
    fn gone(&mut self, commands: &mut Commands, bot: Entity) -> bool {
        self.end_batch(commands, bot);
        self.gate.closed();
        self.own.closed();
        let was_the_servers = self.container().is_some();
        if let Some(old) = self.screen.take() {
            self.reports.menu(MenuReport::Closed(old.id));
        }
        was_the_servers
    }

    /// The server sent the packet `name`, which is about the bot's screens
    /// and which azalea couldn't read (ADR-0062): what `lost` says is no
    /// longer known, and the gate lets nothing out but a close until it is.
    /// A batch spread over ticks ends first, its barrier queued on
    /// `commands`: its next move would go onto a slot nobody knows.
    fn unreadable(&mut self, name: Option<&str>, lost: Lost, commands: &mut Commands, bot: Entity) {
        self.end_batch(commands, bot);
        self.gate.unreadable(lost);
        self.own.lost(name);
        self.hand.lost(name);
        // A content makes the screen sure again, and no content brings a
        // merchant's trades: the ones before are gone for good.
        if name == Some(lost::TRADES)
            && let Some(open) = &mut self.screen
            && !open.offers.is_empty()
        {
            open.offers.clear();
            self.updated();
        }
    }

    /// A merchant's trades, if its screen is the open one.
    fn trades(&mut self, offers: &ClientboundMerchantOffers) {
        if self.container() != Some(WindowId::new(offers.container_id)) {
            return;
        }
        // One read, and only the trades a screen keeps.
        let mut budget = canon::Budget::read();
        let read: Vec<_> = (offers.offers.iter())
            .filter_map(|offer| read::offer_within(offer, &mut budget))
            .take(Screen::MAX_OFFERS)
            .collect();
        if let Some(open) = &mut self.screen {
            open.offers = read;
        }
        self.updated();
    }

    /// A whole content, `packet`'s: azalea put the items in; the state and
    /// the cursor are fleet-mc's.
    fn content(
        &mut self,
        inventory: &mut Inventory,
        packet: &Arc<ClientboundGamePacket>,
        content: &ClientboundContainerSetContent,
    ) {
        let window = WindowId::new(content.container_id);
        let state = StateId::new(content.state_id);
        let slots = content.items.len();
        // The bot's slots in the content, as the server numbers them.
        let bots = if window == WindowId::INVENTORY {
            self.inventory_state = state;
            self.own.told_window_0(packet, slots);
            // A vanilla client's window 0 carries its own cursor; it's the
            // one shown while no server screen is open.
            if self.container().is_none() {
                inventory.carried = content.carried_item.clone();
            }
            // azalea puts window 0's whole content into its copy, whatever
            // screen is open.
            Some(WINDOW_0_FIRST)
        } else if self.container() == Some(window)
            && let Some(open) = &mut self.screen
        {
            open.state = state;
            inventory.carried = content.carried_item.clone();
            self.own.told_container(packet, slots);
            (!open.kind.shows_slots())
                .then(|| servers_bots_slots(open.kind))
                .flatten()
        } else {
            self.own.told_elsewhere(packet, window, 0..slots);
            return;
        };
        if let Some(first) = bots {
            for (index, stack) in content
                .items
                .iter()
                .skip(first)
                .take(BOTS_SLOTS)
                .enumerate()
            {
                self.keep(index, stack);
            }
        }
        self.gate.content(window);
        if self.shows(window) {
            self.updated();
        }
    }

    /// Whether the open screen shows `window`'s content.
    fn shows(&self, window: WindowId) -> bool {
        if window == WindowId::INVENTORY {
            self.inventory_open()
        } else {
            self.container() == Some(window)
        }
    }

    /// A slot packet, as a vanilla client applies it: the cursor, a hotbar
    /// slot of window 0 at any time, another slot of window 0 only while
    /// no server screen is open, and a slot of the open screen. One thing a
    /// vanilla client leaves out is taken too:
    /// [`beside_a_screen`](Self::beside_a_screen).
    fn slot(
        &mut self,
        inventory: &mut Inventory,
        packet: &Arc<ClientboundGamePacket>,
        slot: &ClientboundContainerSetSlot,
    ) {
        let window = WindowId::new(slot.container_id);
        let state = StateId::new(slot.state_id);
        let index = usize::from(slot.slot);
        match slot.container_id {
            // The cursor, which azalea sets itself.
            -1 => {
                self.gate.cursor();
                self.updated();
            }
            0 => {
                let hotbar = Player::is_hotbar_slot(index);
                if self.container().is_some() && !hotbar {
                    self.beside_a_screen(packet, index);
                    return;
                }
                self.own.told_slot(packet, index);
                self.inventory_state = state;
                if hotbar {
                    // A vanilla client's screens show the bot's own slots,
                    // not a copy of them: the open screen's hotbar is window
                    // 0's.
                    mirror_hotbar(inventory, index, &slot.item_stack);
                }
                if let Some(kept) = of_window_0(index) {
                    self.keep(kept, &slot.item_stack);
                }
                self.gate.slot(window, slot.slot);
                if self.screen.is_some() {
                    self.updated();
                }
            }
            _ if self.container() == Some(window) => {
                if let Some(open) = &mut self.screen {
                    open.state = state;
                }
                if let Some(kept) = self.open_kind().and_then(|kind| of_screen(kind, index)) {
                    self.keep(kept, &slot.item_stack);
                }
                self.own.told_in_container(packet, index);
                self.gate.slot(window, slot.slot);
                self.updated();
            }
            _ => self.own.told_elsewhere(packet, window, index..index + 1),
        }
    }

    /// A slot of window 0 that isn't the hotbar's, `packet`'s, while a
    /// server's screen is open. azalea leaves it out, as a vanilla client
    /// does. **The armor's and the offhand's are taken:** a Paper server
    /// tells them there when they change, and says nothing more of them
    /// after the close, so window 0 would keep what the bot wore before.
    /// They're put into it at the frame's end ([`OwnSlots::settle`]), for
    /// what a script reads and for the bot's live facts; nothing of the open
    /// screen or of its clicks hears of it.
    fn beside_a_screen(&mut self, packet: &Arc<ClientboundGamePacket>, index: usize) {
        if Player::ARMOR_SLOTS.contains(&index) || index == Player::OFFHAND_SLOT {
            self.own.told_slot(packet, index);
        } else {
            self.own.left_out(packet, index);
        }
    }

    /// A slot of the bot's own inventory, which azalea leaves out: it's
    /// put into window 0 and into the open screen's copy of the bot's
    /// slots, as a vanilla client shows it in both.
    fn player_slot(
        &mut self,
        inventory: &mut Inventory,
        packet: &Arc<ClientboundGamePacket>,
        slot: &ClientboundSetPlayerInventory,
    ) {
        let Some(own) = usize::try_from(slot.slot).ok().and_then(inventory_index) else {
            return;
        };
        if let Some(stack) = inventory.inventory_menu.slot_mut(own) {
            *stack = slot.contents.clone();
        }
        if let Some(kept) = of_window_0(own) {
            self.keep(kept, &slot.contents);
        }
        self.own.told_slot(packet, own);
        let in_screen = if own == Player::OFFHAND_SLOT || own < *Player::INVENTORY_SLOTS.start() {
            None
        } else {
            inventory.container_menu.as_mut().and_then(|menu| {
                let at =
                    menu.player_slots_range().start() + (own - Player::INVENTORY_SLOTS.start());
                menu.slot_mut(at).map(|stack| (at, stack))
            })
        };
        self.gate
            .slot(WindowId::INVENTORY, u16::try_from(own).unwrap_or(u16::MAX));
        if let Some((at, stack)) = in_screen {
            *stack = slot.contents.clone();
            if let Some(window) = self.container() {
                self.gate
                    .slot(window, u16::try_from(at).unwrap_or(u16::MAX));
            }
        }
        if self.screen.is_some() {
            self.updated();
        }
    }
}

/// Where a slot of the bot's inventory, as a `SetPlayerInventory` numbers
/// it (the hotbar 0 to 8, the rest 9 to 35, the armour 36 to 39 from the
/// feet up, the offhand 40), is in window 0.
fn inventory_index(slot: usize) -> Option<usize> {
    match slot {
        0..=8 => Some(Player::HOTBAR_SLOTS.start() + slot),
        9..=35 => Some(slot),
        36..=39 => Some(Player::ARMOR_SLOTS.end() - (slot - 36)),
        40 => Some(Player::OFFHAND_SLOT),
        _ => None,
    }
}

/// Puts a hotbar slot of window 0, numbered as window 0 numbers it, into
/// the open screen's copy of the bot's hotbar.
fn mirror_hotbar(inventory: &mut Inventory, index: usize, stack: &ItemStack) {
    let Some(menu) = inventory.container_menu.as_mut() else {
        return;
    };
    let at = menu.hotbar_slots_range().start() + (index - Player::HOTBAR_SLOTS.start());
    if let Some(slot) = menu.slot_mut(at) {
        *slot = stack.clone();
    }
}

/// Keeps the bot's screens, its clicks and its sign editor; see the
/// [module docs](self).
pub(crate) struct MenuPlugin(pub(crate) BridgeControl);

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let reports = self.0.clone();
        // azalea registers both; registering them again is a no-op, and it
        // lets the plugin work on its own.
        app.add_message::<ReceiveGamePacketEvent>()
            .add_message::<DeathEvent>()
            .init_resource::<Unread>()
            // The session's own count takes this one's place, if there's a
            // session (`connector::driver`).
            .init_resource::<Games>()
            .add_observer(
                move |spawned: On<Add<LocalEntity>>, mut commands: Commands| {
                    commands
                        .entity(spawned.entity)
                        .insert(Menus::new(reports.clone()));
                },
            )
            // The bot names its selected hotbar slot to the server, whoever
            // selected it: azalea sends it in the next tick, unless it named
            // the same one last, and then `hand` does where it must. And it
            // says when its client has loaded. A chat line goes out here too,
            // whoever sent it, and so does every other word the gate counts.
            // azalea sends a packet only in the game.
            .add_observer(
                |sent: On<SendGamePacketEvent>, mut bots: Query<&mut Menus, With<InGameState>>| {
                    let Ok(mut menus) = bots.get_mut(sent.sent_by) else {
                        return;
                    };
                    match &sent.packet {
                        ServerboundGamePacket::SetCarriedItem(held) => {
                            menus.slot_named(held.slot);
                        }
                        ServerboundGamePacket::ClientCommand(command)
                            if command.action == ClientCommandAction::RequestStats =>
                        {
                            menus.statistics_asked();
                        }
                        // The server's slots may hold something else than the
                        // bot's until it has read one of them.
                        ServerboundGamePacket::PlayerAction(action)
                            if matches!(
                                action.action,
                                PlayerAction::DropItem | PlayerAction::DropAllItems
                            ) =>
                        {
                            menus.gate.said(Word::HeldItem);
                        }
                        ServerboundGamePacket::Chat(_)
                        | ServerboundGamePacket::ChatCommand(_)
                        | ServerboundGamePacket::ChatCommandSigned(_) => menus.line_sent(),
                        ServerboundGamePacket::PlayerLoaded(_) => menus.own.told_the_load(),
                        _ => {}
                    }
                },
            )
            // A death of the frame first, then its packets in order: both
            // end a screen, and a screen the server opens after a death
            // stays open. Then azalea's copies of the bot's slots put right,
            // once the closes they asked for ran. All before the one azalea
            // system of the frame that reads the inventory, so it reads it
            // as put right.
            .add_systems(
                Update,
                (
                    deaths.after(azalea::packet::death_event_on_0_health),
                    read_packets,
                    sleep,
                    settle,
                )
                    .chain()
                    .before(azalea::pathfinder::path_found_listener),
            )
            // A batch's later group goes out as its first did, in a job
            // before the tick: so ahead of everything in the tick that reads
            // the inventory, which then reads it as the group left it, and
            // of what the tick sends. That's azalea's mining (the held
            // tool), its use of the held item, its physics (a worn elytra),
            // the held slot it sends and what the equipment changes.
            //
            // The bot's hotbar slot, where azalea doesn't name it, or names it
            // only behind the start of mining, goes out ahead of all of it
            // too, and right behind the word that the bot's client has
            // loaded: so the server has it before the first thing the bot
            // does with what it holds.
            .add_systems(
                GameTick,
                (
                    hand::name_the_slot.after(player_loaded_packet),
                    pace,
                    expire,
                )
                    .chain()
                    .before(MiningSystems)
                    .before(handle_start_use_item_queued)
                    .before(PhysicsSystems)
                    .before(ensure_has_sent_carried_item)
                    .before(collect_equipment_changes),
            );
    }
}

/// Reads the frame's packets for the bot's screens, in the order they
/// came, after azalea's own handlers; and in their places among them, the
/// ones azalea couldn't read ([`Unread`]), which are its one bot's.
fn read_packets(
    mut commands: Commands,
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    games: Res<Games>,
    mut bots: Query<Screens, With<LocalEntity>>,
    healths: Query<&Health, With<LocalEntity>>,
    beds: Query<&SleepingPos, With<LocalEntity>>,
) {
    let mut lost = unread.into_inner().places().peekable();
    let games = games.into_inner();
    for (before, received) in packets.read().enumerate() {
        read_lost(&mut lost, before, &mut commands, &mut bots);
        let bot = received.entity;
        let Ok((_, mut menus, inventory, _)) = bots.get_mut(bot) else {
            continue;
        };
        // The server configures the bot anew. azalea has taken its inventory
        // away already, and gives it one of empty slots at the
        // configuration's end, before the next server has said anything.
        if let ClientboundGamePacket::StartConfiguration(_) = &*received.packet {
            ended(&mut menus, &mut commands, bot);
            // Before whoever waits for a reply hears of it.
            games.next();
            menus.starts_anew();
        }
        let Some(mut inventory) = inventory else {
            continue;
        };
        match &*received.packet {
            ClientboundGamePacket::OpenScreen(open) => {
                let kind = read::screen_kind(open.menu_type);
                let title = render_within(&open.title, read::TITLE_CHARS).text;
                let window = WindowId::new(open.container_id);
                if menus
                    .opened(window, kind, title, &mut commands, bot)
                    .is_none()
                {
                    debug!(
                        window = window.get(),
                        "a screen opened before the reply to the bot's own close: closed too"
                    );
                    close_too(&mut commands, bot, window);
                    continue;
                }
                if !kind.shows_slots() {
                    menus.keep_all(&inventory);
                }
                let_go(&mut commands, bot);
            }
            ClientboundGamePacket::ContainerSetContent(content) => {
                menus.content(&mut inventory, &received.packet, content);
            }
            ClientboundGamePacket::ContainerSetSlot(slot) => {
                menus.slot(&mut inventory, &received.packet, slot);
            }
            ClientboundGamePacket::SetCursorItem(cursor) => {
                inventory.carried = cursor.contents.clone();
                menus.gate.cursor();
                menus.updated();
            }
            ClientboundGamePacket::SetPlayerInventory(slot) => {
                menus.player_slot(&mut inventory, &received.packet, slot);
            }
            ClientboundGamePacket::MerchantOffers(offers) => {
                menus.trades(offers);
            }
            // azalea closes its own copy, whatever the window.
            ClientboundGamePacket::ContainerClose(_) => {
                menus.own.closed_by_the_server();
                menus.gone(&mut commands, bot);
                menus.closing = false;
            }
            ClientboundGamePacket::OpenSignEditor(sign) => {
                // A vanilla client's sign screen takes the screen's place
                // (ADR-0050, B7): closed on the client, with nothing sent.
                menus.closing |= menus.gone(&mut commands, bot);
                let side = match sign.slot {
                    SignTextSlot::Front => SignSide::Front,
                    SignTextSlot::Back => SignSide::Back,
                };
                let editor = menus.desk.opened(crate::script::block(sign.pos), side);
                menus.reports.menu(MenuReport::SignOpened(editor));
            }
            ClientboundGamePacket::AwardStats(_) => {
                let lives = healths.get(bot).is_ok_and(|health| **health > 0.0);
                let sleeps = beds.get(bot).is_ok_and(|bed| bed.is_some());
                if let Some(result) = menus.answered(lives && !sleeps) {
                    debug!(fate = %result.fate, slot = ?result.slot, "a click's barrier was answered");
                    menus.fate(result);
                }
                menus.replies.send_replace(());
            }
            ClientboundGamePacket::Login(_) => {
                ended(&mut menus, &mut commands, bot);
                // Into the running game, without a configuration before it.
                if !menus.login_due() {
                    games.next();
                }
                menus.entered_a_world();
            }
            ClientboundGamePacket::Respawn(respawn) => {
                ended(&mut menus, &mut commands, bot);
                menus.own.respawned(respawn.data_to_keep);
                if respawn.data_to_keep == 0 {
                    menus.hand.made_anew();
                }
            }
            ClientboundGamePacket::SetHeldSlot(held) => menus.servers_slot(held.slot),
            ClientboundGamePacket::CustomPayload(told) => menus.told_on_a_channel(told),
            // A mount's, which azalea leaves out: the bot has no such window.
            ClientboundGamePacket::MountScreenOpen(_) => menus.own.opened_unseen(),
            _ => {}
        }
    }
    read_lost(&mut lost, usize::MAX, &mut commands, &mut bots);
    close_ended(&mut commands, &mut bots);
}

/// Notes at the end of the frame's packets whether the bot sleeps: a server
/// may take no hotbar slot from it then ([`line`]).
fn sleep(mut bots: Query<(&mut Menus, &SleepingPos), With<LocalEntity>>) {
    for (mut menus, bed) in &mut bots {
        // Read first: a frame that changes nothing marks nothing changed.
        if menus.hand.slept != bed.is_some() {
            menus.sleeps(bed.is_some());
        }
    }
}

/// Closes azalea's copies of the screens that ended in the frame, once no
/// packet of it can put another screen in their place.
fn close_ended(commands: &mut Commands, bots: &mut Query<Screens, With<LocalEntity>>) {
    for (bot, mut menus, inventory, _) in bots {
        if !menus.closing {
            continue;
        }
        menus.closing = false;
        // azalea's close needs one: a bot the server configures has none.
        if inventory.is_some() {
            commands.trigger(ClientsideCloseContainerEvent { entity: bot });
        }
    }
}

/// What [`read_packets`] reads and writes of a bot. It has no inventory
/// while the server configures it.
type Screens = (
    Entity,
    &'static mut Menus,
    Option<&'static mut Inventory>,
    Has<InGameState>,
);

/// The packets azalea couldn't read that came before the frame's game
/// packet `until`, and that are about the bot's screens or its own slots. An
/// App's reader reads its one bot's connection, so they're that bot's. One
/// without a name counts only in the game: no screen is open before it, or
/// while the server configures the bot anew.
fn read_lost<'a>(
    lost: &mut Peekable<impl Iterator<Item = (usize, Option<&'a str>)>>,
    until: usize,
    commands: &mut Commands,
    bots: &mut Query<Screens, With<LocalEntity>>,
) {
    while let Some((_, name)) = lost.next_if(|(before, _)| *before <= until) {
        let what = lost::lost(name);
        if what.is_none() && !lost::of_the_slots(name) {
            continue;
        }
        for (bot, mut menus, inventory, in_game) in &mut *bots {
            if inventory.is_none() || (name.is_none() && !in_game) {
                continue;
            }
            let Some(what) = what else {
                menus.own.lost(name);
                menus.hand.lost(name);
                continue;
            };
            debug!(
                packet = name,
                "the screen is unsure: a packet of it couldn't be read"
            );
            menus.unreadable(name, what, commands, bot);
        }
    }
}

/// Closes the screen in `window` too, at the end of the frame that opened
/// it before the reply to the bot's own close (ADR-0036, R1): a close for
/// it and the barrier behind it, which the gate counted, then azalea's
/// copy of it, if it's still the one open, as the client closes it.
///
/// azalea's close copies its copy's slots of the bot's back into window 0:
/// none here, since the screen's opening changed nothing of the bot's. What
/// the server told of them in its window is put into window 0 at the frame's
/// end ([`OwnSlots::settle`]).
fn close_too(commands: &mut Commands, bot: Entity, window: WindowId) {
    commands.queue(move |world: &mut World| {
        world.trigger(SendGamePacketEvent::new(
            bot,
            ServerboundContainerClose {
                container_id: window.get(),
            },
        ));
        world.trigger(SendGamePacketEvent::new(bot, send::barrier()));
        let Some(mut inventory) = world.get_mut::<Inventory>(bot) else {
            return;
        };
        // A later opening in the frame took its place: that one's own close
        // closes azalea's copy.
        if inventory.id != window.get() {
            return;
        }
        inventory.container_menu = None;
        world.trigger(ClientsideCloseContainerEvent { entity: bot });
    });
}

/// The bot's 36 slots in azalea's copy of window 0.
fn bots_slots(inventory: &Inventory) -> BotsSlots {
    core::array::from_fn(|index| {
        inventory
            .inventory_menu
            .slot(WINDOW_0_FIRST + index)
            .cloned()
            .unwrap_or_default()
    })
}

/// Puts azalea's copies of the bot's slots right at the end of a frame: first
/// what's kept ([`settle_kept`]), then what the frame's packets told last
/// ([`OwnSlots::settle`]).
///
/// A server chooses how large a stack is, so nothing is copied that is
/// right already: only a slot whose stack differs.
fn settle(mut bots: Query<(&mut Menus, &mut Inventory), With<LocalEntity>>) {
    for (mut menus, mut inventory) in &mut bots {
        settle_kept(&mut menus, &mut inventory);
        // Read first: a frame that told nothing writes neither.
        if menus.own.is_unsettled() {
            menus.own.settle(&mut inventory);
        }
    }
}

/// While the bot's slots are kept, puts them into window 0's copy, and into
/// the open screen's while it's one azalea lays out otherwise, whose slots of
/// its own then show nothing (fleet-mc reads none of them). Once azalea's
/// copy is closed, they're no longer kept: azalea's close copied them back.
///
/// Only a frame in which what's kept or azalea's inventory was written (a
/// packet read, azalea's own handler of one, a click, a close) is looked at.
fn settle_kept(menus: &mut Mut<'_, Menus>, inventory: &mut Mut<'_, Inventory>) {
    // Bevy marks a component changed when it's written: neither copy
    // has changed since the last frame put them right.
    if !menus.is_changed() && !inventory.is_changed() {
        return;
    }
    let Some(kept) = menus.kept.as_deref() else {
        return;
    };
    for (index, stack) in kept.iter().enumerate() {
        put_right(inventory, Within::Window0, WINDOW_0_FIRST + index, stack);
    }
    let otherwise = match inventory.container_menu.as_deref() {
        Some(menu) if laid_out_otherwise(menu) => Some(*menu.player_slots_range().start()),
        _ => None,
    };
    let Some(first) = otherwise else {
        menus.kept = None;
        return;
    };
    for index in 0..first {
        put_right(inventory, Within::Screen, index, &ItemStack::Empty);
    }
    for (index, stack) in kept.iter().enumerate() {
        put_right(inventory, Within::Screen, first + index, stack);
    }
}

/// Which of azalea's copies a slot is in.
#[derive(Debug, Clone, Copy)]
enum Within {
    /// Window 0, the bot's own inventory.
    Window0,
    /// The open screen's.
    Screen,
}

/// Puts `stack` into the slot `at` of azalea's copy `within`, unless it
/// holds an equal stack already: the inventory is written, and the stack
/// cloned, only for a slot that differs.
fn put_right(inventory: &mut Mut<'_, Inventory>, within: Within, at: usize, stack: &ItemStack) {
    if held_in(inventory, within, at).is_none_or(|held| held == stack) {
        return;
    }
    let slot = match within {
        Within::Window0 => inventory.inventory_menu.slot_mut(at),
        Within::Screen => inventory
            .container_menu
            .as_deref_mut()
            .and_then(|menu| menu.slot_mut(at)),
    };
    if let Some(slot) = slot {
        *slot = stack.clone();
    }
}

/// What the slot `at` of azalea's copy `within` holds.
fn held_in(inventory: &Inventory, within: Within, at: usize) -> Option<&ItemStack> {
    match within {
        Within::Window0 => inventory.inventory_menu.slot(at),
        Within::Screen => inventory.container_menu.as_deref()?.slot(at),
    }
}

/// The bot died: its screen and its sign editor end (ADR-0050, B7).
fn deaths(
    mut commands: Commands,
    mut died: MessageReader<DeathEvent>,
    mut bots: Query<&mut Menus, With<LocalEntity>>,
) {
    for death in died.read() {
        if let Ok(mut menus) = bots.get_mut(death.entity) {
            ended(&mut menus, &mut commands, death.entity);
        }
    }
}

/// A death or a world change: the screen and the editor end, and azalea's
/// copy of the screen with them, once the frame's packets were read.
fn ended(menus: &mut Menus, commands: &mut Commands, bot: Entity) {
    menus.closing |= menus.gone(commands, bot);
    menus.desk.ended();
}

/// Lets go of every key and button, as a vanilla client does when a screen
/// opens (ADR-0036, M8), in the same frame.
fn let_go(commands: &mut Commands, bot: Entity) {
    commands.queue(move |world: &mut World| let_go_now(world, bot));
}

/// Lets go of every key and button of `bot`. Only a right button held
/// down sends anything: the release of its use.
pub(super) fn let_go_now(world: &mut World, bot: Entity) {
    let using = world
        .get::<crate::script::Held>(bot)
        .is_some_and(|held| held.right.is_some());
    let mut actions = vec![
        GameAction::ReleaseKeys,
        GameAction::Release(Input::Mouse(MouseButton::Left)),
    ];
    if using {
        actions.push(GameAction::Release(Input::Mouse(MouseButton::Right)));
    }
    for action in actions {
        // A bot azalea no longer has holds nothing.
        let _ = crate::script::act(world, bot, action);
    }
    if let Ok(mut entity) = world.get_entity_mut(bot) {
        entity.remove::<crate::script::GettingOut>();
    }
}

/// A game tick of every bot's batch spread over ticks ([`send::pace`]):
/// azalea's copy as its group predicts it, and the group and its barrier
/// sent at the end of the tick, in the order the gate counted them. The
/// script's systems that read the held item declare their place after it.
pub(crate) fn pace(
    mut commands: Commands,
    mut bots: Query<(Entity, &mut Menus, &mut Inventory), With<LocalEntity>>,
) {
    for (bot, mut menus, mut inventory) in &mut bots {
        // Read first: a bot without a batch isn't marked changed.
        if menus.batch.is_none() {
            continue;
        }
        let Some(tick) = send::pace(&mut menus, &inventory) else {
            continue;
        };
        if let Some(after) = tick.after {
            *inventory = after;
        }
        commands.queue(move |world: &mut World| {
            for packet in tick.packets {
                world.trigger(SendGamePacketEvent::new(bot, packet));
            }
        });
    }
}

/// An action whose barrier had no reply in time is unanswered.
fn expire(mut bots: Query<&mut Menus, With<LocalEntity>>) {
    for mut menus in &mut bots {
        if !menus.gate.is_pending() {
            continue;
        }
        let now = menus.now();
        if let Some(result) = menus.gate.expire(now) {
            debug!(slot = ?result.slot, "a click had no answer in time");
            menus.fate(result);
        }
    }
}

/// From now on `clock` measures `bot`'s waits and a batch's pace: a test's
/// stands still but for what the test says.
#[cfg(test)]
pub(crate) fn set_clock(world: &mut World, bot: Entity, clock: impl Stopwatch + 'static) {
    if let Some(mut menus) = world.get_mut::<Menus>(bot) {
        menus.clock = Box::new(clock);
    }
}

/// Whether the server hasn't said yet that it has read what `bot` did in a
/// screen: the reply to its last close, or to an action whose fate isn't
/// known, is still to come. The receiver hears of the next reply, from now on.
pub(crate) fn reply_owed(world: &World, bot: Entity) -> Option<watch::Receiver<()>> {
    let menus = world.get::<Menus>(bot)?;
    (menus.gate.closing() || menus.gate.is_pending()).then(|| menus.replies.subscribe())
}

/// Whether a screen is open for `bot`: no key or button goes down then
/// (ADR-0036, M8).
pub(crate) fn screen_open(world: &World, bot: Entity) -> bool {
    world.get::<Menus>(bot).is_some_and(Menus::screen_is_open)
}
