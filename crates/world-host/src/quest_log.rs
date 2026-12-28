//! The quest ledger (`world_core::quest_log::Ledger`: fame, quest statuses,
//! quest key items and the quest pouch) kept beside a save or journal, not
//! in it.
//!
//! No save or journal field holds it, so it rides in its own sidecar
//! `<file>.questlog`, which no older build opens:
//!
//! - magic `FFXIQLG1`, version u32 (4; 1 and 2 had shorter records, without the
//!   progress of quests of several steps and without their counts, 3 counts of
//!   16 bits; all still read), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `Ledger::encode` bytes (`quest_log::RECORD_SIZE`);
//! - a fingerprint (u64) of everything before it.
//!
//! Only records with a ledger are written; the file is removed when none
//! has one. Written and read like `.meal` (`crate::meals`): exact bytes
//! apply by record; a sidecar left stale by an older build that rewrote
//! the main file still applies when every entry holds the same value;
//! otherwise, or when damaged, nothing applies and loading goes on (the
//! character then has no fame and no quests begun).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::quest_log::{Ledger, RECORD_SIZE, RECORD_SIZE_V1, RECORD_SIZE_V2, RECORD_SIZE_V3};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIQLG1";
const VERSION: u32 = 4;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 24;

/// The sidecar of `main` (its file name plus `.questlog`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".questlog");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds meal.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.quest_log.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.quest_log.encode());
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
/// each entry's record index and meal.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Ledger)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid quest ledger sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged quest ledger sidecar".into());
    }
    // Version 1 (an older build's) holds the shorter records without step
    // progress; they read as ledgers with no quest of several steps begun.
    let size = match u32::from_le_bytes(data[8..12].try_into().unwrap()) {
        1 => RECORD_SIZE_V1,
        2 => RECORD_SIZE_V2,
        3 => RECORD_SIZE_V3,
        VERSION => RECORD_SIZE,
        _ => return Err("unknown quest ledger sidecar version".into()),
    };
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Ledger)> = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = data
            .get(at..at + 2 + size)
            .ok_or("quest ledger sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid quest ledger sidecar order".into());
        }
        let record = Ledger::decode(&entry[2..])?;
        if record.is_default() {
            return Err("invalid quest ledger sidecar record".into());
        }
        at += 2 + size;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("quest ledger sidecar extent".into());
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
                Err(format!("remove quest ledger sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Quest ledger not kept beside {}: {error}", main.display());
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the meal its sidecar keeps.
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
    kept: &[(usize, Ledger)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().quest_log = *c;
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Quest ledger kept beside an older build's save applies to every record");
        for record in records {
            record.data_mut().quest_log = *first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record with Bastok fame (`more`: a little more of it).
    fn famed(more: bool) -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut ledger = Ledger::default();
        ledger.add_fame(1, if more { 60 } else { 30 });
        ledger.accept(world_core::quest_log::quest(1, 39).unwrap());
        s.data_mut().quest_log = ledger;
        s
    }

    #[test]
    fn the_ledger_binds_to_the_main_bytes_and_refuses_damage() {
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(b"main", [&plain].into_iter()).is_none());
        let a = famed(false);
        let bytes = encode(b"main", [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, b"main").unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.quest_log)]);
        assert!(!decode(&bytes, b"other").unwrap().0);
        let mut bad = bytes.clone();
        bad[HEADER + 5] ^= 1;
        assert!(decode(&bad, b"main").is_err());
        assert!(decode(&bytes[..bytes.len() - 1], b"main").is_err());
    }

    /// A sidecar of version `n` holding `record` as record 0.
    fn older(n: u32, record: &[u8]) -> Vec<u8> {
        let mut old = Vec::new();
        old.extend_from_slice(MAGIC);
        old.extend_from_slice(&n.to_le_bytes());
        old.extend_from_slice(&4u64.to_le_bytes());
        old.extend_from_slice(&fingerprint(b"main").to_le_bytes());
        old.extend_from_slice(&1u16.to_le_bytes());
        old.extend_from_slice(&0u16.to_le_bytes());
        old.extend_from_slice(record);
        let check = fingerprint(&old);
        old.extend_from_slice(&check.to_le_bytes());
        old
    }

    /// 0.142.0-rc20's sidecar (version 3: counts of 16 bits) keeps every
    /// quest, its place and its count.
    #[test]
    fn an_rc20_sidecar_keeps_its_quests() {
        let mut ledger = famed(false).quest_log;
        let blade = world_core::quest_log::chain(1, 28).unwrap();
        ledger.advance(blade);
        ledger.advance(blade);
        ledger.count_defeat();
        let now = ledger.encode();
        let mut v3 = now[..RECORD_SIZE_V2].to_vec();
        v3[0] = 3;
        for count in now[RECORD_SIZE_V2..].chunks(4) {
            v3.extend_from_slice(&count[..2]);
        }
        let (exact, kept) = decode(&older(3, &v3), b"main").unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(0, ledger)]);
        assert_eq!(
            (kept[0].1.steps_done(blade), kept[0].1.count(blade)),
            (2, 1)
        );
    }

    /// A version 1 sidecar (shorter records) still reads.
    #[test]
    fn an_older_builds_sidecar_reads() {
        let a = famed(false);
        let record = a.quest_log.encode();
        let mut old = Vec::new();
        old.extend_from_slice(MAGIC);
        old.extend_from_slice(&1u32.to_le_bytes());
        old.extend_from_slice(&4u64.to_le_bytes());
        old.extend_from_slice(&fingerprint(b"main").to_le_bytes());
        old.extend_from_slice(&1u16.to_le_bytes());
        old.extend_from_slice(&0u16.to_le_bytes());
        let mut v1 = record[..RECORD_SIZE_V1].to_vec();
        v1[0] = 1;
        old.extend_from_slice(&v1);
        let check = fingerprint(&old);
        old.extend_from_slice(&check.to_le_bytes());
        let (exact, kept) = decode(&old, b"main").unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(0, a.quest_log)]);
    }

    #[test]
    fn exact_sidecars_apply_by_record_and_stale_ones_only_when_shared() {
        let (a, b) = (famed(false), famed(true));
        let kept = vec![(0, a.quest_log), (2, b.quest_log)];
        let mut records = vec![crate::save::tests::wave_a_sample(); 3];
        apply_kept(true, &kept, records.iter_mut());
        assert_eq!(records[0].quest_log, a.quest_log);
        assert!(records[1].quest_log.is_default());
        assert_eq!(records[2].quest_log, b.quest_log);
        // Stale and different: nothing applies.
        let mut records = vec![crate::save::tests::wave_a_sample(); 2];
        apply_kept(false, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.quest_log.is_default()));
        // Stale and shared: every record gets it.
        let shared = vec![(0, a.quest_log), (1, a.quest_log)];
        apply_kept(false, &shared, records.iter_mut());
        assert!(records.iter().all(|r| r.quest_log == a.quest_log));
    }
}
