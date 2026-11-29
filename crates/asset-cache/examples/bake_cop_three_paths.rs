//! Chains of Promathia 5-3, Tenzen's and Ulmia's paths stage (checkpoint
//! 27H2). Reads the 119-area `cop-working-r8` stage, never changes it, and
//! writes a NEW catalog directory that carries every r8 file byte for byte
//! (zone bundles, models and caches by hard link; sidecars, rules) and adds:
//! - the three zones of Ulmia's path (`world_core::promathia_zones::ULMIA_ZONES`)
//!   from their visually checked candidate bakes (`cop-ch5c-candidate-r1`),
//!   all plain bakes: Uleguerand Range (owned `ROM3/0/4.DAT`), Bearclaw
//!   Pinnacle (`ROM3/0/5.DAT`) and Boneyard Gully (`ROM3/0/7.DAT`);
//! - their exact populations: Uleguerand's field hostiles, Bearclaw's Wind
//!   Pillar and Snoll Tzar, Boneyard's Dark Miasma and the five Head Wind
//!   opponents, all on level collision-supported floor;
//! - the family STAND-IN rigs they use, all cached before 27H2: the bomb
//!   rig (`models/bomb.creature`, Snoll Tzar and the field Snoll) and the
//!   rabbit rig (`models/forest-hare.creature`, Shikaree X's Rabbit and the
//!   Variable Hare), hard-linked from the 84-area catalog's models
//!   directory after an identity check; the tiger and wyvern rigs are
//!   carried from r8;
//! - the typed `promathia_zones::UlmiaPassage` rows, appended to the r8
//!   route catalogs.
//!
//! It also proves Xarcabard and Attohwa Chasm (the ways in) are in the
//! catalog and checks every Tenzen's and Ulmia's path session actor
//! (`cop_missions::THREE_PATHS_SESSION_ACTORS`) against its host's owned
//! table, collision floor and population.
//!
//! Rows that pointed into r8 are re-pointed here; every other row is kept
//! verbatim. Never opens profiles. FFXI_DATA_DIR is read only for the owned
//! zone DAT identities and the name tables.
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
    norg::{Axis, Exit},
    promathia_zones::{
        self as pz, UlmiaPassage, Zone, BOMB_MODEL, RABBIT_MODEL, TIGER_MODEL, ULMIA_ZONES,
        WYVERN_MODEL,
    },
    zilart_zones::HUME_STANDIN,
};

const AREAS: usize = 119;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const PREDECESSOR_NOTE: &str = "COP-LOUVERANCE-STAGING.txt";
const NOTE: &str = "COP-THREE-PATHS-STAGING.txt";
/// The rigs the populations use: (identity, stage file, new). Every one is a
/// family stand-in cached before 27H2. The tiger and wyvern rigs are carried
/// by r8; the bomb and rabbit rigs are hard-linked from the 84-area
/// catalog's models directory.
const RIGS: [(u64, &str, bool); 4] = [
    (BOMB_MODEL, "models/bomb.creature", true),
    (RABBIT_MODEL, "models/forest-hare.creature", true),
    (TIGER_MODEL, "models/tiger.creature", false),
    (WYVERN_MODEL, "models/wyvern.creature", false),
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
/// Every new passage row of Ulmia's path: (label, source area, destination
/// area, exit, row).
fn passages() -> Vec<(String, u16, u16, Exit, String)> {
    UlmiaPassage::ALL
        .iter()
        .map(|p| {
            (
                format!("{p:?}"),
                p.source_area(),
                p.destination_area(),
                p.exit(),
                p.row(),
            )
        })
        .collect()
}
/// Whether `home` crowds an exit plane's approach strip or an arrival.
fn crowds(home: Vec3, area: u16, margin: f32) -> Option<String> {
    passages()
        .into_iter()
        .find_map(|(label, source, destination, e, _)| {
            let near_arrival = destination == area && e.arrival.distance(home) < margin;
            let near_exit = source == area && {
                let (along, across) = match e.axis {
                    Axis::X => (home.x, home.z),
                    Axis::Z => (home.z, home.x),
                };
                (along - e.plane).abs() < margin
                    && across > e.lateral[0] - margin
                    && across < e.lateral[1] + margin
            };
            (near_arrival || near_exit).then_some(label)
        })
}
struct Staged {
    zone: Zone,
    bin: PathBuf,
    area: Definition,
    visual: area_presentation::Definition,
    registry: Option<String>,
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 6 {
        return Err("bake_cop_three_paths COP_R8_STAGE ULEGUERAND_BUNDLE BEARCLAW_BUNDLE BONEYARD_BUNDLE CACHED_MODELS_DIR NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let raws = [
        canonical(Path::new(&args[1]))?,
        canonical(Path::new(&args[2]))?,
        canonical(Path::new(&args[3]))?,
    ];
    let models_source = canonical(Path::new(&args[4]))?;
    let new_rigs = RIGS
        .iter()
        .filter(|(_, _, new)| *new)
        .map(|(_, file, _)| {
            canonical(&models_source.join(Path::new(file).file_name().ok_or("Rig name")?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let out = Path::new(&args[5]);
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
            .chain(&new_rigs)
            .any(|r| r.starts_with(&out) || r.starts_with(&base))
    {
        return Err("The predecessor stage and candidate bakes stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join(content_policies::COP.name).is_file()
        || base.join(NOTE).exists()
    {
        return Err("Predecessor must be the cop-working-r8 Louverance's path stage".into());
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

    // 2. Predecessor catalog: every row parsed; rows into r8 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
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
        if ULMIA_ZONES
            .iter()
            .any(|z| z.area == b.area_ordinal || z.scene == b.scene)
        {
            return Err("Predecessor already contains an Ulmia's path zone".into());
        }
        bundles.insert(b.area_ordinal, PathBuf::from(f[1]));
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
            "Expected the {AREAS}-area cop-working-r8 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_spires(&populations)?
        || !pz::validate_chapter_two(&populations)?
        || !pz::validate_chapter_three(&populations)?
        || !pz::validate_chapter_four(&populations)?
        || !pz::validate_chapter_five(&populations)?
        || !pz::validate_louverance(&populations)?
        || pz::validate_ulmia(&populations)?
    {
        return Err(
            "Predecessor must carry the Spires, chapters 2 to 5 and Louverance's path, and no Ulmia's path content"
                .into(),
        );
    }
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    if ULMIA_ZONES
        .iter()
        .any(|z| predecessor_connections.contains(&format!("{:016x}", z.scene)))
    {
        return Err("Predecessor connections already mention Ulmia's path".into());
    }
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    // The reused rigs, carried by the predecessor; the new rigs.
    let mut fresh = new_rigs.iter();
    for (model, file, new) in RIGS {
        let source = if new {
            if base.join(file).exists() {
                return Err(format!("Predecessor already carries {file}"));
            }
            fresh.next().ok_or("New rig argument")?.clone()
        } else {
            base.join(file)
        };
        let creature = Creature::read(&source)?;
        if creature.identity()? != model {
            return Err(format!("{} rig identity differs", source.display()));
        }
        println!("PASS rig {model:016x} {file} ({})", source.display());
    }

    // 3. Each zone: baked scene == verified == owned DAT; supported spawn;
    // owned name-table binding; exactly its residents and hostiles on level
    // ground, clear of the spawn, each other and its passages.
    let mut worlds = BTreeMap::new();
    let mut staged = Vec::new();
    for (zone, raw) in ULMIA_ZONES.iter().zip(&raws) {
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
        let residents = pz::ulmia_residents(zone.area).collect::<Vec<_>>();
        let hostiles = pz::field_hostiles(zone.area)
            .iter()
            .chain(pz::battlefield_foes(zone.area))
            .copied()
            .collect::<Vec<_>>();
        let mut placements: Vec<Placement> = Vec::new();
        for r in &residents {
            let home = feet(&w, r.home)?;
            if home.distance(spawn) < 3. {
                return Err(format!("{} resident crowds the spawn", zone.name));
            }
            if let Some(p) = crowds(home, zone.area, 3.) {
                return Err(format!("{} resident crowds passage {p}", zone.name));
            }
            if hostiles.iter().any(|h| h.home.distance(home) < 12.) {
                return Err(format!("{} resident crowds a hostile", zone.name));
            }
            placements.push(Placement {
                id: r.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            });
        }
        for (i, h) in hostiles.iter().enumerate() {
            let home = feet(&w, h.home)?;
            if home.distance(spawn) < 15. {
                return Err(format!(
                    "{} hostile {:#010x} crowds the spawn",
                    zone.name, h.id
                ));
            }
            if let Some(p) = crowds(home, zone.area, 12.) {
                return Err(format!(
                    "{} hostile {:#010x} crowds passage {p}",
                    zone.name, h.id
                ));
            }
            if hostiles[..i].iter().any(|o| o.home.distance(home) < 3.) {
                return Err(format!("{} hostiles overlap", zone.name));
            }
            placements.push(Placement {
                id: h.id,
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            });
        }
        let area = area::convert_with_spawn(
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
        area::verify_sources(&area, &entities, &names)?;
        area.validate_scene(b.zone, &w)?;
        world_core::landscapes::validate(&area)?;
        world_core::enemies::builtin()?.validate_area(&area)?;
        world_core::battle_group::builtin()?.validate_area(&area)?;
        pz::validate_population(&area)?;
        let bindings = residents
            .iter()
            .map(|r| Binding {
                id: r.id,
                kind: Kind::AuthoredBook,
                model: 0,
                scale: 1.,
                yaw: 0.,
            })
            .chain(hostiles.iter().map(|h| Binding {
                id: h.id,
                kind: if h.model == HUME_STANDIN {
                    Kind::BundledHumeHostile
                } else {
                    Kind::RegisteredCreature
                },
                model: h.model,
                scale: 1.,
                yaw: 0.,
            }))
            .collect::<Vec<_>>();
        let hume = hostiles.iter().any(|h| h.model == HUME_STANDIN);
        let visual = area_presentation::Definition::new_with_hume(
            &area,
            0,
            if hume { b.character.identity()? } else { 0 },
            bindings,
        )?;
        let mut models = hostiles
            .iter()
            .map(|h| h.model)
            .filter(|m| *m != HUME_STANDIN)
            .collect::<Vec<_>>();
        models.sort_unstable();
        models.dedup();
        let registry = if models.is_empty() {
            visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
            None
        } else {
            let mut registry = String::from("FFXI_CREATURES_V1\n");
            for m in models {
                let (_, file, _) = RIGS
                    .iter()
                    .find(|(id, _, _)| *id == m)
                    .ok_or(format!("{} uses an unexpected rig {m:016x}", zone.name))?;
                registry += &format!("{m:016x}\t{file}\n");
            }
            Some(registry)
        };
        for r in &residents {
            let a = area.actor(r.id).ok_or("Converted resident")?;
            println!(
                "PASS {} resident {:#010x} row{} {:?} at {:?}",
                zone.name,
                r.id,
                a.source_row,
                a.name,
                a.home.to_array()
            );
        }
        for h in &hostiles {
            let a = area.actor(h.id).ok_or("Converted hostile")?;
            let def = world_core::enemies::builtin()?.actor(h.id)?;
            println!(
                "PASS {} hostile {:#010x} row{} {:?} enemy {} level{} hp{} damage{} exp{} gil{} {} at {:?}",
                zone.name,
                h.id,
                a.source_row,
                a.name,
                def.reference.id,
                def.level,
                def.hp,
                def.damage,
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
            "PASS {} ({}) scene {:016x} spawn {:?} entity source {:016x}; {} residents, {} hostiles",
            zone.name,
            zone.area,
            b.zone,
            spawn.to_array(),
            area.binding().entity_source,
            residents.len(),
            hostiles.len()
        );
        worlds.insert(zone.area, w);
        staged.push(Staged {
            zone: *zone,
            bin: raw.clone(),
            area,
            visual,
            registry,
        });
    }
    for (_, source, destination, _, _) in passages() {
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

    // 3b. The ways in: exactly one Xarcabard and one Attohwa Chasm area.
    for (scene, name) in [
        (pz::XARCABARD_SCENE, "Xarcabard"),
        (pz::ATTOHWA_CHASM.scene, "Attohwa Chasm"),
    ] {
        if populations
            .iter()
            .filter(|p| p.binding().scene == scene)
            .count()
            != 1
        {
            return Err(format!("Ulmia's path needs one {name} area"));
        }
    }

    // 3c. The Tenzen's and Ulmia's path session actors: owned row and name
    // of their host's own table; on the host's collision floor (the
    // authority's re-grounding rule, and a level footprint), clear of every
    // population actor and of every exit plane and arrival there.
    for a in &cop_missions::THREE_PATHS_SESSION_ACTORS {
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
        let routes = world_host::connections::Graph::parse(predecessor_connections.as_bytes())?;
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

    // 4. New stage: r8 carried byte for byte (bundles, models and caches by
    // hard link) and the Ulmia's path zones and rigs added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG
            || name == CONNECTIONS
            || name == PREDECESSOR_NOTE
            || ROUTE_COPIES.contains(&name.as_str())
        {
            continue;
        }
        if ULMIA_ZONES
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
    for ((_, file, _), source) in RIGS.iter().filter(|(_, _, new)| *new).zip(&new_rigs) {
        std::fs::hard_link(source, out.join(file)).map_err(|e| e.to_string())?;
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
        let creatures = match &s.registry {
            Some(registry) => {
                std::fs::write(file("creatures"), registry).map_err(|e| e.to_string())?;
                let parsed = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
                let b = ExplorationBundle::read(&file("bin"))?;
                s.visual.validate_registry(
                    &s.area,
                    b.creature.as_ref(),
                    Some(&b.character),
                    &parsed,
                )?;
                file("creatures").display().to_string()
            }
            None => "-".into(),
        };
        rows.push(format!(
            "{}\t{}\t{}\t-\t{}\t-\t-\t{creatures}",
            s.zone.name,
            file("bin").display(),
            file("area").display(),
            file("presentation").display(),
        ));
        populations.push(s.area.clone());
    }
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
    let pup = out.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    if pup.is_file() {
        asset_cache::puppetmaster_appearance::Registry::references(&pup)?;
    }

    // 5. Connections: predecessor rows unchanged, plus the Ulmia's path
    // passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Chains of Promathia 5-3, Ulmia's path (world_core::promathia_zones::UlmiaPassage):\n# Xarcabard <-> Uleguerand Range <-> Bearclaw Pinnacle and Attohwa Chasm <-> Boneyard Gully\n# (walking, both directions; Head Wind and Flames for the Dead are fought where the player\n# stands). Planes and arrivals are authored on collision-supported ground, not decoded\n# retail positions.\n");
    for (_, _, _, _, row) in passages() {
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
    for (label, source, destination, _, row) in passages() {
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
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia 5-3 three paths stage (checkpoint 27H2), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link); rows that pointed into the predecessor are re-pointed here and every other row is verbatim. The predecessor route catalogs are kept and the Ulmia's path passages appended.\nAdded (plain bakes, no local override; Boneyard's 0x2000 cutouts are all plant objects): Uleguerand Range (owned ROM3/0/4.DAT; {}), Bearclaw Pinnacle (owned ROM3/0/5.DAT; {}) and Boneyard Gully (owned ROM3/0/7.DAT; {}).\nRigs (family STAND-INS, all cached before 27H2; no model of these foes is identified): models/bomb.creature ({}) and models/forest-hare.creature ({}), hard-linked from the 84-area catalog's models directory with their identities checked; the tiger and wyvern rigs are carried.\nPopulations (owned name-table identities, authored placements): Uleguerand's Variable Hare (rabbit rig), Uleguerand Tiger (tiger rig) and Snoll (bomb rig), bound to cop-enemies.txt (authored levels and values, not retail); Bearclaw's Wind Pillar (row 87, the Flames for the Dead entrance) and Snoll Tzar (row 1, bomb rig); Boneyard's Dark Miasma (row 213, the Head Wind entrance) and Shikaree Z, Y and X (rows 1-3, Hume STAND-INS), Shikaree Z's Wyvern (row 4, wyvern rig) and Shikaree X's Rabbit (row 5, rabbit rig). Battlefield rows award no EXP or gil.\nPassages (world_core::promathia_zones::UlmiaPassage): Xarcabard <-> Uleguerand Range <-> Bearclaw Pinnacle and Attohwa Chasm <-> Boneyard Gully (walking), authored on collision-supported ground (not retail zone lines).\nSession actors (added at runtime with the three-paths capability, never part of a population): Hinaree, Chasalvige and Yoran-Oran (Ulmia's path speakers) and a La Theine Plateau \"???\", Pso'Xja's Avatar Gate, a Batallia Downs \"???\" and a Lower Delkfutt's Tower Cermet Door (Tenzen's path objects).\nMissions: Chains of Promathia 5-3 Three Paths completes when all three paths are walked, in any order: Louverance's (27H), Tenzen's (talks; the gargoyle and Disaster Idol fights are authored outcomes) and Ulmia's (Head Wind, then Flames for the Dead, both real fights). The line then stops at 6-1 For Whom the Verse is Sung. No profiles were opened.\n", base.display(), raws[0].display(), raws[1].display(), raws[2].display(), new_rigs[0].display(), new_rigs[1].display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia three paths stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
