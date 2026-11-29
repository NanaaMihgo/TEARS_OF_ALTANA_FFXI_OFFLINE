//! Additive Zilart stage after the access stage. Reads the 95-area
//! `zilart-working-r6` stage, never changes it, and writes a NEW catalog
//! directory that carries every r6 file byte for byte (zone files, rules,
//! creature and Puppetmaster caches, previews) except the four extended zones'
//! sidecars, plus one more area (`world_core::zilart_zones::LATER_ZONES`):
//! Behemoth's Dominion, from the visually verified r2 bundle (owned
//! `ROM/1/3.DAT`; only its visual mesh differs from the plain bake, a
//! documented local cutout override), with an authored supported spawn and
//! typed `world_core::zilart_zones::LaterPassage` stand-ins to Qufim Island
//! appended to the r6 route catalogs.
//!
//! The four extended zones and Behemoth's Dominion also gain exactly their
//! authored `world_core::zilart_zones::later_hostiles`: owned name-table
//! identities bound to `zilart-enemies.txt`, placed on collision-supported
//! ground, presented by the owned Treant rig (model 391, `ROM/148/68.DAT`) and
//! the owned Empty rig (model 1111, `ROM/249/55.DAT`, a labelled stand-in for
//! every Empty kind), both converted here by the owned creature-cache path
//! into `models/treant.creature` and `models/empty.creature`, and by the Coeurl
//! cache an earlier stage already carries. The 85 pre-Zilart rows are kept
//! verbatim; the Zilart rows are re-pointed at the new directory. Never opens
//! profiles. FFXI_DATA_DIR is read only for the owned zone DAT identities, the
//! NPC/area name tables and the two rigs.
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
    norg::{Axis, Exit},
    zilart_zones::{
        self, ExtendedPassage, LaterPassage, Zone, COEURL_MODEL, EMPTY_MODEL, EXTENDED_ZONES,
        LATER_ZONES, TREANT_MODEL, ZONES,
    },
};

const PREDECESSOR_AREAS: usize = 95;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const NOTE: &str = "ZILART-STAGING.txt";
/// Owned Treant rig: monster model 391 (file id 1691).
const TREANT_DAT: &str = "ROM/148/68.DAT";
const TREANT_FILE: &str = "models/treant.creature";
/// Owned Empty rig: monster model 1111 (file id 2411).
const EMPTY_DAT: &str = "ROM/249/55.DAT";
const EMPTY_FILE: &str = "models/empty.creature";
const COEURL_FILE: &str = "models/coeurl.creature";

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
/// Every typed stand-in exit touching `scene`: (source, destination, exit).
fn exits_touching(scene: u64) -> Vec<(u64, u64, Exit)> {
    ExtendedPassage::touching(scene)
        .map(|p| (p.source_scene(), p.destination_scene(), p.exit()))
        .chain(
            LaterPassage::touching(scene)
                .map(|p| (p.source_scene(), p.destination_scene(), p.exit())),
        )
        .collect()
}
struct Staged {
    zone: Zone,
    bin: PathBuf,
    area: Definition,
    visual: area_presentation::Definition,
    registry: String,
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_zilart_dominion ZILART_R6_STAGE BEHEMOTH_R2_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let behemoth_raw = canonical(&args[1])?;
    let out = Path::new(&args[2]);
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
    if base == out || behemoth_raw.starts_with(&out) {
        return Err("The predecessor stage stays unchanged".into());
    }
    world_core::zilart_missions::validate_definition()?;

    // 1. Owned rigs, identity-checked before anything is written.
    let treant =
        Creature::load_owned_candidate(&root, Path::new(TREANT_DAT)).map_err(|e| e.to_string())?;
    let empty =
        Creature::load_owned_candidate(&root, Path::new(EMPTY_DAT)).map_err(|e| e.to_string())?;
    for (rig, expected, name) in [
        (&treant, TREANT_MODEL, "Treant"),
        (&empty, EMPTY_MODEL, "Empty"),
    ] {
        if rig.identity()? != expected {
            return Err(format!(
                "{name} rig identity {:016x} != {expected:016x}",
                rig.identity()?
            ));
        }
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

    // 3. Predecessor 95-area catalog: 85 rows verbatim; ten Zilart rows in the
    // predecessor directory with their r6 populations.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    let mut zilart_rows = BTreeMap::new();
    let mut coeurl_source = None;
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
        if LATER_ZONES
            .iter()
            .any(|z| z.area == ordinal || z.scene == area.binding().scene)
        {
            return Err("Predecessor already contains a later area".into());
        }
        bundles.insert(ordinal, PathBuf::from(f[1]));
        if let Some(zone) = zilart_zones::zone(ordinal) {
            let creatures_ok = f[7] == "-" || Path::new(f[7]).parent() == Some(base.as_path());
            let extended = EXTENDED_ZONES.iter().any(|z| z.area == ordinal);
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..7] != ["-", "-"]
                || !creatures_ok
                || (extended && (f[7] != "-" || !area.actors().is_empty()))
            {
                return Err(format!("{} predecessor row is not the r6 one", zone.name));
            }
            zilart_zones::validate_population(&area)?;
            zilart_rows.insert(ordinal, (rows.len(), f[7] != "-"));
            rows.push(String::new());
        } else {
            if f[7] != "-" && coeurl_source.is_none() {
                coeurl_source =
                    asset_cache::creature_registry::Registry::references(Path::new(f[7]))?
                        .into_iter()
                        .find(|(id, _)| *id == COEURL_MODEL)
                        .map(|(_, p)| p);
            }
            rows.push(line.to_owned());
        }
        populations.push(area);
    }
    if populations.len() != PREDECESSOR_AREAS
        || zilart_rows.len() != ZONES.len() + EXTENDED_ZONES.len()
    {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area Zilart working catalog, found {}",
            populations.len()
        ));
    }
    let coeurl_source = coeurl_source.ok_or("No predecessor registry carries the Coeurl rig")?;
    if Creature::read(&coeurl_source)?.identity()? != COEURL_MODEL {
        return Err("Predecessor Coeurl cache identity differs".into());
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if LATER_ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a later area".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its Zilart graph"));
        }
    }

    // 4. Each extended zone and Behemoth's Dominion: baked scene == verified
    // == owned DAT; supported spawn; owned name-table binding; exactly its
    // later hostiles on level ground, clear of the spawn, arrivals and exits.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for zone in EXTENDED_ZONES.iter().chain(&LATER_ZONES) {
        let later_zone = LATER_ZONES.contains(zone);
        let bin = if later_zone {
            behemoth_raw.clone()
        } else {
            base.join(format!("{}.bin", zone.stem))
        };
        let b = ExplorationBundle::read(&bin)?;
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
        let later = zilart_zones::later_hostiles(zone.area);
        if later.is_empty() || later.len() > 4 {
            return Err(format!("{} needs one to four later hostiles", zone.name));
        }
        let mut placements: Vec<Placement> = Vec::new();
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
            for (source, destination, e) in exits_touching(zone.scene) {
                let near_arrival = destination == zone.scene && e.arrival.distance(home) < 12.;
                let near_exit = source == zone.scene && {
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
                        "{} hostile {:#010x} crowds a passage",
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
        if area.actors().len() != later.len() {
            return Err(format!("{} population is not exactly its set", zone.name));
        }
        let bindings = later
            .iter()
            .map(|h| Binding {
                id: h.id,
                kind: Kind::RegisteredCreature,
                model: h.model,
                scale: 1.,
                yaw: 0.,
            })
            .collect::<Vec<_>>();
        let visual = if later_zone {
            area_presentation::Definition::new(&area, 0, bindings)?
        } else {
            let previous = area::read(&base.join(format!("{}.area", zone.stem)))?;
            let previous_visual = area_presentation::read(
                &base.join(format!("{}.presentation", zone.stem)),
                &previous,
            )?;
            if area.binding() != previous.binding() || area.spawn() != previous.spawn() {
                return Err(format!("{} binding or spawn changed", zone.name));
            }
            area_presentation::Definition::new_with_hume(
                &area,
                previous_visual.bat(),
                previous_visual.hume(),
                bindings,
            )?
        };
        let mut models = later.iter().map(|h| h.model).collect::<Vec<_>>();
        models.sort_unstable();
        models.dedup();
        let mut registry = String::from("FFXI_CREATURES_V1\n");
        for m in models {
            let file = match m {
                TREANT_MODEL => TREANT_FILE,
                EMPTY_MODEL => EMPTY_FILE,
                COEURL_MODEL => COEURL_FILE,
                _ => return Err(format!("{} uses an unexpected rig {m:016x}", zone.name)),
            };
            registry += &format!("{m:016x}\t{file}\n");
        }
        for h in later {
            let a = area.actor(h.id).ok_or("Converted hostile")?;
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
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}; {} hostiles",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source,
            later.len()
        );
        worlds.insert(zone.area, w);
        staged.push(Staged {
            zone: *zone,
            bin,
            area,
            visual,
            registry,
        });
    }
    for p in LaterPassage::ALL {
        let area = p.source_area();
        if worlds.contains_key(&area) {
            continue;
        }
        let path = bundles
            .get(&area)
            .ok_or("Passage neighbour missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        if b.zone != p.source_scene() {
            return Err("Passage neighbour scene differs".into());
        }
        worlds.insert(area, collision(&b));
    }

    // 5. New stage: predecessor files carried byte for byte (bundles and
    // caches by hard link), the Zilart rows re-pointed here.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    for zone in ZONES {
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
    // The two new rigs, written from the owned DATs; the Coeurl cache linked
    // from the predecessor stage that already carries it.
    for (rig, file, expected) in [
        (&treant, TREANT_FILE, TREANT_MODEL),
        (&empty, EMPTY_FILE, EMPTY_MODEL),
    ] {
        let target = out.join(file);
        if target.exists() {
            return Err(format!("Predecessor already carries {file}"));
        }
        rig.write(&target)?;
        if Creature::read(&target)?.identity()? != expected {
            return Err(format!("Written {file} differs"));
        }
    }
    let coeurl = out.join(COEURL_FILE);
    if coeurl.exists() {
        return Err("Predecessor already carries a Coeurl cache".into());
    }
    std::fs::hard_link(&coeurl_source, &coeurl).map_err(|e| e.to_string())?;
    if Creature::read(&coeurl)?.identity()? != COEURL_MODEL {
        return Err("Linked Coeurl cache differs".into());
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
        std::fs::write(file("creatures"), &s.registry).map_err(|e| e.to_string())?;
        let row = format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{}",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
            file("creatures").display()
        );
        match zilart_rows.get(&s.zone.area) {
            Some((index, _)) => rows[*index] = row,
            None => {
                rows.push(row);
                populations.push(s.area.clone());
            }
        }
        if let Some(p) = populations
            .iter_mut()
            .find(|a| a.binding().area_ordinal == s.zone.area && a.binding().scene == s.zone.scene)
        {
            *p = s.area.clone();
        }
    }
    // Every Zilart creature registry resolves inside the new stage and
    // matches its presentation.
    for zone in ZONES.iter().chain(&EXTENDED_ZONES).chain(&LATER_ZONES) {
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

    // 6. Connections: predecessor rows unchanged, plus the typed passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Behemoth's Dominion: offline stand-in walking passages, both directions\n# (world_core::zilart_zones::LaterPassage), to and from Qufim Island, its retail\n# neighbour. Planes and arrivals are authored on collision-supported ground,\n# not retail zone lines.\n");
    for p in LaterPassage::ALL {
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
    let edge = |source: u64, destination: u64| {
        graph
            .edges()
            .iter()
            .find(|e| e.source() == source && e.destination() == destination)
            .copied()
            .ok_or("Passage row missing")
    };
    // Behemoth's passages stand on supported ground at both ends.
    for p in LaterPassage::ALL {
        let exit = edge(p.source_scene(), p.destination_scene())?;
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
    // The extended passages keep clear of the new hostiles too.
    for p in ExtendedPassage::ALL {
        let exit = edge(p.source_scene(), p.destination_scene())?;
        let (a, b) = (
            nearest(p.source_scene(), exit.source_approach_hint()),
            nearest(p.destination_scene(), exit.arrival_hint().0),
        );
        if a < 12. || b < 12. {
            return Err(format!("Passage {p:?} crowds a hostile"));
        }
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    for copy in ROUTE_COPIES {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Zilart stage, not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles and caches by hard link) except the area, presentation and new creature registry of The Sanctuary of Zi'Tah and Promyvion - Holla/Dem/Mea; the 85 pre-Zilart catalog rows are unchanged and the Zilart rows are re-pointed here.\nAdded: Behemoth's Dominion (owned ROM/1/3.DAT; bundle {} is the r1 bake with only its visual mesh rebuilt after clearing blend flag 0x2000 on the ga_* ground models, a documented LOCAL OVERRIDE), with an authored supported spawn and typed offline stand-in walking passages to and from Qufim Island (world_core::zilart_zones::LaterPassage), appended to the predecessor route catalogs.\nField hostiles (world_core::zilart_zones::later_hostiles): owned name-table identities bound to zilart-enemies.txt (authored level, stats, EXP and gil, not retail) with authored placements on collision-supported ground (not retail positions). Guardian Treant on the owned Treant rig (model 391, {TREANT_DAT} -> {TREANT_FILE}); Wanderer/Weeper/Thinker, Gorgers and Cravers on the owned Empty rig (model 1111, {EMPTY_DAT} -> {EMPTY_FILE}), a STAND-IN for every Empty kind because the variant-to-kind mapping is unknown; Master Coeurls on the existing Coeurl rig ({COEURL_FILE}). No profiles were opened.\n", base.display(), behemoth_raw.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart stage {}: {} areas / {} walking edges / {} services / {carried} carried entries / treant {TREANT_MODEL:016x} empty {EMPTY_MODEL:016x} coeurl {COEURL_MODEL:016x}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
