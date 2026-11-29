//! Focused owned scroll-record reader. Observed item records are3072 bytes,
//! byte-rotated left5; only the bounded metadata/text prefix is interpreted.
//! Image/icon bytes and other item categories remain outside this reader.
use crate::{spell_catalog::SpellResource, FormatError, FormatResult};

pub const RECORD_SIZE: usize = 3072;
const TEXT_LIMIT: usize = 512;
#[derive(Debug)]
pub struct ScrollRecord {
    pub item_id: u32,
    pub spell_id: u32,
    pub name_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
}
impl ScrollRecord {
    pub fn decode(bytes: &[u8], expected_item: u32) -> FormatResult<Self> {
        let invalid = FormatError::InvalidMessage;
        if bytes.len() != RECORD_SIZE {
            return Err(invalid("scroll record extent"));
        }
        let data: Vec<_> = bytes[..TEXT_LIMIT]
            .iter()
            .map(|v| v.rotate_right(5))
            .collect();
        let word = |at| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        if word(0) != expected_item || word(28) != 2 || word(36) != 0 || word(44) != 0 {
            return Err(invalid("unsupported scroll identity or text descriptors"));
        }
        let first = 28usize
            .checked_add(word(32) as usize)
            .ok_or(invalid("scroll offset overflow"))?;
        let second = 28usize
            .checked_add(word(40) as usize)
            .ok_or(invalid("scroll offset overflow"))?;
        if first != 48 || second <= first + 28 || second >= TEXT_LIMIT {
            return Err(invalid("scroll text offsets"));
        }
        let string = |start: usize, end: usize| -> FormatResult<Vec<u8>> {
            if end <= start + 28
                || data[start..start + 4] != [1, 0, 0, 0]
                || data[start + 4..start + 28].iter().any(|&v| v != 0)
            {
                return Err(invalid("unsupported scroll string prefix"));
            }
            let text = &data[start + 28..end];
            let length = text
                .iter()
                .position(|&v| v == 0)
                .ok_or(invalid("unterminated scroll string"))?;
            Ok(text[..length].to_vec())
        };
        Ok(Self {
            item_id: word(0),
            spell_id: word(20),
            name_bytes: string(first, second)?,
            description_bytes: string(second, TEXT_LIMIT)?,
        })
    }
}

/// Cross-check Cure/Stone's three initial caster levels against the independently
/// stored Japanese scroll descriptions. Fields for the other initial jobs must
/// be unavailable. No wider job/scroll mapping or current-server claim is made.
pub fn starter_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    let invalid = FormatError::InvalidMessage;
    let expected = match resource.id {
        1 if resource.name_bytes == b"Cure" => (4609, 1, 33),
        159 if resource.name_bytes == b"Stone" => (4767, 2, 36),
        _ => return Err(invalid("unsupported starter spell identity")),
    };
    checked_initial_levels(resource, scroll, expected, false)
}
/// Source cross-check for Cure I-V and elemental I-IV in the level75 batch.
/// Names are independently checked by the caller against its versioned catalog.
pub fn campaign_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    let expected = if (1..=5).contains(&resource.id) {
        (4608 + u32::from(resource.id), 1, 33)
    } else if (144..=173).contains(&resource.id) && (resource.id - 144) % 5 < 4 {
        (4608 + u32::from(resource.id), 2, 36)
    } else {
        return Err(FormatError::InvalidMessage(
            "unsupported campaign magic identity",
        ));
    };
    checked_initial_levels(resource, scroll, expected, true)
}
/// The independently checked Curaga/Raise batch, retaining the selected75 cap.
pub fn party_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    if !matches!(
        (resource.id, resource.name_bytes.as_slice()),
        (7, b"Curaga") | (12, b"Raise")
    ) {
        return Err(FormatError::InvalidMessage(
            "unsupported party magic identity",
        ));
    }
    checked_initial_levels(
        resource,
        scroll,
        (4608 + u32::from(resource.id), 1, 33),
        true,
    )
}
/// Independently cross-check owned Protect/Shell I-IV, Regen I-III and Refresh.
pub fn support_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    if !matches!(resource.id,43..=46|48..=51|108..=111) {
        return Err(FormatError::InvalidMessage(
            "unsupported support spell identity",
        ));
    }
    checked_initial_levels(
        resource,
        scroll,
        (4608 + u32::from(resource.id), 1, 34),
        true,
    )
}
/// Independently cross-check the selected owned control/drain identities.
pub fn control_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    let (group, skill) = match resource.id {
        23 | 24 | 33 | 56 | 58 | 59 => (1, 35),
        216 | 220 | 221 | 253 | 254 | 258 | 259 | 273 | 274 => (2, 35),
        230 | 231 | 245 | 247 => (2, 37),
        _ => {
            return Err(FormatError::InvalidMessage(
                "unsupported control spell identity",
            ))
        }
    };
    checked_initial_levels(
        resource,
        scroll,
        (4608 + u32::from(resource.id), group, skill),
        true,
    )
}
/// Owned white-magic ailment-removal rows selected for the recovery pack.
pub fn recovery_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    if !matches!(resource.id, 14..=17) {
        return Err(FormatError::InvalidMessage(
            "unsupported recovery spell identity",
        ));
    }
    checked_initial_levels(
        resource,
        scroll,
        (4608 + u32::from(resource.id), 1, 33),
        true,
    )
}
pub fn stoneskin_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
) -> FormatResult<[Option<u8>; 6]> {
    if resource.id != 54 {
        return Err(FormatError::InvalidMessage(
            "unsupported Stoneskin identity",
        ));
    }
    checked_initial_levels(resource, scroll, (4662, 1, 34), true)
}
fn checked_initial_levels(
    resource: &SpellResource,
    scroll: &ScrollRecord,
    expected: (u32, u16, u16),
    cap75: bool,
) -> FormatResult<[Option<u8>; 6]> {
    let invalid = FormatError::InvalidMessage;
    let prefix = &resource.numeric.prefix;
    if scroll.item_id != expected.0
        || scroll.spell_id != u32::from(resource.id)
        || u16::from_le_bytes(prefix[..2].try_into().unwrap()) != resource.id
        || u16::from_le_bytes(prefix[2..4].try_into().unwrap()) != expected.1
        || u16::from_le_bytes(prefix[8..10].try_into().unwrap()) != expected.2
        || [prefix[15], prefix[16], prefix[20]] != [255; 3]
    {
        return Err(invalid("starter scroll/spell mismatch"));
    }
    let mut levels = [None; 6];
    for (slot, marker) in [(2, [148, 146]), (3, [141, 149]), (4, [144, 212])] {
        let token = [marker[0], marker[1], b'L', b'v'];
        let positions: Vec<_> = scroll
            .description_bytes
            .windows(4)
            .enumerate()
            .filter_map(|(i, w)| (w == token).then_some(i))
            .collect();
        if positions.len() > 1 {
            return Err(invalid("duplicate scroll job level"));
        }
        let text_level = if let Some(at) = positions.first() {
            let tail = &scroll.description_bytes[at + 4..];
            let n = tail.iter().take_while(|v| v.is_ascii_digit()).count();
            if n == 0 || n > 2 || tail.get(n).is_some_and(|v| !v.is_ascii_whitespace()) {
                return Err(invalid("invalid scroll job level"));
            }
            let value = tail[..n].iter().fold(0u8, |v, b| v * 10 + (b - b'0'));
            if value == 0 {
                return Err(invalid("zero scroll job level"));
            }
            Some(value)
        } else {
            None
        };
        let numeric = match prefix[15 + slot] {
            255 => None,
            value @ 1..=99 => Some(value),
            _ => return Err(invalid("invalid numeric job level")),
        };
        let text_level = if cap75 && text_level.is_some_and(|l| l > 75) {
            None
        } else {
            text_level
        };
        if text_level != numeric {
            return Err(invalid("scroll/numeric eligibility disagreement"));
        }
        levels[slot] = numeric;
    }
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let mut data = vec![0; RECORD_SIZE];
        for (at, value) in [
            (0, 4609u32),
            (20, 1),
            (28, 2),
            (32, 20),
            (40, 56),
            (48, 1),
            (84, 1),
        ] {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        data[76..80].copy_from_slice(b"Name");
        data[112..116].copy_from_slice(b"Text");
        data.iter_mut().for_each(|v| *v = v.rotate_left(5));
        data
    }
    #[test]
    fn campaign_level75_crosscheck_ignores_only_explicit_above75_text_additions() {
        let mut prefix = [255; 42];
        prefix[..2].copy_from_slice(&147u16.to_le_bytes());
        prefix[2..4].copy_from_slice(&2u16.to_le_bytes());
        prefix[8..10].copy_from_slice(&36u16.to_le_bytes());
        prefix[18] = 73;
        let resource = SpellResource {
            id: 147,
            numeric: crate::spell_records::RotationCandidate {
                rotate_right: 0,
                prefix,
            },
            name_bytes: b"Fire IV".to_vec(),
            description_bytes: vec![],
        };
        let mut scroll = ScrollRecord {
            item_id: 4755,
            spell_id: 147,
            name_bytes: vec![],
            description_bytes: vec![
                141, 149, b'L', b'v', b'7', b'3', b' ', 144, 212, b'L', b'v', b'8', b'6',
            ],
        };
        assert_eq!(
            campaign_initial_levels(&resource, &scroll).unwrap(),
            [None, None, None, Some(73), None, None]
        );
        assert!(starter_initial_levels(&resource, &scroll).is_err());
        scroll.description_bytes[11] = b'7';
        scroll.description_bytes[12] = b'4';
        assert!(campaign_initial_levels(&resource, &scroll).is_err());
    }
    #[test]
    fn bounded_prefix_preserves_text_and_rejects_corruption() {
        let bytes = fixture();
        let row = ScrollRecord::decode(&bytes, 4609).unwrap();
        assert_eq!(row.spell_id, 1);
        assert_eq!(row.name_bytes, b"Name");
        assert_eq!(row.description_bytes, b"Text");
        for at in [0, 28, 32, 36, 40, 44, 48, 52, 84, 88] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(ScrollRecord::decode(&bad, 4609).is_err(), "offset {at}");
        }
        assert!(ScrollRecord::decode(&bytes[..RECORD_SIZE - 1], 4609).is_err());
        let mut bad = bytes;
        bad[112..TEXT_LIMIT].fill(b'A'.rotate_left(5));
        assert!(ScrollRecord::decode(&bad, 4609).is_err());
    }
    #[test]
    fn eligibility_cross_check_rejects_malformed_levels_and_mismatched_rules() {
        let mut prefix = [255; 42];
        prefix[..2].copy_from_slice(&1u16.to_le_bytes());
        prefix[2..4].copy_from_slice(&1u16.to_le_bytes());
        prefix[8..10].copy_from_slice(&33u16.to_le_bytes());
        prefix[17] = 1;
        prefix[19] = 3;
        let resource = SpellResource {
            id: 1,
            numeric: crate::spell_records::RotationCandidate {
                rotate_right: 6,
                prefix,
            },
            name_bytes: b"Cure".to_vec(),
            description_bytes: vec![],
        };
        let mut row = ScrollRecord {
            item_id: 4609,
            spell_id: 1,
            name_bytes: vec![],
            description_bytes: vec![148, 146, b'L', b'v', b'1', b' ', 144, 212, b'L', b'v', b'3'],
        };
        assert_eq!(
            starter_initial_levels(&resource, &row).unwrap(),
            [None, None, Some(1), None, Some(3), None]
        );
        for suffix in [b"0".as_slice(), b"100", b"x", b"1x"] {
            row.description_bytes = [vec![148, 146, b'L', b'v'], suffix.to_vec()].concat();
            assert!(starter_initial_levels(&resource, &row).is_err());
        }
        row.description_bytes = vec![148, 146, b'L', b'v', b'2'];
        assert!(starter_initial_levels(&resource, &row).is_err());
    }

    #[test]
    fn owned_scrolls_confirm_initial_caster_levels_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let load = |slot| {
            std::fs::read(crate::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let items = load(5);
        let spells = crate::spell_catalog::decode(&load(11), &load(55702), &load(55734)).unwrap();
        for (item, spell, levels) in [
            (4609, 1, [None, None, Some(1), None, Some(3), None]),
            (4767, 159, [None, None, None, Some(1), Some(4), None]),
        ] {
            let at = (item - 4096) as usize * RECORD_SIZE;
            let mut row = ScrollRecord::decode(&items[at..at + RECORD_SIZE], item).unwrap();
            assert_eq!(
                starter_initial_levels(&spells[spell], &row).unwrap(),
                levels
            );
            row.spell_id += 1;
            assert!(starter_initial_levels(&spells[spell], &row).is_err());
            row.spell_id -= 1;
            row.description_bytes.extend([148, 146, b'L', b'v', b'9']);
            assert!(starter_initial_levels(&spells[spell], &row).is_err());
        }
    }
}
