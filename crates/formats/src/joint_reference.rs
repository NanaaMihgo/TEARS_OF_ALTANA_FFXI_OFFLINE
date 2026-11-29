//! Original attachment references following a type-0x29 bone table.
//!
//! Decoded separately to preserve the existing skeleton/cache encoding. These
//! are source references, not authored wrist calibrations. The two vectors are
//! retained verbatim; only the second is identified as an attachment offset.
//! See docs/research/character-wardrobe-v64.md for owned observations.

use crate::{rom, skeleton, FormatError, FormatResult};

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub bone: u16,
    pub unknown: [f32; 3],
    pub offset: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct References {
    pub record_offset: usize,
    pub marker: u16,
    pub entries: Vec<Reference>,
    /// Further source fields are not interpreted as padding or discarded proof.
    pub remaining_bytes: usize,
}

/// An absent or malformed table is an error. It must never acquire a guessed
/// hand attachment. All references (not just the selected two) are validated.
pub fn parse_record(bytes: &[u8], record: &rom::ChunkHead) -> FormatResult<References> {
    let skel = skeleton::parse_record(bytes, record)?;
    let at = record.payload_at() + 4 + skel.bones.len() * 30;
    let end = record.offset + record.region();
    let tail = bytes
        .get(at..end)
        .ok_or(FormatError::InvalidSkeleton("joint reference extent"))?;
    let invalid = |why| FormatError::InvalidSkeleton(why);
    if tail.len() < 4 {
        return Err(invalid("missing joint reference table"));
    }
    let count = u16::from_le_bytes(tail[..2].try_into().unwrap()) as usize;
    let marker = u16::from_le_bytes(tail[2..4].try_into().unwrap());
    if count == 0 || count > 256 || marker != u16::MAX || 4 + count * 26 > tail.len() {
        return Err(invalid("unsupported joint reference header/extent"));
    }
    let mut entries = Vec::with_capacity(count);
    for row in tail[4..4 + count * 26].as_chunks::<26>().0 {
        let bone = u16::from_le_bytes(row[..2].try_into().unwrap());
        let mut values = [0.; 6];
        for (value, raw) in values.iter_mut().zip(row[2..].as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*raw);
        }
        if usize::from(bone) >= skel.bones.len() || values.iter().any(|v| !v.is_finite()) {
            return Err(invalid("invalid joint reference bone/vector"));
        }
        entries.push(Reference {
            bone,
            unknown: values[..3].try_into().unwrap(),
            offset: values[3..].try_into().unwrap(),
        });
    }
    Ok(References {
        record_offset: record.offset,
        marker,
        entries,
        remaining_bytes: tail.len() - 4 - count * 26,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, rom::ChunkHead) {
        let mut b = vec![0; 112];
        b[18..20].copy_from_slice(&1u16.to_le_bytes());
        b[34..38].copy_from_slice(&1f32.to_le_bytes());
        b[50..52].copy_from_slice(&2u16.to_le_bytes());
        b[52..54].copy_from_slice(&u16::MAX.to_le_bytes());
        b[68..72].copy_from_slice(&0.25f32.to_le_bytes());
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"test",
                declared: (112 << 3) | 0x29,
            },
        )
    }

    #[test]
    fn reads_source_offsets_without_changing_legacy_skeleton() {
        let (b, r) = fixture();
        let refs = parse_record(&b, &r).unwrap();
        assert_eq!(refs.entries.len(), 2);
        assert_eq!(refs.entries[0].offset, [0.25, 0., 0.]);
        assert_eq!(refs.remaining_bytes, 6);
        assert_eq!(skeleton::parse_record(&b, &r).unwrap().opaque_tail_len, 62);
    }

    #[test]
    fn rejects_all_truncations_and_corrupt_unselected_references() {
        let (b, r) = fixture();
        for n in 0..b.len() {
            assert!(parse_record(&b[..n], &r).is_err());
        }
        for (at, bytes) in [
            (50, 257u16.to_le_bytes().to_vec()),
            (52, 0u16.to_le_bytes().to_vec()),
            (80, 1u16.to_le_bytes().to_vec()),
            (82, f32::NAN.to_le_bytes().to_vec()),
        ] {
            let mut bad = b.clone();
            bad[at..at + bytes.len()].copy_from_slice(&bytes);
            assert!(parse_record(&bad, &r).is_err());
        }
    }
}
