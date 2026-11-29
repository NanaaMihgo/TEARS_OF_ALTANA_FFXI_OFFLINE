//! Explicit offline additive population migration using cached terrain and exact definitions.
use std::{io::Read, path::Path};
#[path = "support/population_catalog.rs"]
mod population_catalog;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "adopt-rank-seven") {
        if args.len() != 5 {
            return Err("Usage: migrate_population adopt-rank-seven SAVE_DIRECTORY CHARACTER_NAME CATALOG CONNECTIONS. Close the game and complete the Stars services/population upgrades first.".into());
        }
        let catalog = Path::new(&args[3]);
        let parent = catalog.parent().ok_or("Catalog directory")?;
        for (name, expected) in world_core::nation_mission::rank_seven::PACK_MARKERS {
            let mut bytes = Vec::new();
            std::fs::File::open(parent.join(name))
                .map_err(|e| e.to_string())?
                .take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != expected.as_bytes() {
                return Err(format!("Unknown rank7 pack {name}; preserve saves"));
            }
        }
        world_core::nation_mission::rank_seven::validate_pack_definition()?;
        let areas = population_catalog::areas(catalog)?;
        if !world_core::nation_mission::rank_seven::available_in(&areas)? {
            return Err("Missing rank7 populations".into());
        }
        world_core::limit_break::stars::world::validate_pack(&areas)?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        let graph = world_host::connections::Graph::read(Path::new(&args[4]))?;
        graph.validate_royal_pack(&scenes)?;
        graph.validate_stars_pack(&scenes)?;
        graph.validate_rank_seven_pack(&scenes)?;
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        population_catalog::check(&old, &[catalog])?;
        let changed = store.adopt_rank_seven(old.revision(), &areas)?;
        println!(
            "PASS rank7 missions {}",
            if changed {
                "backed up and adopted across every visited area; no rewards or refills"
            } else {
                "already adopted; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-item-use") {
        if args.len() != 7 {
            return Err("Usage: migrate_population adopt-item-use SAVE_DIRECTORY CHARACTER_NAME CATALOG CONNECTIONS BEFORE_SHOP AFTER_SHOP. Close the game; complete Stars preview upgrade first.".into());
        }
        let catalog = Path::new(&args[3]);
        let parent = catalog.parent().ok_or("Catalog directory")?;
        for (name, expected) in [
            ("item-use.rules", world_core::item_use::SOURCE),
            ("item-use-supply.rules", world_core::item_use::SUPPLY_SOURCE),
            ("stars.rules", world_core::limit_break::stars::SOURCE),
            (
                "stars-world.rules",
                world_core::limit_break::stars::world::SOURCE,
            ),
            ("steal.rules", world_core::steal::SOURCE),
            ("maat.rules", world_core::maat::SOURCE),
            (
                "special-abilities.rules",
                world_core::special_abilities::SOURCE,
            ),
        ] {
            let mut bytes = Vec::new();
            std::fs::File::open(parent.join(name))
                .map_err(|e| e.to_string())?
                .take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != expected.as_bytes() {
                return Err(format!("Unknown item-use pack {name}; preserve saves"));
            }
        }
        let areas = population_catalog::areas(catalog)?;
        world_core::limit_break::stars::world::validate_pack(&areas)?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        let graph = world_host::connections::Graph::read(Path::new(&args[4]))?;
        graph.validate_stars_pack(&scenes)?;
        graph.validate_royal_pack(&scenes)?;
        let port = areas
            .iter()
            .find(|a| a.binding().area_ordinal == 232)
            .ok_or("Port supplies missing")?;
        let before = asset_cache::area_shop::read(Path::new(&args[5]), port)?;
        let after = asset_cache::area_shop::read(Path::new(&args[6]), port)?;
        item_supply(catalog, &after)?;
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        population_catalog::check(&old, &[catalog])?;
        let changed = store.adopt_item_use(old.revision(), &areas, &before, &after)?;
        println!(
            "PASS timed items {}",
            if changed {
                "backed up and adopted in every visited world; no grants or refills"
            } else {
                "already adopted; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-stars") {
        if args.len() != 5 {
            return Err("Usage: migrate_population adopt-stars SAVE_DIRECTORY CHARACTER_NAME CATALOG CONNECTIONS. Close the game and apply the Stars population upgrades first.".into());
        }
        let catalog = Path::new(&args[3]);
        let parent = catalog.parent().ok_or("Catalog directory")?;
        for (name, expected) in [
            (
                "special-abilities.rules",
                world_core::special_abilities::SOURCE,
            ),
            ("stars.rules", world_core::limit_break::stars::SOURCE),
            (
                "stars-world.rules",
                world_core::limit_break::stars::world::SOURCE,
            ),
            ("steal.rules", world_core::steal::SOURCE),
            ("maat.rules", world_core::maat::SOURCE),
        ] {
            let mut bytes = Vec::new();
            std::fs::File::open(parent.join(name))
                .map_err(|e| e.to_string())?
                .take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != expected.as_bytes() {
                return Err(format!("Unknown Stars content {name}; preserve saves"));
            }
        }
        let areas = population_catalog::areas(catalog)?;
        world_core::limit_break::stars::world::validate_pack(&areas)?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        let graph = world_host::connections::Graph::read(Path::new(&args[4]))?;
        graph.validate_royal_pack(&scenes)?;
        graph.validate_stars_pack(&scenes)?;
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        population_catalog::check(&old, &[catalog])?;
        let changed = store.adopt_stars(old.revision(), &areas)?;
        println!(
            "PASS Stars/Steal {}",
            if changed {
                "backed up and adopted across all visited areas; no progress/items/resources granted"
            } else {
                "already adopted; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-special-abilities") {
        if args.len() != 5 {
            return Err("Usage: migrate_population adopt-special-abilities SAVE_DIRECTORY CHARACTER_NAME CATALOG CONNECTIONS. Close the game first.".into());
        }
        let catalog = Path::new(&args[3]);
        let marker = catalog
            .parent()
            .ok_or("Catalog directory")?
            .join("special-abilities.rules");
        let mut bytes = Vec::new();
        std::fs::File::open(marker)
            .map_err(|e| e.to_string())?
            .take(world_core::special_abilities::SOURCE.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes != world_core::special_abilities::SOURCE.as_bytes() {
            return Err("Unknown special ability pack revision; preserve saves".into());
        }
        let areas = population_catalog::areas(catalog)?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        let graph = world_host::connections::Graph::read(Path::new(&args[4]))?;
        graph.validate_catalog(&scenes)?;
        graph.validate_royal_pack(&scenes)?;
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        population_catalog::check(&old, &[catalog])?;
        let changed = store.adopt_special(old.revision(), &areas)?;
        println!(
            "PASS special abilities {}",
            if changed {
                "backed up and applied; paid remainders retained"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-royal-missions") && args.len() == 5 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let areas = population_catalog::areas(Path::new(&args[3]))?;
        let graph = world_host::connections::Graph::read(Path::new(&args[4]))?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        graph.validate_catalog(&scenes)?;
        graph.validate_royal_pack(&scenes)?;
        let before = store.load()?.ok_or("No saved campaign journal")?;
        population_catalog::check(&before, &[Path::new(&args[3])])?;
        let changed = store.adopt_royal(before.revision(), &areas)?;
        println!(
            "PASS royal missions {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-royal-missions") {
        return Err("Usage: migrate_population adopt-royal-missions SAVE_DIRECTORY CHARACTER_NAME CATALOG CONNECTIONS. Complete the population upgrade and close the game first; failed validation leaves saves unchanged.".into());
    }
    if args.first().is_some_and(|s| s == "adopt-control-magic") && args.len() == 5 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let area = asset_cache::area::read(Path::new(&args[3]))?;
        let shop = asset_cache::area_shop::read(Path::new(&args[4]), &area)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_control(old.revision(), &area, &shop)?;
        println!(
            "PASS control magic {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-job-abilities") && args.len() == 3 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let previous = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_abilities(previous.revision())?;
        println!(
            "PASS job abilities {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-support-magic") && args.len() == 5 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let area = asset_cache::area::read(Path::new(&args[3]))?;
        if area.binding().scene != world_core::support_magic::MHAURA {
            return Err("Expected Mhaura support service".into());
        }
        let shop = asset_cache::area_shop::read(Path::new(&args[4]), &area)?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let old = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_support(old.revision(), &shop)?;
        println!(
            "PASS support magic {}",
            if changed {
                "backed up and adopted; no resources or spells granted"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-melee") && args.len() == 3 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let previous = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_melee(previous.revision())?;
        println!(
            "PASS melee progression {}",
            if changed {
                "backed up and applied; old counters preserved numerically"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-companion-magic") && args.len() == 3 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let previous = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_companion_magic(previous.revision())?;
        println!(
            "PASS companion magic {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-party-magic") && args.len() == 6 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let area = asset_cache::area::read(Path::new(&args[3]))?;
        let before = asset_cache::area_shop::read(Path::new(&args[4]), &area)?;
        let after = asset_cache::area_shop::read(Path::new(&args[5]), &area)?;
        if area.binding().area_ordinal != 232 || after.actor() != 17727504 {
            return Err("Unknown party magic service".into());
        }
        let previous = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_party_magic(previous.revision(), &before, &after)?;
        println!(
            "PASS party magic {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-magic75") && args.len() == 5 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let area = asset_cache::area::read(Path::new(&args[3]))?;
        let shop = asset_cache::area_shop::read(Path::new(&args[4]), &area)?;
        if area.binding().area_ordinal != 232 || shop.actor() != 17727504 {
            return Err("Unknown offline magic service".into());
        }
        let previous = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_magic(previous.revision(), &shop)?;
        println!(
            "PASS magic75 expansion {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "adopt-equipment") && args.len() == 6 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let area = asset_cache::area::read(Path::new(&args[3]))?;
        let before = asset_cache::area_shop::read(Path::new(&args[4]), &area)?;
        let after = asset_cache::area_shop::read(Path::new(&args[5]), &area)?;
        if after != before.with_armor(&area)? || area.binding().area_ordinal != 230 {
            return Err("Unknown equipment service definitions".into());
        }
        let journal = store.load()?.ok_or("No saved campaign journal")?;
        let changed = store.adopt_equipment(journal.revision(), &before, &after)?;
        println!(
            "PASS equipment upgrade {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "expand-inventory") && args.len() == 3 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let journal = store.load()?.ok_or("No saved character journal")?;
        let changed = store.expand_inventory(journal.revision())?;
        println!(
            "PASS campaign bag: 30 slots; capacity migration {}",
            if changed {
                "backed up and applied"
            } else {
                "already applied; unchanged"
            }
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "check-populations") && args.len() == 5 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let journal = store.load()?.ok_or("No saved character journal")?;
        population_catalog::check(&journal, &[Path::new(&args[3]), Path::new(&args[4])])?;
        println!(
            "PASS all {} saved populations match predecessor/current catalogs; read-only",
            journal.world_count()
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "inspect-world") && args.len() == 4 {
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let journal = store.load()?.ok_or("No saved character journal")?;
        let scene = u64::from_str_radix(&args[3], 16).map_err(|e| e.to_string())?;
        if let Some(id) = journal.population_identity(scene) {
            println!("{id:016x}");
        } else {
            println!("unvisited");
        }
        return Ok(());
    }
    let rank_seven = args.first().is_some_and(|s| s == "add-rank-seven");
    let crests = args.first().is_some_and(|s| s == "add-crests");
    let stars = args.first().is_some_and(|s| s == "add-stars");
    let guardians = args.first().is_some_and(|s| s == "add-mountains");
    let landscape = args.first().is_some_and(|s| s == "correct-landscape");
    let expansion = args.first().is_some_and(|s| s == "add-encounters");
    if !matches!(
        args.first().map(String::as_str),
        Some(
            "add-npcs"
                | "add-encounters"
                | "add-mountains"
                | "add-crests"
                | "add-stars"
                | "add-rank-seven"
                | "correct-landscape"
        )
    ) || args.len() != if expansion { 11 } else { 9 }
    {
        return Err("Usage: migrate_population add-npcs SAVE_DIRECTORY CHARACTER_NAME BUNDLE BEFORE_AREA AFTER_AREA BEFORE_OBJECTIVE_OR_- BEFORE_LOOT_OR_- BEFORE_SHOP_OR_-. add-mountains, add-crests, add-stars and add-rank-seven use the same nine arguments for source-bound quest guardians. For add-encounters append AFTER_LOOT AFTER_SHOP_OR_-. correct-landscape uses the same nine arguments as add-npcs, with the corrected bundle. Close the game first.".into());
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[3]))?;
    let before = asset_cache::area::read(Path::new(&args[4]))?;
    let after = asset_cache::area::read(Path::new(&args[5]))?;
    if bundle.zone
        != if landscape {
            after.binding().scene
        } else {
            before.binding().scene
        }
    {
        return Err("Migration terrain identity differs.".into());
    }
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let read = |index: usize, bound: usize| -> Result<Option<Vec<u8>>, String> {
        if args[index] == "-" {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&args[index])
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > bound {
            return Err("Predecessor definition exceeds bounds.".into());
        }
        Ok(Some(bytes))
    };
    let objective = read(6, world_core::area_objective::MAX_BYTES)?
        .map(|b| world_core::area_objective::Definition::decode(&b, &before))
        .transpose()?;
    let loot = read(7, world_core::area_loot::MAX_BYTES)?
        .map(|b| world_core::area_loot::Definition::decode(&b, &before))
        .transpose()?;
    let shop = read(8, world_core::area_shop::MAX_BYTES)?
        .map(|b| world_core::area_shop::Definition::decode(&b, &before))
        .transpose()?;
    let after_loot = if expansion {
        read(9, world_core::area_loot::MAX_BYTES)?
            .map(|b| world_core::area_loot::Definition::decode(&b, &after))
            .transpose()?
    } else {
        None
    };
    let after_shop = if expansion {
        read(10, world_core::area_shop::MAX_BYTES)?
            .map(|b| world_core::area_shop::Definition::decode(&b, &after))
            .transpose()?
    } else {
        None
    };
    let expansion = if rank_seven {
        Some(world_host::population_migration::Expansion::RankSeven)
    } else if stars {
        Some(world_host::population_migration::Expansion::Stars)
    } else if crests {
        Some(world_host::population_migration::Expansion::CrestGuardians)
    } else if guardians {
        Some(world_host::population_migration::Expansion::MountainGuardians)
    } else if expansion {
        Some(world_host::population_migration::Expansion::Loot {
            loot: after_loot
                .as_ref()
                .ok_or("Expanded encounters require a loot definition.")?,
            shop: after_shop.as_ref(),
        })
    } else {
        None
    };
    if landscape {
        let change = world_host::landscape_migration::Change {
            before: &before,
            after: &after,
            collision: &world,
            objective: objective.as_ref(),
            loot: loot.as_ref(),
            shop: shop.as_ref(),
        };
        change.validate()?;
        let profile = world_host::identity::Profile::new(args[2].clone())?;
        let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
        let previous = store.load()?.ok_or("No saved character journal.")?;
        let changed = store.migrate_landscape(previous.revision(), &change)?;
        println!("{}: {}. Earned progress and enemy respawn timers retained; affected player/NPC poses relocate to the supported corrected entry/homes.", if changed { "Corrected landscape with exact original backup" } else { "Already corrected or area not visited" }, store.path().display());
        return Ok(());
    }
    let change = world_host::population_migration::Change {
        expansion,
        before: &before,
        after: &after,
        collision: &world,
        objective: objective.as_ref(),
        loot: loot.as_ref(),
        shop: shop.as_ref(),
    };
    change.validate()?;
    let profile = world_host::identity::Profile::new(args[2].clone())?;
    let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
    let previous = store.load()?.ok_or("No saved character journal.")?;
    let changed = store.migrate_population(previous.revision(), &change)?;
    println!(
        "{}: {}. Existing actors, EXP, items, HP/MP, objectives, respawns and positions preserved.",
        if changed {
            "Migrated population with original-journal backup"
        } else {
            "Population already current or area not yet visited"
        },
        store.path().display()
    );
    Ok(())
}

/// Acquisition must be present in the catalog being adopted, not merely in an
/// unrelated shop file passed to the migration tool.
fn item_supply(catalog: &Path, after: &world_core::area_shop::Definition) -> Result<(), String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded population catalog".into());
    }
    let parent = catalog.parent().unwrap_or(Path::new("."));
    let mut suppliers = 0;
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if !(5..=8).contains(&f.len()) {
            return Err("Invalid population catalog row".into());
        }
        if let Some(path) = f.get(6).filter(|p| **p != "-") {
            let area = asset_cache::area::read(&parent.join(f[2]))?;
            let shop = asset_cache::area_shop::read(&parent.join(path), &area)?;
            if shop.actor() == world_core::item_use::SUPPLIER {
                world_core::item_use::validate_supply(&shop)?;
                if world_core::area_shop::Binding::new(&shop)
                    != world_core::area_shop::Binding::new(after)
                {
                    return Err("Timed item migration shop differs from its catalog".into());
                }
                suppliers += 1;
            }
        }
    }
    if suppliers != 1 {
        return Err("Timed items require exactly one reachable supplier".into());
    }
    Ok(())
}
