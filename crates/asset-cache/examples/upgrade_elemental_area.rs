//! Explicit, backed-up elemental area supplier upgrade for an existing campaign.
//! The journal validates every visited population and the exact additive stock
//! change before committing. This never grants scrolls or resets progress.
use std::path::Path;
#[path = "support/population_catalog.rs"]
mod population_catalog;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("upgrade_elemental_area SAVE_DIRECTORY PROFILE CATALOG BEFORE_SHOP AFTER_SHOP; close the game first".into());
    }
    let catalog = Path::new(&args[2]);
    let areas = population_catalog::areas(catalog)?;
    let supplier = areas
        .iter()
        .find(|a| a.binding().area_ordinal == 232)
        .ok_or("Port San d'Oria is missing from the catalog")?;
    let before = asset_cache::area_shop::read(Path::new(&args[3]), supplier)?;
    let after = asset_cache::area_shop::read(Path::new(&args[4]), supplier)?;
    if !world_core::elemental_area_magic::validate_sources(&[&after])? {
        return Err("Complete elemental area supplier required; preserve save".into());
    }
    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&previous, &[catalog])?;
    let changed =
        store.adopt_elemental_area_supplies(previous.revision(), &areas, &before, &after)?;
    println!(
        "PASS elemental area supply upgrade: {}",
        if changed {
            "all visited records committed with exact predecessor backup; no item, gil or progress grants"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
