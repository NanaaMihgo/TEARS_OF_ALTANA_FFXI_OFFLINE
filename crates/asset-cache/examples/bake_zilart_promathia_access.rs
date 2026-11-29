//! Additive access stage after the Zilart field stage. Reads the 91-area
//! `zilart-working-r5` stage, never changes it, and writes a NEW catalog
//! directory carrying every r5 file byte for byte (zone files, rules, creature
//! and Puppetmaster caches, previews) plus four more areas
//! (`world_core::zilart_zones::EXTENDED_ZONES`): The Sanctuary of Zi'Tah and
//! Promyvion - Holla, Dem and Mea. Each has its verified landscape, an
//! authored supported spawn and no actors yet. Access is the typed
//! `world_core::zilart_zones::ExtendedPassage` stand-ins, appended to the r5
//! route catalogs (`world-zilart.connections` and its `rank-ten`/`jungle`
//! copies). The 85 pre-Zilart rows are kept verbatim; the six Zilart rows are
//! re-pointed at the new directory as each earlier stage did. Never opens
//! profiles. FFXI_DATA_DIR is read only for the owned zone DAT identities and
//! the NPC/area name tables.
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
    area::Role,
    collision::CollisionWorld,
    zilart_zones::{self, ExtendedPassage, EXTENDED_ZONES, ZONES},
};

const PREDECESSOR_AREAS: usize = 91;
const CATALOG: &str = "world-zilart.areas";
const CONNECTIONS: &str = "world-zilart.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const NOTE: &str = "ZILART-STAGING.txt";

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
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 + EXTENDED_ZONES.len() {
        return Err("bake_zilart_promathia_access ZILART_R5_STAGE ZITAH_RAW HOLLA_RAW DEM_RAW MEA_RAW NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let raws = args[1..1 + EXTENDED_ZONES.len()]
        .iter()
        .map(|s| canonical(s))
        .collect::<Result<Vec<_>, _>>()?;
    let out = Path::new(&args[1 + EXTENDED_ZONES.len()]);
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
    world_core::zilart_missions::validate_definition()?;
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

    // 1. Predecessor 91-area catalog: 85 rows verbatim; six Zilart rows in
    // the predecessor directory with their r5 populations.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    let mut zilart_rows = BTreeMap::new();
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
        if EXTENDED_ZONES
            .iter()
            .any(|z| z.area == ordinal || z.scene == area.binding().scene)
        {
            return Err("Predecessor already contains an extended area".into());
        }
        bundles.insert(ordinal, PathBuf::from(f[1]));
        if let Some(zone) = zilart_zones::zone(ordinal) {
            let creatures_ok = f[7] == "-" || Path::new(f[7]).parent() == Some(base.as_path());
            if f[0] != zone.name
                || [f[1], f[2], f[4]]
                    .iter()
                    .any(|p| Path::new(p).parent() != Some(base.as_path()))
                || f[3] != "-"
                || f[5..7] != ["-", "-"]
                || !creatures_ok
            {
                return Err(format!("{} predecessor row is not the r5 one", zone.name));
            }
            zilart_zones::validate_population(&area)?;
            zilart_rows.insert(ordinal, (rows.len(), f[7] != "-"));
            rows.push(String::new());
        } else {
            rows.push(line.to_owned());
        }
        populations.push(area);
    }
    if populations.len() != PREDECESSOR_AREAS || zilart_rows.len() != ZONES.len() {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area Zilart working catalog, found {}",
            populations.len()
        ));
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if EXTENDED_ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention an extended area".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its Zilart graph"));
        }
    }

    // 2. Each extended zone: baked scene == verified == owned DAT; supported
    // spawn; owned name-table binding; no actors.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in EXTENDED_ZONES.iter().zip(&raws) {
        let b = ExplorationBundle::read(raw)?;
        let expected = world_core::landscapes::VERIFIED
            .iter()
            .find(|v| v.area == zone.area)
            .ok_or("Missing verified extended landscape")?;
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
        if !area.actors().is_empty() {
            return Err(format!("{} must stay spawn-only", zone.name));
        }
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
    let mut neighbours = BTreeMap::new();
    for p in ExtendedPassage::ALL {
        let area = p.source_area();
        if worlds.contains_key(&area) || neighbours.contains_key(&area) {
            continue;
        }
        let path = bundles
            .get(&area)
            .ok_or("Passage neighbour missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        if b.zone != p.source_scene() {
            return Err("Passage neighbour scene differs".into());
        }
        neighbours.insert(area, collision(&b));
    }
    worlds.append(&mut neighbours);

    // 3. New stage: every predecessor file carried byte for byte (bundles by
    // hard link), the six Zilart rows re-pointed here.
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
        let zone_file = ZONES.iter().chain(&EXTENDED_ZONES).any(|z| {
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
    for (zone, raw, area, visual) in &staged {
        let area_path = out.join(format!("{}.area", zone.stem));
        let presentation = out.join(format!("{}.presentation", zone.stem));
        let bin = out.join(format!("{}.bin", zone.stem));
        area::write(&area_path, area)?;
        if area::read(&area_path)? != *area {
            return Err(format!("Published {} area differs", zone.name));
        }
        area_presentation::write(&presentation, visual)?;
        if area_presentation::read(&presentation, area)? != *visual {
            return Err(format!("Published {} presentation differs", zone.name));
        }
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
    connections.push_str("# The Sanctuary of Zi'Tah and Promyvion - Holla/Dem/Mea: offline stand-in\n# walking passages, both directions (world_core::zilart_zones::ExtendedPassage).\n# Ro'Maeve <-> Zi'Tah is the retail neighbour pair. Retail enters each Promyvion\n# from the Hall of Transference behind a Crag in La Theine Plateau, Konschtat\n# Highlands or Tahrongi Canyon, which is not in this engine; open ground of those\n# zones stands in. Planes and arrivals are authored on collision-supported\n# ground, not retail.\n");
    for p in ExtendedPassage::ALL {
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
    // Exit approaches and arrivals stand on supported ground at both ends,
    // and keep clear of the source and destination populations' hostiles.
    for p in ExtendedPassage::ALL {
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
        let actors = |scene| {
            populations
                .iter()
                .filter(move |a| a.binding().scene == scene)
                .flat_map(|a| a.actors())
                .filter(|a| a.role == Role::Hostile)
        };
        let nearest_approach = actors(p.source_scene())
            .map(|a| a.home.distance(approach))
            .fold(f32::INFINITY, f32::min);
        let nearest_arrival = actors(p.destination_scene())
            .map(|a| a.home.distance(arrival))
            .fold(f32::INFINITY, f32::min);
        if nearest_approach < 12. || nearest_arrival < 12. {
            return Err(format!("Passage {p:?} crowds a hostile"));
        }
        println!(
            "PASS passage {p:?}: approach {:?} arrival {:?} heading {}; nearest hostile {nearest_approach:.1}m / {nearest_arrival:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    // The viewer re-validates the rank-ten and Lightbringer packs against
    // these per-directory route catalogs; they must include the new areas too.
    for copy in ROUTE_COPIES {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Zilart access stage, not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles and caches by hard link); the 85 pre-Zilart catalog rows are unchanged and only the six Zilart rows are re-pointed here. Added: {}. Each has its verified landscape, an authored supported spawn and no actors yet (enemies and objects are later work).\nAccess is a set of offline stand-in walking passages, both directions, typed in world_core::zilart_zones::ExtendedPassage and appended to the predecessor route catalogs: Ro'Maeve <-> The Sanctuary of Zi'Tah (the retail neighbour pair), La Theine Plateau <-> Promyvion - Holla, Konschtat Highlands <-> Promyvion - Dem and Tahrongi Canyon <-> Promyvion - Mea (retail: the Hall of Transference behind each Crag, absent). Positions are authored, not retail. No profiles were opened.\n", base.display(), EXTENDED_ZONES.map(|z| z.name).join(", "))).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart access stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
