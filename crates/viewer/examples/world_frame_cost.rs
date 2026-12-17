//! Headless frame cost of an area's world: the landscape and its water,
//! drawn offscreen by the production renderer from a play camera at several
//! standing points and headings, without a window.
//!
//! `world_frame_cost BUNDLE [--zone N] [--size WxH] [--points N]
//!   [--headings N] [--frames N] [--hour H]`
//!
//! With `--zone` and `FFXI_WEATHER` naming the owned weather cache (a
//! package's `ui/world.weather`), the zone's Classic fine-weather light and
//! fog are used, as in play; else the engine's plain day light. The camera
//! stands where play's follow camera does by default, behind and above a
//! player on the ground. For each view it prints the visible landscape
//! triangles and draw calls, and the median main-thread time to prepare and
//! encode a frame and GPU time of the frame (timestamp queries); the last
//! lines are the medians and 95th percentiles over every view. Nothing is
//! written. Development only: it measures, it does not check.
use glam::{Mat4, Vec3};
use renderer::mesh::{Lighting, MeshRenderer};
use std::path::Path;
use viewer::{water, weather};

/// Play's follow camera at rest: about this far behind the player's head
/// and this far above it.
const CAMERA_BACK: f32 = 6.;
const CAMERA_UP: f32 = 1.6;
const HEAD: f32 = 1.2;
/// Play's near plane (`play::follow_camera::NEAR`, not public here).
const NEAR: f32 = 0.1;

fn percentile(values: &mut [f64], p: usize) -> f64 {
    values.sort_by(f64::total_cmp);
    values[(values.len() * p / 100).min(values.len() - 1)]
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "world_frame_cost BUNDLE [--zone N] [--size WxH] [--points N] [--headings N] [--frames N] [--hour H]";
    let bundle_path = args.first().ok_or(usage)?;
    let mut zone = None;
    let mut size = (2560u32, 1440u32);
    let mut points = 6usize;
    let mut headings = 8usize;
    let mut frames = 12u32;
    let mut hour = 12f32;
    let mut rest = args[1..].iter();
    while let Some(flag) = rest.next() {
        let mut value = || rest.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--zone" => zone = Some(value()?.parse::<u16>().map_err(|_| "invalid --zone")?),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size is WxH")?;
                size = (
                    w.parse().map_err(|_| "invalid --size width")?,
                    h.parse().map_err(|_| "invalid --size height")?,
                );
            }
            "--points" => points = value()?.parse().map_err(|_| "invalid --points")?,
            "--headings" => headings = value()?.parse().map_err(|_| "invalid --headings")?,
            "--frames" => frames = value()?.parse().map_err(|_| "invalid --frames")?,
            "--hour" => hour = value()?.parse().map_err(|_| "invalid --hour")?,
            other => return Err(format!("unknown option {other}\n{usage}")),
        }
    }
    if points == 0 || headings == 0 || frames == 0 {
        return Err("--points, --headings and --frames must be above zero".into());
    }

    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(bundle_path))?;
    let gpu = renderer::Headless::new_adapter_limits().ok_or("GPU adapter unavailable")?;
    println!(
        "adapter={:?} backend={:?} size={}x{}",
        gpu.adapter_info.name, gpu.adapter_info.backend, size.0, size.1
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (mesh, surface) = bundle.visual.as_ref().ok_or("missing visual landscape")?;
    let mut world = MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    world.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    world.set_vertex_colours(true);
    world.set_zone_alpha(true);
    println!(
        "landscape: {} triangles, {} vertices",
        mesh.indices.len() / 3,
        mesh.vertices.len()
    );

    let phase = hour / 24.;
    let daylight = (1. - (phase * std::f32::consts::TAU).cos()) * 0.5;
    let light = match (zone, std::env::var_os("FFXI_WEATHER")) {
        (Some(zone), Some(path)) => {
            let mut cache = asset_cache::weather::read_lazy(Path::new(&path))?;
            let _ = cache.load_area(zone, 1);
            let area = cache
                .areas
                .get(&zone)
                .ok_or("zone has no weather records")?;
            let sample = area.sample(0, false, phase * 1440.)?;
            let (lighting, rig) = weather::lighting_with(sample, phase, daylight, None);
            world.set_light_rig(Some(rig))?;
            lighting
        }
        _ => Lighting::day_night(phase, daylight),
    };
    world.set_lighting(light)?;
    println!("fog {:.0}..{:.0}", light.fog[0], light.fog[1]);
    let mut layers = bundle
        .water
        .iter()
        .cloned()
        .map(|layer| water::Water::new(&gpu.device, &gpu.queue, format, layer))
        .collect::<Result<Vec<_>, _>>()?;

    // Standing points: ground vertices spread through the collision mesh.
    let ground = &bundle.terrain.vertices;
    if ground.is_empty() {
        return Err("empty terrain".into());
    }
    let projection = renderer::perspective(0.75, size.0 as f32 / size.1 as f32, NEAR, 2500.);
    let (mut cpu_all, mut gpu_all, mut tris_all) = (Vec::new(), Vec::new(), Vec::new());
    println!("point heading triangles draws cpu_ms gpu_ms");
    for p in 0..points {
        let at = Vec3::from(ground[ground.len() * (2 * p + 1) / (2 * points)].position);
        let head = at + Vec3::Y * HEAD;
        for h in 0..headings {
            let yaw = h as f32 * std::f32::consts::TAU / headings as f32;
            let back = Vec3::new(yaw.sin(), 0., yaw.cos());
            let eye = head - back * CAMERA_BACK + Vec3::Y * CAMERA_UP;
            let vp = projection * Mat4::look_at_rh(eye, head, Vec3::Y);
            let mut actors: Vec<&mut MeshRenderer> = layers
                .iter_mut()
                .map(|w| {
                    let r = w.update(1200);
                    r.set_lighting(light).expect("bounded lighting");
                    r
                })
                .collect();
            let costs = world
                .benchmark_frame_costs(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    size,
                    &mut actors,
                    3,
                    frames,
                )
                .ok_or("the adapter has no timestamp queries")?;
            let mut cpu: Vec<f64> = costs.iter().map(|c| c.cpu_ms).collect();
            let mut gpu_ms: Vec<f64> = costs.iter().map(|c| c.gpu_ms).collect();
            let (cpu, gpu_ms) = (percentile(&mut cpu, 50), percentile(&mut gpu_ms, 50));
            let tris = world.visible_triangle_count();
            println!("{p} {h} {tris} {} {cpu:.3} {gpu_ms:.3}", world.draw_count());
            cpu_all.push(cpu);
            gpu_all.push(gpu_ms);
            tris_all.push(f64::from(tris));
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    println!(
        "all views: triangles p50 {:.0} p95 {:.0}; cpu_ms mean {:.3} p50 {:.3} p95 {:.3}; gpu_ms mean {:.3} p50 {:.3} p95 {:.3}",
        percentile(&mut tris_all, 50),
        percentile(&mut tris_all, 95),
        mean(&cpu_all),
        percentile(&mut cpu_all, 50),
        percentile(&mut cpu_all, 95),
        mean(&gpu_all),
        percentile(&mut gpu_all, 50),
        percentile(&mut gpu_all, 95),
    );
    Ok(())
}
