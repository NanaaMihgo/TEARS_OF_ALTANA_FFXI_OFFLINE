//! Treasures of Aht Urhgan chapter six stage (checkpoint 28H). Reads the
//! 141-area `toau-working-r8` stage, never changes it, and writes a NEW
//! catalog directory that carries every r8 file byte for byte (zone bundles,
//! models and caches by hard link; sidecars, rules and staging notes copied)
//! except its route catalogs, which keep every r8 row and gain the 28H rows,
//! and its area catalog, whose rows into r8 are re-pointed here; and adds:
//! - Nyzul Isle (`world_core::toau_chapter_six::ZONES`), hard-linked from its
//!   candidate bake in `toau-ch6-candidate-r1`, which must equal a bundle
//!   re-baked from this repository byte for byte (the reproducible pin: a
//!   plain `viewer --bake-zone`, 3.07M vertices under the bundle bound, so
//!   `--merge-identical-vertices` changes nothing), with exactly its
//!   authored population: the blank target, Path of Darkness's four
//!   Imperial Gear, three Imperial Gears and Amnaf, Nashmeira's Plea's
//!   Raubahn (twice), Razfahd and Alexander (every battlefield foe hidden
//!   until opened), a Psycheflayer and a Draugar (owned rows bound to
//!   `toau-enemies.txt`), re-grounded on the baked collision floor;
//! - the new owned Alexander rig (`toau_chapter_six::RIGS`, the
//!   `creature_cache owned-hidden-defeat` export) in `models/`, and Nyzul
//!   Isle's `.creatures` registry (the Soulflayer and armed-skeleton rigs are
//!   earlier exports already in `models/`; the Gears, Raubahn and Razfahd
//!   are the bundled Hume stand-in);
//! - the typed rows of `toau_chapter_six::Route` (the Alzadaal Undersea
//!   Ruins <-> Nyzul Isle, host-only), appended to the r8 route graph and its
//!   copies.
//!
//! `toau.rules` is carried unchanged: the 28H content is the catalog shape
//! (`toau_chapter_six::validate_chapter_six`), so `toau-working-r8` stays
//! valid. No earlier population changes: the stand-in's devices (a Runic
//! Portal in Alzadaal, the Rune of Transfer on Nyzul Isle) and the 28H
//! session speakers (Rodin-Comidin in Whitegate, the Wajaom Leypoint;
//! Pherimociel is Chains of Promathia's) are session actors, checked here on
//! their floor and clear of every population actor. Never opens profiles.
//! FFXI_DATA_DIR is read only for the owned zone DAT identity and the name
//! tables.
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
    content_policies, toau_chapter_five as ch5, toau_chapter_four as ch4,
    toau_chapter_six::{self as ch6, Route},
    toau_chapter_three as ch3, toau_chapter_two as ch2, toau_missions as tm,
    zilart_zones::HUME_STANDIN,
};

const AREAS: usize = 141;
const CATALOG: &str = "world-toau.areas";
const CONNECTIONS: [&str; 3] = [
    "world-toau.connections",
    "rank-ten.connections",
    "jungle.connections",
];
const PREDECESSOR_NOTE: &str = "TOAU-CHAPTER-FIVE-STAGING.txt";
const NOTE: &str = "TOAU-CHAPTER-SIX-STAGING.txt";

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
/// Any rig a 28H zone may use: the new Alexander rig and the 28C to 28F
/// ones already in the predecessor's `models/`.
fn rig_file(model: u64) -> Option<&'static str> {
    ch6::RIGS
        .iter()
        .map(|r| (r.0, r.1))
        .chain(ch4::RIGS.iter().map(|r| (r.0, r.1)))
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
    if args.len() != 4 {
        return Err("bake_toau_chapter_six TOAU_R8_STAGE CANDIDATE_DIR REBAKED_NYZUL_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let candidate = canonical(Path::new(&args[1]))?;
    let rebaked = canonical(Path::new(&args[2]))?;
    let out = Path::new(&args[3]);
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
    if rebaked.starts_with(&candidate) || rebaked.starts_with(&base) || rebaked.starts_with(&out) {
        return Err("The re-baked bundle must be a separate scratch bake".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || base.join(NOTE).exists()
        || std::fs::read(base.join(content_policies::TOAU.name)).map_err(|e| e.to_string())?
            != content_policies::TOAU.source.as_bytes()
    {
        return Err(
            "Predecessor must be the toau-working-r8 stage with the exact toau.rules".into(),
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
    ch6::validate_routes()?;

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

    // 2. Predecessor catalog: every row parsed; rows into r8 re-pointed.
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
            "Expected the {AREAS}-area toau-working-r8 catalog, found {}",
            populations.len()
        ));
    }
    if !az::missions_in(&populations)?
        || !az::validate_chapter_one(&populations)?
        || !ch2::validate_chapter_two(&populations)?
        || !ch3::validate_chapter_three(&populations)?
        || !ch4::validate_chapter_four(&populations)?
        || !ch5::validate_chapter_five(&populations)?
        || ch6::validate_chapter_six(&populations)?
    {
        return Err("Predecessor is not the 28G Aht Urhgan shape".into());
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
    if ch6::ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a 28H area".into());
    }
    // The r8 route shape: the 28D2 west bridge rows, the 28E to 28G rows.
    for row in [ch2::Route::NashmauToCaedarva, ch2::Route::CaedarvaToNashmau]
        .map(|r| r.row())
        .into_iter()
        .chain(ch3::Route::ALL.map(|r| r.row()))
        .chain(ch4::Route::ALL.map(|r| r.row()))
        .chain(ch5::Route::ALL.map(|r| r.row()))
    {
        if !predecessor_connections.lines().any(|l| l == row) {
            return Err("Predecessor is not the toau-working-r8 route shape".into());
        }
    }

    // 3. The rigs: every other 28H body is an owned conversion already carried by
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
    for (model, file, source, dat, mode) in ch6::RIGS {
        if base.join(file).exists() {
            return Err(format!("Predecessor already carries {file}"));
        }
        let creature = Creature::read(&candidate.join(source))?;
        if creature.identity()? != model {
            return Err(format!("{source} rig identity differs"));
        }
        println!("PASS rig {model:016x} {file} ({source}; {dat}, {mode})");
    }
    for h in ch6::ZONES.iter().flat_map(|z| {
        ch6::field_hostiles(z.area)
            .iter()
            .chain(ch6::battlefield_foes(z.area))
    }) {
        if h.model != HUME_STANDIN {
            let file = rig_file(h.model).ok_or(format!("{} has no carried rig", h.name))?;
            println!("PASS rig {:016x} {file} for {}", h.model, h.name);
        }
    }

    // 4. Each zone: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; exactly its residents and hostiles.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for zone in ch6::ZONES {
        let raw = candidate.join(format!("{}-raw.bin", zone.stem));
        // The reproducible pin: the candidate bundle equals a bundle
        // re-baked from this repository byte for byte.
        if !same_bytes(&raw, &rebaked)? {
            return Err(format!(
                "{} candidate bundle differs from the re-baked {}",
                zone.name,
                rebaked.display()
            ));
        }
        println!(
            "PASS {} bundle reproduced byte for byte by {}",
            zone.name,
            rebaked.display()
        );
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
        let residents = ch6::residents(zone.area);
        let hostiles = ch6::field_hostiles(zone.area)
            .iter()
            .chain(ch6::battlefield_foes(zone.area))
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
    for a in ch6::DEVICES.iter().chain(&ch6::SESSION_SPEAKERS[1..]) {
        world_of(a.area)?;
    }
    let all_populations = || populations.iter().chain(staged.iter().map(|s| &s.area));
    // The 28H devices and session speakers stand on their floor, clear of
    // every population actor and of every other registered session actor of
    // their scene (Pherimociel is Chains of Promathia's, checked there).
    for d in ch6::DEVICES.iter().chain(&ch6::SESSION_SPEAKERS[1..]) {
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
    if !ch6::validate_chapter_six(&populations)?
        || !ch5::validate_chapter_five(&populations)?
        || !ch4::validate_chapter_four(&populations)?
        || !ch3::validate_chapter_three(&populations)?
        || !ch2::validate_chapter_two(&populations)?
        || !az::validate_chapter_one(&populations)?
        || !az::missions_in(&populations)?
    {
        return Err("The new stage does not carry the 28H shape".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Treasures of Aht Urhgan (28H, world_core::toau_chapter_six::Route): host-only (taken\n# at their devices, refused on foot) the Alzadaal Undersea Ruins <-> Nyzul Isle, a\n# stand-in for the Nyzul Isle Staging Point. Planes and arrivals are authored on\n# collision-supported ground, not decoded retail positions.\n");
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

    // 6. New stage: r8 carried byte for byte except its route and area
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
        if ch6::ZONES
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
    for (_, file, source, ..) in ch6::RIGS {
        std::fs::hard_link(candidate.join(source), out.join(file)).map_err(|e| e.to_string())?;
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
    std::fs::write(out.join(NOTE), format!("Private Treasures of Aht Urhgan chapter six stage (checkpoint 28H), not a published release.\nPredecessor stage: {}\nCandidate: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and notes copied) except its route catalogs ({}), which keep every predecessor row and gain the 28H rows, and its area catalog, whose rows into the predecessor are re-pointed here (every other row is verbatim). toau.rules is unchanged.\nAdded: Nyzul Isle (owned ROM4/0/30.DAT), see the candidate's IDENTIFICATION.md. Its bundle is a plain bake (3,070,101 visual vertices, under the bundle bound) reproduced byte for byte from this repository ({}): viewer --bake-zone <root>/ROM4/0/30.DAT <bundle> [--merge-identical-vertices]; the flag changes nothing below the bound. Its spawn is authored in the staged north-west floor complex (the bake's spawn lies in a disjoint complex). The blank target ???; Path of Darkness's four Imperial Gear and three Imperial Gears (Hume stand-in: no owned Gears rig is confirmed) and Amnaf (owned Soulflayer rig), fought in waves; Nashmeira's Plea's Raubahn, his re-raise and Razfahd (Hume stand-in) and Alexander (owned Alexander rig, new in models/), one at a time; each hidden until opened, no EXP or gil; field hostiles (a Psycheflayer and a Draugar) on owned rows bound to toau-enemies.txt (authored stats) on owned rigs already in models/.\nRoutes: the Alzadaal Undersea Ruins <-> Nyzul Isle host-only at a Runic Portal and the Rune of Transfer (session actors), a stand-in for the Nyzul Isle Staging Point. Session speakers: Rodin-Comidin (Whitegate) and the Wajaom Leypoint; Pherimociel (Ru'Lude Gardens) is the Chains of Promathia speaker. No earlier population changes. All planes, arrivals and placements are authored on sampled collision floor, not decoded retail positions.\nMissions: Treasures of Aht Urhgan 38 to 44 (42 Path of Darkness and 44 Nashmeira's Plea real fights in the AHT battlefield ledger, indices 6 and 7); the line stops at 45 Ragnarok. No save-format change (save149/journal131 as 28B). No profiles were opened.\n", base.display(), candidate.display(), CONNECTIONS.join(", "), rebaked.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Treasures of Aht Urhgan chapter six stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
