//! Focused owned weapon resources, not retail combat formulas or equip rules.
//! Observed records are3072 bytes, byte-rotated left5. English records have
//! four strings plus a grammar word; Japanese records have two strings.
use crate::{FormatError, FormatResult};
pub const RECORD_SIZE: usize = 3072;
const LIMIT: usize = 768;
const HEADER: usize = 56;
#[derive(Debug, PartialEq, Eq)]
pub struct WeaponRecord {
    pub item_id: u32,
    /// Description-cross-checked base values; not final hit damage/time units.
    pub damage: u16,
    pub delay: u16,
    /// Observed fields with unverified gameplay semantics/bit assignments.
    pub level_raw: u16,
    pub slots_raw: u16,
    pub races_raw: u16,
    pub jobs_raw: u32,
    pub family_raw: u16,
    pub name_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
}
/// Description-cross-checked hand-to-hand additions. The raw fields include
/// fixed storage offsets (3 damage, 240 delay); those offsets do not establish
/// unarmed damage, a two-hand attack cycle, Martial Arts or retail formulas.
/// Kept separate from `WeaponRecord` so additions cannot become absolute stats.
#[derive(Debug, PartialEq, Eq)]
pub struct HandToHandRecord {
    pub item_id: u32,
    pub damage_bonus: u16,
    pub delay_bonus: u16,
    pub damage_raw: u16,
    pub delay_raw: u16,
    pub level_raw: u16,
    pub slots_raw: u16,
    pub races_raw: u16,
    pub jobs_raw: u32,
    pub family_raw: u16,
    pub name_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
}
fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidMessage(reason)
}
fn normalized(bytes: &[u8], expected: u32) -> FormatResult<Vec<u8>> {
    if bytes.len() != RECORD_SIZE {
        return Err(invalid("weapon record extent"));
    }
    let data: Vec<_> = bytes[..LIMIT].iter().map(|v| v.rotate_right(5)).collect();
    if word(&data, 0) != expected || !(16384..23040).contains(&expected) {
        return Err(invalid("weapon record identity"));
    }
    Ok(data)
}
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn strings(data: &[u8], types: &[u32]) -> FormatResult<Vec<Vec<u8>>> {
    if word(data, HEADER) as usize != types.len() {
        return Err(invalid("weapon descriptor count"));
    }
    let table_end = HEADER + 4 + types.len() * 8;
    let mut starts = Vec::new();
    for (i, kind) in types.iter().enumerate() {
        let at = HEADER + 4 + i * 8;
        let start = HEADER
            .checked_add(word(data, at) as usize)
            .ok_or(invalid("weapon offset overflow"))?;
        if word(data, at + 4) != *kind
            || start < table_end
            || start >= LIMIT
            || starts.last().is_some_and(|previous| *previous >= start)
        {
            return Err(invalid("weapon text offsets/types"));
        }
        starts.push(start);
    }
    if starts[0] != table_end {
        return Err(invalid("weapon first string offset"));
    }
    let mut text = Vec::new();
    for (i, start) in starts.iter().copied().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(LIMIT);
        if types[i] == 1 {
            if end != start + 4 {
                return Err(invalid("weapon grammar extent"));
            }
            continue; // Grammar value is not an equipment rule.
        }
        if end <= start + 28
            || word(data, start) != 1
            || data[start + 4..start + 28].iter().any(|v| *v != 0)
        {
            return Err(invalid("weapon string prefix"));
        }
        let bytes = &data[start + 28..end];
        let length = bytes
            .iter()
            .position(|v| *v == 0)
            .ok_or(invalid("unterminated weapon string"))?;
        if length == 0 {
            return Err(invalid("empty weapon string"));
        }
        text.push(bytes[..length].to_vec());
    }
    Ok(text)
}
fn number(bytes: &[u8]) -> FormatResult<(u16, usize)> {
    let digits = bytes.iter().take_while(|v| v.is_ascii_digit()).count();
    if digits == 0 {
        return Err(invalid("unsupported weapon stat text"));
    }
    let value = bytes[..digits]
        .iter()
        .try_fold(0u16, |n, digit| {
            n.checked_mul(10)
                .and_then(|n| n.checked_add(u16::from(digit - b'0')))
        })
        .ok_or(invalid("weapon stat text overflow"))?;
    Ok((value, digits))
}
impl WeaponRecord {
    /// Separate strict subset for ordinary progression equipment. The original
    /// decoder deliberately accepts descriptive suffixes for research callers;
    /// this API never silently drops their effects, including whitespace tails.
    pub fn decode_plain_english(bytes: &[u8], expected_item: u32) -> FormatResult<Self> {
        let record = Self::decode_english(bytes, expected_item)?;
        if record.description_bytes
            != format!("DMG:{} Delay:{}", record.damage, record.delay).as_bytes()
        {
            return Err(invalid("unsupported plain weapon description effect"));
        }
        Ok(record)
    }
    pub fn decode_plain_pair(
        english: &[u8],
        japanese: &[u8],
        expected_item: u32,
    ) -> FormatResult<Self> {
        Self::decode_pair(english, japanese, expected_item)?;
        Self::decode_plain_english(english, expected_item)
    }
    /// Absolute DMG/Delay descriptions only. Hand-to-hand additive descriptions,
    /// icons, model IDs and wider category layouts are deliberately unsupported.
    pub fn decode_english(bytes: &[u8], expected_item: u32) -> FormatResult<Self> {
        let data = normalized(bytes, expected_item)?;
        let mut text = strings(&data, &[0, 1, 0, 0, 0])?;
        let description = text.pop().unwrap();
        let tail = description
            .strip_prefix(b"DMG:")
            .ok_or(invalid("unsupported weapon damage text"))?;
        let (damage, used) = number(tail)?;
        let tail = tail[used..]
            .strip_prefix(b" Delay:")
            .ok_or(invalid("unsupported weapon delay text"))?;
        let (delay, used) = number(tail)?;
        let half = |at| u16::from_le_bytes(data[at..at + 2].try_into().unwrap());
        if damage == 0
            || delay == 0
            || damage != half(28)
            || delay != half(30)
            || tail.get(used).is_some_and(|v| !v.is_ascii_whitespace())
        {
            return Err(invalid("weapon description/numeric disagreement"));
        }
        Ok(Self {
            item_id: expected_item,
            damage,
            delay,
            level_raw: half(14),
            slots_raw: half(16),
            races_raw: half(18),
            jobs_raw: word(&data, 20),
            family_raw: half(34),
            name_bytes: text.remove(0),
            description_bytes: description,
        })
    }
    /// Check localized metadata parity and the JP two-string envelope. Japanese
    /// text is retained outside this API; no implicit job-mask interpretation.
    pub fn decode_pair(english: &[u8], japanese: &[u8], expected_item: u32) -> FormatResult<Self> {
        let en = normalized(english, expected_item)?;
        let jp = normalized(japanese, expected_item)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid("localized weapon metadata disagreement"));
        }
        strings(&jp, &[0, 0])?;
        Self::decode_english(english, expected_item)
    }
}

impl HandToHandRecord {
    /// Strict ordinary subset; DMG and delay remain additive bonuses. Research
    /// decode_english/decode_pair keep their existing suffix-accepting contract.
    pub fn decode_plain_english(bytes: &[u8], expected_item: u32) -> FormatResult<Self> {
        let record = Self::decode_english(bytes, expected_item)?;
        if record.description_bytes
            != format!("DMG:+{} Delay:+{}", record.damage_bonus, record.delay_bonus).as_bytes()
        {
            return Err(invalid("unsupported plain hand-to-hand description effect"));
        }
        Ok(record)
    }
    pub fn decode_plain_pair(
        english: &[u8],
        japanese: &[u8],
        expected_item: u32,
    ) -> FormatResult<Self> {
        Self::decode_pair(english, japanese, expected_item)?;
        Self::decode_plain_english(english, expected_item)
    }
    /// Supported English `DMG:+n Delay:+n` descriptions, including zero additions.
    /// Mixed-sign descriptions and other families fail instead of being guessed.
    pub fn decode_english(bytes: &[u8], expected_item: u32) -> FormatResult<Self> {
        let data = normalized(bytes, expected_item)?;
        let mut text = strings(&data, &[0, 1, 0, 0, 0])?;
        let description = text.pop().unwrap();
        let tail = description
            .strip_prefix(b"DMG:+")
            .ok_or(invalid("unsupported hand-to-hand damage text"))?;
        let (damage_bonus, used) = number(tail)?;
        let tail = tail[used..]
            .strip_prefix(b" Delay:+")
            .ok_or(invalid("unsupported hand-to-hand delay text"))?;
        let (delay_bonus, used) = number(tail)?;
        let half = |at| u16::from_le_bytes(data[at..at + 2].try_into().unwrap());
        if damage_bonus.checked_add(3) != Some(half(28))
            || delay_bonus.checked_add(240) != Some(half(30))
            || half(34) != 1
            || tail.get(used).is_some_and(|v| !v.is_ascii_whitespace())
        {
            return Err(invalid("hand-to-hand description/numeric disagreement"));
        }
        Ok(Self {
            item_id: expected_item,
            damage_bonus,
            delay_bonus,
            damage_raw: half(28),
            delay_raw: half(30),
            level_raw: half(14),
            slots_raw: half(16),
            races_raw: half(18),
            jobs_raw: word(&data, 20),
            family_raw: half(34),
            name_bytes: text.remove(0),
            description_bytes: description,
        })
    }
    /// Require the same localized prefix and bounded JP two-string envelope as
    /// absolute weapons. No Japanese stat-text or equip-rule inference is made.
    pub fn decode_pair(english: &[u8], japanese: &[u8], expected_item: u32) -> FormatResult<Self> {
        let en = normalized(english, expected_item)?;
        let jp = normalized(japanese, expected_item)?;
        if en[..HEADER] != jp[..HEADER] {
            return Err(invalid("localized hand-to-hand metadata disagreement"));
        }
        strings(&jp, &[0, 0])?;
        Self::decode_english(english, expected_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(english: bool) -> Vec<u8> {
        fixture_stats(english, 16535, 6, 231, 3, b"DMG:6 Delay:231")
    }
    fn fixture_stats(
        english: bool,
        item: u32,
        damage: u16,
        delay: u16,
        family: u16,
        description: &[u8],
    ) -> Vec<u8> {
        let mut b = vec![0u8; RECORD_SIZE];
        b[..4].copy_from_slice(&item.to_le_bytes());
        b[14..16].copy_from_slice(&1u16.to_le_bytes());
        b[28..30].copy_from_slice(&damage.to_le_bytes());
        b[30..32].copy_from_slice(&delay.to_le_bytes());
        b[34..36].copy_from_slice(&family.to_le_bytes());
        let fields: Vec<(u32, &[u8])> = if english {
            vec![
                (0, b"Test Sword"),
                (1, b""),
                (0, b"test sword"),
                (0, b"test swords"),
                (0, description),
            ]
        } else {
            vec![(0, b"Test"), (0, b"Description")]
        };
        b[HEADER..HEADER + 4].copy_from_slice(&(fields.len() as u32).to_le_bytes());
        let mut start = HEADER + 4 + fields.len() * 8;
        for (i, (kind, text)) in fields.iter().enumerate() {
            let at = HEADER + 4 + i * 8;
            b[at..at + 4].copy_from_slice(&((start - HEADER) as u32).to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&kind.to_le_bytes());
            if *kind == 1 {
                start += 4;
            } else {
                b[start..start + 4].copy_from_slice(&1u32.to_le_bytes());
                b[start + 28..start + 28 + text.len()].copy_from_slice(text);
                start += (28 + text.len() + 1).next_multiple_of(4);
            }
        }
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn progression_weapon_plain_decoders_reject_effect_suffixes_without_changing_research_contract()
    {
        for suffix in [
            " Accuracy+3",
            "\nHP+120",
            " Latent effect: DMG:90",
            " Enchantment: Cure",
            " ",
            "\n",
        ] {
            let description = format!("DMG:6 Delay:231{suffix}");
            let en = fixture_stats(true, 16535, 6, 231, 3, description.as_bytes());
            let jp = fixture_stats(false, 16535, 6, 231, 3, b"Description");
            assert!(WeaponRecord::decode_pair(&en, &jp, 16535).is_ok());
            assert!(WeaponRecord::decode_plain_english(&en, 16535).is_err());
            assert!(WeaponRecord::decode_plain_pair(&en, &jp, 16535).is_err());
            let description = format!("DMG:+1 Delay:+48{suffix}");
            let en = fixture_stats(true, 16385, 4, 288, 1, description.as_bytes());
            let jp = fixture_stats(false, 16385, 4, 288, 1, b"Description");
            assert!(HandToHandRecord::decode_pair(&en, &jp, 16385).is_ok());
            assert!(HandToHandRecord::decode_plain_english(&en, 16385).is_err());
            assert!(HandToHandRecord::decode_plain_pair(&en, &jp, 16385).is_err());
        }
        assert!(WeaponRecord::decode_plain_pair(&fixture(true), &fixture(false), 16535).is_ok());
        let en = fixture_stats(true, 16385, 4, 288, 1, b"DMG:+1 Delay:+48");
        let mut jp = fixture_stats(false, 16385, 4, 288, 1, b"Description");
        assert!(HandToHandRecord::decode_plain_pair(&en, &jp, 16385).is_ok());
        jp[20] ^= 1;
        assert!(HandToHandRecord::decode_plain_pair(&en, &jp, 16385).is_err());
        assert!(WeaponRecord::decode_plain_english(&fixture(true), 16534).is_err());
    }
    #[test]
    fn hand_to_hand_additions_are_distinct_from_absolute_stats() {
        for (damage, delay, description) in [
            (1, 48, &b"DMG:+1 Delay:+48 Accuracy+3"[..]),
            (0, 40, &b"DMG:+0 Delay:+40 Accuracy+3"[..]),
            (0, 0, &b"DMG:+0 Delay:+0"[..]),
            (112, 81, &b"DMG:+112 Delay:+81\nHP+120"[..]),
        ] {
            let en = fixture_stats(true, 16385, damage + 3, delay + 240, 1, description);
            let jp = fixture_stats(false, 16385, damage + 3, delay + 240, 1, description);
            let record = HandToHandRecord::decode_pair(&en, &jp, 16385).unwrap();
            assert_eq!((record.damage_bonus, record.delay_bonus), (damage, delay));
            assert_eq!(
                (record.damage_raw, record.delay_raw),
                (damage + 3, delay + 240)
            );
            assert_eq!(record.description_bytes, description);
            assert!(WeaponRecord::decode_pair(&en, &jp, 16385).is_err());
        }
        assert!(HandToHandRecord::decode_english(&fixture(true), 16535).is_err());
    }
    #[test]
    fn hand_to_hand_rejects_ambiguous_text_corruption_and_overflow() {
        for description in [
            &b"DMG:+1 Delay:48"[..],
            &b"DMG:1 Delay:+48"[..],
            &b"DMG:+-1 Delay:+48"[..],
            &b"DMG:+1 Delay:+"[..],
            &b"DMG:+1 Delay:+48x"[..],
            &b"DMG:+65535 Delay:+48"[..],
            &b"DMG:+1 Delay:+65535"[..],
            &b"DMG:+65536 Delay:+48"[..],
        ] {
            let en = fixture_stats(true, 16385, 4, 288, 1, description);
            assert!(HandToHandRecord::decode_english(&en, 16385).is_err());
        }
        let en = fixture_stats(true, 16385, 4, 288, 1, b"DMG:+1 Delay:+48");
        assert!(HandToHandRecord::decode_english(&en, 16386).is_err());
        assert!(HandToHandRecord::decode_english(&en[..RECORD_SIZE - 1], 16385).is_err());
        for at in [0, 28, 30, 34, 56, 60, 64, 68, 72, 100, 104] {
            let mut bad = en.clone();
            bad[at] ^= 1;
            assert!(
                HandToHandRecord::decode_english(&bad, 16385).is_err(),
                "offset {at}"
            );
        }
        let mut jp = fixture_stats(false, 16385, 4, 288, 1, b"DMG:+1 Delay:+48");
        jp[20] ^= 1;
        assert!(HandToHandRecord::decode_pair(&en, &jp, 16385).is_err());
        let wrong_family = fixture_stats(true, 16385, 4, 288, 2, b"DMG:+1 Delay:+48");
        assert!(HandToHandRecord::decode_english(&wrong_family, 16385).is_err());
    }
    #[test]
    fn owned_hand_to_hand_pairs_match_additions_when_available() {
        use std::io::Read;
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let mut en = std::fs::File::open(root.join("ROM/118/108.DAT")).unwrap();
        let mut jp = std::fs::File::open(root.join("ROM/0/6.DAT")).unwrap();
        // Items 21518 and 21519 are hand-to-hand weapons added after the
        // 2017-2018 PlayOnline install (docs/DEVELOPMENT.md) was cut; the 2025
        // Steam install the count was first taken on has them. Either install
        // must carry both or neither, and the other 322 must match.
        const LATER_ITEMS: [u32; 2] = [21518, 21519];
        let mut later = Vec::new();
        let mut supported = 0;
        let mut mixed = Vec::new();
        for item in 16384..23040 {
            let mut a = vec![0; RECORD_SIZE];
            let mut b = vec![0; RECORD_SIZE];
            en.read_exact(&mut a).unwrap();
            jp.read_exact(&mut b).unwrap();
            let data = normalized(&a, item).unwrap();
            let text = strings(&data, &[0, 1, 0, 0, 0]).unwrap();
            if !text.last().unwrap().starts_with(b"DMG:+") {
                continue;
            }
            if item == 21513 {
                assert!(HandToHandRecord::decode_pair(&a, &b, item).is_err());
                mixed.push(item);
                continue;
            }
            let record = HandToHandRecord::decode_pair(&a, &b, item).unwrap();
            assert!(WeaponRecord::decode_pair(&a, &b, item).is_err());
            supported += 1;
            if LATER_ITEMS.contains(&item) {
                later.push(item);
            }
            let expected = match item {
                16385 => Some(("Cesti", 1, 48, 1, 0x80be6)),
                16390 => Some(("Bronze Knuckles", 2, 96, 5, 0x803e6)),
                16405 => Some(("Cat Baghnakhs", 2, 60, 1, 0xc2366)),
                16443 => Some(("Fruit Punches", 0, 40, 1, 0x4)),
                20534 => Some(("Nyepel", 112, 81, 99, 0x4)),
                _ => None,
            };
            if let Some((name, damage, delay, level, jobs)) = expected {
                assert_eq!(record.name_bytes, name.as_bytes());
                assert_eq!(
                    (
                        record.damage_bonus,
                        record.delay_bonus,
                        record.level_raw,
                        record.jobs_raw
                    ),
                    (damage, delay, level, jobs)
                );
            }
        }
        assert!(later.is_empty() || later == LATER_ITEMS, "{later:?}");
        assert_eq!(supported, 322 + later.len());
        assert_eq!(mixed, [21513]);
    }
    #[test]
    fn bounded_descriptors_stats_and_localized_identity_are_cross_checked() {
        let en = fixture(true);
        let jp = fixture(false);
        let record = WeaponRecord::decode_pair(&en, &jp, 16535).unwrap();
        assert_eq!((record.damage, record.delay, record.level_raw), (6, 231, 1));
        assert_eq!(record.name_bytes, b"Test Sword");
        assert_eq!(record.description_bytes, b"DMG:6 Delay:231");
        assert!(WeaponRecord::decode_english(&en, 16534).is_err());
        assert!(WeaponRecord::decode_english(&en[..RECORD_SIZE - 1], 16535).is_err());
        for at in [0, 28, 30, 56, 60, 64, 68, 72, 100, 104] {
            let mut bad = en.clone();
            bad[at] ^= 1;
            assert!(
                WeaponRecord::decode_english(&bad, 16535).is_err(),
                "offset {at}"
            );
        }
        let mut mismatch = jp.clone();
        mismatch[20] ^= 1;
        assert!(WeaponRecord::decode_pair(&en, &mismatch, 16535).is_err());
        let mut beyond = en.clone();
        beyond[60..64].fill(255);
        assert!(WeaponRecord::decode_english(&beyond, 16535).is_err());
        let mut unterminated = en.clone();
        // Replace the entire final string body, including its first terminator.
        let data: Vec<_> = en[..LIMIT].iter().map(|v| v.rotate_right(5)).collect();
        let at = HEADER + word(&data, 92) as usize + 28;
        unterminated[at..LIMIT].fill(b'A'.rotate_left(5));
        assert!(WeaponRecord::decode_english(&unterminated, 16535).is_err());
    }
    #[test]
    fn owned_weapon_pairs_match_descriptions_when_available() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        assert_eq!(tables.resolve(6).unwrap().relative_path(), "ROM/0/6.DAT");
        assert_eq!(
            tables.resolve(75).unwrap().relative_path(),
            "ROM/118/108.DAT"
        );
        let mut jp = std::fs::File::open(root.join("ROM/0/6.DAT")).unwrap();
        let mut en = std::fs::File::open(root.join("ROM/118/108.DAT")).unwrap();
        for item in 16384..23040 {
            let mut a = vec![0; RECORD_SIZE];
            let mut b = vec![0; RECORD_SIZE];
            jp.read_exact(&mut a).unwrap();
            en.read_exact(&mut b).unwrap();
            let a = normalized(&a, item).unwrap();
            let b = normalized(&b, item).unwrap();
            assert_eq!(a[..HEADER], b[..HEADER], "item {item}");
            assert_eq!((word(&a, HEADER), word(&b, HEADER)), (2, 5));
        }

        let read = |relative: &str, item: u32| {
            let mut f = std::fs::File::open(root.join(relative)).unwrap();
            assert_eq!(f.metadata().unwrap().len(), 6656 * RECORD_SIZE as u64);
            f.seek(SeekFrom::Start(
                u64::from(item - 16384) * RECORD_SIZE as u64,
            ))
            .unwrap();
            let mut b = vec![0; RECORD_SIZE];
            f.read_exact(&mut b).unwrap();
            b
        };
        for (id, name, damage, delay) in [
            (16465, "Bronze Knife", 4, 195),
            (16482, "Onion Dagger", 3, 193),
            (16534, "Onion Sword", 5, 228),
            (16535, "Bronze Sword", 6, 231),
            (17068, "Onion Rod", 3, 288),
            (17104, "Onion Staff", 4, 366),
        ] {
            let en = read("ROM/118/108.DAT", id);
            let jp = read("ROM/0/6.DAT", id);
            let record = WeaponRecord::decode_pair(&en, &jp, id).unwrap();
            assert_eq!(record.name_bytes, name.as_bytes());
            assert_eq!((record.damage, record.delay), (damage, delay));
            assert_eq!(record.level_raw, 1);
        }
        assert!(
            WeaponRecord::decode_english(&read("ROM/118/108.DAT", 16385), 16385).is_err(),
            "additive hand-to-hand values need a separate verified interpretation"
        );
    }
}
