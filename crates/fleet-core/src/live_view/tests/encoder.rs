//! The encoder's rules one by one. The first six are S3's list of what the spike's form lacked.

use rand::SeedableRng;
use rand::rngs::StdRng;
use rstest::rstest;

use super::super::caps::{MAX_IN_FLIGHT, WHOLE_SECTION};
use super::super::*;
use super::world::{
    NAMELESS, Rig, World, assert_true, block, chunk, cow, kind, point, seen, sign, spot, start,
    state,
};
use crate::script::BlockPosition;

const HERE: BlockPosition = BlockPosition { x: 1, y: 64, z: 1 };

fn begins(message: &Message) -> bool {
    matches!(message, Message::Begin { .. })
}

/// The messages of positions among `told`.
fn moves(told: &[Message]) -> Vec<&Moves> {
    fn one(message: &Message) -> Option<&Moves> {
        match message {
            Message::Moves(moves) => Some(moves),
            _ => None,
        }
    }
    told.iter().filter_map(one).collect()
}

fn chunks(told: &[Message]) -> Vec<ChunkPos> {
    let one = |message: &Message| match message {
        Message::Chunk { at, .. } => Some(*at),
        _ => None,
    };
    told.iter().filter_map(one).collect()
}

impl Rig {
    /// Makes messages until one is of the kind that's looked for.
    fn make_until(&mut self, wanted: impl Fn(&Message) -> bool) {
        while !wanted(&self.make().unwrap().message) {}
    }
}

// S3, point 1.
#[test]
fn a_name_counts_only_once_its_message_went_out() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    let packet = rig.make().unwrap();
    assert!(matches!(packet.message, Message::Names(_)));

    rig.lose();
    rig.tell_all();

    assert_eq!(rig.sees(HERE), state(7));
    // Once to know that it has one, when its cell was looked at, and for each message.
    assert_eq!(*rig.world.asked.borrow(), [StateId(7); 3]);
}

/// Everything behind a lost message is void with it: the blocks of a lost name too.
#[test]
fn what_was_made_behind_a_lost_message_is_told_again() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.make_until(|message| matches!(message, Message::Changes(_)));
    assert_eq!(rig.made.len(), 2);

    rig.lose();
    assert!(rig.made.is_empty());
    assert_eq!(rig.encoder.in_flight(), 0);
    rig.tell_all();

    assert_eq!(rig.sees(HERE), state(7));
    assert_eq!(rig.viewer.standing(), Standing::Following);
}

/// The later messages may fail first, one by one.
#[test]
fn messages_are_told_again_in_whatever_order_their_loss_is_heard() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.make_until(|message| matches!(message, Message::Changes(_)));
    let [names, changes] = [0, 1].map(|index| rig.made[index].ticket());
    rig.made.clear();

    rig.encoder.lost(changes);
    rig.encoder.lost(names);
    rig.encoder.lost(changes);
    rig.encoder.sent(names);
    rig.tell_all();

    assert_eq!(rig.sees(HERE), state(7));
}

/// A place in the picture is used again behind a loss. What's said late about a message that is
/// void isn't said about the one that took its place.
#[rstest]
#[case::that_it_was_lost(false)]
#[case::that_it_went_out(true)]
fn a_late_word_about_a_void_message_changes_nothing(#[case] went_out: bool) {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.make_until(|message| matches!(message, Message::Changes(_)));
    let (names, changes) = (rig.made[0].ticket(), rig.made[1].ticket());
    rig.made.clear();
    rig.encoder.lost(names);
    rig.pass(250);
    rig.make_until(|message| matches!(message, Message::Changes(_)));

    if went_out {
        rig.encoder.sent(changes);
        // The new one is lost: if it counted as gone out, its block would never be told.
        while rig.made.len() > 1 {
            rig.send();
        }
        rig.lose();
    } else {
        rig.encoder.lost(changes);
        // The new one goes out: if it counted as lost, its place would be used twice.
        while !rig.made.is_empty() {
            rig.send();
        }
        rig.change(HERE, state(8));
        rig.world.set(HERE, state(7));
    }
    rig.tell_all();

    assert_eq!(rig.viewer.standing(), Standing::Following);
    assert_eq!(rig.sees(HERE), state(7));
}

/// An encoder is made anew when somebody watches again. A word about the last one's messages may
/// still come.
#[test]
fn a_word_about_another_encoders_message_changes_nothing() {
    let mut old = Rig::new(World::of_air(1), Radius::One);
    old.make().unwrap();
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    rig.encoder = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(8));
    rig.encoder.enter(rig.world.dimension.clone());
    rig.encoder.settle();
    rig.make().unwrap();

    rig.encoder.sent(old.made[0].ticket());
    rig.encoder.lost(old.made[0].ticket());

    assert_eq!(rig.encoder.in_flight(), 1);
}

// S3, point 2.
#[test]
fn a_chunk_that_isnt_there_and_a_block_nobody_can_name_are_missing_and_not_air() {
    let mut world = World::empty();
    world.load(chunk(0, 0), Block::Air);
    world.set(HERE, state(NAMELESS.0));
    world.set(block(2, 64, 1), Block::Missing);
    let rig = Rig::told(world, Radius::One);

    assert_eq!(rig.sees(block(17, 64, 1)), Block::Missing);
    assert_eq!(rig.sees(HERE), Block::Missing);
    assert_eq!(rig.sees(block(2, 64, 1)), Block::Missing);
    assert_eq!(rig.sees(block(3, 64, 1)), Block::Air);
    // The heights above and below the world.
    assert_eq!(rig.sees(block(1, 320, 1)), Block::Missing);
    assert_eq!(rig.sees(block(1, -65, 1)), Block::Missing);
}

// S3, points 3 and 4: the packet is heard of before azalea has written what it says.
#[test]
fn nothing_is_told_between_a_mark_and_its_writing() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.pass(1000);

    rig.encoder.mark_block(HERE);
    assert!(rig.make().is_none());
    rig.world.set(HERE, state(7));
    rig.encoder.settle();
    rig.tell();
    assert_eq!(rig.sees(HERE), state(7));

    rig.pass(1000);
    rig.encoder.mark_chunk(chunk(0, 0));
    assert!(rig.make().is_none());
    rig.world.load(chunk(0, 0), state(8));
    rig.encoder.settle();
    rig.tell();
    assert_eq!(rig.sees(HERE), state(8));
}

// S3, point 5.
#[test]
fn a_chunk_that_leaves_is_missing_and_comes_back_whole() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    let there = block(-1, 64, 1);
    rig.world.chunks.remove(&chunk(-1, 0));

    let told = rig.tell();
    assert!(told.contains(&Message::ChunksGone(vec![chunk(-1, 0)])));
    assert_eq!(rig.sees(there), Block::Missing);

    // It comes back with a block nobody marked: whatever came anew is told whole.
    rig.world.load(chunk(-1, 0), Block::Air);
    rig.world.set(there, state(7));
    let told = rig.tell_all();
    assert_eq!(chunks(&told), [chunk(-1, 0)]);
    assert_eq!(rig.sees(there), state(7));
}

#[test]
fn a_bot_that_walks_on_is_told_the_new_chunks_alone() {
    let mut rig = Rig::told(World::of_air(3), Radius::One);
    let border = |x: f64| point(x, 64.0, 0.5);
    rig.world.walk_to(border(18.0).x(), 64.0, 0.5);
    assert!(
        chunks(&rig.tell_all()).is_empty(),
        "it's still near its chunk"
    );

    rig.world.walk_to(24.0, 64.0, 0.5);
    let told = rig.tell_all();

    assert!(matches!(told[0], Message::Area(area) if area.center() == chunk(1, 0)));
    let mut new = chunks(&told);
    new.sort_unstable();
    assert_eq!(new, [chunk(2, -1), chunk(2, 0), chunk(2, 1)]);
    assert!(!told.iter().any(begins));
    assert!(moves(&told).iter().all(|moves| !moves.jumped));
    assert_true(
        &rig.viewer,
        &rig.world,
        [HERE, block(-1, 64, 1), block(40, 64, 1)],
    );
}

/// In a world higher than a picture the shown heights follow the bot, and a chunk's part that
/// wasn't shown before was never told.
#[test]
fn a_bot_that_climbs_in_a_high_world_is_told_every_chunk_anew() {
    let mut world = World::of_air(1);
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    let blocks = [10, 300, 700].map(|y| block(1, y, 1));
    for at in blocks {
        world.set(at, state(7));
    }
    let mut rig = Rig::told(world, Radius::One);
    assert_true(&rig.viewer, &rig.world, blocks);
    assert_eq!(
        blocks.map(|at| rig.sees(at) == state(7)),
        [true, true, false]
    );

    rig.world.walk_to(0.5, 700.0, 0.5);
    assert!(matches!(rig.make().unwrap().message, Message::Area(_)));
    rig.send();
    assert_eq!(rig.sees(blocks[1]), Block::Missing);
    assert!(!rig.viewer.has_chunk(chunk(0, 0)));

    assert_eq!(chunks(&rig.tell_all()).len(), 9);
    assert_true(&rig.viewer, &rig.world, blocks);
    assert_eq!(rig.sees(blocks[2]), state(7));
}

#[test]
fn a_teleport_says_that_the_bot_jumped_once() {
    let mut rig = Rig::told(World::of_air(3), Radius::One);
    rig.world.walk_to(3.5, 64.0, 0.5);
    rig.encoder.mark_jump();
    rig.encoder.settle();
    rig.make_until(|message| matches!(message, Message::Moves(_)));

    rig.lose();
    rig.pass(200);
    let told = rig.tell();
    assert!(moves(&told)[0].jumped);
    assert!(rig.viewer.jumped());

    rig.world.walk_to(4.5, 64.0, 0.5);
    rig.pass(200);
    rig.tell();
    assert!(!rig.viewer.jumped());
    assert_eq!(rig.viewer.bot(), rig.world.bot);
}

/// Another world of the same name too: what's told of the old one is never shown in it.
#[rstest]
#[case::another_dimension("the_nether", -4, 16)]
#[case::the_same_name("overworld", -4, 24)]
fn a_change_of_dimension_leaves_nothing_of_the_last_one(
    #[case] name: &str,
    #[case] lowest: i32,
    #[case] sections: u16,
) {
    let mut world = World::of_air(1);
    world.set(HERE, state(7));
    world.entities.insert(5, cow(5, 3.0));
    world.block_entities.insert((1, 64, 1), sign(HERE));
    let mut rig = Rig::told(world, Radius::One);

    rig.world = World::empty();
    rig.world.dimension = Dimension::new(kind(name), lowest, sections).unwrap();
    rig.encoder.enter(rig.world.dimension.clone());
    assert!(rig.make().is_none(), "azalea hasn't written it yet");
    rig.encoder.settle();
    let packet = rig.make().unwrap();
    assert!(matches!(packet.message, Message::Enter { .. }));
    rig.send();

    assert_eq!(rig.sees(HERE), Block::Missing);
    assert_eq!(rig.viewer.entities().count(), 0);
    assert_eq!(rig.viewer.block_entities().count(), 0);
    assert_eq!(rig.viewer.bot(), None);
    let told = rig.tell_all();
    assert!(moves(&told)[0].jumped);
    assert_true(&rig.viewer, &rig.world, [HERE]);
}

/// The names stay over a change of dimension: a portal costs its chunks alone.
#[test]
fn the_names_stay_in_another_dimension() {
    let mut world = World::of_air(1);
    world.set(HERE, state(7));
    let mut rig = Rig::told(world, Radius::One);

    rig.encoder.enter(rig.world.dimension.clone());
    rig.encoder.settle();
    let told = rig.tell_all();

    assert!(
        !told
            .iter()
            .any(|message| matches!(message, Message::Names(_)))
    );
    assert_eq!(rig.sees(HERE), state(7));
}

// S3, point 6.
#[test]
fn a_section_with_many_changes_is_told_whole() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    let section = SectionPos::holding(HERE);
    let cells: Vec<_> = Cell::all().map(|cell| section.block(cell)).collect();
    let mut changes_after = |count: usize| {
        for at in &cells[..count] {
            rig.change(*at, state(7));
        }
        rig.world.read.borrow_mut().clear();
        let told = rig.tell_all();
        let change = told.into_iter().find_map(|message| match message {
            Message::Changes(changes) => Some(changes),
            _ => None,
        });
        assert_eq!(rig.sees(cells[count - 1]), state(7));
        (change.unwrap(), rig.world.read.borrow().len())
    };

    let (few, read) = changes_after(WHOLE_SECTION - 1);
    assert_eq!(read, 0);
    // Once to see what's open now, and once to tell it.
    let (many, read) = changes_after(WHOLE_SECTION);
    assert_eq!(read, 2);

    let kept = WHOLE_SECTION - 1;
    assert!(matches!(&few[..], [Change { now: Changed::Cells(cells), .. }] if cells.len() == kept));
    assert!(matches!(&many[..], [Change { now: Changed::Whole(_), at }] if *at == section));
}

#[test]
fn a_block_that_changes_to_and_fro_is_told_once_as_it_is() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    for number in 0..50 {
        rig.change(HERE, state(number));
    }

    let told = rig.tell_all();

    let changes = |message: &&Message| matches!(message, Message::Changes(_));
    assert_eq!(told.iter().filter(changes).count(), 1);
    assert_eq!(rig.sees(HERE), state(49));
}

#[test]
fn blocks_go_out_four_times_a_second_positions_five_times_and_block_entities_once() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.world.block_entities.insert((1, 64, 1), sign(HERE));
    rig.pass(5000);
    rig.tell();
    let (mut of_blocks, mut of_positions, mut of_signs) = (0, 0, 0);

    for millis in 0..1000_u16 {
        rig.pass(1);
        rig.world.walk_to(f64::from(millis) / 1000.0, 64.0, 0.5);
        rig.change(HERE, state(millis % 3));
        let details = Details::default().with(1, vec![u8::try_from(millis % 3).unwrap()]);
        rig.world.block_entities.insert(
            (1, 64, 1),
            BlockEntity {
                details: details.unwrap(),
                ..sign(HERE)
            },
        );
        for message in rig.tell() {
            match message {
                Message::BlockEntities(_) => of_signs += 1,
                Message::Changes(_) => of_blocks += 1,
                Message::Moves(_) => of_positions += 1,
                _ => {}
            }
        }
    }

    assert_eq!((of_blocks, of_positions, of_signs), (4, 5, 1));
}

#[test]
fn a_viewer_that_joins_late_waits_for_the_next_picture() {
    let mut world = World::of_air(1);
    world.set(HERE, state(7));
    let mut rig = Rig::told(world, Radius::One);
    let first = rig.viewer.standing();
    rig.viewer = Viewer::new();
    rig.world.walk_to(0.7, 64.0, 0.5);

    rig.tell_all();
    assert_eq!(
        (first, rig.viewer.standing()),
        (Standing::Following, Standing::Waiting)
    );
    assert_eq!(rig.sees(HERE), Block::Missing);

    rig.encoder.begin_anew();
    assert!(begins(&rig.tell_all()[0]));
    assert_true(&rig.viewer, &rig.world, [HERE]);
}

/// Everyone pays for a new picture, so one who asks all the time gets no more of them.
#[test]
fn a_picture_begins_every_five_seconds_at_most_and_the_last_goes_on_until_then() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.encoder.begin_anew();
    assert!(begins(&rig.tell()[0]));

    let mut begun = 0;
    for step in 100..200_u16 {
        rig.pass(100);
        rig.encoder.begin_anew();
        rig.change(HERE, state(step));
        let mut told = rig.tell();
        rig.pass(250);
        told.extend(rig.tell());
        begun += told.iter().filter(|one| begins(one)).count();
        assert_eq!(rig.sees(HERE), state(step));
    }

    // 35 seconds went by.
    assert!((6..=7).contains(&begun), "{begun}");
}

#[test]
fn a_viewer_that_missed_a_message_shows_nothing_later_and_takes_the_next_picture() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.make().unwrap();
    let missed = rig.made.pop_front().unwrap();
    rig.encoder.sent(missed.ticket());

    rig.tell();
    assert_eq!(rig.viewer.standing(), Standing::Behind);
    assert_eq!(rig.sees(HERE), Block::Air);

    rig.encoder.begin_anew();
    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, [HERE]);
}

/// Without it, a viewer that lost the last message before a silence would never learn it.
#[test]
fn a_quiet_place_is_told_again_every_five_seconds() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.tell_all();
    rig.change(HERE, Block::Air);
    rig.pass(250);
    rig.make().unwrap();
    let missed = rig.made.pop_front().unwrap();
    rig.encoder.sent(missed.ticket());
    assert_eq!(rig.viewer.standing(), Standing::Following);

    let mut waited = 0;
    while rig.viewer.standing() == Standing::Following {
        rig.pass(100);
        waited += 100;
        assert!(waited <= 5200);
        rig.tell();
    }

    assert_eq!(rig.viewer.standing(), Standing::Behind);
}

/// An agent that restarts begins its count anew. A viewer that missed its first message must not
/// take the next for the old picture's, whose place is the same.
#[test]
fn a_restarted_agents_picture_is_never_a_continuation() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    let old = rig.make().unwrap();
    rig.send();
    let mut again = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(8));
    again.enter(rig.world.dimension.clone());
    again.settle();
    rig.encoder = again;

    let begin = rig.make().unwrap();
    let missed = rig.made.pop_front().unwrap();
    rig.encoder.sent(missed.ticket());
    let next = rig.make().unwrap();
    rig.send();

    assert!(begins(&old.message) && begins(&begin.message));
    assert_eq!(next.place, old.place + 1);
    assert_ne!(next.picture, old.picture);
    assert_eq!(rig.viewer.standing(), Standing::Behind);
    assert_eq!(rig.viewer.bot(), None);
}

#[test]
fn a_lost_beginning_begins_again_at_once() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    let first = rig.make().unwrap();
    rig.make().unwrap();
    rig.lose();

    let second = rig.make().unwrap();

    assert!(begins(&first.message) && begins(&second.message));
    assert_eq!(second.picture, first.picture.wrapping_add(1));
    rig.send();
    rig.tell_all();
    assert_true(&rig.viewer, &rig.world, [HERE]);
}

/// The place a lost message of the area leaves the viewers with isn't known, so all is told
/// anew, but in the same picture.
#[test]
fn a_lost_change_of_the_area_tells_it_all_anew() {
    let mut world = World::of_air(4);
    world.set(HERE, state(7));
    let mut rig = Rig::told(world, Radius::One);
    rig.world.walk_to(24.0, 64.0, 0.5);
    let packet = rig.make().unwrap();
    assert!(matches!(packet.message, Message::Area(_)));
    rig.lose();
    rig.world.walk_to(0.5, 64.0, 0.5);

    let told = rig.tell_all();

    assert!(matches!(told[0], Message::Enter { .. }));
    assert_eq!(chunks(&told).len(), 9);
    assert!(moves(&told).iter().all(|moves| !moves.jumped));
    assert_true(&rig.viewer, &rig.world, [HERE]);
}

#[test]
fn lost_messages_of_entities_and_chunks_are_told_again() {
    let mut world = World::of_air(1);
    world.entities.insert(5, cow(5, 3.0));
    world.entities.insert(6, cow(6, 4.0));
    world.block_entities.insert((1, 64, 1), sign(HERE));
    world
        .block_entities
        .insert((2, 64, 1), sign(block(2, 64, 1)));
    let mut rig = Rig::told(world, Radius::One);

    // One goes, one moves, one comes; a chunk goes and one comes anew.
    rig.world.entities.remove(&5);
    rig.world.entities.insert(6, cow(6, 5.0));
    rig.world.entities.insert(7, cow(7, 6.0));
    rig.world.block_entities.remove(&(1, 64, 1));
    let new = block(3, 64, 1);
    rig.world.block_entities.insert((3, 64, 1), sign(new));
    rig.world.chunks.remove(&chunk(1, 1));
    rig.encoder.mark_chunk(chunk(-1, -1));
    rig.world.load(chunk(-1, -1), state(9));
    rig.encoder.settle();
    let mut kinds = 0;
    while rig.make().is_some() {
        kinds += 1;
    }
    assert_eq!(
        kinds, 5,
        "positions, a chunk gone, a name, a chunk, block entities"
    );
    // While they're on their way, what they told changes back.
    rig.lose();
    rig.world.entities.insert(5, cow(5, 3.0));
    rig.world.entities.remove(&7);
    rig.world.block_entities.remove(&(3, 64, 1));
    rig.world.load(chunk(1, 1), Block::Air);
    rig.tell_all();

    assert_true(
        &rig.viewer,
        &rig.world,
        [HERE, block(-1, 64, -1), block(17, 64, 17)],
    );
}

/// The world stays as the lost messages told it: nothing marks a chunk, an entity or a chest a
/// second time.
#[test]
fn what_came_and_what_left_is_told_again_after_a_loss() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.world.chunks.remove(&chunk(1, 1));
    rig.world.entities.insert(7, cow(7, 6.0));
    rig.world.block_entities.insert((1, 64, 1), sign(HERE));
    let made: Vec<_> = std::iter::from_fn(|| rig.make().map(|packet| packet.message)).collect();
    let is_there = |kind: fn(&Message) -> bool| made.iter().any(kind);
    assert!(is_there(
        |one| matches!(one, Message::Moves(moves) if moves.seen.len() == 1)
    ));
    assert!(is_there(|one| matches!(one, Message::ChunksGone(_))));
    assert!(is_there(|one| matches!(one, Message::BlockEntities(_))));

    rig.lose();
    rig.tell_all();

    assert_eq!(rig.sees(block(17, 64, 17)), Block::Missing);
    assert_true(&rig.viewer, &rig.world, [HERE, block(17, 64, 17)]);
}

#[test]
fn only_so_many_messages_are_on_their_way() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);
    for _ in 0..20 {
        rig.pass(50);
        while rig.make().is_some() {}
    }
    assert_eq!(rig.made.len(), MAX_IN_FLIGHT);

    // The fourth went out, and so did those before it.
    let fourth = rig.made[3].ticket();
    rig.encoder.sent(fourth);

    assert_eq!(rig.encoder.in_flight(), MAX_IN_FLIGHT - 4);
    assert!(rig.make().is_some());
}

/// Which message says that it has no entity more is no matter: an answer about an older picture
/// changes nothing in this one.
#[test]
fn an_older_pictures_fate_changes_nothing() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.change(HERE, state(7));
    rig.make().unwrap();
    let old = rig.made.pop_front().unwrap();
    rig.encoder.begin_anew();
    let begin = rig.make().unwrap();
    assert!(begins(&begin.message));

    rig.encoder.lost(old.ticket());
    rig.encoder.sent(old.ticket());

    assert_eq!(rig.encoder.in_flight(), 1);
    rig.tell_all();
    rig.send();
}

#[test]
fn nothing_is_told_without_a_world_a_bot_or_somebody_who_settles() {
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    rig.encoder = Encoder::new(Radius::One, &mut StdRng::seed_from_u64(1));
    rig.encoder.settle();
    assert!(rig.make().is_none());

    rig.encoder.enter(rig.world.dimension.clone());
    assert!(rig.make().is_none());

    rig.encoder.settle();
    let bot = rig.world.bot.take();
    assert!(rig.make().is_none());

    rig.world.bot = bot;
    assert!(rig.make().is_some());
}

#[test]
fn a_wider_view_is_told_the_chunks_around() {
    let mut rig = Rig::told(World::of_air(2), Radius::One);

    rig.encoder.set_radius(Radius::Two);
    let told = rig.tell_all();

    assert_eq!(chunks(&told).len(), 16);
    assert_true(&rig.viewer, &rig.world, [HERE, block(40, 64, 40)]);
}

#[test]
fn the_nearest_chunk_is_told_first() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);

    let told = chunks(&rig.tell_all());

    let distance = |at: &ChunkPos| at.square_to(chunk(0, 0));
    assert_eq!(told.len(), 25);
    assert!(told.is_sorted_by_key(distance));
}

/// A picture says when it's whole, so that an app may keep an older one until then.
#[test]
fn a_picture_is_whole_once_every_chunk_was_told() {
    let mut world = World::of_air(1);
    world.chunks.remove(&chunk(1, 1));
    let mut rig = Rig::new(world, Radius::One);

    for _ in 0..3 {
        rig.make_soon();
        rig.send();
    }
    assert_eq!(
        (rig.viewer.standing(), rig.viewer.is_whole()),
        (Standing::Following, false)
    );

    rig.tell_all();
    assert!(rig.viewer.is_whole());
}

#[test]
fn an_entity_that_only_moves_is_told_by_its_place() {
    let mut world = World::of_air(1);
    world.entities.insert(5, cow(5, 3.0).named("Bessie"));
    let mut rig = Rig::told(world, Radius::One);

    rig.world.entities.insert(5, cow(5, 3.5).named("Bessie"));
    let told = rig.tell();
    let moved = Moved {
        id: 5,
        spot: spot(3.5, 64.0, 0.5),
    };
    assert_eq!(moves(&told)[0].moved, [moved]);
    assert_eq!(moves(&told)[0].seen, []);

    rig.world.entities.insert(5, cow(5, 3.5).named("Clara"));
    rig.pass(200);
    let told = rig.tell();
    assert_eq!(moves(&told)[0].seen.len(), 1);
    let shown = rig.viewer.entities().next().unwrap();
    assert_eq!((shown.name(), shown.spot()), (Some("Clara"), moved.spot));
}

fn standing_at(id: i32, y: f64) -> Entity {
    Entity::new(id, kind("cow"), [0.9, 1.4], spot(0.5, y, 0.5))
}

fn shown_ids(viewer: &Viewer) -> Vec<i32> {
    viewer.entities().map(Entity::id).collect()
}

/// Above the highest block there's room, and below the lowest one falls: whoever is there is
/// shown, though no section is.
#[test]
fn a_bot_on_the_worlds_roof_is_told_with_its_neighbours() {
    let mut world = World::of_air(1);
    world.walk_to(0.5, 320.0, 0.5);
    for (id, y) in [(1, 320.0), (5, 320.0), (6, 9_000.0), (7, -70.0)] {
        world.entities.insert(id, standing_at(id, y));
    }
    world.entities.insert(8, cow(8, 100.0));

    let rig = Rig::told(world, Radius::One);

    assert_eq!(shown_ids(&rig.viewer), [1, 5, 6, 7]);
    assert_eq!(rig.viewer.left_out(), (0, 0));
}

/// In a world higher than a picture nobody knows whether what's at a height that isn't shown
/// could be seen: so it isn't even counted.
#[test]
fn whoever_is_at_a_height_that_isnt_shown_is_neither_told_nor_counted() {
    let mut world = World::of_air(1);
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    for (id, y) in [(5, 64.0), (6, 700.0), (7, -3.0), (8, 2_000.0)] {
        world.entities.insert(id, standing_at(id, y));
    }
    world.entities.insert(9, cow(9, 100.0));
    for y in [64, 700] {
        world.block_entities.insert((1, y, 1), sign(block(1, y, 1)));
    }

    let rig = Rig::told(world, Radius::One);

    assert_eq!(shown_ids(&rig.viewer), [5, 7]);
    assert_eq!(rig.viewer.left_out(), (0, 0));
    assert_eq!(rig.viewer.block_entities().count(), 1);
}

/// The bot says by its number which of the entities it is, so that one is always there: in a
/// crowd on one spot, and where the world has it somewhere else than the bot.
#[rstest]
#[case::in_a_crowd(64.0)]
#[case::at_a_height_that_isnt_shown(900.0)]
fn the_bot_is_always_among_the_entities(#[case] y: f64) {
    let mut world = World::of_air(1);
    world.dimension = Dimension::new(kind("test:high"), 0, 64).unwrap();
    for id in -600..0 {
        world.entities.insert(id, standing_at(id, 64.0));
    }
    world.entities.insert(1, standing_at(1, y));

    let rig = Rig::told(world, Radius::One);

    assert_eq!(rig.world.bot.unwrap().id(), 1);
    assert!(shown_ids(&rig.viewer).contains(&1));
    assert_eq!(rig.viewer.left_out(), (601 - 512, 0));
}

/// A slow line and somebody who asks all the time: the others' picture is still whole before it
/// begins anew.
#[test]
fn a_picture_thats_asked_for_waits_until_the_last_one_was_whole() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);
    let mut whole_after = Vec::new();
    for _ in 0..200 {
        rig.pass(400);
        rig.encoder.begin_anew();
        if let Some(packet) = rig.make() {
            if begins(&packet.message) {
                whole_after.push(rig.viewer.is_whole());
            }
            rig.send();
        }
    }

    // The first one had none before it.
    assert!(!whole_after[0]);
    assert!(whole_after.len() > 2, "{whole_after:?}");
    assert!(
        whole_after[1..].iter().all(|whole| *whole),
        "{whole_after:?}"
    );
}

/// A picture was whole once the viewers were told so: not by a message that's lost, and no less
/// for one that's lost later.
#[test]
fn whether_a_picture_was_whole_is_what_the_viewers_heard() {
    let says_whole =
        |message: &Message| matches!(message, Message::Moves(Moves { whole: true, .. }));
    let mut rig = Rig::new(World::of_air(1), Radius::One);
    while !says_whole(&rig.make_soon().message) {
        rig.send();
        rig.pass(200);
    }
    rig.lose();
    rig.encoder.begin_anew();
    rig.pass(5000);
    assert!(says_whole(&rig.make().unwrap().message));
    rig.send();
    assert!(begins(&rig.make().unwrap().message));

    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.world.walk_to(1.5, 64.0, 0.5);
    assert!(says_whole(&rig.make().unwrap().message));
    rig.lose();
    rig.encoder.begin_anew();
    assert!(begins(&rig.make().unwrap().message));
}

/// Where a picture never gets whole, whoever joined waits for a bounded time.
#[test]
fn a_picture_thats_never_whole_is_waited_for_for_30_seconds() {
    let mut rig = Rig::new(World::of_air(2), Radius::Two);
    rig.make().unwrap();
    rig.send();
    rig.encoder.begin_anew();

    let mut waited = 0;
    loop {
        rig.pass(1500);
        waited += 1500;
        let packet = rig.make().unwrap();
        if begins(&packet.message) {
            break;
        }
        rig.send();
    }
    assert_eq!(waited, 30_000);
    assert!(!rig.viewer.is_whole());

    // One that's needed waits for nothing.
    rig.lose();
    assert!(begins(&rig.make().unwrap().message));
}

/// Two bots' clocks, or a clock that's put right: the view goes on, and doesn't race.
#[test]
fn a_clock_that_goes_backwards_stops_nothing() {
    let mut rig = Rig::told(World::of_air(1), Radius::One);
    rig.now = start() - chrono::TimeDelta::days(1);
    rig.change(HERE, state(7));
    rig.world.walk_to(2.5, 64.0, 0.5);

    rig.tell();
    assert_eq!(rig.sees(HERE), state(7));
    assert_eq!(rig.viewer.bot(), rig.world.bot);

    rig.change(HERE, state(8));
    rig.world.walk_to(3.5, 64.0, 0.5);
    assert_eq!(rig.tell(), []);
}

/// Where a bot stands is only for who manages it.
#[test]
fn no_debug_says_where_the_bot_is() {
    let mut world = World::empty();
    world.walk_to(12_345.0, 64.0, 0.5);
    world.load(chunk(771, 0), state(7));
    let mut rig = Rig::new(world, Radius::One);
    rig.make().unwrap();
    let made = format!("{:?}", rig.made);
    rig.send();
    rig.tell_all();

    let shown = format!(
        "{:?} {:?} {:?} {:?}",
        rig.encoder,
        rig.viewer,
        Blocks::new(),
        made
    );

    assert!(shown.contains("Encoder") && shown.contains("Viewer") && shown.contains("Draft"));
    for part in ["12345", "771", "overworld", "test:state"] {
        assert!(!shown.contains(part), "{part} in {shown}");
    }
}

#[test]
fn the_seen_blocks_are_the_worlds_own() {
    let mut world = World::of_air(1);
    world.load(chunk(1, 0), state(3));
    for (number, cell) in Cell::all().enumerate() {
        let at = SectionPos::holding(HERE).block(cell);
        world.set(at, state(u16::try_from(number % 700 + 20).unwrap()));
    }
    let rig = Rig::told(world, Radius::One);

    let cells = Cell::all().map(|cell| SectionPos::holding(HERE).block(cell));
    assert_true(&rig.viewer, &rig.world, cells);
    assert_eq!(seen(&rig.viewer, block(16, 0, 0)), state(3));
}

/// What whoever watches asks for reaches the encoder: what became of the last messages, how much
/// to show, and that somebody needs a picture.
#[test]
fn an_ask_says_what_became_of_the_messages_how_much_to_show_and_whether_to_begin() {
    let ask = |radius, anew, fates| ViewAsk {
        watch: 1,
        radius,
        anew,
        fates,
    };
    let mut rig = Rig::new(World::of_air(2), Radius::One);
    while rig.make().is_some() {}
    let on_their_way: Vec<_> = rig.made.drain(..).collect();
    let [first, second, ..] = on_their_way.as_slice() else {
        panic!("a picture is more than one message");
    };
    let (sent, lost) = ((first.ticket(), Fate::Sent), (second.ticket(), Fate::Lost));
    rig.viewer.take(first.bytes()).unwrap();

    rig.encoder.hear(&ask(Radius::Two, false, vec![sent, lost]));

    assert_eq!(rig.encoder.in_flight(), 0);
    let told = rig.tell_all();
    assert!(!told.iter().any(begins), "the picture goes on");
    assert_eq!(rig.viewer.area().unwrap().radius(), Radius::Two);

    rig.encoder.hear(&ask(Radius::Two, true, Vec::new()));

    assert!(rig.tell_all().iter().any(begins));
}
