//! Observed 1024-byte numeric records at owned logical slot11.
//! Per-byte rotations are hypotheses constrained by the row's leading u16 id.
//! Symmetric ids can leave multiple candidates. Table-wide consistency calibration
//! can normalize the observed sample; no gameplay meanings or universal key
//! algorithm are asserted here.
use crate::{FormatError, FormatResult};
use std::collections::BTreeSet;

const STRIDE: usize = 1024;
const PREFIX: usize = 42;
const MAX_RECORDS: usize = 1024;

pub struct SpellRecords<'a> {
    bytes: &'a [u8],
}

#[derive(Debug, PartialEq, Eq)]
pub struct RotationCandidate {
    pub rotate_right: u32,
    pub prefix: [u8; PREFIX],
}

impl<'a> SpellRecords<'a> {
    pub fn inspect(bytes: &'a [u8]) -> FormatResult<Self> {
        if bytes.is_empty()
            || !bytes.len().is_multiple_of(STRIDE)
            || bytes.len() / STRIDE > MAX_RECORDS
        {
            return Err(FormatError::InvalidMessage("numeric record extent"));
        }
        for i in 0..bytes.len() / STRIDE {
            let row = &bytes[i * STRIDE..(i + 1) * STRIDE];
            if row[PREFIX..STRIDE - 1].iter().any(|&v| v != 0) || row[STRIDE - 1] != 255 {
                return Err(FormatError::InvalidMessage("numeric record reserved bytes"));
            }
        }
        Ok(Self { bytes })
    }
    pub fn len(&self) -> usize {
        self.bytes.len() / STRIDE
    }
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
    /// Normalize this observed table using metadata values from unambiguous rows.
    /// This is a consistency calibration, not a universal encoding-key algorithm.
    /// The zero category is admitted only for the observed null row (index0).
    pub fn normalize(&self) -> FormatResult<Vec<RotationCandidate>> {
        let candidates: Vec<_> = (0..self.len())
            .map(|i| self.candidates(i).unwrap())
            .collect();
        let mut values: [BTreeSet<u16>; 3] = std::array::from_fn(|_| BTreeSet::new());
        let offsets = [2, 4, 8];
        for row in &candidates {
            if let [candidate] = row.as_slice() {
                for (field, offset) in offsets.iter().enumerate() {
                    values[field].insert(u16::from_le_bytes(
                        candidate.prefix[*offset..*offset + 2].try_into().unwrap(),
                    ));
                }
            }
        }
        if values.iter().any(BTreeSet::is_empty) {
            return Err(FormatError::InvalidMessage(
                "no unique metadata calibration",
            ));
        }
        candidates
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let mut selected = row.into_iter().filter(|candidate| {
                    offsets.iter().enumerate().all(|(field, offset)| {
                        let value = u16::from_le_bytes(
                            candidate.prefix[*offset..*offset + 2].try_into().unwrap(),
                        );
                        values[field].contains(&value) || (index == 0 && field == 0 && value == 0)
                    })
                });
                let result = selected
                    .next()
                    .ok_or(FormatError::InvalidMessage("no calibrated rotation"))?;
                if selected.next().is_some() {
                    return Err(FormatError::InvalidMessage("ambiguous calibrated rotation"));
                }
                Ok(result)
            })
            .collect()
    }

    /// All rotations whose leading little-endian id equals the requested row.
    /// Empty or multiple results must not be silently interpreted as decoded data.
    pub fn candidates(&self, index: usize) -> Option<Vec<RotationCandidate>> {
        if index >= self.len() {
            return None;
        }
        let row = &self.bytes[index * STRIDE..(index + 1) * STRIDE];
        Some(
            (0..8)
                .filter_map(|rotate_right| {
                    let prefix = std::array::from_fn(|i| row[i].rotate_right(rotate_right));
                    (u16::from_le_bytes([prefix[0], prefix[1]]) as usize == index).then_some(
                        RotationCandidate {
                            rotate_right,
                            prefix,
                        },
                    )
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<u8> {
        let mut bytes = vec![0; 2 * STRIDE];
        bytes[STRIDE - 1] = 255;
        bytes[2 * STRIDE - 1] = 255;
        bytes[STRIDE] = 1;
        bytes
    }
    #[test]
    fn all_rotations_recover_distinct_id_and_preserve_ambiguity() {
        for rotation in 0..8 {
            let mut bytes = rows();
            bytes[STRIDE + 10] = 23;
            for v in &mut bytes[STRIDE..] {
                *v = v.rotate_left(rotation);
            }
            let records = SpellRecords::inspect(&bytes).unwrap();
            assert_eq!(records.len(), 2);
            assert!(!records.is_empty());
            let candidates = records.candidates(1).unwrap();
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].rotate_right, rotation);
            assert_eq!(candidates[0].prefix[10], 23);
            assert_eq!(records.candidates(0).unwrap().len(), 8);
            assert!(records.candidates(2).is_none());
        }
    }
    #[test]
    fn rejects_partial_oversize_and_reserved_corruption() {
        let bytes = rows();
        assert!(SpellRecords::inspect(&bytes[..bytes.len() - 1]).is_err());
        assert!(SpellRecords::inspect(&[]).is_err());
        assert!(SpellRecords::inspect(&vec![0; (MAX_RECORDS + 1) * STRIDE]).is_err());
        for at in [42, STRIDE - 2, STRIDE - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(SpellRecords::inspect(&bad).is_err());
        }
    }
    #[test]
    fn normalization_resolves_symmetric_ids_and_rejects_unlearned_values() {
        let mut bytes = vec![0; 18 * STRIDE];
        for i in 0..18 {
            let row = &mut bytes[i * STRIDE..(i + 1) * STRIDE];
            row[..2].copy_from_slice(&(i as u16).to_le_bytes());
            row[2] = 1;
            row[4] = 6;
            row[8] = 33;
            row[STRIDE - 1] = 255;
            for v in row {
                *v = v.rotate_left(6);
            }
        }
        let records = SpellRecords::inspect(&bytes).unwrap();
        assert!(records.candidates(17).unwrap().len() > 1);
        assert!(records
            .normalize()
            .unwrap()
            .iter()
            .all(|row| row.rotate_right == 6));
        bytes[17 * STRIDE + 8] = 64u8.rotate_left(6);
        assert!(SpellRecords::inspect(&bytes).unwrap().normalize().is_err());
        let mut no_calibration = rows();
        no_calibration.truncate(STRIDE);
        assert!(SpellRecords::inspect(&no_calibration)
            .unwrap()
            .normalize()
            .is_err());
    }

    #[test]
    fn owned_numeric_prefixes_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let file = tables.resolve(11).unwrap();
        let bytes = std::fs::read(crate::ftable::FileTables::path_for(&root, &file)).unwrap();
        let records = SpellRecords::inspect(&bytes).unwrap();
        assert_eq!(records.len(), 768);
        let mut counts = [0usize; 9];
        for i in 0..records.len() {
            counts[records.candidates(i).unwrap().len()] += 1;
        }
        assert_eq!(counts, [0, 752, 12, 0, 2, 0, 0, 0, 2]);
        let normalized = records.normalize().unwrap();
        assert_eq!(normalized.len(), 768);
        assert_eq!(normalized[0].rotate_right, 7);
        assert_eq!(normalized[17].rotate_right, 6);
        for (i, row) in normalized.iter().enumerate() {
            assert_eq!(
                u16::from_le_bytes(row.prefix[..2].try_into().unwrap()) as usize,
                i
            );
        }
        for (index, rotation, value) in [(1, 6, 8), (159, 2, 9)] {
            let candidates = records.candidates(index).unwrap();
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].rotate_right, rotation);
            assert_eq!(
                u16::from_le_bytes(candidates[0].prefix[10..12].try_into().unwrap()),
                value
            );
        }
        assert!(records.candidates(17).unwrap().len() > 1);
    }
}
