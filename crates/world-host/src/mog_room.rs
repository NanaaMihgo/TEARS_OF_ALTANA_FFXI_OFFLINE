//! The Mog House room (`world_core::mog_room::Record`: the furniture set up,
//! the plants, the parcels under way and the carried Mog bags) kept beside a
//! save or journal, not in it: `<file>.room`, which no older build opens. Its layout and its
//! reading are `.roe`'s (`crate::roe`), with the magic `FFXIROO1`; each
//! record follows its length (u32).
//!
//! The delivery box reads the other characters' rooms through their own
//! committed journals ([`post`]) and never writes them.
//!
//! Upgrade: a save from an earlier build has no sidecar, so its records load
//! with an empty room.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::mog_room::{Person, Post, Record};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIROO1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 23;

/// What the other characters of `root`'s roster sent to `current` and took
/// from them, as their committed saves say. A character whose save cannot
/// be read is left out.
pub fn post(root: &Path, current: &str) -> Post {
    let mine = fingerprint(current.as_bytes());
    let Ok(loaded) = crate::roster::Store::new(root).load() else {
        return Post::default();
    };
    let people = loaded
        .roster()
        .profiles()
        .iter()
        .filter(|p| !p.name.eq_ignore_ascii_case(current))
        .filter_map(|p| {
            let journal = crate::journal::Store::new(root, p).ok()?.load().ok()?;
            let room = journal
                .map(|j| j.active().mog_room.clone())
                .unwrap_or_default();
            Some(Person {
                profile: fingerprint(p.name.as_bytes()),
                name: p.name.clone(),
                parcels: room.sent.into_iter().filter(|s| s.to == mine).collect(),
                taken: room
                    .taken
                    .into_iter()
                    .filter(|(from, _)| *from == mine)
                    .map(|(_, id)| id)
                    .collect(),
            })
        })
        .collect();
    Post { people }
}

/// The sidecar of `main` (its file name plus `.room`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".room");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when every room is empty.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        // What is worn from a wardrobe is saved in it.
        let mut room = record.mog_room.clone();
        room.bags = room.bags.stowed(&record.inventory);
        // Kept by `crate::account_bank`.
        room.bank = Default::default();
        if room.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        let room = room.encode();
        body.extend_from_slice(&u32::try_from(room.len()).ok()?.to_le_bytes());
        body.extend_from_slice(&room);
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
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Record)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid Mog House room sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged Mog House room sidecar".into());
    }
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    if version != VERSION {
        return Err("unknown Mog House room sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data
            .get(at..at + 6)
            .ok_or("Mog House room sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let size = u32::from_le_bytes(head[2..].try_into().unwrap()) as usize;
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid Mog House room sidecar order".into());
        }
        at += 6;
        let room = data
            .get(at..at.saturating_add(size))
            .ok_or("Mog House room sidecar extent")?;
        let (record, used) = Record::decode(room)?;
        if used != size {
            return Err("Mog House room sidecar extent".into());
        }
        at += size;
        if record.is_default() {
            return Err("invalid Mog House room sidecar record".into());
        }
        out.push((index, record));
    }
    if at != data.len() {
        return Err("Mog House room sidecar extent".into());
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
                Err(format!("remove Mog House room sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Mog House room not kept beside {}: {error}", main.display());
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

/// Put on again what `record` wore from its Mog Wardrobes, in `slots`. After
/// the bag's own kept gear is back (`crate::extras`), but for the main hand,
/// which a grip of the bag asks for.
pub(crate) fn wear(record: &mut Snapshot, slots: &[world_core::loadout::Slot]) {
    let (mut bag, mut bags) = (record.inventory, record.mog_room.bags.clone());
    bags.wear(&mut bag, slots, record.career, record.journey);
    if bag != record.inventory || bags != record.mog_room.bags {
        let r = record.data_mut();
        r.inventory = bag;
        r.mog_room.bags = bags;
        record.lower_mana();
    }
}

fn apply_kept<'a>(
    exact: bool,
    kept: &[(usize, Record)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().mog_room = c.clone();
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Mog House room kept beside an older build's save apply to every record");
        for record in records {
            record.data_mut().mog_room = first.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::mog_room::{Parcel, Placed};

    fn furnished(x: i16) -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        s.data_mut().mog_room = Record {
            placed: vec![Placed {
                item: 2,
                at: [x, 0, 0],
                turn: 1,
                pot: None,
            }],
            sent: vec![Parcel {
                id: 1,
                to: 9,
                item: 0,
                count: 50,
            }],
            taken: vec![(9, 4)],
            last: 1,
            bags: Default::default(),
            bank: Default::default(),
        };
        s
    }

    #[test]
    fn a_saved_room_comes_back_and_an_old_save_has_an_empty_one() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-room-{}-{}",
            std::process::id(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        let main = root.join("character-0001.journeys");
        let bytes = b"main save bytes".to_vec();
        let a = furnished(120);
        let plain = crate::save::tests::wave_a_sample();
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        let mut loaded = [plain.clone(), plain.clone()];
        crate::mission_progress::apply(&main, &bytes, loaded.iter_mut());
        assert!(loaded[0].mog_room.is_default());
        assert_eq!(loaded[1].mog_room, a.mog_room);
        // Other main bytes, records that differ: nothing is guessed.
        let mut other = [plain.clone(), plain.clone()];
        let b = furnished(-50);
        crate::mission_progress::write(&main, &bytes, [&b, &a].into_iter());
        crate::mission_progress::apply(&main, b"rewritten", other.iter_mut());
        assert!(other.iter().all(|r| r.mog_room.is_default()));
        // Nothing to keep: the sidecar goes, and an old save has none.
        crate::mission_progress::write(&main, &bytes, [&plain].into_iter());
        assert!(!path(&main).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_sidecar_is_refused() {
        let main = b"main save bytes".to_vec();
        let a = furnished(0);
        let bytes = encode(&main, [&a].into_iter()).unwrap();
        assert_eq!(
            decode(&bytes, &main).unwrap(),
            (true, vec![(0, a.mog_room.clone())])
        );
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(crate::roe::decode(&bytes, &main).is_err());
    }
}
