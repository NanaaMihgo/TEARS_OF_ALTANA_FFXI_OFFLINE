//! First Treasures of Aht Urhgan stage (checkpoint 28A). Reads the 127-area
//! `cop-working-r21` stage, never changes it, and writes a NEW catalog
//! directory that carries every r21 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules, status and staging notes) except
//! its route catalogs, and adds:
//! - Aht Urhgan Whitegate (owned `ROM4/0/3.DAT`) and Al Zahbi (owned
//!   `ROM4/0/2.DAT`), `world_core::aht_urhgan_zones::ZONES`, from their plain
//!   candidate bakes, both spawn-only;
//! - the exact `toau.rules` policy (`content_policies::TOAU`);
//! - the typed rows of `aht_urhgan_zones::Passage` (Whitegate <-> Al Zahbi
//!   on foot) and `aht_urhgan_zones::Ferry` (Mhaura <-> Whitegate,
//!   host-only), appended to the r21 route graph.
//!
//! The catalog is `world-toau.areas` with `world-toau.connections`
//! (`rank-ten.connections` and `jungle.connections` are copies of it). The
//! r21 `world-cop.areas`/`world-cop.connections` are not carried: beside
//! `toau.rules` a catalog without the two zones is refused, and r21 itself
//! stays the 127-area catalog. Rows that pointed into r21 are re-pointed
//! here; every other row (Mhaura's included) is verbatim. Never opens
//! profiles. FFXI_DATA_DIR is read only for the owned zone DAT identities and
//! the name tables.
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
    aht_urhgan_zones::{self as az, Ferry, Passage, Zone, FERRY_DEVICES},
    area::{Definition, Role},
    collision::CollisionWorld,
    content_policies::{self, TOAU},
    promathia_zones as pz,
};

const AREAS: usize = 127;
const PREDECESSOR_CATALOG: &str = "world-cop.areas";
const PREDECESSOR_CONNECTIONS: &str = "world-cop.connections";
const CATALOG: &str = "world-toau.areas";
const CONNECTIONS: &str = "world-toau.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const PREDECESSOR_NOTE: &str = "COP-WATER-GS-STAGING.txt";
const NOTE: &str = "TOAU-STAGING.txt";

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
/// Travellers (spawns, approaches, arrivals, session actors): the standing
/// rule.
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
    Passage::ALL
        .iter()
        .map(|p| {
            (
                format!("{p:?}"),
                p.source_area(),
                p.destination_area(),
                p.row(),
            )
        })
        .chain(Ferry::ALL.iter().map(|f| {
            (
                format!("{f:?}"),
                f.source_area(),
                f.destination_area(),
                f.row(),
            )
        }))
        .collect()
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
        return Err("bake_toau_working COP_R21_STAGE WHITEGATE_BUNDLE ALZAHBI_BUNDLE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let raws = [
        canonical(Path::new(&args[1]))?,
        canonical(Path::new(&args[2]))?,
    ];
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
        || raws
            .iter()
            .any(|r| r.starts_with(&out) || r.starts_with(&base))
    {
        return Err("The predecessor stage and candidate bakes stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || base.join(NOTE).exists()
        || base.join(TOAU.name).exists()
        || base.join(CATALOG).exists()
    {
        return Err("Predecessor must be the cop-working-r21 stage".into());
    }
    for policy in [
        content_policies::ZILART,
        content_policies::COP,
        content_policies::COP_DAWN,
        content_policies::COP_TELEPORTS,
        content_policies::COP_PARADOX,
        content_policies::ZILART_PARADOX,
    ] {
        if std::fs::read(base.join(policy.name)).map_err(|e| e.to_string())?
            != policy.source.as_bytes()
        {
            return Err(format!(
                "Predecessor {} differs from its policy",
                policy.name
            ));
        }
    }
    content_policies::validate_definition()?;
    az::validate_ferries()?;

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

    // 2. Predecessor catalog: every row parsed; rows into r21 re-pointed.
    let mut rows_out = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    for line in std::fs::read_to_string(base.join(PREDECESSOR_CATALOG))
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
        if az::ZONES
            .iter()
            .any(|z| z.area == b.area_ordinal || z.scene == b.scene)
        {
            return Err("Predecessor already contains an Aht Urhgan area".into());
        }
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
            "Expected the {AREAS}-area cop-working-r21 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_chapter_eight(&populations)?
        || !pz::validate_bibiki(&populations)?
        || !pz::validate_psoxja(&populations)?
        || !pz::validate_paradox(&populations)?
        || az::validate_catalog(&populations)?
    {
        return Err(
            "Predecessor must carry Chains of Promathia through Empyreal Paradox and no Aht Urhgan area"
                .into(),
        );
    }
    let mhaura_of = |populations: &[Definition]| {
        populations
            .iter()
            .filter(|p| {
                p.binding().scene == az::MHAURA_SCENE && p.binding().area_ordinal == az::MHAURA_AREA
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let mhaura = mhaura_of(&populations);
    if mhaura.len() != 1 {
        return Err("The ferry needs one Mhaura area".into());
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(PREDECESSOR_CONNECTIONS)).map_err(|e| e.to_string())?;
    if az::ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention an Aht Urhgan area".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }

    // 3. Each zone: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; spawn-only.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in az::ZONES.iter().zip(&raws) {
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
        az::validate_population(&area)?;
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
    for (_, source, destination, _) in rows() {
        for area in [source, destination] {
            if worlds.contains_key(&area) {
                continue;
            }
            let path = bundles
                .get(&area)
                .ok_or("Passage end missing from predecessor")?;
            let b = ExplorationBundle::read(path)?;
            worlds.insert(area, collision(&b));
        }
    }
    // The ferry devices (session actors) stand on their floors, clear of
    // every population actor of their zone.
    for d in FERRY_DEVICES {
        let w = worlds.get(&d.area).ok_or("Device world")?;
        let home = stand(w, d.home)?;
        let crowded = populations
            .iter()
            .chain(staged.iter().map(|s| &s.area))
            .filter(|p| p.binding().scene == d.scene)
            .flat_map(|p| p.actors())
            .any(|a| a.id == d.id || a.home.distance(home) < 3.);
        if crowded {
            return Err(format!("Ferry device {} crowds an actor", d.name));
        }
        println!(
            "PASS ferry device {} ({:#010x}, area {} row {}) at {:?}",
            d.name,
            d.id,
            d.area,
            d.row,
            home.to_array()
        );
    }

    // 4. New stage: r21 carried byte for byte (bundles, models and caches by
    // hard link) except its route catalogs, and the zones and policy added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == PREDECESSOR_CATALOG
            || name == PREDECESSOR_CONNECTIONS
            || ROUTE_COPIES.contains(&name.as_str())
        {
            continue;
        }
        if az::ZONES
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
        rows_out.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t-",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
        ));
        populations.push(s.area.clone());
    }
    if !az::validate_catalog(&populations)?
        || !pz::validate_paradox(&populations)?
        || !pz::validate_chapter_eight(&populations)?
    {
        return Err("The new stage lacks the Aht Urhgan zones or Chains of Promathia".into());
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }
    if mhaura_of(&populations) != mhaura {
        return Err("Mhaura's population changed".into());
    }
    std::fs::write(out.join(TOAU.name), TOAU.source).map_err(|e| e.to_string())?;

    // 5. Connections: predecessor rows unchanged, plus the new rows.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Treasures of Aht Urhgan (28A): Aht Urhgan Whitegate <-> Al Zahbi on foot\n# (world_core::aht_urhgan_zones::Passage) and the Mhaura <-> Whitegate ferry\n# (world_core::aht_urhgan_zones::Ferry), host-only under toau.rules: taken by\n# examining Dieh Yamilsiah or Tazhaal, refused on foot. Planes and arrivals are\n# authored on collision-supported ground, not decoded retail positions.\n");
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
            .filter(|a| a.role == Role::Hostile)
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
            return Err(format!("Passage {label} crowds a hostile"));
        }
        println!(
            "PASS passage {label}: approach {:?} arrival {:?} heading {}; nearest hostile {a:.1}m / {b:.1}m",
            approach.to_array(),
            arrival.to_array(),
            exit.arrival_hint().1
        );
    }

    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    for copy in ROUTE_COPIES {
        std::fs::write(out.join(copy), &connections).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join(CATALOG), rows_out.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Treasures of Aht Urhgan stage (checkpoint 28A), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules, status and staging notes copied) except its route catalogs: world-cop.areas and world-cop.connections are not carried (beside toau.rules a catalog without the Aht Urhgan zones is refused; the predecessor stays the 127-area catalog). The catalog is {CATALOG} with {CONNECTIONS} (rank-ten.connections and jungle.connections are copies of it); rows that pointed into the predecessor are re-pointed here and every other row is verbatim, Mhaura's included.\nAdded: Aht Urhgan Whitegate (owned ROM4/0/3.DAT; {}) and Al Zahbi (owned ROM4/0/2.DAT; {}), plain bakes, both spawn-only with the bakes' exploration spawns. Their open sea and canals are not drawn (no water layer; see the candidates' IDENTIFICATION.md); no cutout override.\nPolicy added: toau.rules (exact world_core::content_policies::TOAU). Eligibility: a nation campaign career only.\nPassages: Whitegate <-> Al Zahbi on foot (world_core::aht_urhgan_zones::Passage; Whitegate's eastern plaza edge and Al Zahbi's western moat bridge); Mhaura <-> Whitegate ferry (world_core::aht_urhgan_zones::Ferry), host-only: examining Dieh Yamilsiah (Mhaura row 57, a session actor and an authored stand-in for the Aht Urhgan boarding) or Tazhaal (Whitegate row 10) carries the traveller one way to the other pier; walking either row is refused. Retail's ship zones (ROM4/0/0, /1) do not parse and are omitted. All planes, arrivals and device placements are authored on sampled collision floor, not decoded retail positions.\nNo missions, residents, enemies or save-format change (28B). Mhaura's population and journals are unchanged. No profiles were opened.\n", base.display(), raws[0].display(), raws[1].display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Treasures of Aht Urhgan stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
