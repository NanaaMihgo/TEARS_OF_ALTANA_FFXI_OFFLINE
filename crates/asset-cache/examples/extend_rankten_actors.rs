//! Preserve an existing area/presentation while adding owned-source-checked
//! rank-ten actors. Checked input is produced by `area_content bake`.
use asset_cache::{
    area,
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use std::path::Path;
use world_core::area::Role;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 7 {
        return Err("extend_rankten_actors <bundle> <before-area> <checked-area> <before-presentation> <exclusive-area-output> <exclusive-presentation-output> <new-actor-id>...".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let before = area::read(Path::new(&args[1]))?;
    let checked = area::read(Path::new(&args[2]))?;
    let previous = area_presentation::read(Path::new(&args[3]), &before)?;
    let ids = args[6..]
        .iter()
        .map(|id| {
            id.strip_prefix("0x")
                .map_or_else(|| id.parse(), |hex| u32::from_str_radix(hex, 16))
                .map_err(|e| format!("Actor ID: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let next = before.extend_source(&checked, &ids)?;
    next.validate_scene(
        bundle.zone,
        &world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        ),
    )?;
    let mut bindings = Vec::with_capacity(ids.len());
    let registered_hostile_model = std::env::var("RANKTEN_HOSTILE_MODEL")
        .ok()
        .map(|hash| u64::from_str_radix(hash.trim_start_matches("0x"), 16))
        .transpose()
        .map_err(|e| format!("RANKTEN_HOSTILE_MODEL fingerprint: {e}"))?;
    for id in ids {
        let actor = next.actor(id).ok_or("New actor absent from checked area")?;
        let (kind, model) = match actor.role {
            Role::Interactable => (Kind::LandscapeAnchor, 0),
            Role::Hostile if registered_hostile_model.is_some() => {
                (Kind::RegisteredCreature, registered_hostile_model.unwrap())
            }
            Role::Hostile if previous.hume() != 0 => (Kind::BundledHumeHostile, 0),
            Role::Hostile => {
                return Err("Existing presentation has no authored hostile Hume rig".into())
            }
        };
        bindings.push(Binding {
            id,
            kind,
            model,
            scale: 1.,
            yaw: 0.,
        });
    }
    let visual = previous.extend(&before, &next, &bindings)?;
    area::write(Path::new(&args[4]), &next)?;
    area_presentation::write(Path::new(&args[5]), &visual)?;
    println!(
        "PASS immutable extension: {:016x} -> {:016x}; actors={} presentation={:016x}; new presentation uses authored anchors and an explicitly selected registered hostile rig",
        before.identity(), next.identity(), next.actors().len(), visual.identity()
    );
    Ok(())
}
