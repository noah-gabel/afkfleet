//! What the live view's textures are read from (ADR-0077), nearly right: jars
//! of our own blocks with bytes changed, models of any numbers and names as a
//! server writes them, which bytes drawn by chance never are. The body is the
//! fuzz target's (`fleet_fuzz::textures`).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use std::sync::LazyLock;

use fleet_fuzz::textures::textures_jar;
use fleet_textures::made_up::{STATES, Zip, blocks, png};
use proptest::prelude::*;

static JAR: LazyLock<Vec<u8>> = LazyLock::new(|| blocks().build());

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
        textures_jar(&jar);
    }

    #[test]
    fn a_model_of_any_numbers_is_drawn_or_refused(model in nearly_a_model()) {
        let jar = Zip::default()
            .file("assets/minecraft/blockstates/stone.json", br#"{"variants": {"": {"model": "block/a"}}}"#)
            .file("assets/minecraft/models/block/a.json", model.as_bytes())
            .file("assets/minecraft/textures/block/ours_gray.png", &png(1, 1, |_, _| [0; 4]))
            .build();
        textures_jar(&jar);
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
        textures_jar(names.join("\n").as_bytes());
    }
}
