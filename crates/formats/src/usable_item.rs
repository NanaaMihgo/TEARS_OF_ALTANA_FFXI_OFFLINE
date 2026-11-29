//! Owned usable/food item text envelopes, slots74/5. ID/text only; raw metadata
//! is retained without assigning price, effects, category, stack or icon rules.
use crate::{
    general_item::{normalize_record, strings, RECORD_SIZE},
    FormatError, FormatResult,
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
const BASE: u32 = 4096;
const ROWS: u32 = 4096;
const HEADER: usize = 28;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsableItemRecord {
    pub item_id: u32,
    pub metadata: [u8; HEADER],
    pub name_bytes: Vec<u8>,
    pub singular_bytes: Vec<u8>,
    pub plural_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
    pub japanese_name_bytes: Vec<u8>,
    pub japanese_description_bytes: Vec<u8>,
    pub grammar_raw: u32,
}
fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidMessage(reason)
}
impl UsableItemRecord {
    pub fn decode_pair(english: &[u8], japanese: &[u8], expected: u32) -> FormatResult<Self> {
        let en = normalize_record(english, expected, BASE, BASE + ROWS)?;
        let jp = normalize_record(japanese, expected, BASE, BASE + ROWS)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid("localized usable item metadata disagreement"));
        }
        let (en_text, grammar_raw) = strings(&en, &[0, 1, 0, 0, 0], HEADER)?;
        let (jp_text, _) = strings(&jp, &[0, 0], HEADER)?;
        let mut en_text = en_text.into_iter();
        let mut jp_text = jp_text.into_iter();
        Ok(Self {
            item_id: expected,
            metadata: en[..HEADER].try_into().unwrap(),
            name_bytes: en_text.next().unwrap(),
            singular_bytes: en_text.next().unwrap(),
            plural_bytes: en_text.next().unwrap(),
            description_bytes: en_text.next().unwrap(),
            japanese_name_bytes: jp_text.next().unwrap(),
            japanese_description_bytes: jp_text.next().unwrap(),
            grammar_raw,
        })
    }
    pub fn read_owned(root: &Path, expected: u32) -> FormatResult<Self> {
        if !(BASE..BASE + ROWS).contains(&expected) {
            return Err(invalid("usable item identity range"));
        }
        let tables = crate::ftable::FileTables::open(root)?;
        let load = |slot| -> FormatResult<[u8; RECORD_SIZE]> {
            let reference = tables
                .resolve(slot)
                .ok_or(invalid("missing usable item slot"))?;
            let mut file = File::open(crate::ftable::FileTables::path_for(root, &reference))?;
            if file.metadata()?.len() != u64::from(ROWS) * RECORD_SIZE as u64 {
                return Err(invalid("usable item table extent"));
            }
            file.seek(SeekFrom::Start(
                u64::from(expected - BASE) * RECORD_SIZE as u64,
            ))?;
            let mut bytes = [0; RECORD_SIZE];
            file.read_exact(&mut bytes)?;
            Ok(bytes)
        };
        Self::decode_pair(&load(74)?, &load(5)?, expected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(kinds: &[u32], texts: &[&[u8]]) -> Vec<u8> {
        let mut b = vec![0; RECORD_SIZE];
        b[..4].copy_from_slice(&4528u32.to_le_bytes());
        b[24..28].copy_from_slice(&1u32.to_le_bytes());
        b[HEADER..HEADER + 4].copy_from_slice(&(kinds.len() as u32).to_le_bytes());
        let mut cursor = HEADER + 4 + kinds.len() * 8;
        let mut strings = texts.iter();
        for (i, kind) in kinds.iter().enumerate() {
            let at = HEADER + 4 + i * 8;
            b[at..at + 4].copy_from_slice(&((cursor - HEADER) as u32).to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&kind.to_le_bytes());
            if *kind == 1 {
                cursor += 4;
            } else {
                let text = strings.next().unwrap();
                b[cursor] = 1;
                b[cursor + 28..cursor + 28 + text.len()].copy_from_slice(text);
                cursor += 28 + text.len() + 1;
            }
        }
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn usable_envelope_is_distinct_and_rejects_malformed_offsets_and_metadata() {
        let en = fixture(
            &[0, 1, 0, 0, 0],
            &[b"Fish", b"fish", b"fish", b"Authored text"],
        );
        let jp = fixture(&[0, 0], &[b"JP", b"Own description"]);
        let r = UsableItemRecord::decode_pair(&en, &jp, 4528).unwrap();
        assert_eq!(r.name_bytes, b"Fish");
        assert!(crate::general_item::GeneralItemRecord::decode_pair(&en, &jp, 4528).is_err());
        for at in [0, 4, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 68] {
            let mut bad = en.clone();
            bad[at] ^= 1;
            assert!(
                UsableItemRecord::decode_pair(&bad, &jp, 4528).is_err(),
                "offset{at}"
            );
        }
        assert!(UsableItemRecord::decode_pair(&en[..768], &jp, 4528).is_err());
        assert!(UsableItemRecord::decode_pair(&en, &jp, 4095).is_err());
    }
}
