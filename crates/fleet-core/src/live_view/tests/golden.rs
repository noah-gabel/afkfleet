//! The golden files (`live_view/golden`): messages as bytes, for this decoder and the app's.
//!
//! A file is hex bytes, parted by spaces and ends of lines; from a `#` to the end of its line
//! it's a description. Those with a number tell one picture, in order; those called `bad-…` must
//! be refused; those called `odd-…` must be read, and a name in them isn't taken as it's
//! written. **They hold the form:** a file that no longer fits means that an app of the last
//! release reads something else, and that [`VERSION`](super::super::caps::VERSION) goes up.

use rstest::rstest;

use super::super::*;
use super::world::{block, chunk, kind, point};

const PICTURE: u32 = 0x1234_5678;

/// The files that tell a picture, in order.
const STORY: [&str; 12] = [
    include_str!("../golden/01-begin.hex"),
    include_str!("../golden/02-names.hex"),
    include_str!("../golden/03-chunk.hex"),
    include_str!("../golden/04-moves.hex"),
    include_str!("../golden/05-changes.hex"),
    include_str!("../golden/06-block-entities.hex"),
    include_str!("../golden/07-moves-on.hex"),
    include_str!("../golden/08-area.hex"),
    include_str!("../golden/09-block-entity-gone.hex"),
    include_str!("../golden/10-later-kind.hex"),
    include_str!("../golden/11-chunks-gone.hex"),
    include_str!("../golden/12-enter.hex"),
];

fn bytes(file: &str) -> Vec<u8> {
    let without_notes = file
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default());
    without_notes
        .flat_map(str::split_whitespace)
        .map(|byte| u8::from_str_radix(byte, 16).unwrap())
        .collect()
}

/// A viewer that took the first `count` messages.
fn after(count: usize) -> Viewer {
    let mut viewer = Viewer::new();
    for file in &STORY[..count] {
        assert_eq!(viewer.take(&bytes(file)), Ok(Standing::Following));
    }
    viewer
}

fn overworld() -> Dimension {
    Dimension::new(kind("overworld"), -4, 24).unwrap()
}

fn area(x: f64, z: f64, dimension: &Dimension, radius: Radius) -> Area {
    Area::around(point(x, 64.0, z), dimension, radius, None)
}

fn cube(from: [f64; 3], to: [f64; 3]) -> OutlineBox {
    OutlineBox::between(from, to).unwrap()
}

fn bot(x: f64) -> Bot {
    Bot::new(-7, point(x, 64.0, 8.25), 90.0, -12.5).unwrap()
}

fn of(code: u16) -> Code {
    Code::from(code)
}

/// 02-names.
fn names() -> Message {
    let stairs = "minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]";
    let step = cube([0.0; 3], [1.0, 0.5, 1.0]);
    let back = cube([0.5, 0.5, 0.0], [1.0; 3]);
    Message::Names(vec![
        Name::of_state("minecraft:stone", [cube([0.0; 3], [1.0; 3])]).unwrap(),
        Name::of_state(stairs, [step, back]).unwrap(),
        Name::unknown(),
        Name::of_kind(&kind("cow")),
        Name::of_kind(&kind("player")),
        Name::of_kind(&kind("sign")),
    ])
}

/// Where the bot is as an entity.
fn player_at(x: f64, head: u8) -> Spot {
    Spot {
        head: Angle(head),
        ..Spot::new(point(x, 64.0, 8.25), Angle(64), Angle(247))
    }
}

/// 04-moves, the numbers rounded as they travel and the cow's name cleaned.
fn moves() -> Message {
    let cow_at = Spot {
        head: Angle(128),
        ..Spot::new(point(2.5, 64.0, -1.5), Angle(64), Angle(250))
    };
    let cow = Entity::new(1234, kind("cow"), [0.9, 1.4], cow_at).named("§cBessie \u{2764}");
    let open = Details::default().with(1, vec![10, 11, 12]).unwrap();
    let player = Entity::new(-7, kind("player"), [0.6, 1.8], player_at(8.5, 64))
        .with_details(open.with(200, Vec::new()).unwrap());
    Message::Moves(Moves {
        bot: bot(8.5),
        jumped: true,
        whole: true,
        left_out: 300,
        gone: Vec::new(),
        seen: vec![cow.coded(of(6)), player.coded(of(7))],
        moved: Vec::new(),
    })
}

/// 05-changes.
fn changes() -> Message {
    let cell = |index| Cell::new(index).unwrap();
    let change = |y, now| Change {
        at: SectionPos {
            chunk: chunk(0, 0),
            y,
        },
        now,
    };
    let cells = vec![
        (cell(0), Code::AIR),
        (cell(1), Code::MISSING),
        (cell(4094), Code::HIDDEN),
        (cell(4095), of(3)),
    ];
    Message::Changes(vec![
        change(4, Changed::Cells(cells)),
        change(6, Changed::Whole(Section::filled(of(3)))),
    ])
}

/// 06-block-entities.
fn signs() -> Message {
    let sign = |x, details| BlockEntity {
        at: block(x, 64, 0),
        kind: of(8),
        details,
    };
    let open = Details::default().with(3, b"hi".to_vec()).unwrap();
    Message::BlockEntities(BlockEntities {
        left_out: 0,
        gone: Vec::new(),
        seen: vec![sign(4, Details::default()), sign(5, open)],
    })
}

/// 07-moves-on.
fn moves_on() -> Message {
    Message::Moves(Moves {
        bot: bot(20.5),
        jumped: false,
        whole: false,
        left_out: 0,
        gone: vec![1234],
        seen: Vec::new(),
        moved: vec![Moved {
            id: -7,
            spot: player_at(20.5, 60),
        }],
    })
}

/// Every message but the chunk, which has too many blocks to write down.
fn written() -> Vec<(usize, Message)> {
    let nether = Dimension::new(kind("the_nether"), 0, 16).unwrap();
    let begin = Message::Begin {
        dimension: overworld(),
        area: area(8.5, 8.25, &overworld(), Radius::One),
    };
    let enter = Message::Enter {
        area: area(-20.0, 20.0, &nether, Radius::Two),
        dimension: nether,
    };
    let sign_gone = Message::BlockEntities(BlockEntities {
        left_out: 5,
        gone: vec![block(4, 64, 0)],
        seen: Vec::new(),
    });
    vec![
        (0, begin),
        (1, names()),
        (3, moves()),
        (4, changes()),
        (5, signs()),
        (6, moves_on()),
        (
            7,
            Message::Area(area(20.5, 8.25, &overworld(), Radius::One)),
        ),
        (8, sign_gone),
        (9, Message::Skipped { kind: 200 }),
        (10, Message::ChunksGone(vec![chunk(0, 0)])),
        (11, enter),
    ]
}

#[test]
fn the_files_say_what_they_describe() {
    for (index, message) in written() {
        let expected = Packet {
            picture: PICTURE,
            place: u32::try_from(index).unwrap(),
            message,
        };
        assert_eq!(
            Packet::decode(&bytes(STORY[index])),
            Ok(expected),
            "{index}"
        );
    }
}

/// What a skipped message holds is the one thing that's not read.
#[test]
fn the_files_are_what_this_release_writes() {
    for file in STORY.iter().filter(|file| !file.contains("kind 200")) {
        let packet = Packet::decode(&bytes(file)).unwrap();
        assert_eq!(packet.encode(), bytes(file));
    }
}

#[test]
fn the_files_tell_one_picture() {
    let seen = |viewer: &Viewer, x, y, z| match viewer.block(block(x, y, z)) {
        Seen::Missing => "missing".to_owned(),
        Seen::Air => "air".to_owned(),
        Seen::Hidden => "hidden".to_owned(),
        Seen::Block(name) => name.as_str().split('[').next().unwrap().to_owned(),
    };
    let stairs = "minecraft:oak_stairs";

    let whole = after(4);
    assert_eq!(seen(&whole, 7, -60, 7), "hidden");
    assert_eq!(seen(&whole, 7, -40, 7), "minecraft:stone");
    assert_eq!(seen(&whole, 7, 64, 0), stairs);
    assert_eq!(seen(&whole, 7, 64, 1), "air");
    assert_eq!(seen(&whole, 3, 65, 2), "missing");
    let own = [0, 1, 2, 3].map(|x| seen(&whole, x, 80, 0));
    assert_eq!(own, ["minecraft:stone", "air", "missing", "hidden"]);
    assert_eq!(seen(&whole, 7, 100, 7), "air");
    assert_eq!(seen(&whole, 16, 100, 7), "missing");
    assert!(whole.jumped() && whole.is_whole());
    assert_eq!(whole.left_out(), (300, 0));
    let names: Vec<_> = whole.entities().map(Entity::name).collect();
    assert_eq!(names, [None, Some("Bessie \u{2764}")]);

    let changed = after(6);
    let own = [0, 1, 2].map(|x| seen(&changed, x, 64, 0));
    assert_eq!(own, ["air", "missing", stairs]);
    assert_eq!(seen(&changed, 14, 79, 15), "hidden");
    assert_eq!(seen(&changed, 15, 79, 15), "minecraft:stone");
    assert_eq!(seen(&changed, 7, 100, 7), "minecraft:stone");
    assert_eq!(changed.block_entities().count(), 2);

    let moved = after(10);
    assert!(moved.has_chunk(chunk(0, 0)) && !moved.jumped());
    assert_eq!(moved.bot(), Some(bot(20.5)));
    let entities: Vec<_> = moved.entities().map(Entity::id).collect();
    assert_eq!(entities, [-7]);
    assert_eq!(moved.block_entities().count(), 1);
    assert_eq!(moved.left_out(), (0, 5));

    let gone = after(11);
    assert_eq!(seen(&gone, 7, 100, 7), "missing");

    let nether = after(12);
    assert_eq!(nether.dimension().unwrap().name(), &kind("the_nether"));
    assert_eq!((nether.entities().count(), nether.bot()), (0, None));
}

/// A server can pick such names, and a later release may write them: the picture goes on.
#[test]
fn an_odd_file_is_read_and_its_names_are_put_right() {
    let odd = |before: usize, file: &str| {
        let mut viewer = after(before);
        assert_eq!(viewer.take(&bytes(file)), Ok(Standing::Following));
        viewer
    };

    let states = odd(1, include_str!("../golden/odd-state-name.hex"));
    let names = [3, 4].map(|code| states.name(of(code)).map(Name::as_str));
    assert_eq!(names, [None, Some("minecraft:stone")]);

    let cows = odd(3, include_str!("../golden/odd-entity-names.hex"));
    let names: Vec<_> = cows.entities().map(Entity::name).collect();
    assert_eq!(names, [Some("Bessie"), None]);

    let elsewhere = odd(11, include_str!("../golden/odd-dimension.hex"));
    let dimension = elsewhere.dimension().unwrap();
    assert_eq!(dimension.name(), &kind("unknown"));
}

#[rstest]
#[case::another_version(
    include_str!("../golden/bad-other-version.hex"),
    0,
    FormError::OtherVersion { version: 2 },
)]
#[case::cut_short(include_str!("../golden/bad-cut-short.hex"), 1, FormError::CutShort)]
#[case::a_code_without_a_name(
    include_str!("../golden/bad-code.hex"),
    2,
    FormError::DoesNotFit { part: Part::Code },
)]
fn a_bad_file_leaves_a_viewer_behind(
    #[case] file: &str,
    #[case] before: usize,
    #[case] error: FormError,
) {
    let mut viewer = after(before.max(1));

    assert_eq!(viewer.take(&bytes(file)), Err(error));

    assert_eq!(viewer.standing(), Standing::Behind);
}
