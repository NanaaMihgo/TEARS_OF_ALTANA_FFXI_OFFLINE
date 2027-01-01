//! Additive Zilart mission stage. Reads the 91-area Zilart population stage
//! (26R `zilart-working-r2`), never changes it, and writes a NEW catalog
//! directory in which each of the six later Zilart zones also carries its
//! authored mission interactables (`world_core::zilart_zones::interactables`):
//! exact owned name-table identities (Drop Gate, Shimmering Circles, Pedestal
//! of Light, Moongate, Cermet Grate, Esha'ntarl, Aldo, Zeid, Ru'Avitau Gate,
//! Pincerstone, Celestial Gate) placed on collision-supported ground, with
//! the same temporary book-marker presentation as Norg's residents. The 26R
//! hostiles, their creature caches, the 85 predecessor rows and the
//! connections are carried over unchanged. Every `zilart_missions` speaker
//! must then exist as an interactable in its scene. Never opens profiles.
//! FFXI_DATA_DIR is read only for the owned zone DAT identities and the
//! NPC/area name tables.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{
    area::Role,
    collision::CollisionWorld,
    zilart_zones::{self, Passage, ZONES},
};

const AREAS: usize = 91;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";
const NOTE: &str = "ZILART-STAGING.txt";

fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
}
/// Actor homes need their whole 0.3m footprint on the stated floor.
fn feet(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        .ok_or(format!("Missing stated floor {expected:?}"))?;
    let p = expected.with_y(g.height);
    if (g.height - expected.y).abs() > 0.6 || !w.can_stand(p, 0.3) {
        return Err(format!("Wrong floor/body {expected:?} -> {p:?}"));
    }
    Ok(p)
}
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err(
            "bake_zilart_missions ZILART_R2_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out {
        return Err("The predecessor stage stays unchanged".into());
    }
    world_core::zilart_missions::validate_definition()?;

    // 1. Owned name tables.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned metadata slot")?;
        let p = formats::ftable::FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        let mut b = Vec::new();
        std::fs::File::open(p)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned metadata exceeds bound".into());
        }
        Ok(b)
    };
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;

    // 2. Predecessor 91-area catalog: 85 rows kept verbatim, six Zilart rows
    // that must be the 26R ones in the predecessor stage.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut zilart_rows = BTreeMap::new();
    for line in std::fs::read_to_string(base.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let f = line.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        let area = area::read(Path::new(f[2]))?;
        let ordinal = area.binding().area_ordinal;
        if let Some(zone) = zilart_zones::zone(ordinal) {
            let hostiles = zilart_zones::hostiles(ordinal);
            let creatures_ok = if hostiles.is_empty() {
                f[7] == "-"
            } else {
                Path::new(f[7]).parent() == Some(base.as_path())
            };
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..7] != ["-", "-"]
                || !creatures_ok
                || area.actors().len() != hostiles.len()
            {
                return Err(format!("{} predecessor row is not the 26R one", zone.name));
            }
            zilart_zones::validate_population(&area)?;
            zilart_rows.insert(ordinal, (rows.len(), f[7].to_owned()));
            rows.push(String::new());
        } else {
            populations.push(area);
            rows.push(line.to_owned());
        }
    }
    if populations.len() + zilart_rows.len() != AREAS || zilart_rows.len() != ZONES.len() {
        return Err(format!(
            "Expected the {AREAS}-area Zilart working catalog, found {}",
            populations.len() + zilart_rows.len()
        ));
    }

    // 3. Each zone: same verified landscape; 26R hostiles unchanged; mission
    // interactables on supported ground, clear of routes and other actors.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    for zone in ZONES {
        let raw = base.join(format!("{}.bin", zone.stem));
        let b = ExplorationBundle::read(&raw)?;
        let expected = world_core::landscapes::VERIFIED
            .iter()
            .find(|v| v.area == zone.area)
            .ok_or("Missing verified Zilart landscape")?;
        let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
        if b.zone != expected.scene
            || b.zone != zone.scene
            || b.zone != world_host::save::zone_identity(&owned)
        {
            return Err(format!("{} landscape/source differs", zone.name));
        }
        let w = collision(&b);
        let previous = area::read(&base.join(format!("{}.area", zone.stem)))?;
        let entities = read(
            zone.entity_slot() as usize,
            formats::entity_names::MAX_BYTES,
        )?;
        let hostiles = zilart_zones::hostiles(zone.area);
        let mission = zilart_zones::interactables(zone.area);
        let mut placements = hostiles
            .iter()
            .map(|h| {
                let a = previous.actor(h.id).ok_or("26R hostile is absent")?;
                Ok(Placement {
                    id: h.id,
                    home: a.home,
                    radius: a.radius,
                    height: a.height,
                    role: Role::Hostile,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        for i in mission {
            let home = feet(&w, i.home)?;
            if home.distance(zone.spawn) < 3.
                || placements
                    .iter()
                    .any(|p| p.home.distance(home) < if p.role == Role::Hostile { 8. } else { 4. })
            {
                return Err(format!(
                    "{} interactable {:#010x} crowds an actor or the spawn",
                    zone.name, i.id
                ));
            }
            for passage in Passage::touching(zone.scene) {
                let e = passage.exit();
                let near_arrival =
                    passage.destination_scene() == zone.scene && e.arrival.distance(home) < 3.;
                let near_exit = passage.source_scene() == zone.scene && {
                    let (along, across) = match e.axis {
                        world_core::norg::Axis::X => (home.x, home.z),
                        world_core::norg::Axis::Z => (home.z, home.x),
                    };
                    (along - e.plane).abs() < 4.
                        && across > e.lateral[0] - 4.
                        && across < e.lateral[1] + 4.
                };
                if near_arrival || near_exit {
                    return Err(format!(
                        "{} interactable {:#010x} crowds passage {passage:?}",
                        zone.name, i.id
                    ));
                }
            }
            placements.push(Placement {
                id: i.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            });
        }
        let spawn = feet(&w, zone.spawn)?;
        let area = area::convert_with_spawn(
            SourceBinding {
                scene: b.zone,
                area_ordinal: zone.area,
                entity_slot: zone.entity_slot(),
            },
            &entities,
            &names,
            &placements,
            &w,
            Some(spawn),
        )?;
        area::verify_sources(&area, &entities, &names)?;
        area.validate_scene(b.zone, &w)?;
        world_core::landscapes::validate(&area)?;
        world_core::enemies::builtin()?.validate_area(&area)?;
        world_core::battle_group::builtin()?.validate_area(&area)?;
        zilart_zones::validate_population(&area)?;
        if area.binding() != previous.binding() || area.spawn() != previous.spawn() {
            return Err(format!("{} binding or spawn changed", zone.name));
        }
        for h in hostiles {
            if area.actor(h.id) != previous.actor(h.id) {
                return Err(format!("{} 26R hostile changed", zone.name));
            }
        }
        let previous_visual =
            area_presentation::read(&base.join(format!("{}.presentation", zone.stem)), &previous)?;
        let visual = area_presentation::Definition::new(
            &area,
            0,
            hostiles
                .iter()
                .map(|h| Binding {
                    id: h.id,
                    kind: Kind::RegisteredCreature,
                    model: h.model,
                    scale: 1.,
                    yaw: 0.,
                })
                .chain(mission.iter().map(|i| Binding {
                    id: i.id,
                    kind: Kind::AuthoredBook,
                    model: 0,
                    scale: 1.,
                    yaw: 0.,
                }))
                .collect(),
        )?;
        for h in hostiles {
            if visual.binding(h.id) != previous_visual.binding(h.id) {
                return Err(format!("{} 26R hostile presentation changed", zone.name));
            }
        }
        let (row, creatures) = &zilart_rows[&zone.area];
        if creatures == "-" {
            visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
        } else {
            let registry = asset_cache::creature_registry::Registry::read(Path::new(creatures))?;
            visual.validate_registry(&area, b.creature.as_ref(), Some(&b.character), &registry)?;
        }
        let area_path = out.join(format!("{}.area", zone.stem));
        let presentation = out.join(format!("{}.presentation", zone.stem));
        let bin = out.join(format!("{}.bin", zone.stem));
        area::write(&area_path, &area)?;
        if area::read(&area_path)? != area {
            return Err(format!("Published {} area differs", zone.name));
        }
        area_presentation::write(&presentation, &visual)?;
        if area_presentation::read(&presentation, &area)? != visual {
            return Err(format!("Published {} presentation differs", zone.name));
        }
        std::fs::hard_link(&raw, &bin).map_err(|e| e.to_string())?;
        let creatures = if creatures == "-" {
            "-".to_owned()
        } else {
            // The registry refers to models/<name>.creature next to itself.
            let path = out.join(format!("{}.creatures", zone.stem));
            std::fs::copy(creatures, &path).map_err(|e| e.to_string())?;
            path.display().to_string()
        };
        rows[*row] = format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            zone.name,
            bin.display(),
            area_path.display(),
            presentation.display()
        );
        for i in mission {
            let a = area.actor(i.id).ok_or("Published interactable")?;
            println!(
                "PASS {} interactable {:#010x} row{} {:?} at {:?}",
                zone.name,
                i.id,
                a.source_row,
                a.name,
                a.home.to_array()
            );
        }
        println!(
            "PASS {} ({}) scene {:016x}: {} hostiles kept, {} mission interactables",
            zone.name,
            zone.area,
            b.zone,
            hostiles.len(),
            mission.len()
        );
        populations.push(area);
    }

    // 4. Every mission speaker is an interactable in its scene.
    for s in world_core::zilart_missions::STAGES {
        // The teleporter pad is no placed object: the engine stands one there.
        if s.actor == world_core::zilart_missions::DELKFUTT_PAD {
            continue;
        }
        if !populations.iter().any(|a| {
            a.binding().scene == s.scene
                && a.actor(s.actor)
                    .is_some_and(|a| a.role == Role::Interactable)
        }) {
            return Err(format!(
                "Zilart step {} speaker {:#010x} is not in the catalog",
                s.step, s.actor
            ));
        }
    }

    // 5. Rules markers, route catalogs, creature caches and Puppetmaster
    // caches carried over.
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        let zone_file = ZONES.iter().any(|z| {
            ["bin", "area", "presentation", "creatures"]
                .map(|x| format!("{}.{x}", z.stem))
                .contains(&name)
        });
        if zone_file || name == CATALOG || name == NOTE {
            continue;
        }
        if p.is_dir() {
            if name != "puppetmaster" && name != "models" {
                return Err(format!("Unexpected predecessor directory {name}"));
            }
            std::fs::create_dir(out.join(&name)).map_err(|e| e.to_string())?;
            for f in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                let q = f.map_err(|e| e.to_string())?.path();
                std::fs::hard_link(&q, out.join(&name).join(q.file_name().ok_or("Name")?))
                    .map_err(|e| e.to_string())?;
            }
        } else {
            std::fs::copy(&p, out.join(&name)).map_err(|e| e.to_string())?;
        }
        carried += 1;
    }
    for zone in ZONES {
        let path = out.join(format!("{}.creatures", zone.stem));
        if path.is_file() {
            asset_cache::creature_registry::Registry::read(&path)?;
        }
    }
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }
    let connections = std::fs::read_to_string(out.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if connections != std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())? {
        return Err("Connections changed".into());
    }
    for copy in ["rank-ten.connections", "jungle.connections"] {
        if std::fs::read_to_string(out.join(copy)).map_err(|e| e.to_string())? != connections {
            return Err(format!("{copy} differs from the Zilart connections"));
        }
    }
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?
        .with_kazham_services(&populations)?;
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_norg_passage(&scenes)?;
    graph.validate_zilart_passages(&scenes)?;
    if !graph
        .inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?
        .is_empty()
    {
        return Err("Catalog area lacks outward/return access".into());
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Zilart mission stage, not a published release.\nPredecessor stage: {}\nAll 85 earlier rows, the 26R hostiles and their creature caches, and the connections are unchanged. Each of the six later Zilart zones adds the authored mission interactables of world_core::zilart_zones::interactables: exact owned name-table identities and names with authored placements on collision-supported ground (not retail positions) and temporary book-marker presentation. They speak the remaining Rise of the Zilart stages or open their battlefields (world_core::zilart_missions); battlefield wins are authored outcomes, not simulated fights. No profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart mission stage {}: {} areas / {} walking edges / {carried} carried entries / {} mission speakers. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        world_core::zilart_missions::STAGES.len()
    );
    Ok(())
}
