//! Nashmau rampart stage (checkpoint 28D2). Reads the 135-area
//! `toau-working-r4` stage, never changes it, and writes a NEW catalog
//! directory that carries every r4 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules and notes copied) except:
//! - its route catalogs, where exactly the two 28D stair-foot Nashmau <->
//!   Caedarva rows (`toau_chapter_two::Route::stair_foot_row`) become the
//!   west bridge rows (`Route::row`); every other row is verbatim;
//! - its area catalog, whose rows into r4 are re-pointed here.
//!
//! The west bridge is on Nashmau's rampart ring (y 6), which the town floor
//! reaches up its stairs under riser landing rule 2
//! (`collision::SLOPED_LANDING_SCENES`). The new approach and arrival are
//! checked on that collision, clear of every population actor. Never opens
//! profiles or the owned installation.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::path::{Path, PathBuf};
use world_core::{
    collision::CollisionWorld,
    content_policies,
    toau_chapter_two::{self as ch2, Route},
};

const AREAS: usize = 135;
const CATALOG: &str = "world-toau.areas";
const CONNECTIONS: [&str; 3] = [
    "world-toau.connections",
    "rank-ten.connections",
    "jungle.connections",
];
const PREDECESSOR_NOTE: &str = "TOAU-CHAPTER-TWO-STAGING.txt";
const NOTE: &str = "TOAU-NASHMAU-RAMPARTS-STAGING.txt";
const CHANGED: [Route; 2] = [Route::NashmauToCaedarva, Route::CaedarvaToNashmau];

/// The production collision of an area: its scene's riser landing rule.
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
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("bake_toau_nashmau_ramparts TOAU_R4_STAGE NEW_STAGE_DIR".into());
    }
    let base = canonical(Path::new(&args[0]))?;
    let out = Path::new(&args[1]);
    let parent = canonical(out.parent().ok_or("Output parent")?)?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    if !parent.starts_with(repo.join("target")) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out || out.starts_with(&base) {
        return Err("The predecessor stage stays unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || base.join(NOTE).exists()
        || std::fs::read(base.join(content_policies::TOAU.name)).map_err(|e| e.to_string())?
            != content_policies::TOAU.source.as_bytes()
    {
        return Err(
            "Predecessor must be the toau-working-r4 stage with the exact toau.rules".into(),
        );
    }
    ch2::validate_routes()?;

    // 1. Predecessor catalog: every row parsed; rows into r4 re-pointed.
    let mut rows_out = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = std::collections::BTreeMap::new();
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
        bundles.insert(population.binding().scene, PathBuf::from(f[1]));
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
    if populations.len() != AREAS || !ch2::validate_chapter_two(&populations)? {
        return Err("Predecessor is not the 135-area 28D shape".into());
    }

    // 2. Route catalogs: the three r4 copies agree; exactly the two
    // stair-foot rows are replaced.
    let predecessor =
        std::fs::read_to_string(base.join(CONNECTIONS[0])).map_err(|e| e.to_string())?;
    for copy in &CONNECTIONS[1..] {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())? != predecessor {
            return Err(format!(
                "Predecessor {copy} differs from {}",
                CONNECTIONS[0]
            ));
        }
    }
    let mut lines = predecessor.lines().map(str::to_owned).collect::<Vec<_>>();
    for r in CHANGED {
        let old = r.stair_foot_row().ok_or("Route has no stair-foot row")?;
        let at = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| **l == old)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if at.len() != 1 || lines.contains(&r.row()) {
            return Err(format!("{r:?}: expected exactly one stair-foot row"));
        }
        lines[at[0]] = r.row();
    }
    let connections = lines.join("\n") + "\n";
    if connections.lines().count() != predecessor.lines().count() {
        return Err("Route catalog row count changed".into());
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

    // 3. The new approach and arrival stand on their production collision,
    // clear of every population actor.
    let nearest = |scene: u64, p: Vec3| {
        populations
            .iter()
            .filter(|a| a.binding().scene == scene)
            .flat_map(|a| a.actors())
            .map(|a| a.home.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    let world = |scene: u64| -> Result<CollisionWorld, String> {
        Ok(collision(&ExplorationBundle::read(
            bundles.get(&scene).ok_or("Route world")?,
        )?))
    };
    for r in CHANGED {
        let exit = graph.typed_edge(&r.row()).ok_or("Route row missing")?;
        let approach = stand(&world(r.source_scene())?, exit.source_approach_hint())?;
        let arrival = stand(&world(r.destination_scene())?, exit.arrival_hint().0)?;
        let (a, b) = (
            nearest(r.source_scene(), approach),
            nearest(r.destination_scene(), arrival),
        );
        if a < 12. || b < 12. {
            return Err(format!("Route {r:?} crowds an actor"));
        }
        println!(
            "PASS route {r:?}: approach {:?} arrival {:?} heading {}; nearest actor {a:.1}m / {b:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    // 4. New stage: r4 carried byte for byte except the catalogs.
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
    for copy in CONNECTIONS {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows_out.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Treasures of Aht Urhgan stage (checkpoint 28D2), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and notes copied) except its route catalogs ({}), where the two 28D stair-foot Nashmau <-> Caedarva Mire rows become the west bridge rows (Nashmau's rampart ring, y 6; the Caedarva arrival is on the bridge), and its area catalog, whose rows into the predecessor are re-pointed here. Every other row is verbatim; no population, rule or bundle changes.\nNashmau's collision uses riser landing rule 2 (world_core::collision::SLOPED_LANDING_SCENES), so its sloped stair treads can be climbed from the town floor. No profiles were opened.\n", base.display(), CONNECTIONS.join(", "))).map_err(|e| e.to_string())?;
    println!(
        "PASS Nashmau rampart stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
