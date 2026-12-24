//! The live view's own form of a world: what travels instead of the server's packets.
//!
//! A message is a kind, the names of the block states it uses for the first time in this
//! stream, and the sections. A state is an index into those names, so the app needs no table of
//! Minecraft's state numbers, which change with every version.

use std::collections::HashMap;
use std::io::Write as _;

use azalea::block::BlockState;
use azalea::world::Section;
use azalea::world::palette::Palette;

pub const BLOCKS: usize = 4096;

pub fn var(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn deflate(bytes: &[u8], level: u32) -> Vec<u8> {
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(level));
    encoder.write_all(bytes).expect("a Vec takes every byte");
    encoder.finish().expect("a Vec takes every byte")
}

/// A state's name with its properties in the alphabet's order, as vanilla writes them.
pub fn state_name(state: BlockState) -> String {
    let block = state.to_trait();
    let mut properties: Vec<_> = block.property_map().into_iter().collect();
    if properties.is_empty() {
        return block.id().to_owned();
    }
    properties.sort_unstable();
    let list: Vec<_> = properties
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    format!("{}[{}]", block.id(), list.join(","))
}

/// Which states a stream has named so far, and the names the next message must carry.
#[derive(Default)]
pub struct Names {
    known: HashMap<u16, u32>,
    fresh: Vec<String>,
}

impl Names {
    pub fn index(&mut self, state: BlockState) -> u32 {
        let next = self.known.len() as u32;
        *self.known.entry(state.id()).or_insert_with(|| {
            self.fresh.push(state_name(state));
            next
        })
    }

    /// The index of `hidden`: a block no eye can reach.
    fn hidden(&mut self) -> u32 {
        let next = self.known.len() as u32;
        *self.known.entry(u16::MAX).or_insert_with(|| {
            self.fresh.push("hidden".to_owned());
            next
        })
    }

    pub fn len(&self) -> usize {
        self.known.len()
    }

    /// The names since the last call, written in front of `body`.
    pub fn message(&mut self, kind: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![kind];
        var(&mut out, self.fresh.len() as u32);
        for name in self.fresh.drain(..) {
            var(&mut out, name.len() as u32);
            out.extend(name.as_bytes());
        }
        out.extend(body);
        out
    }
}

/// Which states hide what's behind them: a whole cube that nothing shines through. (The jar's
/// textures say it exactly; names do for the numbers.)
#[derive(Default)]
pub struct Opaque(HashMap<u16, bool>);

impl Opaque {
    pub fn of(&mut self, state: BlockState) -> bool {
        use azalea::physics::collision::BlockWithShape as _;
        *self.0.entry(state.id()).or_insert_with(|| {
            let shape = state.base_outline_shape();
            let list = shape.to_aabbs();
            let whole = matches!(list.as_slice(), [one]
                if one.min.x == 0.0 && one.min.y == 0.0 && one.min.z == 0.0
                    && one.max.x == 1.0 && one.max.y == 1.0 && one.max.z == 1.0);
            let name = state.to_trait().id();
            whole
                && ![
                    "glass", "leaves", "ice", "spawner", "slime", "honey", "grate", "barrier",
                ]
                .iter()
                .any(|word| name.contains(word))
        })
    }
}

/// A section's states, x first, then z, then y.
pub fn states(section: &Section) -> Box<[BlockState]> {
    let container = &section.states;
    if let Palette::SingleValue(state) = &container.palette {
        return vec![*state; BLOCKS].into();
    }
    let bits = u32::from(container.bits_per_entry);
    let mask = (1_u64 << bits) - 1;
    let a_word = 64 / bits;
    let mut last = (0, container.palette.value_for(0));
    let mut out = Vec::with_capacity(BLOCKS);
    for word in &container.storage.data {
        for slot in 0..a_word {
            let raw = (word >> (slot * bits)) & mask;
            if raw != last.0 {
                last = (raw, container.palette.value_for(raw as usize));
            }
            out.push(last.1);
        }
    }
    out.truncate(BLOCKS);
    out.into()
}

/// A section written from its states, `None` for one no eye can reach: as `section` with whole
/// bytes writes it.
pub fn list(out: &mut Vec<u8>, names: &mut Names, states: &[Option<BlockState>]) {
    let mut ours: HashMap<Option<u16>, u16> = HashMap::new();
    let mut palette: Vec<u32> = Vec::new();
    let mut last = None;
    let indices: Vec<u16> = states
        .iter()
        .map(|state| {
            let key = state.map(|state| state.id());
            if let Some((known, index)) = last
                && known == key
            {
                return index;
            }
            let index = *ours.entry(key).or_insert_with(|| {
                palette.push(match state {
                    Some(state) => names.index(*state),
                    None => names.hidden(),
                });
                palette.len() as u16 - 1
            });
            last = Some((key, index));
            index
        })
        .collect();
    var(out, palette.len() as u32);
    for state in &palette {
        var(out, *state);
    }
    match palette.len() {
        1 => {}
        2..=256 => out.extend(indices.iter().map(|index| *index as u8)),
        _ => out.extend(indices.iter().flat_map(|index| index.to_le_bytes())),
    }
}

/// How a section's indices are written: packed as tightly as the palette allows, or a whole
/// byte each (two from 257 states on), which is larger and compresses better.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    Bits,
    Bytes,
}

/// Whether nothing in `section` is drawn: azalea's own count of blocks that aren't air, which
/// it takes from the server and keeps.
pub fn is_empty(section: &Section) -> bool {
    section.block_count == 0
}

/// Writes `section`: the palette (only states that occur), then an index a block, x first,
/// then z, then y. Each word of azalea's storage is read once, so this takes no lookup a block.
pub fn section(out: &mut Vec<u8>, names: &mut Names, section: &Section, pack: Pack) {
    let container = &section.states;
    // azalea's palette index -> ours; for a global palette, state -> ours.
    let mut ours: HashMap<u32, u32> = HashMap::new();
    let mut palette: Vec<u32> = Vec::new();
    let mut indices = [0_u16; BLOCKS];
    if let Palette::SingleValue(state) = &container.palette {
        palette.push(names.index(*state));
    } else {
        let bits = u32::from(container.bits_per_entry);
        let a_word = (64 / bits) as usize;
        let mask = (1_u64 << bits) - 1;
        let mut last = (u32::MAX, 0_u32);
        for (word, chunk) in container
            .storage
            .data
            .iter()
            .zip(indices.chunks_mut(a_word))
        {
            let mut word = *word;
            for slot in chunk {
                let raw = (word & mask) as u32;
                word >>= bits;
                if raw != last.0 {
                    let index = *ours.entry(raw).or_insert_with(|| {
                        palette.push(names.index(container.palette.value_for(raw as usize)));
                        palette.len() as u32 - 1
                    });
                    last = (raw, index);
                }
                *slot = last.1 as u16;
            }
        }
    }
    var(out, palette.len() as u32);
    for state in &palette {
        var(out, *state);
    }
    if palette.len() == 1 {
        return;
    }
    match pack {
        Pack::Bytes if palette.len() <= 256 => out.extend(indices.iter().map(|index| *index as u8)),
        Pack::Bytes => out.extend(indices.iter().flat_map(|index| index.to_le_bytes())),
        Pack::Bits => {
            let bits = usize::BITS - (palette.len() - 1).leading_zeros();
            let (mut word, mut filled) = (0_u64, 0);
            for index in indices {
                word |= u64::from(index) << filled;
                filled += bits;
                if filled + bits > 64 {
                    out.extend(word.to_le_bytes());
                    (word, filled) = (0, 0);
                }
            }
            if filled > 0 {
                out.extend(word.to_le_bytes());
            }
        }
    }
}
