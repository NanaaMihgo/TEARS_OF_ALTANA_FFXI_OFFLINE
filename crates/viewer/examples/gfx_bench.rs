//! Frame-time cost of the optional graphical enhancements (engine
//! enhancements, all off by default) on a cached landscape with its sky.
//! Renders the same pose with each option set and reports the median and
//! p95 wall time of a whole offscreen frame (submit, GPU work and a 1280x720
//! readback, which is the same for every set), plus the cost over all-off.
//! Writes one PNG per set into a new directory outside the repository.
//!
//! `Y` may be `ground`: the highest landscape point under X, Z. Optional
//! environment: `FFXI_BENCH_PHASE` (day phase 0..1, 0.5 noon) lights the
//! scene from the sun or moon at that hour through a display-referred rig
//! like the zones' weather light, with the sun and moon given to the
//! renderer (natural light, atmospherics); `FFXI_BENCH_ONLY=a,b` runs only
//! the named sets; `FFXI_BENCH_FRAMES` sets the timed frames (120);
//! `FFXI_BENCH_RIG=plain` lights the phase with the engine's day and night
//! light alone, as the game does without the Classic weather.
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
        .map(|s| {
            if s == "ground" {
                Ok(f32::NAN)
            } else {
                s.parse::<f32>().map_err(|e| e.to_string())
            }
        })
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
    let (lo, hi) = mesh.vertices.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), v| {
            let p = Vec3::from(v.position);
            (lo.min(p), hi.max(p))
        },
    );
    println!("landscape {lo:?} .. {hi:?}");
    let y = if pose[1].is_nan() {
        ground(&mesh, pose[0], pose[2]).ok_or("No landscape under X, Z")?
    } else {
        pose[1]
    };
    println!("target y={y:.2}");
    let target = Vec3::new(pose[0], y + 1.15, pose[2]);
    let direction = Vec3::new(
        pose[3].sin() * pose[4].cos(),
        pose[4].sin(),
        pose[3].cos() * pose[4].cos(),
    );
    let eye = target + direction * pose[5];
    let size = (1280, 720);
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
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
    let env = |name: &str| std::env::var(name).ok();
    let phase = env("FFXI_BENCH_PHASE").and_then(|v| v.parse::<f32>().ok());
    let sky_phase = phase.unwrap_or(clock.phase());
    match phase {
        None => world.set_lighting(renderer::mesh::Lighting::day_night(
            clock.phase(),
            clock.daylight(),
        ))?,
        Some(phase) => {
            let sky = renderer::lighting::celestial(phase, 100, true);
            let daylight = renderer::atmosphere::daylight(sky.sun);
            let mut lighting = renderer::mesh::Lighting::day_night(phase, daylight);
            lighting.fog = [60., 260.];
            lighting.fog_color = Some(
                Vec3::new(0.26, 0.33, 0.42)
                    .lerp(Vec3::new(0.02, 0.025, 0.05), 1. - daylight)
                    .to_array(),
            );
            let toward = if sky.sun[1] > 0. { sky.sun } else { sky.moon };
            lighting.direction = toward;
            world.set_lighting(lighting)?;
            // A weather-like display-referred rig: grey-blue ambient and a
            // warm direct light, dimmer by night.
            let day = Vec3::new(0.62, 0.58, 0.5);
            let night = Vec3::new(0.16, 0.18, 0.26);
            // FFXI_BENCH_RIG=plain: no rig, the engine's own day and night
            // light (what the game uses without the Classic weather).
            let plain = env("FFXI_BENCH_RIG").as_deref() == Some("plain");
            world.set_light_rig(
                (!plain).then_some(renderer::mesh::LightRig {
                    display_referred: true,
                    lift: 0.,
                    ambient: Vec3::new(0.36, 0.38, 0.44)
                        .lerp(Vec3::new(0.2, 0.22, 0.3), 1. - daylight)
                        .to_array(),
                    lights: [
                        (toward, night.lerp(day, daylight).to_array()),
                        ([0., 1., 0.], [0.; 3]),
                        ([0., 1., 0.], [0.; 3]),
                        ([0., 1., 0.], [0.; 3]),
                    ],
                }),
            )?;
            world.set_celestial(Some(sky));
            world.set_shadow_strength(if sky.sun_up > 0. { 1. } else { 0.5 });
            println!("phase={phase} sun={:?} moon={:?}", sky.sun, sky.moon);
        }
    }
    let mut sky = bundle
        .sky
        .map(|s| sky::Sky::new(&gpu.device, &gpu.queue, format, s))
        .transpose()?;
    let off = GraphicsOptions::default();
    let dynamic = GraphicsOptions {
        shadows: ShadowQuality::High,
        ambient_occlusion: true,
        natural_light: true,
        atmospherics: true,
        materials: true,
        ..off
    };
    let sets: [(&str, GraphicsOptions); 14] = [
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
        (
            "natural",
            GraphicsOptions {
                shadows: ShadowQuality::High,
                natural_light: true,
                ..off
            },
        ),
        (
            "atmospherics",
            GraphicsOptions {
                shadows: ShadowQuality::High,
                atmospherics: true,
                ..off
            },
        ),
        (
            "materials",
            GraphicsOptions {
                materials: true,
                ..off
            },
        ),
        ("dynamic", dynamic),
        (
            "dynamic-no-materials",
            GraphicsOptions {
                materials: false,
                ..dynamic
            },
        ),
        ("all", GraphicsOptions::ALL),
        ("off-again", off),
    ];
    let frames = env("FFXI_BENCH_FRAMES")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(120)
        .max(2);
    let only = env("FFXI_BENCH_ONLY");
    let mut baseline = None;
    for (name, options) in sets {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|n| n.trim() == name))
        {
            continue;
        }
        world.set_graphics_options(options);
        let mut times = Vec::with_capacity(frames);
        let mut last = None;
        for i in 0..frames + 10 {
            let mut actors = Vec::new();
            if let Some(sky) = &mut sky {
                actors.push(sky.update(eye, sky_phase)?);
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

/// The highest landscape point under (x, z).
fn ground(mesh: &engine::mesh::MeshData, x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize].position);
        let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if d.abs() < 1e-9 {
            continue;
        }
        let u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        let w = 1. - u - v;
        if u < 0. || v < 0. || w < 0. {
            continue;
        }
        let y = u * a[1] + v * b[1] + w * c[1];
        best = Some(best.map_or(y, |h| h.max(y)));
    }
    best
}
