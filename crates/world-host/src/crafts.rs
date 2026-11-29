//! re876: crafting skills, guild ranks and the crafting satchel
//! (`world_core::crafting::Record`) kept beside a save or journal, not in
//! it.
//!
//! No save or journal field holds crafting, and v121-v126 check every
//! byte of their records and of their `.missions`, `.coalition` and
//! `.extras` sidecars (an unknown `.extras` presence or item refuses the
//! whole sidecar, losing its titles and kept items), so crafting rides in
//! its own sidecar `<file>.crafts`, which no older build opens:
//!
//! - magic `FFXICRF1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `crafting::Record::encode` bytes (version byte 1, the nine
//!   skills in tenths, the nine ranks, the random state, the satchel rows);
//! - a fingerprint (u64) of everything before it.
//!
//! Only records whose crafting is not the default are written; the file is
//! removed when none is. Written atomically with the other sidecars before
//! the main file (`crate::mission_progress::write`).
//!
//! Reading: when the main file is exactly the bytes the sidecar was
//! written for, each record takes its own entry. Unlike the story
//! sidecars, a sidecar left stale by an older build that rewrote the main
//! file (it keeps no crafting, so it changed none) still applies when every
//! entry holds the same crafting (crafting is the character's, carried
//! into every world record): each record then takes it. Otherwise, or
//! when damaged, the records keep no crafting; it never blocks loading or
//! saving. A character deletion moves it with the journal (it shares the
//! journal's stem). `.extras` indices are not used (re870 keeps 0xA000+,
//! re871 0xB000+).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::crafting::Record;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXICRF1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.crafts`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".crafts");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds crafting.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        // re919: the extras ride in `.craftextra` (`crate::craft_extras`).
        if record.crafts.legacy_is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.crafts.encode());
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
/// each entry's record index and crafting.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Record)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid crafts sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged crafts sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown crafts sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 2).ok_or("crafts sidecar extent")?;
        at += 2;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid crafts sidecar order".into());
        }
        let (record, used) = Record::decode(&data[at..])?;
        if record.is_default() {
            return Err("invalid crafts sidecar record".into());
        }
        at += used;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("crafts sidecar extent".into());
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
                Err(format!("remove crafts sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Crafting not kept beside {}: {error}", main.display());
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the crafting its sidecar keeps.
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
                let extra = record.crafts.extra;
                let mut c = *c;
                c.extra = extra;
                record.data_mut().crafts = c;
            }
        }
        return;
    }
    // Stale: an older build rewrote the main file; crafting it never kept
    // is the character's, so one shared value still applies.
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Crafting kept beside an older build's save applies to every record");
        for record in records {
            let extra = record.crafts.extra;
            let mut c = *first;
            c.extra = extra;
            record.data_mut().crafts = c;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::crafting::Craft;

    fn crafty() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut c = Record::default()
            .with(Craft::Smithing, 1100, 10)
            .with(Craft::Cooking, 655, 6);
        assert!(c.satchel.add(688, 7));
        s.data_mut().crafts = c;
        s
    }

    #[test]
    fn crafts_bind_to_the_main_bytes_and_refuse_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = crafty();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.crafts)]);
        let (exact, _) = decode(&bytes, b"other bytes").unwrap();
        assert!(!exact);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.crafts")
        );
    }

    #[test]
    fn exact_sidecars_apply_by_record_and_stale_ones_only_when_shared() {
        let main = b"main save bytes".to_vec();
        let a = crafty();
        let plain = crate::save::tests::wave_a_sample();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records[0].crafts.is_default());
        assert_eq!(records[1].crafts, a.crafts);
        // Stale with two different values: nothing applies.
        let mut b = crafty();
        b.data_mut().crafts = Record::default().with(Craft::Alchemy, 50, 0);
        let mixed = encode(&main, [&b, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&mixed, b"rewritten").unwrap();
        assert!(!exact);
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.crafts.is_default()));
        // Stale with one shared value: every record takes it.
        let shared = encode(&main, [&a, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&shared, b"rewritten").unwrap();
        let mut records = [plain.clone(), plain.clone(), plain];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.crafts == a.crafts));
    }
}
