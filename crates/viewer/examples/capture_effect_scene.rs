//! Capture a cached landscape with its static world effect layers, composed in
//! bundle order with the same sky/water presenters and blend policies as play.
//! Explicit pose only; no profiles, DAT access, route automation or asset edits.
//! `scene.png` omits world effects, `effects.png` adds them; both share a pose.
//! World effects use the play-path presenter at the default clock's ticks, or
//! at `FFXI_CAPTURE_TICKS` when set (for animated V14 layers).
#[path = "../src/sky.rs"]
mod sky;
#[path = "../src/water.rs"]
mod water;
#[path = "../src/world_effect.rs"]
mod world_effect;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::path::Path;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 8 {
        return Err(
            "capture_effect_scene BUNDLE X Y Z YAW PITCH DISTANCE NEW_PRIVATE_OUTPUT".into(),
        );
    }
    let pose = args[1..7]
        .iter()
        .map(|s| s.parse::<f32>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    if !pose.iter().all(|x| x.is_finite()) || !(0.1..=500.).contains(&pose[5]) {
        return Err("Invalid camera pose".into());
    }
    let output = Path::new(&args[7]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) {
        return Err("Captures belong outside repository".into());
    }
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    let (mesh, surface) = bundle.visual.ok_or("Missing visual landscape")?;
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let target = Vec3::new(pose[0], pose[1] + 1.15, pose[2]);
    let direction = Vec3::new(
        pose[3].sin() * pose[4].cos(),
        pose[4].sin(),
        pose[3].cos() * pose[4].cos(),
    );
    let desired = target + direction * pose[5];
    let distance = collision
        .swept_sphere_hit(target, desired, 0.15)
        .map_or(pose[5], |t| (pose[5] * t - 0.01).max(0.001));
    let eye = target + direction * distance;
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
        * Mat4::look_at_rh(eye, target, Vec3::Y);
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    println!(
        "adapter={:?}; scene={:016x}; eye={eye:?} target={target:?}; world_effect_layers={}",
        gpu.adapter_info,
        bundle.zone,
        bundle.world_effects.len()
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    world.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
    let clock = world_core::clock::WorldClock::default();
    world.set_lighting(renderer::mesh::Lighting::day_night(
        clock.phase(),
        clock.daylight(),
    ))?;
    let mut sky = bundle
        .sky
        .map(|s| sky::Sky::new(&gpu.device, &gpu.queue, format, s))
        .transpose()?;
    let mut waters = bundle
        .water
        .into_iter()
        .map(|w| water::Water::new(&gpu.device, &gpu.queue, format, w))
        .collect::<Result<Vec<_>, _>>()?;
    // The play-path world effect presenter itself.
    let mut effects = Vec::new();
    for layer in bundle.world_effects {
        if layer.billboard.is_some() {
            return Err("billboard layers are outside this static capture".into());
        }
        effects.push(world_effect::WorldEffect::new(
            &gpu.device,
            &gpu.queue,
            format,
            layer,
        )?);
    }
    let ticks = match std::env::var("FFXI_CAPTURE_TICKS") {
        Ok(value) => value.parse::<u64>().map_err(|e| e.to_string())?,
        Err(_) => clock.ticks(),
    };
    let mut frames = Vec::new();
    for (name, with_effects) in [("scene", false), ("effects", true)] {
        let mut actors = Vec::<&mut MeshRenderer>::new();
        if with_effects {
            for effect in &mut effects {
                actors.push(effect.update(eye, ticks)?);
            }
        }
        actors.extend(waters.iter_mut().map(|w| w.update(clock.ticks())));
        if let Some(sky) = &mut sky {
            actors.push(sky.update(eye, clock.phase())?);
        }
        let frame = world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (1280, 720),
            &mut actors,
            None,
        );
        frame
            .write_png(&output.join(format!("{name}.png")))
            .map_err(|e| e.to_string())?;
        frames.push(frame);
    }
    let changed = frames[0]
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(frames[1].pixels.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    println!("effects: changed_from_scene={changed} of {}", 1280 * 720);
    println!("PASS static world effect capture; visual inspection required; no gameplay/performance acceptance claim");
    Ok(())
}
