//! Any small world of rock, and anything that may happen in it: no message tells what there's no
//! way to from the bot and no sky above, held against [`Truth`] at the moment each is made.

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::super::*;
use super::hidden::in_rock;
use super::world::{
    NAMELESS, Place, Rig, SLAB, Truth, World, assert_true_to, block, chunk, kind, rock, sign, spot,
    state, state_name,
};
use crate::script::BlockPosition;

#[derive(Debug, Clone)]
enum Event {
    /// A row of blocks along an axis becomes this.
    Dig(Place, usize, i32, Block),
    /// A chunk comes, all of this, with a row of something else in it; or one leaves.
    Load(ChunkPos, Block, Place, Block),
    Unload(ChunkPos),
    Stand(Place),
    Enter(i32, u16),
    Entity(i32, Place, f32),
    EntityGone(i32),
    BlockEntity(Place),
    BlockEntityGone(Place),
    Pass(i64),
    Make(u8),
    Send(u8),
    Lose,
}

/// Near the bot, and at the borders of chunks, of sections and of the picture.
const LOW: &[i32] = &[0, 1, 14, 15, 16, 17, 18, 31];
/// The same in a world of 27 sections: a picture shows 24, up to 383 or down to 48.
const HIGH: &[i32] = &[15, 16, 17, 18, 47, 48, 383, 384, 399, 400, 431];

fn a_place(heights: &'static [i32]) -> impl Strategy<Value = Place> {
    let side = || prop::sample::select(vec![-17, -16, -2, -1, 0, 1, 2, 3, 7, 15, 16, 31, 32]);
    (side(), prop::sample::select(heights), side())
}

/// Rock, the ores a server fakes, what one can see through, and what's open to its sides alone.
fn a_block() -> impl Strategy<Value = Block> {
    prop_oneof![
        6 => Just(Block::Air),
        4 => (0..4_u16).prop_map(rock),
        2 => (0..3_u16).prop_map(state),
        2 => (SLAB..SLAB + 2).prop_map(state),
        1 => Just(Block::Missing),
        1 => Just(Block::State(NAMELESS)),
    ]
}

fn event(heights: &'static [i32]) -> impl Strategy<Value = Event> {
    let a_chunk = || (-2..=2_i32, -2..=2_i32).prop_map(|(x, z)| chunk(x, z));
    let a_place = move || a_place(heights);
    let (is_high, top) = (heights == HIGH, heights.last().copied().unwrap());
    prop_oneof![
        // Shafts from the world's top, and what closes them again.
        if is_high { 8 } else { 1 } => (a_place(), a_block()).prop_map(move |((x, y, z), block)| {
            Event::Dig((x, y, z), 1, top - y + 1, block)
        }),
        12 => (a_place(), 0..3_usize, 1..18_i32, a_block())
            .prop_map(|(at, axis, length, block)| Event::Dig(at, axis, length, block)),
        2 => (a_chunk(), (0..3_u16).prop_map(rock), a_place(), a_block())
            .prop_map(|(at, base, row, block)| Event::Load(at, base, row, block)),
        1 => a_chunk().prop_map(Event::Unload),
        3 => a_place().prop_map(Event::Stand),
        1 => (-1..=1_i32, 1..=2_u16).prop_map(move |(low, count)| {
            if is_high { Event::Enter(0, 25 + count) } else { Event::Enter(low, count) }
        }),
        3 => (1..5_i32, a_place(), prop::sample::select(vec![0.25, 1.4, 2.9]))
            .prop_map(|(id, at, height)| Event::Entity(id, at, height)),
        1 => (1..5_i32).prop_map(Event::EntityGone),
        2 => a_place().prop_map(Event::BlockEntity),
        1 => a_place().prop_map(Event::BlockEntityGone),
        5 => prop::sample::select(vec![50, 300, 1100, 5100]).prop_map(Event::Pass),
        8 => (1..8_u8).prop_map(Event::Make),
        8 => (1..8_u8).prop_map(Event::Send),
        2 => Just(Event::Lose),
    ]
}

/// A small world of rock, and everything that's told of it held against what's to be seen in it
/// at that moment.
struct Judge {
    rig: Rig,
    truth: Option<Truth>,
    /// The names told, and at which place in the picture how many there were.
    names: Vec<Name>,
    named_at: Vec<(u32, usize)>,
    area: Option<Area>,
}

impl Judge {
    fn new(world: World) -> Self {
        Self {
            rig: Rig::new(world, Radius::One),
            truth: None,
            names: Vec::new(),
            named_at: Vec::new(),
            area: None,
        }
    }

    fn mark(&mut self, at: BlockPosition, to: Block) {
        self.rig.encoder.mark_block(at);
        self.rig.world.set(at, to);
    }

    fn happens(&mut self, event: &Event) {
        match *event {
            Event::Pass(millis) => return self.rig.pass(millis),
            Event::Make(count) => return (0..count).for_each(|_| _ = self.make()),
            Event::Send(count) => {
                for _ in 0..count.min(u8::try_from(self.rig.made.len()).unwrap()) {
                    self.rig.send();
                }
                return;
            }
            Event::Lose => return self.lose(),
            _ => self.truth = None,
        }
        let rig = &mut self.rig;
        match *event {
            Event::Dig((x, y, z), axis, length, to) => {
                for step in 0..length {
                    let on = |along: usize, at: i32| if along == axis { at + step } else { at };
                    self.mark(block(on(0, x), on(1, y), on(2, z)), to);
                }
            }
            Event::Load(at, base, (x, y, _), to) => {
                rig.encoder.mark_chunk(at);
                rig.world.load(at, base);
                for z in 0..16 {
                    let along = block(at.x() * 16 + x.rem_euclid(16), y, at.z() * 16 + z);
                    rig.world.set(along, to);
                }
            }
            Event::Unload(at) => _ = rig.world.chunks.remove(&at),
            Event::Stand((x, y, z)) => {
                let [x, y, z] = [x, y, z].map(f64::from);
                rig.world.walk_to(x + 0.5, y, z + 0.5);
            }
            Event::Enter(low, count) => {
                let dimension = Dimension::new(kind("test:rock"), low, count).unwrap();
                rig.encoder.enter(dimension.clone());
                rig.world.dimension = dimension;
            }
            Event::Entity(id, (x, y, z), height) => {
                let [x, y, z] = [x, y, z].map(f64::from);
                let size = [0.9, height];
                let name = format!("kind_{id}_{}", (x + z).rem_euclid(3.0));
                let one = Entity::new(id, kind(&name), size, spot(x + 0.5, y + 0.25, z + 0.5));
                rig.world.entities.insert(id, one);
            }
            Event::EntityGone(id) => _ = rig.world.entities.remove(&id),
            Event::BlockEntity((x, y, z)) => {
                let one = sign(block(x, y, z));
                let name = format!("chest_{}", (x + z).rem_euclid(3));
                let one = BlockEntity {
                    kind: kind(&name),
                    ..one
                };
                rig.world.block_entities.insert((x, y, z), one);
            }
            Event::BlockEntityGone(at) => _ = rig.world.block_entities.remove(&at),
            Event::Pass(_) | Event::Make(_) | Event::Send(_) | Event::Lose => {}
        }
        self.rig.encoder.settle();
    }

    fn lose(&mut self) {
        let Some(place) = self.rig.made.front().map(Draft::place) else {
            return;
        };
        self.rig.lose();
        while let Some((_, before)) = self.named_at.pop_if(|(at, _)| *at >= place) {
            self.names.truncate(before);
        }
    }

    /// Plays it, and then until it's quiet. Once it is, the picture is exactly what's to be
    /// seen.
    fn plays(mut self, events: &[Event]) {
        for event in events {
            self.happens(event);
        }

        for _ in 0..24 {
            while !self.rig.made.is_empty() {
                self.rig.send();
            }
            for _ in 0..1000 {
                if !self.make() {
                    break;
                }
                self.rig.send();
            }
            self.rig.pass(500);
        }
        let area = self.area.unwrap();
        assert_eq!(self.rig.viewer.area(), Some(area));
        let truth = Truth::of(&self.rig.world, &area).worked_out();
        let some = every(7, &area).chain(truth.seen());
        assert_true_to(&truth, &self.rig.viewer, &self.rig.world, some);
    }

    /// Makes a message and holds it against what's to be seen now.
    fn make(&mut self) -> bool {
        let Some(packet) = self.rig.make() else {
            return false;
        };
        match &packet.message {
            Message::Begin { area, .. } => {
                self.names.clear();
                self.named_at.clear();
                self.area = Some(*area);
            }
            Message::Enter { area, .. } | Message::Area(area) => self.area = Some(*area),
            _ => {}
        }
        if matches!(
            packet.message,
            Message::Begin { .. } | Message::Enter { .. } | Message::Area(_)
        ) {
            self.truth = None;
            return true;
        }
        let area = self.area.unwrap();
        let world = &self.rig.world;
        let truth = self.truth.get_or_insert_with(|| Truth::of(world, &area));
        match &packet.message {
            Message::Names(names) => {
                let states: BTreeSet<_> = truth.seen().map(|at| world.get(at)).collect();
                let mut seen: BTreeSet<_> = states.into_iter().filter_map(name_of).collect();
                let entities = world.entities.values();
                let held = entities.filter(|one| one.id() == 1 || truth.holds(one));
                seen.extend(held.map(|one| one.kind().to_string()));
                let chests = world.block_entities.values();
                let shown = chests.filter(|one| truth.sees(one.at));
                seen.extend(shown.map(|one| one.kind.to_string()));
                for name in names {
                    let nameless = name.as_str().is_empty();
                    assert!(
                        nameless || seen.contains(name.as_str()),
                        "{name:?} is hidden"
                    );
                }
                self.named_at.push((packet.place, self.names.len()));
                self.names.extend(names.iter().cloned());
            }
            Message::Chunk { at, sections } => {
                for y in area.heights() {
                    let own = sections.iter().find(|(height, _)| *height == y);
                    let section = SectionPos { chunk: *at, y };
                    for cell in Cell::all() {
                        let code = own.map_or(Code::AIR, |(_, own)| own.code(cell));
                        fits(world, truth, &self.names, section.block(cell), code);
                    }
                }
            }
            Message::Changes(changes) => {
                for change in changes {
                    match &change.now {
                        Changed::Whole(own) => Cell::all().for_each(|cell| {
                            let at = change.at.block(cell);
                            fits(world, truth, &self.names, at, own.code(cell));
                        }),
                        Changed::Cells(cells) => cells.iter().for_each(|(cell, code)| {
                            let at = change.at.block(*cell);
                            fits(world, truth, &self.names, at, *code);
                        }),
                    }
                }
            }
            Message::Moves(moves) => {
                assert_eq!(moves.left_out, 0);
                let told = moves.seen.iter().map(|one| (one.id(), one.spot()));
                for (id, at) in told.chain(moves.moved.iter().map(|one| (one.id, one.spot))) {
                    let own = &world.entities[&id];
                    assert_eq!(own.spot(), at);
                    assert!(id == 1 || truth.holds(own), "{own:?} is hidden");
                }
            }
            Message::BlockEntities(them) => {
                assert_eq!(them.left_out, 0);
                assert!(them.seen.iter().all(|one| truth.sees(one.at)));
            }
            _ => {}
        }
        true
    }
}

/// The name of a block's state, where it has one.
fn name_of(block: Block) -> Option<String> {
    match block {
        Block::State(state) if state != NAMELESS => Some(state_name(state.0)),
        _ => None,
    }
}

/// One block of so many in the whole picture. The others aren't even made: that took a third of the
/// time of a case.
fn every(nth: usize, area: &Area) -> impl Iterator<Item = BlockPosition> {
    let chunks = area.chunks();
    let sections = chunks.flat_map(|chunk| area.heights().map(move |y| SectionPos { chunk, y }));
    let (sections, cells): (Vec<_>, Vec<_>) = (sections.collect(), Cell::all().collect());
    let all = (0..sections.len() * cells.len()).step_by(nth);
    all.map(move |at| sections[at / cells.len()].block(cells[at % cells.len()]))
}

/// A block is told as it is, or as hidden: then it's told later what it is, if it's to be seen.
fn fits(world: &World, truth: &Truth, names: &[Name], at: BlockPosition, code: Code) {
    if code == Code::HIDDEN {
        return;
    }
    assert!(truth.sees(at), "{at:?} is hidden and told as {code:?}");
    let name = code.name().map(|index| names[index].as_str());
    match world.get(at) {
        Block::Air => assert_eq!(code, Code::AIR, "{at:?}"),
        Block::Missing | Block::State(NAMELESS) => {
            assert!(code == Code::MISSING || name == Some(""), "{at:?} {name:?}");
        }
        block @ Block::State(_) => {
            assert_eq!(name.map(str::to_owned), name_of(block), "{at:?}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        max_shrink_iters: 500,
        ..ProptestConfig::default()
    })]

    /// For any world of rock and holes, and any order of openings, closings, moves, chunks that
    /// come and go, losses and other worlds: no message tells what there's no way to at that
    /// moment and no sky above, no block, no name, no entity and no number.
    #[test]
    fn nothing_is_ever_told_that_is_hidden(
        events in prop::collection::vec(event(LOW), 1..50),
    ) {
        Judge::new(in_rock()).plays(&events);
    }
}

proptest! {
    // CI's `PROPTEST_CASES` wins over this number: there it's 1,000 of these large worlds.
    #![proptest_config(ProptestConfig {
        cases: 24,
        max_shrink_iters: 100,
        ..ProptestConfig::default()
    })]

    /// The same where the world goes on above the picture, which begins no sky.
    #[test]
    fn nor_is_it_where_the_world_is_higher_than_the_picture(
        events in prop::collection::vec(event(HIGH), 1..40),
    ) {
        let mut world = in_rock();
        world.dimension = Dimension::new(kind("test:high"), 0, 27).unwrap();
        Judge::new(world).plays(&events);
    }
}
