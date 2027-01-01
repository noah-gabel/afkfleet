//! What holds for any bytes and any names. The two bodies take plain bytes,
//! so a fuzz target can run the same ones.

use std::sync::LazyLock;

use proptest::prelude::*;

use super::made_up::{STATES, assets, blocks};
use super::read::Seen;
use crate::{Assets, JarIdentity, Pack};

/// Any bytes as a jar that passed its check: they're read or refused, and
/// what's read gives a whole pack, from the jar and from what's stored of it.
fn any_jar(bytes: &[u8]) {
    let identity = JarIdentity::made_up(bytes);
    let Ok(assets) = identity.check(bytes).unwrap().unpack() else {
        return;
    };
    let pack = assets.pack(&STATES).unwrap();
    assert_eq!(Seen::read(pack.bytes()).states.len(), STATES.len());
    let stored = identity.open_cache(&assets.to_cache()[..]).unwrap();
    assert_eq!(stored.pack(&STATES).unwrap(), pack);
}

/// Any names: each has its record, and the pack is whole.
fn any_names(assets: &Assets, names: &[String]) {
    for pack in [assets.pack(names), Pack::without_a_jar(names)] {
        let pack = pack.unwrap();
        assert_eq!(Seen::read(pack.bytes()).states.len(), names.len());
    }
}

static JAR: LazyLock<Vec<u8>> = LazyLock::new(|| blocks().build());
static ASSETS: LazyLock<Assets> = LazyLock::new(|| assets(&JAR));

/// A made-up file for one of our blocks: JSON that is nearly a model.
fn nearly_a_model() -> impl Strategy<Value = String> {
    let number = prop_oneof![
        (-20..40_i32).prop_map(|n| n.to_string()),
        Just("1e300".to_owned()),
        Just("-0.0001".to_owned()),
        (-20.0..40.0_f64).prop_map(|n| n.to_string()),
    ];
    let numbers = proptest::collection::vec(number, 16);
    let angle = prop_oneof![Just(0), Just(90), Just(180), Just(45), Just(-270)];
    (numbers, angle, any::<bool>(), 0..3_u8).prop_map(|(n, angle, rescale, axes)| {
        let turned = match axes {
            0 => format!(r#""axis": "y", "angle": {}"#, n[9]),
            1 => format!(r#""x": {}, "z": {}"#, n[9], n[10]),
            _ => format!(r#""x": 0, "y": {}"#, n[9]),
        };
        format!(
            r##"{{"textures": {{"a": "block/ours_gray"}}, "elements": [{{
                "from": [{}, {}, {}], "to": [{}, {}, {}],
                "rotation": {{"origin": [{}, {}, {}], {turned}, "rescale": {rescale}}},
                "faces": {{"up": {{"texture": "#a", "rotation": {angle}, "uv": [{}, {}, {}, {}]}},
                           "west": {{"texture": "#a", "cullface": "down"}}}}}}]}}"##,
            n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[11], n[12], n[13], n[14],
        )
    })
}

proptest! {
    #[test]
    fn any_bytes_are_read_or_refused(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        any_jar(&bytes);
    }

    #[test]
    fn a_jar_with_changed_bytes_is_read_or_refused(
        changes in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..8),
        // Most of the bytes a change could matter in are in the directory, at the end.
        last in any::<bool>(),
    ) {
        let mut jar = JAR.clone();
        let from = if last { jar.len() - 400 } else { 0 };
        for (at, value) in changes {
            let length = jar.len() - from;
            jar[from + at.index(length)] = value;
        }
        any_jar(&jar);
    }

    #[test]
    fn a_model_of_any_numbers_is_drawn_or_refused(model in nearly_a_model()) {
        let jar = super::made_up::Zip::default()
            .file("assets/minecraft/blockstates/stone.json", br#"{"variants": {"": {"model": "block/a"}}}"#)
            .file("assets/minecraft/models/block/a.json", model.as_bytes())
            .file("assets/minecraft/textures/block/ours_gray.png", &super::made_up::png(1, 1, |_, _| [0; 4]))
            .build();
        any_jar(&jar);
    }

    #[test]
    fn any_names_have_their_records(
        names in proptest::collection::vec(
            prop_oneof![
                any::<String>(),
                "(minecraft:)?[a-z_]{1,12}(\\[[a-z]{1,4}=[a-z0-9]{1,4}\\])?",
                proptest::sample::select(STATES.to_vec()).prop_map(str::to_owned),
                "(water|lava|oak_leaves|glass)\\[(level|waterlogged)=(true|[0-9]{1,3})\\]",
            ],
            0..20,
        ),
    ) {
        any_names(&ASSETS, &names);
    }
}
