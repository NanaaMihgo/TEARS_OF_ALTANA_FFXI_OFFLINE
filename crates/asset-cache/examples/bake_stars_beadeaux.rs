//! Source-checked additive Beadeaux camp; owned caches remain private/exclusive.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::Vec3;
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(args.len(), 2 | 3) || args.len() == 3 && args[2] != "--oztroja" {
        return Err(
            "bake_stars_beadeaux ROYAL_PACKAGE NEW_PRIVATE_STAGE [--oztroja]; FFXI_DATA_DIR required".into(),
        );
    }
    let owned =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0]);
    let out = Path::new(&args[1]);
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
        return Err("Keep owned metadata in a private cache".into());
    }
    let oztroja = args.len() == 3;
    let (zone, stem, ordinal, slot, model) = if oztroja {
        ("oztroja", "oztroja-crests", 151, 6871, 0x1b8b340ce198c55e)
    } else {
        (
            "beadeaux",
            "beadeaux-magicite",
            147,
            6867,
            0x5baa5487ae3ea495,
        )
    };
    let bundle = ExplorationBundle::read(&base.join(format!("{zone}-play.bin")))?;
    let before = area::read(&base.join(format!("{stem}.area")))?;
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let tables = formats::ftable::FileTables::open(&owned).map_err(|e| e.to_string())?;
    let read = |slot: usize, bound: usize| -> Result<Vec<u8>, String> {
        let mut b = Vec::new();
        let r = tables.resolve(slot).ok_or("Missing owned slot")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&owned, &r))
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Unbounded owned source".into());
        }
        Ok(b)
    };
    let entities = read(slot, formats::entity_names::MAX_BYTES)?;
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let (ids, poses) = if oztroja {
        (vec![0x0109717f], vec![Vec3::new(-127., 56., 76.)])
    } else {
        (
            vec![0x01093189, 0x0109319a, 0x01093199],
            vec![
                Vec3::new(-202., 3.1249976, 134.),
                Vec3::new(-206., 3.124999, 150.),
                Vec3::new(-196., 3.125, 146.),
            ],
        )
    };
    let placements = ids
        .iter()
        .copied()
        .zip(poses)
        .map(|(id, home)| Placement {
            id,
            role: world_core::area::Role::Hostile,
            home,
            radius: 0.3,
            height: 1.8,
        })
        .collect::<Vec<_>>();
    let checked = area::convert_with_spawn(
        SourceBinding {
            scene: bundle.zone,
            area_ordinal: ordinal,
            entity_slot: slot as u32,
        },
        &entities,
        &names,
        &placements,
        &world,
        before.spawn(),
    )?;
    let next = before.extend_source(&checked, &ids)?;
    next.validate_scene(bundle.zone, &world)?;
    area::verify_sources(&next, &entities, &names)?;
    world_core::enemies::builtin()?.validate_area(&next)?;
    let previous = area_presentation::read(&base.join(format!("{stem}.presentation")), &before)?;
    let added = ids
        .iter()
        .copied()
        .map(|id| Binding {
            id,
            kind: Kind::RegisteredCreature,
            model,
            scale: 1.,
            yaw: 0.,
        })
        .collect::<Vec<_>>();
    let visual = previous.extend(&before, &next, &added)?;
    let registry =
        asset_cache::creature_registry::Registry::read(&base.join(format!("{stem}.creatures")))?;
    visual.validate_registry(
        &next,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &registry,
    )?;
    for b in previous.bindings() {
        if visual.binding(b.id) != Some(*b) {
            return Err("Old presentation changed".into());
        }
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    area::write(&out.join(format!("{zone}-stars.area")), &next)?;
    area_presentation::write(&out.join(format!("{zone}-stars.presentation")), &visual)?;
    println!("PASS source-checked {zone} extension {:016x}->{:016x};old actors/spawn/presentation exact; added authored poses and owned family rig. No saves changed.",before.identity(),next.identity());
    Ok(())
}
