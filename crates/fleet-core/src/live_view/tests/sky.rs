//! What has open sky straight above it is told wherever the bot is, for the app's map; and what
//! lies under it isn't (ADR-0076, F10).

use std::collections::BTreeSet;

use super::super::*;
use super::hidden::{HALL, all, blocks_told, cow_at, cuboid, dig, ids, in_rock, names};
use super::world::{
    HIDDEN, ROCK, Rig, SLAB, World, around, assert_true, block, chunk, kind, place, rock, sign,
    spot, state, state_name,
};
use crate::script::BlockPosition;

/// A field, a bot in a closed room under it, a cave of ores, and a cave with its mouth in the
/// field.
fn field() -> World {
    let mut world = in_rock();
    // Ground at 24, a hill, and a tree: a trunk, and leaves that one sees through.
    dig(&mut world, ((-16, 24, -16), (31, 31, 31)), Block::Air);
    dig(&mut world, ((-16, 23, -16), (31, 23, 31)), rock(1));
    dig(&mut world, ((-16, 24, -16), (-9, 28, 31)), rock(2));
    dig(&mut world, ((10, 24, 10), (10, 27, 10)), rock(3));
    dig(&mut world, ((9, 27, 9), (11, 28, 11)), state(4));
    world.set(block(10, 27, 10), rock(3));
    // No way leads to this one.
    dig(&mut world, HALL, Block::Air);
    world.set(block(7, 15, 1), rock(7));
    // And to this one leads a shaft, which opens into a hall at its side.
    dig(&mut world, ((20, 18, 20), (20, 23, 20)), Block::Air);
    dig(&mut world, ((21, 18, 20), (27, 20, 20)), Block::Air);
    world.set(block(24, 17, 20), rock(8));
    world
}

/// The user's own measure of the map: it shows the field and nothing of the cave.
#[test]
fn the_field_is_told_and_nothing_of_the_caves_under_it() {
    let mut world = field();
    let in_cave = block(24, 18, 20);
    world.entities.insert(5, cow_at(5, 7.5, 24.0));
    let warden = Entity::new(6, kind("warden"), [0.9, 2.9], spot(24.5, 18.0, 20.5));
    world.entities.insert(6, warden);
    world.block_entities.insert(place(in_cave), sign(in_cave));
    let on_field = block(6, 24, 6);
    world.block_entities.insert(place(on_field), sign(on_field));
    let mut rig = Rig::new(world, Radius::One);

    let told = rig.tell_all();

    assert_true(&rig.viewer, &rig.world, all());
    // The ground, a hill's side, the tree with what's under its leaves, and the shaft's wall.
    for (at, is) in [
        (block(7, 23, 1), rock(1)),
        (block(-9, 25, 5), rock(2)),
        (block(9, 27, 9), state(4)),
        (block(9, 23, 9), rock(1)),
        (block(10, 24, 10), rock(3)),
        (block(20, 18, 20), Block::Air),
        (block(21, 18, 20), Block::Air),
        (block(19, 19, 20), rock(0)),
    ] {
        assert_eq!(rig.sees(at), is, "{at:?}");
    }
    // One step to the side of the shaft's light is a cave, as is all below the ground.
    assert!(cuboid((22, 18, 20), (27, 20, 20)).all(|at| rig.sees(at) == HIDDEN));
    assert!(cuboid(HALL.0, HALL.1).all(|at| rig.sees(at) == HIDDEN));
    let names = names(&told);
    for hidden in [
        &state_name(ROCK + 7),
        &state_name(ROCK + 8),
        "minecraft:warden",
    ] {
        assert!(!names.contains(&hidden), "{hidden}");
    }
    assert_eq!(ids(&rig), [5]);
    let signs: Vec<_> = rig.viewer.block_entities().map(|one| one.at).collect();
    assert_eq!(signs, [on_field]);
    assert_eq!(rig.viewer.left_out(), (0, 0));
}

/// Digging down from the field, each block under it comes to light with the one before.
#[test]
fn what_is_dug_from_above_is_told_with_the_change() {
    let mut rig = Rig::told(field(), Radius::One);
    let shaft = |y| block(7, y, 1);

    for y in (18..=23).rev() {
        assert_eq!(rig.sees(shaft(y - 1)), HIDDEN, "{y}");
        rig.change(shaft(y), Block::Air);
        rig.tell();
        let next = if y == 18 { Block::Air } else { rock(0) };
        assert_eq!(rig.sees(shaft(y - 1)), next, "{y}");
        assert_true(&rig.viewer, &rig.world, all());
        rig.pass(250);
    }
    // Down in the cave it's only the light's own column and what stands beside it.
    assert_eq!(rig.sees(block(7, 15, 1)), rock(7));
    assert_eq!(rig.sees(block(6, 16, 1)), Block::Air);
    assert_eq!(rig.sees(block(5, 16, 1)), HIDDEN);
}

/// A slab is open to its sides and no window in a roof: what's in a house under slabs is the
/// house's, near the ground or far above the picture.
#[test]
fn a_roof_of_slabs_is_a_roof() {
    let mut world = field();
    dig(&mut world, ((2, 24, 2), (7, 27, 7)), rock(6));
    dig(&mut world, ((3, 24, 3), (6, 27, 6)), Block::Air);
    dig(&mut world, ((2, 28, 2), (7, 28, 7)), state(SLAB));
    let (slab, inside) = (block(4, 28, 4), block(4, 24, 4));
    world.set(inside, state(9));
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(rig.sees(slab), state(SLAB));
    assert!(cuboid((3, 24, 3), (6, 26, 6)).all(|at| rig.sees(at) == HIDDEN));

    // Each in its turn lets the light in, and ends it again.
    rig.change(slab, state(3));
    rig.tell();
    assert_eq!(rig.sees(inside), state(9));
    rig.change(slab, state(SLAB + 1));
    rig.change(inside, state(8));
    rig.tell();
    assert_eq!(rig.sees(inside), state(9), "nothing more is told of it");
    rig.tell_all();
    assert_eq!(rig.sees(inside), HIDDEN);
    assert_true(&rig.viewer, &rig.world, all());

    let mut world = high_world();
    world.set(block(5, 900, 5), state(SLAB));
    dig(&mut world, ((4, 700, 4), (6, 700, 6)), state(SLAB));
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(lit(&rig, 5, 5), [HIDDEN; 3]);
    rig.change(block(5, 700, 5), state(3));
    rig.tell_all();
    assert_eq!(lit(&rig, 5, 5), [HIDDEN; 3]);
    rig.change(block(5, 900, 5), Block::Air);
    rig.tell();
    assert_eq!(lit(&rig, 5, 5), [HIDDEN, Block::Air, Block::Air]);
    rig.change(block(5, 800, 5), state(SLAB));
    rig.tell_all();
    assert_eq!(lit(&rig, 5, 5), [HIDDEN; 3]);
}

/// A roof over everything that opens and closes all the time costs its own blocks alone, and
/// what goes on beside it is told as ever. Once it stays closed, all that's under it is hidden.
#[test]
fn a_roof_that_never_rests_never_tells_what_is_under_it_again() {
    // One row fewer than a layer, which would be told as a whole section.
    let roof = || cuboid((0, 30, 0), (15, 30, 14));
    let mut rig = Rig::told(field(), Radius::One);
    let under = block(7, 23, 7);
    let mut told = Vec::new();

    for turn in 0..120 {
        let now = if turn % 2 == 0 { rock(5) } else { Block::Air };
        roof().for_each(|at| rig.change(at, now));
        rig.world.set(block(5, 23, 5), rock(10 + turn % 2));
        let walks = cow_at(5, 20.0 + f64::from(turn) / 20.0, 24.0);
        rig.world.entities.insert(5, walks);
        told.extend(rig.tell());
        rig.pass(50);
    }
    // The cow beside the roof, as it was a moment ago.
    let cow = rig.viewer.entities().next().unwrap().spot().at[0];
    assert!((1664 - 20..=1664).contains(&cow), "{cow}");
    // 6 seconds, four messages a second, 240 blocks each.
    assert!(blocks_told(&told) <= 25 * 240, "{}", blocks_told(&told));
    assert_eq!(rig.sees(under), rock(1));

    roof().for_each(|at| rig.change(at, rock(5)));
    rig.tell_all();
    assert_eq!(rig.sees(under), HIDDEN);
    assert_true(&rig.viewer, &rig.world, all());
}

/// A world of 64 sections, of which a picture shows 24 around the bot in its closed room.
fn high_world() -> World {
    let mut world = World::empty();
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    for at in cuboid((-1, 0, -1), (1, 0, 1)) {
        world.load(chunk(at.x, at.z), Block::Air);
    }
    dig(&mut world, ((-16, 400, -16), (31, 400, 31)), rock(0));
    for at in around(block(1, 300, 1)).chain(around(block(1, 301, 1))) {
        world.set(at, rock(1));
    }
    dig(&mut world, ((1, 300, 1), (1, 301, 1)), Block::Air);
    world.walk_to(1.5, 300.0, 1.5);
    world
}

/// The blocks beside the middle column at a few heights of the picture.
fn lit(rig: &Rig, x: i32, z: i32) -> Vec<Block> {
    let at = |y| rig.sees(block(x, y, z));
    [399, 401, 450].into_iter().map(at).collect()
}

/// Where a picture ends below the world's top, its upper edge is no sky: that begins at the
/// world's own, and what closes a column may be far above all that's shown.
#[test]
fn the_sky_begins_at_the_worlds_own_top() {
    let mut world = high_world();
    // A roof over a part of it, higher than the picture, and a block the reader can't say.
    let roof = || cuboid((-16, 900, -16), (10, 900, 31));
    roof().for_each(|at| world.set(at, rock(4)));
    world.set(block(25, 700, 25), Block::Missing);
    let mut rig = Rig::told(world, Radius::One);
    let top = rig.viewer.area().unwrap().heights().max().unwrap();
    assert!((450..700).contains(&(top * 16 + 15)));
    let some = || cuboid((-16, 390, -16), (31, 410, 31)).step_by(3);
    assert_true(&rig.viewer, &rig.world, some());

    let (dark, open) = (vec![HIDDEN; 3], vec![HIDDEN, Block::Air, Block::Air]);
    assert_eq!(lit(&rig, 5, 5), dark);
    assert_eq!(lit(&rig, 20, 20), open);
    // One column alone: from beside it one still sees in.
    assert_eq!(lit(&rig, 25, 25), open);
    assert_eq!(rig.sees(block(5, 400, 5)), HIDDEN);

    // A hole in the roof opens its column, down to the next block that closes it.
    let hole = block(5, 900, 5);
    rig.change(block(5, 800, 5), rock(4));
    rig.change(hole, Block::Air);
    rig.tell_all();
    assert_eq!(lit(&rig, 5, 5), dark);
    rig.change(block(5, 800, 5), Block::Air);
    rig.tell();
    assert_eq!(lit(&rig, 5, 5), open);
    assert_eq!(rig.sees(block(5, 400, 5)), rock(0));
    assert_eq!(rig.sees(block(5, 399, 5)), HIDDEN);

    rig.change(block(5, 1023, 5), rock(4));
    rig.tell_all();
    assert_eq!(lit(&rig, 5, 5), dark);

    // So many changes at once that they aren't kept one by one.
    cuboid((16, 901, 16), (31, 905, 31)).for_each(|at| rig.change(at, rock(4)));
    rig.tell_all();
    assert_eq!(lit(&rig, 22, 22), dark);
    cuboid((16, 901, 16), (31, 905, 31)).for_each(|at| rig.change(at, Block::Air));
    rig.tell_all();
    assert_eq!(lit(&rig, 22, 22), open);

    roof().for_each(|at| rig.change(at, Block::Air));
    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, some());
    assert_eq!(lit(&rig, 6, 6), open);
    assert_eq!(lit(&rig, 5, 5), open, "one sees in from beside it");
}

/// A world so high that it takes seconds to know what closes its columns: until then they're dark,
/// and the picture isn't whole.
#[test]
fn a_sky_that_isnt_looked_at_to_its_end_is_closed() {
    let mut world = World::of_air(2);
    world.dimension = Dimension::new(kind("test:highest"), 0, 126).unwrap();
    dig(&mut world, ((0, 299, 0), (2, 302, 2)), rock(1));
    dig(&mut world, ((1, 300, 1), (1, 301, 1)), Block::Air);
    world.walk_to(1.5, 300.0, 1.5);
    // Right above the picture, where it's looked at last.
    dig(&mut world, ((-32, 481, -32), (47, 481, 47)), rock(4));
    let mut rig = Rig::new(world, Radius::Two);
    let mut ticks = 0;
    while !rig.viewer.is_whole() {
        rig.tell();
        assert_eq!(rig.viewer.area().map(|area| area.top()), Some(30));
        assert!(!lit(&rig, 5, 5).contains(&Block::Air), "{ticks} ticks");
        rig.pass(50);
        ticks += 1;
    }
    // 25 chunks with 96 sections above each, at 10 units: more than a second of them.
    assert!((20..100).contains(&ticks), "{ticks}");

    rig.change(block(5, 481, 5), Block::Air);
    rig.tell();
    assert_eq!(rig.sees(block(5, 450, 5)), Block::Air);
    assert_eq!(rig.sees(block(9, 450, 9)), HIDDEN);
}

/// A roof closes far above a picture that's known, and with it so much changes there that all of
/// it has to be looked at anew. Until that's done nothing is told of what may be under the roof.
#[test]
fn a_sky_thats_looked_at_anew_shows_nothing_until_it_is_known() {
    let mut world = World::of_air(2);
    world.dimension = Dimension::new(kind("test:highest"), 0, 126).unwrap();
    dig(&mut world, ((0, 299, 0), (2, 302, 2)), rock(1));
    dig(&mut world, ((1, 300, 1), (1, 301, 1)), Block::Air);
    world.walk_to(1.5, 300.0, 1.5);
    let chunks = || cuboid((-2, 0, -2), (2, 0, 2)).map(|at| (at.x * 16, at.z * 16));
    let cow_in = |(x, z): (i32, i32), y| {
        let spot = spot(f64::from(x) + 8.5, y, f64::from(z) + 8.5);
        let id = x / 16 * 10 + z / 16 + 100;
        (id, Entity::new(id, kind("cow"), [0.9, 1.4], spot))
    };
    world.entities.extend(chunks().map(|at| cow_in(at, 400.0)));
    let mut rig = Rig::told(world, Radius::Two);
    rig.pass(10_000);
    assert_eq!(ids(&rig).len(), 25);

    // The roof is the first thing that changes, and not among what was marked last.
    cuboid((-32, 481, -32), (47, 481, 47)).for_each(|at| rig.change(at, rock(4)));
    for at in cuboid((-32, 482, -32), (47, 486, 47)) {
        rig.encoder.mark_block(at);
    }
    rig.encoder.settle();
    rig.world
        .entities
        .extend(chunks().map(|at| cow_in(at, 420.0)));
    for tick in 0..60 {
        rig.tell();
        let heights: BTreeSet<_> = rig.viewer.entities().map(|cow| cow.spot().at[1]).collect();
        assert_eq!(heights, BTreeSet::from([400 * 64]), "{tick}");
        rig.pass(50);
    }

    rig.tell_all();
    assert_eq!(ids(&rig), [0; 0]);
    assert_eq!(rig.sees(block(8, 420, 8)), HIDDEN);
}

/// So much changes at once that there's no time to look at all of it: light ends at the first
/// section nobody looked at, or what a new roof hides would go on being told.
#[test]
fn light_ends_where_nobody_had_time_to_look() {
    let mut world = World::of_air(2);
    dig(&mut world, ((0, 63, 0), (2, 66, 2)), rock(0));
    dig(&mut world, ((1, 64, 1), (1, 65, 1)), Block::Air);
    world.walk_to(1.5, 64.0, 1.5);
    let mut rig = Rig::told(world, Radius::Two);
    let (corner, under) = (chunk(-2, -2), block(-25, 100, -25));
    let others = || {
        let all = cuboid((-2, 0, -2), (2, 0, 2)).map(|at| chunk(at.x, at.z));
        all.filter(|at| *at != corner)
    };
    // From now on the corner waits longest of all.
    for at in others() {
        rig.change(block(at.x() * 16, 200, at.z() * 16), state(1));
        rig.tell();
        rig.pass(1000);
    }
    rig.pass(10_000);

    cuboid((-32, 300, -32), (-17, 300, -17)).for_each(|at| rig.change(at, rock(4)));
    rig.change(under, rock(7));
    for (chunk, y) in others().flat_map(|at| (0..20).map(move |y| (at, y))) {
        let section = SectionPos { chunk, y };
        let cells = Cell::all().take(300);
        cells.for_each(|cell| rig.encoder.mark_block(section.block(cell)));
    }
    rig.encoder.settle();
    for _ in 0..40 {
        rig.tell();
        assert_eq!(rig.sees(under), Block::Air);
        rig.pass(50);
    }

    rig.tell_all();
    assert_eq!(rig.sees(under), HIDDEN);
}

/// A cell in the light is open, but no way goes on from it until the bot stands in it.
#[test]
fn a_bot_thats_put_into_the_light_sees_what_is_beside_it() {
    let mut world = field();
    dig(&mut world, ((4, 19, 10), (4, 23, 10)), Block::Air);
    dig(&mut world, ((5, 19, 10), (12, 19, 10)), Block::Air);
    let mut rig = Rig::told(world, Radius::One);
    let (cave, light) = (block(9, 19, 10), block(4, 19, 10));
    assert_eq!([cave, light].map(|at| rig.sees(at)), [HIDDEN, Block::Air]);

    rig.world.walk_to(4.5, 19.0, 10.5);
    rig.tell_all();

    assert_eq!(rig.sees(cave), Block::Air);
    assert_true(&rig.viewer, &rig.world, all());
}

/// The bot climbs: the picture shows other heights, and what was known of the sky above the old
/// ones isn't taken for the new ones'.
#[test]
fn a_picture_of_other_heights_looks_at_its_sky_anew() {
    let mut world = high_world();
    dig(&mut world, ((-16, 600, -16), (31, 600, 31)), rock(4));
    let mut rig = Rig::told(world, Radius::One);
    assert_eq!(lit(&rig, 5, 5), [HIDDEN; 3]);

    // Above the roof, in the open, and the roof's own changes are in the picture now.
    rig.world.walk_to(1.5, 700.0, 1.5);
    rig.tell_all();
    rig.change(block(5, 600, 5), Block::Air);
    rig.tell_all();
    rig.world.walk_to(1.5, 300.0, 1.5);
    rig.tell_all();

    assert_eq!(lit(&rig, 5, 5), [HIDDEN, Block::Air, Block::Air]);
    assert_eq!(lit(&rig, 9, 9), [HIDDEN; 3]);
    let some = cuboid((-16, 395, -16), (31, 405, 31)).step_by(3);
    assert_true(&rig.viewer, &rig.world, some);
}

/// It climbs step by step: the heights that come into the picture are looked at, though the bot
/// never left what it saw before.
#[test]
fn a_bot_that_climbs_step_by_step_sees_the_heights_that_come() {
    let mut world = World::of_air(1);
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    world.walk_to(0.5, 300.0, 0.5);
    let mut rig = Rig::told(world, Radius::One);
    let first = rig.viewer.area().unwrap().top();

    let mut y = 300.0;
    while rig.viewer.area().unwrap().top() == first {
        y += 8.0;
        rig.world.walk_to(0.5, y, 0.5);
        rig.tell_all();
    }

    let area = rig.viewer.area().unwrap();
    for y in area.heights().map(|section| section * 16 + 9) {
        assert_eq!(rig.sees(block(9, y, 9)), Block::Air, "{y}");
    }
}

/// A chunk that isn't there has no sky, and one that comes has its own.
#[test]
fn a_chunk_that_comes_is_lit_from_its_own_top() {
    let mut world = high_world();
    let gone = world.chunks.remove(&chunk(1, 1)).unwrap();
    let mut rig = Rig::told(world, Radius::One);
    let edge = |x: i32| -> BlockPosition { block(x, 405, 20) };
    assert_eq!(rig.sees(edge(20)), Block::Missing);

    rig.world.chunks.insert(chunk(1, 1), gone);
    rig.encoder.mark_chunk(chunk(1, 1));
    rig.encoder.settle();
    rig.tell_all();
    assert_eq!(rig.sees(edge(20)), Block::Air);

    // It comes anew, with a roof.
    dig(&mut rig.world, ((16, 950, 16), (31, 950, 31)), rock(2));
    rig.encoder.mark_chunk(chunk(1, 1));
    rig.encoder.settle();
    rig.tell_all();
    assert_eq!(rig.sees(edge(20)), HIDDEN);
    assert_eq!(rig.sees(edge(16)), Block::Air, "seen from the next chunk");
}
