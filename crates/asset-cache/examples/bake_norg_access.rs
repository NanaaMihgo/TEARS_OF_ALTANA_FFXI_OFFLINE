//! Additive Norg (zone 252) stage. Reads the current working catalog and its
//! connections, never changes them, and writes a NEW catalog directory with
//! every predecessor area unchanged plus Norg: an authored four-resident town
//! population and the typed `world_core::norg::Passage` stand-in from Kazham.
//! Never opens profiles. FFXI_DATA_DIR is read only for the owned Norg DAT
//! identity and the NPC/area name tables.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{area::Role, collision::CollisionWorld, norg};

const PREDECESSOR_AREAS: usize = 84;
const CATALOG: &str = "world-zilart-norg.areas";
const CONNECTIONS: &str = "world-zilart-norg.connections";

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
fn feet(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        .ok_or(format!("Missing stated floor {expected:?}"))?;
    let p = expected.with_y(g.height);
    if (g.height - expected.y).abs() > 0.6 || !w.can_stand(p, 0.3) {
        return Err(format!("Wrong floor/body {expected:?} -> {p:?}"));
    }
    Ok(p)
}
fn absolute(base: &Path, s: &str) -> Result<String, String> {
    if s == "-" {
        return Ok("-".into());
    }
    base.join(s)
        .canonicalize()
        .map_err(|e| format!("{s}: {e}"))?
        .to_str()
        .map(str::to_owned)
        .ok_or("UTF8 asset path".into())
}
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("bake_norg_access PREDECESSOR.areas PREDECESSOR.connections NORG_RAW_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let catalog = canonical(&args[0])?;
    let base = catalog.parent().ok_or("Catalog parent")?.to_owned();
    let connections_path = canonical(&args[1])?;
    let raw = canonical(&args[2])?;
    let out = Path::new(&args[3]);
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

    // 1. Predecessor catalog, resolved to absolute immutable paths.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = Vec::new();
    for line in std::fs::read_to_string(&catalog)
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        for s in &mut f[1..] {
            *s = absolute(&base, s)?;
        }
        let area = area::read(Path::new(&f[2]))?;
        if area.binding().area_ordinal == norg::AREA || area.binding().scene == norg::SCENE {
            return Err("Predecessor already contains Norg".into());
        }
        bundles.push((area.binding().area_ordinal, f[1].clone()));
        populations.push(area);
        rows.push(f.join("\t"));
    }
    if populations.len() != PREDECESSOR_AREAS {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area working catalog, found {}",
            populations.len()
        ));
    }
    let predecessor_connections =
        std::fs::read_to_string(&connections_path).map_err(|e| e.to_string())?;
    let scene_text = format!("{:016x}", norg::SCENE);
    if predecessor_connections.contains(&scene_text) {
        return Err("Predecessor connections already mention Norg".into());
    }

    // 2. Norg landscape identity: baked scene == verified == owned DAT.
    let b = ExplorationBundle::read(&raw)?;
    let expected = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == norg::AREA)
        .ok_or("Missing verified Norg")?;
    let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
    if b.zone != expected.scene || b.zone != world_host::save::zone_identity(&owned) {
        return Err("Norg landscape/source differs".into());
    }
    let w = collision(&b);

    // 3. Population: authored placements on supported ground, owned names.
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let entities = read(norg::ENTITY_SLOT as usize, formats::entity_names::MAX_BYTES)?;
    let spawn = feet(&w, norg::SPAWN)?;
    let placements = norg::RESIDENTS
        .iter()
        .map(|r| {
            Ok(Placement {
                id: r.id,
                role: Role::Interactable,
                home: feet(&w, r.home)?,
                radius: 0.3,
                height: 1.8,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let area = area::convert_with_spawn(
        SourceBinding {
            scene: b.zone,
            area_ordinal: norg::AREA,
            entity_slot: norg::ENTITY_SLOT,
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
    norg::validate_population(&area)?;
    // Same temporary marker presentation Kazham's clerk uses, pending
    // owned race/NPC appearance joins.
    let visual = area_presentation::Definition::new(
        &area,
        0,
        norg::RESIDENTS
            .iter()
            .map(|r| Binding {
                id: r.id,
                kind: Kind::AuthoredBook,
                model: 0,
                scale: 1.,
                yaw: 0.,
            })
            .collect(),
    )?;
    visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;

    // 4. New stage: policy markers, PUP appearance caches, Norg sidecars.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut rules = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|x| x == "rules") {
            std::fs::copy(&p, out.join(p.file_name().ok_or("Rules name")?))
                .map_err(|e| e.to_string())?;
            rules += 1;
        }
    }
    let pup = base.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        let caches = base.join("puppetmaster");
        std::fs::create_dir(out.join("puppetmaster")).map_err(|e| e.to_string())?;
        for f in std::fs::read_dir(&caches).map_err(|e| e.to_string())? {
            let p = f.map_err(|e| e.to_string())?.path();
            std::fs::hard_link(
                &p,
                out.join("puppetmaster").join(p.file_name().ok_or("Name")?),
            )
            .map_err(|e| e.to_string())?;
        }
        let copy = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
        std::fs::copy(&pup, &copy).map_err(|e| e.to_string())?;
        asset_cache::puppetmaster_appearance::Registry::references(&copy)?;
    }
    area::write(&out.join("norg.area"), &area)?;
    if area::read(&out.join("norg.area"))? != area {
        return Err("Published Norg area differs from conversion".into());
    }
    area_presentation::write(&out.join("norg.presentation"), &visual)?;
    std::fs::hard_link(&raw, out.join("norg.bin")).map_err(|e| e.to_string())?;
    rows.push(format!(
        "Norg\t{}\t{}\t-\t{}\t-\t-\t-",
        out.join("norg.bin").display(),
        out.join("norg.area").display(),
        out.join("norg.presentation").display()
    ));
    populations.push(area.clone());
    for a in area.actors() {
        println!(
            "PASS Norg resident {:#010x} row{} {:?} at {:?}",
            a.id,
            a.source_row,
            a.name,
            a.home.to_array()
        );
    }
    println!("PASS Norg spawn {:?}", area.spawn().map(|s| s.to_array()));

    // 5. Connections: predecessor rows unchanged, plus the typed passage.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Norg (252) offline stand-in access from Kazham's southern pier. Retail Norg is\n# reached through Sea Serpent Grotto, which is not in this engine. Planes and\n# arrivals are authored on collision-supported ground (world_core::norg::Passage).\n");
    for p in norg::Passage::ALL {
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
    // Exit approaches and arrivals stand on supported ground at both ends.
    let kazham_bin = &bundles
        .iter()
        .find(|(o, _)| *o == norg::KAZHAM_AREA)
        .ok_or("Kazham missing from predecessor")?
        .1;
    let kazham = collision(&ExplorationBundle::read(Path::new(kazham_bin))?);
    for p in norg::Passage::ALL {
        let exit = graph
            .edges()
            .iter()
            .find(|e| e.source() == p.source_scene() && e.destination() == p.destination_scene())
            .copied()
            .ok_or("Passage row missing")?;
        let (source, destination) = match p {
            norg::Passage::ToNorg => (&kazham, &w),
            norg::Passage::ToKazham => (&w, &kazham),
        };
        let approach = feet(source, exit.source_approach_hint())?;
        let arrival = feet(destination, exit.arrival_hint().0)?;
        println!(
            "PASS passage {p:?}: approach {:?} arrival {:?} heading {}",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    // The viewer re-validates the rank-ten and Lightbringer packs against
    // these per-directory route catalogs; they must include Norg too.
    std::fs::write(out.join("rank-ten.connections"), &connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join("jungle.connections"), &connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join("NORG-STAGING.txt"), format!("Private Norg access stage, not a published release.\nPredecessor catalog: {}\nPredecessor connections: {}\nAll {PREDECESSOR_AREAS} predecessor rows are unchanged (absolute paths into the predecessor). Norg adds four authored interactable residents from the owned Norg name table (slot {}), temporary book-marker presentation, an authored dock spawn and no enemies.\nAccess is an offline stand-in for the retail Sea Serpent Grotto route: walking exits between Kazham's southern pier and Norg's eastern tunnel, both directions, typed in world_core::norg::Passage. Positions are authored, not retail. No profiles were opened.\n", catalog.display(), connections_path.display(), norg::ENTITY_SLOT)).map_err(|e| e.to_string())?;
    println!(
        "PASS Norg stage {}: {} areas / {} walking edges / {} services / {rules} rules markers. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
