//! Chains of Promathia mission stage (checkpoint 27B). Reads the 101-area
//! `cop-working-r1` stage, never changes it, and writes a NEW catalog
//! directory that carries every r1 file byte for byte (zone bundles and
//! caches by hard link, sidecars, rules, route catalogs) except:
//! - Tavnazian Safehold's population and presentation, which now hold its two
//!   mission residents (`world_core::promathia_zones::SAFEHOLD_RESIDENTS`:
//!   Justinius and Despachiaire, owned rows of the Safehold name table at
//!   authored placements re-grounded on the baked collision floor, with the
//!   same marker presentation Norg's residents use);
//! - `cop.rules`, the exact Chains of Promathia policy file, added beside the
//!   catalog.
//!
//! Upper Jeuno and Ru'Lude Gardens are NOT changed: their populations belong
//! to the 84-area catalog (and every saved visit). The policy adds Monberaux
//! and Pherimociel there as session speakers (`world_core::cop_missions`);
//! this baker only proves their authored positions stand on those baked
//! landscapes, clear of residents, spawns and exits. Rows that pointed into
//! r1 are re-pointed here; every other row is kept verbatim. Writes
//! `world-cop.areas` (and copies the r1 route catalogs unchanged). Never opens
//! profiles. FFXI_DATA_DIR is read only for the owned Safehold DAT identity
//! and the name tables.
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
use world_core::{
    area::Role, collision::CollisionWorld, content_policies, cop_missions, promathia_zones as pz,
};

const AREAS: usize = 101;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: [&str; 3] = [
    "world-cop.connections",
    "rank-ten.connections",
    "jungle.connections",
];
const PREDECESSOR_NOTE: &str = "COP-STAGING.txt";
const NOTE: &str = "COP-MISSIONS-STAGING.txt";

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
        return Err("bake_cop_missions COP_R1_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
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
    if !base.join(PREDECESSOR_NOTE).is_file() || base.join(content_policies::COP.name).exists() {
        return Err("Predecessor must be the cop-working-r1 stage without cop.rules".into());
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

    // 2. Predecessor catalog: every row parsed; rows into r1 re-pointed.
    let catalog = std::fs::read_to_string(base.join(CATALOG)).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = std::collections::BTreeMap::new();
    let mut safehold_row = None;
    for line in catalog.lines() {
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
        bundles.insert((b.area_ordinal, b.scene), PathBuf::from(f[1]));
        let row = f
            .iter()
            .map(|col| {
                let p = Path::new(col);
                if *col != "-" && p.parent() == Some(base.as_path()) {
                    out.join(p.file_name().unwrap()).display().to_string()
                } else {
                    (*col).to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\t");
        if b.area_ordinal == pz::TAVNAZIAN_SAFEHOLD.area {
            if safehold_row.is_some() || f[0] != pz::TAVNAZIAN_SAFEHOLD.name {
                return Err("Expected one Tavnazian Safehold row".into());
            }
            pz::validate_population(&population)?;
            if !population.actors().is_empty() {
                return Err("Predecessor Safehold is not the spawn-only 27A population".into());
            }
            safehold_row = Some((rows.len(), population.clone()));
        }
        rows.push(row);
        populations.push(population);
    }
    if populations.len() != AREAS {
        return Err(format!(
            "Expected the {AREAS}-area cop-working-r1 catalog, found {}",
            populations.len()
        ));
    }
    let (safehold_index, before) = safehold_row.ok_or("Predecessor lacks Tavnazian Safehold")?;
    let connections =
        std::fs::read_to_string(base.join(CONNECTIONS[0])).map_err(|e| e.to_string())?;
    for copy in &CONNECTIONS[1..] {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())? != connections {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?;

    // 3. Safehold residents on the owned landscape and name table.
    let zone = pz::TAVNAZIAN_SAFEHOLD;
    let bin = base.join(format!("{}.bin", zone.stem));
    let b = ExplorationBundle::read(&bin)?;
    let expected = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == zone.area)
        .ok_or("Missing verified landscape")?;
    let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
    if b.zone != expected.scene
        || b.zone != zone.scene
        || b.zone != world_host::save::zone_identity(&owned)
    {
        return Err("Tavnazian Safehold landscape/source differs".into());
    }
    let w = collision(&b);
    let entities = read(
        zone.entity_slot() as usize,
        formats::entity_names::MAX_BYTES,
    )?;
    let spawn = before.spawn().ok_or("Safehold spawn")?;
    let placements = pz::SAFEHOLD_RESIDENTS
        .iter()
        .map(|r| {
            Ok(Placement {
                id: r.id,
                role: Role::Interactable,
                home: stand(&w, r.home)?,
                radius: 0.3,
                height: 1.8,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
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
    if !pz::safehold_residents_placed(&area)
        || area.binding() != before.binding()
        || area.spawn() != before.spawn()
    {
        return Err("Safehold residents changed its binding or spawn".into());
    }
    // Clear of the spawn, each other and every passage end in the Safehold.
    for r in area.actors() {
        let near_exit = graph
            .edges()
            .iter()
            .filter(|e| e.source() == zone.scene)
            .map(|e| e.source_approach_hint().distance(r.home))
            .chain(
                graph
                    .edges()
                    .iter()
                    .filter(|e| e.destination() == zone.scene)
                    .map(|e| e.arrival_hint().0.distance(r.home)),
            )
            .fold(f32::INFINITY, f32::min);
        if r.home.distance(spawn) < 3. || near_exit < 12. {
            return Err(format!("{} crowds the spawn or a passage", r.name));
        }
        println!(
            "PASS resident {:#010x} {} row {} at {:?}; spawn {:.1}m, nearest passage end {near_exit:.1}m",
            r.id,
            r.name,
            r.source_row,
            r.home.to_array(),
            r.home.distance(spawn)
        );
    }
    let visual = area_presentation::Definition::new(
        &area,
        0,
        pz::SAFEHOLD_RESIDENTS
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

    // 4. Session speakers: authored positions stand on the 84-area landscapes,
    // clear of residents, spawns and exits; those populations are unchanged.
    for a in cop_missions::SESSION_ACTORS {
        let host = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [host] = host.as_slice() else {
            return Err(format!("Expected one area for {}", a.name));
        };
        let bundle = ExplorationBundle::read(&bundles[&(a.area, a.scene)])?;
        if bundle.zone != a.scene {
            return Err(format!("{} landscape differs", a.name));
        }
        let at = stand(&collision(&bundle), a.home)?;
        if (at.y - a.home.y).abs() > 0.01 {
            return Err(format!(
                "{} authored height is not the sampled floor",
                a.name
            ));
        }
        let residents = host
            .actors()
            .iter()
            .map(|x| x.home.distance(at))
            .fold(f32::INFINITY, f32::min);
        let entry = host.spawn().map_or(f32::INFINITY, |s| s.distance(at));
        let exits = graph
            .edges()
            .iter()
            .filter(|e| e.source() == a.scene)
            .map(|e| e.source_approach_hint().distance(at))
            .chain(
                graph
                    .edges()
                    .iter()
                    .filter(|e| e.destination() == a.scene)
                    .map(|e| e.arrival_hint().0.distance(at)),
            )
            .fold(f32::INFINITY, f32::min);
        if host.actor(a.id).is_some() || residents < 3. || entry < 3. || exits < 12. {
            return Err(format!("{} crowds its area", a.name));
        }
        println!(
            "PASS session speaker {:#010x} {} (area {}) at {:?}; nearest resident {residents:.1}m, spawn {entry:.1}m, nearest passage end {exits:.1}m; population unchanged",
            a.id,
            a.name,
            a.area,
            at.to_array()
        );
    }

    // 5. New stage: r1 carried byte for byte except the Safehold sidecars.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let replaced = [
        format!("{}.area", zone.stem),
        format!("{}.presentation", zone.stem),
    ];
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if replaced.contains(&name) || name == CATALOG || name == PREDECESSOR_NOTE {
            continue;
        }
        if name == NOTE || name == content_policies::COP.name {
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
    let file = |x: &str| out.join(format!("{}.{x}", zone.stem));
    area::write(&file("area"), &area)?;
    if area::read(&file("area"))? != area {
        return Err("Published Safehold area differs".into());
    }
    area_presentation::write(&file("presentation"), &visual)?;
    if area_presentation::read(&file("presentation"), &area)? != visual {
        return Err("Published Safehold presentation differs".into());
    }
    populations
        .iter_mut()
        .filter(|p| p.binding().area_ordinal == zone.area)
        .for_each(|p| *p = area.clone());
    std::fs::write(
        out.join(content_policies::COP.name),
        content_policies::COP.source,
    )
    .map_err(|e| e.to_string())?;
    let text = rows.join("\n") + "\n";
    if !rows[safehold_index].contains(&file("area").display().to_string()) {
        return Err("Safehold row was not re-pointed".into());
    }
    std::fs::write(out.join(CATALOG), &text).map_err(|e| e.to_string())?;
    for copy in CONNECTIONS {
        if !same_bytes(&base.join(copy), &out.join(copy))? {
            return Err(format!("Carried {copy} differs"));
        }
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia mission stage (checkpoint 27B), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles and caches by hard link) except safehold.area and safehold.presentation; rows that pointed into the predecessor are re-pointed here and every other row is verbatim. The route catalogs are unchanged.\nAdded: cop.rules (exact world_core::content_policies::COP) and Tavnazian Safehold's two mission residents, Justinius (0x0101a00a, row 9) and Despachiaire (0x0101a009, row 8), owned identities of the Safehold name table at authored placements re-grounded on the baked collision floor (not decoded retail positions), with the marker presentation Norg's residents use.\nUpper Jeuno and Ru'Lude Gardens are unchanged: Monberaux (0x010f4001) and Pherimociel (0x010f300f) are session speakers the authority adds while the policy is on, at authored positions checked here against those baked landscapes.\nMissions: Chains of Promathia 1-1, 1-2, 2-1 and 2-2 as authored text stages; the line stops at 1-3 The Mothercrystals until the Spires (27C). No profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia mission stage {}: {} areas, {carried} carried entries, cop.rules added, Safehold residents placed. No profile changes.",
        out.display(),
        populations.len()
    );
    Ok(())
}
