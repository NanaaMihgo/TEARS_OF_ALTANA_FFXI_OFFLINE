//! Generic `.dat` archive envelope.
//!
//! Most client archives share a shape: fixed header, opaque body, and a
//! trailing table of contents (name → offset/size). Exact per-file layouts
//! are documented in `docs/research/formats.md` as Phase 1 nails them down
//! against real user-supplied files; this module provides the shared
//! vocabulary, not guessed layouts.

use crate::error::{FormatError, FormatResult};
use crate::io;

/// Identity of one archive member (file inside a .dat).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Archive-relative path as stored by the game (e.g. "slp000ka.ima").
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

/// A parsed archive: bytes + index of entries.
pub struct Archive {
    pub source: String,
    bytes: Vec<u8>,
    entries: Vec<Entry>,
}

impl Archive {
    /// Open and index an archive file from disk.
    pub fn open(path: impl AsRef<std::path::Path>) -> FormatResult<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|e| {
            FormatError::Io(std::io::Error::new(
                e.kind(),
                format!("{}: {e}", path.display()),
            ))
        })?;
        let source = path.display().to_string();
        let entries = Self::index(&bytes)?;
        Ok(Self {
            source,
            bytes,
            entries,
        })
    }

    /// Identify the archive flavor by magic bytes and index it.
    fn index(bytes: &[u8]) -> FormatResult<Vec<Entry>> {
        if bytes.len() < 8 {
            return Err(FormatError::Truncated {
                offset: 0,
                wanted: 8,
                had: bytes.len(),
            });
        }
        let magic: [u8; 4] = bytes[0..4].try_into().unwrap();
        match magic {
            // Placeholder discriminators — resolved empirically in Phase 1.
            [b'P', b'F', b'F', b'I'] => Err(FormatError::NotImplemented("dat: PFFI TOC parser")),
            _ => Err(FormatError::BadMagic {
                expected: "known FFXI archive magic".into(),
                found: format!("{magic:02X?}"),
            }),
        }
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Raw bytes of one member (zero-copy slice).
    pub fn read_entry(&self, entry: &Entry) -> FormatResult<&[u8]> {
        let start = entry.offset as usize;
        let end = start + entry.size as usize;
        self.bytes.get(start..end).ok_or(FormatError::Truncated {
            offset: entry.offset,
            wanted: entry.size as usize,
            had: self.bytes.len().saturating_sub(start),
        })
    }

    /// First u32 at an offset of the member (common chunk-type header).
    pub fn entry_u32(&self, entry: &Entry, at: usize) -> FormatResult<u32> {
        io::u32_at(self.read_entry(entry)?, at)
    }
}
