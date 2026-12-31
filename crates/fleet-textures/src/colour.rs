//! A plain colour for a block by a word in its name, for a PC without a
//! client jar and for a block that can't be drawn from one.
//!
//! Made by hand from what each thing is, every channel a step of 0x20 (from
//! spike S3): no texture, no list and no measured value of the game's was
//! used.

/// What no word names: as gray as stone.
const GRAY: u32 = 0x80_80_80;

/// The sixteen dyes, as their names say. A dyed block's name starts with
/// its colour ("red" is also inside "weathered" and "powered").
const DYES: [(u32, &str); 16] = [
    (0xe0_e0_e0, "white_"),
    (0xa0_a0_a0, "light_gray_"),
    (0x60_60_60, "gray_"),
    (0x20_20_20, "black_"),
    (0x80_40_20, "brown_"),
    (0xc0_20_20, "red_"),
    (0xe0_80_20, "orange_"),
    (0xe0_e0_20, "yellow_"),
    (0x80_e0_20, "lime_"),
    (0x20_80_20, "green_"),
    (0x20_a0_a0, "cyan_"),
    (0x80_c0_e0, "light_blue_"),
    (0x20_40_c0, "blue_"),
    (0x80_20_c0, "purple_"),
    (0xc0_20_c0, "magenta_"),
    (0xe0_a0_c0, "pink_"),
];

/// A colour and the words it stands for. The first line with a word in the
/// name wins, so a stronger word (`mud` of `mud_bricks`) stands above a
/// weaker one (`brick`).
const WORDS: &[(u32, &str)] = &[
    // Pots, before the plants in them; dark metal, before what a cauldron holds.
    (0xa0_60_40, "potted _pot terracotta"),
    (0x40_40_40, "cauldron hopper anvil spawner vault"),
    // Red as redstone, and what shines or burns.
    (0xc0_20_20, "redstone tnt cinnabar"),
    (
        0xe0_c0_40,
        "glowstone torch lantern candle froglight shroomlight campfire end_rod",
    ),
    (GRAY, "dead_"),
    // Plants. The pink and the pale trees come first, for their leaves.
    (0xe0_a0_c0, "cherry coral petals"),
    (0xe0_e0_c0, "pale_"),
    (0x60_80_60, "mossy"),
    (
        0x40_80_20,
        "leaves sapling propagule grass fern vine kelp moss cactus bush azalea dripleaf lichen \
         sprouts pickle pumpkin_stem sugar_cane melon carrots potatoes beetroots crop cocoa \
         flower dandelion daisy poppy lily allium bluet lilac peony rose blossom pitcher tulip \
         orchid",
    ),
    (0xe0_c0_40, "wheat hay straw honey bee"),
    (0xe0_80_20, "pumpkin lava fire magma resin"),
    // Water, ice, and what is white.
    (0x20_60_e0, "water bubble conduit"),
    (0xa0_c0_e0, "ice icicle glass"),
    (
        0xe0_e0_e0,
        "snow web cake quartz calcite bone skull player_ egg mushroom",
    ),
    // Soil and sand.
    (0x60_40_20, "soul mud"),
    (
        0x80_60_40,
        "dirt podzol mycelium farmland litter dripstone rail hanging_roots",
    ),
    (0xc0_60_20, "red_sand"),
    (0xe0_c0_80, "sand"),
    (0xe0_e0_a0, "end_ sponge"),
    // Wood, by its kind.
    (0x40_20_00, "dark_oak"),
    (0xc0_a0_60, "oak"),
    (0x60_40_20, "spruce"),
    (0xe0_c0_a0, "birch poplar"),
    (0xa0_60_40, "jungle"),
    (0xc0_60_20, "acacia"),
    (0x80_20_20, "mangrove nether_wart"),
    (0xc0_c0_40, "bamboo scaffolding"),
    (0x80_20_40, "crimson"),
    (0x20_80_80, "warped"),
    // Metals, gems and their ores. Copper turns green with age.
    (0x40_a0_80, "oxidized weathered prismarine"),
    (0xc0_60_40, "copper lightning_rod"),
    (0xe0_c0_20, "gold sulfur bell"),
    (0xc0_c0_c0, "iron weighted diorite clay"),
    (0x40_e0_e0, "diamond beacon"),
    (0x20_c0_40, "emerald slime"),
    (0x20_40_c0, "lapis"),
    (
        0x80_40_c0,
        "amethyst purpur chorus shulker portal enchanting",
    ),
    // Stone, the dark kinds first.
    (0x20_20_20, "blackstone obsidian coal dragon ender_ sculk"),
    (0x60_20_20, "nether"),
    (0x40_40_40, "deepslate basalt bedrock tuff"),
    (0xa0_60_60, "granite"),
    (
        GRAY,
        "stone andesite gravel furnace dispenser dropper observer",
    ),
    (0xa0_40_40, "brick"),
    // Things made of wood.
    (
        0xa0_80_40,
        "chest barrel table book lectern ladder composter piston daylight loom jukebox note_block",
    ),
];

/// Blocks whose first word is a colour of their own and no dye.
const UNDYED: [&str; 2] = ["red_sand", "red_nether"];

/// The colour of a block, red first.
pub(crate) fn of(block: &str) -> [u8; 3] {
    let dye = || {
        DYES.iter()
            .find(|(_, dye)| block.starts_with(dye))
            .map(|(colour, _)| *colour)
    };
    let word = || {
        WORDS
            .iter()
            .find(|(_, words)| words.split_whitespace().any(|word| block.contains(word)))
            .map(|(colour, _)| *colour)
    };
    let colour = if UNDYED.iter().any(|name| block.starts_with(name)) {
        word()
    } else {
        dye().or_else(word)
    };
    let [_, red, green, blue] = colour.unwrap_or(GRAY).to_be_bytes();
    [red, green, blue]
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::a_dye("red_wool", [0xc0, 0x20, 0x20])]
    #[case::the_longer_dye("light_blue_concrete", [0x80, 0xc0, 0xe0])]
    #[case::no_dye("red_sandstone", [0xc0, 0x60, 0x20])]
    #[case::no_dye_either("red_nether_bricks", [0x60, 0x20, 0x20])]
    #[case::a_word_inside("weathered_cut_copper", [0x40, 0xa0, 0x80])]
    #[case::the_stronger_word("mud_bricks", [0x60, 0x40, 0x20])]
    #[case::the_kind_of_wood("dark_oak_stairs", [0x40, 0x20, 0x00])]
    #[case::wood("oak_planks", [0xc0, 0xa0, 0x60])]
    #[case::a_pot_before_its_plant("potted_poppy", [0xa0, 0x60, 0x40])]
    #[case::stone("stone", [0x80, 0x80, 0x80])]
    #[case::unheard_of("a_block_of_another_version", [0x80, 0x80, 0x80])]
    fn a_block_has_the_colour_of_what_it_is(#[case] block: &str, #[case] colour: [u8; 3]) {
        assert_eq!(of(block), colour);
    }

    #[test]
    fn wood_whose_name_ends_like_a_plants_stays_wood() {
        assert_eq!(of("crimson_stem"), [0x80, 0x20, 0x40]);
        assert_eq!(of("mangrove_roots"), [0x80, 0x20, 0x20]);
        assert_eq!(of("piston_head"), [0xa0, 0x80, 0x40]);
    }
}
