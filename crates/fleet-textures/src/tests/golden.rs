//! The packs in `golden/`, made from the made-up blocks: the page's tests
//! read the same files, so a change of the layout shows on both sides.
//!
//! `AFKFLEET_WRITE_GOLDEN=1 cargo nextest run -p fleet-textures golden`
//! writes them anew. The snapshots beside this file are the same packs as
//! text: read those before either is accepted.

use std::path::Path;

use super::assets;
use super::read::Seen;
use crate::made_up::{STATES, blocks};
use crate::{Counts, Pack};

/// Compares `pack` with its golden file, or writes it when asked to.
fn golden(name: &str, pack: &Pack) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("golden")
        .join(name);
    if std::env::var_os("AFKFLEET_WRITE_GOLDEN").is_some() {
        std::fs::write(&file, pack.bytes()).unwrap();
    }
    let kept = std::fs::read(&file).unwrap();
    assert!(
        kept == pack.bytes(),
        "{name} isn't what the crate writes any more: read this module's text"
    );
}

#[test]
fn the_golden_pack_of_made_up_blocks_is_what_the_crate_writes() {
    let pack = assets(&blocks().build()).pack(&STATES).unwrap();

    insta::assert_snapshot!(Seen::read(pack.bytes()).describe(&STATES));
    golden("made-up-blocks.bin", &pack);
    assert_eq!(
        *pack.counts(),
        Counts {
            nothing: 4,
            faces: 12,
            no_shape: 1,
            unknown: 1,
            unreadable: 1,
            no_name: 1,
            ..Counts::default()
        }
    );
}

#[test]
fn the_golden_pack_without_a_jar_is_what_the_crate_writes() {
    let pack = Pack::without_a_jar(&STATES).unwrap();

    insta::assert_snapshot!(Seen::read(pack.bytes()).describe(&STATES));
    golden("without-a-jar.bin", &pack);
    assert_eq!((pack.counts().nothing, pack.counts().no_jar), (4, 15));
    assert_eq!(pack.clone().into_bytes(), pack.bytes());
}

#[test]
fn blocks_that_look_the_same_share_their_faces() {
    let states = [
        "stone",
        "oak_leaves[distance=1]",
        "oak_leaves[distance=2]",
        "stone",
    ];

    let seen = Seen::read(assets(&blocks().build()).pack(&states).unwrap().bytes());

    assert_eq!(seen.faces.len(), 6 + 1);
    assert_eq!(seen.states[0], seen.states[3]);
    assert_eq!(seen.states[1], seen.states[2]);
    // Both kinds of leaves are one group, and stone is in none.
    assert_eq!((seen.states[0].group, seen.states[1].group), (0, 1));
}

#[test]
fn a_longer_list_keeps_what_a_shorter_one_had() {
    let assets = assets(&blocks().build());
    let whole = Seen::read(assets.pack(&STATES).unwrap().bytes());

    for count in 0..STATES.len() {
        let seen = Seen::read(assets.pack(&STATES[..count]).unwrap().bytes());

        assert_eq!(seen.states, whole.states[..count]);
        assert_eq!(seen.faces, whole.faces[..seen.faces.len()]);
        assert_eq!(seen.pictures, whole.pictures[..seen.pictures.len()]);
    }
}

#[test]
fn an_empty_list_is_an_empty_pack() {
    assert_eq!(Pack::without_a_jar::<&str>(&[]).unwrap().bytes().len(), 64);
}
