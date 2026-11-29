//! First Chains of Promathia stage (checkpoint 27A). Reads the 99-area
//! `zilart-working-r8` stage, never changes it, and writes a NEW catalog
//! directory that carries every r8 file byte for byte (zone bundles by hard
//! link, sidecars, rules, creature and Puppetmaster caches, previews) and adds
//! the first two Promathia areas (`world_core::promathia_zones::ZONES`) from
//! their candidate bakes:
//! - Tavnazian Safehold (owned `ROM3/0/25.DAT`), the plain bake;
//! - Lufaise Meadows (owned `ROM3/0/23.DAT`), whose bundle is the plain bake
//!   with only its visual mesh rebuilt after clearing blend flag 0x2000 on the
//!   `nr_16a_tu_st1` rock model (a documented LOCAL OVERRIDE; see
//!   `lufaise-candidate-r1/IDENTIFICATION.md`).
//!
//! Both populations are spawn-only (no actors): bound to the zone's owned
//! name table with the authored supported spawn. The typed
//! `world_core::promathia_zones::Passage` rows (Lufaise ↔ Valkurm Dunes,
//! Lufaise ↔ Tavnazian Safehold) are appended to the r8 route catalogs. The
//! 85 pre-Zilart rows are kept verbatim; the Zilart rows are re-pointed at the
//! new directory. Writes `world-cop.areas` and `world-cop.connections` (plus
//! the `rank-ten`/`jungle` route copies). Never opens profiles. FFXI_DATA_DIR
//! is read only for the owned zone DAT identities and the name tables.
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
    area::{Definition, Role},
    collision::CollisionWorld,
    promathia_zones::{self, Passage},
    zilart_zones::{self, Zone, ARENA_ZONES, EXTENDED_ZONES, LATER_ZONES, ZONES},
};

const PREDECESSOR_AREAS: usize = 99;
const PREDECESSOR_CATALOG: &str = "world-zilart.areas";
const PREDECESSOR_CONNECTIONS: &str = "world-zilart.connections";
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const PREDECESSOR_NOTE: &str = "ZILART-STAGING.txt";
const NOTE: &str = "COP-STAGING.txt";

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
/// Travellers (spawns, approaches, arrivals): the standing rule.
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
fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}
fn zilart_zone_list() -> impl Iterator<Item = &'static Zone> {
    ZONES
        .iter()
        .chain(&EXTENDED_ZONES)
        .chain(&LATER_ZONES)
        .chain(&ARENA_ZONES)
}
struct Staged {
    zone: Zone,
    bin: PathBuf,
    area: Definition,
    visual: area_presentation::Definition,
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("bake_cop_working ZILART_R8_STAGE SAFEHOLD_BUNDLE LUFAISE_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(&args[0])?;
    let raws = [canonical(&args[1])?, canonical(&args[2])?];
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
    if base == out
        || raws
            .iter()
            .any(|r| r.starts_with(&out) || r.starts_with(&base))
    {
        return Err("The predecessor stage and candidate bakes stay unchanged".into());
    }
    world_core::zilart_missions::validate_definition()?;

    // 1. Owned name tables.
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

    // 2. Predecessor 99-area catalog: 85 rows verbatim; fourteen Zilart rows
    // in the predecessor directory, carried unchanged and re-pointed below.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    let mut zilart_rows = BTreeMap::new();
    for line in std::fs::read_to_string(base.join(PREDECESSOR_CATALOG))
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
        if promathia_zones::ZONES
            .iter()
            .any(|z| z.area == ordinal || z.scene == area.binding().scene)
        {
            return Err("Predecessor already contains a Promathia area".into());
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
                return Err(format!("{} predecessor row is not the r8 one", zone.name));
            }
            zilart_zones::validate_population(&area)?;
            zilart_rows.insert(ordinal, (rows.len(), f[7] != "-"));
            rows.push(String::new());
        } else {
            rows.push(line.to_owned());
        }
        populations.push(area);
    }
    if populations.len() != PREDECESSOR_AREAS || zilart_rows.len() != zilart_zone_list().count() {
        return Err(format!(
            "Expected the {PREDECESSOR_AREAS}-area Zilart working catalog, found {}",
            populations.len()
        ));
    }
    zilart_zones::validate_arenas(&populations)?;
    let predecessor_connections =
        std::fs::read_to_string(base.join(PREDECESSOR_CONNECTIONS)).map_err(|e| e.to_string())?;
    if promathia_zones::ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention a Promathia area".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its Zilart graph"));
        }
    }

    // 3. Each Promathia area: baked scene == verified == owned DAT; supported
    // spawn; owned name-table binding; spawn-only.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in promathia_zones::ZONES.iter().zip(&raws) {
        let b = ExplorationBundle::read(raw)?;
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
        world_core::battle_group::builtin()?.validate_area(&area)?;
        promathia_zones::validate_population(&area)?;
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
        staged.push(Staged {
            zone: *zone,
            bin: raw.clone(),
            area,
            visual,
        });
    }
    for p in Passage::ALL {
        let area = p.source_area();
        if worlds.contains_key(&area) {
            continue;
        }
        let path = bundles
            .get(&area)
            .ok_or("Passage end missing from predecessor")?;
        let b = ExplorationBundle::read(path)?;
        if b.zone != p.source_scene() {
            return Err("Passage end scene differs".into());
        }
        worlds.insert(area, collision(&b));
    }

    // 4. New stage: predecessor files carried byte for byte (bundles and
    // caches by hard link), the Zilart rows re-pointed here.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    for zone in zilart_zone_list() {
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
        let zone_file = zilart_zone_list().chain(&promathia_zones::ZONES).any(|z| {
            ["bin", "area", "presentation", "creatures"]
                .map(|x| format!("{}.{x}", z.stem))
                .contains(&name)
        });
        if zone_file
            || name == PREDECESSOR_CATALOG
            || name == PREDECESSOR_CONNECTIONS
            || ROUTE_COPIES.contains(&name.as_str())
            || name == PREDECESSOR_NOTE
        {
            continue;
        }
        if name == CATALOG || name == CONNECTIONS || name == NOTE {
            return Err(format!("Predecessor already carries {name}"));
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
        rows.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t-",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
        ));
        populations.push(s.area.clone());
    }
    // Every Zilart creature registry resolves inside the new stage and
    // matches its presentation.
    for zone in zilart_zone_list() {
        let path = out.join(format!("{}.creatures", zone.stem));
        if !path.is_file() {
            continue;
        }
        let area = area::read(&out.join(format!("{}.area", zone.stem)))?;
        let registry = asset_cache::creature_registry::Registry::read(&path)?;
        let b = ExplorationBundle::read(&out.join(format!("{}.bin", zone.stem)))?;
        let visual =
            area_presentation::read(&out.join(format!("{}.presentation", zone.stem)), &area)?;
        visual.validate_registry(&area, b.creature.as_ref(), Some(&b.character), &registry)?;
    }
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }
    zilart_zones::validate_arenas(&populations)?;

    // 5. Connections: predecessor rows unchanged, plus the Promathia passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Chains of Promathia: typed walking passages, both directions\n# (world_core::promathia_zones::Passage): Lufaise Meadows <-> Valkurm Dunes (retail\n# Swirling Vortex) and Lufaise Meadows <-> Tavnazian Safehold. Planes and arrivals\n# are authored on collision-supported ground, not decoded retail positions.\n");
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
    let nearest = |scene: u64, p: Vec3| {
        populations
            .iter()
            .filter(|a| a.binding().scene == scene)
            .flat_map(|a| a.actors())
            .filter(|a| a.role == Role::Hostile)
            .map(|a| a.home.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    // Each passage stands on supported ground at both ends, clear of every
    // hostile (Valkurm Dunes' included).
    for p in Passage::ALL {
        let exit = graph
            .typed_edge(&p.row())
            .ok_or("Promathia passage row missing")?;
        let source = worlds.get(&p.source_area()).ok_or("Source world")?;
        let destination = worlds
            .get(&p.destination_area())
            .ok_or("Destination world")?;
        let approach = stand(source, exit.source_approach_hint())?;
        let arrival = stand(destination, exit.arrival_hint().0)?;
        let (a, b) = (
            nearest(p.source_scene(), approach),
            nearest(p.destination_scene(), arrival),
        );
        if a < 12. || b < 12. {
            return Err(format!("Passage {p:?} crowds a hostile"));
        }
        println!(
            "PASS passage {p:?}: approach {:?} arrival {:?} heading {}; nearest hostile {a:.1}m / {b:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    for copy in ROUTE_COPIES {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia stage, not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles and caches by hard link); the 85 pre-Zilart catalog rows are unchanged and the fourteen Zilart rows are re-pointed here. The catalog is {CATALOG} with {CONNECTIONS} (rank-ten.connections and jungle.connections are copies of it).\nAdded: Tavnazian Safehold (owned ROM3/0/25.DAT; {}) and Lufaise Meadows (owned ROM3/0/23.DAT; {}, the plain bake with only its visual mesh rebuilt after clearing blend flag 0x2000 on the nr_16a_tu_st1 rock model, a documented LOCAL OVERRIDE), both spawn-only with authored supported spawns, and typed walking passages (world_core::promathia_zones::Passage): Lufaise Meadows <-> Valkurm Dunes (retail Swirling Vortex) and Lufaise Meadows <-> Tavnazian Safehold, appended to the predecessor route catalogs. Planes and arrivals are authored on collision-supported ground, not decoded retail positions.\nNo missions, policy, save-format change or enemies (checkpoint 27B). No profiles were opened.\n", base.display(), raws[0].display(), raws[1].display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
