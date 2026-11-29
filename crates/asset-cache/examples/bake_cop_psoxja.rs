//! Chains of Promathia Pso'Xja stage (checkpoint 27O). Reads the 126-area
//! `cop-working-r16` stage, never changes it, and writes a NEW catalog
//! directory that carries every r16 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules and route catalogs copied) and
//! adds no zone. It adds:
//! - Pso'Xja's extended shape (`world_core::promathia_zones::is_psoxja_shape`)
//!   as new sidecars (`psoxja-cop5.area/.presentation/.creatures`; the r16
//!   sidecars are carried but no longer listed): its four 27E field hostiles
//!   kept exactly, four field gargoyles (`PSOXJA_GARGOYLES`, owned rows 1-4)
//!   and Nunyunuwi (`NUNYUNUWI_FOES`, owned row 281, hidden until the Stone
//!   Door opens his battlefield), each on level collision-supported floor;
//! - the owned `ston` rigs (`models/gargoyle-*.creature`, monster models
//!   1056, 1058, 1060 and 1062) and the owned `gole` rig 305
//!   (`models/golem.creature`), hard-linked from the rig candidate after an
//!   identity check. They convert only since the 27O texture-walker fix.
//!
//! No passage changes. Rows that pointed into r16 are re-pointed here; every
//! other row is kept verbatim. Never opens profiles. FFXI_DATA_DIR is read
//! only for the owned name tables.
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
    content_policies::{self, COP_TELEPORTS},
    cop_missions,
    promathia_zones::{self as pz, GARGOYLE_MODELS, GOLEM_MODEL, PSOXJA},
};

const AREAS: usize = 126;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const PREDECESSOR_NOTE: &str = "COP-TELEPORTS-STAGING.txt";
const NOTE: &str = "COP-PSOXJA-STAGING.txt";
const STEM: &str = "psoxja-cop5";
/// The new rigs: (identity, stage file, candidate file).
const RIGS: [(u64, &str, &str); 5] = [
    (
        GARGOYLE_MODELS[0],
        "models/gargoyle-orkstone.creature",
        "ston-1056.creature",
    ),
    (
        GARGOYLE_MODELS[1],
        "models/gargoyle-kameston.creature",
        "ston-1058.creature",
    ),
    (
        GARGOYLE_MODELS[2],
        "models/gargoyle-yagston.creature",
        "ston-1060.creature",
    ),
    (
        GARGOYLE_MODELS[3],
        "models/gargoyle-gobst.creature",
        "ston-1062.creature",
    ),
    (GOLEM_MODEL, "models/golem.creature", "gole-305.creature"),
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
/// Every Promathia session actor that can stand in Pso'Xja.
fn session_actors() -> Vec<cop_missions::SessionActor> {
    cop_missions::CHAPTER_FIVE_SESSION_ACTORS
        .iter()
        .chain(&cop_missions::THREE_PATHS_SESSION_ACTORS)
        .copied()
        .filter(|a| a.scene == PSOXJA.scene && a.area == PSOXJA.area)
        .collect()
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err(
            "bake_cop_psoxja COP_R16_STAGE RIG_CANDIDATE_DIR NEW_STAGE_DIR; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let rigs = canonical(Path::new(&args[1]))?;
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
    if base == out || out.starts_with(&base) || rigs.starts_with(&base) || rigs.starts_with(&out) {
        return Err("The predecessor stage and the rig candidate stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(COP_TELEPORTS.name).is_file()
        || base.join(NOTE).exists()
        || base.join(format!("{STEM}.area")).exists()
    {
        return Err("Predecessor must be the cop-working-r16 stage".into());
    }
    for (file, source) in [
        (content_policies::COP, "cop-policy.txt"),
        (content_policies::COP_DAWN, "cop-dawn-policy.txt"),
    ] {
        if !same_bytes(
            &base.join(file.name),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../world-core/content/campaign")
                .join(source)
                .as_path(),
        )? {
            return Err(format!("Predecessor {} differs from the policy", file.name));
        }
    }
    if std::fs::read(base.join(COP_TELEPORTS.name)).map_err(|e| e.to_string())?
        != COP_TELEPORTS.source.as_bytes()
    {
        return Err("Predecessor cop-teleports.rules differs from the policy".into());
    }
    content_policies::validate_definition()?;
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

    // 2. Predecessor catalog: every row parsed; rows into r16 re-pointed.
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
            "Expected the {AREAS}-area cop-working-r16 catalog, found {}",
            populations.len()
        ));
    }
    let every_chapter = |p: &[world_core::area::Definition]| -> Result<bool, String> {
        Ok(pz::validate_bibiki(p)?
            && pz::validate_chapter_eight(p)?
            && pz::validate_late(p)?
            && pz::validate_ulmia(p)?
            && pz::validate_louverance(p)?
            && pz::validate_chapter_five(p)?
            && pz::validate_chapter_four(p)?
            && pz::validate_chapter_three(p)?
            && pz::validate_chapter_two(p)?
            && pz::validate_spires(p)?)
    };
    if !every_chapter(&populations)? || pz::validate_psoxja(&populations)? {
        return Err(
            "Predecessor must carry every Promathia chapter through 8 and Pso'Xja's 27E shape"
                .into(),
        );
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let routes = world_host::connections::Graph::parse(
        std::fs::read_to_string(base.join(CONNECTIONS))
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    // The new rigs: absent from r16, identity-checked in the candidate.
    for (model, file, candidate) in RIGS {
        if base.join(file).exists() {
            return Err(format!("Predecessor already carries {file}"));
        }
        let creature = Creature::read(&rigs.join(candidate))?;
        if creature.identity()? != model {
            return Err(format!("{candidate} rig identity differs"));
        }
        println!("PASS rig {model:016x} {file} ({candidate})");
    }

    // 3. Pso'Xja: the r16 population exactly as it was, plus the gargoyles
    // and Nunyunuwi on level floor, clear of the spawn, every actor, the
    // session actors and every exit and arrival.
    let (row, index, line) = row_of
        .get(&PSOXJA.area)
        .ok_or("Predecessor lacks Pso'Xja")?
        .clone();
    let cols = line.split('\t').collect::<Vec<_>>();
    let old = populations[index].clone();
    let bin = bundles.get(&PSOXJA.area).ok_or("Bundle")?.clone();
    let b = ExplorationBundle::read(&bin)?;
    if b.zone != PSOXJA.scene {
        return Err("Pso'Xja bundle scene differs".into());
    }
    let w = collision(&b);
    let spawn = old.spawn().ok_or("Spawn")?;
    let entities = read(
        PSOXJA.entity_slot() as usize,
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
    let exit_distance = |home: Vec3| {
        routes
            .edges()
            .iter()
            .filter_map(|e| {
                if e.source() == PSOXJA.scene {
                    Some(e.source_approach_hint().distance(home))
                } else if e.destination() == PSOXJA.scene {
                    Some(e.arrival_hint().0.distance(home))
                } else {
                    None
                }
            })
            .fold(f32::INFINITY, f32::min)
    };
    let sessions = session_actors();
    if sessions.len() != 2 {
        return Err("Expected the Stone Door and the Avatar Gate in Pso'Xja".into());
    }
    let session_distance = |home: Vec3| {
        sessions
            .iter()
            .map(|s| s.home.distance(home))
            .fold(f32::INFINITY, f32::min)
    };
    let mut added = Vec::new();
    let mut report = Vec::new();
    for (hidden, h) in pz::psoxja_foes(PSOXJA.area)
        .iter()
        .map(|h| (false, h))
        .chain(pz::psoxja_opponents(PSOXJA.area).iter().map(|h| (true, h)))
    {
        let home = feet(&w, h.home)?;
        let nearest = placements
            .iter()
            .map(|p| p.home.distance(home))
            .fold(f32::INFINITY, f32::min);
        let (spawn_d, exit_d, session_d) = (
            home.distance(spawn),
            exit_distance(home),
            session_distance(home),
        );
        // Field hostiles: 15 m from the spawn, 12 m from exits and arrivals,
        // 8 m from the session actors and every other actor. Nunyunuwi is
        // hidden until his battlefield opens: 6 m from exits, 3 m from the
        // Stone Door, 12 m from every field hostile.
        let crowded = if hidden {
            let field = old
                .actors()
                .iter()
                .map(|a| a.home)
                .chain(pz::psoxja_foes(PSOXJA.area).iter().map(|g| g.home))
                .map(|p| p.distance(home))
                .fold(f32::INFINITY, f32::min);
            spawn_d < 4. || nearest < 3. || field < 12. || session_d < 3. || exit_d < 6.
        } else {
            spawn_d < 15. || nearest < 8. || session_d < 8. || exit_d < 12.
        };
        if crowded {
            return Err(format!(
                "Pso'Xja {:#010x} crowds: spawn {spawn_d:.1} actor {nearest:.1} session {session_d:.1} exit {exit_d:.1}",
                h.id
            ));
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
            kind: Kind::RegisteredCreature,
            model: h.model,
            scale: 1.,
            yaw: 0.,
        });
        report.push(format!(
            "spawn {spawn_d:.1}m, nearest actor {nearest:.1}m, session actor {session_d:.1}m, exit/arrival {exit_d:.1}m"
        ));
    }
    let next = area::convert_with_spawn(
        SourceBinding {
            scene: b.zone,
            area_ordinal: PSOXJA.area,
            entity_slot: PSOXJA.entity_slot(),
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
    if !pz::is_psoxja_shape(&next)
        || old.actors().iter().any(|a| next.actor(a.id) != Some(a))
        || next.binding() != old.binding()
        || next.spawn() != old.spawn()
    {
        return Err("Pso'Xja r16 population changed".into());
    }
    let old_visual = area_presentation::read(
        &base.join(Path::new(cols[4]).file_name().ok_or("Presentation")?),
        &old,
    )?;
    let visual = old_visual.extend(&old, &next, &added)?;
    let mut registry = BTreeMap::new();
    if cols[7] != "-" {
        let text =
            std::fs::read_to_string(base.join(Path::new(cols[7]).file_name().ok_or("Registry")?))
                .map_err(|e| e.to_string())?;
        for l in text.lines().skip(1) {
            let (id, file) = l.split_once('\t').ok_or("Registry row")?;
            registry.insert(
                u64::from_str_radix(id, 16).map_err(|e| e.to_string())?,
                file.to_owned(),
            );
        }
    }
    for (model, file, _) in RIGS {
        registry.insert(model, file.to_owned());
    }
    let registry = registry
        .iter()
        .fold(String::from("FFXI_CREATURES_V1\n"), |s, (id, file)| {
            s + format!("{id:016x}\t{file}\n").as_str()
        });
    let enemies = world_core::enemies::builtin()?;
    for (h, distances) in pz::psoxja_foes(PSOXJA.area)
        .iter()
        .chain(pz::psoxja_opponents(PSOXJA.area))
        .zip(&report)
    {
        let a = next.actor(h.id).ok_or("Converted hostile")?;
        let def = enemies.actor(h.id)?;
        println!(
            "PASS Pso'Xja hostile {:#010x} row{} {:?} enemy {} level{} hp{} exp{} gil{} model {:016x} at {:?}; {distances}",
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
        "PASS Pso'Xja ({}): the {} r16 actors unchanged; {} actors in the extended shape",
        PSOXJA.area,
        old.actors().len(),
        next.actors().len()
    );
    populations[index] = next.clone();
    if !every_chapter(&populations)? || !pz::validate_psoxja(&populations)? {
        return Err("The extended Pso'Xja population is not admitted".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let graph = routes.with_kazham_services(&populations)?;
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_promathia_passages(&scenes)?;
    if !graph
        .inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?
        .is_empty()
    {
        return Err("Catalog area lacks outward/return access".into());
    }

    // 4. New stage: r16 carried byte for byte, the sidecars and rigs added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG {
            continue;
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
    for (_, file, candidate) in RIGS {
        std::fs::hard_link(rigs.join(candidate), out.join(file)).map_err(|e| e.to_string())?;
    }
    let file = |x: &str| out.join(format!("{STEM}.{x}"));
    area::write(&file("area"), &next)?;
    if area::read(&file("area"))? != next {
        return Err("Published area differs".into());
    }
    area_presentation::write(&file("presentation"), &visual)?;
    if area_presentation::read(&file("presentation"), &next)? != visual {
        return Err("Published presentation differs".into());
    }
    std::fs::write(file("creatures"), &registry).map_err(|e| e.to_string())?;
    let parsed = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
    let mut cols = rows[row].split('\t').map(str::to_owned).collect::<Vec<_>>();
    let bundle = ExplorationBundle::read(Path::new(&cols[1]))?;
    visual.validate_registry(
        &next,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &parsed,
    )?;
    cols[2] = file("area").display().to_string();
    cols[4] = file("presentation").display().to_string();
    cols[7] = file("creatures").display().to_string();
    rows[row] = cols.join("\t");
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly these populations.
    let mut reread = Vec::new();
    for line in std::fs::read_to_string(out.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if f.iter()
            .any(|c| Path::new(c).parent() == Some(base.as_path()))
        {
            return Err("A row still points into the predecessor".into());
        }
        reread.push(area::read(Path::new(f[2]))?);
    }
    if reread != populations || !pz::validate_psoxja(&reread)? {
        return Err("The written catalog differs".into());
    }
    if !same_bytes(&out.join(CONNECTIONS), &base.join(CONNECTIONS))? {
        return Err("The route catalog differs".into());
    }
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia Pso'Xja stage (checkpoint 27O), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and route catalogs copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim, except Pso'Xja's, which now lists its {STEM} sidecars (the r16 sidecars are carried but no longer listed). No zone and no passage is added.\nExtended population (owned name-table identities, authored placements; every r16 actor unchanged): four Gargoyles (rows 1-4, one on each owned ston rig, Zilart field EXP and gil, authored values) in the hub level's rooms, and Nunyunuwi (row 281, owned golem rig) in the upper corridor west of the Stone Door, hidden until his battlefield opens, no EXP or gil.\nRigs added (from {}; identities checked): models/gargoyle-orkstone, -kameston, -yagston and -gobst.creature (owned ston monster models 1056, 1058, 1060, 1062; ROM/130/119, 121, 123, 125.DAT) and models/golem.creature (owned gole monster model 305, ROM/5/2.DAT). Which variant is which retail foe is not decoded.\nMissions: with this shape Chains of Promathia 5-1 The Enduring Tumult of War is a real same-zone fight against Nunyunuwi, opened at the Stone Door (a session actor). A save that completed 5-1 at its authored outcome (r16 and earlier) stays valid. Journals that visited Pso'Xja in an earlier stage hold its old population identity and are refused on re-entering it; no package carries Pso'Xja. No profiles were opened.\n", base.display(), rigs.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia Pso'Xja stage {}: {} areas / {} walking edges / {carried} carried entries; added {STEM} sidecars and {} rigs. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        RIGS.len()
    );
    Ok(())
}
