//! What a hostile server can't do, however much it sends.

use std::collections::{BTreeMap, BTreeSet};

use chrono::TimeDelta;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use rstest::rstest;

use super::super::caps::{
    BURST, BYTES_A_SECOND, MAX_BLOCK_ENTITIES, MAX_DETAIL_BYTES, MAX_ENTITIES, MAX_INFLATED,
    MAX_NAMES, MAX_NAMES_A_MESSAGE, WORK_A_LOOK, WORK_AT_ONCE, WORK_IN_DEBT,
};
use super::super::*;
use super::world::{
    HIDDEN, Rig, World, around, assert_true, block, chunk, cow, kind, rock, sign, start, state,
};
use crate::script::Identifier;

/// A world in which every block differs from the next, and changes with `turn`.
struct Noise {
    world: World,
    turn: u16,
    states: u16,
}

impl Noise {
    fn state(&self, at: SectionPos, cell: u16) -> Block {
        let place = at.chunk.x() * 31 + at.chunk.z() * 17 + at.y * 7;
        let number = i64::from(cell) + i64::from(place) * 4099 + i64::from(self.turn) * 257;
        state(u16::try_from(number.rem_euclid(i64::from(self.states))).unwrap())
    }
}

impl Scene for Noise {
    fn bot(&self) -> Option<Bot> {
        self.world.bot
    }

    fn has_chunk(&self, _: ChunkPos) -> bool {
        true
    }

    fn section(&self, at: SectionPos, blocks: &mut Blocks) {
        for (place, cell) in blocks.as_mut_slice().iter_mut().zip(0..) {
            *place = self.state(at, cell);
        }
    }

    fn block(&self, at: crate::script::BlockPosition) -> Block {
        self.state(SectionPos::holding(at), Cell::holding(at).get())
    }

    fn name(&self, state: StateId) -> Option<Name> {
        self.world.name(state)
    }

    fn is_open(&self, _: StateId) -> bool {
        true
    }

    fn lets_sky_through(&self, _: StateId) -> bool {
        true
    }

    fn entities(&self, space: &OpenSpace<'_>) -> Listed<Entity> {
        self.world.entities(space)
    }

    fn block_entities(&self, space: &OpenSpace<'_>) -> Listed<BlockEntity> {
        self.world.block_entities(space)
    }
}

/// Blocks near the bot change all the time, almost each its own state, and a chunk comes anew
/// each time; and beside that the bot is put to and fro, or somebody asks for a new picture all
/// the time. No message is too large, what goes out stays in the budget, and the viewer follows.
#[rstest]
#[case::and_the_bot_stands_still(2_000, false, false)]
#[case::and_the_bot_is_put_to_and_fro(2_000, true, false)]
#[case::and_somebody_asks_for_pictures(2_000, false, true)]
#[case::all_at_once_with_every_state_there_is(37_840, true, true)]
fn changes_without_end_stay_within_every_bound(
    #[case] states: u16,
    #[case] jumps: bool,
    #[case] asks: bool,
) {
    let mut noise = Noise {
        world: World::empty(),
        turn: 0,
        states,
    };
    for id in 0..700_i16 {
        let one = cow(i32::from(id), f64::from(id) / 100.0);
        noise.world.entities.insert(i32::from(id), one);
    }
    let mut encoder = Encoder::new(Radius::Two, &mut StdRng::seed_from_u64(3));
    encoder.enter(noise.world.dimension.clone());
    let mut budget = ByteBudget::new();
    let mut viewer = Viewer::new();
    let (mut now, mut sent, mut largest) = (start(), 0, 0);
    let cells: Vec<_> = Cell::all().collect();

    for tick in 0..1200_u16 {
        now += TimeDelta::milliseconds(50);
        noise.turn = tick;
        for y in -4..20 {
            let section = SectionPos {
                chunk: chunk(i32::from(tick % 5) - 2, 0),
                y,
            };
            for cell in &cells[..1100] {
                encoder.mark_block(section.block(*cell));
            }
        }
        encoder.mark_chunk(chunk(1, 1));
        if jumps {
            noise.world.walk_to(f64::from(tick % 2) * 100.0, 64.0, 0.5);
            encoder.mark_jump();
        }
        if asks {
            encoder.begin_anew();
        }
        encoder.settle();
        while budget.wait(now).is_zero()
            && let Some(draft) = encoder.next(now, &noise)
        {
            let made = draft.bytes().len();
            largest = largest.max(made);
            // As if nothing could be deflated.
            budget.spend(made, now);
            sent += made;
            encoder.sent(draft.ticket());
            assert_eq!(viewer.take(draft.bytes()), Ok(Standing::Following));
        }
    }

    assert!(largest <= MAX_INFLATED, "{largest}");
    // With so few names the chunks are told, and are about as large as they can be.
    assert!(jumps || largest > 190_000, "{largest}");
    let bound = u64::from(BURST) + 60 * u64::from(BYTES_A_SECOND);
    assert!(sent as u64 <= bound + MAX_INFLATED as u64, "{sent}");
}

/// All of these chunks is another block now, and the encoder hears of a layer of each section:
/// enough to tell it whole.
fn change_all(rig: &mut Rig, chunks: &[ChunkPos], to: Block) {
    for at in chunks {
        rig.world.load(*at, to);
        for y in (-4..20).map(|section| section * 16 + 5) {
            for (x, z) in (0..256).map(|column| (column % 16, column / 16)) {
                let at = block(at.x() * 16 + x, y, at.z() * 16 + z);
                rig.encoder.mark_block(at);
            }
        }
    }
    rig.encoder.settle();
}

/// A line that loses all it's handed has the same made again and again, without anything new to
/// look at. That's work too, and it ends at the bound: nothing more is made until there's time.
#[rstest]
#[case::of_chunks(false)]
#[case::of_changes_and_their_names(true)]
fn what_is_lost_again_and_again_ends_at_the_bound(#[case] changes: bool) {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    if changes {
        change_all(&mut rig, &[chunk(0, 0)], state(7));
    } else {
        rig.encoder.mark_chunk(chunk(0, 0));
        rig.encoder.settle();
    }
    rig.world.read.borrow_mut().clear();

    let mut lost = 0;
    while let Some(packet) = rig.make() {
        match packet.message {
            Message::Moves(_) | Message::BlockEntities(_) => rig.send(),
            _ => {
                rig.lose();
                lost += 1;
            }
        }
        assert!(lost < 200, "it never ends");
    }

    assert!(lost > 10, "{lost}");
    // The cheapest section costs 8 units.
    let may = (WORK_AT_ONCE + WORK_IN_DEBT + 2 * WORK_A_LOOK) / 8;
    let read = rig.world.read.borrow().len();
    assert!(read <= usize::try_from(may).unwrap(), "{read} of {may}");

    rig.pass(5000);
    rig.tell_all();
    let places = [block(3, 5, 3), block(3, 6, 3), block(20, 5, 3)];
    assert_true(&rig.viewer, &rig.world, places);
}

/// A bot in a closed room in the middle of a world of air.
fn closed_room() -> World {
    let mut world = World::of_air(2);
    let room = [block(0, 64, 0), block(0, 65, 0)];
    for at in room.into_iter().flat_map(around) {
        world.set(at, rock(1));
    }
    for at in room {
        world.set(at, Block::Air);
    }
    world
}

/// Everything changes at once, and what's looked at first is where the bot is, whatever was told
/// first.
#[rstest]
#[case::the_lowest_first(false)]
#[case::the_highest_first(true)]
fn what_changed_around_the_bot_is_looked_at_first(#[case] turned: bool) {
    let mut rig = Rig::told(closed_room(), Radius::Two);
    let mut chunks: Vec<_> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| chunk(x, z)))
        .collect();
    if turned {
        chunks.reverse();
    }
    change_all(&mut rig, &chunks, state(7));
    rig.world.read.borrow_mut().clear();

    let _ = rig.make();

    let read = rig.world.read.take();
    assert_eq!(read[0], SectionPos::holding(block(0, 64, 0)));
}

/// What no way and no light leads to any more isn't looked at, whatever changes there.
#[test]
fn what_changes_behind_a_closed_door_costs_no_look() {
    let mut world = World::empty();
    for x in -1..=1 {
        (-1..=1).for_each(|z| world.load(chunk(x, z), rock(0)));
    }
    (20..=65).for_each(|y| world.set(block(0, y, 0), Block::Air));
    let mut rig = Rig::told(world, Radius::One);
    let hole = block(0, 24, 0);
    assert_eq!(rig.sees(hole), Block::Air);
    rig.change(block(0, 62, 0), rock(1));
    rig.tell_all();
    rig.world.read.borrow_mut().clear();

    for cell in Cell::all() {
        let at = SectionPos::holding(hole).block(cell);
        rig.encoder.mark_block(at);
    }
    rig.encoder.settle();
    rig.tell_all();

    assert_eq!(rig.world.read.take(), []);
    assert_eq!(rig.sees(hole), HIDDEN);
}

/// Blocks change in every section without end, as stone into andesite: nothing opens and nothing
/// closes, and there's never time to look at all of it. The bot's own surroundings are looked at
/// first all the same, whatever the server tells first: they stay told, with what goes on there.
#[rstest]
#[case::in_the_open(false, false)]
#[case::in_a_closed_room_and_its_own_are_told_first(true, false)]
#[case::in_a_closed_room_and_its_own_are_told_last(true, true)]
fn a_flood_of_changes_never_darkens_the_bots_own_room(#[case] room: bool, #[case] last: bool) {
    let here = block(0, 64, 0);
    let world = if room {
        closed_room()
    } else {
        World::of_air(2)
    };
    let mut rig = Rig::told(world, Radius::Two);
    let mut sections: Vec<_> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| chunk(x, z)))
        .flat_map(|chunk| (-4..20).map(move |y| SectionPos { chunk, y }))
        .collect();
    let near = |at: &SectionPos| at.chunk.x().abs() + at.chunk.z().abs() + (at.y - 4).abs();
    sections.sort_by_key(near);
    if last {
        sections.reverse();
    }
    let layer: Vec<_> = Cell::all().take(256).collect();

    let mut told_late = 0;
    for tick in 0..130_u16 {
        for at in &sections {
            for cell in &layer {
                rig.encoder.mark_block(at.block(*cell));
            }
        }
        // A flower in the room is another one every 2 seconds.
        let flower = state(1 + tick / 40);
        rig.change(here, flower);
        rig.tell();
        assert_ne!(rig.sees(here), HIDDEN, "after {tick} ticks");
        told_late = if rig.sees(here) == flower {
            0
        } else {
            told_late + 1
        };
        assert!(told_late < 40, "{told_late} ticks late after {tick}");
        rig.pass(50);
    }
}

/// Everything changes at once, into what takes a few bytes a section. No message looks at all of
/// it all the same: what waits comes with the next.
#[test]
fn one_message_of_changes_looks_at_so_much_and_no_more() {
    let mut rig = Rig::told(World::of_air(2), Radius::Two);
    let chunks: Vec<_> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| chunk(x, z)))
        .collect();
    change_all(&mut rig, &chunks, state(7));

    let mut told = 0;
    for _ in 0..100 {
        rig.world.read.borrow_mut().clear();
        while let Some(packet) = rig.make() {
            rig.send();
            if let Message::Changes(changes) = packet.message {
                told += changes.len();
            }
            // What one look reads, at 10 units a section, what one message tells, at 8, and the
            // rest of the chunk that ended in.
            let read = rig.world.read.take().len();
            let most = usize::try_from(WORK_A_LOOK / 10 + WORK_A_LOOK / 8 + 24).unwrap();
            assert!(read <= most, "{read} of {most}");
        }
        rig.pass(50);
    }

    // A few are told twice: what one sees of them from a section nobody looked at yet comes later.
    assert!((25 * 24..25 * 26).contains(&told), "{told}");
    let places = [block(3, 5, 3), block(-30, -59, 40), block(40, 309, -30)];
    assert_true(&rig.viewer, &rig.world, places);
}

/// The largest chunk there can be: every block its own state, with the highest codes.
#[test]
fn the_largest_chunk_fits_into_one_message() {
    let noise = Noise {
        world: World::empty(),
        turn: 0,
        states: 37_840,
    };
    let mut encoder = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(3));
    encoder.enter(noise.world.dimension.clone());
    encoder.settle();
    let mut sizes = Vec::new();
    let mut now = start();
    while sizes.len() < 9 {
        now += TimeDelta::milliseconds(50);
        let Some(draft) = encoder.next(now, &noise) else {
            continue;
        };
        encoder.sent(draft.ticket());
        if matches!(
            Packet::decode(draft.bytes()).unwrap().message,
            Message::Chunk { .. }
        ) {
            sizes.push(draft.bytes().len());
        }
    }

    assert!(
        sizes.iter().all(|size| (190_000..200_000).contains(size)),
        "{sizes:?}"
    );

    // The same as changes, of so many sections that the work of one message would do for two
    // chunks and its bytes don't: each chunk comes whole in a message of its own.
    for at in [chunk(0, 0), chunk(1, 0), chunk(0, 1)] {
        for y in -4..14 {
            for cell in Cell::all() {
                encoder.mark_block(SectionPos { chunk: at, y }.block(cell));
            }
        }
    }
    encoder.settle();
    let mut told = BTreeSet::new();
    while told.len() < 3 {
        now += TimeDelta::milliseconds(250);
        let Some(draft) = encoder.next(now, &noise) else {
            continue;
        };
        encoder.sent(draft.ticket());
        assert!(draft.bytes().len() <= MAX_INFLATED);
        if let Message::Changes(changes) = Packet::decode(draft.bytes()).unwrap().message {
            assert_eq!(changes.len(), 18);
            told.extend(changes.iter().map(|change| change.at.chunk));
        }
    }
}

/// One chunk that comes anew all the time, and one block that changes all the time: neither
/// keeps the rest waiting.
#[test]
fn nothing_waits_forever_behind_what_changes_all_the_time() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);
    for (id, x) in [(5, 3.0), (6, 4.0)] {
        rig.world.entities.insert(id, cow(id, x));
    }
    let far = block(-30, 64, -30);
    rig.world.block_entities.insert((-30, 64, -30), sign(far));
    rig.world.set(far, state(4));

    // One message every 100 ms, as on a poor line.
    let mut taken = 0;
    while rig.sees(far) != state(4) || rig.viewer.block_entities().next().is_none() {
        rig.pass(100);
        rig.encoder.mark_chunk(chunk(0, 0));
        rig.encoder.mark_block(block(17, 64, 1));
        rig.world.walk_to(f64::from(taken) / 1000.0, 64.0, 0.5);
        rig.encoder.settle();
        if rig.make().is_some() {
            rig.send();
        }
        taken += 1;
        assert!(taken < 120, "it waits forever");
    }

    assert_eq!(rig.viewer.entities().count(), 2);
    assert!(rig.viewer.bot().is_some());
}

/// Entities larger than a message together: they take turns, and those left out are counted.
#[test]
fn a_crowd_with_full_open_places_is_told_in_turns() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    let full = Details::default()
        .with(1, vec![9; MAX_DETAIL_BYTES])
        .unwrap();
    for id in 0..600_i16 {
        let one = cow(i32::from(id), f64::from(id) / 100.0).with_details(full.clone());
        rig.world.entities.insert(i32::from(id), one);
    }

    rig.tell_all();

    let shown: BTreeSet<_> = rig.viewer.entities().map(Entity::id).collect();
    assert_eq!(shown, (0..i32::try_from(MAX_ENTITIES).unwrap()).collect());
    assert_eq!(rig.viewer.left_out(), (88, 0));

    // All of them change all the time: each is still told in its turn.
    let mut told = BTreeMap::new();
    for turn in 0..12_u8 {
        for one in rig.world.entities.values_mut() {
            let details = Details::default().with(1, vec![turn; MAX_DETAIL_BYTES]);
            *one = one.clone().with_details(details.unwrap());
        }
        rig.pass(200);
        for message in rig.tell() {
            if let Message::Moves(moves) = message {
                assert!(moves.seen.len() < MAX_ENTITIES);
                for one in moves.seen {
                    *told.entry(one.id()).or_insert(0) += 1;
                }
            }
        }
    }
    assert_eq!(told.len(), MAX_ENTITIES);
    // Two of them fill a message and a bit: none waits for more than two others.
    assert!(told.values().all(|times| *times >= 4));
}

#[test]
fn a_hall_with_more_chests_than_a_picture_holds_counts_the_rest() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    let full = Details::default()
        .with(1, vec![9; MAX_DETAIL_BYTES])
        .unwrap();
    for x in 0..16 {
        for z in 0..16 {
            for y in 60..69 {
                let one = BlockEntity {
                    details: full.clone(),
                    ..sign(block(x, y, z))
                };
                rig.world.block_entities.insert((x, y, z), one);
            }
        }
    }

    for _ in 0..12 {
        rig.pass(1000);
        rig.tell();
    }

    assert_eq!(rig.viewer.block_entities().count(), MAX_BLOCK_ENTITIES);
    assert_eq!(rig.viewer.left_out(), (0, 256));

    // They all go at once.
    rig.world.block_entities.clear();
    rig.pass(1000);
    rig.tell();
    assert_eq!(rig.viewer.block_entities().count(), 0);
    assert_eq!(rig.viewer.left_out(), (0, 0));
}

/// A server can call an entity's kind whatever it likes, if a mod lets it. Past the bound a kind
/// is one without a name, and what's told stays right.
#[test]
fn names_have_a_bound_and_what_is_past_it_is_missing() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    let named = |number: usize| -> Identifier { kind(&format!("kind_{number}")) };
    for round in 0..=MAX_NAMES / MAX_ENTITIES {
        rig.world.entities.clear();
        for id in 0..MAX_ENTITIES {
            let kind = named(round * MAX_ENTITIES + id);
            let id = i32::try_from(id).unwrap();
            let one = Entity::new(id, kind, [1.0; 2], cow(id, 1.0).spot());
            rig.world.entities.insert(id, one);
        }
        rig.pass(200);
        for message in rig.tell() {
            if let Message::Names(told) = message {
                assert!(told.len() <= MAX_NAMES_A_MESSAGE);
            }
        }
    }
    rig.world.set(block(1, 64, 1), state(7));
    rig.encoder.mark_block(block(1, 64, 1));
    rig.encoder.settle();
    rig.tell_all();

    assert_eq!(rig.viewer.standing(), Standing::Following);
    let without = |entity: &&Entity<Code>| rig.viewer.name(*entity.kind()).is_none();
    assert_eq!(rig.viewer.entities().filter(without).count(), MAX_ENTITIES);
    assert_eq!(rig.sees(block(1, 64, 1)), Block::Missing);
    assert_eq!(rig.sees(block(2, 64, 1)), Block::Air);

    // The next picture has room for the names that are needed now.
    rig.encoder.begin_anew();
    rig.pass(5000);
    rig.tell_all();
    assert_eq!(rig.sees(block(1, 64, 1)), state(7));
}

/// Two entities with one number, and places no world reaches.
#[test]
fn a_scene_with_twins_and_impossible_places_breaks_nothing() {
    struct Twins(World);
    impl Scene for Twins {
        fn bot(&self) -> Option<Bot> {
            self.0.bot
        }
        fn has_chunk(&self, at: ChunkPos) -> bool {
            self.0.has_chunk(at)
        }
        fn section(&self, at: SectionPos, blocks: &mut Blocks) {
            self.0.section(at, blocks);
        }
        fn block(&self, at: crate::script::BlockPosition) -> Block {
            self.0.get(at)
        }
        fn name(&self, state: StateId) -> Option<Name> {
            self.0.name(state)
        }
        fn is_open(&self, state: StateId) -> bool {
            self.0.is_open(state)
        }
        fn lets_sky_through(&self, state: StateId) -> bool {
            self.0.lets_sky_through(state)
        }
        fn entities(&self, _: &OpenSpace<'_>) -> Listed<Entity> {
            let list = vec![cow(5, 9.0), cow(5, 3.0), cow(6, 1e300), cow(7, -1e300)];
            Listed {
                list,
                left_out: u32::MAX,
            }
        }
        fn block_entities(&self, _: &OpenSpace<'_>) -> Listed<BlockEntity> {
            let far = block(i32::MAX, i32::MIN, i32::MAX);
            let list = vec![sign(far), sign(block(1, 64, 1)), sign(block(1, 64, 1))];
            Listed { list, left_out: 7 }
        }
    }
    let twins = Twins(World::of_air(1));
    let mut encoder = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(3));
    encoder.enter(twins.0.dimension.clone());
    encoder.mark_block(block(i32::MIN, i32::MAX, i32::MIN));
    encoder.settle();
    let mut viewer = Viewer::new();
    let mut messages = 0;
    while let Some(draft) = encoder.next(start(), &twins) {
        encoder.sent(draft.ticket());
        viewer.take(draft.bytes()).unwrap();
        messages += 1;
        assert!(messages < 100);
    }

    // The nearer one of the two.
    let shown: Vec<_> = viewer
        .entities()
        .map(|one| (one.id(), one.spot()))
        .collect();
    assert_eq!(shown, [(5, cow(5, 3.0).spot())]);
    assert_eq!(viewer.block_entities().count(), 1);
    assert_eq!(viewer.left_out(), (u32::MAX, 7));
}

/// At the edge of what a number holds, the area is cut and nothing overflows.
#[test]
fn a_bot_at_the_end_of_the_numbers_is_told() {
    let mut random = StdRng::seed_from_u64(5);
    for edge in [
        f64::MAX,
        f64::MIN,
        f64::from(i32::MAX),
        f64::from(i32::MIN),
        3e7,
    ] {
        let mut world = World::empty();
        world.walk_to(edge, edge, edge * random.random_range(0.5..1.0));
        world.entities.insert(5, cow(5, edge));
        let mut rig = Rig::new(world, Radius::Two);
        rig.encoder.mark_block(block(i32::MAX, i32::MAX, i32::MAX));
        rig.encoder.settle();
        rig.tell_all();
        assert_eq!(rig.viewer.standing(), Standing::Following);
        assert_eq!(rig.viewer.bot(), rig.world.bot);
    }
}
