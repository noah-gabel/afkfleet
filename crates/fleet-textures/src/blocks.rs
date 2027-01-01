//! What a block is, by its name: what the jar's models leave to the game's
//! own code. None of that code is here; these are plain facts about blocks,
//! as anyone sees them in the game, simplified to what the live view shows.

use crate::name::StateName;

/// What a block's tinted faces are coloured with. Its number is its place
/// among the pack's colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Tint {
    /// As the picture is.
    None = 0,
    Grass = 1,
    Leaves = 2,
    Water = 3,
    Redstone = 4,
    DryLeaves = 5,
}

/// What stands in a block, beside or in place of its faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Fluid {
    Water = 1,
    Lava = 2,
}

/// How full a block is of a fluid that comes from a source: 8 of 9 parts.
const FULL: u8 = 8;

/// Blocks nobody sees. `moving_piston` stands for a block on its way, which
/// is missing until it arrives (spike S3).
pub(crate) fn is_unseen(block: &str) -> bool {
    matches!(
        block,
        "air" | "cave_air" | "void_air" | "barrier" | "structure_void" | "light" | "moving_piston"
    )
}

/// Whether a block is nothing but its fluid.
pub(crate) fn is_fluid(block: &str) -> bool {
    matches!(block, "water" | "lava" | "bubble_column")
}

/// The fluid in a block, and how high it stands, in ninths of the block.
pub(crate) fn fluid(state: &StateName<'_>) -> Option<(Fluid, u8)> {
    let flowing = |fluid| {
        // 0 is a source, 1 to 7 get lower, and from 8 on it falls.
        let level = state
            .property("level")
            .and_then(|level| level.parse::<u8>().ok())
            .filter(|level| (1..FULL).contains(level));
        Some((fluid, level.map_or(FULL, |level| FULL - level)))
    };
    match state.block {
        "water" => flowing(Fluid::Water),
        "lava" => flowing(Fluid::Lava),
        "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" => {
            Some((Fluid::Water, FULL))
        }
        _ => (state.property("waterlogged") == Some("true")).then_some((Fluid::Water, FULL)),
    }
}

/// The colour of a block's tinted faces.
///
/// A model only marks a face as one the game may colour. Which blocks it
/// colours is in its code: cherry leaves, bamboo and a cauldron of lava
/// have marked faces and stay as their pictures are. So a block that isn't
/// named here isn't tinted.
pub(crate) fn tint(block: &str) -> Tint {
    match block {
        "grass_block"
        | "short_grass"
        | "tall_grass"
        | "fern"
        | "large_fern"
        | "potted_fern"
        | "bush"
        | "sugar_cane"
        | "pink_petals"
        | "wildflowers"
        | "melon_stem"
        | "attached_melon_stem"
        | "pumpkin_stem"
        | "attached_pumpkin_stem" => Tint::Grass,
        "oak_leaves" | "spruce_leaves" | "birch_leaves" | "jungle_leaves" | "acacia_leaves"
        | "dark_oak_leaves" | "mangrove_leaves" | "vine" | "lily_pad" => Tint::Leaves,
        "water_cauldron" => Tint::Water,
        "redstone_wire" => Tint::Redstone,
        "leaf_litter" => Tint::DryLeaves,
        _ => Tint::None,
    }
}

/// Whether two of this block next to each other show no side between them,
/// though one can see through both: glass, leaves, ice, bars.
pub(crate) fn hides_its_own(block: &str) -> bool {
    matches!(block, "ice" | "frosted_ice" | "slime_block" | "honey_block")
        || ["glass", "leaves", "grate", "_bars"]
            .iter()
            .any(|word| block.contains(word))
}

/// Whether one can see through a block that fills its whole place, so that
/// its outline alone doesn't hide what's behind it.
pub(crate) fn is_see_through(block: &str) -> bool {
    hides_its_own(block) || block.contains("spawner") || block == "vault"
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::limits::Limits;

    #[rstest]
    #[case::a_source("water[level=0]", Some((Fluid::Water, 8)))]
    #[case::one_away("water[level=1]", Some((Fluid::Water, 7)))]
    #[case::the_last("lava[level=7]", Some((Fluid::Lava, 1)))]
    #[case::falling("water[level=8]", Some((Fluid::Water, 8)))]
    #[case::no_level("lava", Some((Fluid::Lava, 8)))]
    #[case::no_number("water[level=high]", Some((Fluid::Water, 8)))]
    #[case::in_a_block("oak_slab[waterlogged=true]", Some((Fluid::Water, 8)))]
    #[case::out_of_it("oak_slab[waterlogged=false]", None)]
    #[case::always_in_water("kelp[age=3]", Some((Fluid::Water, 8)))]
    #[case::dry("stone", None)]
    fn a_state_holds_its_fluid(#[case] name: &str, #[case] expected: Option<(Fluid, u8)>) {
        assert_eq!(
            fluid(&StateName::parse(name, &Limits::SHIPPED).unwrap()),
            expected
        );
    }

    #[test]
    fn a_block_whose_marked_faces_the_game_leaves_alone_has_no_tint() {
        for block in ["cherry_leaves", "bamboo", "lava_cauldron", "stonecutter"] {
            assert_eq!(tint(block), Tint::None, "{block}");
        }
    }

    #[rstest]
    #[case("grass_block", Tint::Grass)]
    #[case("oak_leaves", Tint::Leaves)]
    #[case("water_cauldron", Tint::Water)]
    #[case("redstone_wire", Tint::Redstone)]
    #[case("leaf_litter", Tint::DryLeaves)]
    fn a_block_the_game_colours_has_its_tint(#[case] block: &str, #[case] expected: Tint) {
        assert_eq!(tint(block), expected);
    }

    #[test]
    fn glass_and_leaves_hide_their_own_and_nothing_else() {
        for block in [
            "glass",
            "red_stained_glass_pane",
            "oak_leaves",
            "ice",
            "iron_bars",
        ] {
            assert!(hides_its_own(block), "{block}");
            assert!(is_see_through(block), "{block}");
        }
        // There is ice one can't see through, too.
        for block in ["packed_ice", "blue_ice", "stone"] {
            assert!(!hides_its_own(block), "{block}");
        }
        assert!(!hides_its_own("spawner"));
        assert!(is_see_through("trial_spawner"));
    }
}
