//! What a Minecraft client jar on this PC gives the live view (P18.9,
//! group 4d; ADR-0077).
//!
//! The live view shows the blocks around a bot. How a block looks is in
//! the game's own client jar, which nobody but Mojang may pass on: so the
//! app takes the jar the person already has, or Mojang's own download, and
//! this crate reads it on their PC. **Nothing it reads ever leaves the PC,
//! and nothing of it is in this repository:** every test here reads a jar
//! the test made up.
//!
//! The way through the crate, each step only possible after the last:
//!
//! 1. [`JarIdentity::check`] reads a file as a stream, no further than the
//!    one size it may have, and compares its SHA-256. Only then is there a
//!    [`ClientJar`].
//! 2. [`ClientJar::unpack`] takes the few files the live view needs out of
//!    it, still compressed: the [`Assets`], under 1 MB of the jar's 43.
//! 3. [`Assets::to_cache`] writes them for the app to store, and
//!    [`JarIdentity::open_cache`] reads them back, unless they're damaged
//!    or from another version. The jar isn't needed again.
//! 4. [`Assets::pack`] turns the block states of a place into a [`Pack`]:
//!    the faces to draw and their pictures, as bytes the page takes as
//!    they are. [`Pack::without_a_jar`] is the same with no jar at all,
//!    where each block is its outline in a plain colour.
//!
//! **Opens nothing:** no file, no folder, no connection. Its callers hand
//! it a reader and store what it returns. Checking and packing take
//! milliseconds to tens of milliseconds of one core, so they belong off
//! an async runtime.
//!
//! **Everything it reads has a bound** (`limits.rs`), though a jar that
//! passed its check is known to the last byte: a mistake here, or a cache
//! someone wrote, costs a pack about 170 MB of memory at the very worst,
//! seconds instead of a tenth of one, and no crash.

mod assets;
mod bake;
mod blocks;
mod blockstate;
mod cache;
mod colour;
mod fields;
mod jar;
mod kept;
mod limits;
mod looks;
#[cfg(any(test, feature = "fuzzing"))]
pub mod made_up;
mod model;
mod name;
mod pack;
mod picture;
mod side;
#[cfg(test)]
mod tests;
mod zip;

pub use assets::Assets;
pub use cache::CacheError;
pub use jar::{ClientJar, JarError, JarIdentity, MINECRAFT};
pub use pack::{Counts, Pack, TooManyStates};
pub use zip::ZipError;
