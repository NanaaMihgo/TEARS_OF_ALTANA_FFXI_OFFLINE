//! Explicit backed-up level 70-75 stock upgrade. Both catalog metadata gates run
//! before loading a profile; population/assets and all predecessor prices are
//! retained, and the six authored endgame offers are the only addition. It is the
//! final adoption step: BEFORE must be the terminal family/defense stock and the
//! AFTER catalog must carry the exact `endgame-gear.rules` source marker.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use world_core::{area::Definition as Area, area_shop::Definition as Shop};

const CATALOG_BYTES: usize = 2 * 1024 * 1024;
const SIDECAR_BYTES: usize = 256 * 1024;

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err(format!("Metadata exceeds bound: {}", path.display()));
    }
    Ok(bytes)
}

struct Row {
    name: String,
    bundle: PathBuf,
    area: Area,
    shop: Option<Shop>,
    sidecars: Vec<Option<Vec<u8>>>,
}
struct Catalog {
    rows: BTreeMap<u64, Row>,
}
fn read_catalog(path: &Path) -> Result<Catalog, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let parent = path.parent().ok_or("Catalog parent")?;
    let bytes = bounded(&path, CATALOG_BYTES)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected area catalog v1".into());
    }
    let mut rows = BTreeMap::new();
    let mut names = BTreeSet::new();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let fields = line.split('\t').collect::<Vec<_>>();
        if fields.len() != 8
            || rows.len() == 80
            || fields[0].is_empty()
            || !names.insert(fields[0].to_owned())
            || fields
                .iter()
                .any(|f| f.is_empty() || f.len() > 4096 || f.contains('\0'))
            || fields[1] == "-"
            || fields[2] == "-"
        {
            return Err("Invalid/duplicate bounded80-area catalog row".into());
        }
        let bundle = parent
            .join(fields[1])
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let area = asset_cache::area::read(&parent.join(fields[2]))?;
        let shop = (fields[6] != "-")
            .then(|| asset_cache::area_shop::read(&parent.join(fields[6]), &area))
            .transpose()?;
        let sidecars = [3, 4, 5, 7]
            .into_iter()
            .map(|i| {
                (fields[i] != "-")
                    .then(|| bounded(&parent.join(fields[i]), SIDECAR_BYTES))
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let scene = area.binding().scene;
        if rows
            .insert(
                scene,
                Row {
                    name: fields[0].into(),
                    bundle,
                    area,
                    shop,
                    sidecars,
                },
            )
            .is_some()
        {
            return Err("Duplicate population scene".into());
        }
    }
    if rows.len() != 80 {
        return Err("Complete80-area catalog required".into());
    }
    Ok(Catalog { rows })
}

fn validate_change(before: &Catalog, after: &Catalog) -> Result<(), String> {
    if before.rows.keys().ne(after.rows.keys()) {
        return Err("Endgame upgrade must retain every population".into());
    }
    for (scene, old) in &before.rows {
        let new = &after.rows[scene];
        if old.name != new.name
            || old.area.identity() != new.area.identity()
            || old.bundle != new.bundle
            || old.sidecars != new.sidecars
        {
            return Err("Endgame upgrade changed population/assets/other metadata".into());
        }
        let is_supplier = old.shop.as_ref().is_some_and(|s| {
            world_core::endgame_gear::SUPPLIERS
                .iter()
                .any(|(actor, _)| *actor == s.actor())
        });
        if !is_supplier && old.shop != new.shop {
            return Err("Endgame upgrade changed an unrelated shop".into());
        }
    }
    let old_shops = before
        .rows
        .values()
        .filter_map(|r| r.shop.as_ref())
        .collect::<Vec<_>>();
    let new_shops = after
        .rows
        .values()
        .filter_map(|r| r.shop.as_ref())
        .collect::<Vec<_>>();
    if world_core::endgame_gear::validate_sources(&old_shops)?
        || !world_core::progression_gear::validate_sources(&old_shops)?
    {
        return Err("BEFORE must be the complete pre-endgame stock".into());
    }
    for (actor, _) in world_core::endgame_gear::SUPPLIERS {
        let old = old_shops
            .iter()
            .find(|s| s.actor() == actor)
            .ok_or("Missing predecessor endgame supplier")?;
        let new = new_shops
            .iter()
            .find(|s| s.actor() == actor)
            .ok_or("Missing endgame supplier")?;
        if old.offers() != world_core::endgame_gear::predecessor_stock(actor)?.as_slice()
            || new.offers().len()
                != old.offers().len() + world_core::endgame_gear::offers_for(actor)?.len()
        {
            return Err("AFTER must add exactly the six authored endgame offers".into());
        }
    }
    if !world_core::endgame_gear::validate_sources(&new_shops)? {
        return Err("AFTER must contain the complete authored endgame stock".into());
    }
    let areas = after
        .rows
        .values()
        .map(|r| r.area.clone())
        .collect::<Vec<_>>();
    world_core::progression_gear::validate_populations(&areas, &new_shops)?;
    Ok(())
}

fn check_catalog(viewer: &Path, catalog: &Path, connections: &Path) -> Result<(), String> {
    let status = Command::new(viewer)
        .env("FFXI_CAMPAIGN", "sandoria")
        .arg("--connections")
        .arg(connections)
        .arg("--check-catalog")
        .arg(catalog)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("Run rebuilt sibling viewer {}: {e}", viewer.display()))?;
    if !status.success() {
        return Err(format!(
            "Catalog metadata gate failed for {}; no profile loaded or changed",
            catalog.display()
        ));
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("upgrade_endgame SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG CONNECTIONS; close the game first".into());
    }
    let before_path = Path::new(&args[2])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let after_path = Path::new(&args[3])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let connections = Path::new(&args[4])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if before_path == after_path {
        return Err("Use separate predecessor and endgame catalogs".into());
    }
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let debug = executable
        .parent()
        .and_then(Path::parent)
        .ok_or("Example executable directory")?;
    let viewer = debug.join(if cfg!(windows) {
        "viewer.exe"
    } else {
        "viewer"
    });
    // These checks exercise the actual viewer's complete catalog policy,
    // acquisition and route validation. They never load/save ordinary profiles.
    check_catalog(&viewer, &before_path, &connections)?;
    check_catalog(&viewer, &after_path, &connections)?;
    let before = read_catalog(&before_path)?;
    let after = read_catalog(&after_path)?;
    validate_change(&before, &after)?;
    let areas = after
        .rows
        .values()
        .map(|r| r.area.clone())
        .collect::<Vec<_>>();
    let suppliers = |catalog: &Catalog| {
        catalog
            .rows
            .values()
            .filter_map(|r| r.shop.as_ref())
            .filter(|s| {
                world_core::endgame_gear::SUPPLIERS
                    .iter()
                    .any(|(actor, _)| *actor == s.actor())
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let old = suppliers(&before);
    let new = suppliers(&after);
    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let journal = store.load()?.ok_or("No saved campaign journal")?;
    let changed = store.adopt_endgame_supplies(journal.revision(), &areas, &old, &new)?;
    println!("PASS level 70-75 equipment stock upgrade: {}; no gear/levels/gil/stat grants or refills, authored prices with no resale. Metadata checks do not verify geometry, models, fonts or earned play.",
        if changed { "all visited records committed atomically with exact predecessor backup" }
        else { "already current; unchanged (idempotent)" });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_endgame_rejects_malformed_and_oversized_catalogs_before_profile_access() {
        let root = std::env::temp_dir().join(format!("ffxi-endgame-reader-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("invalid.areas");
        for text in [
            "",
            "FFXI_AREAS_V2\n",
            "FFXI_AREAS_V1\n",
            "FFXI_AREAS_V1\nname\t-\t-\t-\t-\t-\t-\t-\n",
            "FFXI_AREAS_V1\nname\tfile\tpopulation\n",
        ] {
            std::fs::write(&path, text).unwrap();
            assert!(read_catalog(&path).is_err());
        }
        std::fs::write(&path, vec![b'x'; CATALOG_BYTES + 1]).unwrap();
        assert!(read_catalog(&path).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn upgrade_endgame_failed_metadata_gate_does_not_create_profile_directory() {
        let root =
            std::env::temp_dir().join(format!("ffxi-endgame-preflight-{}", std::process::id()));
        assert!(!root.exists());
        assert!(check_catalog(
            &root.join("missing-viewer"),
            &root.join("before.areas"),
            &root.join("connections")
        )
        .is_err());
        assert!(!root.exists());
    }
}
