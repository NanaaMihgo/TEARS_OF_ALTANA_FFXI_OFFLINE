//! Additive owned-source rank7 route staging. No profiles are opened and no
//! quest is enabled. Preserves old Ronfaure actors, spawn, visuals and services.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use std::{io::Read, path::Path};
use world_core::{
    area::Role,
    nation_mission::rank_seven::{self as rank, world as poses},
};
fn collision(b: &ExplorationBundle) -> world_core::collision::CollisionWorld {
    world_core::collision::CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_rank8_world SERVICES_PACKAGE BOSTAUNIEUX_BUNDLE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let owned =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let raw = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[2]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&owned)
        || parent.starts_with(&repo) && !parent.starts_with(repo.join("target"))
    {
        return Err("Use a new private cache outside owned/tracked sources".into());
    }
    poses::validate_definition()?;
    let tables = formats::ftable::FileTables::open(&owned).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing source slot")?;
        let mut b = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&owned, &r))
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
    let west = ExplorationBundle::read(&base.join("ronfaure.bin"))?;
    let before = area::read(&base.join("ronfaure-mission1.area"))?;
    let world = collision(&west);
    let entities = read(6820, formats::entity_names::MAX_BYTES)?;
    let checked = area::convert_with_spawn(
        SourceBinding {
            scene: west.zone,
            area_ordinal: 100,
            entity_slot: 6820,
        },
        &entities,
        &names,
        &[
            Placement {
                id: rank::FIELD_TRIGGER,
                role: Role::Interactable,
                home: poses::CACHE_HOME,
                radius: 0.1,
                height: 0.8,
            },
            Placement {
                id: rank::MARAUDER,
                role: Role::Hostile,
                home: poses::MARAUDER_HOME,
                radius: 0.3,
                height: 1.8,
            },
        ],
        &world,
        before.spawn(),
    )?;
    let next = before.extend_source(&checked, &[rank::FIELD_TRIGGER, rank::MARAUDER])?;
    next.validate_scene(west.zone, &world)?;
    // Ronfaure's frozen primary binding predates this owned resource revision.
    // Verify the newly converted source and its per-actor provenance, while
    // preserving the historical actors/binding exactly through extend_source.
    area::verify_sources(&checked, &entities, &names)?;
    for id in [rank::FIELD_TRIGGER, rank::MARAUDER] {
        if next.actor(id) != checked.actor(id)
            || next.actor_binding(id) != checked.actor_binding(id)
        {
            return Err("Added actor lost its checked source provenance".into());
        }
    }
    world_core::enemies::builtin()?.validate_area(&next)?;
    let previous = area_presentation::read(&base.join("ronfaure-mission1.presentation"), &before)?;
    let orc = asset_cache::creature::Creature::read(&base.join("models/rank2-orc.creature"))?;
    let model = orc.identity()?;
    let visual = previous.extend(
        &before,
        &next,
        &[
            Binding {
                id: rank::FIELD_TRIGGER,
                kind: Kind::LandscapeAnchor,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
            Binding {
                id: rank::MARAUDER,
                kind: Kind::RegisteredCreature,
                model,
                scale: 1.,
                yaw: 0.,
            },
        ],
    )?;
    for old in previous.bindings() {
        if visual.binding(old.id) != Some(*old) {
            return Err("Historical Ronfaure presentation changed".into());
        }
    }
    let objective =
        asset_cache::area_objective::read(&base.join("ronfaure-mission1.objective"), &before)?
            .rebind(&next)?;
    let loot = asset_cache::area_loot::read(&base.join("ronfaure-mission1.loot"), &before)?
        .rebind(&next)?;
    let shop = asset_cache::area_shop::read(&base.join("ronfaure-mission1.shop"), &before)?
        .rebind(&next)?;
    let prison = ExplorationBundle::read(&raw)?;
    if prison.zone != rank::BOSTAUNIEUX {
        return Err("Wrong prison landscape".into());
    }
    let floor = collision(&prison);
    let entities = read(6887, formats::entity_names::MAX_BYTES)?;
    let area = area::convert_with_spawn(
        SourceBinding {
            scene: prison.zone,
            area_ordinal: 167,
            entity_slot: 6887,
        },
        &entities,
        &names,
        &[
            Placement {
                id: rank::SEWER_ATTENDANT,
                role: Role::Interactable,
                home: poses::ATTENDANT_HOME,
                radius: 0.3,
                height: 1.8,
            },
            Placement {
                id: rank::SEWER_LID,
                role: Role::Interactable,
                home: poses::LID_HOME,
                radius: 0.2,
                height: 0.8,
            },
        ],
        &floor,
        Some(poses::PRISON_ARRIVAL),
    )?;
    let pvisual = area_presentation::Definition::new_with_hume(
        &area,
        0,
        prison.character.identity()?,
        vec![
            Binding {
                id: rank::SEWER_ATTENDANT,
                kind: Kind::BundledHume,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
            Binding {
                id: rank::SEWER_LID,
                kind: Kind::LandscapeAnchor,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
        ],
    )?;
    pvisual.validate_models(&area, prison.creature.as_ref(), Some(&prison.character))?;
    // Check the lower floor independently; the upper platform must not capture
    // a ground query intended for the19m NPC descent.
    let g = floor
        .ground(
            glam::Vec2::new(poses::LOWER_ARRIVAL.x, poses::LOWER_ARRIVAL.z),
            poses::LOWER_ARRIVAL.y + 0.1,
        )
        .ok_or("No lower landing")?;
    if (g.height - poses::LOWER_ARRIVAL.y).abs() > 0.01
        || !floor.can_stand(poses::LOWER_ARRIVAL, 0.3)
    {
        return Err("Lower sewer arrival obstructed".into());
    }
    let arrival = world
        .ground(
            glam::Vec2::new(poses::LEDGE_ARRIVAL.x, poses::LEDGE_ARRIVAL.z),
            poses::LEDGE_ARRIVAL.y + 0.1,
        )
        .ok_or("No ledge arrival")?;
    if (arrival.height - poses::LEDGE_ARRIVAL.y).abs() > 0.01
        || !world.can_stand(poses::LEDGE_ARRIVAL, 0.3)
    {
        return Err("Ledge arrival obstructed".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    for name in [
        "special-abilities.rules",
        "stars.rules",
        "stars-world.rules",
        "steal.rules",
        "maat.rules",
        "stars-transport.rules",
        "item-use.rules",
        "item-use-supply.rules",
    ] {
        std::fs::copy(base.join(name), out.join(name)).map_err(|e| e.to_string())?;
    }
    for (from, to) in [
        (raw, out.join("bostaunieux-raw.bin")),
        (
            base.join("models/rank2-orc.creature"),
            out.join("models/rank2-orc.creature"),
        ),
        (base.join("bat.creature"), out.join("bat.creature")),
    ] {
        std::fs::hard_link(from, to).map_err(|e| e.to_string())?;
    }
    area::write(&out.join("ronfaure-rank8.area"), &next)?;
    area_presentation::write(&out.join("ronfaure-rank8.presentation"), &visual)?;
    asset_cache::area_objective::write(&out.join("ronfaure-rank8.objective"), &objective)?;
    asset_cache::area_loot::write(&out.join("ronfaure-rank8.loot"), &loot)?;
    asset_cache::area_shop::write(&out.join("ronfaure-rank8.shop"), &shop)?;
    area::write(&out.join("bostaunieux.area"), &area)?;
    area_presentation::write(&out.join("bostaunieux.presentation"), &pvisual)?;
    let registry =
        std::fs::read_to_string(base.join("ronfaure.creatures")).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("ronfaure-rank8.creatures"),
        format!("{registry}{model:016x}\tmodels/rank2-orc.creature\n"),
    )
    .map_err(|e| e.to_string())?;
    let registry =
        asset_cache::creature_registry::Registry::read(&out.join("ronfaure-rank8.creatures"))?;
    visual.validate_registry(
        &next,
        west.creature.as_ref(),
        Some(&west.character),
        &registry,
    )?;
    std::fs::write(out.join("rank-seven.rules"), rank::SOURCE).map_err(|e| e.to_string())?;
    std::fs::write(out.join("rank-seven-world.rules"), poses::SOURCE).map_err(|e| e.to_string())?;
    std::fs::write(out.join("rank-seven-combat.rules"), rank::combat::SOURCE)
        .map_err(|e| e.to_string())?;
    let mut catalog = Vec::new();
    for line in std::fs::read_to_string(base.join("world-item-use.areas"))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            catalog.push(line.to_owned());
            continue;
        }
        let mut fields = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        for f in &mut fields[1..] {
            if f != "-" {
                *f = base.join(&*f).to_str().ok_or("UTF8 asset path")?.to_owned();
            }
        }
        if fields[0] == "West Ronfaure" {
            fields[2..].clone_from_slice(
                &[
                    "ronfaure-rank8.area",
                    "ronfaure-rank8.objective",
                    "ronfaure-rank8.presentation",
                    "ronfaure-rank8.loot",
                    "ronfaure-rank8.shop",
                    "ronfaure-rank8.creatures",
                ]
                .map(str::to_owned),
            );
        }
        catalog.push(fields.join("\t"));
    }
    catalog.push("Bostaunieux Oubliette\tbostaunieux-raw.bin\tbostaunieux.area\t-\tbostaunieux.presentation\t-\t-\t-".into());
    std::fs::write(out.join("world-rank8.areas"), catalog.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    let mut graph =
        std::fs::read_to_string(base.join("stars.connections")).map_err(|e| e.to_string())?;
    graph.push_str("\n# Authored rank7 access: castle/prison and outward-only Ronfaure ledge. NPC sewer descent is separate.\n");
    graph.push_str("0d12fc6a4be1b29e\t2071f8221c0843b4\tX\t45.5\t1\t18\t24\t-4.5\t-3\t100\t31\t110\t3.1415927\t3.1415927\n");
    graph.push_str("2071f8221c0843b4\t0d12fc6a4be1b29e\tZ\t116\t1\t98\t102\t31\t34\t43\t-3.75\t21\t-1.5707964\t-1.5707964\n");
    graph.push_str("2071f8221c0843b4\tcf4bef0af0fb23d6\tX\t-382\t-1\t-262\t-258\t11\t13\t-738\t38.54738\t20\t1.5707964\t1.5707964\n");
    std::fs::write(out.join("rank8.connections"), graph).map_err(|e| e.to_string())?;
    println!("PASS staged source-bound Bostaunieux NPC/lower landing and Ronfaure ledge/Marauder: old population{:016x}->{:016x}; existing actors/spawn/visuals/objective/loot/shop preserved. Shared Orc family and Hume guard are explicit presentation adaptations. No quest activation, profile writes or published package.",before.identity(),next.identity());
    Ok(())
}
