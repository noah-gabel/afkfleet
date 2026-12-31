//! Every message comes back from its bytes, and any bytes give a message or an error.

use proptest::prelude::*;
use rstest::rstest;

use super::super::caps::{MAX_DETAILS, MAX_INFLATED, MAX_NAMES_A_MESSAGE};
use super::super::*;
use super::world::{block, chunk, kind, point};
use crate::script::{BlockPosition, Position};

fn code() -> impl Strategy<Value = Code> {
    prop_oneof![0..4_u16, any::<u16>()].prop_map(Code::from)
}

/// A section of each of the three ways it travels.
fn section() -> impl Strategy<Value = Section> {
    let codes = prop_oneof![
        prop::collection::vec(code(), 1..5),
        prop::collection::vec(code(), 200..400),
    ];
    codes.prop_map(|codes| {
        let all: [Code; Cell::COUNT] = core::array::from_fn(|index| codes[index % codes.len()]);
        Section::of(&all)
    })
}

fn any_chunk() -> impl Strategy<Value = ChunkPos> {
    let one = || prop_oneof![-3..3_i32, -(1 << 27)..(1 << 27)];
    (one(), one()).prop_map(|(x, z)| chunk(x, z))
}

fn any_block() -> impl Strategy<Value = BlockPosition> {
    any::<(i32, i32, i32)>().prop_map(|(x, y, z)| block(x, y, z))
}

fn dimension() -> impl Strategy<Value = Dimension> {
    ("[a-z]{1,9}:[a-z/]{1,20}", -127..=0_i32, 1..=127_u16)
        .prop_map(|(name, lowest, count)| Dimension::new(kind(&name), lowest, count).unwrap())
}

fn position() -> impl Strategy<Value = Position> {
    let one = || prop_oneof![-1e3..1e3_f64, -1e300..1e300_f64];
    (one(), one(), one()).prop_map(|(x, y, z)| point(x, y, z))
}

fn area() -> impl Strategy<Value = Area> {
    let radius = prop_oneof![Just(Radius::One), Just(Radius::Two)];
    (position(), dimension(), radius)
        .prop_map(|(position, dimension, radius)| Area::around(position, &dimension, radius, None))
}

fn name() -> impl Strategy<Value = Name> {
    let boxes = any::<([i8; 3], [i8; 3])>().prop_map(|(a, b)| OutlineBox {
        from: core::array::from_fn(|axis| a[axis].min(b[axis])),
        to: core::array::from_fn(|axis| a[axis].max(b[axis])),
    });
    let named = ("[a-z:_]{1,40}", prop::collection::vec(boxes, 0..20))
        .prop_map(|(text, boxes)| Name::of_state(&text, boxes).unwrap());
    prop_oneof![9 => named, 1 => Just(Name::unknown())]
}

fn details() -> impl Strategy<Value = Details> {
    let entries =
        prop::collection::btree_map(any::<u8>(), prop::collection::vec(any::<u8>(), 0..60), 0..5);
    entries.prop_map(|entries| {
        let add = |details: Details, (tag, bytes)| details.with(tag, bytes).unwrap();
        entries.into_iter().fold(Details::default(), add)
    })
}

fn spot() -> impl Strategy<Value = Spot> {
    any::<([i32; 3], [u8; 3])>().prop_map(|(at, [body, head, pitch])| Spot {
        at,
        body: Angle(body),
        head: Angle(head),
        pitch: Angle(pitch),
    })
}

fn entity() -> impl Strategy<Value = Entity<Code>> {
    let parts = (
        any::<i32>(),
        code(),
        ".{0,80}",
        any::<[f32; 2]>(),
        spot(),
        details(),
    );
    parts.prop_map(|(id, code, name, size, spot, details)| {
        Entity::new(id, kind("cow"), size, spot)
            .named(&name)
            .with_details(details)
            .coded(code)
    })
}

fn moves() -> impl Strategy<Value = Moves> {
    let bot = (any::<i32>(), position(), -1e9..1e9_f32, -90.0..90.0_f32)
        .prop_map(|(id, position, yaw, pitch)| Bot::new(id, position, yaw, pitch).unwrap());
    let moved = (any::<i32>(), spot()).prop_map(|(id, spot)| Moved { id, spot });
    let lists = (
        prop::collection::vec(any::<i32>(), 0..6),
        prop::collection::vec(entity(), 0..6),
        prop::collection::vec(moved, 0..6),
    );
    (bot, any::<(bool, bool, u32)>(), lists).prop_map(
        |(bot, (jumped, whole, left_out), (gone, seen, moved))| Moves {
            bot,
            jumped,
            whole,
            left_out,
            gone,
            seen,
            moved,
        },
    )
}

fn change() -> impl Strategy<Value = Change> {
    let cells = prop::collection::btree_map(0..4096_u16, code(), 1..20).prop_map(|cells| {
        let cells = cells.into_iter();
        Changed::Cells(
            cells
                .map(|(at, code)| (Cell::new(at).unwrap(), code))
                .collect(),
        )
    });
    let now = prop_oneof![section().prop_map(Changed::Whole), cells];
    (any_chunk(), any::<i32>(), now).prop_map(|(chunk, y, now)| Change {
        at: SectionPos { chunk, y },
        now,
    })
}

fn block_entities() -> impl Strategy<Value = BlockEntities> {
    let one = (any_block(), code(), details()).prop_map(|(at, kind, details)| BlockEntity {
        at,
        kind,
        details,
    });
    let lists = (
        any::<u32>(),
        prop::collection::vec(any_block(), 0..6),
        prop::collection::vec(one, 0..6),
    );
    lists.prop_map(|(left_out, gone, seen)| BlockEntities {
        left_out,
        gone,
        seen,
    })
}

fn message() -> impl Strategy<Value = Message> {
    let sections = prop::collection::btree_map(any::<i32>(), section(), 0..4);
    prop_oneof![
        (dimension(), area()).prop_map(|(dimension, area)| Message::Begin { dimension, area }),
        (dimension(), area()).prop_map(|(dimension, area)| Message::Enter { dimension, area }),
        area().prop_map(Message::Area),
        prop::collection::vec(name(), 0..6).prop_map(Message::Names),
        (any_chunk(), sections).prop_map(|(at, sections)| Message::Chunk {
            at,
            sections: sections.into_iter().collect(),
        }),
        prop::collection::vec(any_chunk(), 0..6).prop_map(Message::ChunksGone),
        prop::collection::vec(change(), 0..4).prop_map(Message::Changes),
        moves().prop_map(Message::Moves),
        block_entities().prop_map(Message::BlockEntities),
        (128..=255_u8).prop_map(|kind| Message::Skipped { kind }),
    ]
}

fn packet() -> impl Strategy<Value = Packet> {
    (any::<u32>(), any::<u32>(), message()).prop_map(|(picture, place, message)| Packet {
        picture,
        place,
        message,
    })
}

/// About how many bytes a message holds in memory.
fn held(message: &Message) -> usize {
    fn of_section(section: &Section) -> usize {
        // Its own bytes are what it holds, but for one code, which holds nothing more.
        let mut out = super::super::bytes::Writer::default();
        section.put(&mut out);
        out.len()
    }
    fn list<T>(list: &[T]) -> usize {
        size_of_val(list)
    }
    match message {
        Message::Names(names) => {
            let own = |name: &Name| name.as_str().len() + list(name.outline());
            list(names) + names.iter().map(own).sum::<usize>()
        }
        Message::Chunk { sections, .. } => {
            let own = |(_, section): &(i32, Section)| of_section(section);
            list(sections) + sections.iter().map(own).sum::<usize>()
        }
        Message::ChunksGone(gone) => list(gone),
        Message::Changes(changes) => {
            let own = |change: &Change| match &change.now {
                Changed::Whole(section) => of_section(section),
                Changed::Cells(cells) => list(cells),
            };
            list(changes) + changes.iter().map(own).sum::<usize>()
        }
        Message::Moves(moves) => list(&moves.gone) + list(&moves.seen) + list(&moves.moved),
        Message::BlockEntities(them) => list(&them.gone) + list(&them.seen),
        Message::Begin { .. }
        | Message::Enter { .. }
        | Message::Area(_)
        | Message::Skipped { .. } => 0,
    }
}

/// Decoding `bytes` ends, holds no more than they justify, and gives a message that comes back
/// from its own bytes.
fn judge(bytes: &[u8]) -> Result<(), TestCaseError> {
    if let Ok(packet) = Packet::decode(bytes) {
        prop_assert!(held(&packet.message) <= 32 * bytes.len());
        prop_assert_eq!(Packet::decode(&packet.encode()), Ok(packet));
    }
    Ok(())
}

proptest! {
    #[test]
    fn a_message_comes_back_from_its_bytes(packet in packet()) {
        prop_assert_eq!(Packet::decode(&packet.encode()), Ok(packet));
    }

    #[test]
    fn any_bytes_give_a_message_or_an_error(
        kind in prop_oneof![0..12_u8, any::<u8>()],
        rest in prop::collection::vec(prop_oneof![0..4_u8, any::<u8>()], 0..300),
    ) {
        let bytes: Vec<u8> = core::iter::once(kind).chain(rest).collect();
        judge(&bytes)?;
    }

    /// Bytes that are almost a message: some changed, some cut off, some too many.
    #[test]
    fn a_damaged_message_gives_a_message_or_an_error(
        packet in packet(),
        changed in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..4),
        kept in any::<prop::sample::Index>(),
        cut in any::<bool>(),
        more in prop::collection::vec(any::<u8>(), 0..3),
    ) {
        let mut bytes = packet.encode();
        for (index, value) in changed {
            let index = index.index(bytes.len());
            bytes[index] = value;
        }
        if cut {
            bytes.truncate(kept.index(bytes.len()));
        }
        bytes.extend(more);
        judge(&bytes)?;
    }

    /// A viewer takes whatever an agent sends, and holds one picture at most.
    #[test]
    fn a_viewer_survives_any_messages(
        messages in prop::collection::vec((message(), 0..10_u8), 1..20),
    ) {
        let mut viewer = Viewer::new();
        let mut place = 0;
        for (message, luck) in messages {
            // Mostly the next one, so that the viewer goes on for a while.
            place = if luck == 0 { place + 2 } else { place };
            let _ = viewer.take(&Packet { picture: 1, place, message }.encode());
            place += 1;
            prop_assert!(viewer.entities().count() <= caps::MAX_ENTITIES);
            let chunks = viewer.area().map_or(0, |area| area.chunks().count());
            prop_assert!(chunks <= caps::MAX_CHUNKS);
        }
    }
}

/// A packet's bytes: its head, then `rest`.
fn packet_of(kind: u8, rest: &[u8]) -> Vec<u8> {
    let mut bytes = vec![kind, 1, 0, 0, 0, 5, 0, 0, 0];
    bytes.extend(rest);
    bytes
}

const fn not_allowed(part: Part) -> FormError {
    FormError::NotAllowed { part }
}

#[rstest]
#[case::nothing(&[], FormError::CutShort)]
#[case::half_a_head(&[8, 1, 0], FormError::CutShort)]
#[case::no_kind(&packet_of(0, &[]), FormError::UnknownKind { kind: 0 })]
#[case::a_kind_nobody_may_skip(&packet_of(127, &[]), FormError::UnknownKind { kind: 127 })]
#[case::another_version(&packet_of(1, &[2, 9, 9]), FormError::OtherVersion { version: 2 })]
#[case::something_behind_it(&packet_of(6, &[0, 0]), FormError::LeftOver { bytes: 1 })]
#[case::more_chunks_than_an_area_has(&packet_of(6, &[26]), FormError::TooMany { part: Part::Chunk, count: 26 })]
#[case::more_names_than_bytes(&packet_of(4, &[200, 1, 0, 0]), FormError::CutShort)]
#[case::a_chunk_no_block_is_in(&packet_of(6, &[1, 0x80, 0x80, 0x80, 0x80, 1, 0]), not_allowed(Part::Chunk))]
#[case::a_radius_of_three(&packet_of(3, &[0, 0, 3, 0, 24]), not_allowed(Part::Area))]
#[case::no_sections(&packet_of(3, &[0, 0, 1, 0, 0]), not_allowed(Part::Area))]
#[case::too_many_sections(&packet_of(3, &[0, 0, 1, 0, 25]), not_allowed(Part::Area))]
#[case::a_box_inside_out(&packet_of(4, &[1, 1, b'a', 1, 1, 0, 0, 0, 9, 9]), not_allowed(Part::OutlineBox))]
#[case::sections_out_of_order(&packet_of(5, &[0, 0, 2, 4, 1, 1, 2, 1, 1]), not_allowed(Part::Chunk))]
#[case::a_cell_past_the_last(&packet_of(7, &[1, 0, 0, 0, 1, 0, 0x10, 1]), not_allowed(Part::Cell))]
#[case::a_cell_twice(&packet_of(7, &[1, 0, 0, 0, 2, 5, 0, 1, 5, 0, 1]), not_allowed(Part::Cell))]
#[case::a_dimension_with_no_height(&packet_of(2, &[3, b'a', b':', b'b', 0, 0, 0, 0, 1, 0, 1]), not_allowed(Part::Dimension))]
fn bytes_that_are_no_message_say_why(#[case] bytes: &[u8], #[case] error: FormError) {
    assert_eq!(Packet::decode(bytes), Err(error));
}

/// What characters a name may have is a release's own rule, and a server can pick a name that
/// only a later one takes. So such a name isn't refused, which would cost the whole picture.
#[test]
fn a_name_this_release_has_no_rule_for_is_read_as_unknown() {
    let names = packet_of(4, &[2, 1, b' ', 0, 1, b'a', 0]);
    let expected = vec![Name::unknown(), Name::of_state("a", []).unwrap()];
    let read = |bytes: &[u8]| Packet::decode(bytes).map(|packet| packet.message);
    assert_eq!(read(&names), Ok(Message::Names(expected)));

    for name in ["a", "A:b", "a:b c", ""] {
        let mut rest = vec![u8::try_from(name.len()).unwrap()];
        rest.extend(name.bytes());
        // One section from 0 on, and one chunk to every side of 0, 0.
        rest.extend([0, 1, 0, 0, 1, 0, 1]);
        let Ok(Message::Enter { dimension, .. }) = read(&packet_of(2, &rest)) else {
            panic!("{name:?} is refused");
        };
        assert_eq!(dimension.name().as_str(), "minecraft:unknown", "{name:?}");
    }
}

#[test]
fn a_bot_nowhere_and_unknown_flags_are_refused() {
    let bot = Bot::new(1, point(1.0, 2.0, 3.0), 4.0, 5.0).unwrap();
    let moves = Moves {
        bot,
        jumped: true,
        whole: true,
        left_out: 0,
        gone: Vec::new(),
        seen: Vec::new(),
        moved: Vec::new(),
    };
    let good = Packet {
        picture: 1,
        place: 5,
        message: Message::Moves(moves),
    }
    .encode();
    // Behind the head of 9 bytes and the bot's number of 1.
    let mut nowhere = good.clone();
    nowhere[10..18].copy_from_slice(&f64::NAN.to_le_bytes());
    let mut turned = good.clone();
    turned[34..38].copy_from_slice(&f32::INFINITY.to_le_bytes());
    let mut flags = good.clone();
    flags[42] = 4;

    assert!(Packet::decode(&good).is_ok());
    assert_eq!(Packet::decode(&nowhere), Err(not_allowed(Part::Position)));
    assert_eq!(Packet::decode(&turned), Err(not_allowed(Part::Position)));
    assert_eq!(Packet::decode(&flags), Err(not_allowed(Part::Flags)));
}

/// An app of this release goes on beside an agent that tells more.
#[test]
fn what_a_later_release_adds_is_skipped() {
    let bytes = packet_of(200, b"whatever it says");

    assert_eq!(
        Packet::decode(&bytes).map(|packet| packet.message),
        Ok(Message::Skipped { kind: 200 })
    );
}

#[test]
fn a_message_past_the_bound_isnt_read() {
    let mut bytes = packet_of(200, &[]);
    bytes.resize(MAX_INFLATED, 0);
    assert!(Packet::decode(&bytes).is_ok());

    bytes.push(0);

    assert_eq!(
        Packet::decode(&bytes),
        Err(FormError::TooLong {
            bytes: MAX_INFLATED + 1
        })
    );
}

/// The largest message of each kind that is bounded by a count stays below the bound in bytes.
#[test]
fn the_most_names_of_the_largest_size_fit_into_one_message() {
    let cube = OutlineBox {
        from: [0; 3],
        to: [32; 3],
    };
    let name = Name::of_state(&"a".repeat(caps::MAX_NAME), [cube; caps::MAX_BOXES]).unwrap();
    let packet = Packet {
        picture: 1,
        place: 1,
        message: Message::Names(vec![name; MAX_NAMES_A_MESSAGE]),
    };

    let bytes = packet.encode();

    assert!(bytes.len() <= MAX_INFLATED);
    assert_eq!(Packet::decode(&bytes), Ok(packet));
}

#[test]
fn an_open_place_with_a_tag_twice_or_too_many_is_refused() {
    let twice = packet_of(9, &[0, 0, 1, 0, 0, 0, 2, 2, 7, 0, 7, 0]);
    let too_many = u8::try_from(MAX_DETAILS + 1).unwrap();
    let many = packet_of(9, &[0, 0, 1, 0, 0, 0, 2, too_many]);

    assert_eq!(Packet::decode(&twice), Err(not_allowed(Part::Details)));
    assert_eq!(
        Packet::decode(&many),
        Err(FormError::TooMany {
            part: Part::Details,
            count: 17
        })
    );
}
