//! Atomic no-grant rank8 -> Fountain/recovery adoption from validated disk content.
use std::{
    io::Read,
    path::{Path, PathBuf},
};
#[path = "support/population_catalog.rs"]
mod population_catalog;
fn shops(catalog: &Path) -> Result<Vec<world_core::area_shop::Definition>, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded area catalog".into());
    }
    let root = catalog.parent().ok_or("Catalog parent")?;
    let mut result = Vec::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let row = line.split('\t').collect::<Vec<_>>();
        if !(7..=8).contains(&row.len()) {
            return Err("Catalog lacks source/service columns".into());
        }
        let area = asset_cache::area::read(&root.join(row[2]))?;
        if row[6] != "-" {
            result.push(asset_cache::area_shop::read(&root.join(row[6]), &area)?);
        }
    }
    Ok(result)
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 5 {
        return Err("upgrade_fountain SAVE_DIRECTORY NAME BEFORE_CATALOG AFTER_CATALOG CONNECTIONS; close the game first".into());
    }
    let before = PathBuf::from(&a[2]);
    let after = PathBuf::from(&a[3]);
    let parent = after.parent().ok_or("Catalog parent")?;
    for (name, expected) in world_core::nation_mission::finale::fountain::PACK_MARKERS
        .into_iter()
        .chain([
            ("medicine.rules", world_core::medicine::SOURCE),
            ("medicine-supply.rules", world_core::medicine::SUPPLY_SOURCE),
            (
                "additional-magic.rules",
                world_core::additional_magic::SOURCE,
            ),
            (
                "recovery-magic.rules",
                world_core::additional_magic::RECOVERY_SOURCE,
            ),
            (
                "recovery-supply.rules",
                world_core::additional_magic::SUPPLY_SOURCE,
            ),
            (
                "companion-recovery.rules",
                world_core::party_battle::ADDITIONAL_SOURCE,
            ),
        ])
        .chain(world_core::nation_mission::rank_seven::PACK_MARKERS)
    {
        let mut b = Vec::new();
        std::fs::File::open(parent.join(name))
            .map_err(|e| e.to_string())?
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b != expected.as_bytes() {
            return Err(format!(
                "Unknown/incomplete Fountain rules {name}; no saves changed"
            ));
        }
    }
    let areas = population_catalog::areas(&after)?;
    if !world_core::nation_mission::finale::fountain::available_in(&areas)?
        || !world_core::nation_mission::rank_seven::available_in(&areas)?
    {
        return Err("Incomplete mission actor catalogs; no saves changed".into());
    }
    let graph = world_host::connections::Graph::read(Path::new(&a[4]))?;
    let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    graph.validate_stars_pack(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    graph.validate_fountain_pack(&scenes)?;
    let old_shops = shops(&before)?;
    let new_shops = shops(&after)?;
    let refs = new_shops.iter().collect::<Vec<_>>();
    if !world_core::control_magic::validate_sources(&refs)?
        || !world_core::additional_magic::validate_sources(&refs)?
        || !world_core::medicine::validate_sources(&refs)?
    {
        return Err("Incomplete ordinary recovery acquisition; no saves changed".into());
    }
    let supplier = world_core::additional_magic::SUPPLIER;
    let old = old_shops
        .iter()
        .find(|s| s.actor() == supplier)
        .ok_or("Predecessor supplier absent")?;
    let new = new_shops
        .iter()
        .find(|s| s.actor() == supplier)
        .ok_or("New supplier absent")?;
    let profile = world_host::identity::saved_profile(std::path::Path::new(&a[0]), &a[1])?;
    let store = world_host::journal::Store::new(Path::new(&a[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&previous, &[&before, &after])?;
    let changed = store.upgrade_fountain_recovery(previous.revision(), &areas, old, new)?;
    println!(
        "PASS Fountain/recovery upgrade: {}; no levels, stages, gil, item grants or refills",
        if changed {
            "all visited records committed once with exact predecessor backup"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
