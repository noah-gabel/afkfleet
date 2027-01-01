//! Only what a player standing where the bot is could see is told (ADR-0076, F10), rule by rule.
//! `any_rock` holds the same for any small world.

use std::collections::BTreeSet;

use rstest::rstest;

use super::super::caps::{
    HIDE_AFTER, MAX_ENTITIES, MOST_PARTS, WORK_A_LOOK, WORK_A_SECOND, WORK_AT_ONCE, WORK_IN_DEBT,
};
use super::super::*;
use super::world::{
    HIDDEN, NAMELESS, Place, ROCK, Rig, World, assert_true, block, chunk, kind, place, point, rock,
    sign, spot, state, state_name,
};
use crate::script::BlockPosition;

/// Every block from one corner to the other.
pub(super) fn cuboid(from: Place, to: Place) -> impl Iterator<Item = BlockPosition> + Clone {
    let (xs, zs) = (from.0..=to.0, from.2..=to.2);
    let layer = move |y| {
        let xs = xs.clone();
        let row = move |z| xs.clone().map(move |x| block(x, y, z));
        zs.clone().flat_map(row)
    };
    (from.1..=to.1).flat_map(layer)
}

/// What [`in_rock`]'s world has around the bot: 3 blocks each way, 2 high.
const ROOM: (Place, Place) = ((0, 16, 0), (2, 17, 2));
/// A block of the room's wall, and the hole that begins behind it.
pub(super) const DOOR: BlockPosition = BlockPosition { x: 3, y: 16, z: 1 };
pub(super) const HALL: (Place, Place) = ((4, 16, 1), (10, 17, 1));
/// In the middle of the hall's floor, and a block of its far wall.
pub(super) const INSIDE: BlockPosition = BlockPosition { x: 7, y: 16, z: 1 };
pub(super) const FAR: BlockPosition = BlockPosition { x: 11, y: 16, z: 1 };

/// 3×3 chunks of rock, two sections high, and a bot in a closed room in the middle.
pub(super) fn in_rock() -> World {
    let mut world = World::empty();
    world.dimension = Dimension::new(kind("test:rock"), 0, 2).unwrap();
    world.walk_to(1.5, 16.0, 1.5);
    for at in cuboid((-1, 0, -1), (1, 0, 1)) {
        world.load(chunk(at.x, at.z), rock(0));
    }
    dig(&mut world, ROOM, Block::Air);
    world
}

pub(super) fn dig(world: &mut World, (from, to): (Place, Place), into: Block) {
    for at in cuboid(from, to) {
        world.set(at, into);
    }
}

/// Every block a picture of [`in_rock`]'s world shows.
pub(super) fn all() -> impl Iterator<Item = BlockPosition> + Clone {
    cuboid((-16, 0, -16), (31, 31, 31))
}

/// The names a picture was told.
pub(super) fn names(told: &[Message]) -> Vec<&str> {
    let names = told.iter().flat_map(|message| match message {
        Message::Names(names) => names.as_slice(),
        _ => &[],
    });
    names.map(Name::as_str).collect()
}

/// How many blocks the messages tell, one by one or as whole sections.
pub(super) fn blocks_told(told: &[Message]) -> usize {
    let of = |message: &Message| match message {
        Message::Changes(changes) => changes
            .iter()
            .map(|change| match &change.now {
                Changed::Whole(_) => Cell::COUNT,
                Changed::Cells(cells) => cells.len(),
            })
            .sum(),
        Message::Chunk { sections, .. } => sections.len() * Cell::COUNT,
        _ => 0,
    };
    told.iter().map(of).sum()
}

pub(super) fn cow_at(id: i32, x: f64, y: f64) -> Entity {
    Entity::new(id, kind("cow"), [0.9, 1.4], spot(x, y, 1.5))
}

pub(super) fn ids(rig: &Rig) -> Vec<i32> {
    rig.viewer.entities().map(Entity::id).collect()
}

/// The goal in one world: an ore, a cave, a mob and a chest in the rock, and none of it is told:
/// no block, no name, no thing and no number.
#[test]
fn a_bot_in_a_closed_room_shows_its_room_and_the_ground_far_above() {
    let mut world = in_rock();
    dig(&mut world, HALL, Block::Air);
    world.set(FAR, rock(7));
    world.set(DOOR, rock(1));
    world.set(block(1, 19, 1), rock(8));
    for id in 0..i32::try_from(MAX_ENTITIES).unwrap() + 9 {
        world.entities.insert(id, {
            let at = spot(7.5, 16.0, 1.5);
            Entity::new(id, kind("warden"), [0.9, 2.9], at)
        });
    }
    world.block_entities.insert(
        place(INSIDE),
        BlockEntity {
            kind: kind("chest"),
            ..sign(INSIDE)
        },
    );
    let mut rig = Rig::new(world, Radius::One);

    let told = rig.tell_all();

    assert_true(&rig.viewer, &rig.world, all());
    let shown = all().filter(|at| at.y < 31 && rig.sees(*at) != HIDDEN);
    // Its 18 blocks of air, 9 above and below each, and 6 on every side.
    assert_eq!(shown.count(), 18 + 2 * 9 + 4 * 6);
    let mut ground = all().filter(|at| at.y == 31);
    assert!(ground.all(|at| rig.sees(at) == rock(0)));
    let walls = [
        "test:state[number=50000]",
        "test:state[number=50001]",
        "minecraft:warden",
    ];
    // The bot is one of them by its number, and always told.
    assert_eq!(ids(&rig), [1]);
    assert_eq!(BTreeSet::from_iter(names(&told)), BTreeSet::from(walls));
    assert_eq!(rig.viewer.left_out(), (0, 0));
    assert_eq!(rig.viewer.block_entities().count(), 0);
}

/// Where a server may write a fake hole, and nobody but it knows that it's none.
#[rstest]
#[case::right_behind_the_wall((3, 16, 0), (3, 17, 2), &[((4, 16, 0), (4, 17, 2))])]
#[case::many_that_touch((3, 16, 1), (3, 16, 1), &[HALL, ((7, 10, 1), (7, 30, 1)), ((7, 20, -9), (7, 20, 9))])]
#[case::at_the_pictures_edge((3, 16, 1), (3, 16, 1), &[((-16, 16, 1), (-10, 16, 1)), ((31, 0, 31), (31, 30, 31))])]
#[case::right_under_the_ground_and_at_the_worlds_end((3, 16, 1), (3, 16, 1), &[((8, 30, 8), (9, 30, 9)), ((8, 0, 8), (9, 0, 9))])]
#[case::beside_a_corner_of_the_room((3, 16, 3), (3, 17, 3), &[((3, 16, 3), (3, 17, 3))])]
fn a_closed_hole_is_as_hidden_as_the_rock_around_it(
    #[case] from: Place,
    #[case] to: Place,
    #[case] holes: &[(Place, Place)],
) {
    let mut world = in_rock();
    dig(&mut world, (from, to), rock(1));
    for hole in holes {
        dig(&mut world, *hole, Block::Air);
    }

    let rig = Rig::told(world, Radius::One);

    for (from, to) in holes {
        assert!(cuboid(*from, *to).all(|at| rig.sees(at) == HIDDEN));
    }
    assert_true(&rig.viewer, &rig.world, all());
}

/// A chunk that isn't there is closed, whatever may be on its far side, and so is its edge.
#[test]
fn a_hole_beside_a_chunk_that_isnt_there_is_hidden() {
    let mut world = in_rock();
    let hole = ((15, 16, 1), (15, 18, 1));
    dig(&mut world, hole, Block::Air);
    world.chunks.remove(&chunk(1, 0));
    let mut rig = Rig::told(world, Radius::One);
    assert!(cuboid(hole.0, hole.1).all(|at| rig.sees(at) == HIDDEN));

    // Also where the bot itself sees that chunk's edge: there's no way through it.
    for at in cuboid((3, 16, 1), (14, 16, 1)).filter(|at| at.x != 9) {
        rig.change(at, Block::Air);
    }
    rig.change(block(-1, 16, 1), Block::Air);
    rig.tell_all();
    assert_eq!(rig.sees(block(14, 16, 1)), HIDDEN);
    assert_true(
        &rig.viewer,
        &rig.world,
        all().filter(|at| at.x < 16 || at.z < 0),
    );
}

/// In a world higher than a picture, the way ends where the picture does.
#[test]
fn a_hole_where_the_shown_heights_end_is_hidden() {
    let mut world = World::empty();
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    world.walk_to(1.5, 500.0, 1.5);
    for at in cuboid((-1, 0, -1), (1, 0, 1)) {
        world.load(chunk(at.x, at.z), rock(0));
    }
    world.set(block(1, 500, 1), Block::Air);
    // Two shafts through all that's shown and beyond, no sky over either; the bot is in one.
    let shafts = [((9, 0, 9), (9, 1022, 9)), ((1, 0, 1), (1, 1022, 1))];
    dig(&mut world, shafts[0], Block::Air);
    dig(&mut world, shafts[1], Block::Air);

    let rig = Rig::told(world, Radius::One);

    let heights: Vec<_> = rig.viewer.area().unwrap().heights().collect();
    let (bottom, top) = (heights[0] * 16, heights[23] * 16 + 15);
    for y in [bottom, bottom + 1, 500, top] {
        assert_eq!(rig.sees(block(1, y, 1)), Block::Air, "{y}");
        assert_eq!(rig.sees(block(9, y, 9)), HIDDEN, "{y}");
    }
}

/// Over the world's highest block there's nothing but air, so that a way out there leads in again
/// elsewhere; and under its lowest it's the same.
#[rstest]
#[case::over((17, 31), 40.0, &[5])]
#[case::under((0, 16), -9.0, &[])]
fn a_way_leads_over_the_world_and_under_it(
    #[case] (from, to): (i32, i32),
    #[case] outside: f64,
    #[case] before: &[i32],
) {
    let mut world = in_rock();
    dig(&mut world, ((1, from, 1), (1, to, 1)), Block::Air);
    // Its branch is what no sky shows.
    let middle = from.midpoint(to);
    dig(&mut world, ((20, from, 20), (20, to, 20)), Block::Air);
    let other = ((22, middle, 20), (25, middle, 20));
    dig(&mut world, other, Block::Air);
    world.set(block(21, middle, 20), Block::Air);
    world.entities.insert(5, cow_at(5, 9.5, outside));
    world.set(block(1, 18, 1), rock(0));
    world.set(block(1, 15, 1), rock(0));
    let mut rig = Rig::told(world, Radius::One);
    assert!(cuboid(other.0, other.1).all(|at| rig.sees(at) == HIDDEN));
    assert_eq!(ids(&rig), before);

    for y in [18, 15] {
        rig.change(block(1, y, 1), Block::Air);
    }
    rig.tell_all();

    assert!(cuboid(other.0, other.1).all(|at| rig.sees(at) == Block::Air));
    assert_eq!(ids(&rig), [5]);
    assert_true(&rig.viewer, &rig.world, all());
}

/// The newly open blocks are told in the message that tells what was mined, and nothing else is.
#[test]
fn an_opening_is_told_with_the_change_that_made_it() {
    let mut world = in_rock();
    dig(&mut world, HALL, Block::Air);
    world.set(FAR, rock(7));
    world.entities.insert(5, cow_at(5, 7.5, 16.0));
    world.block_entities.insert(place(INSIDE), sign(INSIDE));
    let mut rig = Rig::told(world, Radius::One);
    let before: BTreeSet<_> = all()
        .filter(|at| rig.sees(*at) != HIDDEN)
        .map(place)
        .collect();

    rig.change(DOOR, Block::Air);
    let told = rig.tell();

    let changes = told.iter().filter(|one| matches!(one, Message::Changes(_)));
    assert_eq!(changes.count(), 1);
    assert_true(&rig.viewer, &rig.world, all());
    let after = all().filter(|at| rig.sees(*at) != HIDDEN && !before.contains(&place(*at)));
    assert_eq!(blocks_told(&told), after.count() + 1);
    assert_eq!(
        names(&told)
            .iter()
            .filter(|name| name.contains("50007"))
            .count(),
        1
    );
    assert_eq!(ids(&rig), [5]);
    assert_eq!(rig.viewer.block_entities().count(), 1);
}

/// A hall whose door is open, all of it told, with a cow and a chest in it.
fn with_open_hall() -> Rig {
    let mut world = in_rock();
    dig(&mut world, HALL, Block::Air);
    world.set(DOOR, Block::Air);
    world.entities.insert(5, cow_at(5, 7.5, 16.0));
    world.block_entities.insert(place(INSIDE), sign(INSIDE));
    let rig = Rig::told(world, Radius::One);
    assert_eq!(rig.sees(INSIDE), Block::Air);
    rig
}

/// From the moment the door is shut nothing that happens behind it is told. What the viewer had
/// of it stays as it was for a while, and is then hidden.
#[test]
fn what_lies_behind_a_closed_door_tells_nothing_more_and_is_hidden_later() {
    let mut rig = with_open_hall();

    rig.change(DOOR, rock(2));
    let shut = rig.now;
    rig.world.entities.insert(5, cow_at(5, 8.5, 16.0));
    rig.world.entities.insert(6, cow_at(6, 9.5, 16.0));
    rig.world.block_entities.clear();
    rig.change(INSIDE, rock(9));
    let mut told = rig.tell();
    assert_eq!(blocks_told(&told), 1);
    while rig.now + chrono::TimeDelta::milliseconds(50) < shut + HIDE_AFTER {
        rig.pass(50);
        rig.change(
            block(8, 16, 1),
            state(u16::try_from(told.len() % 3).unwrap()),
        );
        rig.world.entities.insert(6, cow_at(6, 4.5, 16.0));
        told.extend(rig.tell());
    }

    assert_eq!(blocks_told(&told), 1);
    assert_eq!(names(&told), ["test:state[number=50002]"]);
    assert_eq!([rig.sees(DOOR), rig.sees(INSIDE)], [rock(2), Block::Air]);
    let cow: Vec<_> = rig
        .viewer
        .entities()
        .map(|one| (one.id(), one.spot()))
        .collect();
    assert_eq!(cow, [(5, spot(7.5, 16.0, 1.5))]);
    assert_eq!(rig.viewer.block_entities().count(), 1);

    rig.pass(50);
    rig.tell();
    assert_eq!(ids(&rig), [0; 0]);
    rig.pass(1000);
    rig.tell();
    assert_true(&rig.viewer, &rig.world, all());
}

/// Opened again in time, only what changed meanwhile is told.
#[test]
fn a_door_that_opens_again_shows_what_changed_behind_it() {
    let mut rig = with_open_hall();
    rig.change(DOOR, rock(2));
    rig.tell();
    rig.change(INSIDE, rock(9));
    rig.change(block(8, 16, 1), rock(9));
    rig.change(block(8, 16, 1), Block::Air);
    rig.pass(4000);
    rig.tell();

    rig.pass(250);
    rig.change(DOOR, Block::Air);
    let told = rig.tell();

    // The door and the two blocks that were marked.
    assert_eq!(blocks_told(&told), 3);
    rig.pass(1000);
    rig.tell();
    assert_true(&rig.viewer, &rig.world, all());
}

/// A piston that opens and closes a hall all the time costs its own block each time, and never
/// the hall.
#[test]
fn a_door_that_never_rests_never_tells_its_hall_again() {
    let mut world = in_rock();
    dig(&mut world, ((4, 1, -15), (30, 30, 30)), Block::Air);
    world.set(DOOR, Block::Air);
    let mut rig = Rig::told(world, Radius::One);

    let mut told = Vec::new();
    for turn in 0..400 {
        let now = if turn % 2 == 0 { rock(2) } else { Block::Air };
        rig.change(DOOR, now);
        told.extend(rig.tell());
        rig.pass(50);
    }

    // 20 seconds, four messages of changes a second, a block each.
    assert!(
        (40..=80).contains(&blocks_told(&told)),
        "{}",
        blocks_told(&told)
    );
    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, all());
}

/// One more door, which stays closed: only what's behind that is hidden, however often the first
/// one moves.
#[test]
fn what_stays_closed_is_hidden_while_another_door_never_rests() {
    let mut world = in_rock();
    dig(&mut world, HALL, Block::Air);
    let other = ((1, 16, 4), (1, 17, 9));
    dig(&mut world, other, Block::Air);
    let other_door = block(1, 16, 3);
    world.set(DOOR, Block::Air);
    world.set(other_door, Block::Air);
    let mut rig = Rig::told(world, Radius::One);

    rig.change(other_door, rock(1));
    for turn in 0..130 {
        rig.change(DOOR, if turn % 2 == 0 { rock(2) } else { Block::Air });
        rig.tell();
        rig.pass(50);
    }

    assert!(cuboid(other.0, other.1).all(|at| rig.sees(at) == HIDDEN));
}

/// A block whose cube isn't full, like soul sand, is closed where a fake may be behind it. Who
/// stands on it has its feet in its cell, and sees from the one above.
#[test]
fn whoever_stands_in_a_closed_block_sees_from_the_one_above() {
    let mut world = in_rock();
    world.set(block(1, 16, 1), rock(3));
    world.walk_to(1.5, 16.875, 1.5);
    world.entities.insert(5, {
        let at = spot(0.5, 15.875, 0.5);
        Entity::new(5, kind("item"), [0.25, 0.25], at)
    });
    // As high, but not in the room.
    world.entities.insert(6, {
        let at = spot(9.5, 15.875, 0.5);
        Entity::new(6, kind("item"), [0.25, 0.25], at)
    });
    let rig = Rig::told(world, Radius::One);

    assert_true(&rig.viewer, &rig.world, all());
    assert_eq!(rig.sees(block(0, 17, 0)), Block::Air);
    assert_eq!(ids(&rig), [5]);
}

/// One that crawls has its eyes where its feet are.
#[test]
fn whoever_crawls_sees_from_its_feet() {
    let mut world = in_rock();
    dig(&mut world, ROOM, rock(0));
    dig(&mut world, HALL, Block::Air);
    world.set(block(4, 17, 1), rock(1));
    world.walk_to(4.5, 16.0, 1.5);

    let rig = Rig::told(world, Radius::One);

    assert_true(&rig.viewer, &rig.world, all());
    assert_eq!(rig.sees(INSIDE), Block::Air);
}

/// A server puts the bot elsewhere: it sees what's there, and after a while nothing of where it
/// was.
#[test]
fn a_bot_thats_put_into_another_room_sees_that_one() {
    let mut world = in_rock();
    dig(&mut world, HALL, Block::Air);
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(rig.sees(INSIDE), HIDDEN);

    rig.world.walk_to(7.5, 16.0, 1.5);
    rig.tell();
    assert_eq!(rig.sees(INSIDE), Block::Air);

    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, all());
}

/// Sand fell on it, or it sank into lava: it sees nothing, and the cave beside it isn't told.
/// The map keeps the ground, and the bot is told itself, with its own number.
#[test]
fn a_buried_bot_sees_nothing_but_itself() {
    let mut world = in_rock();
    dig(&mut world, ROOM, rock(3));
    world.set(block(1, 18, 1), Block::Air);
    world.entities.insert(1, cow_at(1, 1.5, 16.0));
    world.entities.insert(5, cow_at(5, 1.5, 18.0));

    let rig = Rig::told(world, Radius::One);

    assert!(all().all(|at| at.y == 31 || rig.sees(at) == HIDDEN));
    assert_eq!(ids(&rig), [1]);
}

/// In another world no way of the last one counts, though the bot stands at the same place in it
/// and nobody says that its chunks are others.
#[test]
fn another_world_has_ways_of_its_own() {
    let mut rig = with_open_hall();
    let mut world = in_rock();
    world.dimension = Dimension::new(kind("test:other"), 0, 2).unwrap();

    rig.encoder.enter(world.dimension.clone());
    rig.world = world;
    rig.encoder.settle();
    rig.tell_all();

    assert_true(&rig.viewer, &rig.world, all());
}

/// In doubt it's closed: a block the reader can't say, and one nobody can name, even where the
/// reader says that one sees through it.
#[rstest]
#[case::a_block_nobody_can_name(Block::State(NAMELESS))]
#[case::a_block_the_reader_cant_say(Block::Missing)]
fn what_nobody_knows_is_closed(#[case] unknown: Block) {
    let mut rig = with_open_hall();

    rig.change(DOOR, unknown);
    rig.pass(6000);
    rig.tell_all();

    assert_eq!(rig.sees(DOOR), Block::Missing);
    assert_eq!(rig.sees(INSIDE), HIDDEN);
    assert_eq!(ids(&rig), [0; 0]);
    assert_true(&rig.viewer, &rig.world, all());
}

/// Water, glass and a slab: one sees what's behind them, and they're told too.
#[test]
fn the_way_leads_through_what_one_can_see_through() {
    let mut world = in_rock();
    dig(&mut world, HALL, state(5));
    world.set(DOOR, state(4));
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(rig.sees(INSIDE), state(5));
    assert_true(&rig.viewer, &rig.world, all());

    // Whether one sees through a state never changes: it's asked once.
    rig.change(DOOR, rock(1));
    rig.change(block(0, 16, 0), state(4));
    rig.tell_all();
    let asked = rig.world.asked_open.borrow();
    let once: BTreeSet<_> = asked.iter().collect();
    assert_eq!(asked.len(), once.len());
}

/// A chunk that leaves closes the way through it, and one that comes opens it.
#[test]
fn a_way_through_a_chunk_goes_and_comes_with_it() {
    let mut world = in_rock();
    // Around through chunk 1, 0 into a room of chunk 0, 0 that has no other way.
    for tunnel in [
        ((3, 16, 1), (20, 16, 1)),
        ((20, 16, 1), (20, 16, 8)),
        ((9, 16, 8), (20, 16, 8)),
    ] {
        dig(&mut world, tunnel, Block::Air);
    }
    let there = block(9, 16, 8);
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(rig.sees(there), Block::Air);

    let gone = rig.world.chunks.remove(&chunk(1, 0)).unwrap();
    rig.tell_all();
    assert_eq!(rig.sees(there), HIDDEN);
    assert_true(&rig.viewer, &rig.world, [DOOR, there, block(20, 16, 1)]);

    rig.world.chunks.insert(chunk(1, 0), gone);
    rig.encoder.mark_chunk(chunk(1, 0));
    rig.encoder.settle();
    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, all());
}

/// What a reader may ask, so that it lists and counts only what's to be seen.
#[test]
fn a_reader_asks_what_is_in_the_open_space() {
    struct Asking(World, [(f64, f64, bool); 7], [(BlockPosition, bool); 4]);
    impl Scene for Asking {
        fn bot(&self) -> Option<Bot> {
            self.0.bot
        }
        fn has_chunk(&self, at: ChunkPos) -> bool {
            self.0.has_chunk(at)
        }
        fn section(&self, at: SectionPos, blocks: &mut Blocks) {
            self.0.section(at, blocks);
        }
        fn block(&self, at: BlockPosition) -> Block {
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
        fn entities(&self, space: &OpenSpace<'_>) -> Listed<Entity> {
            for (y, height, holds) in self.1 {
                let height = single(height);
                assert_eq!(
                    space.holds(point(1.5, y, 1.5), height),
                    holds,
                    "{y} {height}"
                );
            }
            assert!(!space.holds(point(3.0, 16.0, 1.5), 1.0));
            assert!(!space.holds(point(1e9, 16.0, -1e9), 1.0));
            Listed {
                list: Vec::new(),
                left_out: 3,
            }
        }
        fn block_entities(&self, space: &OpenSpace<'_>) -> Listed<BlockEntity> {
            for (at, shows) in self.2 {
                assert_eq!(space.shows(at), shows, "{at:?}");
            }
            assert_eq!(format!("{space:?}"), "OpenSpace { .. }");
            Listed {
                list: Vec::new(),
                left_out: 4,
            }
        }
    }
    // Its feet, its whole height, but no more than four blocks of it, and no height at all.
    let stands = [
        (16.0, 1.0, true),
        (17.99, 1.0, true),
        (18.0, 1.0, false),
        (15.5, 0.5, false),
        (15.5, 0.6, true),
        (16.5, 0.0, true),
        (11.0, 9.0, false),
    ];
    let blocks = [
        (block(1, 16, 1), true),
        (DOOR, true),
        (block(4, 16, 1), false),
        (block(3, 15, 1), false),
    ];
    let mut world = in_rock();
    world.set(block(1, 16, 1), state(2));
    let scene = Asking(world, stands, blocks);
    let mut rig = Rig::new(World::empty(), Radius::One);
    rig.encoder.enter(scene.0.dimension.clone());
    rig.encoder.settle();
    for _ in 0..20 {
        rig.pass(300);
        while let Some(draft) = rig.encoder.next(rig.now, &scene) {
            rig.encoder.sent(draft.ticket());
            rig.viewer.take(draft.bytes()).unwrap();
        }
    }
    assert_eq!(rig.viewer.left_out(), (3, 4));
    assert!(rig.viewer.is_whole());
}

/// A decimal of a test as the number Minecraft has for a height.
fn single(value: f64) -> f32 {
    value.to_string().parse().unwrap()
}

/// The 25 chunks of a picture, all of them there.
fn every_chunk() -> impl Iterator<Item = ChunkPos> {
    cuboid((-2, 0, -2), (2, 0, 2)).map(|at| chunk(at.x, at.z))
}

/// Looking at a world takes some ticks. Until then the picture isn't whole and no chunk is told,
/// so that each is told once and right.
#[test]
fn the_first_chunk_waits_until_all_that_is_open_is_found() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);

    let first = rig.tell();
    assert!(matches!(
        first[..],
        [Message::Begin { .. }, Message::Moves(_)]
    ));
    assert!(!rig.viewer.is_whole());
    let mut told = Vec::new();
    for _ in 0..20 {
        rig.pass(50);
        told.extend(rig.tell());
    }

    let chunks = told
        .iter()
        .filter(|one| matches!(one, Message::Chunk { .. }));
    assert_eq!(chunks.count(), 25);
    assert!(!told.iter().any(|one| matches!(one, Message::Changes(_))));
    assert!(rig.viewer.is_whole());
    assert_true(
        &rig.viewer,
        &rig.world,
        [block(0, -64, 0), block(-32, 319, 47)],
    );

    // A chunk further, only what came into the picture is looked at.
    rig.world.load(chunk(3, 0), Block::Air);
    rig.world.read.borrow_mut().clear();
    rig.world.walk_to(20.5, 64.0, 0.5);
    rig.tell_all();
    let read: BTreeSet<_> = rig.world.read.borrow().iter().map(|at| at.chunk).collect();
    assert_eq!(read, BTreeSet::from([chunk(3, 0)]));
}

/// A server that sends every chunk again at every tick: there's never time to look at all of
/// them. The bot's surroundings are told all the same after a second, the rest stays hidden and
/// the picture never says that it's whole. And it costs no more than it may.
#[test]
fn a_space_that_is_never_found_is_told_as_far_as_it_was() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);
    let here = block(3, 64, 3);
    let mut told_after = None;
    for tick in 0..400_u16 {
        every_chunk().for_each(|at| rig.encoder.mark_chunk(at));
        rig.world.walk_to(f64::from(tick) / 1000.0, 64.0, 0.5);
        rig.encoder.settle();
        let before = rig.world.read.borrow().len();
        let made = rig.make().is_some();
        // For one message a look at some sections, and a chunk.
        assert!(rig.world.read.borrow().len() - before <= 200);
        if made {
            rig.send();
            rig.tell();
        }
        assert!(!rig.viewer.is_whole());
        if rig.sees(here) == Block::Air {
            told_after.get_or_insert(tick);
        }
        rig.pass(50);
    }

    let told_after = told_after.unwrap();
    assert!((20..100).contains(&told_after), "{told_after} ticks");
    // The bot itself is told all the time.
    let bot = rig.viewer.bot().unwrap().position();
    assert!(bot.x() > 0.38, "{}", bot.x());
    // 600 sections a tick would be 240,000. The cheapest costs 8 units.
    let may = (WORK_AT_ONCE + 20 * WORK_A_SECOND + WORK_IN_DEBT + 2 * WORK_A_LOOK) / 8;
    let read = rig.world.read.borrow().len();
    assert!(read <= usize::try_from(may).unwrap(), "{read} of {may}");
}

/// While there's no time to look, nobody knows what a change closed: nothing is told. Here a
/// server takes all the time there is, and then shuts a door.
#[test]
fn nothing_is_told_while_nobody_has_looked_what_closed() {
    let feet = [block(1, 64, 1), block(1, 65, 1)];
    let (door, behind) = (block(2, 64, 1), block(4, 64, 1));
    // The bot's place and a hall, in the middle of much that has to be looked at.
    let mut world = World::of_air(2);
    dig(&mut world, ((0, 63, 0), (7, 67, 3)), rock(0));
    dig(&mut world, ((3, 64, 1), (6, 66, 2)), Block::Air);
    for at in feet.into_iter().chain([door]) {
        world.set(at, Block::Air);
    }
    world.walk_to(1.5, 64.0, 1.5);

    let mut waited = 0;
    for ticks in 40..52 {
        let mut rig = Rig::told(world.clone(), Radius::Two);
        for _ in 0..ticks {
            every_chunk().for_each(|at| rig.encoder.mark_chunk(at));
            rig.encoder.settle();
            rig.tell();
            rig.pass(50);
        }

        rig.change(door, rock(1));
        rig.change(behind, rock(2));
        let warden = Entity::new(5, kind("warden"), [1.0; 2], spot(4.5, 65.0, 1.5));
        rig.world.entities.insert(5, warden);
        rig.world.block_entities.insert(place(behind), sign(behind));
        let mut told = Vec::new();
        for _ in 0..60 {
            let now = rig.tell();
            waited += usize::from(now.is_empty() && told.is_empty());
            told.extend(now);
            rig.pass(50);
        }

        let names = names(&told);
        let hidden = [&state_name(ROCK + 2), "minecraft:warden", "minecraft:sign"];
        assert!(!hidden.iter().any(|name| names.contains(name)), "{names:?}");
        assert!(names.contains(&state_name(ROCK + 1).as_str()));
        assert_eq!(rig.viewer.entities().count(), 0);
    }
    assert!(waited > 12, "there was always time");
}

/// A world of 76,800 ways side by side: the search comes to the nearest and then ends, and the
/// others are as good as closed.
#[test]
fn a_world_of_countless_ways_is_shown_as_far_as_the_bound_goes() {
    struct Tubes(World);
    impl Tubes {
        fn at(at: BlockPosition) -> Block {
            if at.x == -32 || (at.y + at.z) % 2 == 0 {
                Block::Air
            } else {
                rock(0)
            }
        }
    }
    impl Scene for Tubes {
        fn bot(&self) -> Option<Bot> {
            self.0.bot
        }
        fn has_chunk(&self, _: ChunkPos) -> bool {
            true
        }
        fn section(&self, at: SectionPos, blocks: &mut Blocks) {
            for cell in Cell::all() {
                blocks.set(cell, Self::at(at.block(cell)));
            }
        }
        fn block(&self, at: BlockPosition) -> Block {
            Self::at(at)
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
            Listed {
                list: Vec::new(),
                left_out: 0,
            }
        }
        fn block_entities(&self, _: &OpenSpace<'_>) -> Listed<BlockEntity> {
            Listed {
                list: Vec::new(),
                left_out: 0,
            }
        }
    }
    let mut world = World::empty();
    world.walk_to(7.5, 64.0, 8.5);
    let mut rig = Rig::new(world.clone(), Radius::Two);
    for _ in 0..100 {
        rig.pass(50);
        while let Some(draft) = rig.encoder.next(rig.now, &Tubes(world.clone())) {
            rig.encoder.sent(draft.ticket());
            rig.viewer.take(draft.bytes()).unwrap();
        }
    }

    assert!(rig.viewer.is_whole());
    // One's own, and the plane that joins them all.
    for at in [
        block(47, 64, 8),
        block(-32, 64, 8),
        block(-32, 70, 20),
        block(-17, 66, 8),
    ] {
        assert_eq!(rig.sees(at), Block::Air, "{at:?}");
    }
    assert_eq!(rig.sees(block(7, 65, 8)), rock(0));
    let open = cuboid((47, -64, -32), (47, 319, 47)).filter(|at| rig.sees(*at) == Block::Air);
    let most = MOST_PARTS / 5;
    assert!((500..=most).contains(&open.count()));
}
