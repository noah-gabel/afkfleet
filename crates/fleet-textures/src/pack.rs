//! The bytes the page draws from: which faces each block state has, and the
//! pictures on them.
//!
//! # The layout, version 1
//!
//! Four parts, one right behind the other. All numbers have their lowest
//! byte first, and every part begins at a multiple of 16 bytes, so a page
//! reads each through a typed array over the one buffer.
//!
//! **The head,** 64 bytes:
//!
//! | At | Size | What |
//! |---|---|---|
//! | 0 | 4 | `AFKP` |
//! | 4 | 2 | the layout's version, 1 |
//! | 6 | 2 | a picture's width and height in pixels, 16 |
//! | 8 | 4 | the whole pack's length in bytes |
//! | 12 | 4 | how many states |
//! | 16 | 4 | how many faces |
//! | 20 | 4 | how many pictures |
//! | 24 | 2 | the picture of water, 65,535 without one |
//! | 26 | 2 | the picture of lava, 65,535 without one |
//! | 28 | 4 | 0 |
//! | 32 | 32 | eight colours of four bytes (red, green, blue, 255): 0 white for no tint, 1 grass, 2 leaves, 3 water, 4 redstone, 5 dry leaves, 6 lava, 7 white |
//!
//! **A state,** 16 bytes, in the order they were asked for:
//!
//! | At | Size | What |
//! |---|---|---|
//! | 0 | 4 | its first face's number |
//! | 4 | 2 | how many faces it has |
//! | 6 | 1 | how it's drawn: 0 not at all (air, or nothing but a fluid), 1 by its faces, from 2 on by its outline, and why: 2 there's no jar, 3 the jar has no shape for it (a chest, a banner), 4 the jar doesn't know it, 5 the jar's files for it can't be read, 6 it's beyond a bound, 7 its name isn't a block state's |
//! | 7 | 1 | the sides on which it hides a neighbour's face: bit 0 down, 1 up, 2 north, 3 south, 4 west, 5 east |
//! | 8 | 3 | the colour of its outline: red, green, blue |
//! | 11 | 1 | 1 if one sees through it, so that a whole outline of it hides nothing, else 0 |
//! | 12 | 1 | the fluid in it: 0 none, 1 water, 2 lava |
//! | 13 | 1 | how high the fluid stands, in ninths of a block |
//! | 14 | 2 | 0, or a group: between two blocks of one group no side is drawn (glass, leaves, ice) |
//!
//! **A face,** 48 bytes:
//!
//! | At | Size | What |
//! |---|---|---|
//! | 0 | 24 | four corners, counterclockwise as seen from outside, each x, y, z as signed 16-bit numbers in 1/1024 of a block; x to the east, y up, z to the south |
//! | 24 | 16 | each corner's place in the picture, right and down from its upper left, as signed 16-bit numbers in 1/1024 of the picture |
//! | 40 | 2 | its picture's number |
//! | 42 | 1 | the side it's lit like, numbered as the bits above |
//! | 43 | 1 | the side whose neighbour hides it, 255 for none |
//! | 44 | 1 | its colour's number in the head, which every pixel is multiplied by |
//! | 45 | 1 | how it's drawn: 0 every pixel covers, 1 a pixel covers or is left out, 2 one sees through some |
//! | 46 | 1 | 1 if it's a whole side of its block with its texture upright, lit like that side and hidden by the neighbour there, else 0. Such faces lying side by side, with the same picture and colour, may be drawn as one |
//! | 47 | 1 | 0 |
//!
//! **A picture,** 1,024 bytes: 16 rows from the top, each pixel red, green,
//! blue and how much it covers, the first three not multiplied by the last.
//!
//! A fluid has no faces here, since how it stands depends on its neighbours:
//! the page draws it at its height, with its picture (water's coloured by the
//! head's colour 3), or in the colour 3 or 6 alone if there's none.
//!
//! States that look the same share their faces. A corner may lie up to four
//! blocks outside its own block, so a section's corners still fit into 16
//! bits after the block's place in it was added.
//!
//! **Whoever changes a number here changes [`VERSION`] and the page.** The
//! files in `golden/` hold two packs of made-up blocks for both sides'
//! tests.

use thiserror::Error;

use crate::bake::Face;
use crate::blocks::{Fluid, Tint};
use crate::limits::Limits;
use crate::looks;
use crate::picture;

/// The layout's version.
const VERSION: u16 = 1;
const MARK: [u8; 4] = *b"AFKP";
const HEAD: usize = 64;
const STATE: usize = 16;
const FACE: usize = 48;
/// The number of a picture that isn't there, and of no neighbour.
const NO_PICTURE: u16 = u16::MAX;
const NO_SIDE: u8 = u8::MAX;

/// The colours in the head: ours, one for all grass and one for all leaves
/// (spike S3), the first six in [`Tint`]'s order. The seventh is for lava
/// that has no picture.
const COLOURS: [[u8; 3]; 8] = [
    [0xff, 0xff, 0xff],
    [0x66, 0xb2, 0x33],
    [0x4c, 0x80, 0x1a],
    [0x33, 0x66, 0xff],
    [0xcc, 0x1a, 0x1a],
    [0xa0, 0x70, 0x40],
    [0xe0, 0x80, 0x20],
    [0xff, 0xff, 0xff],
];

/// How a state is drawn. Its number is the layout's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Look {
    Nothing = 0,
    Faces = 1,
    NoJar = 2,
    NoShape = 3,
    Unknown = 4,
    Unreadable = 5,
    OverABound = 6,
    NoName = 7,
}

/// Where a state's faces are in the pack, and what they say about it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Drawn {
    pub(crate) first: u32,
    pub(crate) count: u16,
    pub(crate) hides: u8,
}

/// What a state's record says about its block alone.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Block {
    pub(crate) colour: [u8; 3],
    pub(crate) see_through: bool,
    pub(crate) group: u16,
}

/// All of a state's record.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    pub(crate) look: Look,
    pub(crate) drawn: Drawn,
    pub(crate) block: Block,
    pub(crate) fluid: Option<(Fluid, u8)>,
}

/// More block states were asked for than Minecraft has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("more block states than Minecraft has")]
pub struct TooManyStates;

/// How many of a pack's states are drawn in which way, for the app's log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Nothing to draw: air, or nothing but a fluid.
    pub nothing: usize,
    /// Drawn by faces from the jar.
    pub faces: usize,
    /// Drawn by the outline, because there's no jar.
    pub no_jar: usize,
    /// By the outline: the jar has no shape for them (a chest, a banner).
    pub no_shape: usize,
    /// By the outline: the jar doesn't know them.
    pub unknown: usize,
    /// By the outline: the jar's files for them can't be read.
    pub unreadable: usize,
    /// By the outline: they're beyond a bound.
    pub over_a_bound: usize,
    /// By the outline: their names aren't block states' names.
    pub no_name: usize,
}

impl Counts {
    pub(crate) const fn add(&mut self, look: Look) {
        let count = match look {
            Look::Nothing => &mut self.nothing,
            Look::Faces => &mut self.faces,
            Look::NoJar => &mut self.no_jar,
            Look::NoShape => &mut self.no_shape,
            Look::Unknown => &mut self.unknown,
            Look::Unreadable => &mut self.unreadable,
            Look::OverABound => &mut self.over_a_bound,
            Look::NoName => &mut self.no_name,
        };
        *count += 1;
    }
}

/// How a list of block states looks, as the bytes the page draws from. This
/// module's own text (`pack.rs`) has their layout.
#[derive(Clone, PartialEq, Eq)]
pub struct Pack {
    bytes: Vec<u8>,
    counts: Counts,
}

impl Pack {
    /// How `states` look without a client jar: the same bytes, with no face
    /// and no picture. Each state that isn't air has its outline's colour,
    /// chosen by what the block is.
    ///
    /// # Errors
    /// [`TooManyStates`] for more states than Minecraft has.
    pub fn without_a_jar<S: AsRef<str>>(states: &[S]) -> Result<Self, TooManyStates> {
        looks::pack(None, states, &Limits::SHIPPED)
    }

    /// The pack's bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The pack's bytes, to hand on.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// How many states are drawn in which way.
    #[must_use]
    pub const fn counts(&self) -> &Counts {
        &self.counts
    }
}

impl std::fmt::Debug for Pack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pack")
            .field("bytes", &self.bytes.len())
            .field("counts", &self.counts)
            .finish()
    }
}

/// A pack's parts while it's put together, each already as its bytes.
#[derive(Default)]
pub(crate) struct Parts {
    states: Vec<u8>,
    faces: Vec<u8>,
    counts: Counts,
}

/// The pictures of a pack, one behind the other, and the two fluids' among
/// them.
pub(crate) struct Pictures {
    pub(crate) pixels: Vec<u8>,
    pub(crate) water: Option<u16>,
    pub(crate) lava: Option<u16>,
}

impl Parts {
    /// How many faces there are.
    pub(crate) fn faces(&self) -> usize {
        self.faces.len() / FACE
    }

    pub(crate) fn add_state(&mut self, state: State) {
        self.counts.add(state.look);
        let (fluid, height) = state
            .fluid
            .map_or((0, 0), |(fluid, height)| (fluid as u8, height));
        let bytes = &mut self.states;
        bytes.extend(state.drawn.first.to_le_bytes());
        bytes.extend(state.drawn.count.to_le_bytes());
        bytes.extend([state.look as u8, state.drawn.hides]);
        bytes.extend(state.block.colour);
        bytes.push(u8::from(state.block.see_through));
        bytes.extend([fluid, height]);
        bytes.extend(state.block.group.to_le_bytes());
    }

    pub(crate) fn add_face(&mut self, face: &Face, tint: Tint) {
        let bytes = &mut self.faces;
        for number in face
            .corners
            .iter()
            .flatten()
            .chain(face.places.iter().flatten())
        {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(face.picture.to_le_bytes());
        let tint = if face.tinted { tint } else { Tint::None };
        bytes.extend([
            face.shade as u8,
            face.cull.map_or(NO_SIDE, |side| side as u8),
            tint as u8,
            face.blend as u8,
            u8::from(face.is_plain()),
            0,
        ]);
    }

    /// Puts the parts together. `None` if a number doesn't fit into its
    /// place, which the bounds rule out.
    pub(crate) fn pack(self, pictures: &Pictures) -> Option<Pack> {
        let side = usize::from(picture::SIDE);
        let number = |count: usize| u32::try_from(count).ok();
        let parts = [&self.states, &self.faces, &pictures.pixels];
        let length = parts.iter().map(|part| part.len()).sum::<usize>() + HEAD;
        let mut bytes = Vec::with_capacity(length);
        bytes.extend(MARK);
        bytes.extend(VERSION.to_le_bytes());
        bytes.extend(picture::SIDE.to_le_bytes());
        for count in [
            length,
            self.states.len() / STATE,
            self.faces(),
            pictures.pixels.len() / (side * side * 4),
        ] {
            bytes.extend(number(count)?.to_le_bytes());
        }
        for picture in [pictures.water, pictures.lava] {
            bytes.extend(picture.unwrap_or(NO_PICTURE).to_le_bytes());
        }
        bytes.extend([0; 4]);
        for [red, green, blue] in COLOURS {
            bytes.extend([red, green, blue, u8::MAX]);
        }
        for part in parts {
            bytes.extend_from_slice(part);
        }
        Some(Pack {
            bytes,
            counts: self.counts,
        })
    }
}
