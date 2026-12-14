//! Cache-only geometry and native GPU proof for the authored derived instance.
//! Never reads source DATs, admits a trial, changes ordinary caches or profiles.
use asset_cache::{
    area, area_presentation,
    bundle::ExplorationBundle,
    character::{Gesture, Locomotion},
    proof_output::Output,
    puppetmaster_trial_instance as appearance,
};
use glam::{Mat4, Vec3, Vec3Swizzles};
use renderer::{mesh::MeshRenderer, Headless};
use std::path::Path;
use world_core::{
    collision::{BodyObstacle, CollisionWorld},
    puppetmaster_trial_instance as instance, puppetmaster_trial_runtime as runtime,
};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_puppetmaster_trial_instance <absolute-retained-v63-cache-directory> <absolute-exclusive-proof-directory>".into());
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let bundle = ExplorationBundle::read(&root.join("horlais.bin"))?;
    if bundle.zone != instance::SCENE {
        return Err("Retained Horlais terrain scene differs".into());
    }
    let base = area::read(&root.join("horlais-rank8.area"))?;
    let original = base.encode();
    let base_presentation =
        area_presentation::read(&root.join("horlais-rank8.presentation"), &base)?;
    let derived = instance::derive(&base)?;
    derived.validate()?;
    let presentation = appearance::derive(&base, &base_presentation, &derived)?;
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    base.validate_scene(bundle.zone, &world)?;
    derived.population.validate_scene(bundle.zone, &world)?;
    let registry = asset_cache::creature_registry::Registry::default();
    presentation.validate_registry(
        &derived.population,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &registry,
    )?;
    for point in [
        Vec3::new(-156., 25.94751, 132.),
        Vec3::new(-531., -160.25124, -211.),
    ] {
        if world
            .ground(point.xz(), point.y + 0.1)
            .is_none_or(|hit| (hit.height - point.y).abs() > 0.01)
            || !world.can_stand(point, 0.3)
            || derived.population.actors().iter().any(|a| {
                BodyObstacle {
                    feet: a.home,
                    radius: a.radius,
                    height: a.height,
                }
                .blocks(point)
            })
        {
            return Err("Derived instance entry/return pose is unsupported or occupied".into());
        }
    }
    let owner = derived
        .population
        .actor(instance::MENTOR_ACTOR)
        .ok_or("Derived mentor absent")?;
    let mut occupied = derived
        .population
        .actors()
        .iter()
        .map(|a| BodyObstacle {
            feet: a.home,
            radius: a.radius,
            height: a.height,
        })
        .collect::<Vec<_>>();
    occupied.push(BodyObstacle {
        feet: Vec3::new(-156., 25.94751, 132.),
        radius: 0.3,
        height: 1.8,
    });
    let valkeng_position = runtime::valkeng_position(&world, owner.home, &occupied)?;
    if world
        .ground(valkeng_position.xz(), valkeng_position.y + 0.1)
        .is_none_or(|hit| (hit.height - valkeng_position.y).abs() > 0.01)
        || !world.can_stand(valkeng_position, runtime::VALKENG_RADIUS)
        || occupied.iter().any(|body| body.blocks(valkeng_position))
        || world
            .swept_sphere_hit(
                valkeng_position + Vec3::Y * (runtime::VALKENG_RADIUS + 0.11),
                valkeng_position + Vec3::Y * (runtime::VALKENG_HEIGHT - runtime::VALKENG_RADIUS),
                runtime::VALKENG_RADIUS,
            )
            .is_some()
    {
        return Err(
            "Actual deterministic Valkeng body placement is unsupported or obstructed".into(),
        );
    }
    if base.encode() != original
        || area::read(&root.join("horlais-rank8.area"))?.encode() != original
    {
        return Err("Original Horlais population changed during derivation".into());
    }
    let requested = Path::new(&args[1]);
    let output = Output::create(
        requested,
        requested.parent().ok_or("Proof output needs a parent")?,
        &root,
    )?;
    output.write("derived.area", &derived.population.encode())?;
    output.write("derived.presentation", &presentation.encode())?;
    let gpu = Headless::new().ok_or("Native GPU adapter unavailable")?;
    let mut actor = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let surface = bundle.character.surface().map_err(|e| e.to_string())?;
    let mut captures = 0;
    for (label, state, gesture) in [
        ("idle", Locomotion::Idle, None),
        ("strike", Locomotion::Idle, Some((Gesture::Strike, 0.5))),
        ("downed", Locomotion::Downed, None),
    ] {
        let frame = bundle.character.period(state).map_err(|e| e.to_string())?;
        let mesh = bundle
            .character
            .mesh_with_gesture(state, if label == "downed" { frame } else { 0. }, gesture)
            .map_err(|e| e.to_string())?;
        actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        actor.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
        for (view, direction) in [
            ("front", Vec3::new(0., 0.08, 1.)),
            ("side", Vec3::new(1., 0.08, 0.)),
        ] {
            let (vp, eye) = renderer::mesh::frame_bounds_dir(
                &mesh.bounds().ok_or("Mentor mesh is empty")?,
                1.,
                direction,
            );
            let pixels = actor.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
            if pixels.non_background_count() < 4096 {
                return Err("Native mentor pose did not rasterize".into());
            }
            output.write(&format!("mentor-{label}-{view}.png"), &pixels.png_bytes())?;
            captures += 1;
        }
    }
    let idle = bundle
        .character
        .mesh(Locomotion::Idle, 0.)
        .map_err(|e| e.to_string())?;
    actor.upload_dynamic(&gpu.device, &gpu.queue, &idle);
    actor.attach_surface(&gpu.device, &gpu.queue, &idle, &surface)?;
    let mentor = derived
        .population
        .actor(instance::MENTOR_ACTOR)
        .ok_or("Derived mentor absent")?;
    actor.set_model(Mat4::from_translation(mentor.home));
    let mut terrain = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    if let Some((mesh, surface)) = &bundle.visual {
        terrain.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        terrain.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    } else {
        terrain.upload(&gpu.device, &gpu.queue, &bundle.terrain);
    }
    let target = mentor.home + Vec3::Y;
    let eye = target + Vec3::new(3., 2., 8.);
    for (width, height) in [(640, 480), (1280, 720)] {
        let vp =
            renderer::perspective(50f32.to_radians(), width as f32 / height as f32, 0.05, 500.)
                * Mat4::look_at_rh(eye, target, Vec3::Y);
        let without = terrain.render_offscreen(&gpu.device, &gpu.queue, vp, eye, width, height);
        let frame = terrain.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (width, height),
            &mut actor,
        );
        let changed = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                frame
                    .pixel(x, y)
                    .iter()
                    .zip(without.pixel(x, y))
                    .any(|(a, b)| a.abs_diff(b) > 24)
            })
            .count();
        if frame.non_background_count() < 4096 || changed < 100 {
            return Err(
                "Native derived mentor did not visibly rasterize against retained terrain".into(),
            );
        }
        output.write(
            &format!("mentor-terrain-{width}x{height}.png"),
            &frame.png_bytes(),
        )?;
        captures += 1;
    }
    let report=format!("PASS cache-backed PUP derived instance geometry/presentation\nbase={:#018x} derived={:#018x} policy={:#018x}\nprovenance={:?}\nGPU={:?}\nactual Valkeng placement={valkeng_position:?} body radius={} height={} runtime policy={:#018x}\nnative captures={captures}\nOriginal retained Horlais population bytes are unchanged. Real geometry, all derived body placements, same-helper dynamic Valkeng placement with actual NPC/player bodies, lobby/arena arrivals, explicit appearance and empty registry coverage pass. Authored mentor/Hume stand-in and gesture only; virtualrow1000 is not owned DAT provenance. PET Valkeng appearance, playable admission/combat, Continue and human acceptance remain unverified.\n",base.identity(),derived.population.identity(),instance::identity(),derived.provenance,gpu.adapter_info,runtime::VALKENG_RADIUS,runtime::VALKENG_HEIGHT,runtime::identity());
    output.write("proof.txt", report.as_bytes())?;
    println!("{report}proof={}", output.path().display());
    Ok(())
}
