//! Additive Zilart field stage. Reads the 91-area battlefield stage (26U
//! `zilart-working-r4`), never changes it, and writes a NEW catalog directory
//! in which Ro'Maeve also carries its authored later field hostiles
//! (`world_core::zilart_zones::later_hostiles`): the zone's two owned
//! "Nightmare Vase" name-table identities, bound to `zilart-enemies.txt`,
//! placed on collision-supported ground and presented by the owned Vase rig
//! (monster model 412, `ROM/5/56.DAT`), converted here by the owned
//! creature-cache path straight into the new stage's `models/vase.creature`.
//! Every other file of the predecessor stage (all other zone files, earlier
//! actors, bindings, creature caches, the 85 predecessor rows, rules and
//! connections) is carried over byte for byte; only the six Zilart catalog
//! rows are re-pointed at the new directory. Never opens profiles.
//! FFXI_DATA_DIR is read only for the owned zone DAT identities, the
//! NPC/area name tables and the Vase rig.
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
    zilart_zones::{self, Passage, VASE_MODEL, ZONES},
};

const AREAS: usize = 91;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";
const NOTE: &str = "ZILART-STAGING.txt";
/// Owned Vase/Magic-Pot rig: monster model 412 (file id 1712).
const VASE_DAT: &str = "ROM/5/56.DAT";
const VASE_FILE: &str = "models/vase.creature";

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
/// Actor homes need their whole 0.3m footprint on the stated, level floor.
fn feet(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        .ok_or(format!("Missing stated floor {expected:?}"))?;
    let p = expected.with_y(g.height);
    let level = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
        .iter()
        .all(|d| {
            w.ground(
                {
                    let q = p + *d * 0.3;
                    Vec2::new(q.x, q.z)
                },
                p.y + 0.1,
            )
            .is_some_and(|hit| (hit.height - p.y).abs() <= 0.1)
        });
    if (g.height - expected.y).abs() > 0.6 || !w.can_stand(p, 0.3) || !level {
        return Err(format!("Wrong floor/body {expected:?} -> {p:?}"));
    }
    Ok(p)
}
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err(
            "bake_zilart_vases ZILART_R4_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into(),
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

    // 1. Owned Vase rig, identity-checked before anything is written.
    let vase =
        Creature::load_owned_candidate(&root, Path::new(VASE_DAT)).map_err(|e| e.to_string())?;
    if vase.identity()? != VASE_MODEL {
        return Err(format!(
            "Vase rig identity {:016x} != {VASE_MODEL:016x}",
            vase.identity()?
        ));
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

    // 3. Predecessor 91-area catalog: 85 rows kept verbatim; six Zilart rows
    // that must be the full 26U rows (hostiles, interactables, opponents).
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
            let all = zilart_zones::hostiles(ordinal)
                .iter()
                .chain(zilart_zones::battlefield_foes(ordinal))
                .map(|h| h.id)
                .chain(zilart_zones::interactables(ordinal).iter().map(|i| i.id))
                .collect::<Vec<_>>();
            let creatures_ok = f[7] == "-" || Path::new(f[7]).parent() == Some(base.as_path());
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..7] != ["-", "-"]
                || !creatures_ok
                || area.actors().len() != all.len()
                || all.iter().any(|id| area.actor(*id).is_none())
            {
                return Err(format!("{} predecessor row is not the 26U one", zone.name));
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

    // 4. Each zone. Zones without later hostiles are carried byte for byte;
    // Ro'Maeve gains its Nightmare Vases on supported ground, clear of the
    // spawn, arrivals, exits and every earlier actor.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut added = 0;
    for zone in ZONES {
        let raw = base.join(format!("{}.bin", zone.stem));
        let area_path = out.join(format!("{}.area", zone.stem));
        let presentation = out.join(format!("{}.presentation", zone.stem));
        let bin = out.join(format!("{}.bin", zone.stem));
        let previous_path = base.join(format!("{}.area", zone.stem));
        let previous_visual_path = base.join(format!("{}.presentation", zone.stem));
        let (row, creatures) = &zilart_rows[&zone.area];
        let later = zilart_zones::later_hostiles(zone.area);
        std::fs::hard_link(&raw, &bin).map_err(|e| e.to_string())?;
        let creatures = if creatures == "-" && later.is_empty() {
            "-".to_owned()
        } else {
            out.join(format!("{}.creatures", zone.stem))
                .display()
                .to_string()
        };
        if later.is_empty() {
            for (from, to) in [
                (&previous_path, &area_path),
                (&previous_visual_path, &presentation),
            ] {
                std::fs::copy(from, to).map_err(|e| e.to_string())?;
            }
            if creatures != "-" {
                std::fs::copy(base.join(format!("{}.creatures", zone.stem)), &creatures)
                    .map_err(|e| e.to_string())?;
            }
            let area = area::read(&area_path)?;
            zilart_zones::validate_population(&area)?;
            area_presentation::read(&presentation, &area)?;
            println!(
                "PASS {} ({}) carried unchanged: {} actors",
                zone.name,
                zone.area,
                area.actors().len()
            );
            populations.push(area);
        } else {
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
            let previous = area::read(&previous_path)?;
            let previous_visual = area_presentation::read(&previous_visual_path, &previous)?;
            let entities = read(
                zone.entity_slot() as usize,
                formats::entity_names::MAX_BYTES,
            )?;
            let mut placements = previous
                .actors()
                .iter()
                .map(|a| Placement {
                    id: a.id,
                    home: a.home,
                    radius: a.radius,
                    height: a.height,
                    role: a.role,
                })
                .collect::<Vec<_>>();
            for h in later {
                let home = feet(&w, h.home)?;
                if home.distance(zone.spawn) < 15.
                    || placements.iter().any(|p| p.home.distance(home) < 8.)
                {
                    return Err(format!(
                        "{} hostile {:#010x} crowds an actor or the spawn",
                        zone.name, h.id
                    ));
                }
                for passage in Passage::touching(zone.scene) {
                    let e = passage.exit();
                    let near_arrival =
                        passage.destination_scene() == zone.scene && e.arrival.distance(home) < 12.;
                    let near_exit = passage.source_scene() == zone.scene && {
                        let (along, across) = match e.axis {
                            world_core::norg::Axis::X => (home.x, home.z),
                            world_core::norg::Axis::Z => (home.z, home.x),
                        };
                        (along - e.plane).abs() < 8.
                            && across > e.lateral[0] - 8.
                            && across < e.lateral[1] + 8.
                    };
                    if near_arrival || near_exit {
                        return Err(format!(
                            "{} hostile {:#010x} crowds passage {passage:?}",
                            zone.name, h.id
                        ));
                    }
                }
                placements.push(Placement {
                    id: h.id,
                    home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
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
            for a in previous.actors() {
                if area.actor(a.id) != Some(a) {
                    return Err(format!(
                        "{} earlier actor {:#010x} changed",
                        zone.name, a.id
                    ));
                }
            }
            let mut bindings = previous_visual.bindings().to_vec();
            bindings.extend(later.iter().map(|h| Binding {
                id: h.id,
                kind: Kind::RegisteredCreature,
                model: h.model,
                scale: 1.,
                yaw: 0.,
            }));
            let visual = area_presentation::Definition::new_with_hume(
                &area,
                previous_visual.bat(),
                previous_visual.hume(),
                bindings,
            )?;
            for binding in previous_visual.bindings() {
                if visual.binding(binding.id) != Some(*binding) {
                    return Err(format!("{} earlier presentation changed", zone.name));
                }
            }
            // The zone's earlier registry rows plus the Vase rig.
            let mut registry =
                std::fs::read_to_string(base.join(format!("{}.creatures", zone.stem)))
                    .map_err(|e| e.to_string())?;
            if later.iter().any(|h| h.model != VASE_MODEL) {
                return Err("Later hostile model is not the Vase rig".into());
            }
            registry += &format!("{VASE_MODEL:016x}\t{VASE_FILE}\n");
            std::fs::write(&creatures, registry).map_err(|e| e.to_string())?;
            area::write(&area_path, &area)?;
            if area::read(&area_path)? != area {
                return Err(format!("Published {} area differs", zone.name));
            }
            area_presentation::write(&presentation, &visual)?;
            if area_presentation::read(&presentation, &area)? != visual {
                return Err(format!("Published {} presentation differs", zone.name));
            }
            // Registry validation needs the Vase cache; it is written below
            // with the carried models, then the registry is checked there.
            for h in later {
                let a = area.actor(h.id).ok_or("Published hostile")?;
                let def = world_core::enemies::builtin()?.actor(h.id)?;
                println!(
                    "PASS {} hostile {:#010x} row{} {:?} enemy {} level{} hp{} exp{} gil{} model {:016x} at {:?}",
                    zone.name,
                    h.id,
                    a.source_row,
                    a.name,
                    def.reference.id,
                    def.level,
                    def.hp,
                    def.base_exp,
                    def.gil,
                    h.model,
                    a.home.to_array()
                );
            }
            println!(
                "PASS {} ({}) scene {:016x}: {} earlier actors kept, {} later hostiles",
                zone.name,
                zone.area,
                b.zone,
                previous.actors().len(),
                later.len()
            );
            added += later.len();
            populations.push(area);
        }
        rows[*row] = format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            zone.name,
            bin.display(),
            area_path.display(),
            presentation.display()
        );
    }

    // 5. Rules markers, route catalogs, creature caches and Puppetmaster
    // caches carried over; the Vase cache joins the models.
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
            if !same_bytes(&p, &out.join(&name))? {
                return Err(format!("Carried {name} differs"));
            }
        }
        carried += 1;
    }
    let target = out.join(VASE_FILE);
    if target.exists() {
        return Err("Predecessor already carries a vase cache".into());
    }
    vase.write(&target)?;
    if Creature::read(&target)?.identity()? != VASE_MODEL {
        return Err("Written Vase cache differs".into());
    }
    for (zone, area) in ZONES
        .iter()
        .zip(&populations[populations.len() - ZONES.len()..])
    {
        let path = out.join(format!("{}.creatures", zone.stem));
        if !path.is_file() {
            continue;
        }
        let registry = asset_cache::creature_registry::Registry::read(&path)?;
        let b = ExplorationBundle::read(&out.join(format!("{}.bin", zone.stem)))?;
        let visual =
            area_presentation::read(&out.join(format!("{}.presentation", zone.stem)), area)?;
        visual.validate_registry(area, b.creature.as_ref(), Some(&b.character), &registry)?;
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
    std::fs::write(out.join(NOTE), format!("Private Zilart field stage, not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte except Ro'Maeve's area, presentation and creature registry; only the six Zilart catalog rows are re-pointed here. Ro'Maeve adds the authored later field hostiles of world_core::zilart_zones::later_hostiles: its two owned 'Nightmare Vase' name-table identities bound to zilart-enemies.txt (authored level, stats, EXP and gil, not retail), with authored placements on collision-supported ground (not retail positions), presented by the owned Vase/Magic-Pot rig (monster model 412, {VASE_DAT}) converted into {VASE_FILE}. No profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart field stage {}: {} areas / {} walking edges / {carried} carried entries / {added} later hostiles / vase cache {VASE_MODEL:016x}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
    );
    Ok(())
}
