//! Chains of Promathia chapters 6 and 7 stage (checkpoint 27I). Reads the
//! 122-area `cop-working-r10` stage, never changes it, and writes a NEW
//! catalog directory that carries every r10 file byte for byte (zone
//! bundles, models and caches by hard link; sidecars, rules and route
//! catalogs) and adds no zone. It adds:
//! - the extended shapes of three existing populations
//!   (`world_core::promathia_zones::LATE_ZONES`), as new sidecars
//!   (`<stem>-cop7.area/.presentation/.creatures`; the r10 sidecars are
//!   carried but no longer listed): Misareaux Coast's Dilapidated Gate,
//!   Storage Compartment, three Warders and Boggelmann; Carpenters'
//!   Landing's "???", Cryptonberry Executor and three Assassins; Sealion's
//!   Den's Airship Door, Iron Gate, five Mammet-22 Zeta, Omega, Ultima and
//!   Tenzen. Every r10 actor is kept exactly (same identity, source and
//!   home), and every new one stands on level collision-supported floor;
//! - Tenzen's owned rig (`models/tenzen.creature`, `tenz` model 1182 from the
//!   `cop-ch67-candidate-r1` rig check), hard-linked after an identity check;
//!   the doll and tonberry rigs are carried from r10.
//!
//! It also checks the two chapters 6 and 7 session actors
//! (`cop_missions::CHAPTERS_SIX_SEVEN_SESSION_ACTORS`: the Marble Bridge door
//! in Upper Jeuno and Mathilde's Son in Selbina) against their host's owned
//! table, collision floor, population and exits. No passage is added.
//!
//! Rows that pointed into r10 are re-pointed here; every other row is kept
//! verbatim. Never opens profiles. FFXI_DATA_DIR is read only for the owned
//! name tables.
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
    content_policies, cop_missions,
    promathia_zones::{self as pz, LATE_ZONES, TENZEN_MODEL},
    zilart_zones::{DOLL_MODEL, HUME_STANDIN, TONBERRY_MODEL},
};

const AREAS: usize = 122;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const PREDECESSOR_NOTE: &str = "COP-THREE-PATHS-STAGING.txt";
const NOTE: &str = "COP-CHAPTERS-SIX-SEVEN-STAGING.txt";
const TENZEN_FILE: &str = "models/tenzen.creature";
/// The rigs the new opponents use: (identity, stage file). The doll and
/// tonberry rigs are carried by r10; Tenzen's is new.
const RIGS: [(u64, &str); 3] = [
    (DOLL_MODEL, "models/doll.creature"),
    (TONBERRY_MODEL, "models/tonberry.creature"),
    (TENZEN_MODEL, TENZEN_FILE),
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
/// Travellers and actors: the standing rule.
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
/// Every session actor of every Promathia capability.
fn session_actors() -> Vec<cop_missions::SessionActor> {
    cop_missions::SESSION_ACTORS
        .iter()
        .chain(&cop_missions::SPIRE_ENTRANCES)
        .chain(&cop_missions::CHAPTER_THREE_SPEAKERS)
        .chain(&[cop_missions::MAW_ENTRANCE])
        .chain(&cop_missions::CHAPTER_FOUR_SESSION_ACTORS)
        .chain(&cop_missions::CHAPTER_FIVE_SESSION_ACTORS)
        .chain(&cop_missions::THREE_PATHS_SESSION_ACTORS)
        .chain(&cop_missions::CHAPTERS_SIX_SEVEN_SESSION_ACTORS)
        .copied()
        .collect()
}
struct Staged {
    row: usize,
    index: usize,
    stem: String,
    area: Definition,
    visual: area_presentation::Definition,
    registry: Option<String>,
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_cop_chapters_six_seven COP_R10_STAGE TENZEN_RIG NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let tenzen_rig = canonical(Path::new(&args[1]))?;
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
        || tenzen_rig.starts_with(&out)
        || tenzen_rig.starts_with(&base)
    {
        return Err("The predecessor stage and the rig candidate stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(content_policies::COP.name).is_file()
        || base.join(NOTE).exists()
    {
        return Err("Predecessor must be the cop-working-r10 three paths stage".into());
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

    // 2. Predecessor catalog: every row parsed; rows into r10 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    let mut row_of = BTreeMap::new();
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
        bundles.insert(b.area_ordinal, PathBuf::from(f[1]));
        row_of.insert(
            b.area_ordinal,
            (rows.len(), populations.len(), line.to_owned()),
        );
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
            "Expected the {AREAS}-area cop-working-r10 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_spires(&populations)?
        || !pz::validate_chapter_two(&populations)?
        || !pz::validate_chapter_three(&populations)?
        || !pz::validate_chapter_four(&populations)?
        || !pz::validate_chapter_five(&populations)?
        || !pz::validate_louverance(&populations)?
        || !pz::validate_ulmia(&populations)?
        || pz::validate_late(&populations)?
    {
        return Err(
            "Predecessor must carry the Spires, chapters 2 to 5 and the three paths, and no chapter 6 or 7 content"
                .into(),
        );
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    let routes = world_host::connections::Graph::parse(predecessor_connections.as_bytes())?;
    // The carried rigs, and the new one.
    for (model, file) in RIGS {
        let source = if file == TENZEN_FILE {
            if base.join(file).exists() {
                return Err(format!("Predecessor already carries {file}"));
            }
            tenzen_rig.clone()
        } else {
            base.join(file)
        };
        let creature = Creature::read(&source)?;
        if creature.identity()? != model {
            return Err(format!("{} rig identity differs", source.display()));
        }
        println!("PASS rig {model:016x} {file} ({})", source.display());
    }
    let sessions = session_actors();

    // 3. Each extended zone: the r10 population exactly as it was, plus the
    // chapters 6 and 7 residents and opponents on level floor, clear of the
    // spawn, every actor, every session actor and every exit and arrival.
    let mut staged = Vec::new();
    for zone in LATE_ZONES {
        let (row, index, line) = row_of
            .get(&zone.area)
            .ok_or(format!("Predecessor lacks {}", zone.name))?
            .clone();
        let cols = line.split('\t').collect::<Vec<_>>();
        let old = populations[index].clone();
        let bin = bundles.get(&zone.area).ok_or("Bundle")?.clone();
        let b = ExplorationBundle::read(&bin)?;
        if b.zone != zone.scene {
            return Err(format!("{} bundle scene differs", zone.name));
        }
        let w = collision(&b);
        let spawn = old.spawn().ok_or("Spawn")?;
        let entities = read(
            zone.entity_slot() as usize,
            formats::entity_names::MAX_BYTES,
        )?;
        let mut placements = old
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
        let near_exit = |home: Vec3, m: f32| {
            routes.edges().iter().any(|e| {
                (e.source() == zone.scene && e.source_approach_hint().distance(home) < m)
                    || (e.destination() == zone.scene && e.arrival_hint().0.distance(home) < m)
            })
        };
        let near_session = |home: Vec3| {
            sessions
                .iter()
                .any(|s| s.scene == zone.scene && s.home.distance(home) < 3.)
        };
        let mut added = Vec::new();
        for r in pz::late_residents(zone.area) {
            let home = feet(&w, r.home)?;
            if home.distance(spawn) < 3.
                || placements.iter().any(|p| p.home.distance(home) < 3.)
                || near_session(home)
                || near_exit(home, 3.)
            {
                return Err(format!("{} {} crowds", zone.name, r.name));
            }
            placements.push(Placement {
                id: r.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            });
            added.push(Binding {
                id: r.id,
                kind: Kind::AuthoredBook,
                model: 0,
                scale: 1.,
                yaw: 0.,
            });
        }
        for h in pz::late_foes(zone.area) {
            let home = feet(&w, h.home)?;
            // Hidden until their battlefield opens, so the small deck of
            // Sealion's Den allows 4 m from the spawn; field hostiles of the
            // zone stay 12 m away.
            let field = pz::field_hostiles(zone.area);
            if home.distance(spawn) < 4.
                || placements.iter().any(|p| p.home.distance(home) < 3.)
                || field.iter().any(|f| f.home.distance(home) < 12.)
                || near_session(home)
                || near_exit(home, 6.)
            {
                return Err(format!("{} {:#010x} crowds", zone.name, h.id));
            }
            placements.push(Placement {
                id: h.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            });
            added.push(Binding {
                id: h.id,
                kind: if h.model == HUME_STANDIN {
                    Kind::BundledHumeHostile
                } else {
                    Kind::RegisteredCreature
                },
                model: h.model,
                scale: 1.,
                yaw: 0.,
            });
        }
        let next = area::convert_with_spawn(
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
        area::verify_sources(&next, &entities, &names)?;
        next.validate_scene(b.zone, &w)?;
        world_core::landscapes::validate(&next)?;
        world_core::enemies::builtin()?.validate_area(&next)?;
        world_core::battle_group::builtin()?.validate_area(&next)?;
        pz::validate_population(&next)?;
        old.validate_extension(&next)?;
        if !pz::is_late_shape(&next)
            || old.actors().iter().any(|a| next.actor(a.id) != Some(a))
            || next.binding() != old.binding()
            || next.spawn() != old.spawn()
        {
            return Err(format!("{} r10 population changed", zone.name));
        }
        let old_visual = area_presentation::read(
            &base.join(Path::new(cols[4]).file_name().ok_or("Presentation")?),
            &old,
        )?;
        let hume = pz::late_foes(zone.area)
            .iter()
            .any(|h| h.model == HUME_STANDIN);
        let visual = if hume && old_visual.hume() == 0 {
            let mut bindings = old_visual.bindings().to_vec();
            bindings.extend(added);
            area_presentation::Definition::new_with_hume(
                &next,
                old_visual.bat(),
                b.character.identity()?,
                bindings,
            )?
        } else {
            old_visual.extend(&old, &next, &added)?
        };
        let mut registry = BTreeMap::new();
        if cols[7] != "-" {
            let text = std::fs::read_to_string(
                base.join(Path::new(cols[7]).file_name().ok_or("Registry")?),
            )
            .map_err(|e| e.to_string())?;
            for l in text.lines().skip(1) {
                let (id, file) = l.split_once('\t').ok_or("Registry row")?;
                registry.insert(
                    u64::from_str_radix(id, 16).map_err(|e| e.to_string())?,
                    file.to_owned(),
                );
            }
        }
        for h in pz::late_foes(zone.area)
            .iter()
            .filter(|h| h.model != HUME_STANDIN)
        {
            let (_, file) = RIGS
                .iter()
                .find(|(id, _)| *id == h.model)
                .ok_or(format!("{} uses an unexpected rig", zone.name))?;
            registry.insert(h.model, (*file).to_owned());
        }
        let registry = (!registry.is_empty()).then(|| {
            registry
                .iter()
                .fold(String::from("FFXI_CREATURES_V1\n"), |s, (id, file)| {
                    s + format!("{id:016x}\t{file}\n").as_str()
                })
        });
        let enemies = world_core::enemies::builtin()?;
        for r in pz::late_residents(zone.area) {
            let a = next.actor(r.id).ok_or("Converted resident")?;
            println!(
                "PASS {} resident {:#010x} row{} {:?} at {:?}",
                zone.name,
                r.id,
                a.source_row,
                a.name,
                a.home.to_array()
            );
        }
        for h in pz::late_foes(zone.area) {
            let a = next.actor(h.id).ok_or("Converted opponent")?;
            let def = enemies.actor(h.id)?;
            println!(
                "PASS {} opponent {:#010x} row{} {:?} enemy {} level{} hp{} exp{} gil{} {} at {:?}",
                zone.name,
                h.id,
                a.source_row,
                a.name,
                def.reference.id,
                def.level,
                def.hp,
                def.base_exp,
                def.gil,
                if h.model == HUME_STANDIN {
                    "hume-standin".to_owned()
                } else {
                    format!("model {:016x}", h.model)
                },
                a.home.to_array()
            );
        }
        println!(
            "PASS {} ({}): the {} r10 actors unchanged; {} actors in the extended shape",
            zone.name,
            zone.area,
            old.actors().len(),
            next.actors().len()
        );
        let stem = Path::new(cols[2])
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("Area stem")?;
        populations[index] = next.clone();
        staged.push(Staged {
            row,
            index,
            stem: format!("{stem}-cop7"),
            area: next,
            visual,
            registry,
        });
    }
    if !pz::validate_late(&populations)? {
        return Err("The extended populations are not complete".into());
    }

    // 3b. The chapters 6 and 7 session actors: owned row and name of their
    // host's own table; on the host's collision floor (the authority's
    // re-grounding rule, and a level footprint), clear of every population
    // actor and of every exit and arrival there.
    for a in &cop_missions::CHAPTERS_SIX_SEVEN_SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [host] = hosts.as_slice() else {
            return Err(format!("{} needs exactly one host area", a.name));
        };
        let bytes = read(6720 + usize::from(a.area), formats::entity_names::MAX_BYTES)?;
        let table =
            formats::entity_names::EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
        if !table
            .rows()
            .iter()
            .any(|r| r.row == a.row as usize && r.id == a.id && r.name_bytes == a.name.as_bytes())
        {
            return Err(format!(
                "{} is not owned row {} of its table",
                a.name, a.row
            ));
        }
        let path = bundles.get(&a.area).ok_or("Session host bundle")?;
        let w = collision(&ExplorationBundle::read(path)?);
        let g = w
            .ground(Vec2::new(a.home.x, a.home.z), a.home.y + 0.6)
            .filter(|g| (g.height - a.home.y).abs() <= 0.6)
            .ok_or(format!("{} has no supported floor", a.name))?;
        if !w.can_stand(a.home.with_y(g.height), 0.3) {
            return Err(format!("{} cannot stand", a.name));
        }
        feet(&w, a.home)?;
        let crowd = host
            .actors()
            .iter()
            .map(|x| x.home.distance(a.home))
            .fold(f32::INFINITY, f32::min);
        if crowd < 3. || host.actor(a.id).is_some() {
            return Err(format!("{} crowds a population actor", a.name));
        }
        let near_exit = routes.edges().iter().any(|e| {
            (e.source() == a.scene && e.source_approach_hint().distance(a.home) < 3.)
                || (e.destination() == a.scene && e.arrival_hint().0.distance(a.home) < 3.)
        });
        if near_exit {
            return Err(format!("{} crowds an exit or arrival", a.name));
        }
        println!(
            "PASS session actor {} {:#010x} row{} area {} at {:?} floor {:.3}; nearest population actor {crowd:.1}m",
            a.name,
            a.id,
            a.row,
            a.area,
            a.home.to_array(),
            g.height
        );
    }

    // 4. Whole-catalog checks: every chapter and path, the arenas and the
    // carried route catalog.
    if !pz::validate_ulmia(&populations)?
        || !pz::validate_louverance(&populations)?
        || !pz::validate_chapter_five(&populations)?
        || !pz::validate_chapter_four(&populations)?
        || !pz::validate_chapter_three(&populations)?
        || !pz::validate_chapter_two(&populations)?
        || !pz::validate_spires(&populations)?
    {
        return Err("The new stage lacks a path of 5-3, chapter 5, 4, 3 or 2 or the Spires".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let graph = routes.with_kazham_services(&populations)?;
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

    // 5. New stage: r10 carried byte for byte (bundles, models and caches by
    // hard link) and the extended sidecars and Tenzen's rig added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG || name == PREDECESSOR_NOTE {
            continue;
        }
        if staged
            .iter()
            .any(|s| name.starts_with(&format!("{}.", s.stem)))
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
    std::fs::hard_link(&tenzen_rig, out.join(TENZEN_FILE)).map_err(|e| e.to_string())?;
    for s in &staged {
        let file = |x: &str| out.join(format!("{}.{x}", s.stem));
        area::write(&file("area"), &s.area)?;
        if area::read(&file("area"))? != s.area {
            return Err("Published area differs".into());
        }
        area_presentation::write(&file("presentation"), &s.visual)?;
        if area_presentation::read(&file("presentation"), &s.area)? != s.visual {
            return Err("Published presentation differs".into());
        }
        let mut cols = rows[s.row]
            .split('\t')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let b = ExplorationBundle::read(Path::new(&cols[1]))?;
        match &s.registry {
            Some(registry) => {
                std::fs::write(file("creatures"), registry).map_err(|e| e.to_string())?;
                let parsed = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
                s.visual.validate_registry(
                    &s.area,
                    b.creature.as_ref(),
                    Some(&b.character),
                    &parsed,
                )?;
                cols[7] = file("creatures").display().to_string();
            }
            None => {
                s.visual
                    .validate_models(&s.area, b.creature.as_ref(), Some(&b.character))?;
            }
        }
        cols[2] = file("area").display().to_string();
        cols[4] = file("presentation").display().to_string();
        rows[s.row] = cols.join("\t");
        if populations[s.index] != s.area {
            return Err("Staged population drifted".into());
        }
    }
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly these populations.
    let mut reread = Vec::new();
    for line in std::fs::read_to_string(out.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if !Path::new(f[2]).starts_with(&out) && Path::new(f[2]).starts_with(&base) {
            return Err("A row still points into the predecessor".into());
        }
        reread.push(area::read(Path::new(f[2]))?);
    }
    if reread != populations || !pz::validate_late(&reread)? {
        return Err("The written catalog differs".into());
    }
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia chapters 6 and 7 stage (checkpoint 27I), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and route catalogs copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim, except Misareaux Coast's, Carpenters' Landing's and Sealion's Den's, which now list their <stem>-cop7 sidecars (the r10 sidecars are carried but no longer listed). No zone and no passage is added.\nExtended populations (owned name-table identities, authored placements; every r10 actor unchanged): Misareaux Coast's Dilapidated Gate (row 313), Storage Compartment (row 316), Warder Aglaia, Euphrosyne and Thalia (rows 277-279, cached doll rig, construct-family STAND-IN) and Boggelmann (row 281, Hume STAND-IN); Carpenters' Landing's \"???\" (row 320), Cryptonberry Executor and three Assassins (rows 302-305, cached tonberry rig); Sealion's Den's Airship Door (row 127), Iron Gate (row 126), five Mammet-22 Zeta (rows 1-5, Hume STAND-IN), Omega and Ultima (rows 6-7, cached doll rig, STAND-INS) and Tenzen (row 22, owned rig). Every opponent is hidden until its battlefield opens and awards no EXP or gil (cop-enemies.txt, authored values).\nRig added: models/tenzen.creature ({}; owned tenz model 1182, ROM/151/126.DAT, exported owned-hidden-defeat; identity checked).\nSession actors (added at runtime with the chapters 6 and 7 capability, never part of a population): Upper Jeuno's Door:\"Marble Bridge\" (row 99) and Selbina's Mathilde's Son (row 27).\nMissions: Chains of Promathia 6-1 to 7-5; 6-2 A Place to Return, 6-4 One to be Feared, 7-4 Calm Before the Storm (Boggelmann and the Cryptonberries; Dalham in Bibiki Bay is not staged) and 7-5 The Warrior's Path are real fights. The line then stops at 8-1 Garden of Antiquity. Journals that visited one of the three extended zones in an earlier stage hold its old population identity and are refused on re-entering it. No profiles were opened.\n", base.display(), tenzen_rig.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia chapters 6 and 7 stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
