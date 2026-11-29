//! Additive Zilart arena stage after Behemoth's Dominion. Reads the 96-area
//! `zilart-working-r7` stage, never changes it, and writes a NEW catalog
//! directory that carries every r7 file byte for byte (zone bundles by hard
//! link, sidecars, rules, creature and Puppetmaster caches, previews) and adds
//! the three Zilart battlefield arenas (`world_core::zilart_zones::ARENA_ZONES`)
//! from their visually verified candidate bakes:
//! - The Stellar Fulcrum (owned `ROM2/0/16.DAT`) with Kam'lanaut;
//! - La'Loff Amphitheater (owned `ROM2/12/114.DAT`) with the five Ark Angels;
//! - Riverne - Site #B01 (owned `ROM3/0/28.DAT`) with Bahamut.
//!
//! Each arena holds exactly its authored battlefield opponents
//! (`world_core::zilart_zones::battlefield_foes`): exact owned name-table
//! identities bound to `zilart-enemies.txt`, placed on level,
//! collision-supported ground clear of the spawn and the passages. Kam'lanaut
//! and the Ark Angels use the bundle's Hume as the explicit humanoid stand-in;
//! Bahamut uses the owned dragon rig (monster model 783, `ROM/172/74.DAT`)
//! converted here into `models/bahamut-standin.creature`, a labelled stand-in
//! body. The typed `world_core::zilart_zones::ArenaPassage` rows link each
//! arena with the zone of its existing entrance (Upper Delkfutt's Tower;
//! Hall of the Gods) and are appended to the r7 route catalogs. The 85
//! pre-Zilart rows are kept verbatim; the Zilart rows are re-pointed at the
//! new directory. Never opens profiles. FFXI_DATA_DIR is read only for the
//! owned zone DAT identities, the NPC/area name tables and the dragon rig.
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
    area::{Definition, Role},
    collision::CollisionWorld,
    norg::Axis,
    zilart_zones::{
        self, ArenaPassage, Zone, ARENA_ZONES, BAHAMUT_STANDIN_MODEL, EXTENDED_ZONES, HUME_STANDIN,
        LATER_ZONES, ZONES,
    },
};

const PREDECESSOR_AREAS: usize = 96;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const NOTE: &str = "ZILART-STAGING.txt";
/// Owned dragon rig: monster model 783 (file id 2083), prefix `ryu `.
const BAHAMUT_DAT: &str = "ROM/172/74.DAT";
const BAHAMUT_FILE: &str = "models/bahamut-standin.creature";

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
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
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
    registry: Option<String>,
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("bake_zilart_arenas ZILART_R7_STAGE FULCRUM_BUNDLE LALOFF_BUNDLE RIVERNE_B01_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let raws = [
        canonical(&args[1])?,
        canonical(&args[2])?,
        canonical(&args[3])?,
    ];
    let out = Path::new(&args[4]);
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
    if base == out
        || raws
            .iter()
            .any(|r| r.starts_with(&out) || r.starts_with(&base))
    {
        return Err("The predecessor stage and candidate bakes stay unchanged".into());
    }
    world_core::zilart_missions::validate_definition()?;

    // 1. The owned dragon rig, identity-checked before anything is written.
    let bahamut =
        Creature::load_owned_candidate(&root, Path::new(BAHAMUT_DAT)).map_err(|e| e.to_string())?;
    if bahamut.identity()? != BAHAMUT_STANDIN_MODEL {
        return Err(format!(
            "Dragon rig identity {:016x} != {BAHAMUT_STANDIN_MODEL:016x}",
            bahamut.identity()?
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

    // 3. Predecessor 96-area catalog: 85 rows verbatim; eleven Zilart rows in
    // the predecessor directory, carried unchanged and re-pointed below.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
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
        if ARENA_ZONES
            .iter()
            .any(|z| z.area == ordinal || z.scene == area.binding().scene)
        {
            return Err("Predecessor already contains a battlefield arena".into());
        }
        bundles.insert(ordinal, PathBuf::from(f[1]));
        if let Some(zone) = zilart_zones::zone(ordinal) {
            let creatures_ok = f[7] == "-" || Path::new(f[7]).parent() == Some(base.as_path());
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..7] != ["-", "-"]
                || !creatures_ok
            {
                return Err(format!("{} predecessor row is not the r7 one", zone.name));
            }
            zilart_zones::validate_population(&area)?;
            zilart_rows.insert(ordinal, (rows.len(), f[7] != "-"));
            rows.push(String::new());
        } else {
            rows.push(line.to_owned());
        }
        populations.push(area);
    }
    if populations.len() != PREDECESSOR_AREAS
        || zilart_rows.len() != ZONES.len() + EXTENDED_ZONES.len() + LATER_ZONES.len()
    {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area Zilart working catalog, found {}",
            populations.len()
        ));
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if ARENA_ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention an arena".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its Zilart graph"));
        }
    }

    // 4. Each arena: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; exactly its opponents on level ground, clear
    // of the spawn, of each other and of its passages.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in ARENA_ZONES.iter().zip(&raws) {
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
        let foes = zilart_zones::battlefield_foes(zone.area);
        if foes.is_empty() || foes.len() > 8 {
            return Err(format!("{} needs one to eight opponents", zone.name));
        }
        let mut placements: Vec<Placement> = Vec::new();
        for o in foes {
            let home = feet(&w, o.home)?;
            if home.distance(zone.spawn) < 15.
                || placements.iter().any(|p| p.home.distance(home) < 8.)
            {
                return Err(format!(
                    "{} opponent {:#010x} crowds an opponent or the spawn",
                    zone.name, o.id
                ));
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
                    return Err(format!(
                        "{} opponent {:#010x} crowds passage {p:?}",
                        zone.name, o.id
                    ));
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
        zilart_zones::validate_population(&area)?;
        if area.actors().len() != foes.len() {
            return Err(format!(
                "{} population is not exactly its opponents",
                zone.name
            ));
        }
        let bindings = foes
            .iter()
            .map(|o| Binding {
                id: o.id,
                kind: if o.model == HUME_STANDIN {
                    Kind::BundledHumeHostile
                } else {
                    Kind::RegisteredCreature
                },
                model: o.model,
                scale: 1.,
                yaw: 0.,
            })
            .collect::<Vec<_>>();
        let hume = foes.iter().any(|o| o.model == HUME_STANDIN);
        let visual = area_presentation::Definition::new_with_hume(
            &area,
            0,
            if hume { b.character.identity()? } else { 0 },
            bindings,
        )?;
        let mut models = foes
            .iter()
            .map(|o| o.model)
            .filter(|m| *m != HUME_STANDIN)
            .collect::<Vec<_>>();
        models.sort_unstable();
        models.dedup();
        let registry = if models.is_empty() {
            visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
            None
        } else {
            let mut registry = String::from("FFXI_CREATURES_V1\n");
            for m in models {
                if m != BAHAMUT_STANDIN_MODEL {
                    return Err(format!("{} uses an unexpected rig {m:016x}", zone.name));
                }
                registry += &format!("{m:016x}\t{BAHAMUT_FILE}\n");
            }
            Some(registry)
        };
        for o in foes {
            let a = area.actor(o.id).ok_or("Converted opponent")?;
            let def = world_core::enemies::builtin()?.actor(o.id)?;
            println!(
                "PASS {} opponent {:#010x} row{} {:?} enemy {} level{} hp{} damage{} exp{} {} at {:?}",
                zone.name,
                o.id,
                a.source_row,
                a.name,
                def.reference.id,
                def.level,
                def.hp,
                def.damage,
                def.base_exp,
                if o.model == HUME_STANDIN {
                    "hume-standin".to_owned()
                } else {
                    format!("model {:016x}", o.model)
                },
                a.home.to_array()
            );
        }
        println!(
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}; {} opponents",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source,
            foes.len()
        );
        worlds.insert(zone.area, w);
        staged.push(Staged {
            zone: *zone,
            bin: raw.clone(),
            area,
            visual,
            registry,
        });
    }
    for p in ArenaPassage::ALL {
        let area = p.source_area();
        if worlds.contains_key(&area) {
            continue;
        }
        let path = bundles
            .get(&area)
            .ok_or("Passage entrance missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        if b.zone != p.source_scene() {
            return Err("Passage entrance scene differs".into());
        }
        worlds.insert(area, collision(&b));
    }

    // 5. New stage: predecessor files carried byte for byte (bundles and
    // caches by hard link), the Zilart rows re-pointed here.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    for zone in ZONES.iter().chain(&EXTENDED_ZONES).chain(&LATER_ZONES) {
        let (row, creatures) = zilart_rows[&zone.area];
        let file = |x: &str| format!("{}.{x}", zone.stem);
        std::fs::hard_link(base.join(file("bin")), out.join(file("bin")))
            .map_err(|e| e.to_string())?;
        let mut sidecars = vec!["area", "presentation"];
        if creatures {
            sidecars.push("creatures");
        }
        for x in sidecars {
            std::fs::copy(base.join(file(x)), out.join(file(x))).map_err(|e| e.to_string())?;
            if !same_bytes(&base.join(file(x)), &out.join(file(x)))? {
                return Err(format!("Carried {} differs", file(x)));
            }
        }
        let creatures = if creatures {
            out.join(file("creatures")).display().to_string()
        } else {
            "-".into()
        };
        rows[row] = format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            zone.name,
            out.join(file("bin")).display(),
            out.join(file("area")).display(),
            out.join(file("presentation")).display()
        );
    }
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        let zone_file = ZONES
            .iter()
            .chain(&EXTENDED_ZONES)
            .chain(&LATER_ZONES)
            .chain(&ARENA_ZONES)
            .any(|z| {
                ["bin", "area", "presentation", "creatures"]
                    .map(|x| format!("{}.{x}", z.stem))
                    .contains(&name)
            });
        if zone_file
            || name == CATALOG
            || name == CONNECTIONS
            || ROUTE_COPIES.contains(&name.as_str())
            || name == NOTE
        {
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
    // The new dragon rig, written from the owned DAT.
    let target = out.join(BAHAMUT_FILE);
    if target.exists() {
        return Err(format!("Predecessor already carries {BAHAMUT_FILE}"));
    }
    bahamut.write(&target)?;
    if Creature::read(&target)?.identity()? != BAHAMUT_STANDIN_MODEL {
        return Err(format!("Written {BAHAMUT_FILE} differs"));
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
        let creatures = match &s.registry {
            Some(registry) => {
                std::fs::write(file("creatures"), registry).map_err(|e| e.to_string())?;
                file("creatures").display().to_string()
            }
            None => "-".into(),
        };
        rows.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
        ));
        populations.push(s.area.clone());
    }
    // Every Zilart creature registry resolves inside the new stage and
    // matches its presentation.
    for zone in ZONES
        .iter()
        .chain(&EXTENDED_ZONES)
        .chain(&LATER_ZONES)
        .chain(&ARENA_ZONES)
    {
        let path = out.join(format!("{}.creatures", zone.stem));
        if !path.is_file() {
            continue;
        }
        let area = area::read(&out.join(format!("{}.area", zone.stem)))?;
        let registry = asset_cache::creature_registry::Registry::read(&path)?;
        let b = ExplorationBundle::read(&out.join(format!("{}.bin", zone.stem)))?;
        let visual =
            area_presentation::read(&out.join(format!("{}.presentation", zone.stem)), &area)?;
        visual.validate_registry(&area, b.creature.as_ref(), Some(&b.character), &registry)?;
    }
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }
    // The Zilart policy beside the catalog needs exactly these arenas.
    zilart_zones::validate_arenas(&populations)?;

    // 6. Connections: predecessor rows unchanged, plus the arena passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Zilart battlefield arenas: typed passages, both directions\n# (world_core::zilart_zones::ArenaPassage), between each arena and the zone of its\n# existing entrance. The host takes them itself for an open battlefield and\n# refuses them on foot. Planes and arrivals are authored on collision-supported\n# ground, not retail zone lines.\n");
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
    let hostile_homes = |scene: u64| {
        populations
            .iter()
            .filter(move |a| a.binding().scene == scene)
            .flat_map(|a| a.actors())
            .filter(|a| a.role == Role::Hostile)
            .map(|a| a.home)
            .collect::<Vec<_>>()
    };
    let nearest = |scene: u64, p: Vec3| {
        hostile_homes(scene)
            .into_iter()
            .map(|h| h.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    // Each arena passage stands on supported ground at both ends, clear of
    // every hostile (opponents included).
    for p in ArenaPassage::ALL {
        let exit = graph
            .typed_edge(&p.row())
            .ok_or("Arena passage row missing")?;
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
    std::fs::write(out.join(NOTE), format!("Private Zilart stage, not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles and caches by hard link); the 85 pre-Zilart catalog rows are unchanged and the eleven Zilart rows are re-pointed here.\nAdded: the three Zilart battlefield arenas (world_core::zilart_zones::ARENA_ZONES) from their visually verified candidate bakes: Stellar Fulcrum (owned ROM2/0/16.DAT; {}), La'Loff Amphitheater (owned ROM2/12/114.DAT; {}) and Riverne - Site #B01 (owned ROM3/0/28.DAT; {}), each with an authored supported spawn and typed passages (world_core::zilart_zones::ArenaPassage) to the zone of its existing entrance (Upper Delkfutt's Tower; Hall of the Gods), appended to the predecessor route catalogs. The host takes those passages itself for an open battlefield and refuses them on foot.\nBattlefield opponents (world_core::zilart_zones::battlefield_foes): owned name-table identities (the first row of each per-arena set) bound to zilart-enemies.txt (authored level 72-75, HP and damage, no EXP or gil, not retail) with authored placements on collision-supported ground (not retail positions). Kam'lanaut and the five Ark Angels on the bundle's Hume as the explicit humanoid stand-in; Bahamut on the owned dragon rig (monster model 783, {BAHAMUT_DAT} -> {BAHAMUT_FILE}), a labelled STAND-IN body (no decoded Bahamut model association). The Ark Angels' pets are left out. Empyreal Paradox is not registered; Apocalypse Nigh keeps its authored outcome. No profiles were opened.\n", base.display(), raws[0].display(), raws[1].display(), raws[2].display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart stage {}: {} areas / {} walking edges / {} services / {carried} carried entries / bahamut stand-in {BAHAMUT_STANDIN_MODEL:016x}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
