//! Which jar is read at all: the client jar of the one Minecraft version
//! the bots speak, known by its size and its SHA-256.

use std::io::{self, Read};

use sha2::{Digest as _, Sha256};
use thiserror::Error;

use crate::assets::{Assets, kept_name};
use crate::limits::Limits;
use crate::zip::{self, ZipError};

/// The client jar of Minecraft 26.4.1.
///
/// Mojang publishes a jar's size and SHA-1 in its version's metadata, which
/// its version manifest names (`piston-meta.mojang.com`). The SHA-256 is
/// ours, taken on 2026-12-31 from a download that matched both:
/// 42,629,497 bytes, SHA-1 `c51ee711a01fe08367403248f57ab6be85b372ac`.
///
/// Another Minecraft version means another jar: whoever moves the bots to
/// one changes this constant too, with `examples/measure.rs`, which prints
/// both numbers of a file.
pub const MINECRAFT: JarIdentity = JarIdentity {
    version: "26.4.1",
    size: 42_629_497,
    sha256: [
        0x32, 0xa4, 0x82, 0x81, 0x53, 0x1d, 0x93, 0x0e, 0x37, 0x90, 0x1a, 0x7d, 0xda, 0x4b, 0xfa,
        0x94, 0x5f, 0x4a, 0xd9, 0x2c, 0xbd, 0x3b, 0xd0, 0x03, 0x08, 0xbf, 0xcc, 0x63, 0xa5, 0x28,
        0x09, 0xa1,
    ],
};

/// How much is read at once.
const CHUNK: usize = 64 * 1024;

/// One exact file: its size and its SHA-256, and the version it's for.
///
/// [`MINECRAFT`] is the only one there is outside of tests, so no other
/// file is ever read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JarIdentity {
    version: &'static str,
    size: u64,
    pub(crate) sha256: [u8; 32],
}

/// Why a file isn't the jar.
#[derive(Debug, Error)]
pub enum JarError {
    /// The file couldn't be read to its end.
    #[error("the file couldn't be read")]
    Read(#[from] io::Error),
    /// It's smaller or larger than the jar. Of a larger file, no more than
    /// the jar's size and one byte was read.
    #[error("the file doesn't have the jar's size")]
    Size,
    /// It has the jar's size and other content.
    #[error("the file doesn't have the jar's content")]
    Content,
}

impl JarIdentity {
    /// The Minecraft version, such as `26.4.1`.
    #[must_use]
    pub const fn version(&self) -> &'static str {
        self.version
    }

    /// The jar's size in bytes: a file of another size needn't be opened.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// Reads `file` and says whether it's this jar.
    ///
    /// It reads at most one byte more than the jar has, and keeps what it
    /// read: what's unpacked later is the very bytes that were checked,
    /// whatever happens to the file meanwhile. Nothing looks into them
    /// before they matched.
    ///
    /// It blocks on `file`, and hashing takes tens of milliseconds: call it
    /// off the async runtime.
    ///
    /// # Errors
    /// [`JarError`] if the file can't be read, or isn't this jar.
    pub fn check(&self, file: impl Read) -> Result<ClientJar, JarError> {
        let mut file = file.take(self.size.saturating_add(1));
        let mut hash = Sha256::new();
        let mut bytes = Vec::new();
        let mut chunk = vec![0; CHUNK];
        loop {
            let read = match file.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => chunk.get(..read).unwrap_or_default(),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            };
            hash.update(read);
            bytes.extend_from_slice(read);
        }
        if u64::try_from(bytes.len()).ok() != Some(self.size) {
            return Err(JarError::Size);
        }
        // Both hashes are public, so how long the comparison takes tells nobody anything.
        if <[u8; 32]>::from(hash.finalize()) != self.sha256 {
            return Err(JarError::Content);
        }
        Ok(ClientJar {
            identity: *self,
            bytes,
        })
    }

    /// The identity of any bytes at all, for a made-up jar in a test or a
    /// fuzz target. The app has no such function: its jar is [`MINECRAFT`].
    #[cfg(any(test, feature = "fuzzing"))]
    #[must_use]
    pub fn made_up(bytes: &[u8]) -> Self {
        Self {
            version: "made up",
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            sha256: Sha256::digest(bytes).into(),
        }
    }
}

/// A jar that is what [`JarIdentity`] says, whole in memory. There's no
/// other way to get one than [`JarIdentity::check`].
pub struct ClientJar {
    identity: JarIdentity,
    bytes: Vec<u8>,
}

impl ClientJar {
    /// Takes the files the live view needs out of the jar, and lets go of
    /// the rest.
    ///
    /// # Errors
    /// [`ZipError`] if the jar isn't a zip this crate reads, or passes one
    /// of its bounds. Neither happens to the jar of [`MINECRAFT`].
    pub fn unpack(self) -> Result<Assets, ZipError> {
        self.unpack_within(&Limits::SHIPPED)
    }

    pub(crate) fn unpack_within(self, limits: &Limits) -> Result<Assets, ZipError> {
        let files = zip::read(&self.bytes, limits, kept_name)?;
        Ok(Assets::new(self.identity, files))
    }
}

impl std::fmt::Debug for ClientJar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientJar")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}
