//! Whatever a server says of the bot's slots, in whatever order and split
//! into whatever frames, **a slot that's known is what the server told of it
//! last, and a held slot that's known is the one the server has** (ADR-0063,
//! F2): the orders [`super`]'s cases don't name, through azalea's own reader
//! and handlers. **Two values aren't the server's:** a click's prediction,
//! until the click is answered, and what the drop key took from the slot
//! since the server told it. The server reads what the bot sends in its own
//! time, and does a click, puts it back or drops it; of a drop it says
//! nothing.

use std::collections::VecDeque;

use fleet_core::mc::SessionEvent;
use fleet_core::script::menu::ScreenKind;
use fleet_core::system::SecureRandom as _;
use fleet_testkit::system::SeededRandom;

use super::*;

/// What the server last told of one of the bot's slots in this world.
#[derive(Debug, Clone, PartialEq)]
enum Last {
    /// Nothing, or nothing azalea could read: no value of it is known.
    Nothing,
    Told(ItemStack),
}

/// What the bot sent and the server reads later, in its order.
enum FromTheBot {
    Click {
        window: i32,
        /// What the bot says each of its own slots holds after it.
        claims: Vec<(usize, ItemStack)>,
        /// Whether the server told anything of the bot's slots since: then
        /// the click carries an old state, and is answered with a content.
        is_old: bool,
    },
    Close,
    /// The drop key, with one of the bot's slots in its hand.
    Drop {
        slot: usize,
        whole: bool,
        /// Whether the server told the slot since: then the bot has that, and
        /// what the server takes from it goes unsaid. **The one gap,** as
        /// of a vanilla client (`menu::hand`): what the bot knows is what
        /// the server told last, not what it has.
        is_crossed: bool,
    },
    /// The statistics request behind a click or a close.
    Barrier,
}

/// What the drop key leaves of `stack`.
fn left_of(stack: &ItemStack, whole: bool) -> ItemStack {
    match stack {
        ItemStack::Present(item) if !whole && item.count > 1 => {
            ItemStack::new(item.kind, item.count - 1)
        }
        _ => ItemStack::Empty,
    }
}

/// What a quiet server does, by its number in [`Server::says`]: a slot told
/// by itself, a screen opened, its content, a close, a mount's screen, and the
/// next that the bot sent read.
const QUIET: [usize; 14] = [2, 3, 4, 7, 8, 10, 12, 14, 17, 21, 22, 23, 24, 25];

/// A server that may say anything, and what it said.
struct Server {
    random: SeededRandom,
    /// Whether it mostly reads what the bot sends, and seldom tells every
    /// slot: what a click predicts is seen past the click's end only until
    /// the slot is told again.
    is_quiet: bool,
    slots: Vec<Last>,
    /// The hotbar slot it has the bot hold, whether it said so or not.
    held: u8,
    /// Whether it told the bot's whole inventory in this world.
    told_all: bool,
    /// Whether it heard that the bot's client has loaded in this world. Until
    /// then it may do what the bot's keys say or not.
    loaded: bool,
    /// The window it opened last, whether the bot saw it open or not. It may
    /// go on telling the bot's slots there once it's closed.
    window: Option<(i32, MenuKind)>,
    /// The one it has open, where alone it does a click; otherwise that's the
    /// bot's own inventory.
    open: Option<(i32, MenuKind)>,
    /// What the bot sent and it hasn't read.
    unread: VecDeque<FromTheBot>,
    /// What the bot's click predicts of its own slots, until it's answered or
    /// the server tells them.
    predicted: Vec<(usize, ItemStack)>,
    next_window: i32,
    next_item: i32,
}

/// The screens it opens: one laid out as a chest, one otherwise than a
/// chest, and the two azalea lays out otherwise than the server.
const KINDS: [MenuKind; 4] = [
    MenuKind::Generic9x3,
    MenuKind::Hopper,
    MenuKind::Jukebox,
    MenuKind::Lectern,
];

/// Where the bot's 36 slots start in a window of `kind`, as the server
/// numbers it.
fn bots_first(kind: MenuKind) -> Option<usize> {
    match kind {
        MenuKind::Generic9x3 | MenuKind::Jukebox => Some(27),
        MenuKind::Hopper => Some(5),
        _ => None,
    }
}

impl Server {
    fn new(seed: u64) -> Self {
        Self {
            random: SeededRandom::new(seed),
            is_quiet: seed % 2 == 1,
            slots: vec![Last::Nothing; 46],
            held: 0,
            told_all: false,
            loaded: false,
            window: None,
            open: None,
            unread: VecDeque::new(),
            predicted: Vec::new(),
            next_window: 1,
            next_item: 1,
        }
    }

    /// A number below `bound`.
    fn below(&self, bound: usize) -> usize {
        let mut bytes = [0; 4];
        self.random.fill(&mut bytes).unwrap();
        usize::try_from(u32::from_le_bytes(bytes)).unwrap() % bound
    }

    /// An empty slot now and then, and otherwise an item no slot had yet.
    fn item(&mut self) -> ItemStack {
        self.next_item += 1;
        if self.below(5) == 0 {
            ItemStack::Empty
        } else {
            ItemStack::new(ItemKind::Stone, self.next_item)
        }
    }

    fn tells(&mut self, slot: usize) -> ItemStack {
        let item = self.item();
        self.slots[slot] = Last::Told(item.clone());
        self.predicted.retain(|(of, _)| *of != slot);
        self.no_click_is_new();
        for unread in &mut self.unread {
            if let FromTheBot::Drop {
                slot: of,
                is_crossed,
                ..
            } = unread
            {
                *is_crossed |= *of == slot;
            }
        }
        item
    }

    /// The bot's drop is on its way: what a click predicts of the slot is one
    /// drop less too.
    fn is_sent_a_drop(&mut self, slot: usize, whole: bool) {
        for (of, item) in &mut self.predicted {
            if *of == slot {
                *item = left_of(item, whole);
            }
        }
        self.unread.push_back(FromTheBot::Drop {
            slot,
            whole,
            is_crossed: false,
        });
    }

    /// What the bot has in `slot` of what the server told last: without what
    /// it dropped since.
    fn told_and_dropped(&self, slot: usize) -> Last {
        let Last::Told(mut item) = self.slots[slot].clone() else {
            return Last::Nothing;
        };
        for unread in &self.unread {
            if let FromTheBot::Drop {
                slot: of,
                whole,
                is_crossed: false,
            } = unread
                && *of == slot
            {
                item = left_of(&item, *whole);
            }
        }
        Last::Told(item)
    }

    fn forgets_all(&mut self) {
        self.slots.fill(Last::Nothing);
        self.predicted.clear();
        self.no_click_is_new();
    }

    fn no_click_is_new(&mut self) {
        for unread in &mut self.unread {
            if let FromTheBot::Click { is_old, .. } = unread {
                *is_old = true;
            }
        }
    }

    /// Another world: nothing the server told counts, and its windows are
    /// numbered from the start again, as a player made anew numbers them.
    fn moves_the_bot(&mut self) {
        self.forgets_all();
        self.window = None;
        self.open = None;
        self.next_window = 1;
    }

    /// Another hotbar slot than before, or the same.
    fn holds_any(&mut self) {
        self.held = u8::try_from(self.below(9)).unwrap();
    }

    /// It says which hotbar slot the bot holds.
    fn names(&self) -> Vec<u8> {
        sent(&held(u32::from(self.held)))
    }

    /// A respawn. One that keeps nothing may have kept the inventory all the
    /// same, and a server says which hotbar slot is held then, or doesn't. Into
    /// another dimension it's the same player, whose screen may be open still:
    /// the server goes on telling in its window until it closes it.
    fn respawns(&mut self) -> Vec<Vec<u8>> {
        self.told_all = false;
        self.loaded = false;
        let keeps = [0, 1, 3, 3][self.below(4)];
        if keeps == 3 {
            self.forgets_all();
        } else {
            self.moves_the_bot();
        }
        if keeps == 0 && self.below(2) == 0 {
            self.held = 0;
        }
        let mut packets = vec![sent(&respawn_keeping(keeps))];
        if self.below(2) == 0 {
            packets.push(self.names());
        }
        packets
    }

    /// A window it opens, which it goes on telling the bot's slots in.
    fn opens(&mut self, kind: MenuKind) -> i32 {
        let number = self.next_window;
        self.next_window += 1;
        self.window = Some((number, kind));
        self.open = self.window;
        number
    }

    /// The whole content of window `number`, or one that ends after so many
    /// of the bot's slots.
    fn content_of(&mut self, number: i32, kind: MenuKind, bots: usize) -> Vec<u8> {
        let own = bots_first(kind).unwrap_or(1);
        let mut items: Vec<_> = (0..own).map(|_| self.item()).collect();
        if bots_first(kind).is_some() {
            items.extend((0..bots).map(|of_36| self.tells(9 + of_36)));
        }
        sent(&content(number, items))
    }

    /// The server reads what the bot sent next.
    fn reads(&mut self) -> (&'static str, Vec<Vec<u8>>) {
        let Some(read) = self.unread.pop_front() else {
            return ("nothing", vec![]);
        };
        match read {
            FromTheBot::Barrier => ("a reply", vec![sent(&reply())]),
            FromTheBot::Close => {
                self.open = None;
                self.window = None;
                ("the bot's close read", vec![])
            }
            // Whatever it has open, and without a word.
            FromTheBot::Drop {
                slot,
                whole,
                is_crossed,
            } => {
                if let Last::Told(item) = &self.slots[slot]
                    && !is_crossed
                {
                    self.slots[slot] = Last::Told(left_of(item, whole));
                }
                ("a drop", vec![])
            }
            // It has another one open by now, and says nothing.
            FromTheBot::Click { window, .. }
                if window != self.open.map_or(0, |(number, _)| number) =>
            {
                ("a click dropped", vec![])
            }
            FromTheBot::Click { claims, is_old, .. } if !is_old && self.below(4) != 0 => {
                for (slot, item) in claims {
                    self.slots[slot] = Last::Told(item);
                }
                ("a click done as predicted", vec![])
            }
            FromTheBot::Click { .. } => {
                let content = match self.open {
                    Some((number, kind)) => self.content_of(number, kind, 36),
                    None => self.inventory(),
                };
                ("a click done otherwise", vec![content])
            }
        }
    }

    /// Window 0's whole content.
    fn inventory(&mut self) -> Vec<u8> {
        self.told_all = true;
        let items = (0..46).map(|slot| self.tells(slot)).collect();
        sent(&content(0, items))
    }

    /// What the server says next, with its name.
    fn says(&mut self) -> (&'static str, Vec<Vec<u8>>) {
        let window = self.window;
        let one = |packet: &ClientboundGamePacket| vec![sent(packet)];
        let step = if self.is_quiet && self.below(8) != 0 {
            QUIET[self.below(QUIET.len())]
        } else {
            self.below(27)
        };
        match step {
            0 | 1 => ("the inventory", vec![self.inventory()]),
            2 => {
                let slot = 36 + self.below(9);
                let item = self.tells(slot);
                let slot = u16::try_from(slot).unwrap();
                ("a hotbar slot", one(&slot_of(0, slot, item)))
            }
            3 => {
                let slot = [5, 6, 7, 8, 45][self.below(5)];
                let item = self.tells(slot);
                let slot = u16::try_from(slot).unwrap();
                ("armor or the offhand", one(&slot_of(0, slot, item)))
            }
            4 => {
                let slot = 9 + self.below(27);
                let item = self.tells(slot);
                let slot = u16::try_from(slot).unwrap();
                ("a slot of window 0", one(&slot_of(0, slot, item)))
            }
            5 => {
                // Numbered 0 to 8 for the hotbar, then as window 0 is.
                let slot = self.below(36);
                let item = self.tells(if slot < 9 { 36 + slot } else { slot });
                let slot = u32::try_from(slot).unwrap();
                ("a slot by itself", one(&slot_by_itself(slot, item)))
            }
            6..=8 => {
                let kind = KINDS[self.below(KINDS.len())];
                let number = self.opens(kind);
                ("a screen opens", one(&opening_in(number, kind)))
            }
            9..=11 => {
                let Some((number, kind)) = window else {
                    return ("nothing", vec![]);
                };
                // Now and then a content that ends among the bot's slots.
                let bots = if self.below(6) == 0 {
                    self.below(36)
                } else {
                    36
                };
                let content = self.content_of(number, kind, bots);
                ("a screen's content", vec![content])
            }
            12 | 13 => {
                let Some((number, first)) =
                    window.and_then(|(number, kind)| Some((number, bots_first(kind)?)))
                else {
                    return ("nothing", vec![]);
                };
                let of_36 = self.below(36);
                let item = self.tells(9 + of_36);
                let slot = u16::try_from(first + of_36).unwrap();
                ("a slot of the screen", one(&slot_of(number, slot, item)))
            }
            14 => {
                self.open = None;
                ("a close", one(&closing()))
            }
            15 => ("a sign editor", one(&sign_editor())),
            16 => ("another world", self.respawns()),
            17 => {
                // The bot has no such window, whatever is told in it.
                let opens = ClientboundGamePacket::MountScreenOpen(ClientboundMountScreenOpen {
                    container_id: self.opens(MenuKind::Hopper),
                    inventory_columns: 5,
                    entity_id: MinecraftEntityId(11),
                });
                ("a mount's screen", one(&opens))
            }
            18 | 19 => {
                self.holds_any();
                ("the held slot", vec![self.names()])
            }
            20 => self.says_something_rare(),
            _ => self.reads(),
        }
    }

    fn says_something_rare(&mut self) -> (&'static str, Vec<Vec<u8>>) {
        match self.below(7) {
            0 => {
                self.moves_the_bot();
                self.told_all = false;
                self.loaded = false;
                self.holds_any();
                let packets = vec![
                    start_configuration(),
                    finish_configuration(),
                    sent(&login(BOT)),
                    self.names(),
                ];
                ("another server", packets)
            }
            3 => {
                self.holds_any();
                let packet = cut(&held(u32::from(self.held)));
                ("a held slot nobody can read", vec![packet])
            }
            1 => {
                let slot = 9 + self.below(36);
                self.slots[slot] = Last::Nothing;
                let slot = u16::try_from(slot).unwrap();
                let packet = slot_of(0, slot, marked(ItemKind::Dirt));
                ("a slot nobody can read", vec![unread(&packet)])
            }
            2 => {
                let packet = ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
                    container_id: self.opens(MenuKind::Generic9x3),
                    menu_type: MenuKind::Generic9x3,
                    title: mark(),
                });
                ("a screen nobody can read", vec![unread(&packet)])
            }
            4 => {
                // It says nothing more of the held slot, and the same player
                // may go on with its screen.
                self.forgets_all();
                self.loaded = false;
                let packet = cut(&respawn_keeping(3));
                ("a respawn nobody can read", vec![packet])
            }
            5 => {
                self.forgets_all();
                self.opens(KINDS[self.below(KINDS.len())]);
                let name = "a packet without a name, a screen's opening";
                (name, vec![vec![0xff, 0x7f]])
            }
            _ => {
                self.forgets_all();
                self.holds_any();
                ("a packet without a name", vec![vec![0xff, 0x7f]])
            }
        }
    }
}

/// Each slot that's known is what `server` told last without what the bot
/// dropped since, or what the click it hasn't answered predicts, and the held
/// one the one it has.
fn assert_known_is_the_latest(scene: &Scene, server: &Server, said: &[String]) {
    let facts = scene.facts();
    let held = facts.held().map(HotbarSlot::get);
    assert!(
        held.is_none_or(|held| held == server.held),
        "slot {held:?} is known as held, and the server has {}: {said:#?}",
        server.held
    );
    for index in LiveSlot::all() {
        let slot = usize::from(index.get());
        let last = server.told_and_dropped(slot);
        let known = match facts.slot(index) {
            SlotValue::NotKnown => continue,
            SlotValue::Empty => ItemStack::Empty,
            SlotValue::Item(item) => {
                let count = i32::try_from(item.item().count().get()).unwrap();
                ItemStack::new(ItemKind::Stone, count)
            }
        };
        let predicted = (server.predicted.iter()).any(|of| *of == (slot, known.clone()));
        assert!(
            predicted || last == Last::Told(known),
            "slot {index:?} is known as {:?}, and the server told {last:?} last: {said:#?}",
            facts.slot(index)
        );
    }
}

/// A session: its bot, its server and what was said.
struct Session {
    scene: Scene,
    server: Server,
    said: Vec<String>,
    /// What the bot sent and nobody handed to the server yet.
    sending: Arc<Mutex<Vec<ServerboundGamePacket>>>,
}

impl Session {
    fn new(seed: u64) -> Self {
        let mut scene = Scene::new();
        let sending = Arc::new(Mutex::new(Vec::new()));
        let sends = Arc::clone(&sending);
        scene
            .app
            .add_observer(move |packet: On<SendGamePacketEvent>| {
                sends.lock().unwrap().push(packet.packet.clone());
            });
        scene.ticks(Duration::ZERO);
        Self {
            scene,
            server: Server::new(seed),
            said: vec![format!("seed {seed}")],
            sending,
        }
    }

    /// Something happened: what the bot sent is on its way to the server,
    /// and what it knows is right.
    fn after(&mut self, what: &str) {
        self.said.push(what.to_owned());
        let sent = core::mem::take(&mut *self.sending.lock().unwrap());
        for packet in sent {
            match packet {
                ServerboundGamePacket::ContainerClick(click) => {
                    let claims = self.claims(click.changed_slots.keys().copied());
                    for (slot, item) in &claims {
                        self.server.predicted.retain(|(of, _)| of != slot);
                        self.server.predicted.push((*slot, item.clone()));
                    }
                    self.server.unread.push_back(FromTheBot::Click {
                        window: click.container_id,
                        claims,
                        is_old: false,
                    });
                }
                ServerboundGamePacket::ContainerClose(_) => {
                    self.server.unread.push_back(FromTheBot::Close);
                }
                ServerboundGamePacket::ClientCommand(_) => {
                    self.server.unread.push_back(FromTheBot::Barrier);
                }
                ServerboundGamePacket::PlayerLoaded(_) => self.server.loaded = true,
                ServerboundGamePacket::PlayerAction(did) => {
                    if !self.server.loaded && self.server.below(2) == 0 {
                        self.said.push("a drop the server doesn't do".to_owned());
                        continue;
                    }
                    let slot = 36 + usize::from(self.server.held);
                    let whole = did.action == PlayerAction::DropAllItems;
                    self.server.is_sent_a_drop(slot, whole);
                }
                // This one reaches it at once here.
                ServerboundGamePacket::SetCarriedItem(held) => {
                    self.server.held = u8::try_from(held.slot).unwrap();
                }
                _ => {}
            }
        }
        // Each click has one end, after which its prediction is nobody's word.
        let events = self.scene.events.queued();
        if (events.iter()).any(|event| matches!(event, SessionEvent::Clicked(_))) {
            self.server.predicted.clear();
        }
        assert_known_is_the_latest(&self.scene, &self.server, &self.said);
    }

    /// What azalea's copy of the open screen has in those of its `slots`
    /// that are the bot's own.
    fn claims(&self, slots: impl Iterator<Item = u16>) -> Vec<(usize, ItemStack)> {
        let kind = self.scene.view().screen.expect("it clicked in one").kind();
        let first = usize::from(kind.own_slots());
        let world = self.scene.app.world();
        let menu = world.get::<Inventory>(self.scene.bot).unwrap().menu();
        slots
            .map(usize::from)
            .filter_map(|slot| {
                let own = if kind == ScreenKind::Inventory {
                    slot
                } else {
                    9 + slot.checked_sub(first)?
                };
                Some((own, menu.slot(slot)?.clone()))
            })
            .collect()
    }

    /// The bot clicks anywhere in the open screen, or a batch of it.
    fn clicks(&mut self) {
        let Some(screen) = self.scene.view().screen else {
            return;
        };
        if !screen.kind().shows_slots() {
            return;
        }
        // Mostly on an item: a click on an empty slot changes little.
        let filled: Vec<_> = (0..screen.kind().slots())
            .filter(|slot| (screen.slot(*slot)).is_some_and(|slot| slot.item().is_some()))
            .collect();
        let server = &self.server;
        let slot = if filled.is_empty() || server.below(5) == 0 {
            u16::try_from(server.below(screen.kind().slots().into())).unwrap()
        } else {
            filled[server.below(filled.len())]
        };
        let hotbar = HotbarSlot::try_from(u8::try_from(server.below(9)).unwrap()).unwrap();
        let kind = [
            ClickKind::Left,
            ClickKind::Right,
            ClickKind::Shift,
            ClickKind::NumberKey(hotbar),
            ClickKind::Drop,
            ClickKind::DropStack,
        ][server.below(6)];
        let batch = ShiftBatch::on(&screen, slot, Some(PerTick::try_from(2).unwrap()));
        let action = match batch {
            Ok(batch) if server.below(4) == 0 => MenuAction::ShiftBatch(Box::new(batch)),
            _ => MenuAction::Click(Click::on(&screen, kind, slot).unwrap()),
        };
        // One before it may be unanswered, or the screen unsure.
        let bot = self.scene.bot;
        let world = self.scene.app.world_mut();
        if crate::menu::perform(world, bot, MenuCommand::Act(action)).is_ok() {
            self.after(&format!("the bot clicks slot {slot}: {kind:?}"));
        }
    }

    /// After a game tick with the bot's client loaded, both have the same
    /// hotbar slot selected, whatever the server said or didn't, and the facts
    /// know it: a server takes a slot's name before it heard of the load too.
    fn assert_the_hand_is_one(&self) {
        if !self.server.told_all {
            return;
        }
        let held = self.scene.facts().held().map(HotbarSlot::get);
        assert_eq!(
            (held, self.scene.selected()),
            (Some(self.server.held), self.server.held),
            "the slot the facts know and the bot's, beside the server's: {:#?}",
            self.said
        );
    }

    /// What the bot does by itself between two frames.
    fn the_bot_acts(&mut self) {
        let screen = self.scene.view().screen.map(|screen| screen.id());
        self.clicks();
        if self.server.below(3) == 0 {
            self.scene.loads();
            self.scene.ticks(Duration::from_millis(50));
            self.after("a game tick, the bot's client loaded");
            self.assert_the_hand_is_one();
        }
        if self.server.below(20) == 0 {
            self.scene.ticks(ClickGate::UNANSWERED_AFTER);
            self.after("five seconds pass");
        }
        match screen {
            Some(open) if self.server.below(4) == 0 => {
                self.scene.command(MenuCommand::Close(open));
                self.after("the bot closes the screen");
            }
            None if self.server.below(4) == 0 => {
                self.scene.command(MenuCommand::OpenInventory);
                self.after("the bot opens its inventory");
            }
            _ => {}
        }
        // While a screen is open the keys do nothing.
        if self.server.below(3) == 0 {
            let key = [Key::Drop, Key::DropStack][self.server.below(2)];
            self.scene.taps(key);
            self.after(&format!("the bot taps {key:?}"));
        }
        if self.server.below(6) == 0 {
            let slot = u8::try_from(self.server.below(9)).unwrap();
            self.scene.selects(slot);
            self.after(&format!("the bot selects slot {slot}"));
        }
    }
}

/// One session's worth of what a server may say, `steps` things long, with
/// about `in_a_frame` of them in each frame. Returns how many slots were
/// known, over all its frames.
fn a_session(seed: u64, steps: usize, in_a_frame: usize) -> usize {
    let mut session = Session::new(seed);
    let mut frame = {
        let server = &mut session.server;
        vec![sent(&login(BOT)), server.names(), server.inventory()]
    };
    let mut known_slots = 0;
    for _ in 0..steps {
        let (what, packets) = session.server.says();
        session.said.push(what.to_owned());
        frame.extend(packets);
        // Some frames hold one packet, some many.
        if session.server.below(in_a_frame) != 0 {
            continue;
        }
        if session.server.below(12) == 0 {
            session.said.push("the bot dies".to_owned());
            let entity = session.scene.bot;
            session.scene.app.world_mut().write_message(DeathEvent {
                entity,
                packet: None,
            });
        }
        session.scene.frame(core::mem::take(&mut frame));
        session.after("- the frame's end");
        known_slots += known(&session.scene.facts()).len();
        session.the_bot_acts();
    }

    // However it went, a close, the held slot's name and a whole inventory
    // make it all known. In a frame of their own: a packet nobody read has no
    // exact place in one that a configuration is in, and counts at its end
    // too (`crate::unread`).
    session.scene.frame(frame);
    session.after("- the frame's end");
    let server = &mut session.server;
    let last = [sent(&closing()), server.names(), server.inventory()];
    session.scene.frame(last);
    session.after("- the last frame's end");
    let facts = session.scene.facts();
    assert!(facts.inventory_is_whole(), "{:#?}", session.said);
    known_slots
}

/// Long frames as well: several closes and openings in one are what an order
/// needs to go wrong.
#[rstest]
#[case::in_short_frames(3, 4_000)]
#[case::in_long_frames(8, 1_000)]
fn a_known_slot_is_the_servers_latest_in_whatever_order_it_told(
    #[case] in_a_frame: usize,
    #[case] at_least: usize,
) {
    let known_slots: usize = (0..8).map(|seed| a_session(seed, 500, in_a_frame)).sum();

    // It isn't true only because nothing is ever known.
    assert!(known_slots > at_least, "{known_slots} known slots in all");
}
