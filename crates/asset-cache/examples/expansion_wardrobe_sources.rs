//! re801: list the owned model files of the Geomancer/Rune Fencer gear
//! (`world_core::expansion_gear`, LandSandBoat MId) for every body, through
//! the client's slot lookup (`pc_geometry::Tables::slot_file`).
//! Usage: expansion_wardrobe_sources <install root>
//! Prints `body slot model bytes path` rows (the sha256 column of
//! `original_outfit_sources.tsv` is added by the caller). re848: and the
//! kept story reward gear's (`world_core::kept_gear`: Sprinter's Shoes).
use asset_cache::pc_geometry::Tables;
use formats::pc_tables::{LookRace, ModelSlot};
use std::path::Path;

fn main() -> Result<(), String> {
    let root = std::env::args().nth(1).ok_or("usage: <install root>")?;
    let root = Path::new(&root);
    let tables = Tables::open(root)?;
    let slots = [
        (1u8, ModelSlot::Head),
        (2, ModelSlot::Body),
        (3, ModelSlot::Hands),
        (4, ModelSlot::Legs),
        (5, ModelSlot::Feet),
        (8, ModelSlot::Ranged),
    ];
    let mut wanted = asset_cache::original_outfit::expansion_candidates();
    wanted.extend(asset_cache::original_outfit::kept_candidates());
    wanted.sort_unstable();
    wanted.dedup();
    for race in LookRace::ALL {
        for (n, model) in &wanted {
            let slot = slots
                .iter()
                .find(|(s, _)| s == n)
                .map(|(_, s)| *s)
                .ok_or("unexpected model slot")?;
            let (_, path, bytes) = tables.slot_file(root, race, slot, *model)?;
            println!("{}\t{n}\t{model}\t{}\t{path}", race as u8, bytes.len());
        }
    }
    Ok(())
}
