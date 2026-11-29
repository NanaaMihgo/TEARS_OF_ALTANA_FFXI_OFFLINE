//! Bounded local character selection storage. No world state is stored here.
//! Legacy identity is read-only during migration; journeys remain name-bound.
use crate::{
    identity::Profile,
    save::{fingerprint, SaveStore},
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"FFXILIST";
const HEADER: usize = 32;
const PROFILE: usize = 48;
pub const MAX_CHARACTERS: usize = 8;
const MAX_BYTES: usize = HEADER + (4 + crate::identity::MAX_PROFILE_BYTES) * MAX_CHARACTERS + 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roster {
    revision: u64,
    profiles: Vec<Profile>,
    selected: Option<usize>,
}
impl Roster {
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }
    pub fn selected(&self) -> Option<&Profile> {
        self.selected.map(|i| &self.profiles[i])
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    fn validate(&self, persisted: bool) -> Result<(), String> {
        if self.profiles.len() > MAX_CHARACTERS
            || self.selected.is_some_and(|i| i >= self.profiles.len())
            || self.selected.is_none() != self.profiles.is_empty()
            || (persisted && (self.revision == 0 || self.profiles.is_empty()))
        {
            return Err("Invalid character roster bounds/selection/revision.".into());
        }
        for (i, profile) in self.profiles.iter().enumerate() {
            if Profile::with_look(
                profile.name.clone(),
                profile.appearance,
                profile.look,
                profile.starting_job,
            )?
            .with_nation(profile.nation)
                != *profile
            {
                return Err("Noncanonical character profile in roster.".into());
            }
            if self.profiles[..i]
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(&profile.name))
            {
                return Err("A character with that name already exists.".into());
            }
        }
        Ok(())
    }
    fn advance(&mut self) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Character roster revision exhausted.")?;
        Ok(())
    }
    /// Pure candidate; the active roster is unchanged until a successful commit.
    pub fn create(&self, name: String) -> Result<Self, String> {
        self.create_with_appearance(name, crate::identity::Appearance::Default)
    }
    pub fn create_with_appearance(
        &self,
        name: String,
        appearance: crate::identity::Appearance,
    ) -> Result<Self, String> {
        self.create_with_starting_job(name, appearance, None)
    }
    pub fn create_with_starting_job(
        &self,
        name: String,
        appearance: crate::identity::Appearance,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<Self, String> {
        self.create_profile(Profile::with_starting_job(name, appearance, starting_job)?)
    }
    /// Pure candidate adding one constructed profile.
    pub fn create_profile(&self, profile: Profile) -> Result<Self, String> {
        if self.profiles.len() == MAX_CHARACTERS {
            return Err("Character roster is full (8 characters).".into());
        }
        let mut next = self.clone();
        next.selected = Some(next.profiles.len());
        next.profiles.push(profile);
        next.advance()?;
        next.validate(true)?;
        Ok(next)
    }
    pub fn select(&self, index: usize) -> Result<Self, String> {
        if index >= self.profiles.len() {
            return Err("Character selection is out of range.".into());
        }
        let mut next = self.clone();
        next.selected = Some(index);
        next.advance()?;
        next.validate(true)?;
        Ok(next)
    }
    /// Pure candidate without one character. `None` means the roster is now
    /// empty (an empty roster is never encoded). The selection follows the
    /// same character when it survives, else the nearest remaining row.
    pub fn delete(&self, index: usize) -> Result<Option<Self>, String> {
        if index >= self.profiles.len() {
            return Err("Character deletion is out of range.".into());
        }
        if self.profiles.len() == 1 {
            return Ok(None);
        }
        let mut next = self.clone();
        next.profiles.remove(index);
        let selected = self.selected.unwrap_or(0);
        next.selected = Some(match selected.cmp(&index) {
            std::cmp::Ordering::Less => selected,
            std::cmp::Ordering::Greater => selected - 1,
            std::cmp::Ordering::Equal => index.min(next.profiles.len() - 1),
        });
        next.advance()?;
        next.validate(true)?;
        Ok(Some(next))
    }
    fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate(true)?;
        let mut bytes = vec![0; HEADER];
        bytes[..8].copy_from_slice(MAGIC);
        let framed = self.profiles.iter().any(Profile::uses_envelope);
        bytes[8..12].copy_from_slice(&(if framed { 2u32 } else { 1u32 }).to_le_bytes());
        bytes[12..16].copy_from_slice(&(self.profiles.len() as u32).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.revision.to_le_bytes());
        bytes[24..28].copy_from_slice(&(self.selected.unwrap() as u32).to_le_bytes());
        for profile in &self.profiles {
            let record = profile.encode();
            if framed {
                bytes.extend_from_slice(&(record.len() as u32).to_le_bytes());
            }
            bytes.extend_from_slice(&record);
        }
        let check = fingerprint(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        Ok(bytes)
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER + PROFILE + 8
            || bytes.len() > MAX_BYTES
            || &bytes[..8] != MAGIC
            || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1 | 2)
            || bytes[28..32] != [0; 4]
        {
            return Err("Character roster is incomplete or incompatible.".into());
        }
        let count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let framed = bytes[8..12] == 2u32.to_le_bytes();
        if !(1..=MAX_CHARACTERS).contains(&count)
            || (!framed && bytes.len() != HEADER + count * PROFILE + 8)
        {
            return Err("Invalid character roster size/count.".into());
        }
        let end = bytes.len() - 8;
        if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("Character roster is damaged.".into());
        }
        let mut profiles = Vec::with_capacity(count);
        let mut cursor = HEADER;
        for _ in 0..count {
            let len = if framed {
                let next = cursor
                    .checked_add(4)
                    .filter(|n| *n <= end)
                    .ok_or("Truncated profile frame")?;
                let len = u32::from_le_bytes(bytes[cursor..next].try_into().unwrap()) as usize;
                cursor = next;
                if !matches!(len, 48 | 96) {
                    return Err("Invalid profile frame extent".into());
                }
                len
            } else {
                PROFILE
            };
            let next = cursor
                .checked_add(len)
                .filter(|n| *n <= end)
                .ok_or("Truncated profile record")?;
            profiles.push(Profile::decode(&bytes[cursor..next])?);
            cursor = next;
        }
        if cursor != end || (framed && !profiles.iter().any(Profile::uses_envelope)) {
            return Err("Noncanonical roster frames".into());
        }
        let roster = Self {
            revision: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            selected: Some(u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize),
            profiles,
        };
        roster.validate(true)?;
        if roster.encode()? != bytes {
            return Err("Noncanonical character roster".into());
        }
        Ok(roster)
    }
}

pub struct Loaded {
    roster: Roster,
    path: PathBuf,
    original: Option<Vec<u8>>,
    legacy: Option<Vec<u8>>,
}
impl Loaded {
    pub fn roster(&self) -> &Roster {
        &self.roster
    }
}

pub struct Store {
    path: PathBuf,
    legacy: PathBuf,
}
fn read(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Read character identity: {e}")),
    };
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Character identity exceeds supported size.".into());
    }
    Ok(Some(bytes))
}
impl Store {
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("characters.roster"),
            legacy: root.join("character.profile"),
        }
    }
    /// No files/directories are created by loading, including legacy import.
    pub fn load(&self) -> Result<Loaded, String> {
        let original = read(&self.path, MAX_BYTES)?;
        let (roster, legacy) = if let Some(bytes) = &original {
            (Roster::decode(bytes)?, None)
        } else {
            let legacy = read(&self.legacy, crate::identity::MAX_PROFILE_BYTES)?;
            let profiles = legacy
                .as_ref()
                .map(|bytes| Profile::decode(bytes))
                .transpose()?
                .into_iter()
                .collect::<Vec<_>>();
            let selected = (!profiles.is_empty()).then_some(0);
            (
                Roster {
                    revision: 0,
                    profiles,
                    selected,
                },
                legacy,
            )
        };
        Ok(Loaded {
            roster,
            path: self.path.clone(),
            original,
            legacy,
        })
    }
    fn backup_transition(&self, revision: u64, original: &[u8]) -> Result<(), String> {
        let path = self.path.with_extension(format!(
            "roster.before-body-r{revision}-{:016x}.bak",
            fingerprint(original)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => file
                .write_all(original)
                .and_then(|_| file.sync_all())
                .map_err(|e| format!("Roster backup failed; original retained: {e}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if read(&path, MAX_BYTES)?.as_deref() != Some(original) {
                    return Err("Roster backup differs; original retained".into());
                }
            }
            Err(error) => return Err(format!("Create roster backup; original retained: {error}")),
        }
        crate::journal::sync_directory(self.path.parent().ok_or("Roster has no parent")?)
            .map_err(|e| format!("Sync roster backup: {e}"))
    }
    /// Atomic publication while locked; stale or changed legacy readers cannot overwrite.
    pub fn commit(&self, previous: &Loaded, candidate: &Roster) -> Result<Loaded, String> {
        let bytes = candidate.encode()?;
        let prior = &previous.roster;
        if previous.path != self.path
            || candidate.revision
                != prior
                    .revision
                    .checked_add(1)
                    .ok_or("Roster revision exhausted.")?
            || !candidate.profiles.starts_with(&prior.profiles)
            || candidate.profiles.len() > prior.profiles.len() + 1
        {
            return Err("Roster candidate does not extend this committed identity.".into());
        }
        fs::create_dir_all(self.path.parent().ok_or("Roster has no parent")?)
            .map_err(|e| e.to_string())?;
        let _lock = crate::journal::lock(&self.path.with_extension("roster.lock"))?;
        let current = self.load()?;
        if current.original != previous.original || current.legacy != previous.legacy {
            return Err("Character roster changed; reload before selecting or creating.".into());
        }
        if bytes[8..12] == 2u32.to_le_bytes() {
            if let Some(original) = &previous.original {
                if original[8..12] == 1u32.to_le_bytes() {
                    self.backup_transition(prior.revision, original)?;
                }
            }
        }
        SaveStore {
            zone: 0,
            path: self.path.clone(),
        }
        .replace_with(|file| file.write_all(&bytes))?;
        Ok(Loaded {
            roster: candidate.clone(),
            path: self.path.clone(),
            original: Some(bytes),
            legacy: None,
        })
    }
    /// Remove one character from the roster without destroying anything.
    ///
    /// Under the roster lock (and the character's journey lock) this creates a
    /// new dated directory `deleted-characters/<UTC stamp>-<name>/` inside the
    /// save directory, copies the roster bytes there, moves every
    /// `character-<name hash>.*` journey/backup file of that character into it
    /// (lock files are never moved or unlinked), and only then publishes the
    /// shorter roster. Deleting the last character moves the roster file (and
    /// any legacy `character.profile`) into the backup instead. A failure
    /// before publication moves the files back. Nothing is ever unlinked.
    pub fn delete(
        &self,
        previous: &Loaded,
        index: usize,
        now: std::time::SystemTime,
    ) -> Result<Deleted, String> {
        let prior = &previous.roster;
        if previous.path != self.path {
            return Err("Roster deletion does not match this store.".into());
        }
        let profile = prior
            .profiles
            .get(index)
            .ok_or("Character deletion is out of range.")?
            .clone();
        let candidate = prior.delete(index)?;
        let root = self.path.parent().ok_or("Roster has no parent")?;
        let _lock = crate::journal::lock(&self.path.with_extension("roster.lock"))?;
        let current = self.load()?;
        if current.original != previous.original || current.legacy != previous.legacy {
            return Err("Character roster changed; reload before deleting.".into());
        }
        let journal = crate::journal::Store::new(root, &profile)?;
        let _journey = crate::journal::lock(&journal.path().with_extension("journeys.lock"))?;
        let stem = journal
            .path()
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("Journey path has no name")?
            .to_owned();
        let mut sources = Vec::new();
        for entry in fs::read_dir(root).map_err(|e| format!("List save directory: {e}"))? {
            let entry = entry.map_err(|e| format!("List save directory: {e}"))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&format!("{stem}."))
                && !name.ends_with(".lock")
                && entry.file_type().map_err(|e| e.to_string())?.is_file()
            {
                sources.push(name);
            }
        }
        sources.sort();
        let legacy_name = "character.profile";
        let legacy = read(&self.legacy, crate::identity::MAX_PROFILE_BYTES)?;
        if legacy.is_some()
            && (candidate.is_none()
                || legacy
                    .as_deref()
                    .is_some_and(|b| Profile::decode(b).is_ok_and(|p| p == profile)))
        {
            sources.push(legacy_name.into());
        }
        let roster_name = "characters.roster";
        if candidate.is_none() && previous.original.is_some() {
            sources.push(roster_name.into());
        }
        let parent = root.join(DELETED_DIR);
        fs::create_dir_all(&parent).map_err(|e| format!("Create deletion backups: {e}"))?;
        let stamp = utc_stamp(now);
        let mut backup = None;
        for n in 1..=64 {
            let leaf = if n == 1 {
                format!("{stamp}-{}", profile.name)
            } else {
                format!("{stamp}-{}-{n}", profile.name)
            };
            match fs::create_dir(parent.join(&leaf)) {
                Ok(()) => {
                    backup = Some(parent.join(leaf));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("Create deletion backup: {e}")),
            }
        }
        let backup = backup.ok_or("Could not create a unique deletion backup directory.")?;
        let write_new = |name: &str, bytes: &[u8]| -> Result<(), String> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(backup.join(name))
                .map_err(|e| format!("Write deletion backup {name}: {e}"))?;
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .map_err(|e| format!("Write deletion backup {name}: {e}"))
        };
        if candidate.is_some() {
            if let Some(original) = &previous.original {
                write_new(roster_name, original)?;
            }
        }
        let mut manifest = format!(
            "Deleted character backup (nothing was unlinked).\nname={}\nbody={}\nstarting_job={}\ndeleted_utc={stamp}\nroster_revision_before={}\nmoved:\n",
            profile.name,
            profile.label(),
            profile.starting_job.map_or("none", |job| job.label()),
            prior.revision
        );
        for name in &sources {
            manifest.push_str(&format!("  {name}\n"));
        }
        write_new("DELETED.txt", manifest.as_bytes())?;
        let mut moved: Vec<String> = Vec::new();
        let rollback = |moved: &[String]| {
            for name in moved.iter().rev() {
                if let Err(error) = fs::rename(backup.join(name), root.join(name)) {
                    log::error!("deletion rollback could not restore {name}: {error}");
                }
            }
        };
        for name in &sources {
            if let Err(error) = fs::rename(root.join(name), backup.join(name)) {
                rollback(&moved);
                return Err(format!(
                    "Move {name} to the deletion backup; nothing deleted: {error}"
                ));
            }
            moved.push(name.clone());
        }
        if let Some(candidate) = &candidate {
            #[cfg(test)]
            if FAIL_PUBLISH.with(|f| f.get()) {
                rollback(&moved);
                return Err("Publish roster; nothing deleted: injected test failure".into());
            }
            let published = candidate.encode().and_then(|bytes| {
                SaveStore {
                    zone: 0,
                    path: self.path.clone(),
                }
                .replace_with(|file| file.write_all(&bytes))
            });
            if let Err(error) = published {
                rollback(&moved);
                return Err(format!("Publish roster; nothing deleted: {error}"));
            }
        }
        for dir in [root, backup.as_path()] {
            crate::journal::sync_directory(dir).map_err(|e| format!("Sync deletion: {e}"))?;
        }
        Ok(Deleted {
            loaded: self.load()?,
            backup,
            moved,
        })
    }
}

#[cfg(test)]
thread_local! {
    static FAIL_PUBLISH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Directory inside the save directory that receives deleted characters.
pub const DELETED_DIR: &str = "deleted-characters";

/// Outcome of [`Store::delete`].
pub struct Deleted {
    pub loaded: Loaded,
    pub backup: PathBuf,
    pub moved: Vec<String>,
}

/// `YYYYMMDD-HHMMSS` in UTC, from the proleptic Gregorian calendar.
pub fn utc_stamp(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days-from-civil inverse (H. Hinnant's public-domain algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-roster-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn migration_creation_selection_restart_and_stale_writers_preserve_existing_files() {
        let root = root();
        let profile = Profile::new("Explorer".into()).unwrap().encode();
        fs::write(root.join("character.profile"), &profile).unwrap();
        fs::write(
            root.join("character-sentinel.journeys"),
            b"existing progress",
        )
        .unwrap();
        let store = Store::new(&root);
        let loaded = store.load().unwrap();
        let stale = store.load().unwrap();
        assert_eq!(loaded.roster.selected().unwrap().name, "Explorer");
        assert!(!store.path.exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        assert!(loaded.roster.create("explorer".into()).is_err());
        let next = store
            .commit(&loaded, &loaded.roster.create("Adventurer".into()).unwrap())
            .unwrap();
        assert_eq!(next.roster.selected().unwrap().name, "Adventurer");
        assert_eq!(store.load().unwrap().roster, next.roster);
        assert!(store
            .commit(&stale, &stale.roster.create("Outdated".into()).unwrap())
            .is_err());
        let selected = store
            .commit(&next, &next.roster.select(0).unwrap())
            .unwrap();
        assert_eq!(selected.roster.selected().unwrap().name, "Explorer");
        assert_eq!(selected.roster.profiles().len(), 2);
        assert_eq!(fs::read(root.join("character.profile")).unwrap(), profile);
        assert_eq!(
            fs::read(root.join("character-sentinel.journeys")).unwrap(),
            b"existing progress"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn codec_rejects_truncation_corruption_duplicate_names_invalid_selection_and_oversize() {
        let roster = Roster {
            revision: 0,
            profiles: vec![],
            selected: None,
        }
        .create("Explorer".into())
        .unwrap();
        let bytes = roster.encode().unwrap();
        assert_eq!(Roster::decode(&bytes).unwrap(), roster);
        for end in 0..bytes.len() {
            assert!(Roster::decode(&bytes[..end]).is_err());
        }
        for at in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(Roster::decode(&bad).is_err());
        }
        let mut bad = roster.clone();
        bad.selected = Some(1);
        assert!(bad.encode().is_err());
        bad = roster.clone();
        bad.profiles.push(Profile::new("explorer".into()).unwrap());
        assert!(bad.encode().is_err());
        bad = roster;
        for name in ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta"] {
            bad = bad.create(name.into()).unwrap();
        }
        assert!(bad.create("Overflow".into()).is_err());
        assert_eq!(Roster::decode(&bad.encode().unwrap()).unwrap(), bad);
        assert!(bad.select(MAX_CHARACTERS).is_err());
        assert!(Roster::decode(&vec![0; MAX_BYTES + 1]).is_err());
    }
    #[test]
    fn lock_contention_and_deleted_committed_roster_cannot_publish_stale_selection() {
        let root = root();
        let store = Store::new(&root);
        let loaded = store.load().unwrap();
        let next = loaded.roster.create("Explorer".into()).unwrap();
        let held = crate::journal::lock(&store.path.with_extension("roster.lock")).unwrap();
        assert!(store.commit(&loaded, &next).is_err());
        assert!(!store.path.exists());
        drop(held);
        let committed = store.commit(&loaded, &next).unwrap();
        fs::remove_file(&store.path).unwrap();
        assert!(store
            .commit(&committed, &committed.roster.select(0).unwrap())
            .is_err());
        assert!(!store.path.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn concurrent_creators_have_one_winner_without_losing_a_committed_character() {
        let root = root();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers = ["Explorer", "Adventurer"].map(|name| {
            let root = root.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let store = Store::new(&root);
                let loaded = store.load().unwrap();
                let candidate = loaded.roster.create(name.into()).unwrap();
                barrier.wait();
                store.commit(&loaded, &candidate).is_ok()
            })
        });
        assert_eq!(
            workers
                .into_iter()
                .map(|worker| usize::from(worker.join().unwrap()))
                .sum::<usize>(),
            1
        );
        let final_roster = Store::new(&root).load().unwrap();
        assert_eq!(final_roster.roster.profiles().len(), 1);
        assert_eq!(final_roster.roster.revision(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn missing_load_is_read_only_and_failed_or_changed_legacy_commit_preserves_identity() {
        let root = root();
        let missing = root.join("missing");
        let store = Store::new(&missing);
        let loaded = store.load().unwrap();
        assert!(loaded.roster.selected().is_none());
        assert!(!missing.exists());
        fs::create_dir(&missing).unwrap();
        let profile = Profile::new("LateArrival".into()).unwrap().encode();
        fs::write(store.legacy.clone(), &profile).unwrap();
        assert!(store
            .commit(&loaded, &loaded.roster.create("Explorer".into()).unwrap())
            .is_err());
        assert!(!store.path.exists());
        assert_eq!(fs::read(&store.legacy).unwrap(), profile);
        let loaded = store.load().unwrap();
        fs::create_dir(&store.path).unwrap();
        assert!(store
            .commit(&loaded, &loaded.roster.create("Adventurer".into()).unwrap())
            .is_err());
        assert_eq!(fs::read(&store.legacy).unwrap(), profile);
        fs::remove_dir(&store.path).unwrap();
        fs::write(&store.path, b"damaged roster").unwrap();
        assert!(store.load().is_err());
        assert_eq!(fs::read(&store.path).unwrap(), b"damaged roster");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod delete_tests {
    use super::*;
    use crate::identity::Appearance;
    use std::time::{Duration, UNIX_EPOCH};
    fn root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-roster-delete-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    fn names(loaded: &Loaded) -> Vec<&str> {
        loaded
            .roster()
            .profiles()
            .iter()
            .map(|p| p.name.as_str())
            .collect()
    }
    fn stem(root: &Path, name: &str) -> String {
        let profile = Profile::new(name.into()).unwrap();
        crate::journal::Store::new(root, &profile)
            .unwrap()
            .path()
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }
    // 2026-11-05 12:34:56 UTC.
    const NOW: u64 = 1_793_882_096;
    #[test]
    fn utc_stamp_is_civil_calendar() {
        assert_eq!(utc_stamp(UNIX_EPOCH), "19700101-000000");
        assert_eq!(
            utc_stamp(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "20000229-000000"
        );
        assert_eq!(
            utc_stamp(UNIX_EPOCH + Duration::from_secs(NOW)),
            "20261105-123456"
        );
    }
    #[test]
    fn pure_delete_keeps_selection_on_the_same_character_and_bounds() {
        let mut roster = Roster {
            revision: 0,
            profiles: vec![],
            selected: None,
        };
        for name in ["Alpha", "Beta", "Gamma"] {
            roster = roster.create(name.into()).unwrap();
        }
        let roster = roster.select(1).unwrap();
        let next = roster.delete(0).unwrap().unwrap();
        assert_eq!(next.selected().unwrap().name, "Beta");
        assert_eq!(next.revision(), roster.revision() + 1);
        let next = roster.delete(2).unwrap().unwrap();
        assert_eq!(next.selected().unwrap().name, "Beta");
        let next = roster.delete(1).unwrap().unwrap();
        assert_eq!(next.selected().unwrap().name, "Gamma");
        let last = roster.select(2).unwrap().delete(2).unwrap().unwrap();
        assert_eq!(last.selected().unwrap().name, "Beta");
        assert!(roster.delete(3).is_err());
        let single = Roster {
            revision: 0,
            profiles: vec![],
            selected: None,
        }
        .create("Solo".into())
        .unwrap();
        assert!(single.delete(0).unwrap().is_none());
    }
    #[test]
    fn delete_moves_roster_copy_and_journeys_to_a_dated_backup_and_never_unlinks() {
        let root = root();
        let store = Store::new(&root);
        let mut loaded = store.load().unwrap();
        for (name, appearance) in [
            ("Explorer", Appearance::Default),
            ("Adventurer", Appearance::HumeFemale),
            ("Wanderer", Appearance::Default),
        ] {
            let next = loaded
                .roster
                .create_with_starting_job(
                    name.into(),
                    appearance,
                    Some(world_core::jobs::Job::Warrior),
                )
                .unwrap();
            loaded = store.commit(&loaded, &next).unwrap();
        }
        let victim = stem(&root, "Adventurer");
        let keeper = stem(&root, "Explorer");
        fs::write(root.join(format!("{victim}.journeys")), b"victim journey").unwrap();
        fs::write(
            root.join(format!("{victim}.before-v9.bak")),
            b"victim backup",
        )
        .unwrap();
        fs::write(root.join(format!("{victim}.journeys.lock")), b"").unwrap();
        fs::write(root.join(format!("{keeper}.journeys")), b"keeper journey").unwrap();
        let original = fs::read(&store.path).unwrap();
        let stale = store.load().unwrap();
        let deleted = store
            .delete(&loaded, 1, UNIX_EPOCH + Duration::from_secs(NOW))
            .unwrap();
        assert_eq!(names(&deleted.loaded), ["Explorer", "Wanderer"]);
        assert_eq!(deleted.loaded.roster().selected().unwrap().name, "Wanderer");
        assert_eq!(store.load().unwrap().roster, deleted.loaded.roster);
        assert_eq!(
            deleted.backup,
            root.join(DELETED_DIR).join("20261105-123456-Adventurer")
        );
        assert_eq!(
            fs::read(deleted.backup.join("characters.roster")).unwrap(),
            original
        );
        assert_eq!(
            fs::read(deleted.backup.join(format!("{victim}.journeys"))).unwrap(),
            b"victim journey"
        );
        assert_eq!(
            fs::read(deleted.backup.join(format!("{victim}.before-v9.bak"))).unwrap(),
            b"victim backup"
        );
        let manifest = fs::read_to_string(deleted.backup.join("DELETED.txt")).unwrap();
        assert!(manifest.contains("name=Adventurer") && manifest.contains("Hume female"));
        assert!(!root.join(format!("{victim}.journeys")).exists());
        assert!(root.join(format!("{victim}.journeys.lock")).exists());
        assert_eq!(
            fs::read(root.join(format!("{keeper}.journeys"))).unwrap(),
            b"keeper journey"
        );
        // A stale reader cannot delete again or publish over the new roster.
        let current = fs::read(&store.path).unwrap();
        assert!(store
            .delete(&stale, 0, UNIX_EPOCH + Duration::from_secs(NOW))
            .is_err());
        assert!(store
            .commit(&stale, &stale.roster.select(0).unwrap())
            .is_err());
        assert_eq!(fs::read(&store.path).unwrap(), current);
        // A second deletion in the same second gets its own directory.
        let again = store
            .delete(&deleted.loaded, 1, UNIX_EPOCH + Duration::from_secs(NOW))
            .unwrap();
        assert_eq!(names(&again.loaded), ["Explorer"]);
        assert_eq!(
            again.backup,
            root.join(DELETED_DIR).join("20261105-123456-Wanderer")
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn deleting_the_last_character_moves_roster_and_legacy_profile_and_allows_fresh_start() {
        let root = root();
        let profile = Profile::new("Explorer".into()).unwrap().encode();
        fs::write(root.join("character.profile"), &profile).unwrap();
        let store = Store::new(&root);
        let legacy = store.load().unwrap();
        let first = store
            .commit(&legacy, &legacy.roster.create("Adventurer".into()).unwrap())
            .unwrap();
        let one = store
            .delete(&first, 0, UNIX_EPOCH + Duration::from_secs(NOW))
            .unwrap();
        assert_eq!(names(&one.loaded), ["Adventurer"]);
        assert!(one.moved.contains(&"character.profile".to_string()));
        assert_eq!(
            fs::read(one.backup.join("character.profile")).unwrap(),
            profile
        );
        let roster_bytes = fs::read(&store.path).unwrap();
        let none = store
            .delete(&one.loaded, 0, UNIX_EPOCH + Duration::from_secs(NOW + 1))
            .unwrap();
        assert!(none.loaded.roster().profiles().is_empty());
        assert!(none.loaded.roster().selected().is_none());
        assert!(!store.path.exists() && !store.legacy.exists());
        assert_eq!(
            fs::read(none.backup.join("characters.roster")).unwrap(),
            roster_bytes
        );
        let fresh = store
            .commit(
                &none.loaded,
                &none.loaded.roster.create("Newcomer".into()).unwrap(),
            )
            .unwrap();
        assert_eq!(names(&fresh), ["Newcomer"]);
        assert_eq!(
            fs::read_dir(root.join(DELETED_DIR)).unwrap().count(),
            2,
            "every deletion keeps its own backup"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn failed_publication_restores_moved_files_and_roster() {
        let root = root();
        let store = Store::new(&root);
        let mut loaded = store.load().unwrap();
        for name in ["Explorer", "Adventurer"] {
            let next = loaded.roster.create(name.into()).unwrap();
            loaded = store.commit(&loaded, &next).unwrap();
        }
        let victim = stem(&root, "Explorer");
        fs::write(root.join(format!("{victim}.journeys")), b"journey").unwrap();
        let original = fs::read(&store.path).unwrap();
        // A held roster lock refuses before anything moves.
        let held = crate::journal::lock(&store.path.with_extension("roster.lock")).unwrap();
        assert!(store
            .delete(&loaded, 0, std::time::SystemTime::now())
            .is_err());
        drop(held);
        assert!(!root.join(DELETED_DIR).exists());
        // The journey lock is honoured too.
        let held = crate::journal::lock(&root.join(format!("{victim}.journeys.lock"))).unwrap();
        assert!(store
            .delete(&loaded, 0, std::time::SystemTime::now())
            .is_err());
        drop(held);
        // An unwritable backup parent refuses before anything moves (Unix
        // modes; a read-only Windows directory attribute does not stop writes).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let backups = root.join(DELETED_DIR);
            fs::create_dir_all(&backups).unwrap();
            fs::set_permissions(&backups, fs::Permissions::from_mode(0o500)).unwrap();
            assert!(store
                .delete(&loaded, 0, std::time::SystemTime::now())
                .is_err());
            fs::set_permissions(&backups, fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(fs::read(&store.path).unwrap(), original);
            assert_eq!(fs::read_dir(&backups).unwrap().count(), 0);
        }
        // A publication failure after the moves puts every file back.
        FAIL_PUBLISH.with(|f| f.set(true));
        let error = store
            .delete(&loaded, 0, std::time::SystemTime::now())
            .err()
            .unwrap();
        FAIL_PUBLISH.with(|f| f.set(false));
        assert!(error.contains("nothing deleted"), "{error}");
        assert_eq!(fs::read(&store.path).unwrap(), original);
        assert_eq!(
            fs::read(root.join(format!("{victim}.journeys"))).unwrap(),
            b"journey"
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod body_roster_tests {
    use super::*;
    use crate::identity::Appearance;
    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-body-roster-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        root
    }
    fn legacy() -> Roster {
        Roster {
            revision: 1,
            profiles: vec![Profile::new("Explorer".into()).unwrap()],
            selected: Some(0),
        }
    }
    #[test]
    fn body_roster2_frames_preserve_legacy_records_and_reject_corruption() {
        let legacy = legacy();
        let old = legacy.encode().unwrap();
        assert_eq!(old.len(), 88);
        assert_eq!(old[8..12], 1u32.to_le_bytes());
        let mixed = legacy
            .create_with_appearance("Adventurer".into(), Appearance::HumeFemale)
            .unwrap();
        let bytes = mixed.encode().unwrap();
        assert_eq!(bytes[8..12], 2u32.to_le_bytes());
        assert_eq!(bytes[32..36], 48u32.to_le_bytes());
        assert_eq!(bytes[36..84], old[32..80]);
        assert_eq!(Roster::decode(&bytes).unwrap(), mixed);
        for at in [8, 12, 24, 28, 32, 84, 88 + 64, 88 + 72] {
            let mut bad = bytes.clone();
            bad[at] ^= 0xff;
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Roster::decode(&bad).is_err(), "field{at}");
        }
        for n in 0..bytes.len() {
            assert!(Roster::decode(&bytes[..n]).is_err());
        }
        let mut extra = bytes;
        extra.push(0);
        assert!(Roster::decode(&extra).is_err());
        assert_eq!(Roster::decode(&old).unwrap().encode().unwrap(), old);
        let mut maximum = Roster {
            revision: 0,
            profiles: vec![],
            selected: None,
        };
        for name in ["A", "B", "C", "D", "E", "F", "G", "H"] {
            maximum = maximum
                .create_with_appearance(name.into(), Appearance::HumeFemale)
                .unwrap();
        }
        assert_eq!(maximum.encode().unwrap().len(), MAX_BYTES);
        assert_eq!(Roster::decode(&maximum.encode().unwrap()).unwrap(), maximum);
        assert!(maximum
            .create_with_appearance("I".into(), Appearance::HumeFemale)
            .is_err());
        maximum.revision = u64::MAX;
        assert!(maximum.select(0).is_err());
    }
    #[test]
    fn body_roster2_required_exact_backup_conflict_and_cas() {
        let root = root();
        let store = Store::new(&root);
        let old = legacy();
        let original = old.encode().unwrap();
        fs::write(&store.path, &original).unwrap();
        let loaded = store.load().unwrap();
        let stale = store.load().unwrap();
        let candidate = old
            .create_with_appearance("Adventurer".into(), Appearance::HumeFemale)
            .unwrap();
        let backup = store.path.with_extension(format!(
            "roster.before-body-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflicting partial backup").unwrap();
        assert!(store.commit(&loaded, &candidate).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        let committed = store.commit(&loaded, &candidate).unwrap();
        let current = fs::read(&store.path).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert!(store.commit(&stale, &candidate).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), current);
        let selected = committed.roster.select(0).unwrap();
        store.commit(&committed, &selected).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|s| s == "bak"))
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn elvaan_roster2_keeps_fixed_bound_and_strict_profile_dispatch() {
        use crate::identity::Appearance;
        let mut roster = Roster {
            revision: 0,
            profiles: vec![],
            selected: None,
        };
        for (index, name) in [
            "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta",
        ]
        .into_iter()
        .enumerate()
        {
            roster = roster
                .create_with_starting_job(
                    name.into(),
                    if index % 2 == 0 {
                        Appearance::ElvaanMale
                    } else {
                        Appearance::ElvaanFemale
                    },
                    Some(world_core::jobs::Job::RedMage),
                )
                .unwrap();
        }
        let bytes = roster.encode().unwrap();
        assert_eq!(bytes.len(), 840);
        assert_eq!(bytes[8..12], 2u32.to_le_bytes());
        assert_eq!(Roster::decode(&bytes).unwrap(), roster);
        let mut bad = bytes.clone();
        bad[HEADER + 4 + 8..HEADER + 4 + 12].copy_from_slice(&4u32.to_le_bytes());
        let profile_end = HEADER + 4 + 96;
        let check = fingerprint(&bad[HEADER + 4..profile_end - 8]);
        bad[profile_end - 8..profile_end].copy_from_slice(&check.to_le_bytes());
        let end = bad.len() - 8;
        let check = fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&check.to_le_bytes());
        assert!(
            Roster::decode(&bad).is_err(),
            "v4 must not acquire Elvaan pairs"
        );
        let mut oversized = bytes;
        oversized.push(0);
        assert!(Roster::decode(&oversized).is_err());
    }
}
