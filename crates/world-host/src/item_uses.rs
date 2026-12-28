//! The statuses items raised and the charges of enchanted pieces
//! (`world_core::item_uses::Record`) kept beside a save or journal, not in it,
//! in the sidecar `<file>.uses`. The pattern is `crate::post75_abilities`'s:
//!
//! - magic `FFXIUSE1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16),
//!   its length (u16) and its `Record::encode` bytes;
//! - a fingerprint (u64) of everything before it.
//!
//! Only records that hold something are written; the file is removed when
//! none does. An absent, damaged or newer sidecar loads as nothing.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::item_uses::Record;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIUSE1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.uses`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".uses");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds a status or a spent charge.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.item_uses.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        let bytes = record.item_uses.encode();
        body.extend_from_slice(&u16::try_from(bytes.len()).ok()?.to_le_bytes());
        body.extend_from_slice(&bytes);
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
        return Err("invalid item use sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged item use sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown item use sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 4).ok_or("item use sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let length = usize::from(u16::from_le_bytes([head[2], head[3]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid item use sidecar order".into());
        }
        let bytes = data
            .get(at + 4..at + 4 + length)
            .ok_or("item use sidecar extent")?;
        let record = Record::decode(bytes)?;
        if record.is_default() {
            return Err("invalid item use sidecar record".into());
        }
        at += 4 + length;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("item use sidecar extent".into());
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
                Err(format!("remove item use sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Item statuses and charges not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record what its sidecar keeps.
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
                record.data_mut().item_uses = c.clone();
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!(
            "Item statuses and charges kept beside an older build's save apply to every record"
        );
        for record in records {
            record.data_mut().item_uses = first.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::item_uses::{row, ENCHANTMENT};

    fn used() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let r = &mut s.data_mut().item_uses;
        let ring = row(15558).unwrap();
        r.spend(ring);
        r.raise(ring, 0);
        r.medicate(900);
        s
    }

    /// The record comes back from disk; an older save (no sidecar) has an
    /// empty one, and a damaged or foreign sidecar is ignored.
    #[test]
    fn charges_come_back_and_an_old_save_has_none() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-uses-{}-{}",
            std::process::id(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        let main = root.join("character-0001.journeys");
        let bytes = b"main save bytes".to_vec();
        fs::write(&main, &bytes).unwrap();
        let plain = crate::save::tests::wave_a_sample();
        let a = used();
        let load = || {
            let mut loaded = [plain.clone(), plain.clone()];
            crate::mission_progress::apply(&main, &bytes, loaded.iter_mut());
            loaded
        };
        assert!(load().iter().all(|r| r.item_uses.is_default()));
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        let loaded = load();
        assert!(loaded[0].item_uses.is_default());
        assert_eq!(loaded[1].item_uses, a.item_uses);
        assert!(loaded[1].item_uses.up(ENCHANTMENT));
        let side = fs::read(path(&main)).unwrap();
        assert!(crate::job_kit::decode(&side, &bytes).is_err());
        for i in 0..side.len() {
            let mut bad = side.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &bytes).is_err(), "byte {i}");
        }
        fs::write(path(&main), &side[1..]).unwrap();
        assert!(load().iter().all(|r| r.item_uses.is_default()));
        crate::mission_progress::write(&main, &bytes, [&plain, &plain].into_iter());
        assert!(!path(&main).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
