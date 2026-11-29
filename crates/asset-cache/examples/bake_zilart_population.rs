//! Additive Zilart population stage (26R). Reads the 91-area spawn-only
//! Zilart stage (26Q `zilart-working-r1`), never changes it, and writes a NEW
//! catalog directory in which Den of Rancor, Ro'Maeve and Ru'Aun Gardens carry
//! their small authored hostile sets (`world_core::zilart_zones::hostiles`)
//! and Chamber of Oracles, Hall of the Gods and The Celestial Nexus stay
//! spawn-only (battlefield/story zones). Every hostile is an exact owned
//! name-table identity, bound to `zilart-enemies.txt`, placed on
//! collision-supported ground and presented by an already cached owned family
//! rig (Tonberry, Doll, Bat, Greater Bird) copied into the new stage. The 85
//! predecessor rows and the connections are carried over unchanged. Never
//! opens profiles. FFXI_DATA_DIR is read only for the owned zone DAT
//! identities and the NPC/area name tables.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
    creature::Creature,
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
/// Reused creature caches, in argument order, with their stage file names.
const MODELS: [(u64, &str); 4] = [
    (zilart_zones::TONBERRY_MODEL, "tonberry"),
    (zilart_zones::DOLL_MODEL, "doll"),
    (zilart_zones::BAT_MODEL, "bat"),
    (zilart_zones::BIRD_MODEL, "greater-bird"),
];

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
    if args.len() != 2 + MODELS.len() {
        return Err("bake_zilart_population ZILART_R1_STAGE TONBERRY.creature DOLL.creature BAT.creature GREATER_BIRD.creature NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let out = Path::new(&args[1 + MODELS.len()]);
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

    // 1. Reused owned creature caches, identity-checked.
    let mut models = Vec::new();
    for ((identity, name), path) in MODELS.iter().zip(&args[1..1 + MODELS.len()]) {
        let path = canonical(path)?;
        let found = Creature::read(&path)?.identity()?;
        if found != *identity {
            return Err(format!(
                "{name} cache identity {found:016x} != {identity:016x}"
            ));
        }
        models.push((*identity, *name, path));
    }

    // 2. Owned name tables.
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

    // 3. Predecessor 91-area catalog: 85 rows kept verbatim, six Zilart rows
    // that must point into the predecessor stage.
    let catalog = base.join(CATALOG);
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut zilart_rows = BTreeMap::new();
    for line in std::fs::read_to_string(&catalog)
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
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..] != ["-", "-", "-"]
                || !area.actors().is_empty()
            {
                return Err(format!("{} predecessor row is not the 26Q one", zone.name));
            }
            zilart_rows.insert(ordinal, rows.len());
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

    // 4. Each zone: same verified landscape; authored hostiles on supported
    // ground; owned identities; enemy binding; registered family rigs.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    let mut used_models = BTreeMap::new();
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
        let entities = read(
            zone.entity_slot() as usize,
            formats::entity_names::MAX_BYTES,
        )?;
        let hostiles = zilart_zones::hostiles(zone.area);
        let placements = hostiles
            .iter()
            .map(|h| {
                Ok(Placement {
                    id: h.id,
                    home: feet(&w, h.home)?,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (i, p) in placements.iter().enumerate() {
            if placements[..i].iter().any(|q| q.home.distance(p.home) < 4.) {
                return Err(format!("{} hostiles crowd each other", zone.name));
            }
            for passage in Passage::touching(zone.scene) {
                let e = passage.exit();
                let near_arrival =
                    passage.destination_scene() == zone.scene && e.arrival.distance(p.home) < 12.;
                let near_exit = passage.source_scene() == zone.scene && {
                    let (along, across) = match e.axis {
                        world_core::norg::Axis::X => (p.home.x, p.home.z),
                        world_core::norg::Axis::Z => (p.home.z, p.home.x),
                    };
                    (along - e.plane).abs() < 8.
                        && across > e.lateral[0] - 8.
                        && across < e.lateral[1] + 8.
                };
                if near_arrival || near_exit {
                    return Err(format!(
                        "{} hostile {:#010x} crowds passage {passage:?}",
                        zone.name, p.id
                    ));
                }
            }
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
        if hostiles.is_empty() && area != area::read(&base.join(format!("{}.area", zone.stem)))? {
            return Err(format!("{} spawn-only population changed", zone.name));
        }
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
                .collect(),
        )?;
        let area_path = out.join(format!("{}.area", zone.stem));
        let presentation = out.join(format!("{}.presentation", zone.stem));
        let bin = out.join(format!("{}.bin", zone.stem));
        let mut creatures = "-".to_owned();
        if hostiles.is_empty() {
            visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
        } else {
            let mut registry = BTreeMap::new();
            for h in hostiles {
                let (identity, name, source) = models
                    .iter()
                    .find(|m| m.0 == h.model)
                    .ok_or("Hostile model is not a reused cache")?;
                registry.insert(*identity, format!("models/{name}.creature"));
                used_models.insert(*identity, (*name, source.clone()));
            }
            for (identity, (name, source)) in &used_models {
                let target = out.join(format!("models/{name}.creature"));
                if !target.exists() {
                    std::fs::copy(source, &target).map_err(|e| e.to_string())?;
                    if Creature::read(&target)?.identity()? != *identity {
                        return Err(format!("Copied {name} cache differs"));
                    }
                }
            }
            let path = out.join(format!("{}.creatures", zone.stem));
            std::fs::write(
                &path,
                registry
                    .iter()
                    .fold("FFXI_CREATURES_V1\n".to_owned(), |s, (id, file)| {
                        s + format!("{id:016x}\t{file}\n").as_str()
                    }),
            )
            .map_err(|e| e.to_string())?;
            let registry = asset_cache::creature_registry::Registry::read(&path)?;
            visual.validate_registry(&area, b.creature.as_ref(), Some(&b.character), &registry)?;
            creatures = path.display().to_string();
        }
        area::write(&area_path, &area)?;
        if area::read(&area_path)? != area {
            return Err(format!("Published {} area differs", zone.name));
        }
        area_presentation::write(&presentation, &visual)?;
        if area_presentation::read(&presentation, &area)? != visual {
            return Err(format!("Published {} presentation differs", zone.name));
        }
        std::fs::hard_link(&raw, &bin).map_err(|e| e.to_string())?;
        rows[zilart_rows[&zone.area]] = format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            zone.name,
            bin.display(),
            area_path.display(),
            presentation.display()
        );
        for h in hostiles {
            let a = area.actor(h.id).ok_or("Published hostile")?;
            println!(
                "PASS {} hostile {:#010x} {:?} enemy {} model {:016x} at {:?}",
                zone.name,
                h.id,
                a.name,
                h.enemy,
                h.model,
                a.home.to_array()
            );
        }
        println!(
            "PASS {} ({}) scene {:016x}: {} authored hostiles",
            zone.name,
            zone.area,
            b.zone,
            hostiles.len()
        );
        populations.push(area);
    }

    // 5. Rules markers, route catalogs and Puppetmaster caches carried over.
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        let zone_file = ZONES.iter().any(|z| {
            ["bin", "area", "presentation"]
                .map(|x| format!("{}.{x}", z.stem))
                .contains(&name)
        });
        if zone_file || name == CATALOG || name == "ZILART-STAGING.txt" {
            continue;
        }
        if p.is_dir() {
            if name != "puppetmaster" {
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
    std::fs::write(out.join("ZILART-STAGING.txt"), format!("Private Zilart population stage, not a published release.\nPredecessor stage: {}\nAll 85 earlier rows and the connections are unchanged. Den of Rancor, Ro'Maeve and Ru'Aun Gardens carry the authored hostiles of world_core::zilart_zones::hostiles: exact owned name-table identities bound to zilart-enemies.txt, with authored placements, levels (60-75), stats and rewards (not retail). Presentation reuses cached owned family rigs (Tonberry, Doll, Bat; Flamingo uses the Greater Bird rig as an authored proxy). Chamber of Oracles, Hall of the Gods and The Celestial Nexus are battlefield/story zones and stay spawn-only. No profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart population stage {}: {} areas / {} walking edges / {carried} carried files / {} reused creature caches. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        used_models.len()
    );
    Ok(())
}
