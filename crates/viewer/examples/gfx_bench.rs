//! Frame-time cost of the optional graphical enhancements (engine
//! enhancements, all off by default) on a cached landscape with its sky.
//! Renders the same pose with each option set and reports the median and
//! p95 wall time of a whole offscreen frame (submit, GPU work and a 1280x720
//! readback, which is the same for every set), plus the cost over all-off.
//! Writes one PNG per set into a new directory outside the repository.
#[path = "../src/sky.rs"]
mod sky;
use glam::{Mat4, Vec3};
use renderer::{AntiAliasing, GraphicsOptions, ShadowQuality};
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 8 {
        return Err("gfx_bench BUNDLE X Y Z YAW PITCH DISTANCE NEW_PRIVATE_OUTPUT".into());
    }
    let pose = args[1..7]
        .iter()
        .map(|s| s.parse::<f32>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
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
    let target = Vec3::new(pose[0], pose[1] + 1.15, pose[2]);
    let direction = Vec3::new(
        pose[3].sin() * pose[4].cos(),
        pose[4].sin(),
        pose[3].cos() * pose[4].cos(),
    );
    let eye = target + direction * pose[5];
    let size = (1280, 720);
    let vp = Mat4::perspective_rh(50f32.to_radians(), 16. / 9., 0.05, 2500.)
        * Mat4::look_at_rh(eye, target, Vec3::Y);
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    println!(
        "adapter={:?} backend={:?}",
        gpu.adapter_info.name, gpu.adapter_info.backend
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, format);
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
    let off = GraphicsOptions::default();
    let sets: [(&str, GraphicsOptions); 9] = [
        ("off", off),
        (
            "rim",
            GraphicsOptions {
                rim_lighting: true,
                ..off
            },
        ),
        (
            "fxaa",
            GraphicsOptions {
                anti_aliasing: AntiAliasing::Fxaa,
                ..off
            },
        ),
        (
            "shadows-low",
            GraphicsOptions {
                shadows: ShadowQuality::Low,
                ..off
            },
        ),
        (
            "shadows-high",
            GraphicsOptions {
                shadows: ShadowQuality::High,
                ..off
            },
        ),
        (
            "ssao",
            GraphicsOptions {
                ambient_occlusion: true,
                ..off
            },
        ),
        ("bloom", GraphicsOptions { bloom: true, ..off }),
        ("all", GraphicsOptions::ALL),
        ("off-again", off),
    ];
    let frames = 120;
    let mut baseline = None;
    for (name, options) in sets {
        world.set_graphics_options(options);
        let mut times = Vec::with_capacity(frames);
        let mut last = None;
        for i in 0..frames + 10 {
            let mut actors = Vec::new();
            if let Some(sky) = &mut sky {
                actors.push(sky.update(eye, clock.phase())?);
            }
            let start = Instant::now();
            let frame = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut actors,
                None,
            );
            if i >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
            last = Some(frame);
        }
        times.sort_by(f64::total_cmp);
        let (p50, p95) = (times[frames / 2], times[frames * 95 / 100]);
        let base = *baseline.get_or_insert(p50);
        let frame = last.unwrap();
        frame
            .write_png(&output.join(format!("{name}.png")))
            .map_err(|e| e.to_string())?;
        println!(
            "{name:<13} frame_ms_p50={p50:.3} p95={p95:.3} cost_ms={:+.3} resident_bytes={}",
            p50 - base,
            world.graphics_resident_bytes()
        );
    }
    Ok(())
}
