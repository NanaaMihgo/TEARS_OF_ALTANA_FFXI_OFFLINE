//! Owned item records for the item windows (re732): the common header
//! words, the equipment words, the English texts and the 32 px icon.
//!
//! Clean-room, from the user's owned item tables (observed on every record
//! read by the re732 bake):
//! - every table is a flat array of 0xC00-byte records, row = id - base,
//!   each byte rotated left by 5 (as the other item readers here);
//! - the record starts with the id word, then u16 flags, u16 stack size,
//!   u16 type, u16 resource and u16 targets;
//! - armor and weapon records go on with u16 level, u16 slot bits, u16 race
//!   bits and the u32 job bits (bit n = job n);
//! - weapon records hold the damage, delay and skill words at +28/+30/+34;
//! - the English strings (name, grammar word, singular, plural,
//!   description) follow the kind's header (24, 28, 44 or 56 bytes);
//! - at +0x280 a u32 length precedes an uncompressed image record
//!   ([`crate::status_icon::image`]): a 32x32 8-bit icon.
//!
//! Flag meanings used by the item windows: 0x8000 Rare, 0x4000 Ex (both
//! checked against owned items the client shows with those tags, e.g. the
//! three chest keys carry both).
//!
//! re795, the later tables (observed on the PlayOnline reference install):
//! - Armor 2 (logical file 55668, ids 23040-28671, 5632 rows) has the base
//!   armor layout exactly: the 44-byte header, the same level, slot, race
//!   and job words (bit 21 Geomancer, bit 22 Rune Fencer);
//! - the item level is the byte at +38 of an armor record and +50 of a
//!   weapon record: 0 below level 99, 100-119 on item-level gear (the
//!   Geomancy, Bagua, Runeist and Futhark +2 sets hold 119, the base relics
//!   109), checked on both Armor tables and the Weapons table;
//! - the table the plan calls Armor 3 (logical file 55667, ids
//!   28672-29695, 1024 rows) holds no equipment on this install: it is the
//!   Maze Monger tabulae, runes, vouchers and storage slips (types 22-27 and
//!   1), with an 84-byte header. Its texts decode; its equipment words are
//!   zero.
use crate::{FormatError, FormatResult};

pub const RECORD_SIZE: usize = 0xC00;
/// The image record's length word.
pub const ICON_AT: usize = 0x280;

/// The width of a record of a later client's tables (Ver.30261204_0).
pub const WIDE_RECORD_SIZE: usize = 0x1400;

/// A record of an item table in the original layout ([`RECORD_SIZE`]
/// bytes, stored rotated as the tables are): `record` itself when it is
/// that, or a later client's [`WIDE_RECORD_SIZE`] record converted. That
/// layout inserts a 16-bit field after the flags (offset 4): the fields from
/// offset 6 sit 2 bytes later, from the 32-bit job mask at offset 20 on 4
/// bytes later, and the texts start 4 bytes later (Usable records: 2
/// throughout, Armor 3 records: 2 up to offset 16; their padding takes the
/// rest and their texts stay where they were); the
/// 32x32 icon stays at [`ICON_AT`], and the bytes past [`RECORD_SIZE`] are
/// left out. ENGINE: observed on owned tables of both clients (the same
/// records decode to the same names, descriptions, levels and jobs).
pub fn original(record: &[u8], kind: Kind) -> Option<std::borrow::Cow<'_, [u8]>> {
    match record.len() {
        RECORD_SIZE => Some(std::borrow::Cow::Borrowed(record)),
        WIDE_RECORD_SIZE => {
            let d: Vec<u8> = record.iter().map(|v| v.rotate_right(5)).collect();
            let old = kind.header();
            // Where the wide record holds the byte at `off` of the original.
            let (src, new): (fn(usize) -> usize, usize) = match kind {
                Kind::Usable => (|off| off + 2, old),
                Kind::Armor3 => (|off| if off < 16 { off + 2 } else { off }, old),
                _ => (|off| if off < 20 { off + 2 } else { off + 4 }, old + 4),
            };
            let mut o = vec![0u8; RECORD_SIZE];
            o[..6].copy_from_slice(&d[..6]);
            for (off, byte) in o.iter_mut().enumerate().take(old).skip(6) {
                if src(off) < new {
                    *byte = d[src(off)];
                }
            }
            let texts = ICON_AT - new;
            o[old..old + texts].copy_from_slice(&d[new..ICON_AT]);
            o[ICON_AT..].copy_from_slice(&d[ICON_AT..RECORD_SIZE]);
            Some(std::borrow::Cow::Owned(
                o.iter().map(|v| v.rotate_left(5)).collect(),
            ))
        }
        _ => None,
    }
}

/// Record `row` of the item table file `path` (`rows` records of `kind`,
/// either width), in the original layout ([`original`]).
pub fn read_record(
    path: &std::path::Path,
    rows: u32,
    row: u32,
    kind: Kind,
) -> FormatResult<[u8; RECORD_SIZE]> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let stride = stride(file.metadata()?.len(), rows)
        .ok_or(FormatError::InvalidMessage("item table extent"))?;
    if row >= rows {
        return Err(FormatError::InvalidMessage("item table row"));
    }
    file.seek(SeekFrom::Start(u64::from(row) * stride as u64))?;
    let mut bytes = vec![0; stride];
    file.read_exact(&mut bytes)?;
    let record = original(&bytes, kind).ok_or(FormatError::InvalidMessage("item record width"))?;
    let mut out = [0; RECORD_SIZE];
    out.copy_from_slice(&record);
    Ok(out)
}

/// The bytes one record takes in an item table of `len` bytes holding
/// `rows` records: [`RECORD_SIZE`] on the reference client; a later client
/// (Ver.30261204_0) stores 0x1400-byte records whose first [`RECORD_SIZE`]
/// bytes keep this layout (the 32x32 icon still at [`ICON_AT`]). `None` for
/// a table that is not `rows` whole records of at least [`RECORD_SIZE`]
/// bytes in 1 KiB steps.
pub fn stride(len: u64, rows: u32) -> Option<usize> {
    let rows = u64::from(rows);
    if rows == 0 || !len.is_multiple_of(rows) {
        return None;
    }
    let size = usize::try_from(len / rows).ok()?;
    (size >= RECORD_SIZE && size.is_multiple_of(0x400)).then_some(size)
}
pub const RARE: u16 = 0x8000;
pub const EX: u16 = 0x4000;

/// The owned table kinds the engine's items come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    General,
    Usable,
    Armor,
    Weapon,
    /// re795: Armor 2 (logical file 55668).
    Armor2,
    /// re795: the "Armor 3" table (logical file 55667); Maze Monger items on
    /// the reference install, no equipment.
    Armor3,
    /// The automaton heads, frames and attachments (logical file 77): the
    /// General layout.
    Attachment,
    /// The second General table (logical file 55671): the Trust ciphers and
    /// the materials added from Adoulin on, in the General layout.
    General2,
}

impl Kind {
    /// The four base tables the item windows bake (unchanged by re795).
    pub const ALL: [Self; 4] = [Self::General, Self::Usable, Self::Armor, Self::Weapon];
    /// re795: the later tables, read beside the base ones.
    pub const LATER: [Self; 4] = [Self::Armor2, Self::Armor3, Self::Attachment, Self::General2];
    /// Every table: the base ones, then the later ones.
    pub const EVERY: [Self; 8] = [
        Self::General,
        Self::Usable,
        Self::Armor,
        Self::Weapon,
        Self::Armor2,
        Self::Armor3,
        Self::Attachment,
        Self::General2,
    ];
    /// (first id, row count, English logical file).
    pub fn table(self) -> (u32, u32, u32) {
        match self {
            Self::General => (0, 4096, 73),
            Self::Usable => (4096, 4096, 74),
            Self::Armor => (10240, 6144, 76),
            Self::Weapon => (16384, 6656, 75),
            Self::Armor2 => (23040, 5632, 55668),
            Self::Armor3 => (28672, 1024, 55667),
            Self::Attachment => (8192, 512, 77),
            Self::General2 => (8704, 1536, 55671),
        }
    }
    fn header(self) -> usize {
        match self {
            Self::General | Self::Attachment | Self::General2 => 24,
            Self::Usable => 28,
            Self::Armor | Self::Armor2 => 44,
            Self::Weapon => 56,
            Self::Armor3 => 84,
        }
    }
    /// The kind whose base table holds `id` ([`Self::ALL`]; the later tables
    /// answer through [`Self::of_any`]).
    pub fn of(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|k| {
            let (base, rows, _) = k.table();
            (base..base + rows).contains(&id)
        })
    }
    /// The kind whose table, base or later, holds `id`.
    pub fn of_any(id: u32) -> Option<Self> {
        Self::of(id).or_else(|| {
            Self::LATER.into_iter().find(|k| {
                let (base, rows, _) = k.table();
                (base..base + rows).contains(&id)
            })
        })
    }
    pub fn equipment(self) -> bool {
        matches!(self, Self::Armor | Self::Weapon | Self::Armor2)
    }
    /// The byte holding the item level of an equipment record.
    fn item_level_at(self) -> Option<usize> {
        match self {
            Self::Armor | Self::Armor2 => Some(38),
            Self::Weapon => Some(50),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRecord {
    pub id: u32,
    pub kind: Kind,
    pub flags: u16,
    pub stack: u16,
    /// Equipment only (0 otherwise).
    pub level: u16,
    pub slots: u16,
    pub races: u16,
    pub jobs: u32,
    /// Weapons only: damage, delay and skill.
    pub damage: u16,
    pub delay: u16,
    pub skill: u8,
    /// re795: the item level (100-119 on item-level gear; 0 otherwise and
    /// on records that are not equipment).
    pub item_level: u8,
    pub name: Vec<u8>,
    pub singular: Vec<u8>,
    pub description: Vec<u8>,
    pub icon: crate::status_icon::Icon,
}

fn word(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}
fn half(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(d[at..at + 2].try_into().unwrap())
}

impl ItemRecord {
    /// Decode the stored (rotated) English record of `id` from its table.
    pub fn decode(bytes: &[u8], id: u32) -> FormatResult<Self> {
        let kind =
            Kind::of_any(id).ok_or(FormatError::InvalidMessage("item id outside the tables"))?;
        if bytes.len() != RECORD_SIZE {
            return Err(FormatError::InvalidMessage("item record extent"));
        }
        let d: Vec<u8> = bytes.iter().map(|v| v.rotate_right(5)).collect();
        if word(&d, 0) != id {
            return Err(FormatError::InvalidMessage("item record identity"));
        }
        let (texts, _) = crate::general_item::strings(&d, &[0, 1, 0, 0, 0], kind.header())?;
        let mut texts = texts.into_iter();
        let (name, singular, _plural, description) = (
            texts.next().unwrap(),
            texts.next().unwrap(),
            texts.next().unwrap(),
            texts.next().unwrap(),
        );
        let length = word(&d, ICON_AT) as usize;
        let image = d
            .get(ICON_AT + 4..ICON_AT + 4 + length)
            .ok_or(FormatError::InvalidMessage("item icon extent"))?;
        let icon = crate::status_icon::image(image)?;
        if icon.width != 32 || icon.height != 32 {
            return Err(FormatError::InvalidMessage("item icon is not 32x32"));
        }
        let equipment = kind.equipment();
        let weapon = kind == Kind::Weapon;
        Ok(Self {
            id,
            kind,
            flags: half(&d, 4),
            stack: half(&d, 6),
            level: if equipment { half(&d, 14) } else { 0 },
            slots: if equipment { half(&d, 16) } else { 0 },
            races: if equipment { half(&d, 18) } else { 0 },
            jobs: if equipment { word(&d, 20) } else { 0 },
            damage: if weapon { half(&d, 28) } else { 0 },
            delay: if weapon { half(&d, 30) } else { 0 },
            skill: if weapon { d[34] } else { 0 },
            item_level: kind.item_level_at().map_or(0, |at| d[at]),
            name,
            singular,
            description,
            icon,
        })
    }
    pub fn rare(&self) -> bool {
        self.flags & RARE != 0
    }
    pub fn ex(&self) -> bool {
        self.flags & EX != 0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_later_clients_wider_records_keep_the_layout_in_their_first_bytes() {
        assert_eq!(stride(4096 * 0xC00, 4096), Some(0xC00));
        assert_eq!(stride(4096 * 0x1400, 4096), Some(0x1400));
        assert_eq!(stride(4096 * 0x1400 + 2048, 4096), None);
        assert_eq!(stride(4096 * 0x800, 4096), None);
        assert_eq!(stride(0, 0), None);
    }

    use super::*;

    /// An authored record: id, header words, the five English strings and a
    /// 2-colour 32x32 icon, stored rotated as the owned tables are.
    pub(crate) fn fixture(id: u32, flags: u16, description: &[u8]) -> Vec<u8> {
        let kind = Kind::of_any(id).unwrap();
        let mut d = vec![0u8; RECORD_SIZE];
        d[..4].copy_from_slice(&id.to_le_bytes());
        d[4..6].copy_from_slice(&flags.to_le_bytes());
        d[6..8].copy_from_slice(&12u16.to_le_bytes());
        if kind.equipment() {
            d[14..16].copy_from_slice(&7u16.to_le_bytes());
            d[16..18].copy_from_slice(&0x10u16.to_le_bytes());
            d[18..20].copy_from_slice(&0x1feu16.to_le_bytes());
            d[20..24].copy_from_slice(&0x2u32.to_le_bytes());
        }
        if kind == Kind::Weapon {
            d[28..30].copy_from_slice(&6u16.to_le_bytes());
            d[30..32].copy_from_slice(&231u16.to_le_bytes());
            d[34] = 3;
        }
        let h = kind.header();
        let kinds = [0u32, 1, 0, 0, 0];
        d[h..h + 4].copy_from_slice(&5u32.to_le_bytes());
        let mut at = 4 + kinds.len() * 8;
        let texts: [&[u8]; 4] = [b"Thing", b"thing", b"things", description];
        let mut t = texts.iter();
        for (i, k) in kinds.iter().enumerate() {
            let e = h + 4 + i * 8;
            d[e..e + 4].copy_from_slice(&(at as u32).to_le_bytes());
            d[e + 4..e + 8].copy_from_slice(&k.to_le_bytes());
            if *k == 1 {
                at += 4;
            } else {
                let s = h + at;
                d[s..s + 4].copy_from_slice(&1u32.to_le_bytes());
                let text = t.next().unwrap();
                d[s + 28..s + 28 + text.len()].copy_from_slice(text);
                at += 28 + text.len() + 4;
            }
        }
        let mut img = vec![0x91u8];
        img.extend(b"item    item0001");
        for v in [40u32, 32, 32] {
            img.extend(v.to_le_bytes());
        }
        img.extend(1u16.to_le_bytes());
        img.extend(8u16.to_le_bytes());
        img.extend([0u8; 24]);
        let mut palette = vec![0u8; 1024];
        palette[4..8].copy_from_slice(&[0x10, 0x20, 0x30, 0x80]);
        img.extend(palette);
        img.extend((0..1024).map(|i| u8::from(i < 32)));
        d[ICON_AT..ICON_AT + 4].copy_from_slice(&(img.len() as u32).to_le_bytes());
        d[ICON_AT + 4..ICON_AT + 4 + img.len()].copy_from_slice(&img);
        d.iter().map(|v| v.rotate_left(5)).collect()
    }

    #[test]
    fn decodes_header_equipment_words_texts_and_icon_of_each_kind() {
        let r = ItemRecord::decode(&fixture(922, 0x0004, b"A made-up line.\n"), 922).unwrap();
        assert_eq!(
            (r.kind, r.stack, r.level, r.jobs),
            (Kind::General, 12, 0, 0)
        );
        assert_eq!(r.name, b"Thing");
        assert_eq!(r.description, b"A made-up line.\n");
        assert!(!r.rare() && !r.ex());
        // Rows are stored bottom-up: the first 32 indices are the bottom row.
        assert_eq!(
            &r.icon.rgba[31 * 128..31 * 128 + 4],
            &[0x30, 0x20, 0x10, 255]
        );
        assert_eq!(r.icon.rgba[3], 0);
        let a = ItemRecord::decode(&fixture(12448, 0xc000, b"DEF:2"), 12448).unwrap();
        assert_eq!(
            (a.kind, a.level, a.slots, a.races, a.jobs),
            (Kind::Armor, 7, 0x10, 0x1fe, 2)
        );
        assert!(a.rare() && a.ex());
        let w = ItemRecord::decode(&fixture(16535, 0, b"DMG:6 Delay:231"), 16535).unwrap();
        assert_eq!(
            (w.kind, w.damage, w.delay, w.skill),
            (Kind::Weapon, 6, 231, 3)
        );
        let u = ItemRecord::decode(&fixture(4181, 0, b"Warp"), 4181).unwrap();
        assert_eq!(u.kind, Kind::Usable);
    }

    #[test]
    fn rejects_wrong_identity_extent_and_out_of_table_ids() {
        let b = fixture(922, 0, b"x");
        assert!(ItemRecord::decode(&b, 923).is_err());
        assert!(ItemRecord::decode(&b[..100], 922).is_err());
        assert!(ItemRecord::decode(&b, 40000).is_err());
        assert_eq!(Kind::of(8192), None);
        assert_eq!(Kind::of(23039), Some(Kind::Weapon));
        assert_eq!(Kind::of(23040), None);
        let mut broken = b.clone();
        broken[ICON_AT + 4] ^= 0xff;
        assert!(ItemRecord::decode(&broken, 922).is_err());
        // re795: the later tables answer only through `of_any`.
        assert_eq!(Kind::of_any(23040), Some(Kind::Armor2));
        assert_eq!(Kind::of_any(28671), Some(Kind::Armor2));
        assert_eq!(Kind::of_any(28672), Some(Kind::Armor3));
        assert_eq!(Kind::of_any(29695), Some(Kind::Armor3));
        assert_eq!(Kind::of_any(29696), None);
        assert_eq!(Kind::of_any(922), Some(Kind::General));
        assert_eq!(Kind::of_any(8192), Some(Kind::Attachment));
        assert_eq!(Kind::of_any(10116), Some(Kind::General2));
        assert_eq!(Kind::of_any(10240), Some(Kind::Armor));
    }

    #[test]
    fn armor2_records_decode_with_the_armor_layout_and_their_item_level() {
        let mut plain: Vec<u8> = fixture(23128, 0, b"DEF:137")
            .iter()
            .map(|v| v.rotate_right(5))
            .collect();
        plain[20..24].copy_from_slice(&(1u32 << 21).to_le_bytes());
        plain[38] = 119;
        let stored: Vec<u8> = plain.iter().map(|v| v.rotate_left(5)).collect();
        let r = ItemRecord::decode(&stored, 23128).unwrap();
        assert_eq!(
            (r.kind, r.level, r.slots, r.jobs, r.item_level),
            (Kind::Armor2, 7, 0x10, 1 << 21, 119)
        );
        // A base armor record keeps its byte too (0 on the reference install).
        let a = ItemRecord::decode(&fixture(12448, 0, b"DEF:2"), 12448).unwrap();
        assert_eq!(a.item_level, 0);
        // A general record never reports an item level.
        let g = ItemRecord::decode(&fixture(922, 0, b"x"), 922).unwrap();
        assert_eq!(g.item_level, 0);
    }

    fn owned_table(root: &std::path::Path, kind: Kind) -> Vec<u8> {
        let ft = crate::ftable::FileTables::open(root).unwrap();
        let file = ft.resolve(kind.table().2 as usize).unwrap();
        let bytes = std::fs::read(crate::ftable::FileTables::path_for(root, &file)).unwrap();
        assert_eq!(
            stride(bytes.len() as u64, kind.table().1),
            Some(RECORD_SIZE),
            "{kind:?}"
        );
        bytes
    }

    fn owned_records(root: &std::path::Path, kind: Kind) -> Vec<ItemRecord> {
        let (base, rows, _) = kind.table();
        let t = owned_table(root, kind);
        (0..rows)
            .filter_map(|row| {
                let at = row as usize * RECORD_SIZE;
                ItemRecord::decode(&t[at..at + RECORD_SIZE], base + row).ok()
            })
            .collect()
    }

    /// re795: the owned Armor 2 and "Armor 3" tables over the reference
    /// install. Gated on `FFXI_DATA_DIR`.
    #[test]
    fn owned_armor2_and_armor3_tables_decode() {
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let root = std::path::Path::new(&root);
        let armor2 = owned_records(root, Kind::Armor2);
        let find = |name: &[u8]| {
            armor2
                .iter()
                .find(|r| r.name == name)
                .unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(name)))
        };
        // Equipment rows (level 1-99; 127 marks an unused row).
        let worn: Vec<_> = armor2
            .iter()
            .filter(|r| (1..=99).contains(&r.level))
            .collect();
        assert!(worn.len() > 3000, "{}", worn.len());
        assert!(worn.iter().filter(|r| r.level == 99).count() > 2500);
        assert!(worn.iter().all(|r| r.slots != 0 && r.jobs != 0));
        // Item level only on level-99 gear, within 100-119.
        assert!(armor2
            .iter()
            .all(|r| r.item_level == 0 || r.level == 99 && (100..=119).contains(&r.item_level)));
        assert!(worn.iter().filter(|r| r.item_level == 119).count() > 1000);
        const GEO: u32 = 1 << 21;
        const RUN: u32 = 1 << 22;
        let tunic = find(b"Geomancy Tunic +2");
        assert_eq!(
            (
                tunic.id,
                tunic.level,
                tunic.slots,
                tunic.jobs,
                tunic.item_level
            ),
            (23128, 99, 0x20, GEO, 119)
        );
        let coat = find(b"Runeist's Coat +2");
        assert_eq!((coat.id, coat.jobs, coat.item_level), (23129, RUN, 119));
        assert_eq!(find(b"Bagua Galero +2").slots, 0x10);
        assert_eq!(find(b"Pummeler's Mask +2").jobs, 1 << 1);
        // Both jobs have their own gear here.
        assert!(worn.iter().filter(|r| r.jobs & GEO != 0).count() > 100);
        assert!(worn.iter().filter(|r| r.jobs & RUN != 0).count() > 100);
        // The "Armor 3" table: Maze Monger items, no equipment.
        let armor3 = owned_records(root, Kind::Armor3);
        assert!(armor3.len() > 600, "{}", armor3.len());
        assert!(armor3.iter().all(|r| r.jobs == 0 && r.item_level == 0));
        assert!(armor3.iter().any(|r| r.name == b"Maze Tabula M01"));
        assert!(armor3.iter().any(|r| r.name == b"Maze Rune 001"));
        // The base tables' item levels: the weapons byte at +50.
        let weapons = owned_records(root, Kind::Weapon);
        assert!(weapons
            .iter()
            .all(|r| r.item_level == 0 || r.level == 99 && (100..=119).contains(&r.item_level)));
        assert!(weapons.iter().filter(|r| r.item_level == 119).count() > 500);
        let armor = owned_records(root, Kind::Armor);
        assert!(armor.iter().all(|r| r.item_level == 0));
    }
}
