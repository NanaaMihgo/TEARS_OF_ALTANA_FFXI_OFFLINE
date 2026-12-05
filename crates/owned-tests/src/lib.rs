//! The two kinds of owned-data test, and the check that tells them apart.
//!
//! A test that reads the player's install (`FFXI_DATA_DIR`) is one of two
//! kinds:
//!
//! - **Contract** ([`install`]): holds on any install at or above the minimum
//!   client. Decoders parse, minimum-version invariants hold, anchors resolve,
//!   bakes succeed, structural properties. Runs whenever `FFXI_DATA_DIR` is set.
//! - **Reference** ([`reference`]): asserts exact values of the install the
//!   engine was measured on (names, hashes, counts, byte-identical bakes, fixed
//!   ids and positions). Runs only when `FFXI_DATA_DIR` is that install; on any
//!   other install it skips, and the test process prints one line saying so.
//!
//! No new variable and no new fingerprint decides which install is the
//! reference one: [`reference_check`] compares the install with what the tree
//! already commits (the minimum client's table sizes and area-name row count,
//! and the entity-name and area-name table revisions world_core's rules bind
//! their areas to). An owned test that has not been classified counts as a
//! reference test.
use std::ffi::OsString;
use std::path::Path;
use std::sync::OnceLock;

/// The install for a contract test: `FFXI_DATA_DIR` when it is set.
pub fn install() -> Option<OsString> {
    std::env::var_os("FFXI_DATA_DIR")
}

/// [`install`] as a string (`std::env::var`'s result).
pub fn install_var() -> Result<String, std::env::VarError> {
    std::env::var("FFXI_DATA_DIR")
}

/// The install for a reference test: `FFXI_DATA_DIR` only when it is the
/// reference install ([`reference_check`]). On another install this returns
/// `None`, and the first call in the process writes one line to the
/// terminal (past the test harness's capture) naming the difference.
pub fn reference() -> Option<OsString> {
    let root = install()?;
    match verdict(Path::new(&root)) {
        Ok(()) => Some(root),
        Err(why) => {
            eprintln!("SKIPPING reference test: {why}");
            None
        }
    }
}

/// [`reference`] as a string (`std::env::var`'s result; `NotPresent` when the
/// install is not the reference one).
pub fn reference_var() -> Result<String, std::env::VarError> {
    reference()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

/// True when `FFXI_DATA_DIR` is set and is the reference install.
pub fn is_reference() -> bool {
    reference().is_some()
}

fn verdict(root: &Path) -> &'static Result<(), String> {
    static VERDICT: OnceLock<Result<(), String>> = OnceLock::new();
    VERDICT.get_or_init(|| {
        let v = reference_check(root);
        if let Err(why) = &v {
            use std::io::Write as _;
            // Written to the process's stderr itself, not the captured
            // per-test output, so a skipped run is never silent.
            let _ = writeln!(
                std::io::stderr(),
                "owned-tests: {} is not the reference install ({why}); reference tests skip, contract tests run",
                root.display()
            );
        }
        v.map_err(|why| format!("not the reference install ({why})"))
    })
}

/// One table revision the tree commits for an install: the table's slot and
/// the FNV-1a fingerprint (`world_core::area::fingerprint`) of its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    /// What names it, for reports (`zilart_zones area 159`).
    pub source: String,
    pub slot: u32,
    pub fingerprint: u64,
}

/// Every table revision world_core's rules bind an area to: the entity-name
/// tables of the Zilart, Promathia and Aht Urhgan zones, Norg and the
/// regional areas, and the area-name table of the regional areas. Sorted by
/// slot, one row per (slot, fingerprint).
pub fn ruled_revisions() -> Vec<Revision> {
    use world_core::{aht_urhgan_zones, norg, promathia_zones, regional_content, zilart_zones};
    let mut out: Vec<Revision> = Vec::new();
    let mut push = |source: String, slot: u32, fingerprint: u64| {
        if !out
            .iter()
            .any(|r| r.slot == slot && r.fingerprint == fingerprint)
        {
            out.push(Revision {
                source,
                slot,
                fingerprint,
            });
        }
    };
    for ordinal in 0..1024u16 {
        if let Some(z) = zilart_zones::zone(ordinal) {
            push(
                format!("zilart_zones area {ordinal}"),
                z.entity_slot(),
                z.entity_source,
            );
        }
        if let Some(z) = promathia_zones::zone(ordinal) {
            push(
                format!("promathia_zones area {ordinal}"),
                z.entity_slot(),
                z.entity_source,
            );
        }
        if let Some(z) = aht_urhgan_zones::zone(ordinal) {
            push(
                format!("aht_urhgan_zones area {ordinal}"),
                z.entity_slot(),
                z.entity_source,
            );
        }
        if let Some(r) = regional_content::region(ordinal) {
            push(
                format!("regional_content area {ordinal}"),
                r.entity_slot,
                r.entity_source,
            );
            push(
                format!("regional_content area {ordinal} (area names)"),
                formats::entity_names::AREA_NAME_SLOT as u32,
                r.area_source,
            );
        }
    }
    push(
        format!("norg area {}", norg::AREA),
        formats::entity_names::zone_slot(u32::from(norg::AREA)),
        norg::ENTITY_SOURCE,
    );
    out.sort_by(|a, b| (a.slot, a.fingerprint).cmp(&(b.slot, b.fingerprint)));
    out
}

/// The fingerprint of the file the install's tables give `slot`, or why
/// there is none.
pub fn slot_fingerprint(
    root: &Path,
    tables: &formats::ftable::FileTables,
    slot: u32,
) -> Result<u64, String> {
    let found = tables
        .resolve(slot as usize)
        .ok_or_else(|| format!("slot {slot} does not resolve"))?;
    let path = formats::ftable::FileTables::path_for(root, &found);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", found.relative_path()))?;
    Ok(world_core::area::fingerprint(&bytes))
}

/// Whether the install at `root` is the reference install: the one the
/// tree's exact owned values were measured on. It is when its structure is
/// the minimum client's exactly (no appended slots or area-name rows) and
/// every table revision the rules commit ([`ruled_revisions`]) is the
/// fingerprint of that table on the install. A patch that adds an area, a
/// file slot, or an NPC to any of those areas' tables makes it another
/// install. `Err` says the first difference in one sentence.
pub fn reference_check(root: &Path) -> Result<(), String> {
    let profile = formats::client_profile::ClientProfile::read(root).map_err(|e| e.0)?;
    if profile.later_than_minimum() {
        return Err(format!(
            "a later client than the minimum: {} slots, {} area-name rows",
            profile.slot_count(),
            profile.area_rows
        ));
    }
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let revisions = ruled_revisions();
    let mut differ = 0;
    let mut first = None;
    for r in &revisions {
        let got = slot_fingerprint(root, &tables, r.slot);
        if got.as_ref() != Ok(&r.fingerprint) {
            differ += 1;
            first.get_or_insert_with(|| match got {
                Ok(f) => format!("slot {} ({}) is {f:016x}", r.slot, r.source),
                Err(e) => format!("{} ({e})", r.source),
            });
        }
    }
    match first {
        None => Ok(()),
        Some(first) => Err(format!(
            "{differ} of the {} table revisions the rules name differ; first: {first}",
            revisions.len()
        )),
    }
}

/// Makes `view`, a new folder, into a view of the install at `root` that is
/// not the reference install: links to every file of the install except
/// Norg's entity-name table, which is a copy with one row appended (as a
/// patch that adds an NPC there would). For showing that reference tests
/// skip on another install while contract tests run (Linux: symbolic
/// links). Returns the replaced table's path relative to the install.
#[cfg(unix)]
pub fn appended_npc_view(root: &Path, view: &Path) -> Result<String, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let slot = formats::entity_names::zone_slot(u32::from(world_core::norg::AREA));
    let found = tables
        .resolve(slot as usize)
        .ok_or("Norg's entity-name slot does not resolve")?;
    let rel = found.relative_path();
    let e = |e: std::io::Error| e.to_string();
    std::fs::create_dir(view).map_err(e)?;
    let parts: Vec<_> = Path::new(&rel).components().collect();
    let (mut from, mut to) = (root.to_path_buf(), view.to_path_buf());
    for (i, part) in parts.iter().enumerate() {
        for entry in std::fs::read_dir(&from).map_err(e)? {
            let entry = entry.map_err(e)?;
            if entry.file_name() != part.as_os_str() {
                std::os::unix::fs::symlink(entry.path(), to.join(entry.file_name())).map_err(e)?;
            }
        }
        from = from.join(part);
        to = to.join(part);
        if i + 1 < parts.len() {
            std::fs::create_dir(&to).map_err(e)?;
        }
    }
    let mut bytes = std::fs::read(&from).map_err(e)?;
    let mut row = [0u8; formats::entity_names::ROW_SIZE];
    row[..8].copy_from_slice(b"Appended");
    row[28..].copy_from_slice(&0x7fff_fff0u32.to_le_bytes());
    bytes.extend_from_slice(&row);
    std::fs::write(&to, bytes).map_err(e)?;
    Ok(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruled_revisions_cover_every_rules_module() {
        let r = ruled_revisions();
        assert!(r.len() > 20, "{}", r.len());
        for module in [
            "zilart_zones",
            "promathia_zones",
            "aht_urhgan_zones",
            "regional_content",
            "norg",
        ] {
            assert!(r.iter().any(|x| x.source.starts_with(module)), "{module}");
        }
        assert!(r
            .iter()
            .any(|x| x.slot == formats::entity_names::AREA_NAME_SLOT as u32));
    }

    #[test]
    fn a_folder_that_is_no_install_is_not_the_reference() {
        let dir = std::env::temp_dir().join(format!(
            "owned-tests-empty-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let v = reference_check(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(v.is_err());
    }

    /// The reference install against a view of itself in which Norg's
    /// entity-name table has one appended row (a patch that adds an NPC):
    /// the view is another install, so reference tests skip there. The view
    /// is a new temporary folder of links to the install's files with that
    /// one table replaced. Linux only; runs only on the reference install.
    #[cfg(unix)]
    #[test]
    fn an_appended_npc_row_makes_another_install() {
        let Some(root) = reference() else {
            return;
        };
        let root = Path::new(&root);
        assert_eq!(reference_check(root), Ok(()));
        let view = std::env::temp_dir().join(format!(
            "owned-tests-view-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let rel = appended_npc_view(root, &view).unwrap();
        let v = reference_check(&view);
        std::fs::remove_dir_all(&view).unwrap();
        let why = v.unwrap_err();
        assert!(
            why.contains("differ") && why.contains("norg"),
            "{why} ({rel})"
        );
    }
}
