//! The equipment in the home storage and the Mog Safe that older builds have
//! no item for (`world_core::storage::Storage::kept`), kept beside a save or
//! journal, not in it: `<file>.stored`, which no older build opens. Its layout
//! and its reading are `.roe`'s (`crate::roe`), with the magic `FFXISTO1` and
//! an entry of its own size: the record index (u16), the stack count (u16),
//! then per stack the store (u8: 0 the home storage, 1 the Mog Safe), slot
//! (u8), item id (u32) and count (u16).
//!
//! Upgrade: a save from an earlier build has no sidecar and stored none.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::inventory::Item;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXISTO1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 22;
const STACK: usize = 8;

/// One record's stacks: `(store, slot, item, count)`.
type Stored = Vec<(u8, u8, Item, u16)>;

fn stored(record: &Snapshot) -> Stored {
    let home = record.storage.kept().into_iter().map(|s| (0, s));
    let safe = record.mog_house.safe.kept().into_iter().map(|s| (1, s));
    home.chain(safe)
        .map(|(w, (s, i, n))| (w, s, i, n))
        .collect()
}

fn restore(record: &mut Snapshot, kept: &Stored) {
    let of = |store: u8| -> Vec<(u8, Item, u16)> {
        kept.iter()
            .filter(|k| k.0 == store)
            .map(|k| (k.1, k.2, k.3))
            .collect()
    };
    let career = record.career;
    let (mut home, mut house) = (record.storage, record.mog_house);
    let placed = home.restore_kept(&of(0), career) + house.safe.restore_kept(&of(1), career);
    if placed < kept.len() {
        log::warn!("{} stored stacks had no place", kept.len() - placed);
    }
    if house.validate(career).is_err() {
        house = record.mog_house;
    }
    let data = record.data_mut();
    data.storage = home;
    data.mog_house = house;
}

/// The sidecar of `main` (its file name plus `.stored`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".stored");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record stores such equipment.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let stacks = stored(record);
        if stacks.is_empty() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&u16::try_from(stacks.len()).ok()?.to_le_bytes());
        for (store, slot, item, n) in stacks {
            body.extend_from_slice(&[store, slot]);
            body.extend_from_slice(&(item as u32).to_le_bytes());
            body.extend_from_slice(&n.to_le_bytes());
        }
        count = count.checked_add(1)?;
    }
    if count == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(HEADER + body.len() + 8);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(main.len() as u64).to_le_bytes());
    out.extend_from_slice(&fingerprint(main).to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&body);
    let check = fingerprint(&out);
    out.extend_from_slice(&check.to_le_bytes());
    Some(out)
}

/// What the sidecar holds: whether it was written for exactly `main`, and
/// each entry's record index and record.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Stored)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid stored equipment sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged stored equipment sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown stored equipment sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Stored)> = Vec::with_capacity(count);
    for _ in 0..count {
        let extent = "stored equipment sidecar extent";
        let head = data.get(at..at + 4).ok_or(extent)?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let stacks = usize::from(u16::from_le_bytes([head[2], head[3]]));
        if stacks == 0 || out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid stored equipment sidecar order".into());
        }
        at += 4;
        let rows = data.get(at..at + stacks * STACK).ok_or(extent)?;
        let mut record = Stored::new();
        for e in rows.as_chunks::<STACK>().0 {
            let item = Item::decode(u32::from_le_bytes([e[2], e[3], e[4], e[5]]))?;
            let n = u16::from_le_bytes([e[6], e[7]]);
            if e[0] > 1 || n == 0 || !item.kept_beside() {
                return Err("invalid stored equipment sidecar stack".into());
            }
            record.push((e[0], e[1], item, n));
        }
        at += stacks * STACK;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("stored equipment sidecar extent".into());
    }
    Ok((exact, out))
}

/// Before `main` is replaced by `bytes`: write (atomically) or remove its
/// sidecar. A failure is logged, never fatal.
pub fn write<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a Snapshot>) {
    let side = path(main);
    let result = match encode(bytes, records) {
        Some(sidecar) => SaveStore {
            zone: 0,
            path: side.clone(),
        }
        .replace_with(|file| file.write_all(&sidecar)),
        None => match fs::remove_file(&side) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove stored equipment sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Stored equipment not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the one its sidecar keeps.
pub fn apply<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a mut Snapshot>) {
    let side = path(main);
    let Ok(file) = fs::File::open(&side) else {
        return;
    };
    let mut sidecar = Vec::new();
    if file
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut sidecar)
        .is_err()
    {
        return;
    }
    match decode(&sidecar, bytes) {
        Ok((exact, kept)) => apply_kept(exact, &kept, records),
        Err(error) => log::info!("Ignoring {}: {error}", side.display()),
    }
}

fn apply_kept<'a>(
    exact: bool,
    kept: &[(usize, Stored)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                restore(record, c);
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Stored equipment kept beside an older build's save apply to every record");
        for record in records {
            restore(record, first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::inventory::Bag;

    /// A record storing two dropped pieces at home, and one in the Mog Safe.
    fn keeper() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let gear: Vec<Item> = world_core::drop_gear::items()
            .iter()
            .copied()
            .filter(|i| !world_core::drop_gear::rare(*i))
            .take(2)
            .collect();
        let (mut home, mut house) = (s.storage, s.mog_house);
        let mut bag = Bag::default();
        assert!(bag.add(gear[0], 2) && bag.add(gear[1], 1));
        assert!(home.transfer(&mut bag, gear[0], 1, 2, true));
        assert!(home.transfer(&mut bag, gear[1], 1, 1, true));
        assert!(house.safe.transfer(&mut bag, gear[0], 1, 1, true));
        let data = s.data_mut();
        data.storage = home;
        data.mog_house = house;
        s
    }

    #[test]
    fn stored_equipment_rides_beside_records_older_builds_read() {
        let full = keeper();
        let plain = crate::save::tests::wave_a_sample();
        // The records themselves name none of it.
        for bytes in [
            &full.storage.encode()[..],
            &full.mog_house.safe.encode()[..],
        ] {
            assert!(bytes[8..].iter().all(|b| *b == 0));
        }
        let main = b"main bytes";
        assert!(encode(main, [&plain].into_iter()).is_none());
        let side = encode(main, [&plain, &full].into_iter()).unwrap();
        let (exact, kept) = decode(&side, main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, stored(&full))]);
        assert_eq!(kept[0].1.len(), 3);
        // Loaded, only the second record gets its stacks back.
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(true, &kept, records.iter_mut());
        assert_eq!(records[0].storage, plain.storage);
        assert_eq!(records[1].storage, full.storage);
        assert_eq!(records[1].mog_house, full.mog_house);
        // A save an older build wrote since: every record gets them, once.
        let mut records = [plain.clone(), plain];
        apply_kept(false, &kept, records.iter_mut());
        apply_kept(false, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.storage == full.storage));
        let mut broken = side;
        broken[HEADER] ^= 1;
        assert!(decode(&broken, main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.stored")
        );
    }

    #[test]
    fn a_save_file_keeps_its_stored_equipment() {
        let root = std::env::temp_dir().join(format!("ffxi-stored-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let main = root.join("a.save");
        let full = keeper();
        write(&main, b"one", [&full].into_iter());
        let mut back = [crate::save::tests::wave_a_sample()];
        apply(&main, b"one", back.iter_mut());
        assert_eq!(back[0].storage, full.storage);
        // Nothing stored any more: the sidecar goes.
        write(
            &main,
            b"two",
            [&crate::save::tests::wave_a_sample()].into_iter(),
        );
        assert!(!path(&main).exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
