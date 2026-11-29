//! Treasures of Aht Urhgan chapter five stage (checkpoint 28G). Reads the
//! 138-area `toau-working-r7` stage, never changes it, and writes a NEW
//! catalog directory that carries every r7 file byte for byte (zone bundles,
//! models and caches by hard link; sidecars, rules and staging notes copied)
//! except its route catalogs, which keep every r7 row and gain the 28G rows,
//! and its area catalog, whose rows into r7 are re-pointed here; and adds:
//! - the Jade Sepulcher, Periqia and Talacca Cove
//!   (`world_core::toau_chapter_five::ZONES`), hard-linked from their
//!   candidate bakes in `toau-ch5-candidate-r1`, with exactly their authored
//!   populations: the Ornamental Door and Lancelord Gaheel Ja; an Iron Gate,
//!   three K23H1-LAMIA, a Qutrub and a Lamia Toxophilite; the Rock Slab, a
//!   blank target, Gessho with three clones and two Imp Bandsmen (owned rows
//!   bound to `toau-enemies.txt`; every battlefield foe hidden until opened),
//!   re-grounded on the baked collision floor;
//! - each zone's `.creatures` registry (every rig is an earlier export
//!   already in `models/`: the Mamool Ja, Lamia, Imp and armed-skeleton rigs;
//!   Gessho is the bundled Hume stand-in);
//! - the typed rows of `toau_chapter_five::Route` (Bhaflau Thickets <-> the
//!   Jade Sepulcher and Arrapago Reef <-> Talacca Cove on foot, Caedarva Mire
//!   <-> Periqia host-only), appended to the r7 route graph and its copies.
//!
//! `toau.rules` is carried unchanged: the 28G content is the catalog shape
//! (`toau_chapter_five::validate_chapter_five`), so `toau-working-r7` stays
//! valid. No earlier population changes: the Periqia stand-in's devices (a
//! Runic Seal in Caedarva Mire, the Rune of Release in Periqia) are session
//! actors, checked here on their floor and clear of every population actor.
//! Never opens profiles. FFXI_DATA_DIR is read only for the owned zone DAT
//! identity and the name tables.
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
    aht_urhgan_zones::{self as az, Zone},
    area::{Definition, Role},
    collision::CollisionWorld,
    content_policies,
    toau_chapter_five::{self as ch5, Route},
    toau_chapter_four as ch4, toau_chapter_three as ch3, toau_chapter_two as ch2,
    toau_missions as tm,
    zilart_zones::HUME_STANDIN,
};

const AREAS: usize = 138;
const CATALOG: &str = "world-toau.areas";
const CONNECTIONS: [&str; 3] = [
    "world-toau.connections",
    "rank-ten.connections",
    "jungle.connections",
];
const PREDECESSOR_NOTE: &str = "TOAU-CHAPTER-FOUR-STAGING.txt";
const NOTE: &str = "TOAU-CHAPTER-FIVE-STAGING.txt";

fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
    .for_scene(b.zone)
}
/// The standing rule: supported floor within 0.6 m and room for a body.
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
fn canonical(s: &Path) -> Result<PathBuf, String> {
    s.canonicalize()
        .map_err(|e| format!("{}: {e}", s.display()))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}
/// Every new row: (label, source area, destination area, row).
fn rows() -> Vec<(String, u16, u16, String)> {
    Route::ALL
        .iter()
        .map(|p| {
            (
                format!("{p:?}"),
                p.source_area(),
                p.destination_area(),
                p.row(),
            )
        })
        .collect()
}
/// Any rig a 28G zone may use: the 28C to 28F ones already in the
/// predecessor's `models/`.
fn rig_file(model: u64) -> Option<&'static str> {
    ch4::RIGS
        .iter()
        .map(|r| (r.0, r.1))
        .chain(ch3::RIGS.iter().map(|r| (r.0, r.1)))
        .chain(ch2::RIGS.iter().map(|r| (r.0, r.1)))
        .chain(az::RIGS.iter().map(|r| (r.0, r.1)))
        .find(|r| r.0 == model)
        .map(|r| r.1)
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
    if args.len() != 3 {
        return Err("bake_toau_chapter_five TOAU_R7_STAGE CANDIDATE_DIR NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let candidate = canonical(Path::new(&args[1]))?;
    let out = Path::new(&args[2]);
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
        || candidate.starts_with(&base)
        || candidate.starts_with(&out)
    {
        return Err("The predecessor stage and the candidate stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || base.join(NOTE).exists()
        || std::fs::read(base.join(content_policies::TOAU.name)).map_err(|e| e.to_string())?
            != content_policies::TOAU.source.as_bytes()
    {
        return Err(
            "Predecessor must be the toau-working-r7 stage with the exact toau.rules".into(),
        );
    }
    content_policies::validate_definition()?;
    tm::validate_definition()?;
    az::validate_ferries()?;
    az::validate_portals()?;
    ch2::validate_routes()?;
    ch3::validate_routes()?;
    ch4::validate_routes()?;
    ch5::validate_routes()?;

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

    // 2. Predecessor catalog: every row parsed; rows into r7 re-pointed.
    let mut rows_out = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    for line in std::fs::read_to_string(base.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows_out.push(line.to_owned());
            continue;
        }
        let f = line.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        let population = area::read(Path::new(f[2]))?;
        let b = population.binding();
        bundles.insert(b.area_ordinal, PathBuf::from(f[1]));
        rows_out.push(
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
            "Expected the {AREAS}-area toau-working-r7 catalog, found {}",
            populations.len()
        ));
    }
    if !az::missions_in(&populations)?
        || !az::validate_chapter_one(&populations)?
        || !ch2::validate_chapter_two(&populations)?
        || !ch3::validate_chapter_three(&populations)?
        || !ch4::validate_chapter_four(&populations)?
        || ch5::validate_chapter_five(&populations)?
    {
        return Err("Predecessor is not the 28F Aht Urhgan shape".into());
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS[0])).map_err(|e| e.to_string())?;
    for copy in &CONNECTIONS[1..] {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    if ch5::ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a 28G area".into());
    }
    // The r7 route shape: the 28D2 west bridge rows, the 28E and 28F rows.
    for row in [ch2::Route::NashmauToCaedarva, ch2::Route::CaedarvaToNashmau]
        .map(|r| r.row())
        .into_iter()
        .chain(ch3::Route::ALL.map(|r| r.row()))
        .chain(ch4::Route::ALL.map(|r| r.row()))
    {
        if !predecessor_connections.lines().any(|l| l == row) {
            return Err("Predecessor is not the toau-working-r7 route shape".into());
        }
    }

    // 3. The rigs: every 28G body is an owned conversion already carried by
    // the predecessor (confirmed by preview at its checkpoint),
    // identity-checked here.
    for (model, file) in az::RIGS
        .iter()
        .map(|r| (r.0, r.1))
        .chain(ch2::RIGS.iter().map(|r| (r.0, r.1)))
        .chain(ch3::RIGS.iter().map(|r| (r.0, r.1)))
        .chain(ch4::RIGS.iter().map(|r| (r.0, r.1)))
    {
        let carried = Creature::read(&base.join(file))?;
        if carried.identity()? != model {
            return Err(format!("Predecessor {file} identity differs"));
        }
    }
    for h in ch5::ZONES.iter().flat_map(|z| {
        ch5::field_hostiles(z.area)
            .iter()
            .chain(ch5::battlefield_foes(z.area))
    }) {
        if h.model != HUME_STANDIN {
            let file = rig_file(h.model).ok_or(format!("{} has no carried rig", h.name))?;
            println!("PASS rig {:016x} {file} reused for {}", h.model, h.name);
        }
    }

    // 4. Each zone: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; exactly its residents and hostiles.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for zone in ch5::ZONES {
        let raw = candidate.join(format!("{}-raw.bin", zone.stem));
        let b = ExplorationBundle::read(&raw)?;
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
        let residents = ch5::residents(zone.area);
        let hostiles = ch5::field_hostiles(zone.area)
            .iter()
            .chain(ch5::battlefield_foes(zone.area))
            .copied()
            .collect::<Vec<_>>();
        let mut placements = Vec::new();
        for r in residents {
            placements.push(Placement {
                id: r.id,
                role: Role::Interactable,
                home: stand(&w, r.home)?,
                radius: 0.3,
                height: 1.8,
            });
        }
        for h in &hostiles {
            placements.push(Placement {
                id: h.id,
                role: Role::Hostile,
                home: stand(&w, h.home)?,
                radius: 0.3,
                height: 1.8,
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
        az::validate_population(&area)?;
        let bindings = residents
            .iter()
            .map(|r| Binding {
                id: r.id,
                kind: Kind::AuthoredBook,
                model: 0,
                scale: 1.,
                yaw: 0.,
            })
            .chain(hostiles.iter().map(|h| Binding {
                id: h.id,
                kind: if h.model == HUME_STANDIN {
                    Kind::BundledHumeHostile
                } else {
                    Kind::RegisteredCreature
                },
                model: h.model,
                scale: 1.,
                yaw: 0.,
            }))
            .collect::<Vec<_>>();
        let hume = hostiles.iter().any(|h| h.model == HUME_STANDIN);
        let visual = area_presentation::Definition::new_with_hume(
            &area,
            0,
            if hume { b.character.identity()? } else { 0 },
            bindings,
        )?;
        let mut models = hostiles
            .iter()
            .map(|h| h.model)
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
                let file =
                    rig_file(m).ok_or(format!("{} uses an unexpected rig {m:016x}", zone.name))?;
                registry += &format!("{m:016x}\t{file}\n");
            }
            Some(registry)
        };
        for a in area.actors() {
            let near = |p: Vec3| a.home.distance(p);
            if near(spawn) < 12. {
                return Err(format!("{} {} crowds the spawn", zone.name, a.name));
            }
            println!(
                "PASS {} {} {:#010x} row {} {:?} at {:?}; spawn {:.1}m",
                zone.name,
                if a.role == Role::Hostile {
                    "hostile"
                } else {
                    "resident"
                },
                a.id,
                a.source_row,
                a.role,
                a.home.to_array(),
                near(spawn)
            );
        }
        println!(
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}; {} actors",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source,
            area.actors().len()
        );
        worlds.insert(zone.area, w);
        staged.push(Staged {
            zone,
            bin: raw,
            area,
            visual,
            registry,
        });
    }
    let mut world_of = |area: u16| -> Result<(), String> {
        if worlds.contains_key(&area) {
            return Ok(());
        }
        let path = bundles.get(&area).ok_or("Area missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        worlds.insert(area, collision(&b));
        Ok(())
    };
    for (_, source, destination, _) in rows() {
        world_of(source)?;
        world_of(destination)?;
    }
    for a in &ch5::DEVICES {
        world_of(a.area)?;
    }
    let all_populations = || populations.iter().chain(staged.iter().map(|s| &s.area));
    // The 28G devices stand on their floor, clear of every population actor
    // and of every other registered session actor of their scene.
    for d in &ch5::DEVICES {
        let hosts = all_populations()
            .filter(|p| p.binding().scene == d.scene && p.binding().area_ordinal == d.area)
            .collect::<Vec<_>>();
        let [host] = hosts.as_slice() else {
            return Err(format!("{} needs exactly one host area", d.name));
        };
        let w = worlds.get(&d.area).ok_or("Device world")?;
        let home = stand(w, d.home)?;
        if let Some(a) = host
            .actors()
            .iter()
            .find(|a| a.id == d.id || a.home.distance(home) < 3.)
        {
            return Err(format!(
                "{} crowds population actor {} ({:#010x}) at {:?}",
                d.name,
                a.name,
                a.id,
                a.home.to_array()
            ));
        }
        let others = world_core::session_actors::REGISTRY
            .iter()
            .flat_map(|t| t.actors.iter())
            .filter(|o| o.scene == d.scene && o.id != d.id)
            .map(|o| o.home.distance(home))
            .fold(f32::INFINITY, f32::min);
        if others < 3. {
            return Err(format!("{} crowds another session actor", d.name));
        }
        println!(
            "PASS session actor {} ({:#010x}, area {} row {}) at {:?}; nearest other session actor {others:.1}m",
            d.name,
            d.id,
            d.area,
            d.row,
            home.to_array()
        );
    }

    // 5. Connections (validated before anything is written): predecessor
    // rows unchanged, plus the new rows.
    populations.extend(staged.iter().map(|s| s.area.clone()));
    if !ch5::validate_chapter_five(&populations)?
        || !ch4::validate_chapter_four(&populations)?
        || !ch3::validate_chapter_three(&populations)?
        || !ch2::validate_chapter_two(&populations)?
        || !az::validate_chapter_one(&populations)?
        || !az::missions_in(&populations)?
    {
        return Err("The new stage does not carry the 28G shape".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Treasures of Aht Urhgan (28G, world_core::toau_chapter_five::Route): on foot\n# Bhaflau Thickets <-> the Jade Sepulcher and Arrapago Reef <-> Talacca Cove; host-only\n# (taken at their devices, refused on foot) Caedarva Mire <-> Periqia, a stand-in for\n# the Dvucca Isle Staging Point's Runic Seal. Planes and arrivals are authored on\n# collision-supported ground, not decoded retail positions.\n");
    for (_, _, _, row) in rows() {
        connections.push_str(&row);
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
    graph.validate_aht_urhgan_passages(&scenes)?;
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
    let nearest = |area: u16, p: Vec3| {
        populations
            .iter()
            .filter(|a| a.binding().area_ordinal == area)
            .flat_map(|a| a.actors())
            .map(|a| a.home.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    for (label, source, destination, row) in rows() {
        let exit = graph.typed_edge(&row).ok_or("Passage row missing")?;
        let from = worlds.get(&source).ok_or("Source world")?;
        let to = worlds.get(&destination).ok_or("Destination world")?;
        let approach = stand(from, exit.source_approach_hint())?;
        let arrival = stand(to, exit.arrival_hint().0)?;
        let (a, b) = (nearest(source, approach), nearest(destination, arrival));
        if a < 12. || b < 12. {
            return Err(format!("Passage {label} crowds an actor"));
        }
        println!(
            "PASS passage {label}: approach {:?} arrival {:?} heading {}; nearest actor {a:.1}m / {b:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    // 6. New stage: r7 carried byte for byte except its route and area
    // catalogs; the zones, rows and a staging note added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG || CONNECTIONS.contains(&name.as_str()) {
            continue;
        }
        if ch5::ZONES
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
        let creatures = match &s.registry {
            Some(registry) => {
                std::fs::write(file("creatures"), registry).map_err(|e| e.to_string())?;
                let parsed = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
                let b = ExplorationBundle::read(&file("bin"))?;
                s.visual.validate_registry(
                    &s.area,
                    b.creature.as_ref(),
                    Some(&b.character),
                    &parsed,
                )?;
                file("creatures").display().to_string()
            }
            None => "-".into(),
        };
        rows_out.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
        ));
    }
    if !same_bytes(
        &base.join(content_policies::TOAU.name),
        &out.join(content_policies::TOAU.name),
    )? {
        return Err("Carried toau.rules differs".into());
    }

    for copy in CONNECTIONS {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows_out.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Treasures of Aht Urhgan chapter five stage (checkpoint 28G), not a published release.\nPredecessor stage: {}\nCandidate: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and notes copied) except its route catalogs ({}), which keep every predecessor row and gain the 28G rows, and its area catalog, whose rows into the predecessor are re-pointed here (every other row is verbatim). toau.rules is unchanged.\nAdded: the Jade Sepulcher (owned ROM4/0/20.DAT), Periqia (owned ROM4/0/9.DAT) and Talacca Cove (owned ROM4/0/10.DAT), see the candidate's IDENTIFICATION.md; their spawns (Periqia's authored: its bake's prototype scout check fails round the bounds centre); the Ornamental Door, an Iron Gate, the Rock Slab and a blank target; Puppet in Peril's Lancelord Gaheel Ja (owned Mamool Ja rig), Shades of Vengeance's three K23H1-LAMIA (owned Lamia rig) and Legacy of the Lost's Gessho with three clones (Hume stand-in), each hidden until opened, no EXP or gil; field hostiles in Periqia (Qutrub, Lamia Toxophilite) and Talacca Cove (two Imp Bandsmen) on owned rows bound to toau-enemies.txt (authored stats) on owned rigs already in models/.\nRoutes: Bhaflau Thickets <-> the Jade Sepulcher and Arrapago Reef <-> Talacca Cove on foot; Caedarva Mire <-> Periqia host-only at a Runic Seal and the Rune of Release (session actors), a stand-in for the Dvucca Isle Staging Point. No earlier population changes. All planes, arrivals and placements are authored on sampled collision floor, not decoded retail positions.\nMissions: Treasures of Aht Urhgan 29 to 37 (29 Puppet in Peril, 31 Shades of Vengeance and 35 Legacy of the Lost real fights in the AHT battlefield ledger, indices 3 to 5); the line stops at 38 Stirrings of War. No save-format change (save149/journal131 as 28B). No profiles were opened.\n", base.display(), candidate.display(), CONNECTIONS.join(", "))).map_err(|e| e.to_string())?;
    println!(
        "PASS Treasures of Aht Urhgan chapter five stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
