//! A flat colour for a block by a word in its name, for a PC with no client jar. Made by hand from
//! what each thing is, every channel a step of 0x20; no texture, list or measured value was used.

/// What no word names: as gray as stone.
pub const GRAY: u32 = 0x808080;

/// The sixteen dyes, as their names say. A dyed block's name starts with its colour ("red" is
/// also inside "weathered" and "powered").
const DYES: &[(u32, &str)] = &[
    (0xe0e0e0, "white_"),
    (0xa0a0a0, "light_gray_"),
    (0x606060, "gray_"),
    (0x202020, "black_"),
    (0x804020, "brown_"),
    (0xc02020, "red_"),
    (0xe08020, "orange_"),
    (0xe0e020, "yellow_"),
    (0x80e020, "lime_"),
    (0x208020, "green_"),
    (0x20a0a0, "cyan_"),
    (0x80c0e0, "light_blue_"),
    (0x2040c0, "blue_"),
    (0x8020c0, "purple_"),
    (0xc020c0, "magenta_"),
    (0xe0a0c0, "pink_"),
];

/// A colour and the words it stands for, parted by spaces. The first line with a word in the name
/// wins, so a stronger word ("mud" of "mud_bricks") stands above a weaker one ("brick").
const WORDS: &[(u32, &str)] = &[
    // Pots, before the plants in them; dark metal, before what a cauldron holds.
    (0xa06040, "potted _pot terracotta"),
    (0x404040, "cauldron hopper anvil spawner vault"),
    // Red as redstone, and what shines or burns.
    (0xc02020, "redstone tnt cinnabar"),
    (
        0xe0c040,
        "glowstone torch lantern candle froglight shroomlight",
    ),
    (0x808080, "dead_"),
    // Plants. The pink and the pale trees come first, for their leaves.
    (0xe0a0c0, "cherry coral"),
    (0xe0e0c0, "pale_"),
    (0x608060, "mossy"),
    (
        0x408020,
        "leaves sapling propagule grass fern vine kelp moss cactus bush azalea dripleaf",
    ),
    (0x408020, "sugar_cane melon carrots potatoes beetroots crop"),
    (
        0x408020,
        "flower dandelion daisy poppy lily allium bluet lilac peony rose blossom pitcher",
    ),
    (0xe0c040, "wheat hay straw honey bee"),
    (0xe08020, "pumpkin lava fire magma resin"),
    // Water, ice, and what is white.
    (0x2060e0, "water bubble"),
    (0xa0c0e0, "ice icicle glass"),
    (
        0xe0e0e0,
        "snow web cake quartz calcite bone skull egg mushroom",
    ),
    // Soil and sand.
    (0x604020, "soul mud"),
    (
        0x806040,
        "dirt podzol mycelium farmland litter dripstone rail",
    ),
    (0xc06020, "red_sand"),
    (0xe0c080, "sand"),
    (0xe0e0a0, "end_ sponge"),
    // Wood, by its kind.
    (0x402000, "dark_oak"),
    (0xc0a060, "oak"),
    (0x604020, "spruce"),
    (0xe0c0a0, "birch poplar"),
    (0xa06040, "jungle"),
    (0xc06020, "acacia"),
    (0x802020, "mangrove"),
    (0xc0c040, "bamboo scaffolding"),
    (0x802040, "crimson"),
    (0x208080, "warped"),
    // Metals, gems and their ores. Copper turns green with age.
    (0x40a080, "oxidized weathered prismarine"),
    (0xc06040, "copper lightning_rod"),
    (0xe0c020, "gold sulfur"),
    (0xc0c0c0, "iron weighted diorite clay"),
    (0x40e0e0, "diamond"),
    (0x20c040, "emerald slime"),
    (0x2040c0, "lapis"),
    (0x8040c0, "amethyst purpur chorus shulker portal"),
    // Stone, the dark kinds first.
    (0x202020, "blackstone obsidian coal dragon ender_ sculk"),
    (0x602020, "nether"),
    (0x404040, "deepslate basalt bedrock tuff"),
    (0xa06060, "granite"),
    (
        GRAY,
        "stone andesite gravel furnace dispenser dropper observer",
    ),
    (0xa04040, "brick"),
    // Things made of wood.
    (
        0xa08040,
        "chest barrel table book lectern ladder composter piston daylight",
    ),
];

pub fn of(block: &str) -> Option<u32> {
    let dye = DYES
        .iter()
        // No dye made red sand.
        .find(|(_, dye)| block.starts_with(dye) && !block.starts_with("red_sand"));
    let word = || {
        WORDS
            .iter()
            .find(|(_, words)| words.split(' ').any(|word| block.contains(word)))
    };
    dye.or_else(word).map(|&(color, _)| color)
}
