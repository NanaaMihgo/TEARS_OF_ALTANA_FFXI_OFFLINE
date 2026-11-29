//! re919: the crafting extras (`world_core::crafting::Extras`: the guild
//! key items held and the satchel of the items re919 adds) kept beside a
//! save or journal, not in it.
//!
//! re876's `.crafts` record (version 1) is read by v127-v134, which refuse
//! a satchel item outside their own table (the whole sidecar, losing every
//! skill), and it has no room for key items; so the extras ride in their
//! own sidecar `<file>.craftextra`, which no older build opens (an older
//! build that rewrites the main file leaves it stale; see Reading):
//!
//! - magic `FFXICRX1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `crafting::Extras::encode` bytes (version byte 1, the key-item
//!   bits, the satchel rows);
//! - a fingerprint (u64) of everything before it.
//!
//! Only records whose extras are not the default are written; the file is
//! removed when none is. Written atomically with the other sidecars before
//! the main file (`crate::mission_progress::write`).
//!
//! Reading (after `.crafts`, which sets each record's whole crafting
//! record): as `.crafts`, an exact sidecar gives each record its own
//! entry; a stale one (an older build rewrote the main file; it keeps no
//! extras, so it changed none) still applies when every entry holds the
//! same extras (they are the character's). Otherwise, or when damaged,
//! the records keep no extras; it never blocks loading or saving. A
//! character deletion moves it with the journal (it shares the journal's
//! stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::crafting::Extras;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXICRX1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.craftextra`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".craftextra");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds extras.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.crafts.extra.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.crafts.extra.encode());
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
/// each entry's record index and extras.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Extras)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid crafting extras sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged crafting extras sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown crafting extras sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Extras)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data
            .get(at..at + 2)
            .ok_or("crafting extras sidecar extent")?;
        at += 2;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid crafting extras sidecar order".into());
        }
        let (extras, used) = Extras::decode(&data[at..])?;
        if extras.is_default() {
            return Err("invalid crafting extras sidecar record".into());
        }
        at += used;
        out.push((index, extras));
    }
    if at != data.len() {
        return Err("crafting extras sidecar extent".into());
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
                Err(format!("remove crafting extras sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Crafting extras not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order) and `.crafts`
/// applied: give each record the extras its sidecar keeps.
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
    kept: &[(usize, Extras)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, e)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().crafts.extra = *e;
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, e)| e == first) {
        log::info!("Crafting extras kept beside an older build's save apply to every record");
        for record in records {
            record.data_mut().crafts.extra = *first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::crafting::{Craft, Record};

    fn extra() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut c = Record::default().with(Craft::Woodworking, 200, 3);
        assert!(c.extra.grant_key(1986));
        assert!(c.satchel_for_mut(1657).add(1657, 4));
        s.data_mut().crafts = c;
        s
    }

    #[test]
    fn extras_bind_to_the_main_bytes_and_refuse_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = extra();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.crafts.extra)]);
        let (exact, _) = decode(&bytes, b"other bytes").unwrap();
        assert!(!exact);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        // re876's sidecar takes none of these bytes and keeps no extras.
        assert!(crate::crafts::decode(&bytes, &main).is_err());
        let crafts = crate::crafts::encode(&main, [&a].into_iter()).unwrap();
        let (_, kept) = crate::crafts::decode(&crafts, &main).unwrap();
        assert!(kept[0].1.extra.is_default());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.craftextra")
        );
    }

    #[test]
    fn exact_extras_apply_by_record_and_stale_ones_only_when_shared() {
        let main = b"main save bytes".to_vec();
        let a = extra();
        let plain = crate::save::tests::wave_a_sample();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records[0].crafts.extra.is_default());
        assert_eq!(records[1].crafts.extra, a.crafts.extra);
        let shared = encode(&main, [&a, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&shared, b"rewritten").unwrap();
        assert!(!exact);
        let mut records = [plain.clone(), plain];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.crafts.extra == a.crafts.extra));
    }
}
