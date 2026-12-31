//! Every bound met exactly, and passed by one. A picture's two are beside
//! its decoder, a state's name's beside its reader.

use rstest::rstest;

use super::made_up::{Zip, byte, png};
use super::read::Seen;
use crate::limits::Limits;
use crate::pack::TooManyStates;
use crate::zip::ZipError;
use crate::{Assets, JarIdentity};

const SHIPPED: Limits = Limits::SHIPPED;

#[test]
fn the_shipped_bounds_are_these() {
    insta::assert_debug_snapshot!(Limits::SHIPPED);
}

fn unpack(zip: Zip, limits: &Limits) -> Result<Assets, ZipError> {
    let jar = zip.build();
    let checked = JarIdentity::made_up(&jar).check(&jar[..]).unwrap();
    checked.unpack_within(limits)
}

/// Three files, two of them kept: 40 and 30 bytes that deflate can't shrink,
/// with 5 bytes around each.
fn small() -> Zip {
    let noise = |count: u32| -> Vec<u8> {
        (0..count)
            .map(|n| byte((n * n * 167 + n * 91 + 13) % 256))
            .collect()
    };
    let mut zip = Zip::default().file("other", b"");
    for (name, size) in [("a", 40), ("bb", 30)] {
        let name = format!("assets/minecraft/blockstates/{name}.json");
        zip.add(&super::made_up::Entry::stored(&name, &noise(size)));
    }
    zip
}

#[rstest]
#[case::files_listed(Limits { entries: 3, ..SHIPPED }, Limits { entries: 2, ..SHIPPED }, ZipError::TooManyEntries)]
#[case::files_kept(Limits { files: 2, ..SHIPPED }, Limits { files: 1, ..SHIPPED }, ZipError::TooManyFiles)]
#[case::a_kept_name(Limits { name: 19, ..SHIPPED }, Limits { name: 18, ..SHIPPED }, ZipError::TooManyFiles)]
#[case::all_kept_files(Limits { packed: 70, ..SHIPPED }, Limits { packed: 69, ..SHIPPED }, ZipError::TooLarge)]
#[case::one_kept_file(Limits { file: 40, ..SHIPPED }, Limits { file: 39, ..SHIPPED }, ZipError::TooLarge)]
fn a_zip_is_read_up_to_its_bounds(
    #[case] enough: Limits,
    #[case] one_less: Limits,
    #[case] error: ZipError,
) {
    assert!(unpack(small(), &enough).is_ok());
    assert_eq!(unpack(small(), &one_less).unwrap_err(), error);
}

#[test]
fn a_stored_jar_is_read_up_to_the_same_bounds() {
    let jar = small().build();
    let identity = JarIdentity::made_up(&jar);
    let stored = identity
        .check(&jar[..])
        .unwrap()
        .unpack()
        .unwrap()
        .to_cache();

    let read = |limits: Limits| identity.open_cache_within(&stored[..], &limits).is_ok();

    assert!(read(Limits {
        files: 2,
        name: 19,
        packed: 70,
        file: 40,
        ..SHIPPED
    }));
    assert!(!read(Limits {
        files: 1,
        ..SHIPPED
    }));
    assert!(!read(Limits {
        name: 18,
        ..SHIPPED
    }));
    assert!(!read(Limits {
        packed: 69,
        ..SHIPPED
    }));
    assert!(!read(Limits {
        file: 39,
        ..SHIPPED
    }));
}

const FACE: &str =
    r##"{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {"up": {"texture": "#a"}}}"##;

/// A block of two parts, each a model of two boxes with one face; its texture
/// goes through two names, and its model has two parents.
fn block() -> Zip {
    let file = |name: &str| format!("assets/minecraft/{name}");
    let child = |picture: &str| {
        format!(
            r##"{{"parent": "block/middle", "textures": {{"a": "#b", "b": "block/{picture}"}}}}"##
        )
    };
    Zip::default()
        .file(
            &file("blockstates/stone.json"),
            br#"{"multipart": [{"apply": {"model": "block/one"}}, {"apply": {"model": "block/two"}}]}"#,
        )
        .file(
            &file("blockstates/dirt.json"),
            br#"{"variants": {"": {"model": "block/one"}}}"#,
        )
        .file(&file("models/block/one.json"), child("first").as_bytes())
        .file(&file("models/block/two.json"), child("second").as_bytes())
        .file(&file("models/block/middle.json"), br#"{"parent": "block/top"}"#)
        .file(
            &file("models/block/top.json"),
            format!(r#"{{"elements": [{FACE}, {FACE}]}}"#).as_bytes(),
        )
        .file(&file("textures/block/first.png"), &png(1, 1, |_, _| [1, 1, 1, 255]))
        .file(&file("textures/block/second.png"), &png(1, 1, |_, _| [2, 2, 2, 255]))
}

/// How the made-up block and one that needs half as much are drawn.
fn looks(limits: &Limits) -> [u8; 2] {
    let assets = unpack(block(), &SHIPPED).unwrap();
    let pack = assets.pack_within(&["stone", "dirt"], limits).unwrap();
    let seen = Seen::read(pack.bytes());
    [seen.states[0].look, seen.states[1].look]
}

const FACES: u8 = 1;
const UNREADABLE: u8 = 5;
const OVER_A_BOUND: u8 = 6;

/// The first list is what the bound is just enough for; one less, and the
/// first block is an outline, while the second keeps its look unless it
/// needs as much itself.
#[rstest]
#[case::parents(Limits { chain: 3, ..SHIPPED }, Limits { chain: 2, ..SHIPPED }, OVER_A_BOUND)]
#[case::names_of_a_texture(Limits { references: 2, ..SHIPPED }, Limits { references: 1, ..SHIPPED }, OVER_A_BOUND)]
#[case::boxes(Limits { elements: 2, ..SHIPPED }, Limits { elements: 1, ..SHIPPED }, OVER_A_BOUND)]
#[case::cases(Limits { choices: 2, ..SHIPPED }, Limits { choices: 1, ..SHIPPED }, FACES)]
#[case::parts(Limits { parts: 2, ..SHIPPED }, Limits { parts: 1, ..SHIPPED }, FACES)]
#[case::pictures(Limits { pictures: 2, ..SHIPPED }, Limits { pictures: 1, ..SHIPPED }, FACES)]
fn a_block_is_drawn_up_to_the_bounds(
    #[case] enough: Limits,
    #[case] one_less: Limits,
    #[case] other: u8,
) {
    assert_eq!(looks(&enough), [FACES, FACES]);
    assert_eq!(looks(&one_less), [OVER_A_BOUND, other]);
}

#[test]
fn faces_are_counted_where_theyre_made_and_where_theyre_written() {
    // The first block's four are made and written, the second's two are made already and
    // written once more.
    assert_eq!(
        looks(&Limits {
            faces: 6,
            ..SHIPPED
        }),
        [FACES, FACES]
    );
    assert_eq!(
        looks(&Limits {
            faces: 5,
            ..SHIPPED
        }),
        [FACES, OVER_A_BOUND]
    );
    // The first block's four can't be written: that leaves room for the second.
    assert_eq!(
        looks(&Limits {
            faces: 3,
            ..SHIPPED
        }),
        [OVER_A_BOUND, FACES]
    );
    assert_eq!(
        looks(&Limits {
            faces: 1,
            ..SHIPPED
        }),
        [OVER_A_BOUND; 2]
    );
}

#[test]
fn faces_made_for_a_block_that_cant_be_drawn_count_too() {
    let file = |name: &str| format!("assets/minecraft/{name}");
    let model = format!(r#"{{"textures": {{"a": "block/a"}}, "elements": [{FACE}]}}"#);
    let zip = Zip::default()
        .file(
            &file("blockstates/stone.json"),
            br#"{"multipart": [{"apply": {"model": "block/one"}}, {"apply": {"model": "block/gone"}}]}"#,
        )
        .file(
            &file("blockstates/dirt.json"),
            br#"{"variants": {"": {"model": "block/two"}}}"#,
        )
        .file(&file("models/block/one.json"), model.as_bytes())
        .file(&file("models/block/two.json"), model.as_bytes())
        .file(&file("textures/block/a.png"), &png(1, 1, |_, _| [1, 1, 1, 255]));
    let assets = unpack(zip, &SHIPPED).unwrap();
    let looks = |faces| {
        let limits = Limits { faces, ..SHIPPED };
        let pack = assets.pack_within(&["stone", "dirt"], &limits).unwrap();
        let seen = Seen::read(pack.bytes());
        [seen.states[0].look, seen.states[1].look]
    };

    assert_eq!(looks(2), [UNREADABLE, FACES]);
    // The one face made is all there may be: neither the missing model is looked for, nor
    // the second block's made, though not a single face was written.
    assert_eq!(looks(1), [OVER_A_BOUND; 2]);
}

#[test]
fn a_side_that_two_faces_cover_is_hidden_once() {
    let assets = unpack(block(), &SHIPPED).unwrap();

    let seen = Seen::read(assets.pack(&["stone"]).unwrap().bytes());

    // Four faces look up, each over the whole side.
    assert_eq!(seen.faces.len(), 4);
    assert_eq!(seen.states[0].hides, 0b10);
}

#[test]
fn what_one_pack_inflates_is_counted_over_all_its_files() {
    let assets = unpack(block(), &SHIPPED).unwrap();
    let whole: usize = assets.files().iter().map(|(_, _, size, _)| size).sum();

    let enough = Limits {
        inflated: whole,
        ..SHIPPED
    };
    let one_less = Limits {
        inflated: whole - 1,
        ..SHIPPED
    };

    assert_eq!(looks(&enough), [FACES, FACES]);
    // The last file read is the second block's own.
    assert_eq!(looks(&one_less), [FACES, OVER_A_BOUND]);
    assert_eq!(
        looks(&Limits {
            inflated: 0,
            ..SHIPPED
        }),
        [OVER_A_BOUND; 2]
    );
}

#[test]
fn a_pack_has_no_more_states_than_its_bound() {
    let assets = unpack(block(), &SHIPPED).unwrap();
    let limits = Limits {
        states: 2,
        ..SHIPPED
    };

    assert!(assets.pack_within(&["stone"; 2], &limits).is_ok());
    assert_eq!(
        assets.pack_within(&["stone"; 3], &limits).unwrap_err(),
        TooManyStates
    );
}
