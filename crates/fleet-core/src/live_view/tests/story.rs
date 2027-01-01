//! Any order of events: a viewer that follows shows the world as it is or was a moment ago,
//! never one it wasn't; and once all is quiet, exactly what of it is to be seen from where the
//! bot is ([`Truth`](super::world::Truth)). One that lost a message or joined late shows it with
//! the next picture, and knows until then that it doesn't.
//!
//! Between the encoder and the viewers is an [`Outbox`]. What became of a message reaches the
//! encoder when it likes: late, twice, and after the word about a later one.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use super::super::*;
use super::world::{
    HIDDEN, NAMELESS, Place, Rig, World, assert_true, chunk, kind, place, point, rock, seen, sign,
    state,
};
use crate::script::BlockPosition;

/// The blocks that are looked at: at both sides of a chunk's borders and of a section's.
const PLACES: [BlockPosition; 9] = [
    block_at(0, 8, 0),
    block_at(-1, 8, 0),
    block_at(15, 15, 15),
    block_at(16, 16, 15),
    block_at(16, 31, 16),
    block_at(3, 0, 40),
    block_at(33, 5, 3),
    block_at(-30, 20, -30),
    block_at(4, 40, 4),
];

const fn block_at(x: i32, y: i32, z: i32) -> BlockPosition {
    BlockPosition { x, y, z }
}

#[derive(Debug, Clone, Copy)]
enum Event {
    Set(usize, Block),
    /// A block changes many times between two messages, among 1,100 others of its section.
    Storm(usize, Block),
    Load(ChunkPos, Block),
    Unload(ChunkPos),
    Walk(i32, i32),
    Jump(i32, i32),
    /// Another world, its chunks not there yet.
    Enter(u16),
    /// The entity with this number at this x and height. Number 1 is the bot's.
    Entity(i32, i32, i32),
    EntityGone(i32),
    BlockEntity(usize),
    BlockEntityGone(usize),
    Wider(bool),
    Pass(i64),
    /// So many messages are made.
    Make(u8),
    /// The oldest goes out: the first viewer takes it, and the second only with luck.
    Send(bool),
    Lose,
    /// The encoder hears one of the words that wait, or one it has heard before.
    Hear(usize),
    HearAgain(usize),
    /// The second viewer goes, and another one comes.
    Join,
    Anew,
}

fn any_state() -> impl Strategy<Value = Block> {
    prop_oneof![
        Just(Block::Air),
        Just(Block::Missing),
        Just(state(NAMELESS.0)),
        (0..12_u16).prop_map(state),
        (0..3_u16).prop_map(rock),
    ]
}

fn any_chunk() -> impl Strategy<Value = ChunkPos> {
    (-2..=2_i32, -2..=2_i32).prop_map(|(x, z)| chunk(x, z))
}

fn event() -> impl Strategy<Value = Event> {
    let at = 0..PLACES.len();
    let steps = || -40..40_i32;
    prop_oneof![
        8 => (at.clone(), any_state()).prop_map(|(at, block)| Event::Set(at, block)),
        1 => (at.clone(), any_state()).prop_map(|(at, block)| Event::Storm(at, block)),
        6 => (any_chunk(), any_state()).prop_map(|(at, base)| Event::Load(at, base)),
        2 => any_chunk().prop_map(Event::Unload),
        2 => (steps(), steps()).prop_map(|(x, z)| Event::Walk(x, z)),
        1 => (steps(), steps()).prop_map(|(x, z)| Event::Jump(x, z)),
        1 => prop_oneof![1..5_u16, Just(60)].prop_map(Event::Enter),
        2 => (0..4_i32, steps(), prop_oneof![Just(20), Just(-20), Just(100), Just(700), Just(2000)])
            .prop_map(|(id, x, y)| Event::Entity(id, x, y)),
        1 => (0..4_i32).prop_map(Event::EntityGone),
        2 => at.clone().prop_map(Event::BlockEntity),
        1 => at.prop_map(Event::BlockEntityGone),
        1 => any::<bool>().prop_map(Event::Wider),
        6 => prop_oneof![Just(50), Just(300), Just(6000)].prop_map(Event::Pass),
        12 => (1..6_u8).prop_map(Event::Make),
        12 => prop::bool::weighted(0.8).prop_map(Event::Send),
        2 => Just(Event::Lose),
        12 => any::<usize>().prop_map(Event::Hear),
        2 => any::<usize>().prop_map(Event::HearAgain),
        1 => Just(Event::Join),
        1 => Just(Event::Anew),
    ]
}

/// What a world had at each looked-at place, and which entities it had where, at any time.
#[derive(Default)]
struct Past {
    blocks: BTreeSet<(Place, Block)>,
    entities: BTreeSet<(i32, [i32; 3])>,
    block_entities: BTreeSet<Place>,
    bots: Vec<Option<Bot>>,
}

/// Sends the drafts in order, as whoever is behind the encoder does, and keeps what became of
/// them until the encoder hears it.
#[derive(Default)]
struct Outbox {
    /// The place a lost draft leaves open: what comes before a draft with that place, or before
    /// a picture's beginning, is void.
    open: Option<u32>,
    /// What the encoder hasn't heard: whether a draft went out.
    words: Vec<(Ticket, bool)>,
    heard: Vec<(Ticket, bool)>,
}

impl Outbox {
    /// Whether this draft may go out, being the oldest there is.
    fn takes(&mut self, draft: &Draft) -> bool {
        let takes = draft.place() == 0 || self.open.is_none_or(|open| open == draft.place());
        if takes {
            self.open = None;
        }
        takes
    }

    /// The encoder hears the word at `index`, whichever that is.
    fn tell(&mut self, index: usize, encoder: &mut Encoder) {
        if self.words.is_empty() {
            return;
        }
        let word = self.words.swap_remove(index % self.words.len());
        self.heard.push(word);
        hear(word, encoder);
    }
}

fn hear((ticket, went_out): (Ticket, bool), encoder: &mut Encoder) {
    if went_out {
        encoder.sent(ticket);
    } else {
        encoder.lost(ticket);
    }
}

struct Story {
    rig: Rig,
    outbox: Outbox,
    /// The viewer that misses messages and joins late.
    other: Viewer,
    /// How many worlds there were. Each has a name of its own, so that a viewer says which it
    /// shows.
    worlds: usize,
    pasts: BTreeMap<String, Past>,
}

fn world_named(number: usize, sections: u16) -> Dimension {
    Dimension::new(kind(&format!("test:world_{number}")), 0, sections).unwrap()
}

impl Story {
    fn new() -> Self {
        let mut world = World::of_air(2);
        world.dimension = world_named(0, 3);
        world.walk_to(0.5, 20.0, 0.5);
        let mut story = Self {
            rig: Rig::new(world, Radius::One),
            outbox: Outbox::default(),
            other: Viewer::new(),
            worlds: 0,
            pasts: BTreeMap::new(),
        };
        story.remember();
        story
    }

    fn remember(&mut self) {
        let world = &self.rig.world;
        let name = world.dimension.name().as_str().to_owned();
        let past = self.pasts.entry(name).or_default();
        for at in PLACES {
            let shown = match world.get(at) {
                Block::State(NAMELESS) => Block::Missing,
                block => block,
            };
            past.blocks.insert((place(at), shown));
        }
        for entity in world.entities.values() {
            past.entities.insert((entity.id(), entity.spot().at));
        }
        past.block_entities.extend(world.block_entities.keys());
        past.bots.push(world.bot);
    }

    /// The event, as the reader of a world would tell it: marked, and written only then.
    fn happens(&mut self, event: Event) {
        let rig = &mut self.rig;
        let chunk_marks = |rig: &mut Rig, at| {
            rig.encoder.mark_chunk(at);
            assert!(rig.make().is_none(), "it isn't written yet");
        };
        match event {
            Event::Set(at, block) => {
                rig.encoder.mark_block(PLACES[at]);
                assert!(rig.make().is_none(), "it isn't written yet");
                rig.world.set(PLACES[at], block);
            }
            Event::Storm(at, block) => {
                let section = SectionPos::holding(PLACES[at]);
                for cell in Cell::all().take(1100) {
                    rig.encoder.mark_block(section.block(cell));
                }
                rig.world.set(PLACES[at], Block::Air);
                rig.encoder.mark_block(PLACES[at]);
                rig.world.set(PLACES[at], block);
            }
            Event::Load(at, base) => {
                chunk_marks(rig, at);
                rig.world.load(at, base);
            }
            Event::Unload(at) => {
                rig.world.chunks.remove(&at);
            }
            Event::Walk(x, z) => rig.world.walk_to(f64::from(x), 20.0, f64::from(z)),
            Event::Jump(x, z) => {
                rig.encoder.mark_jump();
                rig.world.walk_to(f64::from(x), 30.0, f64::from(z));
            }
            Event::Enter(sections) => {
                self.worlds += 1;
                let dimension = world_named(self.worlds, sections);
                rig.encoder.enter(dimension.clone());
                assert!(rig.make().is_none(), "it isn't written yet");
                rig.world = World::empty();
                rig.world.dimension = dimension;
                rig.world.walk_to(0.5, 20.0, 0.5);
            }
            Event::Entity(id, x, y) => {
                rig.world.entities.insert(id, {
                    let at = point(f64::from(x), f64::from(y), 1.0);
                    let at = Spot::new(at, Angle(1), Angle(2));
                    let name = if x % 3 == 0 { "Bessie" } else { "" };
                    let kind = kind(["cow", "pig"][usize::from(x % 2 == 0)]);
                    Entity::new(id, kind, [0.9, 1.4], at).named(name)
                });
            }
            Event::EntityGone(id) => {
                rig.world.entities.remove(&id);
            }
            Event::BlockEntity(at) => {
                let at = PLACES[at];
                rig.world.block_entities.insert(place(at), sign(at));
            }
            Event::BlockEntityGone(at) => {
                rig.world.block_entities.remove(&place(PLACES[at]));
            }
            Event::Wider(wider) => {
                let radius = if wider { Radius::Two } else { Radius::One };
                rig.encoder.set_radius(radius);
            }
            Event::Pass(millis) => rig.pass(millis),
            Event::Make(count) => {
                for _ in 0..count {
                    rig.make();
                }
            }
            Event::Send(luck) => self.send(luck),
            Event::Lose => self.lose(),
            Event::Hear(index) => self.outbox.tell(index, &mut rig.encoder),
            Event::HearAgain(index) => {
                let heard = &self.outbox.heard;
                if let Some(word) = heard.get(index % heard.len().max(1)) {
                    hear(*word, &mut rig.encoder);
                }
            }
            Event::Join => self.other = Viewer::new(),
            Event::Anew => rig.encoder.begin_anew(),
        }
        self.rig.encoder.settle();
        self.remember();
    }

    /// The oldest draft goes out, if it isn't void.
    fn send(&mut self, luck: bool) {
        let Some(draft) = self.rig.made.pop_front() else {
            return;
        };
        let takes = self.outbox.takes(&draft);
        self.outbox.words.push((draft.ticket(), takes));
        if takes {
            self.rig.viewer.take(draft.bytes()).unwrap();
            if luck {
                self.other.take(draft.bytes()).unwrap();
            }
        }
    }

    /// The oldest draft is lost, if it isn't void anyway.
    fn lose(&mut self) {
        let Some(draft) = self.rig.made.pop_front() else {
            return;
        };
        if self.outbox.takes(&draft) {
            self.outbox.open = Some(draft.place());
        }
        self.outbox.words.push((draft.ticket(), false));
    }

    /// Whoever follows shows only what its world had at some time, all of it.
    fn judge(&self) {
        for viewer in [&self.rig.viewer, &self.other] {
            if viewer.standing() != Standing::Following {
                continue;
            }
            let past = &self.pasts[viewer.dimension().unwrap().name().as_str()];
            for at in PLACES {
                let shown = seen(viewer, at);
                // What's hidden now and what's to be seen now is for the end, and for
                // `hidden.rs`.
                assert!(
                    [Block::Missing, HIDDEN].contains(&shown)
                        || past.blocks.contains(&(place(at), shown)),
                    "{shown:?} was never at {at:?}"
                );
            }
            for entity in viewer.entities() {
                assert!(past.entities.contains(&(entity.id(), entity.spot().at)));
            }
            for one in viewer.block_entities() {
                assert!(past.block_entities.contains(&place(one.at)));
            }
            assert!(viewer.bot().is_none() || past.bots.contains(&viewer.bot()));
        }
    }

    /// All goes quiet, and every message arrives.
    fn ends(&mut self) {
        for _ in 0..12 {
            let mut count = 0;
            loop {
                while !self.rig.made.is_empty() {
                    self.send(true);
                }
                while !self.outbox.words.is_empty() {
                    self.outbox.tell(count, &mut self.rig.encoder);
                }
                if self.rig.make().is_none() {
                    break;
                }
                count += 1;
                assert!(count < 1000, "it never ends");
            }
            self.judge();
            self.rig.pass(1000);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        max_shrink_iters: 2000,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_viewer_shows_the_true_world_or_knows_that_it_doesnt(
        events in prop::collection::vec(event(), 1..120),
    ) {
        let mut story = Story::new();
        for event in events {
            story.happens(event);
            story.judge();
        }

        // The first viewer took every message that went out, so it's never behind.
        story.ends();
        assert_true(&story.rig.viewer, &story.rig.world, PLACES);
        if story.other.standing() == Standing::Following {
            assert_true(&story.other, &story.rig.world, PLACES);
        }

        // Whoever lost one or came late follows the next picture.
        story.rig.encoder.begin_anew();
        story.ends();
        for viewer in [&story.rig.viewer, &story.other] {
            assert_true(viewer, &story.rig.world, PLACES);
        }
    }
}
