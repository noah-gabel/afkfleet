//! What a viewer refuses: messages in order that no encoder writes. Its memory has the picture's
//! bounds whoever sends them.

use rstest::rstest;

use super::super::caps::{MAX_BLOCK_ENTITIES, MAX_ENTITIES, MAX_NAMES, MAX_NAMES_A_MESSAGE};
use super::super::*;
use super::world::{block, chunk, kind, point, sign, spot};

/// A viewer that took a picture's beginning and names, and the place of the next message.
struct Taking {
    viewer: Viewer,
    next: u32,
}

impl Taking {
    fn new() -> Self {
        let dimension = Dimension::new(kind("overworld"), -4, 24).unwrap();
        let area = Area::around(point(0.5, 64.0, 0.5), &dimension, Radius::One, None);
        let mut taking = Self {
            viewer: Viewer::new(),
            next: 0,
        };
        let names = vec![Name::of_kind(&kind("cow")); 3];
        for message in [Message::Begin { dimension, area }, Message::Names(names)] {
            assert_eq!(taking.take(message), Ok(Standing::Following));
        }
        taking
    }

    fn take(&mut self, message: Message) -> Result<Standing, FormError> {
        let packet = Packet {
            picture: 9,
            place: self.next,
            message,
        };
        self.next += 1;
        self.viewer.take(&packet.encode())
    }
}

/// The first of the three names.
fn named() -> Code {
    Code::of_name(0).unwrap()
}

/// A code no name was told for.
fn unknown() -> Code {
    Code::of_name(3).unwrap()
}

fn nameless_cow() -> Entity<Code> {
    Entity::new(1001, kind("cow"), [1.0; 2], spot(1.0, 64.0, 1.0)).coded(unknown())
}

fn all_moves(seen: Vec<Entity<Code>>, moved: Vec<Moved>) -> Moves {
    Moves {
        bot: Bot::new(1, point(0.5, 64.0, 0.5), 0.0, 0.0).unwrap(),
        jumped: false,
        whole: false,
        left_out: 0,
        gone: Vec::new(),
        seen,
        moved,
    }
}

fn moves(seen: Vec<Entity<Code>>, moved: Vec<Moved>) -> Message {
    Message::Moves(all_moves(seen, moved))
}

fn stone(at: SectionPos) -> Message {
    let now = Changed::Whole(Section::filled(named()));
    Message::Changes(vec![Change { at, now }])
}

fn chunk_of_stone(at: ChunkPos, y: i32) -> Message {
    let sections = vec![(y, Section::filled(named()))];
    Message::Chunk { at, sections }
}

#[rstest]
#[case::a_chunk_outside(chunk_of_stone(chunk(2, 0), 0), Part::Chunk)]
#[case::a_chunk_of_air_outside(
    Message::Chunk { at: chunk(2, 0), sections: Vec::new() },
    Part::Chunk,
)]
#[case::a_section_too_high(chunk_of_stone(chunk(1, 0), 20), Part::Chunk)]
#[case::a_change_where_no_chunk_is(stone(SectionPos { chunk: chunk(1, 0), y: 0 }), Part::Section)]
#[case::a_move_of_nobody(
    moves(Vec::new(), vec![Moved { id: 5, spot: spot(1.0, 64.0, 1.0) }]),
    Part::Entity,
)]
fn what_doesnt_fit_the_picture_leaves_the_viewer_behind(
    #[case] message: Message,
    #[case] part: Part,
) {
    let mut taking = Taking::new();

    assert_eq!(taking.take(message), Err(FormError::DoesNotFit { part }));

    assert_eq!(taking.viewer.standing(), Standing::Behind);
    assert_eq!(
        taking.take(Message::ChunksGone(Vec::new())),
        Ok(Standing::Behind)
    );
}

#[test]
fn a_change_above_the_shown_heights_doesnt_fit() {
    let mut taking = Taking::new();
    let at = chunk(1, 0);
    assert_eq!(taking.take(chunk_of_stone(at, 0)), Ok(Standing::Following));

    let refused = taking.take(stone(SectionPos { chunk: at, y: 20 }));

    let part = Part::Section;
    assert_eq!(refused, Err(FormError::DoesNotFit { part }));
}

fn cows(ids: core::ops::Range<i32>) -> Vec<Entity<Code>> {
    let one = |id| Entity::new(id, kind("cow"), [1.0; 2], spot(1.0, 64.0, 1.0)).coded(named());
    ids.map(one).collect()
}

fn signs(ys: core::ops::Range<i32>) -> Vec<BlockEntity<Code>> {
    ys.map(|y| sign(block(1, y, 1)).coded(named())).collect()
}

/// Everything a viewer has, for a comparison.
fn held(viewer: &Viewer) -> String {
    let blocks = [(1, 1), (1, 20), (17, 1), (17, 20)].map(|(x, y)| viewer.block(block(x, y, 1)));
    format!(
        "{blocks:?} {:?} {:?} {:?} {:?}",
        viewer.left_out(),
        viewer.bot(),
        viewer.entities().collect::<Vec<_>>(),
        viewer.block_entities().collect::<Vec<_>>(),
    )
}

/// What's wrong is always the message's last part, so that a viewer that takes before it looks
/// has taken the rest by then.
#[rstest]
#[case::more_entities_than_there_may_be(Message::Moves(Moves {
    gone: vec![0],
    ..all_moves(cows(1000..1512), Vec::new())
}))]
#[case::an_entity_of_no_kind(Message::Moves(Moves {
    gone: vec![0],
    ..all_moves([cows(1000..1001), vec![nameless_cow()]].concat(), Vec::new())
}))]
#[case::a_move_of_one_that_goes(Message::Moves(Moves {
    gone: vec![3],
    ..all_moves(cows(1000..1001), [2, 3].map(|id| Moved { id, spot: spot(5.0, 64.0, 1.0) }).into())
}))]
#[case::more_block_entities_than_there_may_be(Message::BlockEntities(BlockEntities {
    left_out: 7,
    gone: vec![block(1, 0, 1)],
    seen: signs(5000..7048),
}))]
#[case::a_block_entity_of_no_kind(Message::BlockEntities(BlockEntities {
    left_out: 7,
    gone: vec![block(1, 0, 1)],
    seen: [signs(5000..5001), vec![BlockEntity { kind: unknown(), ..signs(1..2).remove(0) }]].concat(),
}))]
#[case::a_chunk_with_an_unknown_code(Message::Chunk {
    at: chunk(0, 0),
    sections: vec![(0, Section::filled(Code::AIR)), (1, Section::filled(unknown()))],
})]
#[case::a_change_where_no_chunk_is(Message::Changes(vec![
    Change { at: SectionPos { chunk: chunk(0, 0), y: 0 }, now: Changed::Whole(Section::filled(Code::AIR)) },
    Change { at: SectionPos { chunk: chunk(1, 1), y: 0 }, now: Changed::Whole(Section::filled(Code::AIR)) },
]))]
#[case::a_change_to_an_unknown_code(Message::Changes(vec![
    Change { at: SectionPos { chunk: chunk(0, 0), y: 0 }, now: Changed::Whole(Section::filled(Code::AIR)) },
    Change { at: SectionPos { chunk: chunk(0, 0), y: 1 }, now: Changed::Cells(vec![(Cell::new(0).unwrap(), unknown())]) },
]))]
fn a_refused_message_changes_nothing(#[case] message: Message) {
    let mut taking = Taking::new();
    for message in [
        chunk_of_stone(chunk(0, 0), 0),
        chunk_of_stone(chunk(1, 0), 1),
        moves(cows(0..400), Vec::new()),
        Message::BlockEntities(BlockEntities {
            left_out: 0,
            gone: Vec::new(),
            seen: signs(0..1500),
        }),
    ] {
        assert_eq!(taking.take(message), Ok(Standing::Following));
    }
    let before = held(&taking.viewer);

    assert!(taking.take(message).is_err());

    assert_eq!(taking.viewer.standing(), Standing::Behind);
    assert_eq!(held(&taking.viewer), before);
}

/// What goes makes room in the same message, and who is told again takes none.
#[test]
fn a_full_picture_may_change_all_it_has_at_once() {
    let mut taking = Taking::new();
    let most = i32::try_from(MAX_ENTITIES).unwrap();
    let others = Moves {
        gone: (0..most).collect(),
        ..all_moves(cows(most..2 * most), Vec::new())
    };
    for message in [
        moves(cows(0..most), Vec::new()),
        moves(cows(0..most), Vec::new()),
        Message::Moves(others),
    ] {
        assert_eq!(taking.take(message), Ok(Standing::Following));
    }
    assert!(taking.viewer.entities().map(Entity::id).eq(most..2 * most));

    let most = i32::try_from(MAX_BLOCK_ENTITIES).unwrap();
    for (gone, seen) in [(0..0, 0..most), (0..0, 0..most), (0..most, most..2 * most)] {
        let message = Message::BlockEntities(BlockEntities {
            left_out: 0,
            gone: gone.map(|y| block(1, y, 1)).collect(),
            seen: signs(seen),
        });
        assert_eq!(taking.take(message), Ok(Standing::Following));
    }
    assert!(
        taking
            .viewer
            .block_entities()
            .map(|one| one.at.y)
            .eq(most..2 * most)
    );
}

/// Message after message with new ones, each within a message's own bounds.
#[test]
fn a_picture_holds_no_more_than_its_bounds() {
    let crowd = |from: usize| {
        let from = i32::try_from(from).unwrap();
        moves(cows(from..from + 400), Vec::new())
    };
    let chests = |from: usize| {
        let from = i32::try_from(from).unwrap();
        Message::BlockEntities(BlockEntities {
            left_out: 0,
            gone: Vec::new(),
            seen: signs(from..from + 1500),
        })
    };
    let names = |_: usize| Message::Names(vec![Name::unknown(); MAX_NAMES_A_MESSAGE]);

    let taken = |message: &dyn Fn(usize) -> Message, step: usize| {
        let mut taking = Taking::new();
        let mut count = 0;
        while taking.take(message(count * step)).is_ok() {
            count += 1;
            assert!(count < 1000, "it takes any number");
        }
        assert_eq!(taking.viewer.standing(), Standing::Behind);
        count
    };

    assert_eq!(taken(&crowd, 400), MAX_ENTITIES / 400);
    assert_eq!(taken(&chests, 1500), MAX_BLOCK_ENTITIES / 1500);
    // Three names were there before.
    assert_eq!(taken(&names, 0), MAX_NAMES / MAX_NAMES_A_MESSAGE - 1);
}
