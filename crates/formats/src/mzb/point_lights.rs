//! Retained light-table records and original placement associations for the
//! plain 0x1b, 100-byte placement layout. The fixed table has no count field.
//! These are source indices, not renderer handles or a nearest-light policy.
use super::{decode_body, u24_at, MzbVariant, MZB_HEADER_SIZE};
use crate::{
    error::{FormatError, FormatResult},
    io,
};

const LIGHT_COUNT: usize = 256;
const LIGHT_BYTES: usize = 76;
const PLACEMENT_BYTES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MzbPointLightSource {
    pub table_offset: u32,
    records: Vec<[u8; LIGHT_BYTES]>,
    placements: Vec<[u32; 4]>,
}
impl MzbPointLightSource {
    /// Exact retained records; only their leading FourCC is interpreted here.
    pub fn records(&self) -> &[[u8; LIGHT_BYTES]] {
        &self.records
    }
    /// One row per original placement, including placements with no model or
    /// no associated lights. Zero means absent; positive indices are one-based.
    pub fn placement_indices(&self) -> &[[u32; 4]] {
        &self.placements
    }
    /// Resolve all four slots without sorting, deduplicating or dropping empty
    /// slots. An ordinal outside the original placement array is unavailable.
    pub fn names_for_placement(&self, ordinal: usize) -> Option<[Option<[u8; 4]>; 4]> {
        Some(self.placements.get(ordinal)?.map(|index| {
            index.checked_sub(1).map(|index| {
                let r = &self.records[index as usize];
                [r[0], r[1], r[2], r[3]]
            })
        }))
    }
}

fn invalid(offset: usize, value: usize) -> FormatError {
    FormatError::BadChunkRegion {
        offset,
        declared: value.min(u32::MAX as usize) as u32,
    }
}

/// Opt-in reader for the evidenced plain layout. Header+24 supplies the table
/// start. The loader uses 256 records: header+28 is unrelated area-layer data,
/// and header+8 must not be used to infer a table count.
pub fn parse_point_light_source(bytes: &[u8]) -> FormatResult<MzbPointLightSource> {
    let (work, variant, _) = decode_body(bytes)?;
    if variant != MzbVariant::Plain || work[3] != 0x1b {
        return Err(FormatError::UnsupportedVersion(u32::from(work[3])));
    }
    read_decoded(&work)
}

// slice::as_chunks requires Rust 1.88; retain the declared 1.87 baseline.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn read_decoded(work: &[u8]) -> FormatResult<MzbPointLightSource> {
    let count = u24_at(work, 4)? as usize;
    let objects_end = io::u32_at(work, 20)? as usize;
    let expected_end = count
        .checked_mul(PLACEMENT_BYTES)
        .and_then(|n| n.checked_add(MZB_HEADER_SIZE))
        .ok_or(invalid(4, count))?;
    if count == 0 || objects_end != expected_end || objects_end > work.len() {
        return Err(invalid(20, objects_end));
    }
    let table_offset = io::u32_at(work, 24)?;
    let table_at = table_offset as usize;
    let table_end = table_at
        .checked_add(LIGHT_COUNT * LIGHT_BYTES)
        .filter(|end| *end <= work.len())
        .ok_or(invalid(24, table_at))?;
    if table_at < objects_end || !table_at.is_multiple_of(4) {
        return Err(invalid(24, table_at));
    }
    let records = work[table_at..table_end]
        .chunks_exact(LIGHT_BYTES)
        .map(|record| record.try_into().expect("fixed-size light record"))
        .collect();
    let mut placements = Vec::with_capacity(count);
    for ordinal in 0..count {
        let at = MZB_HEADER_SIZE + ordinal * PLACEMENT_BYTES + 84;
        let mut indices = [0; 4];
        for (i, index) in indices.iter_mut().enumerate() {
            *index = io::u32_at(work, at + i * 4)?;
            if *index > LIGHT_COUNT as u32 {
                return Err(invalid(at + i * 4, *index as usize));
            }
        }
        placements.push(indices);
    }
    Ok(MzbPointLightSource {
        table_offset,
        records,
        placements,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let table = 256usize;
        let end = table + LIGHT_COUNT * LIGHT_BYTES;
        let mut bytes = vec![0; end + 16];
        let declared = bytes.len();
        bytes[..3].copy_from_slice(&(declared as u32).to_le_bytes()[..3]);
        bytes[3] = 0x1b;
        bytes[4] = 2;
        bytes[8..12].copy_from_slice(&((end + 8) as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&(232u32).to_le_bytes());
        bytes[24..28].copy_from_slice(&(table as u32).to_le_bytes());
        bytes[28..32].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        for ordinal in 0..2 {
            let at = MZB_HEADER_SIZE + ordinal * PLACEMENT_BYTES;
            for (i, b) in b"test_placement  ".iter().enumerate() {
                bytes[at + i] = *b ^ super::super::ID_XOR;
            }
            for i in 0..3 {
                bytes[at + 40 + i * 4..at + 44 + i * 4].copy_from_slice(&1f32.to_le_bytes());
            }
        }
        for (index, name) in [(0, *b"base"), (119, *b"q031"), (255, *b"last")] {
            bytes[table + index * LIGHT_BYTES..table + index * LIGHT_BYTES + 4]
                .copy_from_slice(&name);
        }
        bytes[table + 75] = 0xa5;
        for (slot, index) in [120u32, 0, 120, 256].into_iter().enumerate() {
            let at = MZB_HEADER_SIZE + 84 + slot * 4;
            bytes[at..at + 4].copy_from_slice(&index.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn point_light_source_preserves_one_based_slots_duplicates_empty_rows_and_opaque_bytes() {
        let mut bytes = fixture();
        let len = bytes.len();
        // This tiny two-row fixture does not uniquely distinguish every XOR
        // seed by object labels alone; use the canonical first seed. The owned
        // test separately exercises the actual source's recovered seed.
        super::super::deobfuscate(&mut bytes, 0, len);
        let parsed = parse_point_light_source(&bytes).unwrap();
        assert_eq!(parsed.records().len(), 256);
        assert_eq!(parsed.records()[0][75], 0xa5);
        assert_eq!(parsed.placement_indices(), &[[120, 0, 120, 256], [0; 4]]);
        assert_eq!(
            parsed.names_for_placement(0),
            Some([Some(*b"q031"), None, Some(*b"q031"), Some(*b"last")])
        );
        assert_eq!(parsed.names_for_placement(1), Some([None; 4]));
        assert_eq!(parsed.names_for_placement(2), None);
    }

    #[test]
    fn point_light_source_rejects_bad_indices_short_tables_overlap_and_other_row_strides() {
        let original = fixture();
        let mut invalid_index = original.clone();
        invalid_index[MZB_HEADER_SIZE + 84..MZB_HEADER_SIZE + 88]
            .copy_from_slice(&257u32.to_le_bytes());
        assert!(read_decoded(&invalid_index).is_err());
        let mut overlap = original.clone();
        overlap[24..28].copy_from_slice(&32u32.to_le_bytes());
        assert!(read_decoded(&overlap).is_err());
        let mut stride = original.clone();
        stride[20..24].copy_from_slice(&(32u32 + 2 * 92).to_le_bytes());
        assert!(read_decoded(&stride).is_err());
        assert!(read_decoded(&original[..original.len() - 17]).is_err());
        let mut missing = original;
        missing[24..28].fill(0);
        assert!(read_decoded(&missing).is_err());
    }

    #[test]
    fn owned_point_light_source_outer_keeps_exact_apparatus_associations() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).unwrap();
        let file = tables.resolve(294).unwrap();
        let bytes = std::fs::read(root.join(file.relative_path())).unwrap();
        let records = crate::rom::walk_chunks(&bytes).unwrap();
        let record = records.iter().find(|r| r.offset == 611600).unwrap();
        assert_eq!(record.region(), 3224304);
        assert_eq!(record.tag, *b"h_sa");
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        let source = parse_point_light_source(payload).unwrap();
        let mzb = super::super::parse_mzb(payload).unwrap();
        assert_eq!(source.table_offset, 119376);
        assert_eq!(source.placement_indices().len(), mzb.objects.len());
        assert_eq!(source.table_offset as usize + 256 * 76, 138832);
        for (ordinal, indices, names) in [
            (
                344,
                [119, 120, 0, 0],
                [Some(*b"mq31"), Some(*b"q031"), None, None],
            ),
            (
                505,
                [150, 151, 0, 0],
                [Some(*b"mq32"), Some(*b"q032"), None, None],
            ),
            (
                367,
                [125, 126, 0, 0],
                [Some(*b"mj60"), Some(*b"mj63"), None, None],
            ),
            (
                518,
                [125, 127, 0, 0],
                [Some(*b"mj60"), Some(*b"mj62"), None, None],
            ),
        ] {
            assert_eq!(source.placement_indices()[ordinal], indices);
            assert_eq!(source.names_for_placement(ordinal), Some(names));
            assert_eq!(&mzb.objects[ordinal].refs[4..8], &indices);
        }
        for ordinal in [364, 365, 366] {
            assert!(source
                .names_for_placement(ordinal)
                .unwrap()
                .iter()
                .flatten()
                .all(|name| !name.starts_with(b"q03") && !name.starts_with(b"mj6")));
        }
    }
}
