//! The magic skills (`world_core::magic_skills::State`) kept beside a save
//! or journal, not in it.
//!
//! No save or journal field holds them, so they ride in their own sidecar
//! `<file>.mgs`, the pattern of `.wsp` (`crate::weapon_points`), which no
//! older build opens:
//!
//! - magic `FFXIMGS1`, version u32 (2; 1 is read and regraded), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `State::encode` bytes;
//! - a fingerprint (u64) of everything before it.
//!
//! Only records with trained skills are written; the file is removed when
//! none has any. Reading is `.wsp`'s: a stale or damaged sidecar never stops
//! a save from loading.
//!
//! Upgrade: a save from a build before magic skills has no sidecar, so its
//! skills read as the start its levels give (`magic_skills`).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::magic_skills::{State as Record, RECORD_SIZE};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIMGS1";
const VERSION: u32 = 2;
/// The first build's sidecars: their skills started at the caps
/// (`State::regrade`).
const CAPPED_VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.mgs`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".mgs");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds trained magic skills.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.magic_skills.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.magic_skills.encode());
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

fn version(data: &[u8]) -> u32 {
    u32::from_le_bytes(data[8..12].try_into().unwrap())
}

/// What the sidecar holds: whether it was written for exactly `main`, and
/// each entry's record index and its record.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Record)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid magic skill sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged magic skill sidecar".into());
    }
    if !matches!(version(data), VERSION | CAPPED_VERSION) {
        return Err("unknown magic skill sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Record)> = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = data
            .get(at..at + 2 + RECORD_SIZE)
            .ok_or("magic skill sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid magic skill sidecar order".into());
        }
        let record = Record::decode(&entry[2..])?;
        if record.is_default() {
            return Err("invalid magic skill sidecar record".into());
        }
        at += 2 + RECORD_SIZE;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("magic skill sidecar extent".into());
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
                Err(format!("remove magic skill sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Magic skills not kept beside {}: {error}", main.display());
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the skills its sidecar keeps.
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
        Ok((exact, kept)) => {
            apply_kept(exact, version(&sidecar) == CAPPED_VERSION, &kept, records);
        }
        Err(error) => log::info!("Ignoring {}: {error}", side.display()),
    }
}

fn apply_kept<'a>(
    exact: bool,
    capped: bool,
    kept: &[(usize, Record)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    let give = |record: &mut Snapshot, skills: Record| {
        let career = record.career;
        record.data_mut().magic_skills = if capped {
            skills.regrade(career)
        } else {
            skills
        };
    };
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                give(record, *c);
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Magic skills kept beside an older build's save apply to every record");
        for record in records {
            give(record, *first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{jobs::Job, magic_skills::Skill, melee_skills};

    #[test]
    fn trained_skills_return_and_a_damaged_sidecar_is_ignored() {
        let plain = crate::save::tests::wave_a_sample();
        let mut trained = plain.clone();
        let career = world_core::jobs::Career::start_timed(Job::BlackMage).unwrap();
        let mut skills = Record::default();
        for _ in 0..20 {
            skills.train(career, Skill::Elemental, 1, melee_skills::State::default());
        }
        assert!(!skills.is_default());
        trained.data_mut().magic_skills = skills;
        let main = b"the main file";
        assert!(encode(main, [&plain].into_iter()).is_none());
        let bytes = encode(main, [&plain, &trained].into_iter()).unwrap();
        assert_eq!(decode(&bytes, main).unwrap(), (true, vec![(1, skills)]));
        assert!(!decode(&bytes, b"another file").unwrap().0);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, main).is_err(), "byte {i}");
        }
        let (mut a, mut b) = (plain.clone(), plain.clone());
        let (exact, kept) = decode(&bytes, main).unwrap();
        apply_kept(exact, false, &kept, [&mut a, &mut b].into_iter());
        assert!(a.magic_skills.is_default());
        assert_eq!(b.magic_skills, skills);
    }

    /// A first-build sidecar (version 1) held skills already at their caps:
    /// they come back at today's start, with room to train.
    #[test]
    fn a_first_builds_capped_skills_come_back_trainable() {
        let mut saved = crate::save::tests::wave_a_sample();
        let mut career = world_core::jobs::Career::start_campaign(
            Job::BlackMage,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let to_five = world_core::campaign::progression()
            .unwrap()
            .threshold(5)
            .unwrap();
        career
            .award(to_five, world_core::job_content::rules_for(career).unwrap())
            .unwrap();
        saved.data_mut().career = career;
        let mut capped = Record::default();
        for _ in 0..5_000 {
            capped.train(career, Skill::Elemental, 5, melee_skills::State::default());
        }
        let most = capped.raw(career, Skill::Elemental);
        saved.data_mut().magic_skills = capped;
        let main = b"the main file";
        let mut bytes = encode(main, [&saved].into_iter()).unwrap();
        bytes[8..12].copy_from_slice(&CAPPED_VERSION.to_le_bytes());
        let end = bytes.len() - 8;
        let check = fingerprint(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&check);
        let (exact, kept) = decode(&bytes, main).unwrap();
        let old = version(&bytes) == CAPPED_VERSION;
        apply_kept(exact, old, &kept, [&mut saved].into_iter());
        let now = saved.magic_skills.raw(career, Skill::Elemental);
        assert!(now < most, "{now} of {most}");
        assert_eq!(
            now,
            Record::default().raw(career, Skill::Elemental),
            "today's start"
        );
    }
}
