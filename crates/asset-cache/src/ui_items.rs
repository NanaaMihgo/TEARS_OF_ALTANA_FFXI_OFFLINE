//! Private item-window cache (`FFXIUIIT`, re732): for each of the engine's
//! items that has an owned item record, that record's English name and
//! description, its Rare/Ex flags, stack size, the equipment words (level,
//! slot, race and job bits; for weapons damage, delay and skill) and its
//! decoded 32x32 icon. Converted from the owned English item tables
//! (general, usable, armor, weapon, and since version 3 the later armor,
//! attachment and second general tables, which hold the Trust ciphers;
//! [`formats::item_record`]).
//!
//! Engine-authored mapping (the engine is its own item database): an engine
//! item maps to the owned record of the same id when that record's English
//! name or singular equals the engine label (ignoring case); otherwise to
//! the first owned record, in table order, whose name or singular equals
//! it; otherwise it has no entry and the item windows draw the engine's own
//! text without an icon.
//!
//! Text: printable ASCII is kept and 0x0A is a line break; re841 (cache
//! version 2): the client's gaiji 0xEF 0x1F..0x2F (the element icons, the
//! auto-translate brackets) and its colour switches `1E n` / `1F n` are kept
//! as `formats::text_codes` characters, which the item windows draw as the
//! client does (version 1 wrote the element marks as the element's name and
//! is still read); any other byte is dropped.
//!
//! No owned bytes are embedded here.
use crate::ui_lobby::Reader;
use formats::item_record::{ItemRecord, Kind};
use formats::text_codes;
use std::{collections::HashMap, fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Largest accepted cache file.
pub const MAX_BYTES: usize = 48 * 1024 * 1024;
/// Most entries a cache holds.
pub const MAX_ENTRIES: usize = 16384;
/// Longest kept name and description, in bytes.
pub const MAX_NAME: usize = 64;
pub const MAX_TEXT: usize = 512;
/// Icon side in pixels.
pub const ICON: u32 = 32;
const VERSION: u32 = 3;
/// The tables a cache of `version` was baked from: the four base tables, and
/// from version 3 on the later ones too (the ciphers, the attachments, the
/// newer armor), of which an older install may lack some.
fn kinds(version: u32) -> &'static [Kind] {
    if version < 3 {
        &Kind::ALL
    } else {
        &Kind::EVERY
    }
}

fn rules(version: u32) -> u64 {
    if version == 1 {
        return fingerprint(b"owned-items-v1:tables-73-74-76-75:same-id-then-first-name-match-nocase:ascii-lf-element-names:icon-0x280-32px-rgba");
    }
    if version == 2 {
        return fingerprint(b"owned-items-v2:tables-73-74-76-75:same-id-then-first-name-match-nocase:ascii-lf-gaiji-colour-codes:icon-0x280-32px-rgba");
    }
    fingerprint(b"owned-items-v3:tables-73-74-76-75-55668-55667-77-55671:same-id-then-first-name-match-nocase:ascii-lf-gaiji-colour-codes:icon-0x280-32px-rgba")
}

/// One engine item's owned record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The engine's item id.
    pub item: u32,
    /// The owned record's id.
    pub owned: u32,
    pub kind: Kind,
    pub flags: u16,
    pub stack: u16,
    pub level: u16,
    pub slots: u16,
    pub races: u16,
    pub jobs: u32,
    pub damage: u16,
    pub delay: u16,
    pub skill: u8,
    pub name: String,
    pub description: String,
    /// `ICON * ICON * 4` straight RGBA bytes.
    pub icon: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Items {
    /// Fingerprints of the owned tables, in [`Kind::EVERY`] order (0: a later
    /// table the install, or a cache before version 3, does not hold).
    pub sources: [u64; 8],
    /// Sorted by engine id, unique.
    pub entries: Vec<Entry>,
}

/// Owned item text as the item windows draw it.
pub fn text(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0xef {
            if let Some(c) = bytes
                .get(i + 1)
                .and_then(|n| text_codes::gaiji(0xef00 | u16::from(*n)))
            {
                out.push(c);
                i += 2;
                continue;
            }
        }
        if let (0x1e | 0x1f, Some(n)) = (b, bytes.get(i + 1)) {
            if let Some(c) = text_codes::colour(b, *n) {
                out.push(c);
            }
            i += 2;
            continue;
        }
        if b == b'\n' || (0x20..0x7f).contains(&b) {
            out.push(b as char);
        }
        i += 1;
    }
    out
}

/// A name for matching: lowercase, without the engine's scroll wording or a
/// provisional-id note; a placeholder name of dots is no name.
fn plain(s: &str) -> String {
    let mut l = s.to_ascii_lowercase().replace("(provisional id)", "");
    l = l.trim().to_string();
    if let Some(rest) = l.strip_prefix("scroll of ") {
        l = rest.to_string();
    }
    if let Some(rest) = l.strip_suffix(" scroll") {
        l = rest.to_string();
    }
    if l.chars().all(|c| c == '.') {
        String::new()
    } else {
        l
    }
}

fn kind_code(k: Kind) -> u8 {
    Kind::EVERY.iter().position(|x| *x == k).unwrap() as u8
}

impl Items {
    pub fn get(&self, item: u32) -> Option<&Entry> {
        self.entries
            .binary_search_by_key(&item, |e| e.item)
            .ok()
            .map(|i| &self.entries[i])
    }

    fn validate(&self) -> Result<(), String> {
        if self.sources[..4].contains(&0) {
            return Err("Invalid item source fingerprints.".into());
        }
        if self.entries.len() > MAX_ENTRIES
            || !self.entries.windows(2).all(|w| w[0].item < w[1].item)
        {
            return Err("Item entries are not unique and sorted.".into());
        }
        for e in &self.entries {
            if Kind::of_any(e.owned) != Some(e.kind)
                || e.name.is_empty()
                || e.name.len() > MAX_NAME
                || e.description.len() > MAX_TEXT
                || !e.name.bytes().all(|b| (0x20..0x7f).contains(&b))
                || !e
                    .description
                    .chars()
                    .all(|c| c == '\n' || (' '..='~').contains(&c) || text_codes::is_code(c))
                || e.icon.len() != (ICON * ICON * 4) as usize
                || (!e.kind.equipment() && (e.level, e.slots, e.races, e.jobs) != (0, 0, 0, 0))
                || (e.kind != Kind::Weapon && (e.damage, e.delay, e.skill) != (0, 0, 0))
            {
                return Err(format!("Invalid item entry {}.", e.item));
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(b"FFXIUIIT");
        b.extend(VERSION.to_le_bytes());
        for s in self.sources {
            b.extend(s.to_le_bytes());
        }
        b.extend(rules(VERSION).to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        for e in &self.entries {
            b.extend(e.item.to_le_bytes());
            b.extend(e.owned.to_le_bytes());
            b.push(kind_code(e.kind));
            for v in [e.flags, e.stack, e.level, e.slots, e.races] {
                b.extend(v.to_le_bytes());
            }
            b.extend(e.jobs.to_le_bytes());
            b.extend(e.damage.to_le_bytes());
            b.extend(e.delay.to_le_bytes());
            b.push(e.skill);
            b.push(e.name.len() as u8);
            b.extend(e.name.as_bytes());
            b.extend((e.description.len() as u16).to_le_bytes());
            b.extend(e.description.as_bytes());
            b.extend(&e.icon);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Item cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid item cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = Reader { b: body, o: 0 };
        if r.take(8)? != b"FFXIUIIT" {
            return Err(bad());
        }
        let version = r.u32()?;
        if !(1..=VERSION).contains(&version) {
            return Err(bad());
        }
        let mut sources = [0u64; 8];
        for s in &mut sources[..kinds(version).len()] {
            *s = r.u64()?;
        }
        if r.u64()? != rules(version) {
            return Err(bad());
        }
        let mut entries = Vec::new();
        for _ in 0..r.count(MAX_ENTRIES)? {
            let item = r.u32()?;
            let owned = r.u32()?;
            let kind = *kinds(version).get(usize::from(r.u8()?)).ok_or_else(bad)?;
            let (flags, stack, level, slots, races) =
                (r.u16()?, r.u16()?, r.u16()?, r.u16()?, r.u16()?);
            let jobs = r.u32()?;
            let (damage, delay, skill) = (r.u16()?, r.u16()?, r.u8()?);
            let n = usize::from(r.u8()?);
            let name = String::from_utf8(r.take(n)?.to_vec()).map_err(|_| bad())?;
            let n = usize::from(r.u16()?);
            let description = String::from_utf8(r.take(n)?.to_vec()).map_err(|_| bad())?;
            let icon = r.take((ICON * ICON * 4) as usize)?.to_vec();
            entries.push(Entry {
                item,
                owned,
                kind,
                flags,
                stack,
                level,
                slots,
                races,
                jobs,
                damage,
                delay,
                skill,
                name,
                description,
                icon,
            });
        }
        if r.o != body.len() {
            return Err(bad());
        }
        let items = Self { sources, entries };
        items.validate()?;
        Ok(items)
    }
}

fn entry(item: u32, r: &ItemRecord) -> Result<Entry, String> {
    let name = text(&r.name);
    let description = text(&r.description);
    if name.is_empty() || name.len() > MAX_NAME || description.len() > MAX_TEXT {
        return Err(format!("Owned item {} text is out of bounds.", r.id));
    }
    Ok(Entry {
        item,
        owned: r.id,
        kind: r.kind,
        flags: r.flags,
        stack: r.stack,
        level: r.level,
        slots: r.slots,
        races: r.races,
        jobs: r.jobs,
        damage: r.damage,
        delay: r.delay,
        skill: r.skill,
        name,
        description,
        icon: r.icon.rgba.clone(),
    })
}

/// The owned English item tables of the install at `root`, in
/// [`Kind::EVERY`] order; a later table it does not hold is empty.
pub fn tables(root: &Path) -> Result<Vec<Vec<u8>>, String> {
    let ft = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    Kind::EVERY
        .iter()
        .map(|k| {
            let base = Kind::ALL.contains(k);
            let Some(r) = ft.resolve(k.table().2 as usize) else {
                return if base {
                    Err(format!("No owned {k:?} item table."))
                } else {
                    Ok(Vec::new())
                };
            };
            match std::fs::read(formats::ftable::FileTables::path_for(root, &r)) {
                Ok(b) => Ok(b),
                Err(e) if base => Err(e.to_string()),
                Err(_) => Ok(Vec::new()),
            }
        })
        .collect()
}

/// Convert the owned English tables ([`tables`]: [`Kind::EVERY`] order, an
/// absent later one empty) for the engine items `(id, label)`. Returns the
/// cache and the labels left without an owned record.
pub fn convert(tables: &[Vec<u8>], items: &[(u32, &str)]) -> Result<(Items, Vec<String>), String> {
    if tables.len() != Kind::EVERY.len() {
        return Err("The owned item tables are incomplete.".into());
    }
    // A later client stores wider records whose first RECORD_SIZE bytes keep
    // the layout (`item_record::stride`).
    let mut strides = [0usize; Kind::EVERY.len()];
    for ((k, t), s) in Kind::EVERY.iter().zip(tables).zip(&mut strides) {
        let (_, rows, _) = k.table();
        if t.is_empty() && !Kind::ALL.contains(k) {
            continue;
        }
        *s = formats::item_record::stride(t.len() as u64, rows)
            .ok_or_else(|| format!("The owned {k:?} item table has an unexpected size."))?;
    }
    let record = |id: u32| -> Option<ItemRecord> {
        let k = Kind::of_any(id)?;
        let t = &tables[kind_code(k) as usize];
        let (base, _, _) = k.table();
        let s = strides[kind_code(k) as usize];
        if s == 0 {
            return None;
        }
        let at = (id - base) as usize * s;
        let record = formats::item_record::original(&t[at..at + s], k)?;
        ItemRecord::decode(&record, id).ok()
    };
    // The same id also matches a container wording of the label ("jug of
    // famous carrot broth", "Pet Food Gamma biscuit").
    let named = |r: &ItemRecord, label: &str| {
        let l = plain(label);
        let singular = plain(&text(&r.singular));
        !l.is_empty()
            && (plain(&text(&r.name)) == l
                || singular == l
                || singular.ends_with(&format!(" {l}"))
                || singular.starts_with(&format!("{l} ")))
    };
    // Every owned name and singular, first record (in table order) wins.
    let mut by_name: HashMap<String, u32> = HashMap::new();
    for k in Kind::EVERY {
        let (base, rows, _) = k.table();
        let t = &tables[kind_code(k) as usize];
        if t.is_empty() {
            continue;
        }
        for row in 0..rows {
            let id = base + row;
            let s = strides[kind_code(k) as usize];
            let at = row as usize * s;
            // Name lookup only needs the texts; skip records that do not decode.
            let Some(record) = formats::item_record::original(&t[at..at + s], k) else {
                continue;
            };
            let Ok(r) = ItemRecord::decode(&record, id) else {
                continue;
            };
            for n in [&r.name, &r.singular] {
                let n = plain(&text(n));
                if !n.is_empty() {
                    by_name.entry(n).or_insert(id);
                }
            }
        }
    }
    let mut entries = Vec::new();
    let mut missing = Vec::new();
    let mut ids: Vec<_> = items.to_vec();
    ids.sort();
    ids.dedup_by_key(|(id, _)| *id);
    for (item, label) in ids {
        // A dropped piece's id is its own record, whatever the fallback name.
        let dropped =
            world_core::inventory::Item::decode(item).is_ok_and(world_core::drop_gear::contains);
        // So is a Trust cipher's, which the install may name shorter.
        let cipher = world_core::trust::CIPHERS
            .iter()
            .any(|c| c.item as u32 == item);
        let same = record(item).filter(|r| {
            dropped || named(r, label) || (cipher && text(&r.name).starts_with("Cipher"))
        });
        let found = same.or_else(|| by_name.get(&plain(label)).and_then(|id| record(*id)));
        // An older install holds a blank record (no jobs, or a stand-in of
        // level 127) in the place of a newer piece: the engine's table
        // describes that one.
        let found = found
            .map(|r| entry(item, &r))
            .transpose()?
            .filter(|e| !(dropped && (e.jobs == 0 || e.level == 127)));
        match found {
            Some(e) => entries.push(e),
            None => missing.push(format!("{item} {label}")),
        }
    }
    let items = Items {
        sources: std::array::from_fn(|i| {
            if tables[i].is_empty() {
                0
            } else {
                fingerprint(&tables[i])
            }
        }),
        entries,
    };
    items.validate()?;
    Ok((items, missing))
}

pub fn read(path: &Path) -> Result<Items, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open item cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded item cache: {e}"))?;
    Items::decode(&b)
}

pub fn write(path: &Path, items: &Items) -> Result<(), String> {
    crate::area::write_payload(path, &items.encode()?)
}

/// The engine's items as (id, label), every id the inventory decodes.
pub fn engine_items() -> Vec<(u32, &'static str)> {
    (0..=u16::MAX as u32)
        .filter_map(|id| world_core::inventory::Item::decode(id).ok())
        .map(|i| (i as u32, i.label()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(item: u32, owned: u32, kind: Kind) -> Entry {
        Entry {
            item,
            owned,
            kind,
            flags: 0xc000,
            stack: 1,
            level: if kind.equipment() { 1 } else { 0 },
            slots: if kind.equipment() { 0x10 } else { 0 },
            races: if kind.equipment() { 0x1fe } else { 0 },
            jobs: if kind.equipment() { 2 } else { 0 },
            damage: if kind == Kind::Weapon { 6 } else { 0 },
            delay: if kind == Kind::Weapon { 231 } else { 0 },
            skill: if kind == Kind::Weapon { 3 } else { 0 },
            name: "Bronze Cap".into(),
            description: "DEF:2\nline".into(),
            icon: vec![7; 4096],
        }
    }

    #[test]
    fn cache_round_trips_and_rejects_damage() {
        let items = Items {
            sources: [1, 2, 3, 4, 5, 0, 7, 8],
            entries: vec![
                entry(922, 922, Kind::General),
                entry(12448, 12448, Kind::Armor),
                entry(16535, 16535, Kind::Weapon),
                entry(40001, 12511, Kind::Armor),
            ],
        };
        let b = items.encode().unwrap();
        assert_eq!(Items::decode(&b).unwrap(), items);
        // re841: a version 1 cache (element names, no codes) still reads.
        let mut v1 = b[..b.len() - 8].to_vec();
        v1[8..12].copy_from_slice(&1u32.to_le_bytes());
        // Versions 1 and 2 named the four base tables only.
        v1.drain(12 + 4 * 8..12 + 8 * 8);
        v1[44..52].copy_from_slice(&rules(1).to_le_bytes());
        let sum = fingerprint(&v1);
        v1.extend(sum.to_le_bytes());
        let mut base = items.clone();
        base.sources[4..].fill(0);
        assert_eq!(Items::decode(&v1).unwrap(), base);
        v1[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
        let body = v1.len() - 8;
        let sum = fingerprint(&v1[..body]).to_le_bytes();
        v1[body..].copy_from_slice(&sum);
        assert!(Items::decode(&v1).is_err());
        assert_eq!(items.get(40001).unwrap().owned, 12511);
        assert!(items.get(2).is_none());
        for end in [0, 8, 100, b.len() - 1] {
            assert!(Items::decode(&b[..end]).is_err());
        }
        let mut flipped = b.clone();
        flipped[b.len() / 2] ^= 1;
        assert!(Items::decode(&flipped).is_err());
        let mut wrong = items.clone();
        wrong.entries[0].kind = Kind::Armor;
        assert!(
            wrong.encode().is_err(),
            "kind must match the owned id's table"
        );
        let mut unsorted = items.clone();
        unsorted.entries.swap(0, 1);
        assert!(unsorted.encode().is_err());
        let mut general = items;
        general.entries[0].level = 3;
        assert!(
            general.encode().is_err(),
            "no equipment words on general items"
        );
    }

    #[test]
    fn text_keeps_ascii_breaks_gaiji_and_colour_codes() {
        assert_eq!(text(b"DEF:2\nHP+5"), "DEF:2\nHP+5");
        // re841: the element icons, auto-translate brackets and colour
        // switches stay as text-code characters.
        assert_eq!(text(b"\xef\x1f+5"), "\u{E01F}+5");
        assert_eq!(text(b"\xef\x26"), "\u{E026}");
        assert_eq!(text(b"\xef\x27Hi\xef\x28"), "\u{E027}Hi\u{E028}");
        assert_eq!(text(b"\x1e\x03Ore\x1e\x01."), "\u{E103}Ore\u{E101}.");
        assert_eq!(text(b"\xef\x40"), "@", "outside the gaiji: dropped lead");
        assert_eq!(plain("Scroll of Erase (provisional ID)"), "erase");
        assert_eq!(plain("Cure II scroll"), "cure ii");
        assert_eq!(plain("..."), "");
        assert_eq!(text(b"a\x81\x99b\x07"), "ab");
    }

    #[test]
    fn owned_tables_map_engine_items() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = tables(root).unwrap();
        let engine = engine_items();
        let (items, missing) = convert(&tables, &engine).unwrap();
        // Every Trust cipher has its own record, icon and description.
        for c in world_core::trust::CIPHERS {
            let e = items
                .get(c.item as u32)
                .unwrap_or_else(|| panic!("{:?} has no record", c.item));
            assert_eq!(e.owned, c.item as u32, "{:?}", c.item);
            assert!(e.name.starts_with("Cipher: ") && e.description.len() > 20);
        }
        // Same id: Bat Wing; the chest key by its singular; Fighter's Mask by
        // name from the engine's own id range.
        assert_eq!(items.get(922).unwrap().name, "Bat Wing");
        let wing = &items.get(922).unwrap().description;
        assert!(wing.len() > 10 && wing.ends_with(".\n"), "{wing:?}");
        let key = items.get(1024).unwrap();
        assert_eq!(
            (key.name.as_str(), key.flags & 0xc000),
            ("Gls. Chest Key", 0xc000)
        );
        let mask = items
            .get(world_core::inventory::Item::FightersMask as u32)
            .unwrap();
        assert_eq!((mask.owned, mask.level, mask.jobs), (12511, 56, 2));
        let sword = items.get(16535).unwrap();
        assert_eq!((sword.damage, sword.delay, sword.skill), (6, 231, 3));
        // The engine-authored training items have no owned record.
        assert!(missing.iter().any(|m| m.ends_with("Training Salve")));
        // 800 of 896 at re732: the rest are engine-only or placeholder rows.
        assert!(items.entries.len() > engine.len() * 85 / 100, "{missing:?}");
        // re817: every drop item, crystal and cluster is its own owned record.
        let mut wrong = Vec::new();
        for d in world_core::inventory::drop_items::all() {
            let Some(e) = items.get(d.item as u32) else {
                // Newer than the reference install: named by the engine's table.
                if !["Moblin Oil", "Slashed Vine"].contains(&d.name) {
                    wrong.push(format!("{:?} has no record", d.item));
                }
                continue;
            };
            if (e.owned, e.name.as_str(), e.stack) != (d.item as u32, d.name, d.stack) {
                wrong.push(format!("{d:?} is {} {} {}", e.owned, e.name, e.stack));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // The Assault shops' kept gear: each its own owned record, under the
        // engine's label, with LandSandBoat's level.
        let mut assault = 0;
        for r in world_core::kept_gear::rows().iter().filter(|r| {
            world_core::assault::tables()
                .shop
                .iter()
                .any(|w| w.item == r.item as u16)
        }) {
            let e = items
                .get(r.item as u32)
                .unwrap_or_else(|| panic!("{:?}", r.item));
            assert_eq!(
                (e.owned, e.name.as_str(), e.level),
                (r.item as u32, r.item.label(), u16::from(r.level)),
                "{:?}",
                r.item
            );
            assault += 1;
        }
        assert_eq!(assault, 55);
        // The conquest guards' kept gear: each its own owned record, under
        // the engine's label, with LandSandBoat's level and jobs (those of
        // the dropped equipment's table are below).
        let mut conquest = 0;
        for r in world_core::kept_gear::rows().iter().filter(|r| {
            !world_core::drop_gear::contains(r.item)
                && world_core::conquest::stock()
                    .iter()
                    .any(|o| o.item == r.item as u16)
        }) {
            let e = items
                .get(r.item as u32)
                .unwrap_or_else(|| panic!("{:?}", r.item));
            assert_eq!(
                (e.owned, e.name.as_str(), e.level, e.jobs),
                (r.item as u32, r.item.label(), u16::from(r.level), r.jobs),
                "{:?}",
                r.item
            );
            conquest += 1;
        }
        assert_eq!(conquest, 97);
        // The kept weapons (the Assault shops' 15, 19 Vigil weapons, the
        // conquest guards' 40): each
        // its own owned record with LandSandBoat's level, jobs, skill,
        // damage and delay (the owned record keeps a hand-to-hand weapon's
        // damage 3 above LandSandBoat's and its delay 240 below).
        for w in world_core::kept_gear::weapons()
            .iter()
            .filter(|w| !world_core::drop_gear::contains(w.item))
        {
            let r = world_core::kept_gear::row(w.item).unwrap();
            let e = items
                .get(w.item as u32)
                .unwrap_or_else(|| panic!("{:?}", w.item));
            let h2h = w.kind
                == world_core::kept_gear::Use::Melee(world_core::melee_skills::Skill::HandToHand);
            let (damage, delay) = if h2h {
                (w.damage + 3, w.delay - 240)
            } else {
                (w.damage, w.delay)
            };
            assert_eq!(
                (
                    e.owned,
                    e.name.as_str(),
                    e.level,
                    e.jobs,
                    e.skill,
                    e.damage,
                    e.delay
                ),
                (
                    w.item as u32,
                    w.item.label(),
                    u16::from(r.level),
                    r.jobs,
                    w.skill,
                    damage,
                    delay
                ),
                "{:?}",
                w.item
            );
        }
        // The dropped equipment: each its own owned record, which the
        // LandSandBoat table agrees with on level, jobs, slots and weapon.
        let mut differ = Vec::new();
        let mut absent = 0;
        for item in world_core::drop_gear::items() {
            let r = world_core::kept_gear::row(*item).unwrap();
            let Some(e) = items.get(*item as u32) else {
                // An install older than the piece (it keeps the table's name).
                absent += 1;
                continue;
            };
            let owned = (e.owned, e.level, e.jobs, e.slots);
            let table = (*item as u32, u16::from(r.level), r.jobs, r.slots);
            if owned != table {
                differ.push(format!("{item:?} owned {owned:?} table {table:?}"));
            }
            if let Some(w) = world_core::kept_gear::weapon(*item) {
                // Hand-to-hand as above: the owned record counts the fists in.
                let h2h = u16::from(w.skill == 1);
                // The Mensur Epee's record names its damage in a full party;
                // the table has it alone, less 2 for each of the other four
                // steps (gear-latents.tsv, `party_members`).
                let party = 8 * u16::from(*item as u32 == 17719);
                let owned = (e.skill, e.damage + party, e.delay);
                if owned != (w.skill, w.damage + 3 * h2h, w.delay - 240 * h2h) {
                    differ.push(format!(
                        "{item:?} weapon owned {:?} table {:?}",
                        (e.skill, e.damage, e.delay),
                        (w.skill, w.damage, w.delay)
                    ));
                }
            }
        }
        assert!(differ.is_empty(), "{} {}", differ.len(), differ.join("\n"));
        // Crafted pieces newer than the reference install keep the table's name.
        let all = world_core::drop_gear::items().len();
        assert!(
            absent * 8 < all,
            "{absent} of {all} pieces without an owned record"
        );
        let b = items.encode().unwrap();
        assert_eq!(Items::decode(&b).unwrap(), items);
    }
}
