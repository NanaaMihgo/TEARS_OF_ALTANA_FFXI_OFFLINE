//! Saved area records that predate the move of an area's authored camps.
//!
//! The area plans first placed some field monsters by hand beside each
//! area's entry; they now stand at LandSandBoat's spawn points
//! (`world_core::camp_relocation`). A journal record is bound to its area's
//! population, homes included, so a record saved before the move no longer
//! matches. At start-up, before the field spawn growth
//! (`crate::field_growth`), every saved character's records are compared
//! with the catalog: a record that is exactly its area with those monsters
//! at their former homes (at any field spawn revision) is moved to the same
//! area with them at their new homes (`world_host::source_rebase`: each
//! moved monster stands at its new home, its respawn timer kept; an exact
//! predecessor backup; nothing of the character changes). The growth then
//! takes the record on to the current revision as before.
//!
//! A character whose move is refused (a record saved in a fight, rest or
//! cast, or the character standing where a monster now stands) keeps its
//! save untouched; the reason is logged.
use crate::catalog_choice::Choice;
use glam::Vec3;
use std::collections::HashMap;
use std::path::Path;
use world_core::area::Definition as Area;
use world_core::collision::CollisionWorld;
use world_host::source_rebase::{Change, Pair};

struct Moved {
    before: Area,
    after: Area,
    collision: CollisionWorld,
    objective: [Option<world_core::area_objective::Definition>; 2],
    loot: [Option<world_core::area_loot::Definition>; 2],
    shop: [Option<world_core::area_shop::Definition>; 2],
}

/// `area` with its relocated monsters back at their former homes: each on
/// the floor within 0.6 m of its former plan row, as the bake grounded it.
/// `None` when the area holds none of them.
pub fn former(area: &Area, collision: &CollisionWorld) -> Result<Option<Area>, String> {
    let ordinal = area.binding().area_ordinal;
    let mut actors = area.actors().to_vec();
    let mut any = false;
    for row in world_core::camp_relocation::of_zone(ordinal) {
        let Some(actor) = actors.iter_mut().find(|a| a.id == row.id) else {
            continue;
        };
        let at = Vec3::new(row.x, row.floor, row.z);
        let floor = asset_cache::world_plan::floor(collision, at, row.floor)
            .ok_or_else(|| format!("Actor {:#010x}: its former place has no floor.", row.id))?;
        actor.home = Vec3::new(row.x, floor, row.z);
        any = true;
    }
    if !any {
        return Ok(None);
    }
    let sources = actors
        .iter()
        .filter(|a| area.actor_binding(a.id) != area.binding())
        .map(|a| (a.id, area.actor_binding(a.id)))
        .collect();
    Area::with_actor_sources(area.binding(), actors, area.spawn(), sources).map(Some)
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

fn collision(paths: &crate::area_scene::Paths, scene: u64) -> Result<CollisionWorld, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
    if bundle.zone != scene {
        return Err("Cached collision scene differs".into());
    }
    Ok(CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    )
    .for_scene(bundle.zone))
}

/// The change that moves a record saved as `saved`: the row's population
/// (`current`) as some field spawn revision left it, with the camps at
/// their former homes. `None` when the record is not such a population.
fn moved(
    paths: &crate::area_scene::Paths,
    current: &Area,
    saved: u64,
) -> Result<Option<Moved>, String> {
    if world_core::camp_relocation::of_zone(current.binding().area_ordinal)
        .next()
        .is_none()
    {
        return Ok(None);
    }
    let collision = collision(paths, current.binding().scene)?;
    // The newest revision first: the population as it is, then as each
    // earlier field spawn revision left it, down to none.
    let revisions = std::iter::once(Ok(current.clone())).chain(
        (0..world_core::field_spawns::REVISION)
            .rev()
            .map(|r| world_core::field_spawns::upto(current, r)),
    );
    for after in revisions {
        let after = after?;
        let Some(before) = former(&after, &collision)? else {
            return Ok(None);
        };
        if before.identity() != saved {
            continue;
        }
        fn read(p: &Option<String>) -> Option<&Path> {
            p.as_deref().map(Path::new)
        }
        // The row's sidecars are bound to the current population; the
        // change takes them bound to each side.
        let objective = read(&paths.objective)
            .map(|p| asset_cache::area_objective::read(p, current))
            .transpose()?;
        let loot = read(&paths.loot)
            .map(|p| asset_cache::area_loot::read(p, current))
            .transpose()?;
        let shop = read(&paths.shop)
            .map(|p| asset_cache::area_shop::read(p, current))
            .transpose()?;
        return Ok(Some(Moved {
            objective: [
                objective.as_ref().map(|d| d.rebind(&before)).transpose()?,
                objective.as_ref().map(|d| d.rebind(&after)).transpose()?,
            ],
            loot: [
                loot.as_ref().map(|d| d.rebind(&before)).transpose()?,
                loot.as_ref().map(|d| d.rebind(&after)).transpose()?,
            ],
            shop: [
                shop.as_ref().map(|d| d.rebind(&before)).transpose()?,
                shop.as_ref().map(|d| d.rebind(&after)).transpose()?,
            ],
            before,
            after,
            collision,
        }));
    }
    Ok(None)
}

/// Move every saved character's records of the areas whose camps moved
/// since they were saved. One line per character moved or refused; an
/// empty list when every record is current.
pub fn upgrade(root: &Path, choices: &[Choice]) -> Vec<String> {
    let rows = rows(choices);
    let entry = world_host::identity::CharacterEntry::load(root);
    let mut report = Vec::new();
    for profile in &entry.view().profiles {
        match upgrade_profile(root, profile, &rows) {
            Ok(0) => {}
            Ok(n) => report.push(format!(
                "{}: {n} saved area record(s) had their monsters moved to their new places (a backup of the save was kept)",
                profile.name
            )),
            Err(error) => report.push(format!(
                "{}: saved area records not moved to the monsters' new places: {error}",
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
        let current = asset_cache::area::read(Path::new(&paths.population))?;
        if current.identity() == record.area_identity {
            continue;
        }
        if let Some(m) = moved(paths, &current, record.area_identity)? {
            owned.push(m);
        }
    }
    if owned.is_empty() {
        return Ok(0);
    }
    let changes: Vec<Change<'_>> = owned
        .iter()
        .map(|m| Change {
            before: &m.before,
            after: &m.after,
            collision: &m.collision,
            objective: Pair {
                before: m.objective[0].as_ref(),
                after: m.objective[1].as_ref(),
            },
            loot: Pair {
                before: m.loot[0].as_ref(),
                after: m.loot[1].as_ref(),
            },
            shop: Pair {
                before: m.shop[0].as_ref(),
                after: m.shop[1].as_ref(),
            },
        })
        .collect();
    store.rebase_sources(&changes)?;
    Ok(changes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::area::{Actor, Binding, Role};

    fn area(homes: &[(u32, Vec3)]) -> Area {
        Area::new_with_spawn(
            Binding {
                scene: 0x5eed_0000_0000_0064,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 1,
                area_source: 2,
            },
            homes
                .iter()
                .enumerate()
                .map(|(n, (id, home))| Actor {
                    id: *id,
                    source_row: n as u32 + 1,
                    name: format!("Monster{n}"),
                    home: *home,
                    radius: 0.3,
                    height: 1.2,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::new(-145., 60., 245.),
        )
        .unwrap()
    }

    #[test]
    fn a_moved_camp_goes_back_to_the_floor_under_its_former_row() {
        // A flat floor at 59.7 under West Ronfaure's former camp rows.
        let floor = CollisionWorld::new([
            [
                [-600., 59.7, -100.],
                [100., 59.7, 500.],
                [100., 59.7, -100.],
            ],
            [
                [-600., 59.7, -100.],
                [-600., 59.7, 500.],
                [100., 59.7, 500.],
            ],
        ]);
        let row = world_core::camp_relocation::of_zone(100)
            .find(|r| r.id == 0x0106_4006)
            .unwrap();
        let other = 0x0106_4fff;
        let now = area(&[
            (row.id, Vec3::new(-243.67, 59.7, 307.36)),
            (other, Vec3::new(-300., 59.7, 300.)),
        ]);
        let before = former(&now, &floor).unwrap().unwrap();
        // The camp monster stands on the floor within 0.6 m of its hint.
        assert_eq!(
            before.actor(row.id).unwrap().home,
            Vec3::new(row.x, 59.7, row.z)
        );
        assert_eq!(before.actor(other), now.actor(other));
        assert_ne!(before.identity(), now.identity());
        assert_eq!(before.binding(), now.binding());
        // An area holding none of the moved monsters has no former version.
        assert!(
            former(&area(&[(other, Vec3::new(-300., 59.7, 300.))]), &floor)
                .unwrap()
                .is_none()
        );
        // No floor near the hint: refused rather than guessed.
        let low = CollisionWorld::new([
            [[-600., 10., -100.], [100., 10., 500.], [100., 10., -100.]],
            [[-600., 10., -100.], [-600., 10., 500.], [100., 10., 500.]],
        ]);
        assert!(former(&now, &low).is_err());
    }
}
