//! What an install holds, read from its structure only: which table pairs
//! (packs) it has and how many slots each holds, how many area-name rows it
//! has, and whether the slots a caller needs resolve to files. Counts only,
//! never hashes of content, so any install at or above the minimum client
//! passes whatever it was patched to since.
//!
//! The minimum client (the oldest the engine supports, the one it was made
//! against) is:
//!
//! * the base pair (`FTABLE.DAT` + `VTABLE.DAT`) and the eight expansion pairs
//!   `ROM2`..`ROM9`, each with at least [`MIN_SLOT_COUNT`] slots (a later
//!   client appends slots);
//! * an area-name table (slot [`AREA_NAME_SLOT`]) of at least
//!   [`MIN_AREA_ROWS`] rows whose anchor rows hold their names (a later client
//!   appends rows; [`AreaNames::decode`]);
//! * every slot the caller requires resolving to a file that exists.
//!
//! An install below that is [`TooOld`], with one sentence naming what is
//! missing. Anything else (a zone file that changed, a rig that no longer
//! converts) is not decided here: the bakes report it and turn that one
//! feature off.
use crate::entity_names::{AreaNames, AREA_MAX_BYTES, AREA_NAME_SLOT, MIN_AREA_ROWS};
use crate::ftable::{FileTables, Pack, MIN_SLOT_COUNT};
use std::path::Path;

/// The expansion folders the minimum client has (`ROM2`..`ROM9`).
pub const EXPANSION_PACKS: std::ops::RangeInclusive<u8> = 2..=9;

/// One table pair of the install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackProfile {
    pub pack: Pack,
    /// The pair's table length.
    pub slots: usize,
    /// The slots it owns.
    pub owned: usize,
}

impl PackProfile {
    /// The pack's folder name: `ROM`, `ROM2`..`ROM9`.
    pub fn folder(&self) -> String {
        match self.pack {
            Pack::Base => "ROM".into(),
            Pack::Exp(n) => format!("ROM{n}"),
        }
    }
}

/// The structure of an install at or above the minimum client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientProfile {
    /// Base first, then `ROM2`..`ROM9`.
    pub packs: Vec<PackProfile>,
    /// The area-name table's row count.
    pub area_rows: usize,
}

/// Why an install cannot be used: one sentence naming what is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooOld(pub String);

impl std::fmt::Display for TooOld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TooOld {}

impl ClientProfile {
    /// The profile of the install at `root` (the `FINAL FANTASY XI` folder).
    pub fn read(root: &Path) -> Result<Self, TooOld> {
        Self::read_requiring(root, &[])
    }

    /// [`Self::read`], also requiring every slot of `slots` to resolve to a
    /// file that exists.
    pub fn read_requiring(root: &Path, slots: &[usize]) -> Result<Self, TooOld> {
        let tables = FileTables::open(root).map_err(|e| {
            TooOld(format!(
                "{} is not a usable FINAL FANTASY XI install: its FTABLE.DAT/VTABLE.DAT could not be read ({e}).",
                root.display()
            ))
        })?;
        let packs: Vec<PackProfile> = tables
            .pairs()
            .iter()
            .map(|p| PackProfile {
                pack: p.pack,
                slots: p.slot_count(),
                owned: p.owned_count(),
            })
            .collect();
        let missing: Vec<String> = EXPANSION_PACKS
            .filter(|n| !packs.iter().any(|p| p.pack == Pack::Exp(*n)))
            .map(|n| format!("ROM{n}"))
            .collect();
        if !missing.is_empty() {
            return Err(TooOld(format!(
                "The install has no {} expansion tables (ROMn/FTABLEn.DAT); the engine needs the base game and all of ROM2-ROM9.",
                missing.join(", ")
            )));
        }
        if let Some(short) = packs.iter().find(|p| p.slots < MIN_SLOT_COUNT) {
            return Err(TooOld(format!(
                "The install's {} tables hold {} slots, fewer than the {MIN_SLOT_COUNT} of the oldest supported client: update the game.",
                short.folder(),
                short.slots
            )));
        }
        let read = |slot: usize, bound: usize, what: &str| -> Result<Vec<u8>, TooOld> {
            let found = tables.resolve(slot).ok_or_else(|| {
                TooOld(format!(
                    "The install does not resolve slot {slot} ({what}): update the game."
                ))
            })?;
            let path = FileTables::path_for(root, &found);
            let bytes = std::fs::read(&path).map_err(|e| {
                TooOld(format!(
                    "The install's {what} file {} cannot be read ({e}): repair the install.",
                    found.relative_path()
                ))
            })?;
            if bytes.len() > bound {
                return Err(TooOld(format!(
                    "The install's {what} file {} is larger than any supported client's.",
                    found.relative_path()
                )));
            }
            Ok(bytes)
        };
        let area_bytes = read(AREA_NAME_SLOT, AREA_MAX_BYTES, "area-name table")?;
        let areas = AreaNames::decode(&area_bytes).map_err(|e| {
            TooOld(format!(
                "The install's area-name table is not one the engine reads ({e}); the oldest supported client has {MIN_AREA_ROWS} rows."
            ))
        })?;
        let unresolved: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|s| {
                tables
                    .resolve(*s)
                    .is_none_or(|r| !FileTables::path_for(root, &r).is_file())
            })
            .collect();
        if let Some(first) = unresolved.first() {
            return Err(TooOld(format!(
                "{} of the {} files the engine needs are missing from the install (the first is slot {first}): update or repair the game.",
                unresolved.len(),
                slots.len()
            )));
        }
        Ok(Self {
            packs,
            area_rows: areas.len(),
        })
    }

    /// The base pair's table length (the logical slot space).
    pub fn slot_count(&self) -> usize {
        self.packs[0].slots
    }

    /// True when the install holds more than the minimum client: appended
    /// slots or area rows (a later client).
    pub fn later_than_minimum(&self) -> bool {
        self.packs.iter().any(|p| p.slots > MIN_SLOT_COUNT) || self.area_rows > MIN_AREA_ROWS
    }

    /// One `key\tdetail` line per fact, for reports.
    pub fn report(&self) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = self
            .packs
            .iter()
            .map(|p| {
                (
                    p.folder(),
                    format!(
                        "{} slots ({} owned); minimum {MIN_SLOT_COUNT}",
                        p.slots, p.owned
                    ),
                )
            })
            .collect();
        rows.push((
            "area-names".into(),
            format!("{} rows; minimum {MIN_AREA_ROWS}", self.area_rows),
        ));
        rows
    }
}

impl ClientProfile {
    /// The install's rows of the builder's compatibility report, as
    /// `check_install` prints them: one `compat\tinstall\t<key>\t<status>\t
    /// <detail>` line per [`Self::report`] fact, `resolved` on a later client
    /// than the minimum and `ok` on the minimum itself.
    pub fn install_lines(&self) -> Vec<String> {
        let status = if self.later_than_minimum() {
            CompatStatus::Resolved
        } else {
            CompatStatus::Ok
        };
        self.report()
            .iter()
            .map(|(key, detail)| compat_line("install", key, status, detail))
            .collect()
    }
}

/// The install files the install digest covers: the base and the eight
/// expansion table pairs, as paths relative to the install.
pub fn install_tables() -> Vec<String> {
    let mut tables = vec!["FTABLE.DAT".to_string(), "VTABLE.DAT".to_string()];
    for n in EXPANSION_PACKS {
        for t in ["FTABLE", "VTABLE"] {
            tables.push(format!("ROM{n}/{t}{n}.DAT"));
        }
    }
    tables
}

/// The install digest the game builder keeps in each step's record and in
/// `.build/build.json` (`install`): SHA-256 over every [`install_tables`]
/// file (`<path>\0<sha256 hex of its bytes, or ->\0`) followed by the
/// install's report rows (`install\t...\n`, [`ClientProfile::install_lines`]
/// without the `compat\t` prefix). A patched install changes it. The
/// builder (`scripts/build-game.py`, `install_digest`) computes the same;
/// the launcher compares the two to see that a client update arrived.
pub fn install_digest(root: &Path, profile: &ClientProfile) -> Result<String, String> {
    let rows: Vec<String> = profile
        .install_lines()
        .iter()
        .map(|l| l.strip_prefix("compat\t").unwrap_or(l).to_string())
        .collect();
    digest_of(root, &rows)
}

/// [`install_digest`] over the given report rows.
pub fn digest_of(root: &Path, rows: &[String]) -> Result<String, String> {
    use crate::sha256::{hex, sha256};
    let mut input = Vec::new();
    for rel in install_tables() {
        let path = root.join(&rel);
        let file = if path.is_file() {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            hex(&sha256(&bytes))
        } else {
            "-".to_string()
        };
        input.extend_from_slice(rel.as_bytes());
        input.push(0);
        input.extend_from_slice(file.as_bytes());
        input.push(0);
    }
    for row in rows {
        input.extend_from_slice(row.as_bytes());
        input.push(b'\n');
    }
    Ok(hex(&sha256(&input)))
}

/// A row's status in the builder's compatibility report
/// (`DIR/.build/compat.tsv`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompatStatus {
    /// As the engine was made against.
    Ok,
    /// Differs from that, and handled with no loss (a later client's
    /// appended slots or rows).
    Resolved,
    /// Differs; the feature is kept, with something of it missing or left to
    /// a later check.
    Degraded,
    /// The feature is left out of the build.
    Off,
}

impl CompatStatus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Resolved => "resolved",
            Self::Degraded => "degraded",
            Self::Off => "off",
        }
    }
}

/// One compatibility-report row as a tool prints it on its own line:
/// `compat\t<feature>\t<key>\t<status>\t<detail>`. The game builder collects
/// these lines from a step's output into `DIR/.build/compat.tsv`. Tabs and
/// line breaks inside a field become spaces.
pub fn compat_line(feature: &str, key: &str, status: CompatStatus, detail: &str) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!(
        "compat\t{}\t{}\t{}\t{}",
        clean(feature),
        clean(key),
        status.name(),
        clean(detail)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity_names::synthetic_area_names;

    #[test]
    fn compat_lines_keep_five_tab_separated_fields() {
        let line = compat_line(
            "rig",
            "models/a\tb",
            CompatStatus::Off,
            "line one\nline two",
        );
        assert_eq!(line, "compat\trig\tmodels/a b\toff\tline one line two");
        assert_eq!(line.split('\t').count(), 5);
    }
    use std::path::PathBuf;

    /// A synthetic install (no install data) in a new folder: every pair
    /// with `slots` slots; the base owns the area-name slot (file id 5,
    /// `ROM/0/5.DAT`, holding a synthetic table of `area_rows` rows) and
    /// slot 7 (file id 6, `ROM/0/6.DAT`, absent unless `slot7_file`).
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(name: &str, slots: usize, area_rows: usize, packs: &[u8], slot7_file: bool) -> Self {
            let root = std::env::temp_dir().join(format!(
                "ffxi-client-profile-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(root.join("ROM/0")).unwrap();
            let mut ft = vec![0u8; slots * 2];
            let mut vt = vec![0u8; slots];
            for (slot, id) in [(AREA_NAME_SLOT, 5u16), (7, 6)] {
                if slot < slots {
                    ft[slot * 2..slot * 2 + 2].copy_from_slice(&id.to_le_bytes());
                    vt[slot] = 1;
                }
            }
            std::fs::write(root.join("FTABLE.DAT"), &ft).unwrap();
            std::fs::write(root.join("VTABLE.DAT"), &vt).unwrap();
            for n in packs {
                let dir = root.join(format!("ROM{n}"));
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(dir.join(format!("FTABLE{n}.DAT")), vec![0u8; slots * 2]).unwrap();
                std::fs::write(dir.join(format!("VTABLE{n}.DAT")), vec![0u8; slots]).unwrap();
            }
            std::fs::write(
                root.join("ROM/0/5.DAT"),
                synthetic_area_names(area_rows, false),
            )
            .unwrap();
            if slot7_file {
                std::fs::write(root.join("ROM/0/6.DAT"), b"x").unwrap();
            }
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    const ALL: [u8; 8] = [2, 3, 4, 5, 6, 7, 8, 9];

    #[test]
    fn the_minimum_client_and_a_later_one_are_accepted() {
        let min = Fixture::new("min", MIN_SLOT_COUNT, MIN_AREA_ROWS, &ALL, true);
        let p = ClientProfile::read_requiring(&min.0, &[7]).unwrap();
        assert_eq!(p.packs.len(), 9);
        assert_eq!(
            (p.slot_count(), p.area_rows),
            (MIN_SLOT_COUNT, MIN_AREA_ROWS)
        );
        assert!(!p.later_than_minimum());
        assert_eq!(p.packs[0].owned, 2);
        assert_eq!(p.report().len(), 10);
        // A later client: more slots and two appended area rows.
        let later = Fixture::new(
            "later",
            MIN_SLOT_COUNT + 6440,
            MIN_AREA_ROWS + 2,
            &ALL,
            true,
        );
        let p = ClientProfile::read_requiring(&later.0, &[7]).unwrap();
        assert_eq!((p.slot_count(), p.area_rows), (MIN_SLOT_COUNT + 6440, 300));
        assert!(p.later_than_minimum());
    }

    #[test]
    fn the_install_digest_follows_tables_and_rows() {
        let min = Fixture::new("digest", MIN_SLOT_COUNT, MIN_AREA_ROWS, &ALL, true);
        let p = ClientProfile::read(&min.0).unwrap();
        let lines = p.install_lines();
        assert_eq!(lines.len(), 10);
        assert!(
            lines[0].starts_with("compat\tinstall\tROM\tok\t"),
            "{}",
            lines[0]
        );
        let first = install_digest(&min.0, &p).unwrap();
        assert_eq!(first.len(), 64);
        assert_eq!(install_digest(&min.0, &p).unwrap(), first);
        assert_eq!(install_tables().len(), 18);
        assert_eq!(install_tables()[2], "ROM2/FTABLE2.DAT");
        // A changed table changes it.
        let mut v = std::fs::read(min.0.join("ROM9/VTABLE9.DAT")).unwrap();
        v[0] ^= 1;
        std::fs::write(min.0.join("ROM9/VTABLE9.DAT"), v).unwrap();
        assert_ne!(install_digest(&min.0, &p).unwrap(), first);
    }

    #[test]
    fn an_older_or_partial_install_is_refused_with_one_sentence() {
        let few_slots = Fixture::new("slots", MIN_SLOT_COUNT - 1, MIN_AREA_ROWS, &ALL, true);
        let e = ClientProfile::read(&few_slots.0).unwrap_err();
        assert!(e.0.contains("fewer than the 102961"), "{e}");
        let no_rom9 = Fixture::new("rom9", MIN_SLOT_COUNT, MIN_AREA_ROWS, &ALL[..7], true);
        let e = ClientProfile::read(&no_rom9.0).unwrap_err();
        assert!(e.0.contains("no ROM9 expansion"), "{e}");
        let old_areas = Fixture::new("areas", MIN_SLOT_COUNT, MIN_AREA_ROWS - 1, &ALL, true);
        let e = ClientProfile::read(&old_areas.0).unwrap_err();
        assert!(e.0.contains("area-name table"), "{e}");
        let missing = Fixture::new("missing", MIN_SLOT_COUNT, MIN_AREA_ROWS, &ALL, false);
        assert!(ClientProfile::read(&missing.0).is_ok());
        let e = ClientProfile::read_requiring(&missing.0, &[7, 8]).unwrap_err();
        assert!(
            e.0.contains("2 of the 2 files") && e.0.contains("slot 7"),
            "{e}"
        );
        assert_eq!(e.0.matches(". ").count(), 0, "one sentence: {e}");
        let nothing = std::env::temp_dir().join("ffxi-client-profile-no-such-install");
        assert!(ClientProfile::read(&nothing).is_err());
    }

    /// Gated on the owned install (`FFXI_DATA_DIR`): it is at or above the
    /// minimum, and a view of it with appended slots (a later client's
    /// tables, made in a new folder; the ROM folders are linked, not
    /// copied) still reads.
    #[test]
    fn owned_install_and_a_later_view_of_it_meet_the_minimum() {
        let Some(dir) = std::env::var_os("FFXI_DATA_DIR") else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = Path::new(&dir);
        let p = ClientProfile::read(root).unwrap();
        assert!(p.slot_count() >= MIN_SLOT_COUNT && p.area_rows >= MIN_AREA_ROWS);
        #[cfg(unix)]
        {
            let view = std::env::temp_dir().join(format!(
                "ffxi-client-profile-view-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&view).unwrap();
            let extra = 6440;
            for pack in &p.packs {
                let (folder, ft, vt) = match pack.pack {
                    Pack::Base => (
                        String::new(),
                        "FTABLE.DAT".to_owned(),
                        "VTABLE.DAT".to_owned(),
                    ),
                    Pack::Exp(n) => (
                        format!("ROM{n}/"),
                        format!("FTABLE{n}.DAT"),
                        format!("VTABLE{n}.DAT"),
                    ),
                };
                let target = view.join(&folder);
                std::fs::create_dir_all(&target).unwrap();
                let mut f = std::fs::read(root.join(&folder).join(&ft)).unwrap();
                let mut v = std::fs::read(root.join(&folder).join(&vt)).unwrap();
                f.extend(vec![0; extra * 2]);
                v.extend(vec![0; extra]);
                std::fs::write(target.join(&ft), f).unwrap();
                std::fs::write(target.join(&vt), v).unwrap();
                // The pack's numbered folders, linked into the view.
                let source = root.join(pack.folder());
                for entry in std::fs::read_dir(&source).unwrap() {
                    let entry = entry.unwrap();
                    let into = view.join(pack.folder()).join(entry.file_name());
                    if entry.file_type().unwrap().is_dir() && !into.exists() {
                        std::fs::create_dir_all(view.join(pack.folder())).unwrap();
                        std::os::unix::fs::symlink(entry.path(), into).unwrap();
                    }
                }
            }
            let later = ClientProfile::read(&view);
            std::fs::remove_dir_all(&view).unwrap();
            let later = later.unwrap();
            assert_eq!(later.slot_count(), p.slot_count() + extra);
            assert_eq!(later.area_rows, p.area_rows);
            assert!(later.later_than_minimum());
        }
    }
}
