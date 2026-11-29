//! Chains of Promathia 8-4 Dawn stage (checkpoint 27K). Reads the 125-area
//! `cop-working-r12` stage, never changes it, and writes a NEW catalog
//! directory that carries every r12 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules and route catalogs copied) and
//! adds only the exact `cop-dawn.rules` policy
//! (`world_core::content_policies::COP_DAWN`). No zone, population, sidecar,
//! rig or passage changes: Dawn's entrance, a Ru'Hmet Cermet Portal
//! (`cop_missions::DAWN_ENTRANCE`, owned row 486), is a session actor the
//! authority adds with the policy, checked here against Ru'Hmet's owned name
//! table, its baked collision floor, its population and its exits.
//!
//! Reproducibility (27K): the second argument is The Garden of Ru'Hmet
//! re-baked from this repository
//! (`FFXI_DATA_DIR=<owned root> viewer --bake-zone <root>/ROM3/0/34.DAT
//! <new.bin> --merge-identical-vertices`); it must equal the carried r12
//! bundle byte for byte, or the stage is refused.
//!
//! Rows that pointed into r12 are re-pointed here; every other row is kept
//! verbatim. Never opens profiles. FFXI_DATA_DIR is read only for the owned
//! Ru'Hmet name table.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{
    collision::CollisionWorld,
    content_policies::{self, COP_DAWN},
    cop_missions::{self, DAWN_ENTRANCE},
    promathia_zones as pz,
};

const AREAS: usize = 125;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const PREDECESSOR_NOTE: &str = "COP-CHAPTER-EIGHT-STAGING.txt";
const NOTE: &str = "COP-DAWN-STAGING.txt";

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
    if args.len() != 3 {
        return Err("bake_cop_dawn COP_R12_STAGE REBAKED_RU_HMET_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let rebaked = canonical(Path::new(&args[1]))?;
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
    if base == out || out.starts_with(&base) || rebaked.starts_with(&base) {
        return Err("The predecessor stage stays unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(content_policies::COP.name).is_file()
        || base.join(COP_DAWN.name).exists()
        || base.join(NOTE).exists()
    {
        return Err("Predecessor must be the cop-working-r12 chapter 8 stage".into());
    }
    if !same_bytes(
        &base.join(content_policies::COP.name),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../world-core/content/campaign/cop-policy.txt")
            .as_path(),
    )? {
        return Err("Predecessor cop.rules differs from the policy".into());
    }
    content_policies::validate_definition()?;
    cop_missions::validate_definition()?;

    // 1. Predecessor catalog: every row parsed; rows into r12 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut ru_hmet_bundle = None;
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
        if population.binding().area_ordinal == DAWN_ENTRANCE.area {
            if ru_hmet_bundle.is_some() {
                return Err("The Garden of Ru'Hmet is listed more than once".into());
            }
            ru_hmet_bundle = Some(PathBuf::from(f[1]));
        }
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
            "Expected the {AREAS}-area cop-working-r12 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_chapter_eight(&populations)?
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

    // 2. The Ru'Hmet bundle: the carried r12 file, reproduced byte for byte
    // by this repository's zone bake.
    let ru_hmet_bundle = ru_hmet_bundle.ok_or("Predecessor lacks The Garden of Ru'Hmet")?;
    if !same_bytes(&ru_hmet_bundle, &rebaked)? {
        return Err(format!(
            "{} differs from the carried {}; the Ru'Hmet bake is not reproduced",
            rebaked.display(),
            ru_hmet_bundle.display()
        ));
    }
    let b = ExplorationBundle::read(&ru_hmet_bundle)?;
    if b.zone != pz::GARDEN_OF_RU_HMET.scene {
        return Err("Ru'Hmet bundle scene differs".into());
    }
    let (mesh, _) = b
        .visual
        .as_ref()
        .ok_or("Ru'Hmet bundle lacks its visual mesh")?;
    println!(
        "PASS Ru'Hmet bundle {} reproduced byte for byte by {} ({} visual vertices, {} visual triangles)",
        ru_hmet_bundle.display(),
        rebaked.display(),
        mesh.vertices.len(),
        mesh.triangle_count()
    );

    // 3. The Dawn entrance: owned row and name of Ru'Hmet's own table, on
    // its collision floor with a level footprint, clear of every population
    // actor, exit and arrival.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let slot = 6720 + usize::from(DAWN_ENTRANCE.area);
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
    let table = formats::entity_names::EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
    if !table.rows().iter().any(|r| {
        r.row == DAWN_ENTRANCE.row as usize
            && r.id == DAWN_ENTRANCE.id
            && r.name_bytes == DAWN_ENTRANCE.name.as_bytes()
    }) {
        return Err(format!(
            "{} is not owned row {} of Ru'Hmet's table",
            DAWN_ENTRANCE.name, DAWN_ENTRANCE.row
        ));
    }
    let w = collision(&b);
    let a = DAWN_ENTRANCE;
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
    let host = populations
        .iter()
        .find(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
        .ok_or("Ru'Hmet host area")?;
    let crowd = host
        .actors()
        .iter()
        .map(|x| x.home.distance(a.home))
        .fold(f32::INFINITY, f32::min);
    let spawn = host.spawn().ok_or("Ru'Hmet spawn")?.distance(a.home);
    if crowd < 3. || spawn < 3. || host.actor(a.id).is_some() {
        return Err(format!("{} crowds a population actor or the spawn", a.name));
    }
    let routes = world_host::connections::Graph::parse(
        std::fs::read_to_string(base.join(CONNECTIONS))
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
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
    println!(
        "PASS Dawn entrance {} {:#010x} row{} area {} at {:?} floor {:.3}; nearest population actor {crowd:.1}m, spawn {spawn:.1}m, exit/arrival {exit:.1}m",
        a.name,
        a.id,
        a.row,
        a.area,
        a.home.to_array(),
        g.height
    );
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

    // 4. New stage: r12 carried byte for byte and the Dawn policy added.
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
    std::fs::write(out.join(COP_DAWN.name), COP_DAWN.source).map_err(|e| e.to_string())?;
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly the r12 populations, and
    // the Ru'Hmet bundle it lists is the same file.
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
        let population = area::read(Path::new(f[2]))?;
        if population.binding().area_ordinal == DAWN_ENTRANCE.area
            && !same_bytes(Path::new(f[1]), &ru_hmet_bundle)?
        {
            return Err("The staged Ru'Hmet bundle differs".into());
        }
        reread.push(population);
    }
    if reread != populations {
        return Err("The written catalog differs".into());
    }
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia 8-4 Dawn stage (checkpoint 27K), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and route catalogs copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim. No zone, population, sidecar, rig or passage is added or changed.\nAdded: cop-dawn.rules (exact world_core::content_policies::COP_DAWN), the opt-in that settles 8-4 Dawn as an AUTHORED OUTCOME: Empyreal Paradox (Dawn's retail arena) is not registered (its floors are not accepted, 26Z) and Promathia has no owned rig.\nDawn entrance: The Garden of Ru'Hmet's Cermet Portal (owned row 486, 0x010231ec), a session actor the authority adds with the policy, on the ring floor south of the central tower's elevator platform (authored placement on sampled collision floor; which retail portal is not decoded). The first examine opens the record, the second records the authored win, which completes 8-4 and the Chains of Promathia line. Retail's epilogue cutscenes and rewards (Tear of Altana, ring choice) are not staged.\nRise of the Zilart's epilogue (steps 18-21, Storms of Fate to The Last Verse) is unchanged: its frozen gate never references this line.\nRu'Hmet bundle reproduced from the repository byte for byte ({}): viewer --bake-zone <root>/ROM3/0/34.DAT <bundle> --merge-identical-vertices (13,463,229 -> 3,925,023 visual vertices, lossless).\nNo profiles were opened.\n", base.display(), rebaked.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia Dawn stage {}: {} areas / {} walking edges / {carried} carried entries; added {}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        COP_DAWN.name
    );
    Ok(())
}
