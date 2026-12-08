//! Read-only PC model and motion tables in the owned client executable.
//!
//! The reference install has FIVE groups per equipment slot; later clients
//! append a SIXTH (new model ranges at the appended file slots), keep the
//! first four unchanged and fill the fifth weapon groups the reference one
//! reserves. [`gear_tables`] reads either layout and gives callers the five
//! groups; the client's lookup ([`GearTable::client_resolve`]) reaches only
//! the first four, so every model resolves to the same file on both. No
//! external gear table is embedded here.
//! Table addresses and contents come from the caller's bytes. These identities
//! describe source look rows; they do not enable gameplay appearances.

use crate::{FormatError, FormatResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LookRace {
    HumeMale = 1,
    HumeFemale,
    ElvaanMale,
    ElvaanFemale,
    TarutaruMale,
    TarutaruFemale,
    Mithra,
    Galka,
}
impl LookRace {
    pub const ALL: [Self; 8] = [
        Self::HumeMale,
        Self::HumeFemale,
        Self::ElvaanMale,
        Self::ElvaanFemale,
        Self::TarutaruMale,
        Self::TarutaruFemale,
        Self::Mithra,
        Self::Galka,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ModelSlot {
    Face,
    Head,
    Body,
    Hands,
    Legs,
    Feet,
    Main,
    Sub,
    Ranged,
}
impl ModelSlot {
    pub const ALL: [Self; 9] = [
        Self::Face,
        Self::Head,
        Self::Body,
        Self::Hands,
        Self::Legs,
        Self::Feet,
        Self::Main,
        Self::Sub,
        Self::Ranged,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Group {
    pub base_file_id: u32,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearTable {
    pub offset: usize,
    groups: [[Group; 5]; 9],
    /// The sixth group of each slot, on a client that has one (zero on the
    /// reference layout). Not used for resolution.
    appended: [Group; 9],
}

fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidCharacterMesh(reason)
}
fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

impl GearTable {
    /// A race table of the reference layout (five groups per slot).
    pub const BYTES: usize = 9 * 5 * 8;
    /// A race table of a later client (six groups per slot).
    pub const BYTES_APPENDED: usize = 9 * 6 * 8;

    /// A race table of the reference layout at `offset`.
    pub fn decode_at(bytes: &[u8], offset: usize) -> FormatResult<Self> {
        Self::decode_layout(bytes, offset, 5)
    }

    /// A race table at `offset` with `width` (5 or 6) groups per slot.
    pub fn decode_layout(bytes: &[u8], offset: usize, width: usize) -> FormatResult<Self> {
        if !(5..=6).contains(&width) {
            return Err(invalid("unknown gear table width"));
        }
        let end = offset
            .checked_add(9 * width * 8)
            .ok_or(invalid("gear table offset overflow"))?;
        let data = bytes
            .get(offset..end)
            .ok_or(invalid("truncated gear table"))?;
        let mut groups = [[Group::default(); 5]; 9];
        let mut appended = [Group::default(); 9];
        for (index, rows) in data.chunks_exact(width * 8).enumerate() {
            let mut total = 0u32;
            let mut read = [Group::default(); 6];
            for (group, row) in read.iter_mut().zip(rows.as_chunks::<8>().0) {
                *group = Group {
                    base_file_id: word(row),
                    count: word(&row[4..]),
                };
                total = total
                    .checked_add(group.count)
                    .ok_or(invalid("gear model count overflow"))?;
                if total > 4096
                    || (group.count == 0 && group.base_file_id != 0)
                    || group.base_file_id.checked_add(group.count).is_none()
                    || group.base_file_id > 1_000_000
                {
                    return Err(invalid("invalid gear model range"));
                }
            }
            if total == 0 || read[0].base_file_id == 0 {
                return Err(invalid("empty gear slot"));
            }
            groups[index].copy_from_slice(&read[..5]);
            appended[index] = read[5];
        }
        Ok(Self {
            offset,
            groups,
            appended,
        })
    }

    /// The sixth group of `slot`, on a client that has one.
    pub fn appended(&self, slot: ModelSlot) -> Group {
        self.appended[slot as usize]
    }

    pub fn groups(&self, slot: ModelSlot) -> &[Group; 5] {
        &self.groups[slot as usize]
    }

    /// A reserved group advances the model ordinal but resolves to no file.
    /// Model zero is a real table entry; it is not an invisible-slot verdict.
    pub fn resolve(&self, slot: ModelSlot, model: u16) -> Option<u32> {
        let mut remaining = u32::from(model);
        for group in self.groups(slot) {
            if remaining < group.count {
                return (group.base_file_id != 0).then(|| group.base_file_id + remaining);
            }
            remaining -= group.count;
        }
        None
    }

    /// The owned client's lookup: a model at or beyond the first four groups'
    /// total is replaced by model 0, so the fifth group is never reached.
    /// A group with base 0 still resolves to no file.
    pub fn client_resolve(&self, slot: ModelSlot, model: u16) -> Option<u32> {
        let reachable: u32 = self.groups(slot)[..4].iter().map(|g| g.count).sum();
        let model = if u32::from(model) >= reachable {
            0
        } else {
            model
        };
        self.resolve(slot, model)
    }
}

/// Locate the eight contiguous race tables: 360-byte rows on the reference
/// client, 432-byte rows (a sixth group per slot) on later ones. The layout
/// whose eight face rows all match is taken; an ambiguous anchor or an
/// unrecognised layout is refused. Face anchors are observations of the
/// reference build, unchanged in later ones.
pub fn gear_tables(bytes: &[u8]) -> FormatResult<[GearTable; 8]> {
    let found = [5, 6].map(|width| gear_tables_of(bytes, width));
    match found {
        [Ok(tables), Err(_)] | [Err(_), Ok(tables)] => Ok(tables),
        [Ok(_), Ok(_)] => Err(invalid("ambiguous gear table layout")),
        [Err(e), Err(_)] => Err(e),
    }
}

fn gear_tables_of(bytes: &[u8], width: usize) -> FormatResult<[GearTable; 8]> {
    const FACE_BASES: [u32; 8] = [7080, 10256, 13432, 16608, 19784, 22952, 23184, 26360];
    let signature = [7080u32.to_le_bytes(), 32u32.to_le_bytes()].concat();
    let offsets: Vec<_> = bytes
        .windows(8)
        .enumerate()
        .filter_map(|(at, b)| (b == signature).then_some(at))
        .collect();
    if offsets.len() != 1 {
        return Err(invalid("missing/ambiguous owned gear table anchor"));
    }
    let start = offsets[0];
    let mut out = Vec::with_capacity(8);
    for (i, face) in FACE_BASES.iter().enumerate() {
        let table = GearTable::decode_layout(bytes, start + i * 9 * width * 8, width)?;
        if table.appended(ModelSlot::Face) != Group::default()
            || table.groups(ModelSlot::Face)
                != &[
                    Group {
                        base_file_id: *face,
                        count: 32,
                    },
                    Group::default(),
                    Group::default(),
                    Group::default(),
                    Group::default(),
                ]
        {
            return Err(invalid("unrecognised owned race table layout"));
        }
        out.push(table);
    }
    out.try_into()
        .map_err(|_| invalid("incomplete race tables"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionCategory {
    Movement,
    Emote,
    Dance,
    Action,
    Fishing,
    Battle,
    DualMain,
    DualSub,
    WeaponSkill,
    WeaponSkillExtended,
}
impl MotionCategory {
    pub const ALL: [Self; 10] = [
        Self::Movement,
        Self::Emote,
        Self::Dance,
        Self::Action,
        Self::Fishing,
        Self::Battle,
        Self::DualMain,
        Self::DualSub,
        Self::WeaponSkill,
        Self::WeaponSkillExtended,
    ];
    fn anchor(self) -> u16 {
        match self {
            Self::Movement => 7072,
            Self::Emote => 10056,
            Self::Dance => 58041,
            Self::Action => 38603,
            Self::Fishing => 39307,
            Self::Battle => 9672,
            Self::DualMain => 40815,
            Self::DualSub => 40431,
            Self::WeaponSkill => 33227,
            Self::WeaponSkillExtended => 61451,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotionTable {
    pub offset: usize,
    pub bases: [u16; 8],
}

/// Original body/waist resource banks, read from the owned executable. These
/// are animation ordinals, never item, spell or weapon-skill IDs. Observed
/// 2026-10-23: nine body words, a zero word, then nine waist A/B pairs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotionBank {
    pub table: MotionTable,
    pub slots: u16,
    pub companions: [[u16; 2]; 8],
}
impl MotionBank {
    pub fn resources(&self, race: LookRace, ordinal: u16) -> FormatResult<[u16; 3]> {
        if ordinal >= self.slots {
            return Err(invalid("motion ordinal outside its bank"));
        }
        let index = race as usize - 1;
        let bases = [
            self.table.bases[index],
            self.companions[index][0],
            self.companions[index][1],
        ];
        let mut result = [0; 3];
        for (out, base) in result.iter_mut().zip(bases) {
            *out = base
                .checked_add(ordinal)
                .ok_or(invalid("motion resource overflow"))?;
        }
        Ok(result)
    }
}

pub fn motion_bank(bytes: &[u8], category: MotionCategory) -> FormatResult<MotionBank> {
    let slots = match category {
        MotionCategory::Battle => 128u16,
        MotionCategory::Action => 32,
        MotionCategory::WeaponSkill => 256,
        MotionCategory::WeaponSkillExtended => 16,
        // Stage S3p: the emote table is followed by its part-2 companion
        // pairs; observed base + 64 / + 128 on all eight bodies (the dance
        // bank sits at base + 32).
        MotionCategory::Emote => 64,
        _ => return Err(invalid("unverified companion-bank category")),
    };
    let table = motion_table(bytes, category)?;
    let end = table
        .offset
        .checked_add(56)
        .ok_or(invalid("motion bank extent overflow"))?;
    let data = bytes
        .get(table.offset..end)
        .ok_or(invalid("truncated motion companion table"))?;
    let half = |at| u16::from_le_bytes([data[at], data[at + 1]]);
    if half(18) != 0 || data[20..24] != data[24..28] {
        return Err(invalid("unknown motion companion row layout"));
    }
    let mut companions = [[0; 2]; 8];
    for (index, pair) in companions.iter_mut().enumerate() {
        for (variant, value) in pair.iter_mut().enumerate() {
            *value = half(24 + index * 4 + variant * 2);
            let expected = table.bases[index]
                .checked_add(slots * (variant as u16 + 1))
                .ok_or(invalid("motion companion base overflow"))?;
            if *value != expected || value.checked_add(slots - 1).is_none() {
                return Err(invalid("motion companion stride disagreement"));
            }
        }
    }
    Ok(MotionBank {
        table,
        slots,
        companions,
    })
}

/// Category bases only: an index is not a verified action name. In particular,
/// Tarutaru's shared movement skeleton does NOT imply shared emote banks.
pub fn motion_table(bytes: &[u8], category: MotionCategory) -> FormatResult<MotionTable> {
    let half = category.anchor().to_le_bytes();
    let signature = [half[0], half[1], half[0], half[1]];
    let candidates: Vec<_> = bytes
        .windows(4)
        .enumerate()
        .filter_map(|(offset, b)| {
            if b != signature {
                return None;
            }
            let data = bytes.get(offset + 2..offset + 18)?;
            let bases: [u16; 8] = std::array::from_fn(|i| {
                u16::from_le_bytes(data[i * 2..i * 2 + 2].try_into().unwrap())
            });
            // The owned movement table is followed by repeated fallback rows.
            // Only the two Tarutaru entries may share a base in a race table.
            let shape = !bases.contains(&0)
                && bases.windows(2).enumerate().all(|(i, p)| {
                    if i == 4 {
                        p[0] <= p[1]
                    } else {
                        p[0] < p[1]
                    }
                });
            shape.then_some(MotionTable { offset, bases })
        })
        .collect();
    if candidates.len() != 1 {
        return Err(invalid("missing/ambiguous motion table anchor"));
    }
    Ok(candidates.into_iter().next().unwrap())
}

/// Entries in each emote-code table (command ids 0..=96; observed, followed
/// by other data in the owned build).
pub const EMOTE_CODE_ENTRIES: usize = 97;
/// Location of the standing emote-code table in the owned executable's data
/// section; the reader validates the confirmed /bow and /wave joins.
pub const STANDING_EMOTE_CODES_VA: u32 = 0x1035_04a8;
/// Code values below this are plain animation codes; 0x7A..=0x7F are the
/// spec's special codes and −2 is "not allowed".
pub const EMOTE_SPECIAL_CODES: i16 = 0x7a;

/// File offset of a virtual address in a 32-bit PE image (section table).
pub fn pe_file_offset(bytes: &[u8], va: u32) -> FormatResult<usize> {
    let half = |at: usize| -> FormatResult<u16> {
        bytes
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .ok_or(invalid("truncated PE header"))
    };
    let long = |at: usize| -> FormatResult<u32> {
        bytes
            .get(at..at + 4)
            .map(word)
            .ok_or(invalid("truncated PE header"))
    };
    if bytes.get(..2) != Some(b"MZ") {
        return Err(invalid("not a PE image"));
    }
    let pe = long(0x3c)? as usize;
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0") || half(pe + 24)? != 0x10b {
        return Err(invalid("not a 32-bit PE image"));
    }
    let sections = usize::from(half(pe + 6)?);
    let optional = usize::from(half(pe + 20)?);
    let base = long(pe + 24 + 28)?;
    let rva = va.checked_sub(base).ok_or(invalid("address below image"))?;
    for index in 0..sections {
        let at = pe + 24 + optional + 40 * index;
        let (size, start, raw_size, raw) = (
            long(at + 8)?,
            long(at + 12)?,
            long(at + 16)?,
            long(at + 20)?,
        );
        if rva >= start && rva - start < raw_size.min(size) {
            return Ok((raw + (rva - start)) as usize);
        }
    }
    Err(invalid("address outside the PE sections"))
}

/// The owned standing emote-code table: command id → animation code c
/// (SPEC-pc-bodies §4.3). Checked against the two confirmed joins (/bow 1 →
/// c 0, /wave 8 → c 10) and the code range.
pub fn standing_emote_codes(bytes: &[u8]) -> FormatResult<[i16; EMOTE_CODE_ENTRIES]> {
    let at = pe_file_offset(bytes, STANDING_EMOTE_CODES_VA)?;
    let data = bytes
        .get(at..at + EMOTE_CODE_ENTRIES * 2)
        .ok_or(invalid("truncated emote-code table"))?;
    let codes: [i16; EMOTE_CODE_ENTRIES] =
        std::array::from_fn(|i| i16::from_le_bytes([data[i * 2], data[i * 2 + 1]]));
    if codes[1] != 0 || codes[8] != 10 || codes.iter().any(|c| *c != -2 && !(0..0x200).contains(c))
    {
        return Err(invalid("unrecognised emote-code table"));
    }
    Ok(codes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emote_codes_need_a_pe_image_with_the_confirmed_joins() {
        // A minimal PE32 image: one section mapping RVA 0x1000 at file 0x200.
        let base = 0x1000_0000u32;
        let rva = STANDING_EMOTE_CODES_VA - base;
        let mut b = vec![0u8; 0x200 + EMOTE_CODE_ENTRIES * 2];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b[0x46..0x48].copy_from_slice(&1u16.to_le_bytes());
        b[0x54..0x56].copy_from_slice(&0xe0u16.to_le_bytes());
        b[0x58..0x5a].copy_from_slice(&0x10bu16.to_le_bytes());
        b[0x58 + 28..0x58 + 32].copy_from_slice(&base.to_le_bytes());
        let section = 0x58 + 0xe0;
        let size = (EMOTE_CODE_ENTRIES * 2) as u32;
        for (at, v) in [(8, size), (12, rva), (16, size), (20, 0x200)] {
            b[section + at..section + at + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(pe_file_offset(&b, STANDING_EMOTE_CODES_VA).unwrap(), 0x200);
        assert!(standing_emote_codes(&b).is_err()); // /wave is not 10
        b[0x200 + 16..0x200 + 18].copy_from_slice(&10i16.to_le_bytes());
        let codes = standing_emote_codes(&b).unwrap();
        assert_eq!((codes[1], codes[8]), (0, 10));
        b[0x200 + 4..0x200 + 6].copy_from_slice(&(-3i16).to_le_bytes());
        assert!(standing_emote_codes(&b).is_err());
        assert!(standing_emote_codes(&b[..0x100]).is_err());
        assert!(pe_file_offset(&b, base).is_err());
    }
    fn bank_fixture(category: MotionCategory, slots: u16) -> Vec<u8> {
        let base = category.anchor();
        let bases: [u16; 8] = std::array::from_fn(|i| base + i as u16 * slots * 3);
        let mut words = vec![base];
        words.extend(bases);
        words.push(0);
        words.extend([base + slots, base + slots * 2]);
        for base in bases {
            words.extend([base + slots, base + slots * 2]);
        }
        words.into_iter().flat_map(u16::to_le_bytes).collect()
    }
    #[test]
    fn original_motion_banks_resolve_every_race_and_reject_invalid_ordinals() {
        for (category, slots) in [
            (MotionCategory::Battle, 128),
            (MotionCategory::Action, 32),
            (MotionCategory::WeaponSkill, 256),
            (MotionCategory::WeaponSkillExtended, 16),
        ] {
            let bytes = bank_fixture(category, slots);
            let bank = motion_bank(&bytes, category).unwrap();
            for race in LookRace::ALL {
                let base = category.anchor() + (race as u16 - 1) * slots * 3;
                assert_eq!(
                    bank.resources(race, 0).unwrap(),
                    [base, base + slots, base + slots * 2]
                );
                assert_eq!(
                    bank.resources(race, slots - 1).unwrap(),
                    [base + slots - 1, base + slots * 2 - 1, base + slots * 3 - 1]
                );
                assert!(bank.resources(race, slots).is_err());
                assert!(bank.resources(race, u16::MAX).is_err());
            }
            for end in 0..bytes.len() {
                assert!(motion_bank(&bytes[..end], category).is_err());
            }
            // Every byte belongs to a checked body, sentinel or companion row.
            for offset in 0..bytes.len() {
                let mut bad = bytes.clone();
                bad[offset] ^= 1;
                assert!(
                    motion_bank(&bad, category).is_err(),
                    "{category:?} byte {offset}"
                );
            }
            let duplicate = [bytes.clone(), bytes].concat();
            assert!(motion_bank(&duplicate, category).is_err());
        }
        assert!(motion_bank(
            &bank_fixture(MotionCategory::Action, 32),
            MotionCategory::Movement
        )
        .is_err());
    }
    fn table() -> Vec<u8> {
        let mut bytes = vec![0; GearTable::BYTES];
        for i in 0..9 {
            bytes[i * 40..i * 40 + 4].copy_from_slice(&(100u32 + i as u32 * 20).to_le_bytes());
            bytes[i * 40 + 4..i * 40 + 8].copy_from_slice(&10u32.to_le_bytes());
        }
        bytes[12..16].copy_from_slice(&5u32.to_le_bytes()); // reserved gap
        bytes[16..20].copy_from_slice(&1000u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&2u32.to_le_bytes());
        bytes
    }
    #[test]
    fn preserves_model_zero_reserved_gaps_and_slot_boundaries() {
        let t = GearTable::decode_at(&table(), 0).unwrap();
        assert_eq!(t.resolve(ModelSlot::Face, 0), Some(100));
        assert_eq!(t.resolve(ModelSlot::Face, 9), Some(109));
        assert_eq!(t.resolve(ModelSlot::Face, 10), None);
        assert_eq!(t.resolve(ModelSlot::Face, 14), None);
        assert_eq!(t.resolve(ModelSlot::Face, 15), Some(1000));
        assert_eq!(t.resolve(ModelSlot::Face, 17), None);
        assert_eq!(t.resolve(ModelSlot::Head, 0), Some(120));
    }
    #[test]
    fn client_lookup_never_reaches_the_fifth_group() {
        let mut bytes = table();
        // Head: groups (120,10), (0,0), (0,0), (0,0), (500,4).
        bytes[40 + 32..40 + 36].copy_from_slice(&500u32.to_le_bytes());
        bytes[40 + 36..40 + 40].copy_from_slice(&4u32.to_le_bytes());
        let t = GearTable::decode_at(&bytes, 0).unwrap();
        assert_eq!(t.resolve(ModelSlot::Head, 11), Some(501));
        assert_eq!(t.client_resolve(ModelSlot::Head, 9), Some(129));
        assert_eq!(t.client_resolve(ModelSlot::Head, 11), Some(120));
        assert_eq!(t.client_resolve(ModelSlot::Head, u16::MAX), Some(120));
        // Reserved groups inside the first four still resolve to no file.
        assert_eq!(t.client_resolve(ModelSlot::Face, 12), None);
        assert_eq!(t.client_resolve(ModelSlot::Face, 16), Some(1001));
        assert_eq!(t.client_resolve(ModelSlot::Face, 17), Some(100));
    }
    /// Eight race tables of `width` groups per slot after a 16-byte lead:
    /// each face slot its anchor row, every other slot five real groups and,
    /// on the six-wide layout, an appended sixth.
    fn races(width: usize) -> Vec<u8> {
        const FACES: [u32; 8] = [7080, 10256, 13432, 16608, 19784, 22952, 23184, 26360];
        let mut b = vec![0xaa; 16];
        for face in FACES {
            for slot in 0..9 {
                for group in 0..width {
                    let (base, count): (u32, u32) = match (slot, group) {
                        (0, 0) => (face, 32),
                        (0, _) => (0, 0),
                        (_, 5) => (102_961 + slot as u32 * 64, 64),
                        _ => (face + 1000 + slot as u32 * 100 + group as u32 * 10, 10),
                    };
                    b.extend(base.to_le_bytes());
                    b.extend(count.to_le_bytes());
                }
            }
        }
        b
    }

    #[test]
    fn both_gear_table_layouts_read_with_the_same_five_groups() {
        let five = gear_tables(&races(5)).unwrap();
        let six = gear_tables(&races(6)).unwrap();
        for (a, b) in five.iter().zip(&six) {
            for slot in ModelSlot::ALL {
                assert_eq!(a.groups(slot), b.groups(slot), "{slot:?}");
                assert_eq!(a.client_resolve(slot, 3), b.client_resolve(slot, 3));
                assert_eq!(a.appended(slot), Group::default());
            }
        }
        assert_eq!(
            six[0].appended(ModelSlot::Head),
            Group {
                base_file_id: 102_961 + 64,
                count: 64
            }
        );
        assert_eq!(six[1].offset - six[0].offset, GearTable::BYTES_APPENDED);
        assert_eq!(five[1].offset - five[0].offset, GearTable::BYTES);
        // Cut short, neither layout reads.
        let short = races(6);
        assert!(gear_tables(&short[..short.len() - 8]).is_err());
    }

    #[test]
    fn rejects_truncation_overflows_unknown_layouts_and_duplicate_anchors() {
        let b = table();
        for n in 0..b.len() {
            assert!(GearTable::decode_at(&b[..n], 0).is_err());
        }
        assert!(GearTable::decode_at(&b, usize::MAX).is_err());
        let mut bad = b;
        bad[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(GearTable::decode_at(&bad, 0).is_err());
        assert!(gear_tables(&bad).is_err());
        let mut motion = vec![0; 18];
        for (i, base) in [
            7072u16, 7072, 10248, 13424, 16600, 19776, 19776, 23176, 26352,
        ]
        .iter()
        .enumerate()
        {
            motion[i * 2..i * 2 + 2].copy_from_slice(&base.to_le_bytes());
        }
        assert_eq!(
            motion_table(&motion, MotionCategory::Movement)
                .unwrap()
                .bases[4..6],
            [19776; 2]
        );
        for n in 0..motion.len() {
            assert!(motion_table(&motion[..n], MotionCategory::Movement).is_err());
        }
        motion.extend_from_within(..);
        assert!(motion_table(&motion, MotionCategory::Movement).is_err());
    }
}
