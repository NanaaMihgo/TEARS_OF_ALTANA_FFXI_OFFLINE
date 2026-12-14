//! Gate M1: offscreen in-area captures of hostile monsters with the exact
//! presentation (kind, model, scale, yaw) a catalog row selects. One image
//! per species and pose, framed at the first actor of that name on its home
//! spot over the area's own landscape. No profile, DAT access or display.
use asset_cache::{
    area_presentation::Kind,
    creature::{Creature, Motion},
    creature_registry::Registry,
};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::{Mat4, Quat, Vec3};
use std::{collections::BTreeSet, path::Path};
use world_core::area::Role;

const USAGE: &str =
    "capture_monsters <catalog> <area name> <new private output dir> [species name ...]";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(USAGE.into());
    }
    let catalog = Path::new(&args[0]);
    let output = Path::new(&args[2]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) {
        return Err("Captures belong outside the repository.".into());
    }
    let root = catalog
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(catalog).map_err(|e| e.to_string())?;
    let fields: Vec<&str> = text
        .lines()
        .find(|l| l.split('\t').next() == Some(args[1].as_str()))
        .ok_or("Area not in catalog")?
        .split('\t')
        .collect();
    let column = |i: usize| fields.get(i).copied().filter(|c| *c != "-");
    let bundle = asset_cache::bundle::ExplorationBundle::read(&root.join(fields[1]))?;
    let area = asset_cache::area::read(&root.join(fields[2]))?;
    let presentation = asset_cache::area_presentation::read(&root.join(fields[4]), &area)?;
    let registry = column(7)
        .map(|c| Registry::read(&root.join(c)))
        .transpose()?
        .unwrap_or_default();
    let wanted: BTreeSet<&str> = args[3..].iter().map(String::as_str).collect();
    let (terrain, terrain_surface) = bundle.visual.as_ref().ok_or("Missing visual landscape")?;
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, terrain);
    world.attach_surface(&gpu.device, &gpu.queue, terrain, terrain_surface)?;
    world.set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))?;
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut done = BTreeSet::new();
    for binding in presentation.bindings() {
        let actor = area.actor(binding.id).ok_or("binding without actor")?;
        if actor.role != Role::Hostile
            || !done.insert(actor.name.clone())
            || (!wanted.is_empty() && !wanted.contains(actor.name.as_str()))
        {
            continue;
        }
        let creature: Option<&Creature> = match binding.kind {
            Kind::BundledBat | Kind::BundledCreature => bundle.creature.as_ref(),
            Kind::RegisteredCreature => registry.get(binding.model).map(|c| c.as_ref()),
            _ => None,
        };
        let mut poses: Vec<(&str, MeshData, MeshSurface)> = Vec::new();
        if let Some(c) = creature {
            let surface = c.surface().map_err(|e| e.to_string())?;
            for (pose, motion) in [("idle", Motion::Idle), ("attack", Motion::Strike)] {
                let frame = c.period(motion).map_err(|e| e.to_string())? * 0.5;
                let mesh = c.mesh(motion, frame).map_err(|e| e.to_string())?;
                poses.push((pose, mesh, surface.clone()));
            }
        } else if binding.kind == Kind::BundledHumeHostile {
            let c = &bundle.character;
            let mesh = c
                .mesh(asset_cache::character::Locomotion::Idle, 0.)
                .map_err(|e| e.to_string())?;
            poses.push(("idle", mesh, c.surface().map_err(|e| e.to_string())?));
        } else {
            continue;
        }
        let model = Mat4::from_scale_rotation_translation(
            Vec3::splat(binding.scale),
            Quat::from_rotation_y(binding.yaw),
            actor.home,
        );
        let slug: String = actor
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        for (pose, mesh, surface) in poses {
            let bounds = mesh.bounds().ok_or("empty pose")?;
            let height = (bounds.max[1] - bounds.min[1]).max(0.3) * binding.scale;
            let reach = (bounds.max[0] - bounds.min[0])
                .max(bounds.max[2] - bounds.min[2])
                .max(height / binding.scale)
                * binding.scale;
            let target = actor.home + Vec3::Y * height * 0.5;
            let heading = binding.yaw + 0.9;
            // Try a few bearings and keep the first whose view is not blocked
            // by the landscape (the play camera's own swept-sphere rule).
            let distance = reach * 2.2 + 1.2;
            let eye = (0..8)
                .map(|i| {
                    let h = heading + i as f32 * std::f32::consts::FRAC_PI_4;
                    let dir = Vec3::new(h.sin(), 0.35, h.cos()).normalize();
                    let hit = collision.swept_sphere_hit(target, target + dir * distance, 0.15);
                    (
                        hit.unwrap_or(1.),
                        target + dir * distance * hit.unwrap_or(1.),
                    )
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, eye)| eye)
                .unwrap_or(target + Vec3::Z * distance);
            let vp = renderer::perspective(45f32.to_radians(), 4. / 3., 0.05, 2500.)
                * Mat4::look_at_rh(eye, target, Vec3::Y);
            let mut monster = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            monster.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            monster.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
            monster.set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))?;
            monster.set_model(model);
            let frame = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (640, 480),
                &mut [&mut monster],
                None,
            );
            frame
                .write_png(&output.join(format!("{slug}-{pose}.png")))
                .map_err(|e| e.to_string())?;
        }
        println!(
            "{}\t{:?}\t{:016x}\tscale {:.2}",
            actor.name,
            binding.kind,
            if binding.kind == Kind::RegisteredCreature {
                binding.model
            } else {
                presentation.creature()
            },
            binding.scale
        );
    }
    println!("PASS offscreen captures in {}", output.display());
    Ok(())
}
