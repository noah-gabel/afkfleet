//! Made-up jars: zips, pictures, and a few blocks of our own, for this
//! crate's tests, the fuzz target's seeds and the desktop app's tests. No
//! production build has this module, and nothing in it is Mojang's.

use std::io::Write as _;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use png::{BitDepth, ColorType, Encoder};

/// Writes a zip as a jar's tool does: every file deflated, its sizes only in
/// the directory.
#[derive(Debug, Default)]
pub struct Zip {
    files: Vec<u8>,
    directory: Vec<u8>,
    count: u16,
}

/// One file for [`Zip::add`], with every part a test may want to be wrong.
#[derive(Debug, Clone)]
pub struct Entry<'a> {
    /// Its name in the directory.
    pub name: &'a str,
    /// The name in the header before the file's bytes.
    pub header_name: &'a str,
    /// The zip format's flags.
    pub flags: u16,
    /// How it's compressed, by the zip format's number.
    pub method: u16,
    /// Its size, inflated.
    pub size: u32,
    /// Its compressed bytes.
    pub packed: Vec<u8>,
}

/// A size as a zip writes it.
fn size_of(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

/// `content` compressed. Writing into memory doesn't fail.
fn deflated(content: &[u8]) -> Vec<u8> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    let written = encoder.write_all(content);
    assert!(written.is_ok(), "memory can be written to");
    encoder.finish().unwrap_or_default()
}

impl<'a> Entry<'a> {
    /// Compressed, as a jar's files are.
    #[must_use]
    pub fn new(name: &'a str, content: &[u8]) -> Self {
        Self {
            name,
            header_name: name,
            flags: 0x808,
            method: 8,
            size: size_of(content),
            packed: deflated(content),
        }
    }

    /// Not compressed.
    #[must_use]
    pub fn stored(name: &'a str, content: &[u8]) -> Self {
        Self {
            method: 0,
            packed: content.to_vec(),
            ..Self::new(name, content)
        }
    }
}

impl Zip {
    /// The same zip with one more file, compressed.
    #[must_use]
    pub fn file(mut self, name: &str, content: &[u8]) -> Self {
        self.add(&Entry::new(name, content));
        self
    }

    /// One more file, as `entry` says.
    pub fn add(&mut self, entry: &Entry<'_>) {
        let header = size_of(&self.files);
        let length = |text: &str| u16::try_from(text.len()).unwrap_or(u16::MAX).to_le_bytes();
        let packed = size_of(&entry.packed).to_le_bytes();

        self.files.extend(b"PK\x03\x04\x14\x00");
        self.files.extend(entry.flags.to_le_bytes());
        self.files.extend(entry.method.to_le_bytes());
        self.files.extend([0; 16]);
        self.files.extend(length(entry.header_name));
        self.files.extend([2, 0]);
        self.files.extend(entry.header_name.as_bytes());
        self.files.extend([7, 7]);
        self.files.extend(&entry.packed);

        self.directory.extend(b"PK\x01\x02\x14\x00\x14\x00");
        self.directory.extend(entry.flags.to_le_bytes());
        self.directory.extend(entry.method.to_le_bytes());
        self.directory.extend([0; 8]);
        self.directory.extend(packed);
        self.directory.extend(entry.size.to_le_bytes());
        self.directory.extend(length(entry.name));
        self.directory.extend([1, 0, 1, 0]);
        self.directory.extend([0; 8]);
        self.directory.extend(header.to_le_bytes());
        self.directory.extend(entry.name.as_bytes());
        self.directory.extend([7, 7]);
        self.count += 1;
    }

    /// The whole zip's bytes.
    #[must_use]
    pub fn build(self) -> Vec<u8> {
        let at = size_of(&self.files).to_le_bytes();
        let size = size_of(&self.directory).to_le_bytes();
        let mut zip = self.files;
        zip.extend(self.directory);
        zip.extend(b"PK\x05\x06\x00\x00\x00\x00");
        zip.extend(self.count.to_le_bytes());
        zip.extend(self.count.to_le_bytes());
        zip.extend(size);
        zip.extend(at);
        zip.extend([0, 0]);
        zip
    }
}

/// A pixel's place as a part of its colour: its lowest byte.
#[must_use]
pub fn byte(number: u32) -> u8 {
    let [lowest, ..] = number.to_le_bytes();
    lowest
}

/// A PNG file with an alpha channel.
#[must_use]
pub fn png(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| pixel(x, y))
        .collect();
    png_of(width, height, ColorType::Rgba, &pixels)
}

/// A PNG file of any kind, eight bits a sample.
///
/// # Panics
/// When `samples` aren't as many as a picture of this size and kind has.
#[must_use]
pub fn png_of(width: u32, height: u32, kind: ColorType, samples: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = Encoder::new(&mut file, width, height);
    encoder.set_color(kind);
    encoder.set_depth(BitDepth::Eight);
    let written = encoder.write_header().and_then(|mut writer| {
        writer.write_image_data(samples)?;
        writer.finish()
    });
    assert!(written.is_ok(), "a picture of this size and kind");
    file
}

/// A picture of one colour with a darker first pixel, so that one sees which
/// way it lies.
fn plain(colour: [u8; 4]) -> Vec<u8> {
    let [red, green, blue, alpha] = colour;
    png(16, 16, |x, y| {
        if (x, y) == (0, 0) {
            [red / 2, green / 2, blue / 2, alpha]
        } else {
            colour
        }
    })
}

/// Our own blocks, in the game's file format: every shape and rule the
/// reader knows, once. They stand under names of real blocks, since what's
/// tinted goes by the name, but no measure and no pixel is the game's.
#[must_use]
pub fn blocks() -> Zip {
    let mut zip = Zip::default()
        .file("META-INF/MANIFEST.MF", b"made up")
        .file("assets/minecraft/textures/item/not_kept.png", b"no picture");
    for (name, json) in BLOCKSTATES {
        let name = format!("assets/minecraft/blockstates/{name}.json");
        zip = zip.file(&name, json.as_bytes());
    }
    for (name, json) in MODELS {
        let name = format!("assets/minecraft/models/block/{name}.json");
        zip = zip.file(&name, json.as_bytes());
    }
    let pictures = [
        ("ours_gray", plain([130, 130, 130, 255])),
        ("ours_bark", plain([90, 60, 30, 255])),
        ("ours_rings", plain([180, 140, 90, 255])),
        ("ours_top", plain([200, 200, 200, 255])),
        (
            "ours_fringe",
            png(16, 16, |_, y| [200, 200, 200, if y < 4 { 255 } else { 0 }]),
        ),
        (
            "ours_flower",
            png(16, 16, |x, y| {
                [220, 30, 30, if x == 8 || y < 6 { 255 } else { 0 }]
            }),
        ),
        (
            "ours_pane",
            png(16, 16, |x, _| [200, 220, 255, if x == 0 { 255 } else { 0 }]),
        ),
        // Two frames, the second one black.
        (
            "water_still",
            png(
                16,
                32,
                |_, y| if y < 16 { [170, 170, 170, 180] } else { [0; 4] },
            ),
        ),
        ("lava_still", png(32, 32, |x, _| [220, 100, byte(x), 255])),
    ];
    for (name, picture) in pictures {
        let name = format!("assets/minecraft/textures/block/{name}.png");
        zip = zip.file(&name, &picture);
    }
    zip
}

/// The block states the packs in `golden/` are of.
pub const STATES: [&str; 20] = [
    "minecraft:air",
    "minecraft:stone",
    "minecraft:oak_log[axis=x]",
    "minecraft:oak_log[axis=y]",
    "minecraft:grass_block[snowy=false]",
    "minecraft:oak_stairs[facing=east,half=bottom]",
    "minecraft:oak_stairs[facing=south,half=bottom]",
    "minecraft:oak_fence[east=false,north=true,south=false,waterlogged=false,west=true]",
    "minecraft:poppy",
    "minecraft:glass",
    "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]",
    "minecraft:oak_leaves[distance=2,persistent=false,waterlogged=false]",
    "minecraft:oak_slab[type=bottom,waterlogged=true]",
    "minecraft:water[level=0]",
    "minecraft:water[level=3]",
    "minecraft:lava[level=0]",
    "minecraft:chest[facing=north]",
    "minecraft:heavy_core",
    "minecraft:bell",
    "no name at all",
];

const BLOCKSTATES: [(&str, &str); 12] = [
    (
        "stone",
        r#"{"variants": {"": [{"model": "minecraft:block/ours_stone"}, {"model": "block/ours_stone", "y": 180}]}}"#,
    ),
    (
        "oak_log",
        r#"{"variants": {
        "axis=x": {"model": "minecraft:block/ours_log", "x": 90, "y": 90},
        "axis=y": {"model": "minecraft:block/ours_log"}}}"#,
    ),
    (
        "grass_block",
        r#"{"variants": {
        "snowy=false": {"model": "minecraft:block/ours_grass"},
        "snowy=true": {"model": "minecraft:block/ours_stone"}}}"#,
    ),
    (
        "oak_stairs",
        r#"{"variants": {
        "facing=east": {"model": "minecraft:block/ours_stairs"},
        "facing=south": {"model": "minecraft:block/ours_stairs", "y": 90, "uvlock": true}}}"#,
    ),
    (
        "oak_fence",
        r#"{"multipart": [
        {"apply": {"model": "minecraft:block/ours_post"}},
        {"when": {"north": "true"}, "apply": {"model": "minecraft:block/ours_rail", "uvlock": true}},
        {"when": {"OR": [{"east": "true"}, {"south": "true"}]}, "apply": {"model": "minecraft:block/ours_stone"}},
        {"when": {"AND": [{"west": "true|tall"}, {"east": "false"}]},
         "apply": {"model": "minecraft:block/ours_rail", "y": 270, "uvlock": true}}]}"#,
    ),
    (
        "poppy",
        r#"{"variants": {"": {"model": "minecraft:block/ours_flower"}}}"#,
    ),
    (
        "glass",
        r#"{"variants": {"": {"model": "minecraft:block/ours_glass"}}}"#,
    ),
    (
        "oak_leaves",
        r#"{"variants": {"": {"model": "minecraft:block/ours_leaves"}}}"#,
    ),
    (
        "oak_slab",
        r#"{"variants": {"type=bottom": {"model": "minecraft:block/ours_slab"}}}"#,
    ),
    (
        "water",
        r#"{"variants": {"": {"model": "minecraft:block/ours_nothing"}}}"#,
    ),
    (
        "chest",
        r#"{"variants": {"": {"model": "minecraft:block/ours_nothing"}}}"#,
    ),
    (
        "bell",
        r#"{"variants": {"": {"model": "minecraft:block/ours_broken"}}}"#,
    ),
];

const CUBE: &str = r##"{"textures": {"particle": "#down"}, "elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
    "down": {"texture": "#down", "cullface": "down"}, "up": {"texture": "#up", "cullface": "up"},
    "north": {"texture": "#side", "cullface": "north"}, "south": {"texture": "#side", "cullface": "south"},
    "west": {"texture": "#side", "cullface": "west"}, "east": {"texture": "#side", "cullface": "east"}}}]}"##;

const MODELS: [(&str, &str); 14] = [
    ("ours_cube", CUBE),
    (
        "ours_all",
        r##"{"parent": "block/ours_cube", "textures": {"down": "#all", "up": "#all", "side": "#all"}}"##,
    ),
    (
        "ours_stone",
        r#"{"parent": "minecraft:block/ours_all", "textures": {"all": "minecraft:block/ours_gray"}}"#,
    ),
    (
        "ours_log",
        r##"{"parent": "block/ours_cube", "textures": {
        "down": "#end", "up": "#end", "end": "block/ours_rings", "side": "block/ours_bark"}}"##,
    ),
    (
        "ours_grass",
        r##"{"textures": {"dirt": "block/ours_bark", "top": "block/ours_top", "fringe": "block/ours_fringe"},
        "elements": [
          {"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
            "down": {"texture": "#dirt", "cullface": "down"},
            "up": {"texture": "#top", "cullface": "up", "tintindex": 0},
            "north": {"texture": "#dirt", "cullface": "north"}, "south": {"texture": "#dirt", "cullface": "south"},
            "west": {"texture": "#dirt", "cullface": "west"}, "east": {"texture": "#dirt", "cullface": "east"}}},
          {"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
            "north": {"texture": "#fringe", "cullface": "north", "tintindex": 0}}}]}"##,
    ),
    (
        "ours_stairs",
        r##"{"textures": {"all": "block/ours_rings"}, "elements": [
          {"from": [0, 0, 0], "to": [16, 6, 16], "faces": {
            "down": {"texture": "#all", "cullface": "down"}, "up": {"texture": "#all"},
            "east": {"texture": "#all", "uv": [0, 10, 16, 16], "cullface": "east"}}},
          {"from": [10, 6, 0], "to": [16, 16, 16], "faces": {
            "up": {"texture": "#all", "cullface": "up"}, "west": {"texture": "#all", "uv": [0, 1, 16, 11]}}}]}"##,
    ),
    (
        "ours_post",
        r##"{"textures": {"all": "block/ours_rings"}, "elements": [
          {"from": [5, 0, 5], "to": [11, 16, 11], "faces": {
            "up": {"texture": "#all", "cullface": "up"}, "north": {"texture": "#all"}}}]}"##,
    ),
    (
        "ours_rail",
        r##"{"textures": {"all": "block/ours_rings"}, "elements": [
          {"from": [6, 9, 0], "to": [10, 14, 5], "faces": {
            "up": {"texture": "#all"}, "north": {"texture": "#all", "cullface": "north"}, "west": {"texture": "#all"}}}]}"##,
    ),
    (
        "ours_flower",
        r##"{"textures": {"cross": "block/ours_flower"}, "elements": [
          {"from": [2.2, 0, 8], "to": [13.8, 13, 8],
           "rotation": {"origin": [8, 8, 8], "axis": "y", "angle": 45, "rescale": true},
           "shade_direction_override": "up",
           "faces": {"north": {"uv": [0, 0, 16, 16], "texture": "#cross"}, "south": {"uv": [0, 0, 16, 16], "texture": "#cross"}}}]}"##,
    ),
    (
        "ours_glass",
        r#"{"parent": "block/ours_all", "textures": {
        "all": {"sprite": "minecraft:block/ours_pane", "force_translucent": true}}}"#,
    ),
    (
        "ours_leaves",
        r##"{"textures": {"all": "block/ours_fringe"}, "elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
        "up": {"texture": "#all", "cullface": "up", "tintindex": 0}}}]}"##,
    ),
    (
        "ours_slab",
        r##"{"textures": {"all": "block/ours_rings"}, "elements": [{"from": [0, 0, 0], "to": [16, 7, 16], "faces": {
        "down": {"texture": "#all", "cullface": "down"}, "up": {"texture": "#all"}}}]}"##,
    ),
    (
        "ours_nothing",
        r#"{"textures": {"particle": "block/ours_gray"}}"#,
    ),
    (
        "ours_broken",
        r#"{"parent": "block/ours_all", "textures": {"all": "block/not_in_the_jar"}}"#,
    ),
];
