//! Chunk walking: model/zone/effect members are trees of typed chunks
//! (four-CC-ish id + size + payload). Layouts are being pinned down in
//! Phase 1 (`docs/research/formats.md`); this is the traversal scaffold.

use crate::error::FormatResult;

/// A parsed-but-uninterpreted chunk.
#[derive(Debug, Clone)]
pub struct Chunk {
    pub kind: u32,
    pub offset: usize,
    pub size: usize,
}

impl Chunk {
    /// Chunk type as ASCII when printable (many model chunks are 4-byte tags).
    pub fn tag(&self) -> String {
        let b = self.kind.to_le_bytes();
        if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
            String::from_utf8_lossy(&b).into_owned()
        } else {
            format!("{:#010x}", self.kind)
        }
    }
}

/// Walk a flat chunk table of the form `[kind:u32][size:u32][payload…]`.
/// NOTE: real archives use offset tables, not flat chains — this helper is
/// for the simple cases we confirm during Phase 1 research.
pub fn walk_flat(bytes: &[u8]) -> FormatResult<Vec<Chunk>> {
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + 8 <= bytes.len() {
        let kind = crate::io::u32_at(bytes, off)?;
        let size = crate::io::u32_at(bytes, off + 4)? as usize;
        if size == 0 || off + 8 + size > bytes.len() {
            break;
        }
        out.push(Chunk {
            kind,
            offset: off + 8,
            size,
        });
        off += 8 + size;
    }
    Ok(out)
}
