//! Additive Zilart stage. Reads the 85-area Norg working catalog and its
//! connections, never changes them, and writes a NEW catalog directory with
//! every predecessor area unchanged plus the six remaining Rise of the Zilart
//! areas (`world_core::zilart_zones::ZONES`): verified landscapes, an authored
//! supported spawn, no actors yet, and the typed
//! `world_core::zilart_zones::Passage` stand-ins. The predecessor's rule files
//! and Puppetmaster appearance caches are carried over as the Norg stage did,
//! and `zilart.rules` is added because this catalog contains Norg and the
//! Kazham pack. Never opens profiles. FFXI_DATA_DIR is read only for the owned
//! zone DAT identities and the NPC/area name tables.
use asset_cache::{
    area::{self, SourceBinding},
    area_presentation,
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{
    collision::CollisionWorld,
    zilart_zones::{self, Passage, ZONES},
};

const PREDECESSOR_AREAS: usize = 85;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";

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
    if args.len() != 3 + ZONES.len() {
        return Err("bake_zilart_access NORG_STAGE.areas NORG_STAGE.connections RANCOR_RAW ORACLES_RAW ROMAEVE_RAW HALLGODS_RAW RUAUN_RAW NEXUS_RAW NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let catalog = canonical(&args[0])?;
    let base = catalog.parent().ok_or("Catalog parent")?.to_owned();
    let connections_path = canonical(&args[1])?;
    let raws = args[2..2 + ZONES.len()]
        .iter()
        .map(|s| canonical(s))
        .collect::<Result<Vec<_>, _>>()?;
    let out = Path::new(&args[2 + ZONES.len()]);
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
    if base == out {
        return Err("The predecessor stage stays unchanged".into());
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

    // 1. Predecessor catalog (85 areas with Norg), resolved to absolute paths.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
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
        let b = area.binding();
        if zilart_zones::zone(b.area_ordinal).is_some()
            || zilart_zones::zone_by_scene(b.scene).is_some()
        {
            return Err("Predecessor already contains a later Zilart area".into());
        }
        bundles.insert(b.area_ordinal, PathBuf::from(&f[1]));
        populations.push(area);
        rows.push(f.join("\t"));
    }
    if populations.len() != PREDECESSOR_AREAS
        || populations
            .iter()
            .filter(|a| a.binding().area_ordinal == world_core::norg::AREA)
            .count()
            != 1
    {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area Norg working catalog, found {}",
            populations.len()
        ));
    }
    let predecessor_connections =
        std::fs::read_to_string(&connections_path).map_err(|e| e.to_string())?;
    if ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a later Zilart area".into());
    }
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;

    // 2. Each zone: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; no actors yet.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in ZONES.iter().zip(&raws) {
        let b = ExplorationBundle::read(raw)?;
        let expected = world_core::landscapes::VERIFIED
            .iter()
            .find(|v| v.area == zone.area)
            .ok_or("Missing verified Zilart landscape")?;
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
        let spawn = feet(&w, zone.spawn)?;
        let area = area::convert_with_spawn(
            SourceBinding {
                scene: b.zone,
                area_ordinal: zone.area,
                entity_slot: zone.entity_slot(),
            },
            &entities,
            &names,
            &[],
            &w,
            Some(spawn),
        )?;
        area::verify_sources(&area, &entities, &names)?;
        area.validate_scene(b.zone, &w)?;
        world_core::landscapes::validate(&area)?;
        world_core::enemies::builtin()?.validate_area(&area)?;
        zilart_zones::validate_population(&area)?;
        let visual = area_presentation::Definition::new(&area, 0, Vec::new())?;
        visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
        println!(
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}; no actors",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source
        );
        worlds.insert(zone.area, w);
        staged.push((*zone, raw.clone(), area, visual));
    }
    for ordinal in [
        zilart_zones::UGGALEPIH_AREA,
        zilart_zones::QUICKSAND_AREA,
        zilart_zones::UPPER_DELKFUTT_AREA,
    ] {
        let path = bundles
            .get(&ordinal)
            .ok_or("Passage neighbour missing from predecessor")?;
        worlds.insert(ordinal, collision(&ExplorationBundle::read(path)?));
    }

    // 3. New stage: policy markers, PUP appearance caches, zone sidecars.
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
    let zilart = world_core::content_policies::ZILART;
    if base.join(zilart.name).exists() {
        if std::fs::read_to_string(base.join(zilart.name)).map_err(|e| e.to_string())?
            != zilart.source
        {
            return Err("Predecessor Zilart policy differs".into());
        }
    } else {
        std::fs::write(out.join(zilart.name), zilart.source).map_err(|e| e.to_string())?;
        rules += 1;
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
    for (zone, raw, area, visual) in &staged {
        let area_path = out.join(format!("{}.area", zone.stem));
        let presentation = out.join(format!("{}.presentation", zone.stem));
        let bin = out.join(format!("{}.bin", zone.stem));
        area::write(&area_path, area)?;
        if area::read(&area_path)? != *area {
            return Err(format!("Published {} area differs", zone.name));
        }
        area_presentation::write(&presentation, visual)?;
        std::fs::hard_link(raw, &bin).map_err(|e| e.to_string())?;
        rows.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t-",
            zone.name,
            bin.display(),
            area_path.display(),
            presentation.display()
        ));
        populations.push(area.clone());
    }

    // 4. Connections: predecessor rows unchanged, plus the typed passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Later Rise of the Zilart areas: offline stand-in walking passages, both\n# directions (world_core::zilart_zones::Passage). Retail reaches Ro'Maeve from\n# Qufim Island, which is not in this engine; Upper Delkfutt's Tower stands in.\n# Planes and arrivals are authored on collision-supported ground, not retail.\n");
    for p in Passage::ALL {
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
    // Exit approaches and arrivals stand on supported ground at both ends.
    for p in Passage::ALL {
        let exit = graph
            .edges()
            .iter()
            .find(|e| e.source() == p.source_scene() && e.destination() == p.destination_scene())
            .copied()
            .ok_or("Passage row missing")?;
        let source = worlds.get(&p.source_area()).ok_or("Source world")?;
        let destination = worlds
            .get(&p.destination_area())
            .ok_or("Destination world")?;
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
    // these per-directory route catalogs; they must include the new areas too.
    std::fs::write(out.join("rank-ten.connections"), &connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join("jungle.connections"), &connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join("ZILART-STAGING.txt"), format!("Private Zilart access stage, not a published release.\nPredecessor catalog: {}\nPredecessor connections: {}\nAll {PREDECESSOR_AREAS} predecessor rows are unchanged (absolute paths into their stages). Added: {}. Each has its verified landscape, an authored supported spawn and no actors yet (enemies and objects are later work).\nAccess is a set of offline stand-in walking passages, both directions, typed in world_core::zilart_zones::Passage: Temple of Uggalepih <-> Den of Rancor, Quicksand Caves <-> Chamber of Oracles, Upper Delkfutt's Tower <-> Ro'Maeve (retail: Qufim Island, absent), Ro'Maeve <-> Hall of the Gods, Hall of the Gods <-> Ru'Aun Gardens, Ru'Aun Gardens <-> The Celestial Nexus. Positions are authored, not retail. {} turns on the Zilart policy for this Norg-containing catalog. No profiles were opened.\n", catalog.display(), connections_path.display(), ZONES.map(|z| z.name).join(", "), zilart.name)).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart stage {}: {} areas / {} walking edges / {} services / {rules} rules markers. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
