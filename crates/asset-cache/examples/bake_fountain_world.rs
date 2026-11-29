//! Owned-source8-1 actor/ordinary-exit staging. No quest activation or profiles.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{io::Read, path::Path};
use world_core::{
    area::Role,
    collision::{CollisionWorld, Player},
    nation_mission::finale::{self as mission, world as poses},
};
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
fn feet(w: &CollisionWorld, x: f32, y: f32, z: f32) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(x, z), y + 1.)
        .ok_or(format!("No floor near{x}/{y}/{z}"))?;
    let p = Vec3::new(x, g.height, z);
    if (g.height - y).abs() > 2. || !w.can_stand(p, 0.3) {
        return Err(format!("Wrong floor/body at{p:?} nearY{y}"));
    }
    Ok(p)
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 4 {
        return Err("bake_fountain_world RANK8_PACKAGE FINALE_LAND_STAGE FINALE_MODEL_STAGE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let root =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let base = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let land = Path::new(&a[1]).canonicalize().map_err(|e| e.to_string())?;
    let models = Path::new(&a[2]).canonicalize().map_err(|e| e.to_string())?;
    let out = Path::new(&a[3]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) {
        return Err("Use a NEW private external target stage".into());
    }
    poses::validate_definition()?;
    let q = ExplorationBundle::read(&land.join("quicksand-raw.bin"))?;
    let qw = collision(&q);
    let expected = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == 208)
        .ok_or("Missing verified Quicksand")?;
    let source = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
    if q.zone != expected.scene
        || q.zone
            != world_core::area::fingerprint(&source)
                ^ world_core::area::fingerprint(b"FFXI engine world: upward Y reflection v1")
    {
        return Err("Quicksand source/cache differs".into());
    }
    let spawn = feet(&qw, poses::SPAWN.x, poses::SPAWN.y, poses::SPAWN.z)?;
    let fountain = feet(&qw, poses::FOUNTAIN.x, poses::FOUNTAIN.y, poses::FOUNTAIN.z)?;
    let valor = feet(&qw, poses::VALOR.x, poses::VALOR.y, poses::VALOR.z)?;
    let honor = feet(&qw, poses::HONOR.x, poses::HONOR.y, poses::HONOR.z)?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing source slot")?;
        let mut b = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &r))
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned metadata bound".into());
        }
        Ok(b)
    };
    let entities = read(6928, formats::entity_names::MAX_BYTES)?;
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let area = area::convert_with_spawn(
        SourceBinding {
            scene: q.zone,
            area_ordinal: 208,
            entity_slot: 6928,
        },
        &entities,
        &names,
        &[
            Placement {
                id: mission::FOUNTAIN,
                role: Role::Interactable,
                home: fountain,
                radius: 0.1,
                height: 0.6,
            },
            Placement {
                id: mission::SEA_MONKS[0],
                role: Role::Hostile,
                home: valor,
                radius: 0.5,
                height: 2.5,
            },
            Placement {
                id: mission::SEA_MONKS[1],
                role: Role::Hostile,
                home: honor,
                radius: 0.5,
                height: 2.,
            },
        ],
        &qw,
        Some(spawn),
    )?;
    area::verify_sources(&area, &entities, &names)?;
    world_core::landscapes::validate(&area)?;
    world_core::enemies::builtin()?.validate_area(&area)?;
    area.validate_scene(q.zone, &qw)?;
    let ca = asset_cache::creature::Creature::read(&models.join("sea-monk-a.creature"))?;
    let cb = asset_cache::creature::Creature::read(&models.join("sea-monk-b.creature"))?;
    for (cached, file) in [(&ca, "ROM/5/25.DAT"), (&cb, "ROM/5/26.DAT")] {
        let owned = asset_cache::creature::Creature::load_owned_candidate(&root, Path::new(file))
            .map_err(|e| e.to_string())?;
        if cached.identity()? != owned.identity()? {
            return Err("Monk candidate differs from independently converted owned family".into());
        }
    }
    // No model-to-NM color association is inferred; these are selected owned family variants.
    let visual = area_presentation::Definition::new(
        &area,
        0,
        vec![
            Binding {
                id: mission::FOUNTAIN,
                kind: Kind::LandscapeAnchor,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
            Binding {
                id: mission::SEA_MONKS[0],
                kind: Kind::RegisteredCreature,
                model: ca.identity()?,
                scale: 1.25,
                yaw: 1.57,
            },
            Binding {
                id: mission::SEA_MONKS[1],
                kind: Kind::RegisteredCreature,
                model: cb.identity()?,
                scale: 0.85,
                yaw: 1.57,
            },
        ],
    )?;
    // Read catalog references only. Existing rows/sidecars remain exact.
    let old = std::fs::read_to_string(base.join("world-rank8.areas")).map_err(|e| e.to_string())?;
    let mut catalog = Vec::new();
    let mut scenes = vec![];
    let mut bundles = std::collections::BTreeMap::new();
    for line in old.lines() {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            catalog.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog".into());
        }
        for v in &mut f[1..] {
            if v != "-" {
                *v = base.join(&*v).to_str().ok_or("UTF8 path")?.to_owned();
            }
        }
        let oldarea = area::read(Path::new(&f[2]))?;
        scenes.push(oldarea.binding().scene);
        bundles.insert(oldarea.binding().area_ordinal, (f[1].clone(), oldarea));
        catalog.push(f.join("\t"));
    }
    scenes.push(q.zone);
    let e = ExplorationBundle::read(Path::new(
        &bundles.get(&114).ok_or("Missing Eastern Altepa")?.0,
    ))?;
    let ew = collision(&e);
    let w = ExplorationBundle::read(Path::new(
        &bundles.get(&125).ok_or("Missing Western Altepa")?.0,
    ))?;
    let ww = collision(&w);
    let east = feet(
        &ew,
        poses::EAST_RETURN.x,
        poses::EAST_RETURN.y,
        poses::EAST_RETURN.z,
    )?;
    let west = feet(
        &ww,
        poses::WEST_OUTWARD.x,
        poses::WEST_OUTWARD.y,
        poses::WEST_OUTWARD.z,
    )?;
    let mut connections =
        std::fs::read_to_string(base.join("rank8.connections")).map_err(|e| e.to_string())?;
    connections.push_str("\n# Quicksand8-1 authored ordinary access; sinkhole/West return. Poses are not decoded retail triggers.\n");
    connections.push_str(&format!(
        "{:016x}\t{:016x}\tZ\t-263\t-1\t16\t24\t-12\t-8\t{}\t{}\t{}\t-1.5707963\t-1.5707963\n",
        e.zone, q.zone, spawn.x, spawn.y, spawn.z
    ));
    connections.push_str(&format!(
        "{:016x}\t{:016x}\tX\t610\t-1\t-383\t-377\t6\t10\t{}\t{}\t{}\t0\t0\n",
        q.zone, e.zone, east.x, east.y, east.z
    ));
    connections.push_str(&format!(
        "{:016x}\t{:016x}\tZ\t-914\t-1\t380\t385\t14\t18\t{}\t{}\t{}\t0\t0\n",
        q.zone, w.zone, west.x, west.y, west.z
    ));
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?;
    graph.validate_catalog(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    if !graph
        .inaccessible_from(world_core::campaign::SOUTHERN_SAN_DORIA, &scenes)?
        .is_empty()
    {
        return Err("New area lacks graph access/return".into());
    }
    for edge in graph
        .edges()
        .iter()
        .filter(|edge| edge.source() == q.zone || edge.destination() == q.zone)
    {
        let (world, def) = if edge.source() == q.zone {
            (&qw, &area)
        } else {
            (&ew, &bundles.get(&114).unwrap().1)
        };
        let from = edge.source_approach_hint();
        let start = feet(world, from.x, from.y, from.z)?;
        let mut player = Player::new(start);
        let (_, outward) = edge.map_hint();
        let mut crossed = false;
        let bodies = def
            .actors()
            .iter()
            .filter(|a| a.role == Role::Interactable)
            .map(|a| world_core::collision::BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            })
            .collect::<Vec<_>>();
        for _ in 0..90 {
            let before = player.position;
            player.tick_with_obstacles(
                world,
                Vec2::new(outward.x, -outward.z),
                0.,
                1. / 60.,
                &bodies,
            );
            if edge.crossed(before, player.position) {
                crossed = true;
                break;
            }
        }
        if !crossed {
            return Err(format!(
                "New boundary blocked {start:?} -> {:?}",
                edge.map_hint()
            ));
        }
        let (to, heading, _) = edge.arrival_hint();
        let target = if edge.destination() == q.zone {
            &qw
        } else if edge.destination() == e.zone {
            &ew
        } else {
            &ww
        };
        let grounded = feet(target, to.x, to.y, to.z)?;
        if grounded.distance(to) > 0.01 || !heading.is_finite() {
            return Err("Arrival floor differs".into());
        }
        println!(
            "PASS local crossing {:016x}->{:016x} {start:?}; arrival{to:?}",
            edge.source(),
            edge.destination()
        );
    }
    // Short local slope/sinkhole passage only, not an automated full-area walk.
    let start = feet(
        &qw,
        poses::SINKHOLE_START.x,
        poses::SINKHOLE_START.y,
        poses::SINKHOLE_START.z,
    )?;
    let mut descent = Player::new(start);
    for _ in 0..360 {
        descent.tick_with_obstacles(&qw, Vec2::NEG_X, 0., 1. / 60., &[]);
        if descent.motion == world_core::falling::Motion::Recovering {
            return Err("Sinkhole passage recovered instead of landing".into());
        }
    }
    if descent.position.x > 652.
        || descent.position.y > -6.
        || descent.motion != world_core::falling::Motion::Grounded
    {
        return Err(format!(
            "Local sinkhole passage blocked: {:?}/{:?}",
            descent.position, descent.motion
        ));
    }
    println!(
        "PASS local sinkhole passage {start:?}->{:?}; no teleport/recovery",
        descent.position
    );
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    for (from, to) in [
        (land.join("quicksand-raw.bin"), out.join("quicksand.bin")),
        (
            models.join("sea-monk-a.creature"),
            out.join("models/sea-monk-a.creature"),
        ),
        (
            models.join("sea-monk-b.creature"),
            out.join("models/sea-monk-b.creature"),
        ),
    ] {
        std::fs::hard_link(from, to).map_err(|e| e.to_string())?;
    }
    area::write(&out.join("quicksand.area"), &area)?;
    area_presentation::write(&out.join("quicksand.presentation"), &visual)?;
    std::fs::write(out.join("quicksand.creatures"),format!("FFXI_CREATURES_V1\n{:016x}\tmodels/sea-monk-a.creature\n{:016x}\tmodels/sea-monk-b.creature\n",ca.identity()?,cb.identity()?)).map_err(|e|e.to_string())?;
    let registry =
        asset_cache::creature_registry::Registry::read(&out.join("quicksand.creatures"))?;
    visual.validate_registry(&area, q.creature.as_ref(), Some(&q.character), &registry)?;
    for (name, _) in world_core::nation_mission::rank_seven::PACK_MARKERS
        .into_iter()
        .chain([
            ("special-abilities.rules", ""),
            ("stars.rules", ""),
            ("stars-world.rules", ""),
            ("steal.rules", ""),
            ("maat.rules", ""),
            ("stars-transport.rules", ""),
            ("item-use.rules", ""),
            ("item-use-supply.rules", ""),
        ])
    {
        std::fs::hard_link(base.join(name), out.join(name)).map_err(|e| e.to_string())?;
    }
    catalog.push("Quicksand Caves\tquicksand.bin\tquicksand.area\t-\tquicksand.presentation\t-\t-\tquicksand.creatures".into());
    std::fs::write(out.join("world-fountain.areas"), catalog.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("fountain.connections"), connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join("nation-finale-world.rules"), poses::SOURCE)
        .map_err(|e| e.to_string())?;
    println!("PASS private73area/178edge structure; Quicksand spawn{spawn:?}, fountain{fountain:?}, Valor{valor:?}, Honor{honor:?}, population{:016x}. No quest activation, profile mutation, fullwalk or playable pack claim",area.identity());
    Ok(())
}
