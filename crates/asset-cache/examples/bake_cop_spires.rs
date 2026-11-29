//! Chains of Promathia Spire stage (checkpoint 27C). Reads the 101-area
//! `cop-working-r2` stage, never changes it, and writes a NEW catalog
//! directory that carries every r2 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules) and adds:
//! - the three Spires (`world_core::promathia_zones::SPIRE_ZONES`) from their
//!   visually checked candidate bakes (`spires-candidate-r1`): Spire of
//!   Holla (owned `ROM3/0/16.DAT`), Spire of Dem (`ROM3/0/18.DAT`) and Spire
//!   of Mea (`ROM3/0/20.DAT`), each holding exactly its boss
//!   (`promathia_zones::battlefield_foes`: Wreaker, Progenerator, Delver;
//!   owned name-table identities bound to `cop-enemies.txt`) on level,
//!   collision-supported ground, presented on the owned Empty rig already in
//!   `models/empty.creature` as a labelled stand-in;
//! - the typed `promathia_zones::ArenaPassage` rows (each Promyvion <-> its
//!   Spire, and each Spire -> Lufaise Meadows), appended to the r2 route
//!   catalogs.
//!
//! The Promyvion populations are NOT changed (they belong to packaged
//! catalogs and saved visits): the policy adds each Memory Flux entrance as a
//! session actor (`cop_missions::SPIRE_ENTRANCES`); this baker proves those
//! authored places stand on the baked Promyvion floors, clear of hostiles,
//! population actors and the passage ends. Rows that pointed into r2 are
//! re-pointed here; every other row is kept verbatim. Never opens profiles.
//! FFXI_DATA_DIR is read only for the owned zone DAT identities and the
//! name tables.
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
    area::{Definition, Role},
    collision::CollisionWorld,
    content_policies, cop_missions,
    norg::Axis,
    promathia_zones::{self as pz, ArenaPassage, Zone, SPIRE_ZONES},
    zilart_zones::EMPTY_MODEL,
};

const AREAS: usize = 101;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const PREDECESSOR_NOTE: &str = "COP-MISSIONS-STAGING.txt";
const NOTE: &str = "COP-SPIRES-STAGING.txt";
const EMPTY_FILE: &str = "models/empty.creature";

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
/// Travellers (spawns, approaches, arrivals): the standing rule.
fn stand(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        .ok_or(format!("Missing stated floor {expected:?}"))?;
    let p = expected.with_y(g.height);
    if (g.height - expected.y).abs() > 0.6 || !w.can_stand(p, 0.3) {
        return Err(format!("Wrong floor/body {expected:?} -> {p:?}"));
    }
    Ok(p)
}
/// Actor homes need their whole 0.3m footprint on the stated, level floor.
fn feet(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let p = stand(w, expected)?;
    let level = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
        .iter()
        .all(|d| {
            let q = p + *d * 0.3;
            w.ground(Vec2::new(q.x, q.z), p.y + 0.1)
                .is_some_and(|hit| (hit.height - p.y).abs() <= 0.1)
        });
    if !level {
        return Err(format!("Uneven actor floor {expected:?} -> {p:?}"));
    }
    Ok(p)
}
fn canonical(s: &Path) -> Result<PathBuf, String> {
    s.canonicalize()
        .map_err(|e| format!("{}: {e}", s.display()))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}
struct Staged {
    zone: Zone,
    bin: PathBuf,
    area: Definition,
    visual: area_presentation::Definition,
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("bake_cop_spires COP_R2_STAGE HOLLA_SPIRE_BUNDLE DEM_SPIRE_BUNDLE MEA_SPIRE_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let raws = [
        canonical(Path::new(&args[1]))?,
        canonical(Path::new(&args[2]))?,
        canonical(Path::new(&args[3]))?,
    ];
    let out = Path::new(&args[4]);
    let parent = canonical(out.parent().ok_or("Output parent")?)?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out
        || out.starts_with(&base)
        || raws
            .iter()
            .any(|r| r.starts_with(&out) || r.starts_with(&base))
    {
        return Err("The predecessor stage and candidate bakes stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(content_policies::COP.name).is_file()
        || base.join(NOTE).exists()
    {
        return Err("Predecessor must be the cop-working-r2 mission stage".into());
    }
    if !same_bytes(
        &base.join(content_policies::COP.name),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../world-core/content/campaign/cop-policy.txt")
            .as_path(),
    )? {
        return Err("Predecessor cop.rules differs from the policy".into());
    }
    cop_missions::validate_definition()?;

    // 1. Owned name tables.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned metadata slot")?;
        let p = canonical(&formats::ftable::FileTables::path_for(&root, &r))?;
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

    // 2. Predecessor catalog: every row parsed; rows into r2 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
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
        let population = area::read(Path::new(f[2]))?;
        let b = population.binding();
        if SPIRE_ZONES
            .iter()
            .any(|z| z.area == b.area_ordinal || z.scene == b.scene)
        {
            return Err("Predecessor already contains a Spire".into());
        }
        bundles.insert(b.area_ordinal, PathBuf::from(f[1]));
        rows.push(
            f.iter()
                .map(|col| {
                    let p = Path::new(col);
                    if *col != "-" && p.parent() == Some(base.as_path()) {
                        out.join(p.file_name().unwrap()).display().to_string()
                    } else {
                        (*col).to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\t"),
        );
        populations.push(population);
    }
    if populations.len() != AREAS {
        return Err(format!(
            "Expected the {AREAS}-area cop-working-r2 catalog, found {}",
            populations.len()
        ));
    }
    if pz::validate_spires(&populations)? {
        return Err("Predecessor already carries the Spires".into());
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if SPIRE_ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a Spire".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    let empty = base.join(EMPTY_FILE);
    if asset_cache::creature::Creature::read(&empty)?.identity()? != EMPTY_MODEL {
        return Err("Predecessor Empty rig identity differs".into());
    }

    // 3. Each Spire: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; exactly its boss on level ground, clear of
    // the spawn and its passages.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in SPIRE_ZONES.iter().zip(&raws) {
        let b = ExplorationBundle::read(raw)?;
        let expected = world_core::landscapes::VERIFIED
            .iter()
            .find(|v| v.area == zone.area)
            .ok_or("Missing verified landscape")?;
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
        let spawn = stand(&w, zone.spawn)?;
        let foes = pz::battlefield_foes(zone.area);
        let mut placements: Vec<Placement> = Vec::new();
        for o in foes {
            let home = feet(&w, o.home)?;
            if home.distance(zone.spawn) < 15. {
                return Err(format!("{} boss crowds the spawn", zone.name));
            }
            for p in ArenaPassage::touching(zone.scene) {
                let e = p.exit();
                let near_arrival =
                    p.destination_scene() == zone.scene && e.arrival.distance(home) < 12.;
                let near_exit = p.source_scene() == zone.scene && {
                    let (along, across) = match e.axis {
                        Axis::X => (home.x, home.z),
                        Axis::Z => (home.z, home.x),
                    };
                    (along - e.plane).abs() < 8.
                        && across > e.lateral[0] - 8.
                        && across < e.lateral[1] + 8.
                };
                if near_arrival || near_exit {
                    return Err(format!("{} boss crowds passage {p:?}", zone.name));
                }
            }
            placements.push(Placement {
                id: o.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            });
        }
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
        pz::validate_population(&area)?;
        let visual = area_presentation::Definition::new(
            &area,
            0,
            foes.iter()
                .map(|o| Binding {
                    id: o.id,
                    kind: Kind::RegisteredCreature,
                    model: o.model,
                    scale: 1.,
                    yaw: 0.,
                })
                .collect(),
        )?;
        for o in foes {
            let a = area.actor(o.id).ok_or("Converted boss")?;
            let def = world_core::enemies::builtin()?.actor(o.id)?;
            println!(
                "PASS {} boss {:#010x} row{} {:?} enemy {} level{} hp{} damage{} exp{} gil{} model {:016x} (Empty stand-in) at {:?}",
                zone.name,
                o.id,
                a.source_row,
                a.name,
                def.reference.id,
                def.level,
                def.hp,
                def.damage,
                def.base_exp,
                def.gil,
                o.model,
                a.home.to_array()
            );
        }
        println!(
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source
        );
        worlds.insert(zone.area, w);
        staged.push(Staged {
            zone: *zone,
            bin: raw.clone(),
            area,
            visual,
        });
    }
    for area in ArenaPassage::ALL
        .iter()
        .flat_map(|p| [p.source_area(), p.destination_area()])
    {
        if worlds.contains_key(&area) {
            continue;
        }
        let path = bundles
            .get(&area)
            .ok_or("Passage end missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        worlds.insert(area, collision(&b));
    }

    // 4. The Memory Flux entrances (session actors): authored places stand
    // on the baked Promyvion floors, clear of hostiles, population actors,
    // the spawn and the passage arrival beside them.
    for (i, a) in cop_missions::SPIRE_ENTRANCES.iter().enumerate() {
        let host = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [host] = host.as_slice() else {
            return Err(format!("Expected one Promyvion for entrance {i}"));
        };
        let at = stand(&worlds[&a.area], a.home)?;
        if (at.y - a.home.y).abs() > 0.01 {
            return Err(format!("Entrance {i} authored height is not the floor"));
        }
        let hostile = host
            .actors()
            .iter()
            .filter(|x| x.role == Role::Hostile)
            .map(|x| x.home.distance(at))
            .fold(f32::INFINITY, f32::min);
        let actor = host
            .actors()
            .iter()
            .map(|x| x.home.distance(at))
            .fold(f32::INFINITY, f32::min);
        let entry = host.spawn().map_or(f32::INFINITY, |s| s.distance(at));
        if host.actor(a.id).is_some() || hostile < 12. || actor < 3. || entry < 3. {
            return Err(format!("Entrance {i} crowds its Promyvion"));
        }
        println!(
            "PASS entrance {:#010x} {} (row {}, area {}) at {:?}; nearest hostile {hostile:.1}m, spawn {entry:.1}m; population unchanged",
            a.id,
            a.name,
            a.row,
            a.area,
            at.to_array()
        );
    }

    // 5. New stage: r2 carried byte for byte (bundles, models and caches by
    // hard link), the Spires added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG
            || name == CONNECTIONS
            || name == PREDECESSOR_NOTE
            || ROUTE_COPIES.contains(&name.as_str())
        {
            continue;
        }
        if SPIRE_ZONES
            .iter()
            .any(|z| name.starts_with(&format!("{}.", z.stem)))
        {
            return Err(format!("Predecessor already carries {name}"));
        }
        if p.is_dir() {
            std::fs::create_dir(out.join(&name)).map_err(|e| e.to_string())?;
            for f in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                let q = f.map_err(|e| e.to_string())?.path();
                if q.is_dir() {
                    return Err(format!("Unexpected nested directory in {name}"));
                }
                std::fs::hard_link(&q, out.join(&name).join(q.file_name().ok_or("Name")?))
                    .map_err(|e| e.to_string())?;
            }
        } else if name.ends_with(".bin") {
            std::fs::hard_link(&p, out.join(&name)).map_err(|e| e.to_string())?;
        } else {
            std::fs::copy(&p, out.join(&name)).map_err(|e| e.to_string())?;
            if !same_bytes(&p, &out.join(&name))? {
                return Err(format!("Carried {name} differs"));
            }
        }
        carried += 1;
    }
    for s in &staged {
        let file = |x: &str| out.join(format!("{}.{x}", s.zone.stem));
        std::fs::hard_link(&s.bin, file("bin")).map_err(|e| e.to_string())?;
        area::write(&file("area"), &s.area)?;
        if area::read(&file("area"))? != s.area {
            return Err(format!("Published {} area differs", s.zone.name));
        }
        area_presentation::write(&file("presentation"), &s.visual)?;
        if area_presentation::read(&file("presentation"), &s.area)? != s.visual {
            return Err(format!("Published {} presentation differs", s.zone.name));
        }
        std::fs::write(
            file("creatures"),
            format!("FFXI_CREATURES_V1\n{EMPTY_MODEL:016x}\t{EMPTY_FILE}\n"),
        )
        .map_err(|e| e.to_string())?;
        let registry = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
        let b = ExplorationBundle::read(&file("bin"))?;
        s.visual
            .validate_registry(&s.area, b.creature.as_ref(), Some(&b.character), &registry)?;
        rows.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{}",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
            file("creatures").display(),
        ));
        populations.push(s.area.clone());
    }
    if !pz::validate_spires(&populations)? {
        return Err("The new stage lacks the Spires".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }

    // 6. Connections: predecessor rows unchanged, plus the Spire passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Chains of Promathia 1-3: Spire passages (world_core::promathia_zones::ArenaPassage),\n# each Promyvion <-> its Spire and each Spire -> Lufaise Meadows (the arrival after\n# The Mothercrystals). The host takes them itself for an open (or closed) Spire\n# battlefield and refuses them on foot. Planes and arrivals are authored on\n# collision-supported ground, not decoded retail positions.\n");
    for p in ArenaPassage::ALL {
        connections.push_str(&p.row());
        connections.push('\n');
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
    graph.validate_promathia_passages(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    graph.validate_stars_pack(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    graph.validate_fountain_pack(&scenes)?;
    graph.validate_lightbringer_pack(&scenes)?;
    graph.validate_rank_ten_pack(&scenes)?;
    if !graph
        .inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?
        .is_empty()
    {
        return Err("Catalog area lacks outward/return access".into());
    }
    let nearest = |scene: u64, p: Vec3| {
        populations
            .iter()
            .filter(|a| a.binding().scene == scene)
            .flat_map(|a| a.actors())
            .filter(|a| a.role == Role::Hostile)
            .map(|a| a.home.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    for p in ArenaPassage::ALL {
        let exit = graph
            .typed_edge(&p.row())
            .ok_or("Spire passage row missing")?;
        let source = worlds.get(&p.source_area()).ok_or("Source world")?;
        let destination = worlds
            .get(&p.destination_area())
            .ok_or("Destination world")?;
        let approach = stand(source, exit.source_approach_hint())?;
        let arrival = stand(destination, exit.arrival_hint().0)?;
        let (a, b) = (
            nearest(p.source_scene(), approach),
            nearest(p.destination_scene(), arrival),
        );
        if a < 12. || b < 12. {
            return Err(format!("Passage {p:?} crowds a hostile"));
        }
        println!(
            "PASS passage {p:?}: approach {:?} arrival {:?} heading {}; nearest hostile {a:.1}m / {b:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    for copy in ROUTE_COPIES {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia Spire stage (checkpoint 27C), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link); rows that pointed into the predecessor are re-pointed here and every other row is verbatim. The predecessor route catalogs are kept and the Spire passages appended.\nAdded: the three Spires (world_core::promathia_zones::SPIRE_ZONES) from their candidate bakes: Spire of Holla (owned ROM3/0/16.DAT; {}), Spire of Dem (owned ROM3/0/18.DAT; {}) and Spire of Mea (owned ROM3/0/20.DAT; {}), plain bakes without overrides. Each holds exactly its boss (Wreaker 0x01011001, Progenerator 0x01013001, Delver 0x01015001; first rows of each Spire's owned name table) bound to cop-enemies.txt (authored level 70, no EXP or gil, not retail) at the centre of the arena dais, on the owned Empty rig ({EMPTY_FILE}) as a labelled STAND-IN (the Empty variant-to-boss mapping is not decoded).\nPassages (world_core::promathia_zones::ArenaPassage): each Promyvion <-> its Spire, each Spire -> Lufaise Meadows, authored on collision-supported ground (not retail zone lines); the host takes them for the Spire battlefields and refuses them on foot.\nThe Promyvion populations are unchanged: the Memory Flux entrances (Holla row 303, Dem row 328, Mea row 319) are session actors the policy adds, at authored places checked here against those baked landscapes.\nMissions: Chains of Promathia 1-3 The Mothercrystals as three real fights; the line now stops at 2-3 Distant Beliefs. No profiles were opened.\n", base.display(), raws[0].display(), raws[1].display(), raws[2].display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia Spire stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
