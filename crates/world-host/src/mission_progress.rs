//! re835: Wings of the Goddess and Seekers of Adoulin progress past what
//! the saved records hold, kept beside a save, not in it.
//!
//! WotG missions 9-14 and their variables (`world_core::wotg`), and SoA
//! missions 1-7 onward, Flavors of Our Lives, the imprimaturs and the
//! Adoulin fame (`world_core::soa`) are values the WTG1 and SOA1 records
//! of v116 and earlier refuse (every byte of both is checked), so a later
//! mission is recorded as WotG mission 8 / SoA 1-6 at status 0 and the true
//! progress lives in a sidecar `<file>.missions` next to the save or
//! journal, as re831 (`crate::trust_recasts`) and re833
//! (`crate::quest_answers`) did:
//!
//! - magic `FFXIMIS1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64): the sidecar applies only to exactly those bytes, so a
//!   save rewritten by any other build (or an upgrade tool) ignores it;
//! - the record count (u16), then per record its index in file order (u16),
//!   a presence byte (bit 0 WotG, bit 1 SoA, nothing else) and the present
//!   extensions (`wotg::EXTENSION_SIZE`, then `soa::EXTENSION_SIZE` bytes);
//! - a fingerprint (u64) of everything before it.
//!
//! It is written atomically before the main file and removed when no record
//! holds such progress. A missing, stale or damaged sidecar leaves the
//! records as saved (WotG mission 8, SoA 1-6, Flavors of Our Lives not
//! begun); it never blocks loading or saving. An extension applies only to
//! the record it was taken from and only when the result is valid. Older
//! builds never open it; a character deletion moves it with the journal
//! (it shares the journal's stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::{soa, wotg};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIMIS1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const WINGS: u8 = 1;
const ADOULIN: u8 = 2;
const MAX_BYTES: usize = 1 << 20;

/// The sidecar of `main` (its file name plus `.missions`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".missions");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds progress past its saved records.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let w = record.wotg.extension();
        let s = record.soa.extension();
        if w.is_none() && s.is_none() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.push((u8::from(w.is_some()) * WINGS) | (u8::from(s.is_some()) * ADOULIN));
        if let Some(w) = w {
            body.extend_from_slice(&w);
        }
        if let Some(s) = s {
            body.extend_from_slice(&s);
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

/// One record's kept extensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub index: usize,
    pub wotg: Option<[u8; wotg::EXTENSION_SIZE]>,
    pub soa: Option<[u8; soa::EXTENSION_SIZE]>,
}

/// The extensions per record index the sidecar `bytes` holds for `main`.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<Vec<Kept>, String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid missions sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged missions sidecar".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    if data[8..12] != VERSION.to_le_bytes() {
        return Err("unknown missions sidecar version".into());
    }
    if u64_at(12) != main.len() as u64 || u64_at(20) != fingerprint(main) {
        return Err("missions sidecar belongs to other save bytes".into());
    }
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<Kept> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 3).ok_or("missions sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let present = head[2];
        at += 3;
        if present == 0
            || present & !(WINGS | ADOULIN) != 0
            || out.last().is_some_and(|k| k.index >= index)
        {
            return Err("invalid missions sidecar record".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            let b = data.get(at..at + n).ok_or("missions sidecar extent")?;
            at += n;
            Ok(b)
        };
        let w = if present & WINGS != 0 {
            Some(take(wotg::EXTENSION_SIZE)?.try_into().unwrap())
        } else {
            None
        };
        let s = if present & ADOULIN != 0 {
            Some(take(soa::EXTENSION_SIZE)?.try_into().unwrap())
        } else {
            None
        };
        out.push(Kept {
            index,
            wotg: w,
            soa: s,
        });
    }
    if at != data.len() {
        return Err("missions sidecar extent".into());
    }
    Ok(out)
}

/// Before `main` is replaced by `bytes`: write (atomically) or remove its
/// sidecar, and (re839) the coalition desk's (`crate::coalition_desk`). A
/// failure is logged, never fatal.
pub fn write<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a Snapshot>) {
    let records: Vec<&Snapshot> = records.collect();
    // The account bank's first: it tells the files after it apart.
    crate::account_bank::write(main, bytes, records.iter().copied());
    write_missions(main, bytes, records.iter().copied());
    crate::coalition_desk::write(main, bytes, records.iter().copied());
    // re876: crafting.
    crate::crafts::write(main, bytes, records.iter().copied());
    // re919: the crafting extras.
    crate::craft_extras::write(main, bytes, records.iter().copied());
    // re878: fishing.
    crate::fishing::write(main, bytes, records.iter().copied());
    // re916: fishing attire and the day's catches.
    crate::angling::write(main, bytes, records.iter().copied());
    // The meal.
    crate::meals::write(main, bytes, records.iter().copied());
    // Conquest points and Signet.
    crate::conquest::write(main, bytes, records.iter().copied());
    // Records of Eminence.
    crate::roe::write(main, bytes, records.iter().copied());
    // The Mog House room.
    crate::mog_room::write(main, bytes, records.iter().copied());
    // The equipment in the home storage and the Mog Safe.
    crate::stored::write(main, bytes, records.iter().copied());
    // A Crystalline Prophecy.
    crate::acp::write(main, bytes, records.iter().copied());
    // The level 76-99 abilities' recasts.
    crate::post75_abilities::write(main, bytes, records.iter().copied());
    crate::job_kit::write(main, bytes, records.iter().copied());
    crate::item_uses::write(main, bytes, records.iter().copied());
    // Dynamis progress.
    crate::dynamis::write(main, bytes, records.iter().copied());
    // A Moogle Kupo d'Etat.
    crate::amk::write(main, bytes, records.iter().copied());
    // A Shantotto Ascension.
    crate::asa::write(main, bytes, records.iter().copied());
    // Rhapsodies of Vana'diel.
    crate::rov::write(main, bytes, records.iter().copied());
    // Assault progress.
    crate::assault::write(main, bytes, records.iter().copied());
    // Nyzul Isle progress.
    crate::nyzul::write(main, bytes, records.iter().copied());
    // The side systems.
    crate::side_systems::write(main, bytes, records.iter().copied());
    // The Vigil weapons' weapon skill points.
    crate::weapon_points::write(main, bytes, records.iter().copied());
    crate::magic_skills::write(main, bytes, records.iter().copied());
    crate::quest_log::write(main, bytes, records.iter().copied());
    // re846: the kept items and titles.
    crate::extras::write(main, bytes, records.into_iter());
}

fn write_missions<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a Snapshot>) {
    let side = path(main);
    let result = match encode(bytes, records) {
        Some(sidecar) => SaveStore {
            zone: 0,
            path: side.clone(),
        }
        .replace_with(|file| file.write_all(&sidecar)),
        None => match fs::remove_file(&side) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove missions sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Mission progress not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the progress its sidecar keeps, then (re839) its coalition desk
/// (`crate::coalition_desk`). An absent, stale or damaged sidecar leaves
/// the records as decoded.
pub fn apply<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a mut Snapshot>) {
    let mut records: Vec<&mut Snapshot> = records.collect();
    apply_missions(main, bytes, records.iter_mut().map(|r| &mut **r));
    crate::coalition_desk::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // re876: crafting.
    crate::crafts::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // re919: the crafting extras (after `.crafts`, which sets the record).
    crate::craft_extras::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // re878: fishing.
    crate::fishing::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // re916: fishing attire and the day's catches.
    crate::angling::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The meal.
    crate::meals::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Conquest points and Signet.
    crate::conquest::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Records of Eminence.
    crate::roe::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The Mog House room.
    crate::mog_room::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // What it knows of the account bank (part of that record in play).
    crate::account_bank::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The equipment in the home storage and the Mog Safe.
    crate::stored::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // A Crystalline Prophecy.
    crate::acp::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The level 76-99 abilities' recasts.
    crate::post75_abilities::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    crate::job_kit::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    crate::item_uses::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Dynamis progress.
    crate::dynamis::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // A Moogle Kupo d'Etat.
    crate::amk::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // A Shantotto Ascension.
    crate::asa::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Rhapsodies of Vana'diel.
    crate::rov::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Assault progress.
    crate::assault::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // Nyzul Isle progress.
    crate::nyzul::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The side systems.
    crate::side_systems::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // The Vigil weapons' weapon skill points.
    crate::weapon_points::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    crate::magic_skills::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    crate::quest_log::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // re846: the kept items and titles.
    crate::extras::apply(main, bytes, records.iter_mut().map(|r| &mut **r));
    // What was worn from the Mog Wardrobes.
    for record in records {
        crate::mog_room::wear(record, &world_core::loadout::Slot::ALL);
    }
}

fn apply_missions<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a mut Snapshot>) {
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
        if let Some(w) = k.wotg {
            let keys = record.key_items;
            let p = record.wotg.with_extension(w, &keys);
            record.data_mut().wotg = p;
        }
        if let Some(s) = k.soa {
            let r = record.soa.with_extension(s);
            record.data_mut().soa = r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missions_sidecar_binds_to_the_exact_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let mut a = crate::save::tests::wave_a_sample();
        a.data_mut().wotg = wotg::Progress::wings_seed(wotg::DAUGHTER_OF_A_KNIGHT, 3).unwrap();
        a.data_mut().soa = soa::Record::adoulin_seed(soa::BUDDING_PROSPECTS).unwrap();
        let b = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&b].into_iter()).is_none());
        let bytes = encode(&main, [&b, &a].into_iter()).unwrap();
        let kept = decode(&bytes, &main).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].index, 1);
        assert_eq!(kept[0].wotg, a.wotg.extension());
        assert_eq!(kept[0].soa, a.soa.extension());
        assert!(decode(&bytes, b"other bytes").is_err());
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.missions")
        );
    }
}
