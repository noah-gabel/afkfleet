//! Throwaway (Plan.md P18.4): what a client jar on this PC gives the live view.
//!
//! `s3-textures <client.jar> <states.json> <out folder>` reads the jar's blockstates, block
//! models and block textures, counts what they cover of the block states in `states.json`
//! (s3-feed's `states`), and writes a pack for the page: `pack.json` and `layers.rgba`.
//!
//! `s3-textures flat <shapes.json> <out folder>` writes such a pack with no jar (flat.rs). The
//! out folder is under the gitignored `target/`: what's in it is Mojang's.

mod colors;
mod flat;
mod models;
mod zip;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;

use models::{DIRS, Models, Quad};
use serde_json::{Value, json};
use zip::Zip;

/// A texture layer's side.
const SIDE: usize = 16;

/// Blocks nothing is drawn for.
const NOTHING: [&str; 7] = [
    "air",
    "cave_air",
    "void_air",
    "barrier",
    "structure_void",
    "light",
    "moving_piston",
];
/// Drawn from its fluid, not from a model.
const FLUIDS: [&str; 3] = ["water", "lava", "bubble_column"];

struct Texture {
    rgba: Vec<u8>,
    /// Pixels fully clear, and pixels neither clear nor opaque.
    clear: usize,
    partly: usize,
}

fn texture(zip: &Zip, name: &str) -> Result<(Texture, (u32, u32)), String> {
    let bytes = zip
        .read(&format!("assets/minecraft/textures/{name}.png"))
        .ok_or("not in the jar")?;
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits {
            bytes: 16 * 1024 * 1024,
        },
    );
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader
        .next_frame(&mut data)
        .map_err(|error| error.to_string())?;
    let samples = info.color_type.samples();
    let (width, height) = (info.width as usize, info.height as usize);
    // The first frame of an animated one: its upper square. A larger one is thinned out.
    let square = width.min(height);
    let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
    let (mut clear, mut partly) = (0, 0);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = ((y * square / SIDE) * width + x * square / SIDE) * samples;
            let pixel = data.get(at..at + samples).ok_or("too short")?;
            let [r, g, b, a] = match *pixel {
                [gray, alpha] => [gray, gray, gray, alpha],
                [r, g, b, a] => [r, g, b, a],
                _ => return Err(format!("{samples} samples a pixel")),
            };
            clear += usize::from(a == 0);
            partly += usize::from(a > 0 && a < 255);
            rgba.extend([r, g, b, a]);
        }
    }
    Ok((
        Texture {
            rgba,
            clear,
            partly,
        },
        (info.width, info.height),
    ))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Nothing,
    Cube,
    Boxes,
    Fluid,
    Code,
    Missing,
}

fn kind(block: &str, quads: &[&Quad]) -> Kind {
    if NOTHING.contains(&block) {
        return Kind::Nothing;
    }
    if FLUIDS.contains(&block) {
        return Kind::Fluid;
    }
    if quads.is_empty() {
        return Kind::Code;
    }
    let sides: BTreeSet<usize> = quads
        .iter()
        .filter(|quad| quad.covers)
        .map(|quad| quad.facing)
        .collect();
    if sides.len() == 6 && quads.iter().all(|quad| quad.covers) {
        Kind::Cube
    } else {
        Kind::Boxes
    }
}

/// A block's name without its colour or wood, to say what a list of names is made of.
fn family(block: &str) -> &str {
    let last = |count: usize| {
        block
            .rmatch_indices('_')
            .nth(count - 1)
            .map_or(block, |(at, _)| &block[at + 1..])
    };
    last(1)
}

fn memory() -> u64 {
    let pid = sysinfo::Pid::from_u32(std::process::id());
    let Ok(mut system) = sysinfo::System::new() else {
        return Default::default();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system
        .process(pid)
        .map_or(0, |process| process.memory() / 1024)
}

#[allow(clippy::too_many_lines, reason = "throwaway")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(jar), Some(states), Some(out)) = (args.next(), args.next(), args.next()) else {
        return Err("s3-textures <client.jar> <states.json> <out folder>".into());
    };
    if jar == "flat" {
        return flat::write(&states, &out);
    }
    // A list of names, or names with how many blocks of each a recorded place has.
    let states: Value = serde_json::from_slice(&std::fs::read(states)?)?;
    let counts: Vec<u64> = states
        .as_object()
        .map(|map| map.values().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    let states: Vec<String> = match states {
        Value::Object(map) => map.into_iter().map(|(name, _)| name).collect(),
        other => serde_json::from_value(other)?,
    };
    let before = memory();
    let start = Instant::now();
    let bytes = std::fs::read(jar)?;
    let read = start.elapsed();
    let zip = Zip::open(bytes).ok_or("not a zip")?;
    let opened = start.elapsed();

    let mut models = Models::new(&zip);
    let mut of_state: Vec<(String, Option<Vec<usize>>)> = Vec::with_capacity(states.len());
    for state in &states {
        let (block, properties) = state.split_once('[').unwrap_or((state, ""));
        let properties: HashMap<&str, &str> = properties
            .trim_end_matches(']')
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .collect();
        of_state.push((block.to_owned(), models.state(block, &properties)));
    }
    let baked = start.elapsed();

    // Only the textures some face names, each its own layer.
    let names: BTreeSet<&str> = models
        .lists
        .iter()
        .flatten()
        .map(|quad| quad.texture.as_str())
        .collect();
    let mut layers: BTreeMap<&str, usize> = BTreeMap::new();
    let mut pixels: Vec<Texture> = Vec::new();
    let mut sizes: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for name in names {
        match texture(&zip, name) {
            Ok((texture, size)) => {
                *sizes.entry(size).or_default() += 1;
                layers.insert(name, pixels.len());
                pixels.push(texture);
            }
            Err(error) => println!("texture {name}: {error}"),
        }
    }
    // The fluids' own, which no model names a face for.
    for name in ["block/water_still", "block/lava_still"] {
        if let Ok((texture, _)) = texture(&zip, name) {
            layers.insert(name, pixels.len());
            pixels.push(texture);
        }
    }
    let decoded = start.elapsed();
    let peak = memory();

    // --- The pack for the page.
    let empty = Vec::new();
    let mut kinds: BTreeMap<Kind, usize> = BTreeMap::new();
    let mut blocks_of: BTreeMap<Kind, BTreeSet<&str>> = BTreeMap::new();
    let (mut occluding, mut tinted, mut waterlogged, mut animated) = (0, 0, 0, 0);
    let mut table = Vec::with_capacity(states.len());
    let moving: BTreeSet<String> = zip
        .names()
        .filter_map(|name| name.strip_suffix(".png.mcmeta"))
        .filter_map(|name| name.strip_prefix("assets/minecraft/textures/"))
        .map(str::to_owned)
        .collect();
    let mut placed: BTreeMap<Kind, u64> = BTreeMap::new();
    for (at, (state, (block, lists))) in states.iter().zip(&of_state).enumerate() {
        let quads: Vec<&Quad> = lists
            .as_ref()
            .unwrap_or(&empty)
            .iter()
            .filter_map(|&list| models.lists.get(list))
            .flatten()
            .collect();
        let kind = if lists.is_none() {
            Kind::Missing
        } else {
            kind(block, &quads)
        };
        *kinds.entry(kind).or_default() += 1;
        *placed.entry(kind).or_default() += counts.get(at).copied().unwrap_or(0);
        blocks_of.entry(kind).or_default().insert(block);
        // A cube whose six sides each have an opaque face hides its neighbours' faces.
        let solid = kind == Kind::Cube
            && (0..DIRS.len()).all(|side| {
                quads.iter().any(|quad| {
                    quad.facing == side
                        && layers
                            .get(quad.texture.as_str())
                            .and_then(|layer| pixels.get(*layer))
                            .is_some_and(|texture| texture.clear + texture.partly == 0)
                })
            });
        occluding += usize::from(solid);
        tinted += usize::from(quads.iter().any(|quad| quad.tinted));
        waterlogged += usize::from(state.contains("waterlogged=true"));
        animated += usize::from(quads.iter().any(|quad| moving.contains(&quad.texture)));
        table.push(json!([lists.as_ref().unwrap_or(&empty), u8::from(solid)]));
    }
    let lists: Vec<Value> = models
        .lists
        .iter()
        .map(|list| {
            Value::Array(
                list.iter()
                    .filter_map(|quad| {
                        let layer = *layers.get(quad.texture.as_str())?;
                        let texture = pixels.get(layer)?;
                        // 0 opaque, 1 cut out, 2 blended.
                        let blend = if texture.partly > 0 {
                            2
                        } else {
                            u8::from(texture.clear > 0)
                        };
                        let mut flat: Vec<f32> = quad.corners.iter().flatten().copied().collect();
                        flat.extend(quad.uvs.iter().flatten());
                        Some(json!([
                            layer,
                            quad.cull.map_or(-1, |cull| cull as i64),
                            quad.facing,
                            u8::from(quad.tinted),
                            blend,
                            flat
                        ]))
                    })
                    .collect(),
            )
        })
        .collect();
    let mut rgba = Vec::with_capacity(pixels.len() * SIDE * SIDE * 4);
    for texture in &pixels {
        rgba.extend(&texture.rgba);
    }
    let pack = serde_json::to_vec(&json!({
        "layers": pixels.len(),
        "water": layers.get("block/water_still"),
        "lava": layers.get("block/lava_still"),
        "states": states.iter().zip(table).map(|(name, row)| (name.clone(), row)).collect::<serde_json::Map<_, _>>(),
        "lists": lists,
    }))?;
    std::fs::create_dir_all(&out)?;
    std::fs::write(format!("{out}/pack.json"), &pack)?;
    std::fs::write(format!("{out}/layers.rgba"), &rgba)?;
    let written = start.elapsed();

    // --- What was found, in numbers and names.
    let total = states.len();
    let share = |count: usize| format!("{count} ({:.1} %)", 100.0 * count as f64 / total as f64);
    println!(
        "jar entries {}, blockstates and models read {:?}",
        zip.len(),
        models.read_counts()
    );
    println!(
        "times: file {read:?}, directory {:?}, states baked {:?}, textures {:?}, pack {:?}, all {written:?}",
        opened - read,
        baked - opened,
        decoded - baked,
        written - decoded
    );
    println!("memory: {before} KiB before, {peak} KiB with the jar, the models and the textures");
    println!(
        "textures: {} layers, {} KiB raw, as one square atlas {} px; sizes {sizes:?}",
        pixels.len(),
        rgba.len() / 1024,
        ((pixels.len() as f64).sqrt().ceil() as usize * SIDE).next_power_of_two()
    );
    println!(
        "pack.json {} KiB, {} lists of quads, {} quads",
        pack.len() / 1024,
        models.lists.len(),
        models.lists.iter().map(Vec::len).sum::<usize>()
    );
    println!(
        "states: {total} of {} blocks",
        of_state
            .iter()
            .map(|(block, _)| block)
            .collect::<BTreeSet<_>>()
            .len()
    );
    for (kind, count) in &kinds {
        println!(
            "  {kind:?}: {}, {} blocks",
            share(*count),
            blocks_of.get(kind).map_or(0, BTreeSet::len)
        );
    }
    let drawn: u64 = placed
        .iter()
        .filter(|(kind, _)| **kind != Kind::Nothing)
        .map(|(_, n)| n)
        .sum();
    for (kind, count) in placed
        .iter()
        .filter(|(kind, _)| drawn > 0 && **kind != Kind::Nothing)
    {
        println!(
            "  of the blocks placed, {kind:?}: {count} ({:.2} %)",
            100.0 * *count as f64 / drawn as f64
        );
    }
    println!("  hiding what's behind them: {}", share(occluding));
    println!("  with a tint: {}", share(tinted));
    println!("  waterlogged: {}", share(waterlogged));
    println!("  with an animated texture: {}", share(animated));
    for kind in [Kind::Code, Kind::Missing, Kind::Boxes] {
        let mut families: BTreeMap<&str, usize> = BTreeMap::new();
        for block in blocks_of.get(&kind).into_iter().flatten() {
            *families.entry(family(block)).or_default() += 1;
        }
        let mut families: Vec<_> = families.into_iter().collect();
        families.sort_by_key(|&(name, count)| (std::cmp::Reverse(count), name));
        println!(
            "{kind:?} by last word: {:?}",
            families.iter().take(60).collect::<Vec<_>>()
        );
    }
    println!("unknown to this reader: {:?}", models.unknown);

    let blocks: BTreeSet<&str> = of_state.iter().map(|(block, _)| block.as_str()).collect();
    let plain: Vec<&&str> = blocks
        .iter()
        .filter(|block| colors::of(block).is_none())
        .collect();
    println!(
        "flat colours by our own words: {} of {} blocks; without one: {plain:?}",
        blocks.len() - plain.len(),
        blocks.len()
    );
    Ok(())
}
