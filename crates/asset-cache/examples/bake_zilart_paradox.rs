//! Rise of the Zilart Apocalypse Nigh stage (checkpoint 27R). Reads the
//! 127-area `cop-working-r19` stage, never changes it, and writes a NEW
//! catalog directory that carries every r19 file byte for byte (zone bundles,
//! models and caches by hard link; sidecars, rules) and adds:
//! - Empyreal Paradox's extended population (`empyreal-paradox-zilart.area`):
//!   r19's Promathia exactly as it was, plus Kam'lanaut and Eald'narche
//!   (owned rows 9 and 10, `world_core::zilart_paradox::NIGH_FOES`) on the
//!   second arena's collision floor, and its presentation (the pair on the
//!   bundled Hume stand-in; Promathia keeps his owned rig). The r19 bundle and
//!   creature registry are reused unchanged;
//! - the typed `zilart_paradox::NighPassage` rows (Ru'Aun Gardens <->
//!   Empyreal Paradox, host-taken), appended to the r19 route catalogs;
//! - the exact `zilart-paradox.rules` policy, so Apocalypse Nigh is fought
//!   there once Chains of Promathia 8-4 Dawn is complete.
//!
//! Rows that pointed into r19 are re-pointed here; only Empyreal Paradox's
//! row names the new sidecars. Never opens profiles. FFXI_DATA_DIR is read
//! only for the owned zone DAT identity and the name tables.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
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
    content_policies,
    norg::Axis,
    promathia_zones as pz,
    zilart_paradox::{self as zp, NighPassage, NIGH_FOES},
    zilart_zones::{self as zz, HUME_STANDIN},
};

const AREAS: usize = 127;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const ROUTE_COPIES: [&str; 2] = ["rank-ten.connections", "jungle.connections"];
const PREDECESSOR_NOTE: &str = "COP-PARADOX-STAGING.txt";
const NOTE: &str = "ZILART-PARADOX-STAGING.txt";
/// The new sidecar stem; r19's `empyreal-paradox.*` are carried unchanged.
const STEM: &str = "empyreal-paradox-zilart";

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
/// Whether `home` crowds a Nigh passage's approach strip or an arrival.
fn crowds(home: Vec3, area: u16, margin: f32) -> Option<String> {
    NighPassage::ALL.into_iter().find_map(|p| {
        let e = p.exit();
        let near_arrival = p.destination_area() == area && e.arrival.distance(home) < margin;
        let near_exit = p.source_area() == area && {
            let (along, across) = match e.axis {
                Axis::X => (home.x, home.z),
                Axis::Z => (home.z, home.x),
            };
            (along - e.plane).abs() < margin
                && across > e.lateral[0] - margin
                && across < e.lateral[1] + margin
        };
        (near_arrival || near_exit).then(|| format!("{p:?}"))
    })
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err(
            "bake_zilart_paradox COP_R19_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into(),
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
        || base.join(NOTE).exists()
        || base.join(content_policies::ZILART_PARADOX.name).exists()
    {
        return Err("Predecessor must be the cop-working-r19 Empyreal Paradox stage".into());
    }
    let campaign = Path::new(env!("CARGO_MANIFEST_DIR")).join("../world-core/content/campaign");
    for (policy, source) in [
        (content_policies::ZILART, "zilart-policy.txt"),
        (content_policies::COP, "cop-policy.txt"),
        (content_policies::COP_DAWN, "cop-dawn-policy.txt"),
        (content_policies::COP_PARADOX, "cop-paradox-policy.txt"),
    ] {
        if !same_bytes(&base.join(policy.name), &campaign.join(source))? {
            return Err(format!(
                "Predecessor {} differs from the policy",
                policy.name
            ));
        }
    }
    world_core::cop_missions::validate_definition()?;
    world_core::zilart_missions::validate_definition()?;
    zp::validate_definition()?;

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

    // 2. Predecessor catalog: every row parsed; rows into r19 re-pointed.
    let zone = pz::EMPYREAL_PARADOX;
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut bundles = BTreeMap::new();
    let mut paradox_row = None;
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
        bundles.insert(b.area_ordinal, PathBuf::from(f[1]));
        let repointed = f
            .iter()
            .map(|col| {
                let p = Path::new(col);
                if *col != "-" && p.parent() == Some(base.as_path()) {
                    out.join(p.file_name().unwrap()).display().to_string()
                } else {
                    (*col).to_owned()
                }
            })
            .collect::<Vec<_>>();
        if b.area_ordinal == zone.area {
            if paradox_row.is_some() {
                return Err("Predecessor lists Empyreal Paradox twice".into());
            }
            paradox_row = Some((rows.len(), repointed.clone(), population.clone()));
        }
        rows.push(repointed.join("\t"));
        populations.push(population);
    }
    if populations.len() != AREAS {
        return Err(format!(
            "Expected the {AREAS}-area cop-working-r19 catalog, found {}",
            populations.len()
        ));
    }
    if !pz::validate_paradox(&populations)?
        || zp::validate(&populations)?
        || !pz::validate_bibiki(&populations)?
        || !pz::validate_psoxja(&populations)?
        || !pz::validate_chapter_eight(&populations)?
    {
        return Err(
            "Predecessor must carry Empyreal Paradox with exactly Promathia (the r19 shape)".into(),
        );
    }
    zz::validate_arenas(&populations)?;
    let (paradox_index, mut paradox_cols, old) =
        paradox_row.ok_or("Predecessor lacks Empyreal Paradox")?;
    let predecessor_connections =
        std::fs::read_to_string(base.join(CONNECTIONS)).map_err(|e| e.to_string())?;
    for copy in ROUTE_COPIES {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())?
            != predecessor_connections
        {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    if NighPassage::ALL
        .iter()
        .any(|p| predecessor_connections.contains(&p.row()))
    {
        return Err("Predecessor connections already carry the Apocalypse Nigh rows".into());
    }

    // 3. Empyreal Paradox's extended population on the r19 bundle: Promathia
    // exactly as r19 has him, the pair on the second arena's level floor,
    // clear of the arrival, each other, Promathia and the passages.
    let bin = PathBuf::from(&paradox_cols[1]);
    let bundle_path = base.join(bin.file_name().ok_or("Paradox bundle name")?);
    let b = ExplorationBundle::read(&bundle_path)?;
    let expected = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == zone.area)
        .ok_or("Missing verified landscape")?;
    let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
    if b.zone != expected.scene
        || b.zone != zone.scene
        || b.zone != world_host::save::zone_identity(&owned)
        || b.world_effects.len() != 27
        || b.format_version() != 14
    {
        return Err("Empyreal Paradox bundle differs from the 27Q bake".into());
    }
    let w = collision(&b);
    let entities = read(
        zone.entity_slot() as usize,
        formats::entity_names::MAX_BYTES,
    )?;
    let spawn = old.spawn().ok_or("r19 Paradox spawn")?;
    let arrival = stand(&w, zp::ARRIVAL)?;
    let mut placements = old
        .actors()
        .iter()
        .map(|a| Placement {
            id: a.id,
            home: a.home,
            radius: a.radius,
            height: a.height,
            role: a.role,
        })
        .collect::<Vec<_>>();
    if placements.len() != pz::DAWN_FOES.len() {
        return Err("r19 Empyreal Paradox must hold exactly Promathia".into());
    }
    for (i, h) in NIGH_FOES.iter().enumerate() {
        let home = feet(&w, h.home)?;
        if !zp::on_arena(home) {
            return Err(format!("{:#010x} is off the second arena", h.id));
        }
        if home.distance(arrival) < 15. || home.distance(spawn) < 15. {
            return Err(format!("{:#010x} crowds the arrival or spawn", h.id));
        }
        if let Some(p) = crowds(home, zone.area, 12.) {
            return Err(format!("{:#010x} crowds passage {p}", h.id));
        }
        if NIGH_FOES[..i].iter().any(|o| o.home.distance(home) < 8.)
            || old.actors().iter().any(|a| a.home.distance(home) < 100.)
        {
            return Err("The pair overlaps or crowds Promathia's arena".into());
        }
        placements.push(Placement {
            id: h.id,
            home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        });
    }
    let new_area = area::convert_with_spawn(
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
    area::verify_sources(&new_area, &entities, &names)?;
    new_area.validate_scene(b.zone, &w)?;
    world_core::landscapes::validate(&new_area)?;
    world_core::enemies::builtin()?.validate_area(&new_area)?;
    world_core::battle_group::builtin()?.validate_area(&new_area)?;
    pz::validate_population(&new_area)?;
    if !zp::holds_nigh(&new_area)
        || new_area.binding() != old.binding()
        || old.actors().iter().any(|a| new_area.actor(a.id) != Some(a))
    {
        return Err("Promathia or the binding changed from r19".into());
    }
    let in_base = |col: &str| base.join(Path::new(col).file_name().unwrap_or_default());
    let old_visual = area_presentation::read(&in_base(&paradox_cols[4]), &old)?;
    let bindings = old_visual
        .bindings()
        .iter()
        .copied()
        .chain(NIGH_FOES.iter().map(|h| Binding {
            id: h.id,
            kind: Kind::BundledHumeHostile,
            model: 0,
            scale: 1.,
            yaw: 0.,
        }))
        .collect::<Vec<_>>();
    let visual = area_presentation::Definition::new_with_hume(
        &new_area,
        0,
        b.character.identity()?,
        bindings,
    )?;
    let registry = asset_cache::creature_registry::Registry::read(&in_base(&paradox_cols[7]))?;
    visual.validate_registry(
        &new_area,
        b.creature.as_ref(),
        Some(&b.character),
        &registry,
    )?;
    for h in &NIGH_FOES {
        let a = new_area.actor(h.id).ok_or("Converted hostile")?;
        let def = world_core::enemies::builtin()?.actor(h.id)?;
        if h.model != HUME_STANDIN || a.source_row != h.row || a.name != h.name {
            return Err(format!("{:#010x} identity differs", h.id));
        }
        println!(
            "PASS Empyreal Paradox hostile {:#010x} row{} {:?} enemy {} level{} hp{} damage{} exp{} gil{} hume-standin at {:?}",
            h.id,
            a.source_row,
            a.name,
            def.reference.id,
            def.level,
            def.hp,
            def.damage,
            def.base_exp,
            def.gil,
            a.home.to_array()
        );
    }
    println!(
        "PASS Empyreal Paradox ({}) scene {:016x} spawn {:?}: Promathia kept, {} actors",
        zone.area,
        b.zone,
        spawn.to_array(),
        new_area.actors().len()
    );
    let mut next = populations.clone();
    let slot = next
        .iter()
        .position(|a| a.binding().area_ordinal == zone.area)
        .ok_or("Paradox population")?;
    next[slot] = new_area.clone();
    if !zp::validate(&next)?
        || !pz::validate_paradox(&next)?
        || !pz::validate_bibiki(&next)?
        || !pz::validate_psoxja(&next)?
        || !pz::validate_chapter_eight(&next)?
        || !pz::validate_late(&next)?
        || !pz::validate_ulmia(&next)?
        || !pz::validate_louverance(&next)?
        || !pz::validate_chapter_five(&next)?
        || !pz::validate_chapter_four(&next)?
        || !pz::validate_chapter_three(&next)?
        || !pz::validate_chapter_two(&next)?
        || !pz::validate_spires(&next)?
    {
        return Err("The new stage lacks Apocalypse Nigh or an earlier Promathia shape".into());
    }
    zz::validate_arenas(&next)?;

    // 4. The way in: exactly one Ru'Aun Gardens area whose Pincerstone is
    // the step 19 entrance; the passages on supported ground, clear of every
    // hostile.
    let ruaun = next
        .iter()
        .filter(|a| a.binding().scene == zz::RU_AUN_GARDENS.scene)
        .collect::<Vec<_>>();
    let [ruaun] = ruaun.as_slice() else {
        return Err("Apocalypse Nigh needs one Ru'Aun Gardens area".into());
    };
    let stone = ruaun
        .actor(world_core::zilart_missions::PINCERSTONE)
        .ok_or("Ru'Aun Gardens lacks the Pincerstone")?;
    if world_core::zilart_missions::stage(zp::STEP).map(|s| (s.scene, s.actor))
        != Some((zz::RU_AUN_GARDENS.scene, stone.id))
    {
        return Err("The Pincerstone is not step 19's entrance".into());
    }
    let ruaun_world = collision(&ExplorationBundle::read(
        bundles
            .get(&zz::RU_AUN_GARDENS.area)
            .ok_or("Ru'Aun bundle")?,
    )?);
    for p in NighPassage::ALL {
        if !p.arrival_clear_of_return() {
            return Err(format!("Passage {p:?} arrival sits on its return"));
        }
    }
    if NighPassage::ParadoxToRuAun
        .exit()
        .arrival
        .distance(stone.home)
        < 3.
    {
        return Err("The Ru'Aun arrival crowds the Pincerstone".into());
    }

    // 5. New stage: r19 carried byte for byte and the new sidecars added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG || name == CONNECTIONS || ROUTE_COPIES.contains(&name.as_str()) {
            continue;
        }
        if name.starts_with(&format!("{STEM}.")) {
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
    let file = |x: &str| out.join(format!("{STEM}.{x}"));
    area::write(&file("area"), &new_area)?;
    if area::read(&file("area"))? != new_area {
        return Err("Published Empyreal Paradox area differs".into());
    }
    area_presentation::write(&file("presentation"), &visual)?;
    if area_presentation::read(&file("presentation"), &new_area)? != visual {
        return Err("Published Empyreal Paradox presentation differs".into());
    }
    paradox_cols[2] = file("area").display().to_string();
    paradox_cols[4] = file("presentation").display().to_string();
    rows[paradox_index] = paradox_cols.join("\t");

    // 6. Connections: predecessor rows unchanged, plus the Nigh passages.
    let mut connections = predecessor_connections.clone();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections.push_str("# Rise of the Zilart Apocalypse Nigh (world_core::zilart_paradox::NighPassage):\n# Ru'Aun Gardens (the Pincerstone) <-> Empyreal Paradox's second arena (the host takes it\n# itself and refuses it on foot). Planes and arrivals are authored on collision-supported\n# ground, not decoded retail positions.\n");
    for p in NighPassage::ALL {
        connections.push_str(&p.row());
        connections.push('\n');
    }
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?
        .with_kazham_services(&next)?;
    let scenes = next.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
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
        next.iter()
            .filter(|a| a.binding().area_ordinal == area)
            .flat_map(|a| a.actors())
            .filter(|a| a.role == Role::Hostile)
            .map(|a| a.home.distance(p))
            .fold(f32::INFINITY, f32::min)
    };
    let world = |area: u16| {
        if area == zone.area {
            &w
        } else {
            &ruaun_world
        }
    };
    for p in NighPassage::ALL {
        let exit = graph.typed_edge(&p.row()).ok_or("Passage row missing")?;
        let approach = stand(world(p.source_area()), exit.source_approach_hint())?;
        let arrival = stand(world(p.destination_area()), exit.arrival_hint().0)?;
        let (a, b) = (
            nearest(p.source_area(), approach),
            nearest(p.destination_area(), arrival),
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
    let policy = content_policies::ZILART_PARADOX;
    std::fs::write(out.join(policy.name), policy.source).map_err(|e| e.to_string())?;
    std::fs::write(out.join(NOTE), format!("Private Rise of the Zilart Apocalypse Nigh stage (checkpoint 27R), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link); rows that pointed into the predecessor are re-pointed here and every other row is verbatim, except that Empyreal Paradox's row names {STEM}.area and {STEM}.presentation (its bundle and creature registry are r19's). The predecessor route catalogs are kept and the Apocalypse Nigh passages appended.\nPopulation (owned name-table identity, authored placement): r19's Promathia unchanged, plus Kam'lanaut (row 9) and Eald'narche (row 10), the second arena's pair of rows 7-12, on the second arena's floor, hidden until Apocalypse Nigh opens, on the bundled Hume stand-in. No EXP or gil (zilart-enemies.txt, authored values).\nPassages (world_core::zilart_paradox::NighPassage): Ru'Aun Gardens <-> Empyreal Paradox, host-taken (refused on foot), authored on collision-supported ground (not retail zone lines).\nPolicy added: zilart-paradox.rules. Missions: Rise of the Zilart Apocalypse Nigh (step 19) is fought against Kam'lanaut and Eald'narche together (battlefield::ZILART[7]), opened at Ru'Aun Gardens' Pincerstone once Chains of Promathia 8-4 Dawn is complete. A save that won the 26S authored outcome (index 6), or holds it open, stays valid. No ZIL1 or BCF1 layout change. No profiles were opened.\n", base.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Zilart Apocalypse Nigh stage {}: {} areas / {} walking edges / {} services / {carried} carried entries. No profile changes.",
        out.display(),
        next.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}
