//! Saved area records that predate an area's field spawns.
//!
//! A character's journal keeps one record per visited area, bound to that
//! area's population. When a build adds field spawns to an area
//! (`world_core::field_spawns`), a record saved before it no longer matches
//! and the area could not be entered or continued in. At start-up, before
//! the front end opens, every saved character's records are compared with
//! the catalog: a record that is exactly its area without the field spawns
//! (`field_spawns::base`), or without those of the revisions after the
//! one it was saved at (`field_spawns::upto`: field spawn revision 20 grows
//! areas that revision 18 had already populated), is grown by the journal's
//! own field spawn upgrade (`world_host::journal::Store::upgrade_field_spawns`:
//! every record checked first, one revision, an exact predecessor backup;
//! nothing is granted). Any other difference is left alone, as before.
//!
//! A character whose upgrade is refused (an unfinished paid action, a
//! position a new monster now stands on) keeps its save untouched; the
//! reason is logged.
use crate::catalog_choice::Choice;
use std::collections::HashMap;
use std::path::Path;
use world_core::area::Definition as Area;
use world_host::population_migration::{Change, Expansion};

struct Grown {
    before: Area,
    after: Area,
    collision: world_core::collision::CollisionWorld,
    objective: Option<world_core::area_objective::Definition>,
    loot: Option<world_core::area_loot::Definition>,
    shop: Option<world_core::area_shop::Definition>,
}

/// The catalog row of each scene.
fn rows(choices: &[Choice]) -> HashMap<u64, crate::area_scene::Paths> {
    choices
        .iter()
        .filter_map(|c| {
            let paths = c.area_paths()?;
            let scene =
                asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()?;
            Some((scene, paths))
        })
        .collect()
}

fn grown(paths: &crate::area_scene::Paths, after: Area, before: Area) -> Result<Grown, String> {
    fn read(p: &Option<String>) -> Option<&Path> {
        p.as_deref().map(Path::new)
    }
    // The row's sidecars are bound to the grown population; the change
    // takes them bound to the predecessor.
    let objective = read(&paths.objective)
        .map(|p| asset_cache::area_objective::read(p, &after)?.rebind(&before))
        .transpose()?;
    let loot = read(&paths.loot)
        .map(|p| asset_cache::area_loot::read(p, &after)?.rebind(&before))
        .transpose()?;
    let shop = read(&paths.shop)
        .map(|p| asset_cache::area_shop::read(p, &after)?.rebind(&before))
        .transpose()?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
    if bundle.zone != after.binding().scene {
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
    Ok(Grown {
        before,
        after,
        collision,
        objective,
        loot,
        shop,
    })
}

/// The population a record was saved in, when it is `after` as an earlier
/// field spawn revision left it (the newest such revision first, down to
/// the area without any field spawns).
fn predecessor(after: &Area, saved: u64) -> Result<Option<Area>, String> {
    for revision in (0..world_core::field_spawns::REVISION).rev() {
        let before = world_core::field_spawns::upto(after, revision)?;
        if before.identity() == saved {
            return Ok(Some(before));
        }
    }
    Ok(None)
}

/// Grow every saved character's records of the areas that have gained
/// field spawns since they were saved. One line per character upgraded or
/// refused; an empty list when every record is current.
pub fn upgrade(root: &Path, choices: &[Choice]) -> Vec<String> {
    let rows = rows(choices);
    let entry = world_host::identity::CharacterEntry::load(root);
    let mut report = Vec::new();
    for profile in &entry.view().profiles {
        match upgrade_profile(root, profile, &rows) {
            Ok(0) => {}
            Ok(n) => report.push(format!(
                "{}: {n} saved area record(s) gained their areas' new monsters (a backup of the save was kept)",
                profile.name
            )),
            Err(error) => report.push(format!(
                "{}: saved area records not upgraded: {error}",
                profile.name
            )),
        }
    }
    report
}

fn upgrade_profile(
    root: &Path,
    profile: &world_host::identity::Profile,
    rows: &HashMap<u64, crate::area_scene::Paths>,
) -> Result<usize, String> {
    let store = world_host::journal::Store::new(root, profile)?;
    let Some(journal) = store.load()? else {
        return Ok(0);
    };
    let mut owned = Vec::new();
    for record in journal.visited_worlds() {
        let Some(paths) = rows.get(&record.zone) else {
            continue;
        };
        let after = asset_cache::area::read(Path::new(&paths.population))?;
        if after.identity() == record.area_identity {
            continue;
        }
        let Some(before) = predecessor(&after, record.area_identity)? else {
            // Another difference: not this upgrade's to make.
            continue;
        };
        owned.push(grown(paths, after, before)?);
    }
    if owned.is_empty() {
        return Ok(0);
    }
    let changes: Vec<Change<'_>> = owned
        .iter()
        .map(|g| Change {
            expansion: Some(Expansion::FieldSpawns),
            before: &g.before,
            after: &g.after,
            collision: &g.collision,
            objective: g.objective.as_ref(),
            loot: g.loot.as_ref(),
            shop: g.shop.as_ref(),
        })
        .collect();
    store.upgrade_field_spawns(journal.revision(), &changes)?;
    Ok(changes.len())
}
