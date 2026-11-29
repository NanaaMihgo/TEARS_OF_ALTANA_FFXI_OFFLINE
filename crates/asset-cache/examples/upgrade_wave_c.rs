//! Explicit all-regions journal upgrade using cached packages only. The saved
//! predecessor is read from disk; no caller-provided character state is accepted.
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
#[path = "support/population_catalog.rs"]
mod population_catalog;
use world_core::{area::Definition as Area, regional_content as regional};

struct Row {
    fields: Vec<PathBuf>,
    area: Area,
}
fn rows(catalog: &Path) -> Result<BTreeMap<u16, Row>, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded regional catalog".into());
    }
    let base = catalog.parent().unwrap_or(Path::new("."));
    let mut rows = BTreeMap::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let raw = line.split('\t').collect::<Vec<_>>();
        if raw.len() != 8 || raw[1] == "-" || raw[2] == "-" || raw[4] == "-" {
            return Err("Regional upgrade needs complete eight-field cached catalog rows".into());
        }
        let fields = raw[1..]
            .iter()
            .map(|f| {
                if *f == "-" {
                    PathBuf::from("-")
                } else {
                    base.join(f)
                }
            })
            .collect::<Vec<_>>();
        let area = asset_cache::area::read(&fields[1])?;
        world_core::landscapes::validate(&area)?;
        if rows
            .insert(area.binding().area_ordinal, Row { fields, area })
            .is_some()
        {
            return Err("Duplicate regional catalog ordinal".into());
        }
    }
    if rows.len() != world_core::landscapes::WORKING_CATALOG_AREAS {
        return Err(
            "Regional upgrade requires complete84-area predecessor and successor catalogs".into(),
        );
    }
    Ok(rows)
}
struct Owned {
    before: Area,
    after: Area,
    collision: world_core::collision::CollisionWorld,
    objective: Option<world_core::area_objective::Definition>,
    loot: Option<world_core::area_loot::Definition>,
}
fn same_file(a: &Path, b: &Path) -> Result<bool, String> {
    if a == Path::new("-") || b == Path::new("-") {
        return Ok(a == b);
    }
    Ok(std::fs::canonicalize(a).map_err(|e| e.to_string())?
        == std::fs::canonicalize(b).map_err(|e| e.to_string())?)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("upgrade_wave_c SAVE_DIRECTORY PROFILE BEFORE_CATALOG AFTER_CATALOG; close the game first. Uses cached collision and never reads original client resources.".into());
    }
    let before_catalog = Path::new(&args[2]);
    let after_catalog = Path::new(&args[3]);
    regional::validate_definition()?;
    let before = rows(before_catalog)?;
    let after = rows(after_catalog)?;
    let areas = population_catalog::areas(after_catalog)?;
    if !regional::validate_catalog(&areas)? {
        return Err("Complete regional successor packet required".into());
    }
    let parent = after_catalog.parent().unwrap_or(Path::new("."));
    for (name, source) in regional::sources() {
        let mut bytes = Vec::new();
        std::fs::File::open(parent.join(name))
            .map_err(|e| format!("{name}: {e}"))?
            .take(source.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes != source.as_bytes() {
            return Err(format!(
                "Unknown regional source marker {name}; preserve save"
            ));
        }
    }
    let mut owned = Vec::new();
    for (ordinal, new) in &after {
        let old = before
            .get(ordinal)
            .ok_or("Regional predecessor catalog ordinal missing")?;
        if old.area.binding() != new.area.binding()
            || old.area.spawn() != new.area.spawn()
            || !same_file(&old.fields[0], &new.fields[0])?
        {
            return Err(
                "Regional upgrade changes an existing source, entry or landscape reference".into(),
            );
        }
        let role = regional::region(*ordinal).map(|r| r.role);
        if role.is_none() || role == Some(regional::RegionRole::Transit) {
            if old.area != new.area
                || old
                    .fields
                    .iter()
                    .zip(&new.fields)
                    .map(|(a, b)| same_file(a, b))
                    .collect::<Result<Vec<_>, _>>()?
                    .iter()
                    .any(|same| !same)
            {
                return Err(
                    "Regional upgrade changes a frozen unrelated/transit population or service"
                        .into(),
                );
            }
            continue;
        }
        if !old.area.actors().is_empty()
            || [2, 4, 5, 6]
                .into_iter()
                .any(|i| old.fields[i] != Path::new("-"))
            || new.fields[5] != Path::new("-")
        {
            return Err("Regional predecessor must be empty without objective, loot, shop or registry services".into());
        }
        asset_cache::area_presentation::read(&new.fields[3], &new.area)?;
        let objective = if new.fields[2] == Path::new("-") {
            None
        } else {
            Some(asset_cache::area_objective::read(
                &new.fields[2],
                &new.area,
            )?)
        };
        let loot = if new.fields[4] == Path::new("-") {
            None
        } else {
            Some(asset_cache::area_loot::read(&new.fields[4], &new.area)?)
        };
        if objective != regional::objective(&new.area)? || loot != regional::loot(&new.area)? {
            return Err(
                "Regional successor objective/loot differs from the complete canonical packet"
                    .into(),
            );
        }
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
        );
        owned.push(Owned {
            before: old.area.clone(),
            after: new.area.clone(),
            collision,
            objective,
            loot,
        });
    }
    let changes = owned
        .iter()
        .map(|row| world_host::population_migration::Change {
            expansion: Some(world_host::population_migration::Expansion::Regional {
                objective: row.objective.as_ref(),
                loot: row.loot.as_ref(),
            }),
            before: &row.before,
            after: &row.after,
            collision: &row.collision,
            objective: None,
            loot: None,
            shop: None,
        })
        .collect::<Vec<_>>();
    // Fully preflight every cached change before reading or locking a character.
    for change in &changes {
        change.validate()?;
    }
    let profile = world_host::identity::saved_profile(std::path::Path::new(&args[0]), &args[1])?;
    let store = world_host::journal::Store::new(Path::new(&args[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&previous, &[before_catalog, after_catalog])?;
    let changed = store.upgrade_regions(previous.revision(), &changes, &areas)?;
    println!(
        "PASS Wave C regional upgrade: {}",
        if changed {
            "all sixteen populations/all visited records committed atomically with exact predecessor backup; no items, gil, levels, skills or resource refills granted"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
