//! The few bytes of the zip format a jar needs: its central directory, and entries stored or
//! deflated. Every size the file claims is checked against a cap before anything is allocated.

use std::collections::HashMap;
use std::io::Read as _;

/// No blockstate, model or block texture is near this; a claim beyond it is refused.
const ENTRY_CAP: usize = 4 * 1024 * 1024;

pub struct Zip {
    bytes: Vec<u8>,
    entries: HashMap<String, Entry>,
}

#[derive(Clone, Copy)]
struct Entry {
    method: u16,
    packed: usize,
    size: usize,
    header: usize,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(
        bytes.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?)).ok()
}

impl Zip {
    /// Reads the central directory; `None` for a file that isn't a zip this reader knows.
    pub fn open(bytes: Vec<u8>) -> Option<Self> {
        // The end record: 22 bytes and a comment of at most 65,535.
        let floor = bytes.len().saturating_sub(22 + 65_535);
        let end = (floor..=bytes.len().checked_sub(22)?)
            .rev()
            .find(|&at| bytes.get(at..at + 4) == Some(b"PK\x05\x06"))?;
        let count = u16_at(&bytes, end + 10)?;
        let mut at = u32_at(&bytes, end + 16)?;
        let mut entries = HashMap::with_capacity(count);
        for _ in 0..count {
            if bytes.get(at..at + 4)? != b"PK\x01\x02" {
                return None;
            }
            let name_len = u16_at(&bytes, at + 28)?;
            let extra = u16_at(&bytes, at + 30)?;
            let comment = u16_at(&bytes, at + 32)?;
            let name = std::str::from_utf8(bytes.get(at + 46..at + 46 + name_len)?).ok()?;
            entries.insert(
                name.to_owned(),
                Entry {
                    method: u16::try_from(u16_at(&bytes, at + 10)?).ok()?,
                    packed: u32_at(&bytes, at + 20)?,
                    size: u32_at(&bytes, at + 24)?,
                    header: u32_at(&bytes, at + 42)?,
                },
            );
            at += 46 + name_len + extra + comment;
        }
        Some(Self { bytes, entries })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// An entry's content; `None` if there's none, or it's damaged or larger than the cap.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let entry = *self.entries.get(name)?;
        if entry.size > ENTRY_CAP {
            return None;
        }
        let start = entry.header
            + 30
            + u16_at(&self.bytes, entry.header + 26)?
            + u16_at(&self.bytes, entry.header + 28)?;
        let packed = self.bytes.get(start..start + entry.packed)?;
        match entry.method {
            0 => Some(packed.to_vec()),
            8 => {
                let mut out = Vec::with_capacity(entry.size);
                // One byte past the claim is enough to see that the claim was false.
                flate2::read::DeflateDecoder::new(packed)
                    .take(entry.size as u64 + 1)
                    .read_to_end(&mut out)
                    .ok()?;
                (out.len() == entry.size).then_some(out)
            }
            _ => None,
        }
    }
}
