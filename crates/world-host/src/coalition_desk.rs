//! re839: the Coalition Assignment desk (`world_core::coalition`,
//! ENGINE-AUTHORED) kept beside a save, not in it.
//!
//! The imprimaturs spent and the Adoulin fame already ride in re835's
//! `.missions` sidecar (`crate::mission_progress`, whose format v118 reads);
//! the desk itself (imprimaturs held, the held assignment and its progress,
//! the first visit) is new and rides in its own sidecar
//! `<file>.coalition`, so no older reader ever sees an unknown byte:
//!
//! - magic `FFXICOA1`, version u32, the main file's length (u64) and
//!   fingerprint (u64): it applies only to exactly those bytes;
//! - the record count (u16), then per record its index in file order (u16)
//!   and, version 1, the desk's `world_core::soa::COALITION_SIZE` bytes;
//!   re842, version 2: a presence byte (1 the desk, 2 the story), the desk's
//!   bytes when present and the [`STORY_SIZE`] story bytes when present;
//! - a fingerprint (u64) of everything before it.
//!
//! re842: the story bytes hold what v117 and v118 refuse in their own
//! records and in `.missions`: the Crystal War extension
//! (`world_core::crystal_war::Log::extension`: Perils of the Griffon and
//! Light in the Darkness complete, In a Haze of Glory), WotG mission 14
//! past status 0 or a later mission (`world_core::wotg::Progress::story`)
//! and the Seekers of Adoulin mission `Timer` day
//! (`world_core::soa::Record::mission_day`). Builds before re842 never read
//! version 2 (re839 was never packaged); this build reads both.
//!
//! Written atomically with the `.missions` sidecar before the main file,
//! removed when no record holds anything. A missing, stale or damaged
//! sidecar leaves every desk fresh (the first visit gives the imprimaturs
//! again, no assignment held) and the records as `.missions` left them; it
//! never blocks loading or saving. A desk or story applies only to the
//! record it was taken from and only when valid. Builds before re839 never
//! open it; a character deletion moves it with the journal (it shares the
//! journal's stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::coalition;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXICOA1";
const VERSION: u32 = 2;
const VERSION_ONE: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;
const DESK: u8 = 1;
const STORY: u8 = 2;
/// re842: the story bytes per record.
pub const STORY_SIZE: usize = 16;
const CW: std::ops::Range<usize> = 0..world_core::crystal_war::EXTENSION_SIZE;
const WINGS: std::ops::Range<usize> = 6..8;
const ADOULIN: std::ops::Range<usize> = 8..10;

/// One record's kept bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub index: usize,
    pub desk: Option<[u8; world_core::soa::COALITION_SIZE]>,
    pub story: Option<[u8; STORY_SIZE]>,
}

/// The sidecar of `main` (its file name plus `.coalition`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".coalition");
    main.with_file_name(name)
}

/// re842: a record's story bytes, `None` when every part is unused.
pub fn story(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let cw = record.wotg.quests().extension();
    let wings = record.wotg.story();
    let day = record.soa.mission_day();
    if cw.is_none() && wings.is_none() && day == 0 {
        return None;
    }
    let mut b = [0; STORY_SIZE];
    if let Some(cw) = cw {
        b[CW].copy_from_slice(&cw);
    }
    if let Some(w) = wings {
        b[WINGS].copy_from_slice(&w);
    }
    b[ADOULIN].copy_from_slice(&day.to_le_bytes());
    Some(b)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds a desk or a story.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let desk = record.soa.coalition_extension();
        let story = story(record);
        if desk.is_none() && story.is_none() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.push((u8::from(desk.is_some()) * DESK) | (u8::from(story.is_some()) * STORY));
        if let Some(desk) = desk {
            body.extend_from_slice(&desk);
        }
        if let Some(story) = story {
            body.extend_from_slice(&story);
        }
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

/// What the sidecar `bytes` holds for `main`, per record index.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<Vec<Kept>, String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid coalition sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged coalition sidecar".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    if version != VERSION && version != VERSION_ONE {
        return Err("unknown coalition sidecar version".into());
    }
    if u64_at(12) != main.len() as u64 || u64_at(20) != fingerprint(main) {
        return Err("coalition sidecar belongs to other save bytes".into());
    }
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<Kept> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut take = |n: usize| -> Result<&[u8], String> {
            let b = data.get(at..at + n).ok_or("coalition sidecar extent")?;
            at += n;
            Ok(b)
        };
        let head = take(2)?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let present = if version == VERSION_ONE {
            DESK
        } else {
            take(1)?[0]
        };
        if present == 0
            || present & !(DESK | STORY) != 0
            || out.last().is_some_and(|k| k.index >= index)
        {
            return Err("invalid coalition sidecar record".into());
        }
        let desk = if present & DESK != 0 {
            let d: [u8; world_core::soa::COALITION_SIZE] =
                take(world_core::soa::COALITION_SIZE)?.try_into().unwrap();
            coalition::Desk::decode([d[0], d[1], d[2], d[3]])?;
            Some(d)
        } else {
            None
        };
        let story = if present & STORY != 0 {
            let s: [u8; STORY_SIZE] = take(STORY_SIZE)?.try_into().unwrap();
            if s[10..].iter().any(|b| *b != 0) {
                return Err("invalid coalition sidecar story".into());
            }
            Some(s)
        } else {
            None
        };
        out.push(Kept { index, desk, story });
    }
    if at != data.len() {
        return Err("coalition sidecar extent".into());
    }
    Ok(out)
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
                Err(format!("remove coalition sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Coalition desk not kept beside {}: {error}", main.display());
    }
}

/// After `main`'s `bytes` decoded into `records` (file order, their
/// `.missions` progress applied): give each record the desk and (re842)
/// the story its sidecar keeps. An absent, stale or damaged sidecar leaves
/// the desks fresh and the records as they are.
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
        let Some(k) = kept.next_if(|k| k.index == index) else {
            continue;
        };
        if let Some(desk) = k.desk {
            let r = record.soa.with_coalition(desk);
            record.data_mut().soa = r;
        }
        if let Some(s) = k.story {
            apply_story(record, s);
        }
    }
}

/// re842: one record's story bytes applied (each part only onto the
/// record as its own reader left it, and only when valid).
fn apply_story(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    let keys = record.key_items;
    let mut wotg = record.wotg;
    if s[CW].iter().any(|b| *b != 0) {
        let cw: [u8; world_core::crystal_war::EXTENSION_SIZE] = s[CW].try_into().unwrap();
        let log = wotg.quests().with_extension(cw);
        let mut with = wotg;
        *with.quests_mut() = log;
        if with.validate(&keys).is_ok() {
            wotg = with;
        }
    }
    if s[WINGS] != [0, 0] {
        wotg = wotg.with_story([s[6], s[7]], &keys);
    }
    let day = u16::from_le_bytes([s[8], s[9]]);
    let soa = record.soa.with_mission_day(day);
    let data = record.data_mut();
    data.wotg = wotg;
    data.soa = soa;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalition_sidecar_binds_to_the_exact_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let mut a = crate::save::tests::wave_a_sample();
        let mut soa = world_core::soa::Record::coalition_seed(3).unwrap();
        let mut log = Vec::new();
        soa.desk_choose(coalition::Coalition::Peacekeepers, 9, 0, &mut log)
            .unwrap();
        a.data_mut().soa = soa;
        let b = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&b].into_iter()).is_none());
        let bytes = encode(&main, [&b, &a].into_iter()).unwrap();
        let kept = decode(&bytes, &main).unwrap();
        assert_eq!(
            kept,
            vec![Kept {
                index: 1,
                desk: Some(soa.coalition_extension().unwrap()),
                story: None,
            }]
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
            Path::new("/s/character-00ab.journeys.coalition")
        );
    }

    /// re842: re839's version 1 (a desk per record) still reads.
    #[test]
    fn a_version_one_sidecar_still_reads() {
        let main = b"main save bytes".to_vec();
        let desk = world_core::soa::Record::coalition_seed(3)
            .unwrap()
            .coalition_extension()
            .unwrap();
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION_ONE.to_le_bytes());
        out.extend_from_slice(&(main.len() as u64).to_le_bytes());
        out.extend_from_slice(&fingerprint(&main).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&desk);
        let check = fingerprint(&out);
        out.extend_from_slice(&check.to_le_bytes());
        assert_eq!(
            decode(&out, &main).unwrap(),
            vec![Kept {
                index: 0,
                desk: Some(desk),
                story: None,
            }]
        );
    }
}
