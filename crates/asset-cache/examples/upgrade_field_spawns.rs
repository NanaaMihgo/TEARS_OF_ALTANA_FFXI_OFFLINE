//! Explicit journal upgrade to the field spawns (re749), cached packages only.
//!
//! `upgrade_field_spawns SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG`
//!
//! Pairs each catalog row by zone (re798: the successor may add zones, never
//! drop one); a row whose population grew must be
//! exactly its predecessor plus the zone's field spawns
//! (`world_core::field_spawns`), with every other file of the row rebound
//! only. Every visited record is checked, then all grown records are
//! committed in one revision with an exact predecessor backup. Close the
//! game first. Never reads original client resources.
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
use world_core::area::Definition as Area;

struct Row {
    fields: Vec<PathBuf>,
    area: Area,
}

fn rows(catalog: &Path) -> Result<BTreeMap<u64, Row>, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded catalog".into());
    }
    let base = catalog.parent().unwrap_or(Path::new("."));
    let mut rows = BTreeMap::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let raw: Vec<&str> = line.split('\t').collect();
        if !(5..=8).contains(&raw.len()) || raw[2] == "-" {
            return Err("Invalid catalog row".into());
        }
        let mut fields: Vec<PathBuf> = raw[1..]
            .iter()
            .map(|f| {
                if *f == "-" {
                    PathBuf::from("-")
                } else {
                    base.join(f)
                }
            })
            .collect();
        fields.resize(7, PathBuf::from("-"));
        let area = asset_cache::area::read(&fields[1])?;
        if rows
            .insert(area.binding().scene, Row { fields, area })
            .is_some()
        {
            return Err("Duplicate catalog scene".into());
        }
    }
    Ok(rows)
}

struct Owned {
    before: Area,
    after: Area,
    collision: world_core::collision::CollisionWorld,
    objective: Option<world_core::area_objective::Definition>,
    loot: Option<world_core::area_loot::Definition>,
    shop: Option<world_core::area_shop::Definition>,
}

fn optional<T>(
    path: &Path,
    read: impl Fn(&Path) -> Result<T, String>,
) -> Result<Option<T>, String> {
    if path == Path::new("-") {
        Ok(None)
    } else {
        read(path).map(Some)
    }
}

/// Every predecessor zone is a successor zone. re798: the successor may add
/// zones (a later catalog's new areas); it may not drop one.
fn check_zones<A, B>(before: &BTreeMap<u64, A>, after: &BTreeMap<u64, B>) -> Result<(), String> {
    if before.keys().any(|scene| !after.contains_key(scene)) {
        return Err("The catalogs differ in zones".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    #[test]
    fn the_successor_may_add_zones_but_not_drop_one() {
        let six: BTreeMap<u64, ()> = [(1, ()), (2, ())].into();
        let seven: BTreeMap<u64, ()> = [(1, ()), (2, ()), (3, ())].into();
        super::check_zones(&six, &six).unwrap();
        super::check_zones(&six, &seven).unwrap();
        assert_eq!(
            super::check_zones(&seven, &six).unwrap_err(),
            "The catalogs differ in zones"
        );
        let other: BTreeMap<u64, ()> = [(1, ()), (4, ())].into();
        assert!(super::check_zones(&six, &other).is_err());
    }
}

/// re770: a refusal prints one plain line (the launcher shows the last
/// lines in a dialog), never a quoted debug value, and exits 1; nothing was
/// written.
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        return Err("upgrade_field_spawns SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG; close the game first.".into());
    }
    let before = rows(Path::new(&args[2]))?;
    let after = rows(Path::new(&args[3]))?;
    check_zones(&before, &after)?;
    let mut owned = Vec::new();
    for (scene, new) in &after {
        // re798: a zone only the successor has (world-field7.areas's three
        // [S] areas) holds no predecessor record to grow.
        let Some(old) = before.get(scene) else {
            continue;
        };
        if old.area == new.area {
            continue;
        }
        let objective = optional(&old.fields[2], |p| {
            asset_cache::area_objective::read(p, &old.area)
        })?;
        let loot = optional(&old.fields[4], |p| {
            asset_cache::area_loot::read(p, &old.area)
        })?;
        let shop = optional(&old.fields[5], |p| {
            asset_cache::area_shop::read(p, &old.area)
        })?;
        // The successor's sidecars must be the predecessor's, rebound.
        let check = |a: Option<String>, b: Option<String>| {
            if a != b {
                Err("A grown row changes more than its population".to_string())
            } else {
                Ok(())
            }
        };
        check(
            objective
                .as_ref()
                .map(|d| d.rebind(&new.area).map(|d| format!("{d:?}")))
                .transpose()?,
            optional(&new.fields[2], |p| {
                asset_cache::area_objective::read(p, &new.area).map(|d| format!("{d:?}"))
            })?,
        )?;
        check(
            loot.as_ref()
                .map(|d| d.rebind(&new.area).map(|d| format!("{d:?}")))
                .transpose()?,
            optional(&new.fields[4], |p| {
                asset_cache::area_loot::read(p, &new.area).map(|d| format!("{d:?}"))
            })?,
        )?;
        check(
            shop.as_ref()
                .map(|d| d.rebind(&new.area).map(|d| format!("{d:?}")))
                .transpose()?,
            optional(&new.fields[5], |p| {
                asset_cache::area_shop::read(p, &new.area).map(|d| format!("{d:?}"))
            })?,
        )?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(&new.fields[0])?;
        if bundle.zone != new.area.binding().scene {
            return Err("Cached collision scene differs".into());
        }
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        )
        .for_scene(bundle.zone);
        owned.push(Owned {
            before: old.area.clone(),
            after: new.area.clone(),
            collision,
            objective,
            loot,
            shop,
        });
    }
    let changes: Vec<_> = owned
        .iter()
        .map(|row| world_host::population_migration::Change {
            expansion: Some(world_host::population_migration::Expansion::FieldSpawns),
            before: &row.before,
            after: &row.after,
            collision: &row.collision,
            objective: row.objective.as_ref(),
            loot: row.loot.as_ref(),
            shop: row.shop.as_ref(),
        })
        .collect();
    for change in &changes {
        change.validate()?;
    }
    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    let changed = store.upgrade_field_spawns(previous.revision(), &changes)?;
    println!(
        "PASS field spawn upgrade: {} grown populations; {}",
        changes.len(),
        if changed {
            "every visited record committed atomically with an exact predecessor backup; no items, gil, levels or rewards granted"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
