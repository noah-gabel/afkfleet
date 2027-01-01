//! The little of the zip format a jar needs: its directory, and files that
//! are stored or deflated.
//!
//! It's our own, and strict: a jar is one zip from its first byte to its
//! last, without a comment that hides another one, without encryption,
//! without the 64-bit form, and no kept name comes twice. A zip that is
//! read in two ways by two programs isn't read here at all. The checksum
//! each file has in the directory isn't looked at: the whole jar was
//! compared by its SHA-256, and so is a cache.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::io::Read as _;
use std::ops::Range;

use flate2::read::DeflateDecoder;
use thiserror::Error;

use crate::fields::Fields;
use crate::limits::Limits;

const END_MARK: [u8; 4] = *b"PK\x05\x06";
const ENTRY_MARK: [u8; 4] = *b"PK\x01\x02";
const FILE_MARK: [u8; 4] = *b"PK\x03\x04";
/// The end record without its comment.
const END_SIZE: usize = 22;
/// The flag of an encrypted file.
const ENCRYPTED: u16 = 1;

/// Why a jar's files can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ZipError {
    /// It isn't a zip, or not one of the plain kind this crate reads.
    #[error("not a zip this crate reads")]
    Damaged,
    /// It lists more files than any jar has.
    #[error("the zip lists too many files")]
    TooManyEntries,
    /// It has more files of the kind the live view needs than any jar has,
    /// or one of them has a longer name.
    #[error("the zip has too many files that are needed, or too long a name")]
    TooManyFiles,
    /// A needed file, or all of them together, are larger than in any jar.
    #[error("a file in the zip is too large")]
    TooLarge,
    /// A needed file is in the zip twice.
    #[error("a file is in the zip twice")]
    Twice,
}

/// Why a file that's there can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It isn't what it should be.
    Unreadable,
    /// It's more than this crate takes.
    OverABound,
}

/// How a file is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Stored,
    Deflated,
}

impl Method {
    /// The zip format's own number of it.
    pub(crate) const fn number(self) -> u16 {
        match self {
            Self::Stored => 0,
            Self::Deflated => 8,
        }
    }

    pub(crate) const fn of_number(number: u16) -> Option<Self> {
        match number {
            0 => Some(Self::Stored),
            8 => Some(Self::Deflated),
            _ => None,
        }
    }
}

/// One kept file.
#[derive(Debug, Clone)]
struct File {
    method: Method,
    /// Its size, inflated.
    size: usize,
    /// Where it is in [`Files::bytes`].
    at: Range<usize>,
}

/// The files kept from a jar, by name, compressed as they were in it.
#[derive(Default)]
pub(crate) struct Files {
    files: BTreeMap<String, File>,
    bytes: Vec<u8>,
}

/// A kept file as [`Files::iter`] names it: its name, how it's stored, its
/// size and its compressed bytes.
pub(crate) type Kept<'a> = (&'a str, Method, usize, &'a [u8]);

impl Files {
    /// Adds a file, within the bounds.
    pub(crate) fn add(
        &mut self,
        (name, method, size, packed): Kept<'_>,
        limits: &Limits,
    ) -> Result<(), ZipError> {
        if self.files.len() >= limits.files || name.len() > limits.name {
            return Err(ZipError::TooManyFiles);
        }
        let from = self.bytes.len();
        let to = from.saturating_add(packed.len());
        if size > limits.file || to > limits.packed {
            return Err(ZipError::TooLarge);
        }
        let Entry::Vacant(place) = self.files.entry(name.to_owned()) else {
            return Err(ZipError::Twice);
        };
        place.insert(File {
            method,
            size,
            at: from..to,
        });
        self.bytes.extend_from_slice(packed);
        Ok(())
    }

    pub(crate) fn len(&self) -> usize {
        self.files.len()
    }

    /// Every file, by name.
    pub(crate) fn iter(&self) -> impl Iterator<Item = Kept<'_>> {
        self.files.iter().filter_map(|(name, file)| {
            let packed = self.bytes.get(file.at.clone())?;
            Some((name.as_str(), file.method, file.size, packed))
        })
    }

    /// A file's content, `None` if there's no such file.
    ///
    /// `left` is how much may still be inflated; a file takes its size of
    /// it, before anything is inflated.
    pub(crate) fn content(&self, name: &str, left: &mut usize) -> Result<Option<Vec<u8>>, Fault> {
        let Some(file) = self.files.get(name) else {
            return Ok(None);
        };
        *left = left.checked_sub(file.size).ok_or(Fault::OverABound)?;
        let packed = self.bytes.get(file.at.clone()).ok_or(Fault::Unreadable)?;
        let content = match file.method {
            Method::Stored => packed.to_vec(),
            Method::Deflated => {
                let mut content = Vec::with_capacity(file.size);
                // One byte past the size it claims is enough to see that the claim is false.
                let most = u64::try_from(file.size).map_or(u64::MAX, |size| size.saturating_add(1));
                DeflateDecoder::new(packed)
                    .take(most)
                    .read_to_end(&mut content)
                    .map_err(|_| Fault::Unreadable)?;
                content
            }
        };
        if content.len() == file.size {
            Ok(Some(content))
        } else {
            Err(Fault::Unreadable)
        }
    }
}

/// Reads a zip's directory and keeps the files `keep` gives a name to.
pub(crate) fn read(
    zip: &[u8],
    limits: &Limits,
    keep: impl Fn(&str) -> Option<&str>,
) -> Result<Files, ZipError> {
    let (count, directory, end) = end_record(zip).ok_or(ZipError::Damaged)?;
    if count > limits.entries {
        return Err(ZipError::TooManyEntries);
    }
    let mut fields = Fields::new(zip.get(directory..end).ok_or(ZipError::Damaged)?);
    let mut files = Files::default();
    for _ in 0..count {
        let entry = Listed::read(&mut fields).ok_or(ZipError::Damaged)?;
        let Some(name) = std::str::from_utf8(entry.name).ok().and_then(&keep) else {
            continue;
        };
        let (method, packed) = entry.open(zip, directory).ok_or(ZipError::Damaged)?;
        files.add((name, method, entry.size, packed), limits)?;
    }
    if fields.is_empty() {
        Ok(files)
    } else {
        Err(ZipError::Damaged)
    }
}

/// How many files the zip lists, and where its directory begins and ends.
///
/// The end record is the zip's last part, behind it at most its own
/// comment, and the directory ends where it begins.
fn end_record(zip: &[u8]) -> Option<(usize, usize, usize)> {
    let last = zip.len().checked_sub(END_SIZE)?;
    let first = last.saturating_sub(usize::from(u16::MAX));
    (first..=last).rev().find_map(|at| {
        let mut fields = Fields::new(zip.get(at..)?);
        if fields.array()? != END_MARK {
            return None;
        }
        // Its own number and the directory's: a zip in several parts has others.
        let (disk, directory_disk) = (fields.u16()?, fields.u16()?);
        let (here, count) = (fields.short_size()?, fields.short_size()?);
        let (size, directory) = (fields.size()?, fields.size()?);
        let comment = fields.short_size()?;
        let whole = disk == 0
            && directory_disk == 0
            && here == count
            && directory.checked_add(size) == Some(at)
            && comment == last - at;
        whole.then_some((count, directory, at))
    })
}

/// A file as the directory lists it.
struct Listed<'a> {
    name: &'a [u8],
    flags: u16,
    method: u16,
    packed: usize,
    size: usize,
    header: usize,
}

impl<'a> Listed<'a> {
    fn read(fields: &mut Fields<'a>) -> Option<Self> {
        if fields.array()? != ENTRY_MARK {
            return None;
        }
        // The versions it was made by and needs.
        fields.take(4)?;
        let (flags, method) = (fields.u16()?, fields.u16()?);
        // Its time, its date and its checksum.
        fields.take(8)?;
        let (packed, size) = (fields.size()?, fields.size()?);
        let lengths = (
            fields.short_size()?,
            fields.short_size()?,
            fields.short_size()?,
        );
        // Its disk and its attributes.
        fields.take(8)?;
        let header = fields.size()?;
        let name = fields.take(lengths.0)?;
        fields.take(lengths.1)?;
        fields.take(lengths.2)?;
        Some(Self {
            name,
            flags,
            method,
            packed,
            size,
            header,
        })
    }

    /// How the file is stored, and its compressed bytes. Before them stands
    /// a header of its own, which must name the same file and lie before
    /// the directory with all of it.
    fn open(&self, zip: &'a [u8], directory: usize) -> Option<(Method, &'a [u8])> {
        let method = Method::of_number(self.method)?;
        let mut fields = Fields::new(zip.get(self.header..directory)?);
        if self.flags & ENCRYPTED != 0 || fields.array()? != FILE_MARK {
            return None;
        }
        // What the directory says again: there, a jar's own tool leaves out the sizes.
        fields.take(22)?;
        let (name, extra) = (fields.short_size()?, fields.short_size()?);
        if fields.take(name)? != self.name {
            return None;
        }
        fields.take(extra)?;
        Some((method, fields.take(self.packed)?))
    }
}
