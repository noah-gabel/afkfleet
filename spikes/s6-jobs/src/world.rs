//! The simulated bot and its small fake server.
//!
//! Time is moved by hand, one happening at a time; nothing here reads a clock. A game tick is
//! 50 ms. What the bot hears arrives as [`News`], as a session's events would.
//!
//! The rules for clicks are not simulated: fleet-core's own [`ClickGate`] decides them.

use core::num::NonZeroU32;
use core::time::Duration;
use std::collections::{BTreeMap, VecDeque};

use fleet_core::mc::{MenuCommand, MenuView};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{
    BotInventory, ClickGate, Item, ItemData, MenuAction, Opening, Screen, ScreenId, ScreenKind,
    StateId, WindowId,
};
use fleet_core::script::{
    BlockPosition, Blocks, BotFacts, ClickOutcome, HeldItem, Identifier, Input, MouseButton,
    Position, SendId, Snapshot,
};
use fleet_script::{Presence, PressKind};

use crate::{MINUTE, Ms, SECOND, at};

/// A game tick.
pub const TICK: Ms = 50;
/// How long a packet takes to the server, and back.
pub const LATENCY: Ms = 40;
/// One berry a second while the farm's button is down.
pub const BERRY_EVERY: Ms = SECOND;
/// The bot gets a little hungrier every four minutes.
pub const HUNGER_EVERY: Ms = 4 * MINUTE;
/// Eating one thing takes 32 ticks.
pub const EATING: Ms = 1_600;
/// How long the bot is away after a kick, and after a death.
pub const REJOIN: Ms = 15 * SECOND;
pub const RESPAWN: Ms = 2 * SECOND;
/// The bot's chat rate: one message every 3 s, three at once (fleet-core's default).
const CHAT_EVERY: Ms = 3 * SECOND;
const CHAT_BURST: u32 = 3;

/// What a berry sells for, in cents.
pub const PRICE: i64 = 200;

const BERRIES: &str = "minecraft:sweet_berries";
const BREAD: &str = "minecraft:bread";
const SHEARS: &str = "minecraft:shears";
/// The Sell button's place in the sell menu, and the slots a stack goes into.
const SELL_BUTTON: u16 = 49;
const SELL_SLOTS: usize = 45;

/// Something that reached the bot.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Joined,
    Kicked,
    Died,
    Respawned,
    /// A screen opened: its title. Every key and button was let go of.
    ScreenOpened(String),
    ScreenChanged,
    ScreenClosed,
    /// What became of a click, and who sent it.
    Clicked {
        by: usize,
        outcome: ClickOutcome,
    },
    /// The right button came up by itself: the held item was used up.
    UsedUp,
    /// A command left for the server.
    Sent {
        by: usize,
        send: SendId,
        text: String,
    },
    /// The server printed a line.
    Line(String),
}

/// Something that happens later.
#[derive(Debug, Clone)]
enum Later {
    ServerReads(String),
    Opens {
        title: &'static str,
    },
    Prints(String),
    ClickDone {
        by: usize,
        screen: ScreenId,
        slot: u16,
    },
    BarrierReply,
    Rejoin,
    Respawn,
}

/// So many of one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    pub id: &'static str,
    pub count: u32,
}

/// An open screen, as both the server and the bot see it.
#[derive(Debug, Clone)]
struct Open {
    id: ScreenId,
    title: &'static str,
    /// What was put into the sell menu.
    inside: Vec<Stack>,
    state: u32,
}

/// A command waiting for the bot's chat rate.
#[derive(Debug, Clone)]
struct Queued {
    by: usize,
    send: SendId,
    text: String,
}

/// What a run counts.
#[derive(Debug, Clone, Default)]
pub struct Counts {
    /// How long the farm's button was down with the farm's item in hand.
    pub farming: Ms,
    pub berries: u32,
    pub berries_lost: u32,
    /// Bites of a berry: the farm's button held with the wrong item in hand.
    pub eaten_by_mistake: u32,
    pub bread_eaten: u32,
    pub sales: u32,
    pub sold: u32,
    pub payouts: u32,
    pub paid_out: i64,
    pub looks_east: u32,
    pub looks_west: u32,
    pub commands: BTreeMap<String, u32>,
    pub clicks: u32,
    pub deaths: u32,
    pub kicks: u32,
}

/// The bot, its server, and the time.
#[derive(Debug)]
pub struct World {
    pub now: Ms,
    pub news: VecDeque<News>,
    pub counts: Counts,
    /// Commands the server doesn't answer: the awkward case's switch.
    pub silent: Vec<&'static str>,
    /// The balance on the server, in cents.
    pub balance: i64,
    /// Whether a person has the bot: then it farms nothing.
    pub person: bool,
    online: bool,
    alive: bool,
    food: u8,
    /// The 46 slots of the bot's own inventory, numbered as window 0 is.
    inventory: Vec<Option<Stack>>,
    selected: u8,
    yaw: f32,
    held: Vec<Input>,
    until_used: bool,
    /// How long the held item has been used, and the farm's last berry is ago.
    using: Ms,
    since_berry: Ms,
    hunger: Ms,
    screen: Option<Open>,
    gate: ClickGate,
    later: BTreeMap<(Ms, u64), Later>,
    order: u64,
    next_tick: Ms,
    chat: VecDeque<Queued>,
    chat_tokens: u32,
    chat_refill: Option<Ms>,
}

impl World {
    /// A bot that has just joined, with its shears in slot 1 and bread in slot 2.
    #[must_use]
    pub fn new() -> Self {
        let mut inventory = vec![None; 46];
        inventory[36] = Some(Stack {
            id: SHEARS,
            count: 1,
        });
        inventory[37] = Some(Stack {
            id: BREAD,
            count: 48,
        });
        Self {
            now: 0,
            news: VecDeque::from([News::Joined]),
            counts: Counts::default(),
            silent: Vec::new(),
            balance: 0,
            person: false,
            online: true,
            alive: true,
            food: 20,
            inventory,
            selected: 0,
            yaw: 0.0,
            held: Vec::new(),
            until_used: false,
            using: 0,
            since_berry: 0,
            hunger: 0,
            screen: None,
            gate: ClickGate::new(),
            later: BTreeMap::new(),
            order: 0,
            next_tick: TICK,
            chat: VecDeque::new(),
            chat_tokens: CHAT_BURST,
            chat_refill: None,
        }
    }

    // --- What the bot sees -----------------------------------------------------------

    #[must_use]
    pub fn presence(&self) -> Presence {
        match (self.online, self.alive) {
            (true, true) => Presence::InWorld,
            (true, false) => Presence::Dead,
            (false, _) => Presence::NotInWorld,
        }
    }

    #[must_use]
    pub fn can_act(&self) -> bool {
        self.presence() == Presence::InWorld
    }

    #[must_use]
    pub fn food(&self) -> u8 {
        self.food
    }

    #[must_use]
    pub fn selected(&self) -> u8 {
        self.selected
    }

    #[must_use]
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    #[must_use]
    pub fn screen_open(&self) -> bool {
        self.screen.is_some()
    }

    #[must_use]
    pub fn screen_title(&self) -> Option<&'static str> {
        self.screen.as_ref().map(|screen| screen.title)
    }

    /// Whether a click's fate is still to come.
    #[must_use]
    pub fn click_pending(&self) -> bool {
        self.gate.is_pending()
    }

    /// Whether the farm's button is really down.
    #[must_use]
    pub fn farming(&self) -> bool {
        self.can_act() && !self.person && self.right_down() && self.in_hand() == Some(SHEARS)
    }

    /// Whether a command of `by` still waits for the bot's chat rate.
    #[must_use]
    pub fn has_queued(&self, by: usize) -> bool {
        self.chat.iter().any(|queued| queued.by == by)
    }

    #[must_use]
    pub fn count(&self, id: &str) -> u32 {
        self.inventory
            .iter()
            .flatten()
            .filter(|stack| stack.id == id)
            .map(|stack| stack.count)
            .sum()
    }

    #[must_use]
    pub fn berries(&self) -> u32 {
        self.count(BERRIES)
    }

    #[must_use]
    pub fn facts(&self) -> Snapshot {
        let feet = BlockPosition { x: 0, y: 64, z: 0 };
        let bot = BotFacts {
            health: if self.alive { 20.0 } else { 0.0 },
            food: self.food,
            position: Position::try_new(0.5, 64.0, 0.5).unwrap(),
            yaw: self.yaw,
            pitch: 20.0,
            dimension: id("minecraft:overworld"),
            riding: None,
            held: self.stack_in_hand().map(|stack| HeldItem {
                id: id(stack.id),
                count: stack.count,
                durability: None,
            }),
            selected: HotbarSlot::try_from(self.selected).unwrap(),
            looking_at: None,
        };
        Snapshot::new(bot, [], Blocks::read(feet, |_| None))
    }

    #[must_use]
    pub fn menu(&self) -> MenuView {
        MenuView {
            inventory: BotInventory::new(self.inventory.iter().map(|slot| slot.map(item))),
            screen: self.screen.as_ref().map(|open| self.screen_of(open)),
            sign: None,
        }
    }

    /// `open` as fleet-core's type: 54 slots of the server's, then the bot's 36.
    fn screen_of(&self, open: &Open) -> Screen {
        let mut slots: Vec<Option<Item>> = vec![None; 54];
        for (slot, stack) in slots.iter_mut().zip(&open.inside) {
            *slot = Some(item(*stack));
        }
        for slot in &mut slots[SELL_SLOTS..] {
            *slot = Some(named("minecraft:black_stained_glass_pane", " "));
        }
        if open.title == "Sell Items" {
            slots[usize::from(SELL_BUTTON)] = Some(named("minecraft:emerald", "Sell"));
        }
        slots.extend(self.inventory[9..45].iter().map(|slot| slot.map(item)));
        Screen::new(
            open.id,
            StateId::new(open.state),
            ScreenKind::Generic9x6,
            open.title,
            slots,
            None,
        )
    }

    fn stack_in_hand(&self) -> Option<Stack> {
        self.inventory[36 + usize::from(self.selected)]
    }

    fn in_hand(&self) -> Option<&'static str> {
        self.stack_in_hand().map(|stack| stack.id)
    }

    fn right_down(&self) -> bool {
        self.held.contains(&Input::Mouse(MouseButton::Right))
    }

    // --- What the bot does -----------------------------------------------------------

    pub fn press(&mut self, input: Input, kind: PressKind) {
        self.release(input);
        if kind != PressKind::Tap {
            self.held.push(input);
            self.until_used = kind == PressKind::HoldUntilUsed;
        }
    }

    pub fn release(&mut self, input: Input) {
        self.held.retain(|held| *held != input);
        if input == Input::Mouse(MouseButton::Right) {
            self.until_used = false;
            self.using = 0;
        }
    }

    /// Lets go of every key and button.
    pub fn release_all(&mut self) {
        self.held.clear();
        self.until_used = false;
        self.using = 0;
    }

    /// Lets go of every key, not of the buttons.
    pub fn release_keys(&mut self) {
        self.held.retain(|held| matches!(held, Input::Mouse(_)));
    }

    pub fn select(&mut self, slot: u8) {
        self.selected = slot;
        self.using = 0;
    }

    pub fn look(&mut self, yaw: f32) {
        self.yaw = yaw;
        if yaw < 0.0 {
            self.counts.looks_east += 1;
        } else {
            self.counts.looks_west += 1;
        }
    }

    /// Queues a command at the bot's own chat rate.
    pub fn send(&mut self, by: usize, send: SendId, text: String) {
        self.chat.push_back(Queued { by, send, text });
        self.deliver_chat();
    }

    /// Forgets the commands of `by` that didn't leave yet.
    pub fn unqueue(&mut self, by: usize) {
        self.chat.retain(|queued| queued.by != by);
    }

    /// Does what `by` asked for in a screen, as a session does: the gate decides, and what it
    /// refuses comes back at once.
    pub fn menu_command(&mut self, by: usize, command: &MenuCommand) {
        match command {
            MenuCommand::Act(action) => {
                let now = self.menu().screen;
                let (moment, slot) = (at(self.now), action.slot());
                let sent = self.gate.send(action, now.as_ref(), &[], moment);
                if let Err(refusal) = sent {
                    let outcome = ClickOutcome::refused(slot, refusal);
                    self.news.push_back(News::Clicked { by, outcome });
                    return;
                }
                self.counts.clicks += 1;
                if let (MenuAction::Click(_), Some(slot)) = (action, slot) {
                    let screen = action.screen();
                    self.after(2 * LATENCY, Later::ClickDone { by, screen, slot });
                }
            }
            MenuCommand::Close(seen) => self.close(*seen),
            MenuCommand::OpenInventory | MenuCommand::AnswerSign { .. } => {}
        }
    }

    /// Closes whatever screen is open, as Esc does.
    pub fn close_screen(&mut self) {
        if let Some(open) = &self.screen {
            self.close(open.id);
        }
    }

    fn close(&mut self, seen: ScreenId) {
        if self.gate.send_close(seen, at(self.now)).is_ok() {
            self.end_screen();
            self.news.push_back(News::ScreenClosed);
            self.after(2 * LATENCY, Later::BarrierReply);
        }
    }

    /// The screen is gone: what was put in and not sold comes back.
    fn end_screen(&mut self) {
        for stack in self
            .screen
            .take()
            .map(|open| open.inside)
            .unwrap_or_default()
        {
            self.put(stack);
        }
    }

    // --- The awkward cases -----------------------------------------------------------

    /// The server opens a screen nobody asked for.
    pub fn open_unasked(&mut self) {
        self.after(
            LATENCY,
            Later::Opens {
                title: "Daily Reward",
            },
        );
    }

    pub fn kick(&mut self) {
        self.counts.kicks += 1;
        self.online = false;
        self.end_screen();
        self.release_all();
        self.gate = ClickGate::new();
        self.later.clear();
        self.chat.clear();
        self.news.push_back(News::Kicked);
        self.after(REJOIN, Later::Rejoin);
    }

    /// The bot dies. It keeps its items: this server is a friendly one.
    pub fn kill(&mut self) {
        self.counts.deaths += 1;
        self.alive = false;
        self.end_screen();
        self.gate.closed();
        self.release_all();
        self.news.push_back(News::Died);
        self.after(RESPAWN, Later::Respawn);
    }

    // --- Time ------------------------------------------------------------------------

    /// When something happens next. There's always a next game tick.
    #[must_use]
    pub fn next(&self) -> Ms {
        let later = self.later.keys().next().map(|(due, _)| *due);
        [later, self.chat_refill]
            .into_iter()
            .flatten()
            .chain([self.next_tick])
            .min()
            .unwrap_or(self.next_tick)
    }

    /// Moves on to `now`, which is no later than [`next`](Self::next).
    pub fn move_to(&mut self, now: Ms) {
        self.now = now;
        while let Some(entry) = self.later.first_entry() {
            if entry.key().0 > now {
                break;
            }
            let later = entry.remove();
            self.happens(later);
        }
        if self.chat_refill.is_some_and(|due| due <= now) {
            self.chat_tokens += 1;
            self.chat_refill = (self.chat_tokens < CHAT_BURST).then_some(now + CHAT_EVERY);
            self.deliver_chat();
        }
        if now >= self.next_tick {
            self.next_tick += TICK;
            self.tick();
        }
    }

    fn after(&mut self, length: Ms, later: Later) {
        self.order += 1;
        self.later.insert((self.now + length, self.order), later);
    }

    fn happens(&mut self, later: Later) {
        match later {
            Later::ServerReads(text) => self.server_reads(&text),
            Later::Opens { title } => self.opens(title),
            Later::Prints(line) => self.news.push_back(News::Line(line)),
            Later::ClickDone { by, screen, slot } => self.click_done(by, screen, slot),
            Later::BarrierReply => {
                let _ = self.gate.barrier_answered();
            }
            Later::Rejoin => {
                self.online = true;
                self.alive = true;
                self.news.push_back(News::Joined);
            }
            Later::Respawn => {
                self.alive = true;
                self.food = 20;
                self.news.push_back(News::Respawned);
            }
        }
    }

    /// One game tick of the bot's own body.
    fn tick(&mut self) {
        if !self.can_act() {
            return;
        }
        self.hunger += TICK;
        if self.hunger >= HUNGER_EVERY {
            self.hunger = 0;
            self.food = self.food.saturating_sub(1);
        }
        if self.person || !self.right_down() || self.screen.is_some() {
            return;
        }
        match self.in_hand() {
            Some(food @ (BREAD | BERRIES)) if self.food < 20 => {
                self.using += TICK;
                if self.using >= EATING {
                    self.using = 0;
                    self.eat(food);
                }
            }
            Some(SHEARS) => {
                self.counts.farming += TICK;
                self.since_berry += TICK;
                if self.since_berry >= BERRY_EVERY {
                    self.since_berry = 0;
                    self.counts.berries += 1;
                    self.put(Stack {
                        id: BERRIES,
                        count: 1,
                    });
                }
            }
            _ => {}
        }
    }

    fn eat(&mut self, food: &'static str) {
        let slot = 36 + usize::from(self.selected);
        self.inventory[slot] = self.inventory[slot]
            .filter(|stack| stack.count > 1)
            .map(|stack| Stack {
                count: stack.count - 1,
                ..stack
            });
        if food == BREAD {
            self.counts.bread_eaten += 1;
            self.food = (self.food + 5).min(20);
        } else {
            self.counts.eaten_by_mistake += 1;
            self.food = (self.food + 2).min(20);
        }
        if self.until_used {
            self.release(Input::Mouse(MouseButton::Right));
            self.news.push_back(News::UsedUp);
        }
    }

    /// Puts `stack` into the inventory as the game does: onto a stack like it, then into the
    /// hotbar, then into the rest. What has no room is lost.
    fn put(&mut self, stack: Stack) {
        let mut left = stack.count;
        for pass_onto in [true, false] {
            for slot in (36..45).chain(9..36) {
                let room = match self.inventory[slot] {
                    Some(there) if pass_onto && there.id == stack.id => 64 - there.count,
                    None if !pass_onto => 64,
                    _ => 0,
                };
                let moved = room.min(left);
                if moved > 0 {
                    let count = self.inventory[slot].map_or(0, |there| there.count) + moved;
                    self.inventory[slot] = Some(Stack {
                        id: stack.id,
                        count,
                    });
                    left -= moved;
                }
            }
        }
        self.counts.berries_lost += left;
    }

    // --- The server ------------------------------------------------------------------

    fn deliver_chat(&mut self) {
        while self.online && self.chat_tokens > 0 {
            let Some(Queued { by, send, text }) = self.chat.pop_front() else {
                return;
            };
            self.chat_tokens -= 1;
            self.chat_refill = self.chat_refill.or(Some(self.now + CHAT_EVERY));
            let command = text.split(' ').next().unwrap_or(&text).to_owned();
            *self.counts.commands.entry(command).or_default() += 1;
            self.after(LATENCY, Later::ServerReads(text.clone()));
            self.news.push_back(News::Sent { by, send, text });
        }
    }

    fn server_reads(&mut self, text: &str) {
        let mut words = text.split(' ');
        let command = words.next().unwrap_or_default();
        if self.silent.contains(&command) {
            return;
        }
        match command {
            "/sell" => self.after(
                100 + LATENCY,
                Later::Opens {
                    title: "Sell Items",
                },
            ),
            "/balance" => {
                let line = format!("Balance: ${}", dollars(self.balance));
                self.after(150 + LATENCY, Later::Prints(line));
            }
            "/pay" => {
                let amount = words.nth(1).unwrap_or("0");
                let (whole, cents) = amount.split_once('.').unwrap_or((amount, "0"));
                let cents = whole.parse::<i64>().unwrap() * 100
                    + format!("{cents:0<2}").parse::<i64>().unwrap();
                self.balance -= cents;
                self.counts.payouts += 1;
                self.counts.paid_out += cents;
                let line = format!("You paid AfkMain ${}.", dollars(cents));
                self.after(150 + LATENCY, Later::Prints(line));
            }
            "/home" => self.after(LATENCY, Later::Prints("Welcome to your farm.".to_owned())),
            _ => {}
        }
    }

    fn opens(&mut self, title: &'static str) {
        match self.gate.server_opened(WindowId::new(1)) {
            Opening::Open(id) => {
                self.end_screen();
                self.release_all();
                self.screen = Some(Open {
                    id,
                    title,
                    inside: Vec::new(),
                    state: 1,
                });
                self.news.push_back(News::ScreenOpened(title.to_owned()));
            }
            Opening::CloseToo(_) => self.after(2 * LATENCY, Later::BarrierReply),
        }
    }

    /// The server did what a click asked, and its answer is back.
    fn click_done(&mut self, by: usize, seen: ScreenId, slot: u16) {
        let open = self.screen.take_if(|open| open.id == seen);
        if let Some(mut open) = open {
            if open.title == "Sell Items" && slot == SELL_BUTTON {
                self.sells(&open);
            } else {
                // Screen slots 54 to 89 are the inventory's 9 to 44.
                let own = usize::from(slot).checked_sub(45).filter(|_| slot >= 54);
                if let Some(stack) = own.and_then(|own| self.inventory[own].take()) {
                    open.inside.push(stack);
                }
                open.state += 1;
                self.screen = Some(open);
                self.news.push_back(News::ScreenChanged);
            }
        }
        if let Some(result) = self.gate.barrier_answered() {
            let outcome = ClickOutcome::from(result);
            self.news.push_back(News::Clicked { by, outcome });
        }
    }

    /// The Sell button: the plugin puts it back, takes what's inside, pays and closes.
    fn sells(&mut self, open: &Open) {
        let sold: u32 = open.inside.iter().map(|stack| stack.count).sum();
        let earned = i64::from(sold) * PRICE;
        self.balance += earned;
        self.counts.sales += 1;
        self.counts.sold += sold;
        self.gate.content(WindowId::new(1));
        self.gate.closed();
        self.news.push_back(News::ScreenClosed);
        let line = format!("Sold {sold} items for ${}.", dollars(earned));
        self.after(30, Later::Prints(line));
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Cents as a server writes them: `12,345.60`.
#[must_use]
pub fn dollars(cents: i64) -> String {
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{grouped}.{:02}", cents % 100)
}

fn id(text: &str) -> Identifier {
    Identifier::try_from(text).unwrap()
}

fn item(stack: Stack) -> Item {
    let count = NonZeroU32::new(stack.count).unwrap();
    Item::new(id(stack.id), count, ItemData::new(Vec::new()))
}

fn named(kind: &'static str, name: &str) -> Item {
    item(Stack { id: kind, count: 1 }).named(name)
}

/// A length as the standard library's type.
#[must_use]
pub fn length(ms: Ms) -> Duration {
    Duration::from_millis(ms.unsigned_abs())
}
