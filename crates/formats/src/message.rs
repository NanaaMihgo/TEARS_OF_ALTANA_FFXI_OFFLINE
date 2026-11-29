//! Observed `d_msg` envelopes from owned client DATs.
//! Rows remain raw bytes: field types, character encoding and gameplay meanings
//! are deliberately not inferred from this envelope.
use crate::{FormatError, FormatResult};
use std::ops::Range;

const HEADER: usize = 64;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ROWS: usize = 1_000_000;

/// re781: one field of a mixed row ([`MessageTable::fields`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field<'a> {
    Number(u32),
    Text(&'a [u8]),
}

#[derive(Debug)]
pub struct MessageTable {
    payload: Vec<u8>,
    rows: Vec<Range<usize>>,
    pub inverted: bool,
    pub fixed_row_size: Option<usize>,
}

impl MessageTable {
    pub fn decode(bytes: &[u8]) -> FormatResult<Self> {
        let invalid = FormatError::InvalidMessage;
        if bytes.len() < HEADER || bytes.len() > MAX_BYTES {
            return Err(invalid("file size outside bounded envelope"));
        }
        if &bytes[..8] != b"d_msg\0\0\0" {
            return Err(invalid("signature"));
        }
        let word = |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let inverted = match word(8) {
            1 => false,
            0x10001 => true,
            _ => return Err(invalid("unsupported envelope flags")),
        };
        if word(12) != 3
            || word(16) != 3
            || word(24) != HEADER as u32
            || word(44) != 1
            || bytes[48..HEADER].iter().any(|&v| v != 0)
            || word(20) as usize != bytes.len()
        {
            return Err(invalid("unsupported header or declared size"));
        }
        let index_size = word(28) as usize;
        let fixed_size = word(32) as usize;
        let data_size = word(36) as usize;
        let count = word(40) as usize;
        if count > MAX_ROWS || index_size.checked_add(data_size) != Some(bytes.len() - HEADER) {
            return Err(invalid("row count or section bounds"));
        }
        let payload: Vec<_> = bytes[HEADER..]
            .iter()
            .map(|v| v ^ if inverted { 255 } else { 0 })
            .collect();
        let mut rows = Vec::with_capacity(count);
        if fixed_size != 0 {
            if index_size != 0 || count.checked_mul(fixed_size) != Some(data_size) {
                return Err(invalid("fixed row extent"));
            }
            for i in 0..count {
                rows.push(i * fixed_size..(i + 1) * fixed_size);
            }
        } else {
            if count.checked_mul(8) != Some(index_size) {
                return Err(invalid("index extent"));
            }
            let mut end = 0;
            for i in 0..count {
                let pair = &payload[i * 8..i * 8 + 8];
                let offset = u32::from_le_bytes(pair[..4].try_into().unwrap()) as usize;
                let size = u32::from_le_bytes(pair[4..].try_into().unwrap()) as usize;
                let next = offset.checked_add(size).ok_or(invalid("row overflow"))?;
                if offset != end || size == 0 || next > data_size {
                    return Err(invalid("noncontiguous or out-of-bounds row"));
                }
                rows.push(index_size + offset..index_size + next);
                end = next;
            }
            if end != data_size {
                return Err(invalid("unindexed data tail"));
            }
        }
        Ok(Self {
            payload,
            rows,
            inverted,
            fixed_row_size: (fixed_size != 0).then_some(fixed_size),
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    /// Only the observed one-string row shape; bytes retain the client encoding.
    /// Numeric/multiple-field rows and malformed strings return None.
    pub fn single_string_bytes(&self, index: usize) -> Option<&[u8]> {
        let row = self.row(index)?;
        if row.len() < 41
            || row[..16] != [1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]
            || row[16..40].iter().any(|&v| v != 0)
        {
            return None;
        }
        let text = &row[40..];
        let end = text.iter().position(|&v| v == 0)?;
        if text[end..].iter().any(|&v| v != 0) {
            return None;
        }
        Some(&text[..end])
    }

    /// re768: the strings of a row of string fields: a u32 count, then per
    /// field a u32 offset into the row and a u32 flags word; at each offset a
    /// 28-byte field header (u32 1, then zeros) and the NUL-terminated text.
    /// The status names (slot 55725) hold two per row: the noun and the
    /// predicate ("sleep", "asleep"). Other row shapes return None.
    pub fn strings(&self, index: usize) -> Option<Vec<&[u8]>> {
        let row = self.row(index)?;
        let word = |at: usize| {
            row.get(at..at + 4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
        };
        let count = word(0)?;
        if count == 0 || count > 16 {
            return None;
        }
        let mut out = Vec::with_capacity(count);
        for n in 0..count {
            let at = word(4 + 8 * n)?;
            if word(at)? != 1 || row.get(at + 4..at + 28)?.iter().any(|&v| v != 0) {
                return None;
            }
            let text = row.get(at + 28..)?;
            out.push(&text[..text.iter().position(|&v| v == 0)?]);
        }
        Some(out)
    }

    /// re781: a row of mixed fields (the [`Self::strings`] layout, where a
    /// field's flags word 1 marks a u32 number stored at its offset and 0 a
    /// string). The key-item table (slot 55695) holds two numbers (id,
    /// article) and five strings per row. Other row shapes return None.
    pub fn fields(&self, index: usize) -> Option<Vec<Field<'_>>> {
        let row = self.row(index)?;
        let word = |at: usize| {
            row.get(at..at + 4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        };
        let count = word(0)? as usize;
        if count == 0 || count > 16 {
            return None;
        }
        let mut out = Vec::with_capacity(count);
        for n in 0..count {
            let at = word(4 + 8 * n)? as usize;
            match word(8 + 8 * n)? {
                1 => out.push(Field::Number(word(at)?)),
                0 => {
                    if word(at)? != 1 || row.get(at + 4..at + 28)?.iter().any(|&v| v != 0) {
                        return None;
                    }
                    let text = row.get(at + 28..)?;
                    out.push(Field::Text(&text[..text.iter().position(|&v| v == 0)?]));
                }
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn row(&self, index: usize) -> Option<&[u8]> {
        self.rows
            .get(index)
            .map(|range| &self.payload[range.clone()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(indexed: bool, inverted: bool) -> Vec<u8> {
        let mut b = vec![0; 64];
        b[..8].copy_from_slice(b"d_msg\0\0\0");
        let body = if indexed {
            vec![
                0, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8,
            ]
        } else {
            vec![1, 2, 3, 4, 5, 6, 7, 8]
        };
        for (offset, value) in [
            (8, if inverted { 0x10001u32 } else { 1 }),
            (12, 3),
            (16, 3),
            (20, 64 + body.len() as u32),
            (24, 64),
            (28, if indexed { 16 } else { 0 }),
            (32, if indexed { 0 } else { 4 }),
            (36, 8),
            (40, 2),
            (44, 1),
        ] {
            b[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        b.extend(body.iter().map(|v| v ^ if inverted { 255 } else { 0 }));
        b
    }
    #[test]
    fn fixed_and_indexed_plain_and_inverted_match() {
        for indexed in [false, true] {
            for inverted in [false, true] {
                let table = MessageTable::decode(&fixture(indexed, inverted)).unwrap();
                assert_eq!(table.len(), 2);
                assert!(!table.is_empty());
                assert_eq!(table.row(0), Some(&[1, 2, 3, 4][..]));
                assert_eq!(table.row(1), Some(&[5, 6, 7, 8][..]));
                assert_eq!(table.row(2), None);
            }
        }
    }
    #[test]
    fn rejects_truncations_bad_headers_and_index_extents() {
        let b = fixture(true, false);
        for n in 0..b.len() {
            assert!(MessageTable::decode(&b[..n]).is_err());
        }
        for offset in [0, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 64, 68, 72, 76] {
            let mut bad = b.clone();
            bad[offset] ^= 1;
            assert!(MessageTable::decode(&bad).is_err(), "offset {offset}");
        }
        let mut bad = fixture(false, false);
        bad[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(MessageTable::decode(&bad).is_err());
    }
    #[test]
    fn single_string_subset_preserves_bytes_and_rejects_ambiguous_rows() {
        let mut row = vec![0; 48];
        row[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        row[40..44].copy_from_slice(&[b'A', 0x81, 0x40, b'B']);
        let mut table = MessageTable {
            payload: row,
            rows: std::iter::once(0..48).collect(),
            inverted: false,
            fixed_row_size: Some(48),
        };
        assert_eq!(
            table.single_string_bytes(0),
            Some(&[b'A', 0x81, 0x40, b'B'][..])
        );
        assert_eq!(table.single_string_bytes(1), None);
        table.payload[47] = 1;
        assert_eq!(table.single_string_bytes(0), None);
        table.payload[47] = 0;
        table.payload[8] = 1;
        assert_eq!(table.single_string_bytes(0), None);
        table.payload[8] = 0;
        table.payload[40..].fill(b'A');
        assert_eq!(table.single_string_bytes(0), None);
    }

    #[test]
    fn owned_spell_name_envelope_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let index = crate::ftable::FileTables::open(&root).unwrap();
        let file = index.resolve(55702).unwrap();
        let b = std::fs::read(crate::ftable::FileTables::path_for(&root, &file)).unwrap();
        let table = MessageTable::decode(&b).unwrap();
        assert_eq!(table.len(), 1024);
        assert_eq!(table.fixed_row_size, Some(140));
        assert_eq!(table.single_string_bytes(1), Some(&b"Cure"[..]));
        assert_eq!(table.single_string_bytes(144), Some(&b"Fire"[..]));
        assert_eq!(table.single_string_bytes(159), Some(&b"Stone"[..]));
        let file = index.resolve(55469).unwrap();
        let b = std::fs::read(crate::ftable::FileTables::path_for(&root, &file)).unwrap();
        let indexed = MessageTable::decode(&b).unwrap();
        assert!(indexed.inverted);
        assert_eq!(indexed.fixed_row_size, None);
        assert_eq!(indexed.len(), 9);
        assert!(indexed.single_string_bytes(0).is_some());
    }
}
