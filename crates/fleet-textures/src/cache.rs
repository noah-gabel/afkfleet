//! The form in which the app stores a jar's [`Assets`], so that the jar is
//! read once: the app writes the bytes into its own data folder and hands
//! them back at the next start.
//!
//! All numbers have their lowest byte first:
//!
//! | Bytes | What |
//! |---|---|
//! | 8 | `AFKTEXTC` |
//! | 4 | this form's number, [`FORM`] |
//! | 32 | the SHA-256 of the jar they're from |
//! | 4 | how many files follow |
//! | each | its name's length (2) and name, how it's stored (2, the zip format's number), its size inflated (4) and compressed (4), its compressed bytes |
//! | 32 | the SHA-256 of everything before |
//!
//! The last hash finds a file that was cut off or damaged. It's no proof of
//! who wrote it: whoever can write into the app's folder can write a hash
//! too. So a stored file is read within the same bounds as a jar.
//!
//! **What's kept or how changes only with a new [`FORM`]:** the app then
//! reads the jar again.

use std::io::{self, Read};

use sha2::{Digest as _, Sha256};
use thiserror::Error;

use crate::assets::{Assets, is_kept};
use crate::fields::Fields;
use crate::jar::JarIdentity;
use crate::limits::Limits;
use crate::zip::{Files, Method};

const MARK: [u8; 8] = *b"AFKTEXTC";
/// The number of the form above.
const FORM: u32 = 1;
/// The bytes before the files, and the hash behind them.
const HEAD: usize = 8 + 4 + 32 + 4;
const HASH: usize = 32;
/// What a file has beside its name and its bytes.
const EACH: usize = 2 + 2 + 4 + 4;

/// Why stored assets can't be used. Whatever it is, the jar is read again.
#[derive(Debug, Error)]
pub enum CacheError {
    /// The file couldn't be read to its end.
    #[error("the stored textures couldn't be read")]
    Read(#[from] io::Error),
    /// It's from another jar, or was written by another version of the app.
    #[error("the stored textures are from another version")]
    OtherVersion,
    /// It was cut off or changed, or never was such a file.
    #[error("the stored textures are damaged")]
    Damaged,
}

impl Assets {
    /// The bytes to store.
    #[must_use]
    pub fn to_cache(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(MARK);
        bytes.extend(FORM.to_le_bytes());
        bytes.extend(self.identity().sha256);
        bytes.extend(number(self.files().len()).to_le_bytes());
        for (name, method, size, packed) in self.files().iter() {
            // A name's bound is far below 65,535.
            bytes.extend(u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
            bytes.extend(name.as_bytes());
            bytes.extend(method.number().to_le_bytes());
            bytes.extend(number(size).to_le_bytes());
            bytes.extend(number(packed.len()).to_le_bytes());
            bytes.extend(packed);
        }
        let hash = Sha256::digest(&bytes);
        bytes.extend(hash);
        bytes
    }
}

/// A size as the form writes it. The bounds keep every one far below 2^32.
fn number(size: usize) -> u32 {
    u32::try_from(size).unwrap_or(u32::MAX)
}

impl JarIdentity {
    /// Reads what [`Assets::to_cache`] wrote, if it's whole and from this
    /// jar. It reads no more than such a file can have.
    ///
    /// # Errors
    /// [`CacheError`] if it can't be read, is damaged or from another
    /// version: then the jar is read again, and the file written anew.
    pub fn open_cache(&self, file: impl Read) -> Result<Assets, CacheError> {
        self.open_cache_within(file, &Limits::SHIPPED)
    }

    /// A stored form of this jar with `files`, the count in front of them
    /// included, between the right head and the right hash: what whoever can
    /// write the app's folder may leave there. For a test or a fuzz target.
    #[cfg(any(test, feature = "fuzzing"))]
    #[must_use]
    pub fn sealed(&self, files: &[u8]) -> Vec<u8> {
        let head = [&MARK[..], &FORM.to_le_bytes(), &self.sha256].concat();
        let content = [&head, files].concat();
        let hash = Sha256::digest(&content);
        [&content[..], &hash].concat()
    }

    pub(crate) fn open_cache_within(
        &self,
        file: impl Read,
        limits: &Limits,
    ) -> Result<Assets, CacheError> {
        let names = limits.files.saturating_mul(limits.name + EACH);
        let most = limits.packed.saturating_add(names) + HEAD + HASH;
        let mut bytes = Vec::new();
        file.take(u64::try_from(most).map_or(u64::MAX, |most| most.saturating_add(1)))
            .read_to_end(&mut bytes)?;
        if bytes.len() > most {
            return Err(CacheError::Damaged);
        }
        let end = bytes.len().checked_sub(HASH).ok_or(CacheError::Damaged)?;
        let (content, hash) = bytes.split_at_checked(end).ok_or(CacheError::Damaged)?;
        let mut fields = Fields::new(content);
        if fields.array() != Some(MARK) {
            return Err(CacheError::Damaged);
        }
        // Asked before the hash: another form may have its hash elsewhere.
        if fields.u32() != Some(FORM) || fields.array() != Some(self.sha256) {
            return Err(CacheError::OtherVersion);
        }
        if <[u8; 32]>::from(Sha256::digest(content)).as_slice() != hash {
            return Err(CacheError::Damaged);
        }
        let files = files(&mut fields, limits).ok_or(CacheError::Damaged)?;
        Ok(Assets::new(*self, files))
    }
}

/// The files behind the head, `None` unless they're all there, are files
/// that are kept, and nothing is behind them.
fn files(fields: &mut Fields<'_>, limits: &Limits) -> Option<Files> {
    let mut files = Files::default();
    for _ in 0..fields.u32()? {
        let length = fields.short_size()?;
        let name = std::str::from_utf8(fields.take(length)?).ok()?;
        let method = Method::of_number(fields.u16()?)?;
        let (size, packed) = (fields.size()?, fields.size()?);
        let packed = fields.take(packed)?;
        if !is_kept(name) {
            return None;
        }
        files.add((name, method, size, packed), limits).ok()?;
    }
    fields.is_empty().then_some(files)
}
