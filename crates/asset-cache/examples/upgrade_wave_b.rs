//! Explicit backed-up journal adoption of the two Wave B equipment suppliers.
//! Catalog populations and the complete before/after stocks are verified before
//! Store commits all visited records atomically. Close the game before running.
use std::{io::Read, path::Path};
#[path = "support/population_catalog.rs"]
mod population_catalog;
fn shops(
    catalog: &Path,
    areas: &[world_core::area::Definition],
) -> Result<Vec<world_core::area_shop::Definition>, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|error| error.to_string())?
        .take(2_097_153)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if text.len() > 2_097_152 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded catalog".into());
    }
    let mut shops = Vec::new();
    for row in text
        .lines()
        .skip(1)
        .filter(|row| !row.is_empty() && !row.starts_with('#'))
    {
        let fields: Vec<_> = row.split('\t').collect();
        if fields.len() != 8 {
            return Err("Expected complete catalog rows".into());
        }
        if fields[6] == "-" {
            continue;
        }
        let base = catalog.parent().unwrap_or(Path::new("."));
        let area = asset_cache::area::read(&base.join(fields[2]))?;
        if !world_core::wave_b_supplies::SUPPLIERS
            .iter()
            .any(|(_, ordinal)| *ordinal == area.binding().area_ordinal)
        {
            continue;
        }
        if !areas
            .iter()
            .any(|expected| expected.identity() == area.identity())
        {
            return Err("Shop population not present in checked catalog".into());
        }
        shops.push(asset_cache::area_shop::read(&base.join(fields[6]), &area)?);
    }
    if shops.len() != 2 {
        return Err("Both exact equipment suppliers are required".into());
    }
    Ok(shops)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        return Err("upgrade_wave_b SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG; close the game first".into());
    }
    let before_catalog = Path::new(&args[2]);
    let after_catalog = Path::new(&args[3]);
    let areas = population_catalog::areas(after_catalog)?;
    let prior_areas = population_catalog::areas(before_catalog)?;
    if areas.len() != prior_areas.len()
        || areas.iter().any(|area| {
            !prior_areas.iter().any(|old| {
                old.binding().scene == area.binding().scene && old.identity() == area.identity()
            })
        })
    {
        return Err("Wave B stock upgrade must preserve all population identities".into());
    }
    let before = shops(before_catalog, &prior_areas)?;
    let after = shops(after_catalog, &areas)?;
    if !world_core::wave_b_supplies::validate_sources(&after.iter().collect::<Vec<_>>())? {
        return Err("Complete successor equipment stock required".into());
    }
    let root = after_catalog.parent().unwrap_or(Path::new("."));
    for (name, source) in world_core::wave_b_supplies::POLICY_MARKERS {
        let mut bytes = Vec::new();
        std::fs::File::open(root.join(name))
            .map_err(|error| format!("{name}: {error}"))?
            .take(source.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes != source.as_bytes() {
            return Err(format!("Unknown successor policy {name}"));
        }
    }
    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&previous, &[before_catalog, after_catalog])?;
    let changed = store.adopt_wave_b_supplies(previous.revision(), &areas, &before, &after)?;
    println!(
        "PASS Wave B supply upgrade: {}",
        if changed {
            "all visited records committed with exact predecessor backup; no items, gil, levels or skills granted"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
