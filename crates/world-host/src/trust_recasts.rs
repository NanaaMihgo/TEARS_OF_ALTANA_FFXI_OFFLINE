//! re831: running Trust call recasts kept beside a save, not in it.
//!
//! re830 counted the recasts in TRU1 byte 204 and appended them after the
//! 208-byte record, which every build before it refuses ("tail save envelope
//! length mismatch"). One saves folder serves every package build, so the
//! save and the journal keep the re823 layout and the recasts live in a
//! sidecar `<file>.recasts` next to them:
//!
//! - magic `FFXITRC1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64): the sidecar applies only to exactly those bytes, so a
//!   save rewritten by any other build (or the upgrade tools) ignores it;
//! - the record count (u16), then per record its index in file order (u16),
//!   its entry count (u8, 1..=32) and the entries (key u16, ticks left u16,
//!   keys ascending, as `trust::Record::encode_recasts`);
//! - a fingerprint (u64) of everything before it.
//!
//! The sidecar is written atomically before the main file and removed when
//! no recast runs. A missing, stale or damaged sidecar means no recasts (they
//! last at most four minutes); it never blocks loading or saving. Older
//! builds never open it, and a character deletion moves it with the
//! journal (`character-<id>.journeys.recasts` shares the journal's stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::trust;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXITRC1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
/// Bounded read (far above 32 records of 32 entries).
const MAX_BYTES: usize = 1 << 16;

/// The sidecar of `main` (its file name plus `.recasts`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".recasts");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record carries a running recast.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let n = record.trust.recast_count();
        if n == 0 {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.push(n as u8);
        body.extend_from_slice(&record.trust.encode_recasts());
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

/// The recasts one record keeps: its index in file order, (key, ticks left).
pub type Kept = (usize, Vec<(u16, u16)>);

/// The recasts per record index the sidecar `bytes` holds for `main`.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<Vec<Kept>, String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid recast sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged recast sidecar".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    if data[8..12] != VERSION.to_le_bytes() {
        return Err("unknown recast sidecar version".into());
    }
    if u64_at(12) != main.len() as u64 || u64_at(20) != fingerprint(main) {
        return Err("recast sidecar belongs to other save bytes".into());
    }
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<Kept> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 3).ok_or("truncated recast sidecar")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let n = usize::from(head[2]);
        if n == 0 || n > trust::MAX_RECASTS || out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid recast sidecar record".into());
        }
        at += 3;
        let raw = data
            .get(at..at + n * trust::RECAST_ENTRY)
            .ok_or("truncated recast sidecar")?;
        let entries = raw
            .as_chunks::<{ trust::RECAST_ENTRY }>()
            .0
            .iter()
            .map(|e| {
                (
                    u16::from_le_bytes([e[0], e[1]]),
                    u16::from_le_bytes([e[2], e[3]]),
                )
            })
            .collect();
        out.push((index, entries));
        at += n * trust::RECAST_ENTRY;
    }
    if at != data.len() {
        return Err("trailing recast sidecar bytes".into());
    }
    Ok(out)
}

/// Before `main` is replaced by `bytes`: write (atomically) or remove its
/// sidecar. A failure is logged, never fatal: losing a recast only lets an
/// alter ego be called early.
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
                Err(format!("remove recast sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Trust call recasts not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the recasts its sidecar keeps. A record that already carries
/// recasts (re830's layout) keeps them; an absent, stale or damaged sidecar,
/// or entries a record cannot hold, leave the records as decoded.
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
    let kept = match decode(&sidecar, bytes) {
        Ok(kept) => kept,
        Err(error) => {
            log::info!("Ignoring {}: {error}", side.display());
            return;
        }
    };
    let mut kept = kept.into_iter().peekable();
    for (index, record) in records.enumerate() {
        let Some((_, entries)) = kept.next_if(|(i, _)| *i == index) else {
            continue;
        };
        if record.trust.recast_count() > 0 {
            continue;
        }
        let with = record
            .trust
            .with_recasts(entries.iter().map(|(k, t)| (*k, u32::from(*t))));
        if with.validate().is_ok() && with.recast_count() == entries.len() {
            record.data_mut().trust = with;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_binds_to_the_exact_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let mut a = crate::save::tests::wave_a_sample();
        a.data_mut().trust = trust::Record::verification_seed()
            .unwrap()
            .with_recasts([(899, 600), (902, 30)]);
        let b = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&b].into_iter()).is_none());
        let bytes = encode(&main, [&b, &a].into_iter()).unwrap();
        assert_eq!(
            decode(&bytes, &main).unwrap(),
            [(1, vec![(899, 600), (902, 30)])]
        );
        assert!(decode(&bytes, b"other bytes").is_err());
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.recasts")
        );
    }
}
