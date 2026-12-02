//! A Shantotto Ascension's record (`world_core::asa::Record`: the current
//! mission, the kit Burgeoning Dread named and the Cloisters refused and
//! won) kept beside a save or journal, not in it.
//!
//! No save or journal field holds it, so it rides in its own sidecar
//! `<file>.asa`, which no older build opens:
//!
//! - magic `FFXIASA1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `Record::encode` bytes (`asa::RECORD_SIZE`: magic `ASA1`, the
//!   record's rules identity `asa::identity`, the mission, the kit, the
//!   Cloisters refused and the Cloisters won);
//! - a fingerprint (u64) of everything before it.
//!
//! The line's key items are the quest log's (`world_core::quest_log`, kept
//! in `.quests`). Only records that have begun the line are written; the
//! file is removed when none has. Written atomically with the other sidecars
//! before the main file (`crate::mission_progress::write`). Reading is
//! `.conquest`'s: exact bytes apply by record; a sidecar left stale by an
//! older build that rewrote the main file still applies when every entry
//! holds the same record; otherwise, or when damaged, nothing applies and
//! loading goes on.
//!
//! Upgrade: a save from a build before the line has no sidecar, so its
//! records load with the line not begun.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::asa::{Record, RECORD_SIZE};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIASA1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.asa`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".asa");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record has begun the line.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.asa.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.asa.encode());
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
        return Err("invalid A Shantotto Ascension sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged A Shantotto Ascension sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown A Shantotto Ascension sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = data
            .get(at..at + 2 + RECORD_SIZE)
            .ok_or("A Shantotto Ascension sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid A Shantotto Ascension sidecar order".into());
        }
        let record = Record::decode(&entry[2..])?;
        if record.is_default() {
            return Err("invalid A Shantotto Ascension sidecar record".into());
        }
        at += 2 + RECORD_SIZE;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("A Shantotto Ascension sidecar extent".into());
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
                Err(format!("remove A Shantotto Ascension sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "A Shantotto Ascension progress not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the line's record its sidecar keeps.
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
    kept: &[(usize, Record)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, r)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().asa = *r;
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, r)| r == first) {
        log::info!(
            "A Shantotto Ascension progress kept beside an older build's save applies to every record"
        );
        for record in records {
            record.data_mut().asa = *first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record on the line: missions 1 and 2 done (the arrival scenes).
    fn begun() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut r = Record::default();
        r.arrive(
            world_core::asa::WINDURST_WALLS,
            Some(world_core::asa::WINDURST_WATERS),
            10,
            false,
            0,
        )
        .unwrap();
        r.arrive(
            world_core::asa::EAST_SARUTABARUTA,
            Some(world_core::asa::WINDURST_WOODS),
            10,
            false,
            1,
        )
        .unwrap();
        s.data_mut().asa = r;
        s
    }

    fn tmp() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-asa-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        root
    }

    #[test]
    fn the_record_binds_to_the_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = begun();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.asa)]);
        let (exact, _) = decode(&bytes, b"other bytes").unwrap();
        assert!(!exact);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        // Neither `.conquest`, `.meal` nor `.amk` takes these bytes.
        assert!(crate::conquest::decode(&bytes, &main).is_err());
        assert!(crate::meals::decode(&bytes, &main).is_err());
        assert!(crate::amk::decode(&bytes, &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.asa")
        );
    }

    #[test]
    fn exact_sidecars_apply_by_record_and_stale_ones_only_when_shared() {
        let main = b"main save bytes".to_vec();
        let a = begun();
        let plain = crate::save::tests::wave_a_sample();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records[0].asa.is_default());
        assert_eq!(records[1].asa, a.asa);
        let mut b = begun();
        b.data_mut().asa = {
            let mut r = Record::default();
            r.arrive(
                world_core::asa::WINDURST_WALLS,
                Some(world_core::asa::WINDURST_WOODS),
                10,
                false,
                0,
            )
            .unwrap();
            r
        };
        let mixed = encode(&main, [&b, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&mixed, b"rewritten").unwrap();
        assert!(!exact);
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.asa.is_default()));
        let shared = encode(&main, [&a, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&shared, b"rewritten").unwrap();
        let mut records = [plain.clone(), plain.clone(), plain];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.asa == a.asa));
    }

    /// The record round-trips through a save on disk, and an older save
    /// (no sidecar) loads with the line not begun.
    #[test]
    fn a_saved_record_comes_back_and_an_old_save_has_not_begun() {
        let root = tmp();
        let main = root.join("character-0001.journeys");
        let bytes = b"main save bytes".to_vec();
        fs::write(&main, &bytes).unwrap();
        let a = begun();
        let plain = crate::save::tests::wave_a_sample();
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        assert!(path(&main).exists());
        let mut loaded = [plain.clone(), plain.clone()];
        crate::mission_progress::apply(&main, &bytes, loaded.iter_mut());
        assert!(loaded[0].asa.is_default());
        assert_eq!(loaded[1].asa.mission(), world_core::asa::CURDLES_BLOOD);
        // Nothing to keep: the sidecar goes.
        crate::mission_progress::write(&main, &bytes, [&plain].into_iter());
        assert!(!path(&main).exists());
        // An older build's save: no sidecar, so the line has not begun.
        let mut old = [plain.clone()];
        crate::mission_progress::apply(&main, &bytes, old.iter_mut());
        assert!(old[0].asa.is_default());
        let _ = fs::remove_dir_all(&root);
    }
}
