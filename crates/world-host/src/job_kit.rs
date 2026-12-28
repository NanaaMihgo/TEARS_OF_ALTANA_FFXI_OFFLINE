//! Abilities, effects and chains up to level 75
//! (`world_core::job_kit::Record`) kept beside a save or journal, not in it,
//! in the sidecar `<file>.kit`. The pattern is `crate::post75_abilities`'s:
//!
//! - magic `FFXIKIT1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64);
//! - the record count (u16), then per record its index in file order (u16),
//!   its length (u16), the count (u8) of the spells the magic record has no
//!   room for (`world_core::expansion_magic::MORE`), each one's id and recast
//!   (u16 each), and the `Record::encode` bytes;
//! - a fingerprint (u64) of everything before it.
//!
//! Only records that hold something are written; the file is removed when
//! none does. An absent, damaged or newer sidecar loads as nothing.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::expansion_magic::More;
use world_core::job_kit::Record;
use world_core::spellbook::Spell;

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIKIT1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;

/// What the sidecar keeps of one save record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub record: Record,
    pub spells: More,
}
impl Kept {
    fn of(s: &Snapshot) -> Self {
        Self {
            record: s.job_kit.clone(),
            spells: s.real_magic.expansion_book().more(),
        }
    }
    fn is_empty(&self) -> bool {
        self.record.is_default() && self.spells.is_empty()
    }
    fn encode(&self) -> Vec<u8> {
        let mut b = vec![self.spells.len() as u8];
        for (spell, recast) in &self.spells {
            b.extend_from_slice(&(*spell as u16).to_le_bytes());
            b.extend_from_slice(&recast.to_le_bytes());
        }
        b.extend_from_slice(&self.record.encode());
        b
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        let (count, rest) = b.split_first().ok_or("kit sidecar extent")?;
        let (spells, record) = rest
            .split_at_checked(usize::from(*count) * 4)
            .ok_or("kit sidecar extent")?;
        let spells = spells
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| {
                let id = u16::from_le_bytes([c[0], c[1]]);
                Ok((Spell::decode(id)?, u16::from_le_bytes([c[2], c[3]])))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            record: Record::decode(record)?,
            spells,
        })
    }
    fn give(&self, s: &mut Snapshot) {
        let data = s.data_mut();
        data.job_kit = self.record.clone();
        if self.spells.is_empty() {
            return;
        }
        if let Err(error) = data.real_magic.restore_more_spells(&self.spells) {
            log::warn!("Spells kept beside the save are left out: {error}");
        }
    }
}

/// The sidecar of `main` (its file name plus `.kit`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".kit");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record has a recast running or an effect up.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.enumerate() {
        let kept = Kept::of(record);
        if kept.is_empty() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        let bytes = kept.encode();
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
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<(bool, Vec<(usize, Kept)>), String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid kit sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged kit sidecar".into());
    }
    if u32::from_le_bytes(data[8..12].try_into().unwrap()) != VERSION {
        return Err("unknown kit sidecar version".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let exact = u64_at(12) == main.len() as u64 && u64_at(20) == fingerprint(main);
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<(usize, Kept)> = Vec::with_capacity(count);
    for _ in 0..count {
        let head = data.get(at..at + 4).ok_or("kit sidecar extent")?;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let length = usize::from(u16::from_le_bytes([head[2], head[3]]));
        if out.last().is_some_and(|(i, _)| *i >= index) {
            return Err("invalid kit sidecar order".into());
        }
        let bytes = data
            .get(at + 4..at + 4 + length)
            .ok_or("kit sidecar extent")?;
        let record = Kept::decode(bytes)?;
        if record.is_empty() {
            return Err("invalid kit sidecar record".into());
        }
        at += 4 + length;
        out.push((index, record));
    }
    if at != data.len() {
        return Err("kit sidecar extent".into());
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
                Err(format!("remove kit sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Ability recasts, effects and chains not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the recasts its sidecar keeps.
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
    kept: &[(usize, Kept)],
    records: impl Iterator<Item = &'a mut Snapshot>,
) {
    if exact {
        let mut kept = kept.iter().peekable();
        for (index, record) in records.enumerate() {
            if let Some((_, c)) = kept.next_if(|(i, _)| *i == index) {
                c.give(record);
            }
        }
        return;
    }
    let Some((_, first)) = kept.first() else {
        return;
    };
    if kept.iter().all(|(_, c)| c == first) {
        log::info!(
            "Ability recasts, effects and chains kept beside an older build's save apply to every record"
        );
        for record in records {
            first.give(record);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::job_kit::{Ability, Effect};

    fn used() -> Snapshot {
        let mut s = crate::save::tests::wave_a_sample();
        let r = &mut s.data_mut().job_kit;
        r.pay(Ability::HasteSamba, 0);
        r.raise(0, Effect::HasteSamba, 600, 5);
        r.chain.defeat(20, 220);
        s
    }

    #[test]
    fn the_record_binds_to_the_main_bytes_and_refuses_damage() {
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&plain].into_iter()).is_none());
        let a = used();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        assert!(exact);
        assert_eq!(kept, vec![(1, Kept::of(&a))]);
        assert!(!decode(&bytes, b"other bytes").unwrap().0);
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(crate::post75_abilities::decode(&bytes, &main).is_err());
    }

    /// A Boost spell learned past the full spell record, and the level 76 to 99
    /// effects, survive the file; a save without the sidecar loads without them.
    #[test]
    fn a_spell_past_the_full_record_and_the_new_effects_come_back() {
        let main = b"main save bytes".to_vec();
        let mut a = used();
        let data = a.data_mut();
        let more = [(Spell::BoostStr, 120), (Spell::Break, 0)];
        data.real_magic
            .restore_more_spells(&more)
            .expect("the spells fit");
        for (n, e) in (0u16..).zip(Effect::ALL) {
            data.job_kit.raise(0, *e, 600, n);
        }
        let bytes = encode(&main, [&a].into_iter()).unwrap();
        let (exact, kept) = decode(&bytes, &main).unwrap();
        let mut back = crate::save::tests::wave_a_sample();
        assert!(back.real_magic.expansion_book().more().is_empty());
        apply_kept(exact, &kept, [&mut back].into_iter());
        assert_eq!(back.job_kit, a.job_kit);
        let learned = back.real_magic.expansion_book().more();
        assert_eq!(learned, a.real_magic.expansion_book().more());
        assert_eq!(learned.len(), 2);
    }

    /// The record comes back from disk; an older save (no sidecar) has an
    /// empty one, and a damaged sidecar is ignored.
    #[test]
    fn a_saved_record_comes_back_and_an_old_save_has_none() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-kit-{}-{}",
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
        crate::mission_progress::write(&main, &bytes, [&plain, &a].into_iter());
        let loaded = load();
        assert!(loaded[0].job_kit.is_default());
        assert_eq!(loaded[1].job_kit, a.job_kit);
        assert_eq!(loaded[1].job_kit.chain.parts().0, 1);
        let mut side = fs::read(path(&main)).unwrap();
        side[40] ^= 1;
        fs::write(path(&main), &side).unwrap();
        assert!(load().iter().all(|r| r.job_kit.is_default()));
        crate::mission_progress::write(&main, &bytes, [&plain, &plain].into_iter());
        assert!(!path(&main).exists());
        assert!(load().iter().all(|r| r.job_kit.is_default()));
        let _ = fs::remove_dir_all(&root);
    }
}
