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

fn moves(seen: Vec<Entity<Code>>, moved: Vec<Moved>) -> Message {
    Message::Moves(Moves {
        bot: Bot::new(1, point(0.5, 64.0, 0.5), 0.0, 0.0).unwrap(),
        jumped: false,
        whole: false,
        left_out: 0,
        gone: Vec::new(),
        seen,
        moved,
    })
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

/// Message after message with new ones, each within a message's own bounds.
#[test]
fn a_picture_holds_no_more_than_its_bounds() {
    let crowd = |from: usize| {
        let ids = (from..from + 400).map(|id| i32::try_from(id).unwrap());
        let one = |id| Entity::new(id, kind("cow"), [1.0; 2], spot(1.0, 64.0, 1.0)).coded(named());
        moves(ids.map(one).collect(), Vec::new())
    };
    let chests = |from: usize| {
        let ys = (from..from + 1500).map(|y| i32::try_from(y).unwrap());
        Message::BlockEntities(BlockEntities {
            left_out: 0,
            gone: Vec::new(),
            seen: ys.map(|y| sign(block(1, y, 1)).coded(named())).collect(),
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
