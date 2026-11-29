//! Top-level structure of `ROM/<dir>/<file>.DAT` chunk containers.
//!
//! Established empirically 2026-10-06 (`[OBS]`, docs/research/
//! steam-client-layout.md). Only claims proven across the file population
//! are encoded here.
//!
//! The container rule (chunk chaining **cracked** for this family — see walk
//! statistics in the research doc; ~94% of sampled `.DAT` files walk to
//! exact EOF):
//! * **File header**: 0x20 bytes: `[id:4CC][u32 version=0x0101][u32][u32]
//!   [u32 flags][u32×3]`. `version` is 0x101 across sampled files;
//!   `flags` observed 0x40000000/0x20000000/0x80000000 (models/UI variants).
//! * **Chunk records** tile the file back-to-back starting at 0x20:
//!   `[id:4CC][u32 declared][u32 0][u32 0]`, then type-specific payload.
//!   `declared` maps to the region as `floor_to_16(bits >> 3)` bytes; the
//!   next record follows. For observed values `declared >= 0x1000_0000`,
//!   the size component is the low 16 bits (upper bits carry other data).
//!   This rule was cross-checked against numeric model records and zone
//!   records, including `end\0` (`declared = 0x80` → 0x10-byte region).
//!   Zone records can contain descriptor strings like `\xa1cubemap plight`
//!   and embedded `3TXD` texture data.
//! * Inside the `d_da` payload (actor models): nested `RID` chunk {id,
//!   ver=5, name u32, …}, then mesh-table `count` at RID+0x30, then
//!   `count` × **64-byte** placement entries (observed fields): `+0x00 pos`,
//!   `+0x10 rotation-related f32`, `+0x24/+0x28 texture-name bytes`, and
//!   `+0x2c flags` (verified live on `ROM/0/100.DAT`:
//!   10 meshes, entries 0x40 apart ending exactly at the next top-level
//!   record, textures `z460/z453` …).
//! * **Other families** are not covered by this walker: observed raw **PNG**
//!   images, `SQLE` motion text/data ("MOTION: FrameChannel v.4"), `none`
//!   name tables, `d_ms` music streams, `XIST` shaders, `DMB`, text/config,
//!   and headerless numeric-table blobs.

use crate::error::{FormatError, FormatResult};
use crate::io;

/// Size of the file header (start of the first chunk record).
pub const HEADER_SIZE: usize = 0x20;
/// A chunk record header: id + declared + two u32.
pub const RECORD_HEADER_SIZE: usize = 0x10;
/// Chunk regions are multiples of this alignment.
pub const REGION_ALIGN: usize = 0x10;

/// Parsed file header of one `.DAT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHeader {
    /// e.g. `d_da`, `syst`, `menu`, `wave`.
    pub magic: [u8; 4],
    /// Observed constant 0x0101.
    pub version: u32,
    /// Observed: 0x40000000 (models), 0x20000000/0x80000000 (UI/lobby)…
    pub flags: u32,
}

impl FileHeader {
    pub fn magic_str(&self) -> String {
        String::from_utf8_lossy(&self.magic).into_owned()
    }
}

/// One chunk record discovered by [`walk_chunks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkHead {
    /// Absolute offset of the 16-byte record header.
    pub offset: usize,
    pub tag: [u8; 4],
    /// Raw `declared` word (bit-oriented size field, possibly packed — see
    /// [`declared_region`]).
    pub declared: u32,
}

impl ChunkHead {
    pub fn tag_str(&self) -> String {
        String::from_utf8_lossy(&self.tag)
            .trim_end_matches('\0')
            .to_string()
    }

    /// Total bytes occupied by this record (header + payload).
    pub fn region(&self) -> usize {
        declared_region(self.declared)
    }

    /// Absolute offset where this chunk's payload starts.
    pub fn payload_at(&self) -> usize {
        self.offset + RECORD_HEADER_SIZE
    }
}

/// Map a record's `declared` word to its total region size in bytes.
///
/// Observed mapping: `region = floor_to_16(bits >> 3)`. For tested records
/// with `declared >= 0x1000_0000`, the size component is the low 16 bits
/// (`[OBS]` verified on model mesh records, where the full-u32 reading
/// overruns the containing file).
pub fn declared_region(declared: u32) -> usize {
    let bits = if declared >= 0x1000_0000 {
        declared & 0xFFFF
    } else {
        declared
    };
    ((bits >> 3) as usize) & !(REGION_ALIGN - 1)
}

/// True if the 4 bytes read as a plausible chunk tag: printable ASCII or
/// NUL (NULs may appear anywhere, e.g. `end\0`), at least one printable.
pub fn tag_ok(tag: &[u8; 4]) -> bool {
    let printable = |c: &u8| (0x20..0x7f).contains(c);
    tag.iter().all(|c| printable(c) || *c == 0) && tag.iter().any(printable)
}

/// Walk every top-level chunk record; succeeds iff the records tile the
/// file exactly (last region ends at EOF). Errors carry the offending
/// offset so callers can classify non-container files.
pub fn walk_chunks(bytes: &[u8]) -> FormatResult<Vec<ChunkHead>> {
    walk_chunks_with_tag_check(bytes, true)
}

/// Opt-in structural walk of an already identified v0x101 container. Owned
/// spell-effect records can have non-ASCII name bytes (e.g. a final 0x7f).
/// Preserve all four bytes without normalizing them or assigning flag semantics.
/// The legacy printable-tag walker remains unchanged for speculative discovery.
pub fn walk_chunks_raw_tags(bytes: &[u8]) -> FormatResult<Vec<ChunkHead>> {
    parse_head(bytes)?;
    walk_chunks_with_tag_check(bytes, false)
}

fn walk_chunks_with_tag_check(bytes: &[u8], check_tags: bool) -> FormatResult<Vec<ChunkHead>> {
    if bytes.len() < HEADER_SIZE {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: HEADER_SIZE,
            had: bytes.len(),
        });
    }
    let mut out = Vec::new();
    let mut o = HEADER_SIZE;
    while o + RECORD_HEADER_SIZE <= bytes.len() {
        let mut tag = [0u8; 4];
        tag.copy_from_slice(&bytes[o..o + 4]);
        if check_tags && !tag_ok(&tag) {
            return Err(FormatError::BadChunkTag { offset: o });
        }
        let declared = io::u32_at(bytes, o + 4)?;
        let region = declared_region(declared);
        if region < REGION_ALIGN {
            return Err(FormatError::BadChunkRegion {
                offset: o,
                declared,
            });
        }
        out.push(ChunkHead {
            offset: o,
            tag,
            declared,
        });
        let next = o + region;
        match next.cmp(&bytes.len()) {
            std::cmp::Ordering::Equal => return Ok(out),
            std::cmp::Ordering::Greater => {
                return Err(FormatError::ChunkOverrun {
                    offset: o,
                    overrun: next - bytes.len(),
                })
            }
            std::cmp::Ordering::Less => o = next,
        }
    }
    Err(FormatError::Truncated {
        offset: o as u64,
        wanted: RECORD_HEADER_SIZE,
        had: bytes.len() - o,
    })
}

/// The first chunk record of a file (what [`parse_head`] yields without
/// walking; [`walk_chunks`] returns the full list).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstChunk {
    pub id: [u8; 4],
    pub declared: u32,
    /// Absolute offset of the payload (record + 0x10).
    pub payload_at: usize,
}

impl FirstChunk {
    pub fn id_str(&self) -> String {
        String::from_utf8_lossy(&self.id).into_owned()
    }

    /// Total bytes occupied by this record (header + payload).
    pub fn region(&self) -> usize {
        declared_region(self.declared)
    }
}

/// Parse header + first chunk record from a whole-file byte slice.
pub fn parse_head(bytes: &[u8]) -> FormatResult<(FileHeader, FirstChunk)> {
    if bytes.len() < HEADER_SIZE + RECORD_HEADER_SIZE {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: HEADER_SIZE + RECORD_HEADER_SIZE,
            had: bytes.len(),
        });
    }
    let mut magic = [0u8; 4];
    magic.copy_from_slice(&bytes[0..4]);
    let version = io::u32_at(bytes, 4)?;
    if version != 0x0101 {
        return Err(FormatError::UnsupportedVersion(version));
    }
    let flags = io::u32_at(bytes, 0x10)?;
    let mut id = [0u8; 4];
    id.copy_from_slice(&bytes[HEADER_SIZE..HEADER_SIZE + 4]);
    let declared = io::u32_at(bytes, HEADER_SIZE + 4)?;
    // record header words at +8/+c observed zero for chunk records.
    Ok((
        FileHeader {
            magic,
            version,
            flags,
        },
        FirstChunk {
            id,
            declared,
            payload_at: HEADER_SIZE + RECORD_HEADER_SIZE,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Vec<u8> {
        let mut b = vec![0u8; 0x100];
        b[0..4].copy_from_slice(b"d_da");
        b[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        b[0x10..0x14].copy_from_slice(&0x4000_0000u32.to_le_bytes());
        b[0x20..0x24].copy_from_slice(b"d_da");
        b[0x24..0x28].copy_from_slice(&0x16b6u32.to_le_bytes());
        b[0x30..0x34].copy_from_slice(b"RID\0");
        b[0x34..0x38].copy_from_slice(&5u32.to_le_bytes());
        b
    }

    #[test]
    fn parses_header_and_first_chunk() {
        let (h, c) = parse_head(&synthetic()).unwrap();
        assert_eq!(h.magic_str(), "d_da");
        assert_eq!(h.flags, 0x4000_0000);
        assert_eq!(c.id_str(), "d_da");
        assert_eq!(c.declared, 0x16b6);
        assert_eq!(c.payload_at, 0x30);
    }

    #[test]
    fn rejects_other_versions() {
        let mut b = synthetic();
        b[4..8].copy_from_slice(&0x999u32.to_le_bytes());
        assert!(parse_head(&b).is_err());
    }

    /// Gated on a real install: sample resolved .DAT files and require the
    /// header hypothesis to hold for ≥95% (outliers printed — they are
    /// research leads, not flakes).
    #[test]
    fn real_files_have_valid_heads() {
        let Some(dir) = std::env::var_os("FFXI_DATA_DIR") else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = std::path::Path::new(&dir);
        let ft = crate::ftable::FileTables::open(root).unwrap();
        let inv = ft.inventory();
        let mut ok = 0usize;
        let mut outliers = Vec::new();
        for (_, r) in inv.iter().step_by(101) {
            let path = crate::ftable::FileTables::path_for(root, r);
            let Ok(bytes) = std::fs::File::open(&path).and_then(|mut f| {
                use std::io::Read;
                let mut buf = vec![0u8; 0x40];
                f.read_exact(&mut buf)?;
                Ok(buf)
            }) else {
                continue;
            };
            match parse_head(&bytes) {
                Ok(_) => ok += 1,
                Err(e) => outliers.push(format!("{}: {e}", path.display())),
            }
        }
        let total = ok + outliers.len();
        println!("head-parse: {ok}/{total} ok; sample outliers:");
        for o in outliers.iter().take(8) {
            println!("  {o}");
        }
        assert!(ok > 500, "sampled too few, got {total}");
        assert!(ok * 20 >= total * 19, "below 95% parse rate: {ok}/{total}");
    }

    #[test]
    fn declared_region_rule_matches_observed_files() {
        assert_eq!(declared_region(0x80), 0x10); // `end` terminator
        assert_eq!(declared_region(0x101), 0x20); // header-only record
        assert_eq!(declared_region(0x299f), 0x530); // zone 0.DAT `coll`
        assert_eq!(declared_region(0x8320), 0x1060); // `plig` 64x64 cubemap
        assert_eq!(declared_region(0x2320), 0x460); // `test32`
        assert_eq!(declared_region(0x1000062f), 0xC0); // flag-masked mesh rec
        assert_eq!(declared_region(0x30000c05), 0x180); // `how0`
        assert_eq!(declared_region(0x102320), 0x20460); // `tex0` full u32
    }

    fn push_rec(b: &mut Vec<u8>, tag: &[u8; 4], declared: u32) {
        let start = b.len();
        b.extend_from_slice(tag);
        b.extend_from_slice(&declared.to_le_bytes());
        b.extend_from_slice(&[0u8; 8]);
        let region = declared_region(declared);
        b.resize(start + region, 0);
    }

    #[test]
    fn walks_synthetic_container() {
        let mut b = vec![0u8; HEADER_SIZE];
        b[0..4].copy_from_slice(b"syst");
        b[4..8].copy_from_slice(&0x0101u32.to_le_bytes());
        push_rec(&mut b, b"coll", 0x101);
        push_rec(&mut b, b"plig", 0x101);
        push_rec(&mut b, b"end\0", 0x80);
        let v = walk_chunks(&b).unwrap();
        assert_eq!(
            v.iter().map(|c| c.tag_str()).collect::<Vec<_>>(),
            vec!["coll", "plig", "end"]
        );
        assert_eq!(v[0].payload_at(), 0x30);
    }

    #[test]
    fn raw_tag_walk_preserves_binary_names_without_relaxing_legacy_or_extents() {
        let mut bytes = vec![0; HEADER_SIZE];
        bytes[..4].copy_from_slice(b"care");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        push_rec(&mut bytes, b"wa1\x7f", 0x101);
        push_rec(&mut bytes, b"end\0", 0x80);
        assert!(walk_chunks(&bytes).is_err());
        assert_eq!(walk_chunks_raw_tags(&bytes).unwrap()[0].tag, *b"wa1\x7f");
        for length in 0..bytes.len() {
            if length != HEADER_SIZE + 32 {
                assert!(walk_chunks_raw_tags(&bytes[..length]).is_err());
            }
        }
        let mut wrong_version = bytes.clone();
        wrong_version[4..8].copy_from_slice(&0x102u32.to_le_bytes());
        assert!(walk_chunks_raw_tags(&wrong_version).is_err());
        bytes[36..40].copy_from_slice(&0x1000u32.to_le_bytes());
        assert!(walk_chunks_raw_tags(&bytes).is_err());
    }

    #[test]
    fn owned_spell_effect_binary_record_name_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bytes = std::fs::read(std::path::PathBuf::from(root).join("ROM/10/67.DAT")).unwrap();
        assert!(matches!(
            walk_chunks(&bytes),
            Err(FormatError::BadChunkTag { offset: 0x2320 })
        ));
        let records = walk_chunks_raw_tags(&bytes).unwrap();
        assert_eq!(
            records.iter().find(|r| r.offset == 0x2320).unwrap().tag,
            *b"wa1\x7f"
        );
        let end = records.last().unwrap();
        assert_eq!(end.offset + end.region(), bytes.len());
    }

    #[test]
    fn walk_rejects_short_file_header() {
        assert!(matches!(
            walk_chunks(&[]),
            Err(FormatError::Truncated { had: 0, .. })
        ));
    }

    #[test]
    fn walk_detects_overrun() {
        let mut b = vec![0u8; HEADER_SIZE + 0x30];
        b[0..4].copy_from_slice(b"junk");
        b[0x20..0x24].copy_from_slice(b"big ");
        b[0x24..0x28].copy_from_slice(&0x281u32.to_le_bytes()); // region 0x50
        let err = walk_chunks(&b).unwrap_err();
        assert!(matches!(err, FormatError::ChunkOverrun { .. }));
    }

    /// Gated on a real install: ≥90% of sampled `.DAT` files must walk as
    /// chunk containers to exact EOF (unsupported and other families count
    /// as `other`).
    #[test]
    fn real_files_walk_as_containers() {
        let Some(dir) = std::env::var_os("FFXI_DATA_DIR") else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = std::path::Path::new(&dir);
        let ft = crate::ftable::FileTables::open(root).unwrap();
        let inv = ft.inventory();
        let mut walked = 0usize;
        let mut other = 0usize;
        let mut chunks = 0usize;
        for (_, r) in inv.iter().step_by(61) {
            let path = crate::ftable::FileTables::path_for(root, r);
            let Ok(md) = std::fs::metadata(&path) else {
                continue;
            };
            if !(0x40..=(8 << 20)).contains(&md.len()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            match walk_chunks(&bytes) {
                Ok(v) => {
                    walked += 1;
                    chunks += v.len();
                }
                Err(_) => other += 1,
            }
        }
        println!(
            "chunk-walk: {walked} files to exact EOF ({chunks} chunks); non-container: {other}"
        );
        assert!(walked > 1000, "walked too few: {walked}");
        assert!(
            walked * 10 >= (walked + other) * 9,
            "below 90% walk rate: {walked}/{}",
            walked + other
        );
    }
}
