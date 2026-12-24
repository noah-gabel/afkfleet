//! The view with no client jar: every state as azalea's outline of it (`s3-feed shapes <file>`),
//! in this spike's own colours. What this writes holds nothing of Mojang's.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde_json::{Value, json};

use crate::models::{DIRS, face_corners, natural};
use crate::{FLUIDS, NOTHING, SIDE, colors};

pub fn write(shapes: &str, out: &str) -> Result<(), Box<dyn std::error::Error>> {
    let shapes: BTreeMap<String, Vec<[f32; 6]>> = serde_json::from_slice(&std::fs::read(shapes)?)?;
    let start = Instant::now();
    let mut layers: BTreeMap<u32, usize> = BTreeMap::new();
    let mut rgba = Vec::new();
    let mut paint = |color: u32, alpha: u8| {
        for y in 0..SIDE {
            for x in 0..SIDE {
                // A darker rim, so that a wall of one block still shows its blocks.
                let rim = x == 0 || y == 0 || x == SIDE - 1 || y == SIDE - 1;
                let part = |shift: u32| {
                    let value = (color >> shift) & 0xff;
                    (if rim { value * 7 / 8 } else { value }) as u8
                };
                rgba.extend([part(16), part(8), part(0), alpha]);
            }
        }
    };
    // Water takes the page's own tint, so its layer is a light gray.
    paint(0xe0_e0e0, 0xb0);
    paint(colors::of("lava").unwrap_or(colors::GRAY), 0xff);
    let mut lists: Vec<Value> = Vec::new();
    // Most states of a block share their form.
    let mut known: BTreeMap<(usize, String), usize> = BTreeMap::new();
    let mut states = serde_json::Map::new();
    let mut gray = 0;
    let (mut blocks, mut plain) = (BTreeSet::new(), BTreeSet::new());
    for (state, boxes) in &shapes {
        let block = state.split('[').next().unwrap_or(state);
        blocks.insert(block);
        if colors::of(block).is_none() {
            plain.insert(block);
        }
        if NOTHING.contains(&block) || FLUIDS.contains(&block) {
            states.insert(state.clone(), json!([[], 0]));
            continue;
        }
        let color = colors::of(block).unwrap_or(colors::GRAY);
        gray += usize::from(colors::of(block).is_none());
        let next = layers.len() + 2;
        let layer = *layers.entry(color).or_insert_with(|| {
            paint(color, 0xff);
            next
        });
        let quads: Vec<Value> = boxes
            .iter()
            .flat_map(|&[x0, y0, z0, x1, y1, z1]| {
                (0..DIRS.len()).map(move |dir| {
                    let corners = face_corners(dir, [x0, y0, z0], [x1, y1, z1]);
                    let at_edge = [
                        y0 == 0.0,
                        y1 == 16.0,
                        z0 == 0.0,
                        z1 == 16.0,
                        x0 == 0.0,
                        x1 == 16.0,
                    ]
                    .get(dir)
                    .copied()
                    .unwrap_or(false);
                    let mut numbers: Vec<f32> = corners.iter().flatten().copied().collect();
                    numbers.extend(corners.iter().flat_map(|&at| natural(dir, at)));
                    json!([
                        layer,
                        if at_edge { dir as i64 } else { -1 },
                        dir,
                        0,
                        0,
                        numbers
                    ])
                })
            })
            .collect();
        let solid = matches!(boxes.as_slice(), [[0.0, 0.0, 0.0, 16.0, 16.0, 16.0]])
            && !block.contains("glass")
            && !block.contains("leaves");
        let list = *known
            .entry((layer, format!("{boxes:?}")))
            .or_insert_with(|| {
                lists.push(Value::Array(quads));
                lists.len() - 1
            });
        states.insert(state.clone(), json!([[list], u8::from(solid)]));
    }
    let pack = serde_json::to_vec(&json!({
        "layers": rgba.len() / (SIDE * SIDE * 4), "water": 0, "lava": 1, "states": states, "lists": lists,
    }))?;
    std::fs::create_dir_all(out)?;
    std::fs::write(format!("{out}/pack.json"), &pack)?;
    std::fs::write(format!("{out}/layers.rgba"), &rgba)?;
    println!(
        "a word reaches {} of {} blocks; without one: {plain:?}",
        blocks.len() - plain.len(),
        blocks.len()
    );
    println!(
        "{} states, {} colours, {gray} states gray, pack.json {} KiB, {:?}",
        shapes.len(),
        layers.len(),
        pack.len() / 1024,
        start.elapsed()
    );
    Ok(())
}
