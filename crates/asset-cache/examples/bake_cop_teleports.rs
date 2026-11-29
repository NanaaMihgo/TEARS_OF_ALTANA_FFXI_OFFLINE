//! Chains of Promathia chapter 8 teleport stage (checkpoint 27N). Reads the
//! 126-area `cop-working-r15` stage, never changes it, and writes a NEW
//! catalog directory that carries every r15 file byte for byte (zone
//! bundles, models and caches by hard link; sidecars, rules and route
//! catalogs copied) and adds only the exact `cop-teleports.rules` policy
//! (`world_core::content_policies::COP_TELEPORTS`).
//!
//! No zone, population, sidecar, rig or passage row changes. The six
//! `promathia_zones::ChapterEightPassage` rows stay exactly as in r15; with
//! the policy they are host-only teleports, taken when their devices
//! (`cop_missions::TELEPORT_DEVICES`, session actors the authority adds)
//! are examined, and refused on foot. Each device is checked here against
//! its zone's owned name table (row, identity and name), its baked collision
//! floor, its population, its spawn and its exits.
//!
//! Rows that pointed into r15 are re-pointed here; every other row is kept
//! verbatim. Never opens profiles. FFXI_DATA_DIR is read only for the owned
//! name tables of Sealion's Den, Al'Taieu, Hu'Xzoi and Ru'Hmet.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{
    collision::CollisionWorld,
    content_policies::{self, COP_TELEPORTS},
    cop_missions::{self, TELEPORT_DEVICES},
    promathia_zones::{self as pz, ChapterEightPassage},
};

const AREAS: usize = 126;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const PREDECESSOR_NOTE: &str = "COP-WATER-STAGING.txt";
const NOTE: &str = "COP-TELEPORTS-STAGING.txt";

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
        return Err(
            "bake_cop_teleports COP_R15_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let out = Path::new(&args[1]);
    let parent = canonical(out.parent().ok_or("Output parent")?)?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out || out.starts_with(&base) {
        return Err("The predecessor stage stays unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(content_policies::COP.name).is_file()
        || !base.join(content_policies::COP_DAWN.name).is_file()
        || base.join(COP_TELEPORTS.name).exists()
        || base.join(NOTE).exists()
    {
        return Err("Predecessor must be the cop-working-r15 stage".into());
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
    content_policies::validate_definition()?;
    cop_missions::validate_definition()?;
    cop_missions::validate_teleports()?;

    // 1. Predecessor catalog: every row parsed; rows into r15 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = Vec::new();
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
        bundles.push(PathBuf::from(f[1]));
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
            "Expected the {AREAS}-area cop-working-r15 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_bibiki(&populations)?
        || !pz::validate_chapter_eight(&populations)?
        || !pz::validate_late(&populations)?
        || !pz::validate_ulmia(&populations)?
        || !pz::validate_louverance(&populations)?
        || !pz::validate_chapter_five(&populations)?
        || !pz::validate_chapter_four(&populations)?
        || !pz::validate_chapter_three(&populations)?
        || !pz::validate_chapter_two(&populations)?
        || !pz::validate_spires(&populations)?
    {
        return Err("Predecessor must carry every Promathia chapter through 8".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let routes = world_host::connections::Graph::parse(
        std::fs::read_to_string(base.join(CONNECTIONS))
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    // The six chapter 8 rows are carried exactly; they become teleports.
    for p in ChapterEightPassage::ALL {
        if routes.typed_edge(&p.row()).is_none() {
            return Err(format!("Predecessor lacks the {p:?} passage row"));
        }
    }

    // 2. Each device: owned row, identity and name of its zone's own table,
    // on level collision floor, clear of every population actor, the spawn
    // and every exit and arrival of its zone.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    for (passage, a) in ChapterEightPassage::ALL.into_iter().zip(TELEPORT_DEVICES) {
        let slot = 6720 + usize::from(a.area);
        let r = tables.resolve(slot).ok_or("Missing owned metadata slot")?;
        let path = canonical(&formats::ftable::FileTables::path_for(&root, &r))?;
        if !path.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(|e| e.to_string())?
            .take(formats::entity_names::MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let table =
            formats::entity_names::EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
        if !table
            .rows()
            .iter()
            .any(|r| r.row == a.row as usize && r.id == a.id && r.name_bytes == a.name.as_bytes())
        {
            return Err(format!(
                "{} is not owned row {} of slot {slot}",
                a.name, a.row
            ));
        }
        let index = populations
            .iter()
            .position(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .ok_or(format!("{} host area", a.name))?;
        if populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .count()
            != 1
        {
            return Err(format!("{} host area is listed more than once", a.name));
        }
        let host = &populations[index];
        let b = ExplorationBundle::read(&bundles[index])?;
        if b.zone != a.scene {
            return Err(format!("{} bundle scene differs", a.name));
        }
        let w = collision(&b);
        let g = w
            .ground(Vec2::new(a.home.x, a.home.z), a.home.y + 0.6)
            .filter(|g| (g.height - a.home.y).abs() <= 0.6)
            .ok_or(format!("{} has no supported floor", a.name))?;
        let feet = a.home.with_y(g.height);
        let level = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .iter()
            .all(|d| {
                let q = feet + *d * 0.3;
                w.ground(Vec2::new(q.x, q.z), feet.y + 0.1)
                    .is_some_and(|hit| (hit.height - feet.y).abs() <= 0.1)
            });
        if !w.can_stand(feet, 0.3) || !level {
            return Err(format!("{} cannot stand on level floor", a.name));
        }
        let crowd = host
            .actors()
            .iter()
            .map(|x| x.home.distance(a.home))
            .fold(f32::INFINITY, f32::min);
        let spawn = host.spawn().ok_or("Host spawn")?.distance(a.home);
        if crowd < 3. || spawn < 3. || host.actor(a.id).is_some() {
            return Err(format!("{} crowds a population actor or the spawn", a.name));
        }
        let exit = routes
            .edges()
            .iter()
            .filter(|e| e.source() == a.scene || e.destination() == a.scene)
            .map(|e| {
                if e.source() == a.scene {
                    e.source_approach_hint().distance(a.home)
                } else {
                    e.arrival_hint().0.distance(a.home)
                }
            })
            .fold(f32::INFINITY, f32::min);
        if exit < 3. {
            return Err(format!("{} crowds an exit or arrival", a.name));
        }
        // The destination arrival of its passage stands on that zone's floor.
        let arrival = passage.exit().arrival;
        let to = populations
            .iter()
            .position(|p| p.binding().scene == passage.destination_scene())
            .ok_or("Destination area")?;
        let dw = collision(&ExplorationBundle::read(&bundles[to])?);
        let landing = dw
            .ground(Vec2::new(arrival.x, arrival.z), arrival.y + 1.)
            .filter(|g| (g.height - arrival.y).abs() <= 1.)
            .ok_or(format!("{passage:?} arrival has no supported floor"))?;
        if !dw.can_stand(arrival.with_y(landing.height), 0.3) {
            return Err(format!("{passage:?} arrival cannot stand"));
        }
        println!(
            "PASS teleport {passage:?}: {} {:#010x} row{} area {} at {:?} floor {:.3}; nearest population actor {crowd:.1}m, spawn {spawn:.1}m, exit/arrival {exit:.1}m; arrival {:?} floor {:.3}",
            a.name,
            a.id,
            a.row,
            a.area,
            a.home.to_array(),
            g.height,
            arrival.to_array(),
            landing.height
        );
    }
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .collect::<Vec<_>>();
    let graph = routes.with_kazham_services(&populations)?;
    graph.validate_catalog(&scenes)?;
    graph.validate_promathia_passages(&scenes)?;
    if !graph
        .inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?
        .is_empty()
    {
        return Err("Catalog area lacks outward/return access".into());
    }

    // 3. New stage: r15 carried byte for byte and the teleport policy added.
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
    std::fs::write(out.join(COP_TELEPORTS.name), COP_TELEPORTS.source)
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly the r15 populations, with
    // the same bundle bytes.
    let mut reread = Vec::new();
    for (i, line) in std::fs::read_to_string(out.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
        .enumerate()
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if f.iter()
            .any(|c| Path::new(c).parent() == Some(base.as_path()))
        {
            return Err("A row still points into the predecessor".into());
        }
        if std::fs::metadata(f[1]).map_err(|e| e.to_string())?.len()
            != std::fs::metadata(&bundles[i])
                .map_err(|e| e.to_string())?
                .len()
        {
            return Err("A staged bundle differs".into());
        }
        reread.push(area::read(Path::new(f[2]))?);
    }
    if reread != populations {
        return Err("The written catalog differs".into());
    }
    if !same_bytes(&out.join(CONNECTIONS), &base.join(CONNECTIONS))? {
        return Err("The route catalog differs".into());
    }
    let devices = TELEPORT_DEVICES
        .iter()
        .map(|a| {
            format!(
                "{} (area {}, owned row {}, {:#010x})",
                a.name, a.area, a.row, a.id
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia chapter 8 teleport stage (checkpoint 27N), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and route catalogs copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim. No zone, population, sidecar, rig or passage row is added or changed.\nAdded: cop-teleports.rules (exact world_core::content_policies::COP_TELEPORTS). With it the six chapter 8 passages (world_core::promathia_zones::ChapterEightPassage, unchanged rows) are host-only teleports: examining a device carries the player one way to the row's arrival point, and walking the passage is refused. Mission gates are unchanged: the way to Al'Taieu after 7-5, into the palace after 8-1, into Ru'Hmet after 8-2; the ways back always answer.\nDevices (session actors the authority adds with the policy; authored placements on sampled collision floor, not decoded retail positions): {devices}.\nRetail structure (BG-Wiki, structure only): Sueleen sends you from Sealion's Den to Al'Taieu, the Auroral Updraft back; the Crystalline Field leads into the Grand Palace of Hu'Xzoi, the Gate of the Gods from the palace into The Garden of Ru'Hmet. The two ways back from the palaces use a Particle Gate of each zone (retail returns by warp or home point).\nNo profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia teleport stage {}: {} areas / {} walking edges / {carried} carried entries; added {}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        COP_TELEPORTS.name
    );
    Ok(())
}
