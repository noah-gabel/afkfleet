//! Whatever a server says of the bot's slots, in whatever order and split
//! into whatever frames, **a slot that's known is what the server told of it
//! last, and a held slot that's known is the one the server has** (ADR-0063,
//! F2): the orders [`super`]'s cases don't name, through azalea's own reader
//! and handlers.

use std::sync::Mutex;

use azalea::ecs::observer::On;
use azalea::packet::game::{DeathEvent, SendGamePacketEvent};
use azalea::protocol::packets::game::{ClientboundAwardStats, ServerboundGamePacket};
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

/// A server that may say anything, and what it said.
struct Server {
    random: SeededRandom,
    slots: Vec<Last>,
    /// The hotbar slot it has the bot hold, whether it said so or not.
    held: u8,
    /// The window it opened last, whether the bot saw it open or not.
    window: Option<(i32, MenuKind)>,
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
            slots: vec![Last::Nothing; 46],
            held: 0,
            window: None,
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
        item
    }

    fn forgets_all(&mut self) {
        self.slots.fill(Last::Nothing);
    }

    /// Another world: nothing the server told counts, and its windows are
    /// numbered from the start again, as a player made anew numbers them.
    fn moves_the_bot(&mut self) {
        self.forgets_all();
        self.window = None;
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
        number
    }

    /// Window 0's whole content.
    fn inventory(&mut self) -> Vec<u8> {
        let items = (0..46).map(|slot| self.tells(slot)).collect();
        sent(&content(0, items))
    }

    /// What the server says next, with its name.
    fn says(&mut self) -> (&'static str, Vec<Vec<u8>>) {
        let window = self.window;
        let one = |packet: &ClientboundGamePacket| vec![sent(packet)];
        match self.below(22) {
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
                let mut items = vec![ItemStack::Empty; bots_first(kind).unwrap_or(1)];
                // Now and then a content that ends among the bot's slots.
                let bots = if self.below(6) == 0 {
                    self.below(36)
                } else {
                    36
                };
                if bots_first(kind).is_some() {
                    items.extend((0..bots).map(|of_36| self.tells(9 + of_36)));
                }
                ("a screen's content", one(&content(number, items)))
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
            14 => ("a close", one(&closing())),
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
            18 => {
                let replies = ClientboundGamePacket::AwardStats(ClientboundAwardStats {
                    stats: std::collections::HashMap::new(),
                });
                ("the reply to a close", one(&replies))
            }
            19 | 20 => {
                self.holds_any();
                ("the held slot", vec![self.names()])
            }
            _ => self.says_something_rare(),
        }
    }

    fn says_something_rare(&mut self) -> (&'static str, Vec<Vec<u8>>) {
        match self.below(7) {
            0 => {
                self.moves_the_bot();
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

/// Each slot that's known is what `server` told last, and the held one the
/// one it has.
fn assert_known_is_the_latest(scene: &Scene, server: &Server, said: &[String]) {
    let facts = scene.facts();
    let held = facts.held().map(HotbarSlot::get);
    assert!(
        held.is_none_or(|held| held == server.held),
        "slot {held:?} is known as held, and the server has {}: {said:#?}",
        server.held
    );
    for index in LiveSlot::all() {
        let last = &server.slots[usize::from(index.get())];
        let right = match facts.slot(index) {
            SlotValue::NotKnown => true,
            SlotValue::Empty => *last == Last::Told(ItemStack::Empty),
            SlotValue::Item(item) => {
                let count = i32::try_from(item.item().count().get()).unwrap();
                *last == Last::Told(ItemStack::new(ItemKind::Stone, count))
            }
        };
        assert!(
            right,
            "slot {index:?} is known as {:?}, and the server told {last:?} last: {said:#?}",
            facts.slot(index)
        );
    }
}

/// One session's worth of what a server may say, `steps` things long, with
/// about `in_a_frame` of them in each frame. Returns how many slots were
/// known, over all its frames.
fn a_session(seed: u64, steps: usize, in_a_frame: usize) -> usize {
    let mut server = Server::new(seed);
    let mut scene = Scene::new();
    // What the bot names itself, which reaches the server at once here.
    let named = Arc::new(Mutex::new(None));
    let as_sent = Arc::clone(&named);
    scene
        .app
        .add_observer(move |packet: On<SendGamePacketEvent>| {
            if let ServerboundGamePacket::SetCarriedItem(held) = &packet.packet {
                *as_sent.lock().unwrap() = Some(u8::try_from(held.slot).unwrap());
            }
        });
    scene.app.world_mut().run_schedule(GameTick);
    let mut said = vec![format!("seed {seed}")];
    let mut frame = vec![sent(&login(BOT)), server.names(), server.inventory()];
    let mut known_slots = 0;
    for _ in 0..steps {
        let (what, packets) = server.says();
        said.push(what.to_owned());
        frame.extend(packets);
        // Some frames hold one packet, some many.
        if server.below(in_a_frame) != 0 {
            continue;
        }
        if server.below(12) == 0 {
            said.push("the bot dies".to_owned());
            let bot = scene.bot;
            scene.app.world_mut().write_message(DeathEvent {
                entity: bot,
                packet: None,
            });
        }
        said.push("- the frame's end".to_owned());
        scene.frame(core::mem::take(&mut frame));
        assert_known_is_the_latest(&scene, &server, &said);
        known_slots += known(&scene.facts()).len();
        if server.below(4) == 0
            && let Some(screen) = scene.view().screen
        {
            said.push("the bot closes the screen".to_owned());
            scene.command(MenuCommand::Close(screen.id()));
            assert_known_is_the_latest(&scene, &server, &said);
        }
        if server.below(6) == 0 {
            let slot = u8::try_from(server.below(9)).unwrap();
            said.push(format!("the bot selects slot {slot}"));
            scene.selects(slot);
            server.held = named.lock().unwrap().take().unwrap_or(server.held);
            assert_known_is_the_latest(&scene, &server, &said);
        }
    }

    // However it went, a close, the held slot's name and a whole inventory
    // make it all known. In a frame of their own: a packet nobody read has no
    // exact place in one that a configuration is in, and counts at its end
    // too (`crate::unread`).
    scene.frame(frame);
    said.push("- the frame's end, a close, the held slot and the inventory".to_owned());
    assert_known_is_the_latest(&scene, &server, &said);
    scene.frame([sent(&closing()), server.names(), server.inventory()]);
    assert_known_is_the_latest(&scene, &server, &said);
    assert!(scene.facts().inventory_is_whole(), "{said:#?}");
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
    let known_slots: usize = (0..4).map(|seed| a_session(seed, 500, in_a_frame)).sum();

    // It isn't true only because nothing is ever known.
    assert!(known_slots > at_least, "{known_slots} known slots in all");
}
