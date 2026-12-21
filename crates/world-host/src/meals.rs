//! The meal a character is under (`world_core::meals::Meal`: the food and
//! the ticks left) kept beside a save or journal, not in it.
//!
//! No save or journal field holds it, so it rides in its own sidecar
//! `<file>.meal`, which no older build opens:
//!
//! - magic `FFXIMEA1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16)
//!   and its `Meal::encode` bytes (`meals::RECORD_SIZE`);
//! - a fingerprint (u64) of everything before it.
//!
//! Only records with a meal are written; the file is removed when none
//! has one. Written atomically with the other sidecars before the main
//! file (`crate::mission_progress::write`). Reading is `.angling`'s: exact
//! bytes apply by record; a sidecar left stale by an older build that
//! rewrote the main file still applies when every entry holds the same
//! value; otherwise, or when damaged, nothing applies and loading goes on
//! (the meal is then over).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::meals::{Meal, RECORD_SIZE};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIMEA1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.meal`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".meal");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds meal.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        if record.meal.is_default() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.extend_from_slice(&record.meal.encode());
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
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Meal)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid meal sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged meal sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown meal sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Meal)> = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = data
            .get(at..at + 2 + RECORD_SIZE)
            .ok_or("meal sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([entry[0], entry[1]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid meal sidecar order".into());
        }
        let record = Meal::decode(&entry[2..])?;
        if record.is_default() {
            return Err("invalid meal sidecar record".into());
        }
        at += 2 + RECORD_SIZE;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("meal sidecar extent".into());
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
                Err(format!("remove meal sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!("Fishing attire not kept beside {}: {error}", main.display());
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
    kept: &[(usize, Meal)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                record.data_mut().meal = *c;
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!("Fishing attire kept beside an older build's save applies to every record");
        for record in records {
            record.data_mut().meal = *first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record under Meat Jerky (`fresh`: just eaten; else a minute in).
    fn fed(fresh: bool) -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let mut meal = Meal::eat(world_core::meals::food(4376).unwrap());
        if !fresh {
            for _ in 0..3600 {
                meal.tick();
            }
        }
        s.data_mut().meal = meal;
        s
    }

    /// A full character whose meal or kept gear raises its HP and MP saves,
    /// and the record reads back on its own at the lower maximum.
    #[test]
    fn a_record_at_a_raised_maximum_saves_and_reads_back_on_its_own() {
        let base = crate::save::tests::wave_a_sample();
        let own = base.resource_caps();
        // The Rice Ball's HP +10 and the Apple Pie's MP +25.
        for (food, hp, mp) in [(4405, 10, 0), (4413, 0, 25)] {
            let mut s = base.clone();
            s.data_mut().meal = Meal::eat(world_core::meals::food(food).unwrap());
            let raised = s.resource_caps();
            assert_eq!(raised.hp, own.hp + hp, "{food}");
            assert_eq!(raised.mp, own.mp + if own.mp > 0 { mp } else { 0 });
            let d = s.data_mut();
            d.practice = None;
            d.health.hp = raised.hp;
            d.health.resting = None;
            d.magic.mana = raised.mp;
            s.validate().unwrap();
            let read = Snapshot::decode(&s.encode()).unwrap();
            assert_eq!((read.health.hp, read.magic.mana), (own.hp, own.mp));
            // Resting for the last of the raised HP saves too.
            let d = s.data_mut();
            d.health.hp = own.hp.max(raised.hp - 1);
            d.magic.mana = own.mp.max(raised.mp.saturating_sub(1));
            d.health.resting = Some(5);
            d.health.rest_mode = world_core::health::RestMode::HpMp;
            s.validate().unwrap();
            assert_eq!(
                Snapshot::decode(&s.encode()).unwrap().health.resting,
                None,
                "{food}"
            );
            // Above even the raised maximum stays refused.
            s.data_mut().health.hp = raised.hp + 1;
            assert!(s.validate().is_err());
        }
    }

    #[test]
    fn meal_binds_to_the_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = fed(true);
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, a.meal)]);
        let (exact, _) = decode(&bytes, b"other bytes").unwrap();
        assert!(!exact);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        // Neither `.fishing` nor `.angling` takes these bytes.
        assert!(crate::fishing::decode(&bytes, &main).is_err());
        assert!(crate::angling::decode(&bytes, &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.meal")
        );
    }

    #[test]
    fn exact_sidecars_apply_by_record_and_stale_ones_only_when_shared() {
        let main = b"main save bytes".to_vec();
        let a = fed(true);
        let plain = crate::save::tests::wave_a_sample();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records[0].meal.is_default());
        assert_eq!(records[1].meal, a.meal);
        let b = fed(false);
        assert_ne!(a.meal, b.meal);
        let mixed = encode(&main, [&b, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&mixed, b"rewritten").unwrap();
        assert!(!exact);
        let mut records = [plain.clone(), plain.clone()];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.meal.is_default()));
        let shared = encode(&main, [&a, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&shared, b"rewritten").unwrap();
        let mut records = [plain.clone(), plain.clone(), plain];
        apply_kept(exact, &kept, records.iter_mut());
        assert!(records.iter().all(|r| r.meal == a.meal));
    }
}
