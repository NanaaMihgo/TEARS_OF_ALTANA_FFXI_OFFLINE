//! Owned general-item resource envelopes (logical slots73/4, English/Japanese).
//! IDs/text are decoded; flags, prices, stack limits, icons and gameplay remain raw.
use crate::{FormatError, FormatResult};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub const RECORD_SIZE: usize = 3072;
pub const ROWS: usize = 4096;
const LIMIT: usize = 768;
const HEADER: usize = 24;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneralItemRecord {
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
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
pub(crate) fn normalize_record(
    bytes: &[u8],
    expected: u32,
    base: u32,
    end: u32,
) -> FormatResult<Vec<u8>> {
    if bytes.len() != RECORD_SIZE || !(base..end).contains(&expected) {
        return Err(invalid("general item extent/identity range"));
    }
    let data: Vec<_> = bytes[..LIMIT].iter().map(|v| v.rotate_right(5)).collect();
    if word(&data, 0) != expected {
        return Err(invalid("general item record identity"));
    }
    Ok(data)
}
pub(crate) fn strings(
    data: &[u8],
    kinds: &[u32],
    header: usize,
) -> FormatResult<(Vec<Vec<u8>>, u32)> {
    if word(data, header) as usize != kinds.len() {
        return Err(invalid("general item descriptor count"));
    }
    let end_table = header + 4 + kinds.len() * 8;
    let mut starts = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        let at = header + 4 + i * 8;
        let start = header
            .checked_add(word(data, at) as usize)
            .ok_or(invalid("general item text offset overflow"))?;
        if word(data, at + 4) != *kind
            || start < end_table
            || start >= LIMIT
            || starts.last().is_some_and(|previous| *previous >= start)
        {
            return Err(invalid("general item descriptor offset/type/order"));
        }
        starts.push(start);
    }
    if starts[0] != end_table {
        return Err(invalid("general item first string offset"));
    }
    let mut result = Vec::new();
    let mut grammar = 0;
    for (i, start) in starts.iter().copied().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(LIMIT);
        if kinds[i] == 1 {
            if end != start + 4 {
                return Err(invalid("general item grammar extent"));
            }
            grammar = word(data, start);
        } else {
            if end <= start + 28
                || word(data, start) != 1
                || data[start + 4..start + 28].iter().any(|v| *v != 0)
            {
                return Err(invalid("general item string prefix"));
            }
            let text = &data[start + 28..end];
            let length = text
                .iter()
                .position(|v| *v == 0)
                .ok_or(invalid("unterminated general item string"))?;
            result.push(text[..length].to_vec());
        }
    }
    Ok((result, grammar))
}
impl GeneralItemRecord {
    /// Preserve both localized texts and require exact observed numeric-prefix parity.
    pub fn decode_pair(english: &[u8], japanese: &[u8], expected: u32) -> FormatResult<Self> {
        let en = normalize_record(english, expected, 0, ROWS as u32)?;
        let jp = normalize_record(japanese, expected, 0, ROWS as u32)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid("localized general item metadata disagreement"));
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
    /// Read only the selected record, rejecting other resource/table extents.
    pub fn read_owned(root: &Path, expected: u32) -> FormatResult<Self> {
        if expected >= ROWS as u32 {
            return Err(invalid("general item row range"));
        }
        let tables = crate::ftable::FileTables::open(root)?;
        let load = |slot| -> FormatResult<[u8; RECORD_SIZE]> {
            let reference = tables
                .resolve(slot)
                .ok_or(invalid("missing general item slot"))?;
            let mut file = File::open(crate::ftable::FileTables::path_for(root, &reference))?;
            if file.metadata()?.len() != (ROWS * RECORD_SIZE) as u64 {
                return Err(invalid("general item table extent"));
            }
            file.seek(SeekFrom::Start(u64::from(expected) * RECORD_SIZE as u64))?;
            let mut bytes = [0; RECORD_SIZE];
            file.read_exact(&mut bytes)?;
            Ok(bytes)
        };
        Self::decode_pair(&load(73)?, &load(4)?, expected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(kinds: &[u32], texts: &[&[u8]]) -> Vec<u8> {
        let mut b = vec![0; RECORD_SIZE];
        b[..4].copy_from_slice(&922u32.to_le_bytes());
        b[HEADER..HEADER + 4].copy_from_slice(&(kinds.len() as u32).to_le_bytes());
        let mut cursor = HEADER + 4 + kinds.len() * 8;
        let mut text = texts.iter();
        for (i, kind) in kinds.iter().enumerate() {
            let at = HEADER + 4 + i * 8;
            b[at..at + 4].copy_from_slice(&((cursor - HEADER) as u32).to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&kind.to_le_bytes());
            if *kind == 1 {
                b[cursor..cursor + 4].copy_from_slice(&7u32.to_le_bytes());
                cursor += 4;
            } else {
                let t = text.next().unwrap();
                b[cursor] = 1;
                b[cursor + 28..cursor + 28 + t.len()].copy_from_slice(t);
                cursor += 28 + t.len() + 1;
            }
        }
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn localized_text_metadata_and_unknown_grammar_are_preserved() {
        let en = fixture(
            &[0, 1, 0, 0, 0],
            &[b"Wing", b"wing", b"wings", b"Description"],
        );
        let jp = fixture(&[0, 0], &[b"JP", b"Text"]);
        let r = GeneralItemRecord::decode_pair(&en, &jp, 922).unwrap();
        assert_eq!(r.name_bytes, b"Wing");
        assert_eq!(r.singular_bytes, b"wing");
        assert_eq!(r.plural_bytes, b"wings");
        assert_eq!(r.description_bytes, b"Description");
        assert_eq!(r.japanese_name_bytes, b"JP");
        assert_eq!(r.japanese_description_bytes, b"Text");
        assert_eq!(r.grammar_raw, 7);
        // Icons and the uninterpreted tail cannot change the text interpretation.
        let mut tail = en.clone();
        tail[LIMIT..].fill(255);
        assert_eq!(GeneralItemRecord::decode_pair(&tail, &jp, 922).unwrap(), r);
    }
    #[test]
    fn malformed_envelopes_and_localized_identity_mismatch_reject_without_panics() {
        let en = fixture(
            &[0, 1, 0, 0, 0],
            &[b"Wing", b"wing", b"wings", b"Description"],
        );
        let jp = fixture(&[0, 0], &[b"JP", b"Text"]);
        for at in [0, 8, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 68, 72] {
            let mut b = en.clone();
            b[at] ^= 1;
            assert!(
                GeneralItemRecord::decode_pair(&b, &jp, 922).is_err(),
                "offset{at}"
            );
        }
        for at in [0, 8, 24, 28, 32, 36, 40, 44, 48] {
            let mut b = jp.clone();
            b[at] ^= 1;
            assert!(
                GeneralItemRecord::decode_pair(&en, &b, 922).is_err(),
                "JP offset{at}"
            );
        }
        for length in [0, 1, LIMIT, RECORD_SIZE - 1] {
            assert!(GeneralItemRecord::decode_pair(&en[..length], &jp, 922).is_err());
        }
        assert!(GeneralItemRecord::decode_pair(&en, &jp, 891).is_err());
        assert!(GeneralItemRecord::decode_pair(&en, &jp, 4096).is_err());
        let mut b = en;
        b[96..LIMIT].fill(b'X'.rotate_left(5));
        assert!(GeneralItemRecord::decode_pair(&b, &jp, 922).is_err());
    }
    #[test]
    fn owned_materials_confirm_names_and_localized_metadata_when_available() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for (id, name, singular, plural) in [
            (
                856,
                b"Rabbit Hide".as_slice(),
                b"rabbit hide".as_slice(),
                b"rabbit hides".as_slice(),
            ),
            (
                891,
                b"Bat Fang".as_slice(),
                b"bat fang".as_slice(),
                b"bat fangs".as_slice(),
            ),
            (
                922,
                b"Bat Wing".as_slice(),
                b"bat wing".as_slice(),
                b"bat wings".as_slice(),
            ),
        ] {
            let r = GeneralItemRecord::read_owned(Path::new(&root), id).unwrap();
            assert_eq!(r.name_bytes, name);
            assert_eq!(r.singular_bytes, singular);
            assert_eq!(r.plural_bytes, plural);
            // The description: one printable line ending with a period (no
            // install text in the tree to compare against).
            let d = &r.description_bytes;
            assert!(d.len() > 10 && d.ends_with(b".\n"), "{id}");
            assert!(
                d[..d.len() - 1].iter().all(|b| (0x20..0x7f).contains(b)),
                "{id}"
            );
            assert!(!r.japanese_name_bytes.is_empty());
            assert!(!r.japanese_description_bytes.is_empty());
        }
    }
}
