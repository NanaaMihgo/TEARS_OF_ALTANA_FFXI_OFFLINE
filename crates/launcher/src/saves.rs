//! The one saves folder every build plays from, its backups, and the rule
//! that backs it up before the first Play of a build it was not last played
//! with.
//!
//! Beside the saves folder (in its parent) live `saves.last-build`, the name
//! of the build the saves were last played with, and `saves-backups/`, one
//! folder per backup named `<UTC time>Z-<reason>`.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MARKER: &str = "saves.last-build";
pub const BACKUPS: &str = "saves-backups";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saves {
    pub dir: PathBuf,
}

impl Saves {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn parent(&self) -> PathBuf {
        self.dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn marker(&self) -> PathBuf {
        self.parent().join(MARKER)
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.parent().join(BACKUPS)
    }

    /// The build the saves were last played with.
    pub fn last_build(&self) -> Option<String> {
        std::fs::read_to_string(self.marker())
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn is_empty(&self) -> bool {
        std::fs::read_dir(&self.dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true)
    }

    /// Whether playing `build` first backs the saves up: they hold something
    /// and were last played with another build (or an unknown one).
    pub fn needs_backup(&self, build: &str) -> bool {
        !self.is_empty() && self.last_build().as_deref() != Some(build)
    }

    /// Before Play: makes the folder, backs it up when `needs_backup`, and
    /// records `build` as the last one. Returns the backup made, if any.
    pub fn prepare_for_play(
        &self,
        build: &str,
        now: SystemTime,
    ) -> Result<Option<PathBuf>, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let mut made = None;
        if self.last_build().as_deref() != Some(build) {
            if !self.is_empty() {
                made = Some(self.backup(&format!("before-{build}"), now)?);
            }
            std::fs::write(self.marker(), format!("{build}\n"))
                .map_err(|e| format!("{}: {e}", self.marker().display()))?;
        }
        Ok(made)
    }

    /// Copies the whole folder to `saves-backups/<time>Z-<reason>` and checks
    /// the copy file by file before giving it its name.
    pub fn backup(&self, reason: &str, now: SystemTime) -> Result<PathBuf, String> {
        if !self.dir.is_dir() {
            return Err(format!("{} does not exist", self.dir.display()));
        }
        let backups = self.backups_dir();
        std::fs::create_dir_all(&backups).map_err(|e| format!("{}: {e}", backups.display()))?;
        let mut dest = backups.join(format!("{}-{reason}", utc_stamp(now)));
        let mut n = 2;
        while dest.exists() {
            dest = backups.join(format!("{}-{reason}-{n}", utc_stamp(now)));
            n += 1;
        }
        let partial = dest.with_file_name(format!(
            "{}.partial",
            dest.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&partial);
        let result = copy_tree(&self.dir, &partial).and_then(|()| verify_same(&self.dir, &partial));
        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&partial);
            return Err(format!(
                "the backup of the saves failed ({e}); nothing was changed"
            ));
        }
        std::fs::rename(&partial, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        Ok(dest)
    }

    /// Backup folder names, newest first.
    pub fn backups(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.backups_dir())
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| !n.ends_with(".partial"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names.reverse();
        names
    }

    /// The characters in the roster, else the folder's file names.
    pub fn characters(&self) -> Characters {
        match std::fs::read(self.dir.join("characters.roster")) {
            Ok(bytes) => match roster_names(&bytes) {
                Ok(names) => Characters::Names(names),
                Err(e) => Characters::Unreadable(e),
            },
            Err(_) => {
                let mut files: Vec<String> = std::fs::read_dir(&self.dir)
                    .map(|d| {
                        d.flatten()
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                files.sort();
                Characters::Files(files)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Characters {
    Names(Vec<String>),
    /// No roster: the files in the folder.
    Files(Vec<String>),
    Unreadable(String),
}

pub fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
        }
    }
    Ok(())
}

/// The two folders hold the same files with the same bytes.
fn verify_same(a: &Path, b: &Path) -> Result<(), String> {
    let names = |dir: &Path| -> Result<Vec<_>, String> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .flatten()
            .map(|e| e.file_name())
            .collect();
        v.sort();
        Ok(v)
    };
    let (na, nb) = (names(a)?, names(b)?);
    if na != nb {
        return Err(format!(
            "{} and {} list different files",
            a.display(),
            b.display()
        ));
    }
    for name in na {
        let (x, y) = (a.join(&name), b.join(&name));
        if x.is_dir() {
            verify_same(&x, &y)?;
        } else if std::fs::read(&x).map_err(|e| e.to_string())?
            != std::fs::read(&y).map_err(|e| e.to_string())?
        {
            return Err(format!("{} differs from its copy", x.display()));
        }
    }
    Ok(())
}

/// `YYYYMMDD-HHMMSSZ` in UTC.
pub fn utc_stamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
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
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// FNV-1a, the engine's save checksum (world-host `save::fingerprint`).
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The character names in a `characters.roster` (world-host `roster.rs`
/// and `identity.rs`): a 32-byte header (`FFXILIST`, version 1 or 2, count),
/// one profile per character (48 bytes, or with version 2 a length and 48 or
/// 96 bytes), and an FNV-1a checksum. A 48-byte profile (`FFXINAME`) holds
/// the name's length at byte 12 and the name after it; a 96-byte one nests a
/// 48-byte profile at byte 16. Read only; nothing else is decoded.
pub fn roster_names(bytes: &[u8]) -> Result<Vec<String>, String> {
    let bad = |what: &str| Err(format!("the character roster is {what}"));
    if bytes.len() < 32 + 48 + 8 || &bytes[..8] != b"FFXILIST" {
        return bad("not a roster");
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if !matches!(version, 1 | 2) || !(1..=8).contains(&count) {
        return bad("of an unknown version");
    }
    let end = bytes.len() - 8;
    if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
        return bad("damaged");
    }
    let mut at = 32;
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        let len = if version == 2 {
            let n = bytes
                .get(at..at + 4)
                .ok_or("the character roster is truncated")?;
            at += 4;
            u32::from_le_bytes(n.try_into().unwrap()) as usize
        } else {
            48
        };
        let record = bytes
            .get(at..at + len)
            .filter(|_| at + len <= end)
            .ok_or("the character roster is truncated")?;
        let profile = match len {
            48 => record,
            96 => &record[16..64],
            _ => return bad("of an unknown version"),
        };
        if &profile[..8] != b"FFXINAME" {
            return bad("damaged");
        }
        let n = profile[12] as usize;
        let name = profile
            .get(13..13 + n)
            .filter(|_| 13 + n <= 40)
            .ok_or("the character roster is damaged")?;
        names.push(String::from_utf8_lossy(name).into_owned());
        at += len;
    }
    if at != end {
        return bad("damaged");
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn stamps() {
        assert_eq!(utc_stamp(at(0)), "19700101-000000Z");
        assert_eq!(utc_stamp(at(951_782_400)), "20000229-000000Z");
        // 2026-11-28 22:11:07 UTC
        assert_eq!(utc_stamp(at(1_795_903_867)), "20261128-221107Z");
    }

    #[test]
    fn backs_up_before_a_build_the_saves_were_not_last_played_with() {
        let dir = TestDir::new("saves");
        let saves = Saves::new(dir.path().join("saves"));
        // A new, empty folder: nothing to back up.
        assert!(!saves.needs_backup("v1"));
        assert_eq!(saves.prepare_for_play("v1", at(10)).unwrap(), None);
        assert_eq!(saves.last_build().as_deref(), Some("v1"));
        fs::create_dir_all(saves.dir.join("sub")).unwrap();
        fs::write(saves.dir.join("character.profile"), b"abc").unwrap();
        fs::write(saves.dir.join("sub/x"), b"x").unwrap();
        // Same build: no backup.
        assert!(!saves.needs_backup("v1"));
        assert_eq!(saves.prepare_for_play("v1", at(20)).unwrap(), None);
        // Another build: one verified backup, then the marker moves on.
        assert!(saves.needs_backup("v2"));
        let made = saves.prepare_for_play("v2", at(30)).unwrap().unwrap();
        assert_eq!(
            made,
            dir.path().join("saves-backups/19700101-000030Z-before-v2")
        );
        assert_eq!(fs::read(made.join("character.profile")).unwrap(), b"abc");
        assert_eq!(fs::read(made.join("sub/x")).unwrap(), b"x");
        assert!(!saves.needs_backup("v2"));
        assert_eq!(saves.last_build().as_deref(), Some("v2"));
        // A manual backup in the same second gets its own name.
        let again = saves.backup("before-v2", at(30)).unwrap();
        assert!(again.ends_with("19700101-000030Z-before-v2-2"));
        assert_eq!(saves.backups().len(), 2);
        // An unknown last build (no marker) with saves backs up too.
        fs::remove_file(saves.marker()).unwrap();
        assert!(saves.needs_backup("v2"));
    }

    #[test]
    fn verify_notices_a_difference() {
        let dir = TestDir::new("verify");
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::write(a.join("f"), "1").unwrap();
        copy_tree(&a, &b).unwrap();
        verify_same(&a, &b).unwrap();
        fs::write(b.join("f"), "2").unwrap();
        assert!(verify_same(&a, &b).is_err());
        fs::write(b.join("g"), "2").unwrap();
        assert!(verify_same(&a, &b).is_err());
    }

    #[test]
    fn lists_files_without_a_roster() {
        let dir = TestDir::new("chars");
        let saves = Saves::new(dir.path().to_path_buf());
        fs::write(dir.path().join("b.save"), "").unwrap();
        fs::write(dir.path().join("a.save"), "").unwrap();
        assert_eq!(
            saves.characters(),
            Characters::Files(vec!["a.save".into(), "b.save".into()])
        );
        fs::write(dir.path().join("characters.roster"), "junk").unwrap();
        assert!(matches!(saves.characters(), Characters::Unreadable(_)));
    }

    /// The roster reader against world-host's own roster writer.
    #[cfg(unix)]
    #[test]
    fn reads_names_from_a_roster_world_host_wrote() {
        use world_host::identity::Appearance;
        let dir = TestDir::new("roster");
        let store = world_host::roster::Store::new(dir.path());
        let empty = store.load().unwrap();
        let one = empty.roster().create("Lion".into()).unwrap();
        let loaded = store.commit(&empty, &one).unwrap();
        let two = loaded
            .roster()
            .create_with_appearance("Ayame".into(), Appearance::Mithra)
            .unwrap();
        store.commit(&loaded, &two).unwrap();
        let saves = Saves::new(dir.path().to_path_buf());
        assert_eq!(
            saves.characters(),
            Characters::Names(vec!["Lion".into(), "Ayame".into()])
        );
        let mut bytes = fs::read(dir.path().join("characters.roster")).unwrap();
        bytes[40] ^= 1;
        assert!(roster_names(&bytes).is_err());
    }
}
