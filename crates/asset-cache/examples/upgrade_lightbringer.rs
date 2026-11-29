//! Backed-up population migration and Lightbringer adoption for one existing profile.
//! Validate both catalogs/routes first; close the game before running.
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
#[path = "support/population_catalog.rs"]
mod population_catalog;

fn rows(path: &Path) -> Result<BTreeMap<u64, Vec<String>>, String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded area catalog".into());
    }
    let mut result = BTreeMap::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if fields.len() != 8 {
            return Err("Lightbringer migration requires eight-column area catalogs".into());
        }
        let area =
            asset_cache::area::read(&path.parent().unwrap_or(Path::new(".")).join(&fields[2]))?;
        if result.insert(area.binding().scene, fields).is_some() {
            return Err("Duplicate scene in area catalog".into());
        }
    }
    Ok(result)
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("upgrade_lightbringer SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG CONNECTIONS; close the game first".into());
    }
    let before_catalog = PathBuf::from(&args[2]);
    let after_catalog = PathBuf::from(&args[3]);
    let parent = after_catalog.parent().ok_or("After catalog parent")?;
    let marker = std::fs::read(parent.join("lightbringer.rules")).map_err(|e| e.to_string())?;
    if marker != world_core::nation_mission::finale::lightbringer::PACK_MARKER.as_bytes() {
        return Err("Unknown/incomplete Lightbringer package marker; no saves changed".into());
    }
    let before = population_catalog::areas(&before_catalog)?;
    let after = population_catalog::areas(&after_catalog)?;
    let gaps = world_core::nation_mission::finale::lightbringer::content_gaps(&after);
    if !gaps.is_empty() {
        return Err(format!(
            "Incomplete Lightbringer actors; no saves changed: {}",
            gaps.join("; ")
        ));
    }
    let graph =
        world_host::connections::Graph::read(Path::new(&args[4]))?.with_kazham_services(&after)?;
    let scenes = after
        .iter()
        .map(|area| area.binding().scene)
        .collect::<Vec<_>>();
    graph.validate_lightbringer_pack(&scenes)?;

    let after_rows = rows(&after_catalog)?;
    let changes = before
        .iter()
        .filter_map(|old| {
            after
                .iter()
                .find(|new| new.binding().scene == old.binding().scene)
                .filter(|new| new.identity() != old.identity())
                .map(|new| (old, new))
        })
        .collect::<Vec<_>>();
    if changes.len() > 1 {
        return Err(
            "This migration accepts only the verified Chateau Rahal population extension".into(),
        );
    }
    if let Some((old, new)) = changes.first().copied() {
        let added = new
            .actors()
            .iter()
            .filter(|actor| old.actor(actor.id).is_none())
            .collect::<Vec<_>>();
        if old.binding().area_ordinal != 233
            || added.len() != 1
            || added[0].id != world_core::nation_mission::finale::RAHAL
            || added[0].role != world_core::area::Role::Interactable
        {
            return Err(
                "Population change is not the source-verified Rahal extension; no saves changed"
                    .into(),
            );
        }
        let fields = after_rows
            .get(&new.binding().scene)
            .ok_or("After catalog omits Chateau")?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(
            &after_catalog
                .parent()
                .unwrap_or(Path::new("."))
                .join(&fields[1]),
        )?;
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|tri| tri.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let objective = if fields[3] == "-" {
            None
        } else {
            Some(asset_cache::area_objective::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[3]),
                new,
            )?)
        };
        let loot = if fields[5] == "-" {
            None
        } else {
            Some(asset_cache::area_loot::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[5]),
                new,
            )?)
        };
        let shop = if fields[6] == "-" {
            None
        } else {
            Some(asset_cache::area_shop::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[6]),
                new,
            )?)
        };
        let migration = world_host::population_migration::Change {
            expansion: None,
            before: old,
            after: new,
            collision: &collision,
            objective: objective.as_ref(),
            loot: loot.as_ref(),
            shop: shop.as_ref(),
        };
        migration.validate()?;
    }

    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let journal = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&journal, &[&before_catalog, &after_catalog])?;
    let adopted = if let Some((old, new)) = changes.first().copied() {
        let fields = after_rows.get(&new.binding().scene).unwrap();
        let bundle = asset_cache::bundle::ExplorationBundle::read(
            &after_catalog
                .parent()
                .unwrap_or(Path::new("."))
                .join(&fields[1]),
        )?;
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|tri| tri.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let objective = if fields[3] == "-" {
            None
        } else {
            Some(asset_cache::area_objective::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[3]),
                new,
            )?)
        };
        let loot = if fields[5] == "-" {
            None
        } else {
            Some(asset_cache::area_loot::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[5]),
                new,
            )?)
        };
        let shop = if fields[6] == "-" {
            None
        } else {
            Some(asset_cache::area_shop::read(
                &after_catalog
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(&fields[6]),
                new,
            )?)
        };
        let change = world_host::population_migration::Change {
            expansion: None,
            before: old,
            after: new,
            collision: &collision,
            objective: objective.as_ref(),
            loot: loot.as_ref(),
            shop: shop.as_ref(),
        };
        store.upgrade_lightbringer(journal.revision(), &after, Some(&change))?
    } else {
        store.upgrade_lightbringer(journal.revision(), &after, None)?
    };
    println!("PASS Lightbringer migration: population_extension={} adopted={adopted}; exact journal backup retained; no stage, reward, item, gil, level, resource or timer granted/refilled", !changes.is_empty());
    Ok(())
}
