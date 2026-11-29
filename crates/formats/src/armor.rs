//! Independently observed owned armor records. Only plain DEF descriptions are
//! supported; unknown modifiers/layouts fail instead of acquiring guessed effects.
use crate::{FormatError, FormatResult};
pub const RECORD_SIZE: usize = 3072;
const LIMIT: usize = 768;
const HEADER: usize = 44;
#[derive(Debug, PartialEq, Eq)]
pub struct ArmorRecord {
    pub item_id: u32,
    pub level: u16,
    pub slots: u16,
    pub races_raw: u16,
    pub jobs: u32,
    pub defense: u16,
    pub name: Vec<u8>,
}
fn invalid() -> FormatError {
    FormatError::InvalidMessage("Unsupported armor record, text or localized metadata")
}
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn normalize(bytes: &[u8], id: u32) -> FormatResult<Vec<u8>> {
    if bytes.len() != RECORD_SIZE || !(10240..16384).contains(&id) {
        return Err(invalid());
    }
    let data: Vec<_> = bytes[..LIMIT].iter().map(|v| v.rotate_right(5)).collect();
    if word(&data, 0) != id {
        return Err(invalid());
    }
    Ok(data)
}
fn text(data: &[u8], kinds: &[u32]) -> FormatResult<Vec<Vec<u8>>> {
    if word(data, HEADER) as usize != kinds.len() {
        return Err(invalid());
    }
    let end_table = HEADER + 4 + kinds.len() * 8;
    let mut starts = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        let at = HEADER + 4 + i * 8;
        let start = HEADER
            .checked_add(word(data, at) as usize)
            .ok_or_else(invalid)?;
        if word(data, at + 4) != *kind
            || start < end_table
            || start >= LIMIT
            || starts.last().is_some_and(|old| *old >= start)
        {
            return Err(invalid());
        }
        starts.push(start);
    }
    if starts[0] != end_table {
        return Err(invalid());
    }
    let mut out = Vec::new();
    for (i, start) in starts.iter().copied().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(LIMIT);
        if kinds[i] == 1 {
            if end != start + 4 {
                return Err(invalid());
            }
            continue;
        }
        if end <= start + 28
            || word(data, start) != 1
            || data[start + 4..start + 28].iter().any(|b| *b != 0)
        {
            return Err(invalid());
        }
        let value = &data[start + 28..end];
        let n = value.iter().position(|b| *b == 0).ok_or_else(invalid)?;
        if n == 0 {
            return Err(invalid());
        }
        out.push(value[..n].to_vec());
    }
    Ok(out)
}
impl ArmorRecord {
    pub fn decode_pair(english: &[u8], japanese: &[u8], id: u32) -> FormatResult<Self> {
        let en = normalize(english, id)?;
        let jp = normalize(japanese, id)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid());
        }
        text(&jp, &[0, 0])?;
        let strings = text(&en, &[0, 1, 0, 0, 0])?;
        let value = strings[3].strip_prefix(b"DEF:").ok_or_else(invalid)?;
        if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
            return Err(invalid());
        }
        let defense = value
            .iter()
            .try_fold(0u16, |n, b| {
                n.checked_mul(10)?.checked_add(u16::from(b - b'0'))
            })
            .ok_or_else(invalid)?;
        let half = |at| u16::from_le_bytes(en[at..at + 2].try_into().unwrap());
        if defense == 0
            || defense > 999
            || half(14) == 0
            || half(14) > 99
            || half(16) == 0
            || word(&en, 20) == 0
        {
            return Err(invalid());
        }
        Ok(Self {
            item_id: id,
            level: half(14),
            slots: half(16),
            races_raw: half(18),
            jobs: word(&en, 20),
            defense,
            name: strings[0].clone(),
        })
    }
}
/// Unconditional DEF and signed seven-attribute effects; all other text rejects.
#[derive(Debug, PartialEq, Eq)]
pub struct StatArmorRecord {
    pub item_id: u32,
    pub flags_raw: u16,
    pub level: u16,
    pub slots: u16,
    pub races_raw: u16,
    pub jobs: u32,
    pub defense: u16,
    pub modifiers: [i16; 7],
    pub name: Vec<u8>,
}
impl StatArmorRecord {
    pub fn decode_pair(english: &[u8], japanese: &[u8], id: u32) -> FormatResult<Self> {
        let en = normalize(english, id)?;
        let jp = normalize(japanese, id)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid());
        }
        text(&jp, &[0, 0])?;
        let strings = text(&en, &[0, 1, 0, 0, 0])?;
        let description = std::str::from_utf8(&strings[3]).map_err(|_| invalid())?;
        let mut modifiers = [0i16; 7];
        let mut seen = [false; 8];
        let mut defense = 0;
        for token in description.split_whitespace() {
            if token.len() < 4 {
                return Err(invalid());
            }
            let key = token.get(..3).ok_or_else(invalid)?;
            let index = ["DEF", "STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"]
                .iter()
                .position(|v| *v == key)
                .ok_or_else(invalid)?;
            if seen[index] {
                return Err(invalid());
            }
            seen[index] = true;
            let rest = &token[3..];
            if index == 0 {
                let n = rest.strip_prefix(':').ok_or_else(invalid)?;
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(invalid());
                }
                defense = n.parse::<u16>().map_err(|_| invalid())?;
                if defense > 999 {
                    return Err(invalid());
                }
            } else {
                if !rest.starts_with(['+', '-'])
                    || rest.len() < 2
                    || !rest[1..].bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(invalid());
                }
                let n = rest.parse::<i16>().map_err(|_| invalid())?;
                if n == 0 || !(-99..=99).contains(&n) {
                    return Err(invalid());
                }
                modifiers[index - 1] = n;
            }
        }
        let half = |at| u16::from_le_bytes(en[at..at + 2].try_into().unwrap());
        if modifiers == [0; 7]
            || half(14) == 0
            || half(14) > 75
            || half(16) == 0
            || word(&en, 20) == 0
        {
            return Err(invalid());
        }
        Ok(Self {
            item_id: id,
            flags_raw: half(4),
            level: half(14),
            slots: half(16),
            races_raw: half(18),
            jobs: word(&en, 20),
            defense,
            modifiers,
            name: strings[0].clone(),
        })
    }
}
/// The English name of an owned armor row whose description is not parsed
/// (28I: the Treasures of Aht Urhgan finale rings and the Glory Crown). The
/// record identity, the localized metadata parity and both text envelopes
/// are checked exactly as for [`ArmorRecord`]; nothing else is decoded, so no
/// stat, slot or job meaning is claimed.
pub fn decode_name_pair(english: &[u8], japanese: &[u8], id: u32) -> FormatResult<Vec<u8>> {
    let en = normalize(english, id)?;
    let jp = normalize(japanese, id)?;
    if en[..HEADER] != jp[..HEADER] {
        return Err(invalid());
    }
    text(&jp, &[0, 0])?;
    Ok(text(&en, &[0, 1, 0, 0, 0])?.swap_remove(0))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn name_only_reader_checks_identity_parity_and_envelopes_but_not_the_description() {
        let jp = record(true);
        let en = with_description(b"Latent effect: anything at all");
        assert!(ArmorRecord::decode_pair(&en, &jp, 12576).is_err());
        assert_eq!(
            decode_name_pair(&en, &jp, 12576).unwrap(),
            b"Bronze Harness".to_vec()
        );
        assert!(decode_name_pair(&en, &jp, 12577).is_err());
        assert!(decode_name_pair(&en, &jp, 9999).is_err());
        let mut drift = jp.clone();
        drift[14] ^= 0x20;
        assert!(decode_name_pair(&en, &drift, 12576).is_err());
        assert!(decode_name_pair(&en[..100], &jp, 12576).is_err());
    }
    fn record(jp: bool) -> Vec<u8> {
        let mut d = vec![0u8; RECORD_SIZE];
        d[..4].copy_from_slice(&12576u32.to_le_bytes());
        d[14..16].copy_from_slice(&1u16.to_le_bytes());
        d[16..18].copy_from_slice(&32u16.to_le_bytes());
        d[20..24].copy_from_slice(&0x4b77e6u32.to_le_bytes());
        let values: Vec<(u32, &[u8])> = if jp {
            vec![(0, b"name"), (0, b"description")]
        } else {
            vec![
                (0, b"Bronze Harness"),
                (1, b"gram"),
                (0, b"harness"),
                (0, b"harnesses"),
                (0, b"DEF:4"),
            ]
        };
        d[44..48].copy_from_slice(&(values.len() as u32).to_le_bytes());
        let mut start = 48 + values.len() * 8;
        for (i, (kind, value)) in values.into_iter().enumerate() {
            d[48 + i * 8..52 + i * 8].copy_from_slice(&((start - 44) as u32).to_le_bytes());
            d[52 + i * 8..56 + i * 8].copy_from_slice(&kind.to_le_bytes());
            if kind == 1 {
                start += 4;
            } else {
                d[start..start + 4].copy_from_slice(&1u32.to_le_bytes());
                d[start + 28..start + 28 + value.len()].copy_from_slice(value);
                start += 28 + value.len() + 1;
            }
        }
        d.iter_mut().for_each(|b| *b = b.rotate_left(5));
        d
    }
    fn with_description(description: &[u8]) -> Vec<u8> {
        let mut b = record(false);
        b.iter_mut().for_each(|v| *v = v.rotate_right(5));
        let at = 44 + word(&b, 48 + 4 * 8) as usize + 28;
        b[at..768].fill(0);
        b[at..at + description.len()].copy_from_slice(description);
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn attributes_owned_parser_accepts_signed_stats_and_rejects_unknown_latent_resource_effects() {
        let jp = record(true);
        let en = with_description(b"DEF:3 STR+5 INT+2 MND-2");
        let a = StatArmorRecord::decode_pair(&en, &jp, 12576).unwrap();
        assert_eq!(a.modifiers, [5, 0, 0, 0, 2, -2, 0]);
        assert_eq!(a.defense, 3);
        assert!(ArmorRecord::decode_pair(&en, &jp, 12576).is_err());
        for text in [
            b"MND+2 MND+2".as_slice(),
            b"MND+2 MP+3",
            b"Latent effect: MND+2",
            b"MND+0",
            b"MND+100",
            b"MND2",
            b"DEF:3",
            b"MND+2 garbage",
            b"MND+2;VIT+3",
        ] {
            assert!(StatArmorRecord::decode_pair(&with_description(text), &jp, 12576).is_err());
        }
    }
    #[test]
    fn rejects_bad_extents_offsets_identity_localization_and_unsupported_modifiers() {
        let en = record(false);
        let jp = record(true);
        let armor = ArmorRecord::decode_pair(&en, &jp, 12576).unwrap();
        assert_eq!((armor.defense, armor.slots, armor.level), (4, 32, 1));
        for change in 0..5 {
            let mut bad = en.clone();
            match change {
                0 => {
                    bad.pop();
                }
                1 => bad[0] ^= 1,
                2 => bad[14] ^= 1,
                3 => bad[48..52].fill(255),
                _ => {
                    let at = bad
                        .windows(5)
                        .position(|w| w == b"DEF:4".map(|b| b.rotate_left(5)))
                        .unwrap();
                    bad[at + 5] = b' '.rotate_left(5);
                }
            }
            assert!(ArmorRecord::decode_pair(&bad, &jp, 12576).is_err());
        }
    }
}
