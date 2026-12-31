//! Every bound met exactly, and passed by one. A picture's two are beside
//! its decoder, a state's name's beside its reader.

use rstest::rstest;

use super::made_up::{Zip, byte, png};
use super::read::Seen;
use crate::blockstate::Blockstate;
use crate::limits::Limits;
use crate::model::Model;
use crate::pack::TooManyStates;
use crate::zip::{Fault, ZipError};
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
#[case::models_turned(Limits { turned: 2, ..SHIPPED }, Limits { turned: 1, ..SHIPPED }, FACES)]
#[case::a_name_in_a_file(Limits { name: 12, ..SHIPPED }, Limits { name: 11, ..SHIPPED }, OVER_A_BOUND)]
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
fn faces_of_a_model_that_cant_be_drawn_count_too() {
    let file = |name: &str| format!("assets/minecraft/{name}");
    // Of its two faces the last one has no picture.
    let missing = FACE.replace("#a", "#b");
    let broken = format!(r#"{{"textures": {{"a": "block/a"}}, "elements": [{FACE}, {missing}]}}"#);
    let whole = broken.replace("#b", "#a");
    let zip = Zip::default()
        .file(
            &file("blockstates/stone.json"),
            br#"{"variants": {"": {"model": "block/broken"}}}"#,
        )
        .file(
            &file("blockstates/dirt.json"),
            br#"{"variants": {"": {"model": "block/whole"}}}"#,
        )
        .file(&file("models/block/broken.json"), broken.as_bytes())
        .file(&file("models/block/whole.json"), whole.as_bytes())
        .file(
            &file("textures/block/a.png"),
            &png(1, 1, |_, _| [1, 1, 1, 255]),
        );
    let assets = unpack(zip, &SHIPPED).unwrap();
    let looks = |faces| {
        let limits = Limits { faces, ..SHIPPED };
        let pack = assets.pack_within(&["stone", "dirt"], &limits).unwrap();
        let seen = Seen::read(pack.bytes());
        [seen.states[0].look, seen.states[1].look]
    };

    assert_eq!(looks(4), [UNREADABLE, FACES]);
    assert_eq!(looks(3), [UNREADABLE, OVER_A_BOUND]);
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
    let files: usize = assets.files().iter().map(|(_, _, size, _)| size).sum();
    // Two pictures of one pixel, four bytes each.
    let whole = files + 2 * 4;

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

/// The memory a file takes up once it's parsed.
fn kept(name: &str, json: &[u8]) -> usize {
    let mut room = usize::MAX;
    if name.starts_with("blockstates/") {
        Blockstate::read(json, &SHIPPED, &mut room).unwrap();
    } else {
        Model::read(json, &SHIPPED, &mut room).unwrap();
    }
    usize::MAX - room
}

#[test]
fn what_one_pack_keeps_is_counted_over_all_its_files() {
    let assets = unpack(block(), &SHIPPED).unwrap();
    let whole: usize = assets
        .files()
        .iter()
        .filter(|(name, ..)| !name.starts_with("textures/"))
        .map(|(name, ..)| {
            let json = assets.files().content(name, &mut { usize::MAX });
            kept(name, &json.unwrap().unwrap())
        })
        .sum();
    let looks = |kept| looks(&Limits { kept, ..SHIPPED });

    assert_eq!(looks(whole), [FACES, FACES]);
    // The last file parsed is the second block's own.
    assert_eq!(looks(whole - 1), [FACES, OVER_A_BOUND]);
    assert_eq!(looks(0), [OVER_A_BOUND; 2]);
}

/// How many conditions a block has: each value of a property, and each list
/// with what's in it. Then the bound is met, and passed by one.
#[rstest]
#[case::properties_of_variants(
    r#"{"variants": {"a=b,c=d": {"model": "m"}, "a=e": {"model": "m"}}}"#,
    3
)]
#[case::a_property_of_a_case(
    r#"{"multipart": [{"when": {"a": "b"}, "apply": {"model": "m"}}, {"apply": {"model": "m"}}]}"#,
    2
)]
#[case::the_values_it_may_have(
    r#"{"multipart": [{"when": {"a": "b|c|d"}, "apply": {"model": "m"}}]}"#,
    4
)]
#[case::an_empty_condition(r#"{"multipart": [{"when": {}, "apply": {"model": "m"}}]}"#, 1)]
#[case::one_of_a_list(
    r#"{"multipart": [{"when": {"OR": [{"a": "b"}, {}]}, "apply": {"model": "m"}}]}"#,
    4
)]
#[case::all_of_a_list_in_a_list(
    r#"{"multipart": [{"when": {"AND": [{"OR": []}, {"a": "b"}]}, "apply": {"model": "m"}}]}"#,
    4
)]
fn a_blocks_conditions_are_counted_over_all_its_cases(
    #[case] json: &str,
    #[case] conditions: usize,
) {
    let read = |conditions| {
        let limits = Limits {
            conditions,
            ..SHIPPED
        };
        Blockstate::read(json.as_bytes(), &limits, &mut { usize::MAX }).map(|_| ())
    };

    assert_eq!(read(conditions), Ok(()));
    assert_eq!(read(conditions - 1), Err(Fault::OverABound));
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

/// JSON as large as a kept file may be: `one` again and again.
fn as_large_as_may_be(head: &str, one: impl Fn(usize) -> String, tail: &str) -> String {
    let room = SHIPPED.file - head.len() - tail.len();
    let mut json = head.to_owned();
    for number in 0.. {
        let next = one(number);
        if json.len() + next.len() + 1 > head.len() + room {
            break;
        }
        if number > 0 {
            json.push(',');
        }
        json.push_str(&next);
    }
    json + tail
}

/// How each of these blocks is drawn within the shipped bounds, from their
/// files and one model of one face.
fn drawn(blocks: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = Zip::default()
        .file(
            "assets/minecraft/models/block/one.json",
            format!(r#"{{"textures": {{"a": "block/a"}}, "elements": [{FACE}]}}"#).as_bytes(),
        )
        .file(
            "assets/minecraft/textures/block/a.png",
            &png(1, 1, |_, _| [1, 1, 1, 255]),
        );
    for (name, json) in blocks {
        let name = format!("assets/minecraft/blockstates/{name}.json");
        zip = zip.file(&name, json.as_bytes());
    }
    let states: Vec<_> = blocks.iter().map(|(name, _)| *name).collect();
    let pack = unpack(zip, &SHIPPED).unwrap().pack(&states).unwrap();
    let seen = Seen::read(pack.bytes());
    seen.states.iter().map(|state| state.look).collect()
}

/// A block that is always drawn, with one case more, whose condition begins
/// and ends like this and has `one` as often as fits into a file.
fn with_a_case(when: [&str; 2], one: impl Fn(usize) -> String) -> String {
    let apply = r#"{"apply": {"model": "block/one"}}"#;
    as_large_as_may_be(
        &format!(r#"{{"multipart": [{apply}, {{"when": {}"#, when[0]),
        one,
        &format!(r#"{}, "apply": {{"model": "block/one"}}}}]}}"#, when[1]),
    )
}

const ANY_OF: [&str; 2] = [r#"{"OR": ["#, "]}"];
const ALL_OF: [&str; 2] = [r#"{"AND": ["#, "]}"];

/// One case, or one variant, that asks for as much as fits into a file: it
/// would be kept in memory many times its size, and walked over again for
/// each of a block's states.
#[rstest]
#[case::a_list_of_conditions(with_a_case(ANY_OF, |_| r#"{"a":""}"#.to_owned()))]
#[case::a_list_of_empty_conditions(with_a_case(ALL_OF, |_| "{}".to_owned()))]
#[case::the_properties_of_a_condition(with_a_case(["{", "}"], |number| format!(r#""a{number}":"""#)))]
#[case::the_values_of_a_property(with_a_case(
    [r#"{"a": ""#, r#""}"#],
    |number| if number == 0 { "x|".repeat(32_000) } else { " ".repeat(SHIPPED.file) },
))]
#[case::the_properties_of_a_variant(format!(
    r#"{{"variants": {{"": {{"model": "block/one"}}, "{}": {{"model": "block/one"}}}}}}"#,
    "a=b,".repeat(16_000),
))]
fn a_block_whose_conditions_fill_a_file_is_an_outline(#[case] json: String) {
    let small = r#"{"variants": {"": {"model": "block/one"}}}"#;

    assert_eq!(
        drawn(&[("stone", &json), ("dirt", small)]),
        [OVER_A_BOUND, FACES]
    );
}

/// Models whose names of textures fill their files, more of them than one
/// pack may keep.
#[test]
fn models_whose_names_of_textures_fill_their_files_arent_all_kept() {
    const MODELS: usize = 128;
    let model = as_large_as_may_be(
        r#"{"textures": {"#,
        |number| format!(r#""{number:x}":"""#),
        &format!(r#","a": "block/a"}}, "elements": [{FACE}]}}"#),
    );
    let mut zip = Zip::default().file(
        "assets/minecraft/textures/block/a.png",
        &png(1, 1, |_, _| [1, 1, 1, 255]),
    );
    let states: Vec<_> = (0..MODELS)
        .map(|number| format!("block_{number}"))
        .collect();
    for name in &states {
        let block = format!(r#"{{"variants": {{"": {{"model": "block/{name}"}}}}}}"#);
        zip = zip
            .file(
                &format!("assets/minecraft/blockstates/{name}.json"),
                block.as_bytes(),
            )
            .file(
                &format!("assets/minecraft/models/block/{name}.json"),
                model.as_bytes(),
            );
    }

    let pack = unpack(zip, &SHIPPED).unwrap().pack(&states).unwrap();

    let counts = pack.counts();
    assert!(counts.faces > 0 && counts.over_a_bound > 0, "{counts:?}");
    assert_eq!(counts.faces + counts.over_a_bound, MODELS);
}
