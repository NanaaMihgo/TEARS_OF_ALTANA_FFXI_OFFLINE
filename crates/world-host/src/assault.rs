//! Assault progress (`world_core::assault::Record`: the mission taken and
//! its flags, the promotion count, the Assault points of each area and the
//! missions done) kept beside a save or journal, not in it.
//!
//! No save or journal field holds it, so it rides in its own sidecar
//! `<file>.assault`, the pattern of `.dynamis` and `.rov`, which no older
//! build opens:
//!
//! - magic `FFXIASL1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `Record::encode` bytes (`assault::RECORD_SIZE`: magic `ASL1`,
//!   the record's rules identity `assault::identity`, the mission, the
//!   flags, the promotion count, the five areas' points, the missions done
//!   and four zero bytes);
//! - a fingerprint (u64) of everything before it.
//!
//! The tag, orders, maps and armband are key items of the quest log
//! (`world_core::quest_log`, kept in `.quests`). Only used records are
//! written; the file is removed when none is. Written atomically with the
//! other sidecars before the main file (`crate::mission_progress::write`).
//! Reading is `.conquest`'s: exact bytes apply by record; a sidecar left
//! stale by an older build that rewrote the main file still applies when
//! every entry holds the same value; otherwise, or when damaged, nothing
//! applies and loading goes on.
//!
//! Upgrade: a save from a build before Assault has no sidecar, so its
//! records load with no Assault progress.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::assault::{Record, RECORD_SIZE};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIASL1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.assault`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".assault");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds Assault progress.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.assault.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.assault.encode());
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
/// each entry's record index and its record.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Record)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid Assault sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged Assault sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown Assault sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = data
            .get(at..at + 2 + RECORD_SIZE)
            .ok_or("Assault sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid Assault sidecar order".into());
        }
        let record = Record::decode(&entry[2..])?;
        if record.is_default() {
            return Err("invalid Assault sidecar record".into());
        }
        at += 2 + RECORD_SIZE;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("Assault sidecar extent".into());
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
                Err(format!("remove Assault sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Assault progress not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the progress its sidecar keeps.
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
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().assault = *c;
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Assault progress kept beside an older build's save applies to every record");
        for record in records {
            record.data_mut().assault = *first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record with a mission completed and points.
    fn used() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut r = Record::default();
        r.take(1);
        r.enter();
        r.finish(0, 1650);
        s.data_mut().assault = r;
        s
    }

    fn tmp() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-assault-{}-{}-{}",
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
    fn the_progress_binds_to_the_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = used();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.assault)]);
        let (exact, _) = decode(&bytes, b"other bytes").unwrap();
        assert!(!exact);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        // No other sidecar takes these bytes, nor these theirs.
        assert!(crate::dynamis::decode(&bytes, &main).is_err());
        assert!(crate::rov::decode(&bytes, &main).is_err());
        let dynamis = {
            let mut s = crate::save::tests::wave_a_sample();
            s.data_mut().dynamis.unlock();
            crate::dynamis::encode(&main, [&s].into_iter()).unwrap()
        };
        assert!(decode(&dynamis, &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.assault")
        );
    }

    #[test]
    fn exact_sidecars_apply_by_record_and_stale_ones_only_when_shared() {
        let main = b"main save bytes".to_vec();
        let a = used();
        let plain = crate::save::tests::wave_a_sample();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records[0].assault.is_default());
        assert_eq!(records[1].assault, a.assault);
        let mut b = crate::save::tests::wave_a_sample();
        b.data_mut().assault.take(1);
        let mixed = encode(&main, [&b, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&mixed, b"rewritten").unwrap();
        assert!(!exact);
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.assault.is_default()));
        let shared = encode(&main, [&a, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&shared, b"rewritten").unwrap();
        let mut records = [plain.clone(), plain.clone(), plain];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.assault == a.assault));
    }

    /// The record round-trips through a save on disk, an older save (no
    /// sidecar) loads with no progress, and a damaged sidecar is ignored.
    #[test]
    fn saved_progress_comes_back_and_an_old_save_has_none() {
        let root = tmp();
        let main = root.join("character-0001.journeys");
        let bytes = b"main save bytes".to_vec();
        fs::write(&main, &bytes).unwrap();
        let a = used();
        let plain = crate::save::tests::wave_a_sample();
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        assert!(path(&main).exists());
        let mut loaded = [plain.clone(), plain.clone()];
        crate::mission_progress::apply(&main, &bytes, loaded.iter_mut());
        assert!(loaded[0].assault.is_default());
        assert_eq!(loaded[1].assault, a.assault);
        assert_eq!(loaded[1].assault.points(0), 1650);
        assert!(loaded[1].assault.complete());
        // Nothing to keep: the sidecar goes.
        crate::mission_progress::write(&main, &bytes, [&plain].into_iter());
        assert!(!path(&main).exists());
        // An older build's save: no sidecar, so no progress.
        let mut old = [plain.clone()];
        crate::mission_progress::apply(&main, &bytes, old.iter_mut());
        assert!(old[0].assault.is_default());
        // A damaged sidecar is ignored and loading goes on.
        crate::mission_progress::write(&main, &bytes, [&a].into_iter());
        let mut side = fs::read(path(&main)).unwrap();
        side[34] ^= 1;
        fs::write(path(&main), &side).unwrap();
        let mut damaged = [plain];
        crate::mission_progress::apply(&main, &bytes, damaged.iter_mut());
        assert!(damaged[0].assault.is_default());
        let _ = fs::remove_dir_all(&root);
    }
}
