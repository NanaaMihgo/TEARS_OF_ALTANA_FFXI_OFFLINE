//! The side systems (`world_core::side_systems::Record`: the digging skill,
//! Sagheera's coins and the like) kept beside a save or journal, not in it:
//! `<file>.sides`, which no older build opens. Its layout and its reading
//! are `.room`'s (`crate::mog_room`), with the magic `FFXISID1`; each record
//! follows its length (u32) and is made of sections by tag.
//!
//! Upgrade: a save from an earlier build has no sidecar, so its records load
//! with nothing done.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::side_systems::Record;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXISID1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 23;

/// The sidecar of `main` (its file name plus `.sides`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".sides");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when every one is empty.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.side.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        let bytes_of = record.side.encode();
        body.extend_from_slice(&u32::try_from(bytes_of.len()).ok()?.to_le_bytes());
        body.extend_from_slice(&bytes_of);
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
        return Err("invalid side systems sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged side systems sidecar".into());
    }
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    if version != VERSION {
        return Err("unknown side systems sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 6).ok_or("side systems sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let size = u32::from_le_bytes(head[2..].try_into().unwrap()) as usize;
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid side systems sidecar order".into());
        }
        at += 6;
        let bytes_of = data
            .get(at..at.saturating_add(size))
            .ok_or("side systems sidecar extent")?;
        let record = Record::decode(bytes_of)?;
        at += size;
        if record.is_default() {
            return Err("invalid side systems sidecar record".into());
        }
        out.push((index, record));
    }
    if at != data.len() {
        return Err("side systems sidecar extent".into());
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
                Err(format!("remove side systems sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("side systems not kept beside {}: {error}", main.display());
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
    kept: &[(usize, Record)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().side = c.clone();
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("side systems kept beside an older build's save apply to every record");
        for record in records {
            record.data_mut().side = first.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dug(coins: u32) -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        s.data_mut().side.dig.gain(true);
        s.data_mut().side.coins.stored = coins;
        s
    }

    #[test]
    fn the_side_systems_come_back_and_an_old_save_has_none() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-sides-{}-{}",
            std::process::id(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        let main = root.join("character-0001.journeys");
        let bytes = b"main save bytes".to_vec();
        let a = dug(12);
        let plain = crate::save::tests::wave_a_sample();
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        let mut loaded = [plain.clone(), plain.clone()];
        crate::mission_progress::apply(&main, &bytes, loaded.iter_mut());
        assert!(loaded[0].side.is_default());
        assert_eq!(loaded[1].side, a.side);
        // Other main bytes, records that differ: nothing is guessed.
        let mut other = [plain.clone(), plain.clone()];
        crate::mission_progress::write(&main, &bytes, [&dug(5), &a].into_iter());
        crate::mission_progress::apply(&main, b"rewritten", other.iter_mut());
        assert!(other.iter().all(|r| r.side.is_default()));
        // Nothing to keep: the sidecar goes, and an old save has none.
        crate::mission_progress::write(&main, &bytes, [&plain].into_iter());
        assert!(!path(&main).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_sidecar_is_refused() {
        let main = b"main save bytes".to_vec();
        let a = dug(0);
        let bytes = encode(&main, [&a].into_iter()).unwrap();
        assert_eq!(
            decode(&bytes, &main).unwrap(),
            (true, vec![(0, a.side.clone())])
        );
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
    }
}
