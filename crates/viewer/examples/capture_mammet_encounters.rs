//! Controlled checkpoints, actual standalone disk Save/Continue, owned landscapes.
//! This does not advance a character through the earned campaign route.
use asset_cache::{
    area_presentation,
    bundle::ExplorationBundle,
    mammet::{AuthoredPolicy, Mammet, Motion},
};
use glam::{Mat4, Quat, Vec3};
use renderer::{
    mesh::{Lighting, MeshRenderer},
    Headless,
};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::Authority,
    battlefield::{Ledger, Outcome},
    cop_missions::{ANCIENT_VOWS_BATTLEFIELD, FEARED_BATTLEFIELD},
    mission_line::{self, Promathia},
    promathia_zones::{FEARED_FOES, LINN_FOES},
};
use world_host::{
    save::{Camera, SaveStore},
    transport::Client,
};

// Controlled fixture opts into the same trusted capabilities as the host's
// chapter-six/seven tests; this does not certify a complete playable catalog.
fn fixture_policies(a: Authority) -> Result<Authority, String> {
    a.with_zilart_content(true)?
        .with_cop_content(true)?
        .with_cop_spires(true)?
        .with_cop_chapter_two(true)?
        .with_cop_chapter_three(true)?
        .with_cop_chapter_four(true)?
        .with_cop_chapter_five(true)?
        .with_cop_louverance(true)?
        .with_cop_three_paths(true)?
        .with_cop_chapters_six_seven(true)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        return Err("capture_mammet_encounters <catalog> <Mammet cache> <Linn catalog name> <Sealions catalog name> <new private output>".into());
    }
    let output = Path::new(&args[4]);
    let parent = output
        .parent()
        .ok_or("output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|root| parent.starts_with(root))
    {
        return Err("Output must be outside repository and installation".into());
    }
    let catalog = Path::new(&args[0]);
    let root = catalog
        .parent()
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(catalog).map_err(|e| e.to_string())?;
    let mammet = Mammet::read(Path::new(&args[1]))?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    for (case, name, battlefield, actor_id) in [
        ("linn", &args[2], ANCIENT_VOWS_BATTLEFIELD, LINN_FOES[0].id),
        ("sealions", &args[3], FEARED_BATTLEFIELD, FEARED_FOES[0].id),
    ] {
        let row: Vec<_> = text
            .lines()
            .find(|l| l.split('\t').next() == Some(name.as_str()))
            .ok_or("catalog area missing")?
            .split('\t')
            .collect();
        if row.len() < 5 {
            return Err("incomplete catalog row".into());
        }
        let bundle = ExplorationBundle::read(&root.join(row[1]))?;
        let area = asset_cache::area::read(&root.join(row[2]))?;
        let presentation = area_presentation::read(&root.join(row[4]), &area)?;
        let actor = area.actor(actor_id).ok_or("encounter actor absent")?;
        let binding = presentation
            .bindings()
            .iter()
            .find(|b| b.id == actor_id)
            .ok_or("actor binding absent")?;
        let (terrain, terrain_surface) = bundle.visual.as_ref().ok_or("landscape missing")?;
        let (collision, _) = viewer::scene_authority::world(&bundle.terrain)?;
        let (host_collision, host_center) = viewer::scene_authority::world(&bundle.terrain)?;
        let mut authority = fixture_policies(Authority::new_area(
            host_collision,
            host_center,
            bundle.zone,
            Arc::new(area.clone()),
        )?)?;
        let mut checkpoint = authority.checkpoint();
        let first = 900 + (actor_id % 3) * 180;
        let target_age = first + 2400 + 104; // polearm transition, after child hides release
                                             // Stage coherent prior mission wins and progress, following the same
                                             // completion/branch APIs as the host's campaign fixture. These are
                                             // explicit setup values, not an earned or played campaign route.
        let mut ledger = Ledger::<Promathia>::default();
        for index in 0..battlefield {
            if !ledger.enter(index) || ledger.resolve(Outcome::Won).is_none() {
                return Err("could not stage prior battlefield wins".into());
            }
        }
        let target_step = world_core::battlefield::PROMATHIA[battlefield].step;
        while checkpoint.cop.completed() < target_step {
            if checkpoint.cop.completed() == mission_line::THREE_PATHS {
                checkpoint.cop.mark(
                    mission_line::LOUVERANCE_BITS
                        | mission_line::TENZEN_BITS
                        | mission_line::ULMIA_BITS,
                )?;
            }
            let data = checkpoint.data_mut();
            if !data.cop.complete(
                &mut data.key_items,
                &ledger
                    .waive(world_core::cop_missions::DALHAM_BATTLEFIELD)
                    .waive(world_core::cop_missions::NUNYUNUWI_BATTLEFIELD),
            )? {
                return Err(format!(
                    "could not stage mission step {}",
                    checkpoint.cop.completed()
                ));
            }
        }
        if !ledger.enter(battlefield) {
            return Err("controlled battlefield entry failed".into());
        }
        for _ in 0..target_age {
            if ledger.tick().is_some() {
                return Err("battlefield timed out".into());
            }
        }
        checkpoint.cop_battlefields = ledger;
        authority.restore(checkpoint)?;
        let mut host = Client::diagnostic(authority)?;
        let (field, remaining) = host
            .state()
            .ok_or("host state missing")?
            .cop_battlefields
            .active()
            .ok_or("fixture battlefield missing")?;
        if field.opponent(actor_id).is_none() || field.limit - remaining != target_age {
            return Err("incorrect fixture actor or age".into());
        }
        let mut policy = AuthoredPolicy::default();
        policy.sync(actor_id, Some(target_age));
        let mesh = mammet
            .mesh_for(policy.state(), Motion::Idle, target_age as f32 * 0.5)
            .map_err(|e| e.to_string())?;
        let surface = mammet.surface().map_err(|e| e.to_string())?;
        let bounds = mesh.bounds().ok_or("empty Mammet")?;
        let height = (bounds.max[1] - bounds.min[1]).max(0.3) * binding.scale;
        let reach = (bounds.max[0] - bounds.min[0])
            .max(bounds.max[2] - bounds.min[2])
            .max(height / binding.scale)
            * binding.scale;
        let target = actor.home + Vec3::Y * height * 0.5;
        let distance = reach * 2.2 + 1.2;
        let eye = (0..8)
            .map(|i| {
                let heading = binding.yaw + 0.9 + i as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec3::new(heading.sin(), 0.35, heading.cos()).normalize();
                let fraction = collision
                    .swept_sphere_hit(target, target + dir * distance, 0.15)
                    .unwrap_or(1.);
                (fraction, target + dir * distance * fraction)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or("camera")?
            .1;
        let vp = renderer::perspective(45f32.to_radians(), 4. / 3., 0.05, 2500.)
            * Mat4::look_at_rh(eye, target, Vec3::Y);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new(&gpu.device, format);
        world.upload_dynamic(&gpu.device, &gpu.queue, terrain);
        world.attach_surface(&gpu.device, &gpu.queue, terrain, terrain_surface)?;
        world.set_lighting(Lighting::day_night(0.5, 1.))?;
        let mut creature = MeshRenderer::new(&gpu.device, format);
        creature.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        creature.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
        creature.set_lighting(Lighting::day_night(0.5, 1.))?;
        creature.set_model(Mat4::from_scale_rotation_translation(
            Vec3::splat(binding.scale),
            Quat::from_rotation_y(binding.yaw),
            actor.home,
        ));
        let before = world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (640, 480),
            &mut [&mut creature],
            None,
        );
        before
            .write_png(&output.join(format!("{case}-before.png")))
            .map_err(|e| e.to_string())?;
        let store = SaveStore::new(&output.join(format!("{case}-host-disk")), bundle.zone);
        host.save(
            &store,
            Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )?;
        drop(host);
        drop(policy);
        drop(creature);
        let (collision2, center2) = viewer::scene_authority::world(&bundle.terrain)?;
        let mut continued = Client::diagnostic(fixture_policies(Authority::new_area(
            collision2,
            center2,
            bundle.zone,
            Arc::new(area.clone()),
        )?)?)?;
        continued.load(&store)?;
        let (field, remaining) = continued
            .state()
            .ok_or("continued state missing")?
            .cop_battlefields
            .active()
            .ok_or("continued battlefield missing")?;
        if field.opponent(actor_id).is_none() || field.limit - remaining != target_age {
            return Err("disk Continue changed battlefield".into());
        }
        let mut cold_policy = AuthoredPolicy::default();
        cold_policy.sync(actor_id, Some(field.limit - remaining));
        let cold_mesh = mammet
            .mesh_for(cold_policy.state(), Motion::Idle, target_age as f32 * 0.5)
            .map_err(|e| e.to_string())?;
        let mut cold_creature = MeshRenderer::new(&gpu.device, format);
        cold_creature.upload_dynamic(&gpu.device, &gpu.queue, &cold_mesh);
        cold_creature.attach_surface(&gpu.device, &gpu.queue, &cold_mesh, &surface)?;
        cold_creature.set_lighting(Lighting::day_night(0.5, 1.))?;
        cold_creature.set_model(Mat4::from_scale_rotation_translation(
            Vec3::splat(binding.scale),
            Quat::from_rotation_y(binding.yaw),
            actor.home,
        ));
        let after = world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (640, 480),
            &mut [&mut cold_creature],
            None,
        );
        after
            .write_png(&output.join(format!("{case}-continued.png")))
            .map_err(|e| e.to_string())?;
        if before.pixels != after.pixels {
            return Err(format!("{case}: disk Continue changed in-world pixels"));
        }
    }
    std::fs::write(output.join("REPORT.txt"), format!("PASS\nGPU: {:?}\nTwo controlled encounter checkpoints (Ancient Vows and One to be Feared), actual standalone host disk Save and fresh host Continue, real area landscape and catalog actor transform, engine-authored mid-polearm-transition policy, exact before/after GPU pixels.\nScope: fixture directly injects battlefield ledger; no earned mission progression, journal, player profile, production PlayState or combat route. Camera is a controlled collision-tested in-world view; camera state is held as fixture input. Original form selection/companion policy remains unknown.\n", gpu.adapter_info)).map_err(|e| e.to_string())?;
    println!("PASS {}", output.display());
    Ok(())
}
