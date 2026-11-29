//! re833: offer answers the server keeps (LandSandBoat quest variables)
//! beside a save, not in it.
//!
//! Steamed Rams remembers a declined offer (LandSandBoat's `Option`: the
//! next talk plays Mainchelite's event 8 or 11 instead of 7 or 10). Every
//! byte of the Crystal War record CWQ1 is checked by the builds before this
//! one, so a new bit there would make v116 and earlier refuse the save. As
//! re831 did for the call recasts (`crate::trust_recasts`), the answers live
//! in a sidecar `<file>.answers` next to the save or journal:
//!
//! - magic `FFXIANS1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64): the sidecar applies only to exactly those bytes, so a
//!   save rewritten by any other build (or an upgrade tool) ignores it;
//! - the record count (u16), then per record its index in file order (u16)
//!   and its answer bits (u8, `crystal_war::ANSWERS`);
//! - a fingerprint (u64) of everything before it.
//!
//! It is written atomically before the main file and removed when no record
//! holds an answer. A missing, stale or damaged sidecar means no answers
//! (the offer simply plays its first event again); it never blocks loading
//! or saving. Older builds never open it; a character deletion moves it
//! with the journal (it shares the journal's stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIANS1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const ENTRY: usize = 3;
const MAX_BYTES: usize = 1 << 16;

/// The sidecar of `main` (its file name plus `.answers`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".answers");
    main.with_file_name(name)
}

fn answers(record: &Snapshot) -> u8 {
    record.wotg.quests().answers()
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds an answer.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let bits = answers(record);
        if bits == 0 {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.push(bits);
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

/// The answer bits per record index the sidecar `bytes` holds for `main`.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<Vec<(usize, u8)>, String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid answers sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged answers sidecar".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    if data[8..12] != VERSION.to_le_bytes() {
        return Err("unknown answers sidecar version".into());
    }
    if u64_at(12) != main.len() as u64 || u64_at(20) != fingerprint(main) {
        return Err("answers sidecar belongs to other save bytes".into());
    }
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    if data.len() != HEADER + count * ENTRY {
        return Err("answers sidecar extent".into());
    }
    let mut out: Vec<(usize, u8)> = Vec::with_capacity(count);
    for entry in data[HEADER..].as_chunks::<ENTRY>().0 {
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        let bits = entry[2];
        if bits == 0 || out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid answers sidecar record".into());
        }
        out.push((index, bits));
    }
    Ok(out)
}

/// Before `main` is replaced by `bytes`: write (atomically) or remove its
/// sidecar. A failure is logged, never fatal: losing an answer only plays an
/// offer's first event again.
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
                Err(format!("remove answers sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Offer answers not kept beside {}: {error}", main.display());
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the answers its sidecar keeps. An absent, stale or damaged sidecar
/// leaves the records as decoded.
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
        let Some((_, bits)) = kept.next_if(|(i, _)| *i == index) else {
            continue;
        };
        let log = record.wotg.quests().with_answers(bits);
        *record.data_mut().wotg.quests_mut() = log;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::crystal_war::RAMS_DECLINED;

    #[test]
    fn answers_sidecar_binds_to_the_exact_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let mut a = crate::save::tests::wave_a_sample();
        let declined = a.wotg.quests().with_answers(RAMS_DECLINED);
        *a.data_mut().wotg.quests_mut() = declined;
        let b = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&b].into_iter()).is_none());
        let bytes = encode(&main, [&b, &a].into_iter()).unwrap();
        assert_eq!(decode(&bytes, &main).unwrap(), [(1, RAMS_DECLINED)]);
        assert!(decode(&bytes, b"other bytes").is_err());
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.answers")
        );
    }
}
