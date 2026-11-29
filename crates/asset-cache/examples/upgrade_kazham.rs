//! Atomic source-derived Fountain -> Kazham access upgrade. No save grants.
use std::{io::Read, path::Path};
#[path = "support/population_catalog.rs"]
mod population_catalog;
struct OwnedChange {
    before: world_core::area::Definition,
    after: world_core::area::Definition,
    collision: world_core::collision::CollisionWorld,
    objective: Option<world_core::area_objective::Definition>,
    loot: Option<world_core::area_loot::Definition>,
    shop: Option<world_core::area_shop::Definition>,
}
fn read_change(before: &Path, after: &Path, scene: u64) -> Result<OwnedChange, String> {
    let row = |catalog: &Path| -> Result<Vec<std::path::PathBuf>, String> {
        let mut text = String::new();
        std::fs::File::open(catalog)
            .map_err(|e| e.to_string())?
            .take(1_048_577)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
            return Err("Invalid bounded catalog".into());
        }
        let parent = catalog.parent().ok_or("Catalog directory")?;
        for l in text
            .lines()
            .skip(1)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let f = l.split('\t').collect::<Vec<_>>();
            if !(5..=8).contains(&f.len()) {
                return Err("Invalid catalog row".into());
            }
            let area = asset_cache::area::read(&parent.join(f[2]))?;
            if area.binding().scene == scene {
                return Ok(f[1..]
                    .iter()
                    .map(|v| {
                        if *v == "-" {
                            Path::new("-").to_path_buf()
                        } else {
                            parent.join(v)
                        }
                    })
                    .collect());
            }
        }
        Err(format!("Missing population {scene:016x}"))
    };
    let old = row(before)?;
    let new = row(after)?;
    let before = asset_cache::area::read(&old[1])?;
    let after = asset_cache::area::read(&new[1])?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(&new[0])?;
    if bundle.zone != scene {
        return Err("Upgrade terrain identity differs".into());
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
    let path = |i: usize| old.get(i).filter(|p| p.as_path() != Path::new("-"));
    let objective = path(2)
        .map(|p| asset_cache::area_objective::read(p, &before))
        .transpose()?;
    let loot = path(4)
        .map(|p| asset_cache::area_loot::read(p, &before))
        .transpose()?;
    let shop = path(5)
        .map(|p| asset_cache::area_shop::read(p, &before))
        .transpose()?;
    Ok(OwnedChange {
        before,
        after,
        collision,
        objective,
        loot,
        shop,
    })
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 5 {
        return Err("upgrade_kazham SAVE_DIRECTORY NAME BEFORE_CATALOG AFTER_CATALOG CONNECTIONS; close the game first".into());
    }
    let before = Path::new(&a[2]);
    let after = Path::new(&a[3]);
    let parent = after.parent().ok_or("Catalog parent")?;
    for (name, expected) in world_core::nation_mission::finale::fountain::PACK_MARKERS
        .into_iter()
        .chain(world_core::nation_mission::rank_seven::PACK_MARKERS)
        .chain([
            ("kazham.rules", world_core::kazham::SOURCE),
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
    {
        let mut bytes = Vec::new();
        std::fs::File::open(parent.join(name))
            .map_err(|e| e.to_string())?
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes != expected.as_bytes() {
            return Err(format!(
                "Unknown/incomplete Kazham rules {name}; preserve saves"
            ));
        }
    }
    let areas = population_catalog::areas(after)?;
    world_core::kazham::validate_acquisition(&areas)?;
    let graph =
        world_host::connections::Graph::read(Path::new(&a[4]))?.with_kazham_services(&areas)?;
    let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    graph.validate_stars_pack(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    graph.validate_fountain_pack(&scenes)?;
    let mut owned = Vec::new();
    for ordinal in [143, 145, 246] {
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|v| v.area == ordinal)
            .ok_or("Unknown key/stop landscape")?
            .scene;
        owned.push(read_change(before, after, scene)?);
    }
    let changes = owned
        .iter()
        .map(|v| world_host::population_migration::Change {
            expansion: if v.after.binding().area_ordinal == 246 {
                None
            } else {
                Some(world_host::population_migration::Expansion::KazhamKeyCamp)
            },
            before: &v.before,
            after: &v.after,
            collision: &v.collision,
            objective: v.objective.as_ref(),
            loot: v.loot.as_ref(),
            shop: v.shop.as_ref(),
        })
        .collect::<Vec<_>>();
    let profile = world_host::identity::saved_profile(std::path::Path::new(&a[0]), &a[1])?;
    let store = world_host::journal::Store::new(Path::new(&a[0]), &profile)?;
    let previous = store.load()?.ok_or("No saved campaign journal")?;
    population_catalog::check(&previous, &[before, after])?;
    let changed = store.upgrade_kazham(previous.revision(), &changes, &areas, &graph)?;
    println!(
        "PASS Kazham upgrade: {}. No pass, keys, levels, gil or resource refills.",
        if changed {
            "all three populations and visited passage books committed atomically with predecessor backup"
        } else {
            "already current; unchanged"
        }
    );
    Ok(())
}
