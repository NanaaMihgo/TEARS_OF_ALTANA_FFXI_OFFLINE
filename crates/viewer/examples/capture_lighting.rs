//! re887: captures and frame costs of Settings > Graphics > Dynamic lighting
//! (an engine enhancement, off by default) on a cached zone under its own
//! Classic weather light, at chosen hours, through the production renderer
//! and the viewer's own light and sun/moon code.
//!
//! `capture_lighting ZONE BUNDLE X Y Z YAW PITCH DISTANCE NEW_OUTPUT
//!   [--hours 0,8,12,18] [--sets off,local,local+lamps,...] [--character]
//!   [--spell BUNDLE] [--bench FRAMES] [--weather TAG] [--size WxH]`
//!
//! `FFXI_WEATHER` names the owned weather cache (a package's
//! `ui/world.weather`), `FFXI_ZONE_LIGHTS` the owned zone light cache. One
//! PNG per hour and set goes into NEW_OUTPUT (outside the repository); with
//! `--bench`, each set's median and p95 GPU frame time (timestamp queries,
//! else wall time with readback) at the first hour is printed.
use glam::{Mat4, Vec3};
use renderer::mesh::{MeshRenderer, SurfaceBlend};
use renderer::{GraphicsOptions, ShadowQuality};
use std::path::Path;
use std::time::Instant;
use viewer::dynamic_lighting::ZoneLights;
use viewer::weather;

const SETS: [&str; 8] = [
    "off",
    "local",
    "effects",
    "sun",
    "shadows-low",
    "shadows-high",
    "all-low",
    "all-high",
];

/// A set's options, its sun and moon, and (re890: a `+lamps` suffix) the
/// ENGINE lamp lights.
fn options(set: &str) -> (GraphicsOptions, bool, bool) {
    let (base, lamps) = match set.strip_suffix("+lamps") {
        Some(base) => (base, true),
        None => (set, false),
    };
    let (graphics, sun) = base_options(base);
    (graphics, sun, lamps)
}

fn base_options(set: &str) -> (GraphicsOptions, bool) {
    let off = GraphicsOptions::default();
    let all = |shadows| GraphicsOptions {
        local_lights: true,
        effect_lights: true,
        shadows,
        ..off
    };
    match set {
        "local" => (
            GraphicsOptions {
                local_lights: true,
                ..off
            },
            false,
        ),
        "effects" => (
            GraphicsOptions {
                effect_lights: true,
                ..off
            },
            false,
        ),
        "sun" => (off, true),
        "shadows-low" => (
            GraphicsOptions {
                shadows: ShadowQuality::Low,
                ..off
            },
            true,
        ),
        "shadows-high" => (
            GraphicsOptions {
                shadows: ShadowQuality::High,
                ..off
            },
            true,
        ),
        "all-low" => (all(ShadowQuality::Low), true),
        "all-high" => (all(ShadowQuality::High), true),
        _ => (off, false),
    }
}

fn layer_renderer(
    gpu: &renderer::Headless,
    format: wgpu::TextureFormat,
    layer: &engine::world_effect::WorldEffectLayer,
) -> Result<MeshRenderer, String> {
    let mut r = MeshRenderer::new_with_cull(&gpu.device, format, None);
    r.upload_dynamic(&gpu.device, &gpu.queue, &layer.mesh);
    r.attach_surface_with_opacity(
        &gpu.device,
        &gpu.queue,
        &layer.mesh,
        &layer.surface,
        &layer.opacity,
    )?;
    r.set_surface_blend(match layer.blend {
        engine::world_effect::EffectBlend::Alpha => SurfaceBlend::Alpha,
        engine::world_effect::EffectBlend::Additive => SurfaceBlend::Additive,
        engine::world_effect::EffectBlend::Subtractive => SurfaceBlend::Subtractive,
    });
    r.set_surface_parameters(layer.tint, [0.; 2])?;
    r.set_unlit(layer.unlit);
    r.set_fog_enabled(layer.fog);
    r.set_light_emitter(Some(renderer::lighting::LightKind::Effect));
    Ok(r)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 9 {
        return Err("capture_lighting ZONE BUNDLE X Y Z YAW PITCH DISTANCE NEW_OUTPUT [--hours h,..] [--sets s,..] [--character] [--spell BUNDLE] [--bench N] [--weather TAG] [--size WxH]".into());
    }
    let zone: u16 = args[0].parse().map_err(|_| "invalid zone")?;
    // Y may be `g`: the ground under X, Z (set once the bundle is read).
    let mut pose = args[2..8]
        .iter()
        .map(|s| {
            if s == "g" {
                Ok(f32::NAN)
            } else {
                s.parse::<f32>().map_err(|e| e.to_string())
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let output = Path::new(&args[8]);
    let mut hours = vec![0f32, 8., 12., 18.];
    let mut sets: Vec<String> = SETS.iter().map(|s| s.to_string()).collect();
    let mut character = false;
    let mut crowd = 0usize;
    let mut spell = None;
    let mut bench = 0u32;
    let mut weather_tag = *b"suny";
    // re917: the frame size (default 1280x720).
    let mut size = (1280u32, 720u32);
    let mut rest = args[9..].iter();
    while let Some(flag) = rest.next() {
        let mut value = || rest.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--hours" => {
                hours = value()?
                    .split(',')
                    .map(|h| h.parse::<f32>().map_err(|e| e.to_string()))
                    .collect::<Result<_, _>>()?
            }
            "--sets" => sets = value()?.split(',').map(str::to_string).collect(),
            "--character" => character = true,
            "--crowd" => {
                crowd = value()?.parse().map_err(|_| "invalid --crowd")?;
                character = true;
            }
            "--spell" => spell = Some(value()?.clone()),
            "--bench" => bench = value()?.parse().map_err(|_| "invalid --bench")?,
            "--weather" => {
                weather_tag = value()?
                    .as_bytes()
                    .try_into()
                    .map_err(|_| "a weather tag is four letters")?
            }
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size is WxH")?;
                size = (
                    w.parse().map_err(|_| "invalid --size width")?,
                    h.parse().map_err(|_| "invalid --size height")?,
                );
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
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

    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[1]))?;
    let (mesh, surface) = bundle.visual.as_ref().ok_or("Missing visual landscape")?;
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [0, 1, 2].map(|i| bundle.terrain.vertices[t[i] as usize].position)),
    );
    if pose[1].is_nan() {
        pose[1] = collision
            .ground(glam::Vec2::new(pose[0], pose[2]), 1000.)
            .ok_or("no ground under the pose")?
            .height;
        println!("ground at {:.2}", pose[1]);
    }
    let weather_path = std::env::var_os("FFXI_WEATHER").ok_or("FFXI_WEATHER is not set")?;
    let mut weather_cache = asset_cache::weather::read_lazy(Path::new(&weather_path))?;
    let _ = weather_cache.load_area(zone, 1);
    let area = weather_cache
        .areas
        .get(&zone)
        .ok_or("zone has no weather records")?
        .clone();
    let weather_id = formats::weather::TAGS
        .iter()
        .position(|t| *t == weather_tag)
        .ok_or("unknown weather tag")? as u8;
    let zone_lights = std::env::var_os("FFXI_ZONE_LIGHTS")
        .map(|p| asset_cache::zone_lights::read(Path::new(&p)).map(ZoneLights::from_cache))
        .transpose()?;
    println!(
        "zone {zone}: {} owned lights, {} ENGINE lamp lights",
        zone_lights
            .as_ref()
            .and_then(|z| z.zone(zone))
            .map_or(0, |z| z.lights.len()),
        zone_lights
            .as_ref()
            .and_then(|z| z.zone(zone))
            .map_or(0, |z| z.engine.len())
    );

    let target = Vec3::new(pose[0], pose[1] + 1.15, pose[2]);
    let direction = Vec3::new(
        pose[3].sin() * pose[4].cos(),
        pose[4].sin(),
        pose[3].cos() * pose[4].cos(),
    );
    let eye = target + direction * pose[5];
    let vp = renderer::perspective(
        50f32.to_radians(),
        size.0 as f32 / size.1 as f32,
        0.05,
        2500.,
    ) * Mat4::look_at_rh(eye, target, Vec3::Y);
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    println!(
        "adapter={:?} backend={:?}",
        gpu.adapter_info.name, gpu.adapter_info.backend
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = MeshRenderer::new(&gpu.device, format);
    if std::env::var_os("RE887_FLAT").is_some() {
        // Diagnostic: a flat grey ground at the pose instead of the zone.
        let mut flat = engine::mesh::MeshData::new();
        let (x, y, z) = (pose[0], pose[1], pose[2]);
        let c = [
            [x - 30., y, z - 30.],
            [x + 30., y, z - 30.],
            [x + 30., y, z + 30.],
            [x - 30., y, z + 30.],
        ];
        flat.push_triangle(c[0], c[2], c[1], [0., 1., 0.], [0.7; 3]);
        flat.push_triangle(c[0], c[3], c[2], [0., 1., 0.], [0.7; 3]);
        world.upload(&gpu.device, &gpu.queue, &flat);
    } else {
        world.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        world.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    }
    world.set_vertex_colours(true);
    world.set_zone_alpha(true);

    // The character (and with --crowd, more of it in rings around the
    // pose): lit actors with the bundle's own body and textures.
    let mut bodies = Vec::new();
    if character {
        let c = &bundle.character;
        let pose_mesh = c
            .mesh(asset_cache::character::Locomotion::Idle, 0.)
            .map_err(|e| e.to_string())?;
        let body_surface = c.surface().map_err(|e| e.to_string())?;
        for i in 0..=crowd {
            let mut r = MeshRenderer::new_with_cull(&gpu.device, format, None);
            r.upload_dynamic(&gpu.device, &gpu.queue, &pose_mesh);
            r.attach_surface(&gpu.device, &gpu.queue, &pose_mesh, &body_surface)?;
            let at = if i == 0 {
                Vec3::new(pose[0], pose[1], pose[2])
            } else {
                let a = i as f32 * 2.4;
                let radius = 3. + (i % 4) as f32 * 2.;
                let (x, z) = (pose[0] + a.cos() * radius, pose[2] + a.sin() * radius);
                let y = collision
                    .ground(glam::Vec2::new(x, z), pose[1] + 3.)
                    .map_or(pose[1], |g| g.height);
                Vec3::new(x, y, z)
            };
            r.set_model(Mat4::from_translation(at) * Mat4::from_rotation_y(i as f32 * 1.1));
            bodies.push(r);
        }
    }
    let mut spells = Vec::new();
    if let Some(path) = &spell {
        let source = asset_cache::bundle::ExplorationBundle::read(Path::new(path))?;
        let mut layers = Vec::new();
        if let Some(cure) = &source.cure_visuals {
            layers.push(("cure-casting", cure.casting.clone()));
            layers.push(("cure-healing", cure.healing.clone()));
        }
        if let Some(stone) = &source.stone_visuals {
            layers.push(("stone-casting", stone.casting.clone()));
        }
        for (i, (name, layer)) in layers.into_iter().enumerate() {
            let mut r = layer_renderer(&gpu, format, &layer)?;
            let bounds = layer.mesh.bounds().ok_or("empty spell layer")?;
            let centre = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
            // Beside the caster, at chest height, a little apart.
            let at = Vec3::new(pose[0], pose[1] + 1.2, pose[2])
                + Vec3::new(1.2 * i as f32 - 1.2, 0., 0.);
            r.set_model(Mat4::from_translation(at - centre));
            println!(
                "spell layer {name}: blend {:?}, {} vertices, tint {:?}",
                layer.blend,
                layer.mesh.vertices.len(),
                layer.tint
            );
            spells.push(r);
        }
    }

    let clock = world_core::clock::WorldClock::default();
    let mut costs = Vec::new();
    let mut timing = "gpu";
    for (hour_index, hour) in hours.iter().enumerate() {
        let phase = hour / 24.;
        let sample = area.sample(weather_id, false, phase * 1440.)?;
        let indoor = weather::indoor(zone, &sample)
            || viewer::dynamic_lighting::roofed(&collision, Vec3::new(pose[0], pose[1], pose[2]));
        let daylight = (1. - (phase * std::f32::consts::TAU).cos()) * 0.5;
        let sky = viewer::dynamic_lighting::celestial(clock, phase);
        println!(
            "hour {hour}: indoor {indoor} sun {:?} moon {:?} moon light {:.2}",
            sky.sun, sky.moon, sky.moon_light
        );
        for set in &sets {
            let (mut graphics, sun, lamps) = options(set);
            // re890: the strengths from FFXI_GFX_LIGHT_STRENGTH,
            // _LIGHT_RANGE, _EFFECT_STRENGTH and _SHADOW_STRENGTH (percent),
            // as the viewer's own overrides.
            let percent = |name: &str, base: u16| {
                std::env::var(name)
                    .ok()
                    .and_then(|v| v.trim().trim_end_matches('%').parse::<u16>().ok())
                    .unwrap_or(base)
            };
            graphics.light_strength = percent("FFXI_GFX_LIGHT_STRENGTH", graphics.light_strength);
            graphics.light_range = percent("FFXI_GFX_LIGHT_RANGE", graphics.light_range);
            graphics.effect_strength =
                percent("FFXI_GFX_EFFECT_STRENGTH", graphics.effect_strength);
            graphics.shadow_strength =
                percent("FFXI_GFX_SHADOW_STRENGTH", graphics.shadow_strength);
            let sun = sun && !indoor;
            if indoor {
                graphics.shadows = ShadowQuality::Off;
            }
            let celestial = sun.then_some(&sky);
            let (lighting, rig) = weather::lighting_with(sample, phase, daylight, celestial);
            world.set_lighting(lighting)?;
            world.set_light_rig(Some(rig))?;
            let actor = weather::actor_lights_with(sample, phase, celestial).actor;
            world.set_dynamic_lights(
                zone_lights
                    .as_ref()
                    .map(|z| z.lights(zone, phase, 1.7, lamps))
                    .unwrap_or_default(),
            );
            world.set_graphics_options(graphics);
            world.set_shadow_strength(
                celestial.map_or(1., viewer::dynamic_lighting::shadow_strength),
            );
            let mut actors: Vec<&mut MeshRenderer> = Vec::new();
            for b in bodies.iter_mut() {
                actors.push(weather::light_actor(b, Some(actor)));
            }
            actors.extend(spells.iter_mut());
            let frame = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut actors,
                None,
            );
            let name = format!("{:02}-{set}.png", *hour as u32);
            frame
                .write_png(&output.join(&name))
                .map_err(|e| e.to_string())?;
            println!(
                "  {name}: {} frame lights, resident {} B",
                world.frame_lights().len(),
                world.graphics_resident_bytes()
            );
            if bench > 0 && hour_index == 0 {
                let gpu_ms = world.benchmark_frames(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    size,
                    &mut actors,
                    10,
                    bench,
                );
                timing = if gpu_ms.is_some() { "gpu" } else { "wall" };
                let mut times = match gpu_ms {
                    Some(t) => t,
                    None => {
                        let mut t = Vec::new();
                        for i in 0..bench + 10 {
                            let start = Instant::now();
                            world.render_offscreen_with_actors(
                                &gpu.device,
                                &gpu.queue,
                                (vp, eye),
                                size,
                                &mut actors,
                                None,
                            );
                            if i >= 10 {
                                t.push(start.elapsed().as_secs_f64() * 1000.);
                            }
                        }
                        t
                    }
                };
                times.sort_by(f64::total_cmp);
                let n = times.len();
                costs.push((set.clone(), times[n / 2], times[(n * 95 / 100).min(n - 1)]));
            }
        }
    }
    if !costs.is_empty() {
        let base = costs[0].1;
        println!(
            "frame cost at {:02}:00, {}x{}:",
            hours[0] as u32, size.0, size.1
        );
        for (set, p50, p95) in costs {
            println!(
                "  {set:<13} {timing}_ms_p50={p50:.3} p95={p95:.3} cost_ms={:+.3}",
                p50 - base
            );
        }
    }
    Ok(())
}
