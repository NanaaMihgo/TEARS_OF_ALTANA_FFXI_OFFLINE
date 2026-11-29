//! re725 Classic/Modern weather and sky probe: offscreen captures of one
//! zone bundle from a fixed camera under each choice, and GPU frame timing
//! of the Modern clouds at each quality.
//!
//! ```text
//! atmosphere_probe shots <bundle> <area> "<eye x,y,z>" "<target x,y,z>" <HH:MM> <out-dir> [weather-cache]
//! atmosphere_probe bench <bundle> <area> "<eye x,y,z>" "<target x,y,z>" <HH:MM>
//! ```
//! Owned bundles and caches are only read; nothing is written but PNGs.
use renderer::GraphicsOptions;
use std::path::{Path, PathBuf};
use viewer::settings::{AtmosphereSettings, CloudQuality, SkyStyle, WeatherEffects};
use viewer::title_scenery::{self, Scene, Shot, Weathering};
use viewer::weather::Weather;
use viewer::zone_weather::id_of;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn shot(bundle: &Path, area: u16, eye: &str, target: &str, hour: &str) -> Result<Shot, String> {
    let row = format!(
        "{}\nprobe\t{}\t{hour}\t60\t{eye}\t{eye}\t{target}\t{target}\t55\t{area}\n",
        title_scenery::MAGIC,
        bundle
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("bundle name")?
    );
    let mut shots = title_scenery::parse(&row, bundle.parent().unwrap_or(Path::new(".")))?;
    Ok(shots.remove(0))
}

fn settings(weather: WeatherEffects, sky: SkyStyle, clouds: CloudQuality) -> AtmosphereSettings {
    AtmosphereSettings {
        weather,
        sky,
        clouds,
        baked_shading: true,
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "atmosphere_probe shots|bench <bundle> <area> <eye> <target> <HH:MM> [out-dir] [weather-cache]";
    if args.len() < 6 {
        return Err(usage.into());
    }
    let bundle = PathBuf::from(&args[1]);
    let area: u16 = args[2].parse().map_err(|_| "bad area")?;
    let mut shot = shot(&bundle, area, &args[3], &args[4], &args[5])?;
    let gpu = if args[0] == "bench" {
        renderer::Headless::new_adapter_limits()
    } else {
        renderer::Headless::new()
    }
    .ok_or("no GPU adapter")?;
    eprintln!("adapter: {:?}", gpu.adapter_info);
    let prepared = title_scenery::prepare(0, &shot)?;
    // PROBE_GROUND=1: stand the eye 1.7 units and the target 1.2 units over
    // the lowest ground under their x/z (a close-up at head height).
    if std::env::var_os("PROBE_GROUND").is_some() {
        let mesh = &prepared.visual.0;
        let ground = |x: f32, z: f32| -> Option<f32> {
            let mut best: Option<f32> = None;
            for t in mesh.indices.as_chunks::<3>().0 {
                let p = t.map(|i| mesh.vertices[i as usize].position);
                let (a, b, c) = (p[0], p[1], p[2]);
                let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
                if d.abs() < 1e-6 {
                    continue;
                }
                let l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
                let l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
                let l3 = 1. - l1 - l2;
                if l1 >= 0. && l2 >= 0. && l3 >= 0. {
                    let y = l1 * a[1] + l2 * b[1] + l3 * c[1];
                    best = Some(best.map_or(y, |v: f32| v.min(y)));
                }
            }
            best
        };
        for i in 0..2 {
            let (e, t) = (shot.eye[i], shot.target[i]);
            let ge = ground(e.x, e.z).ok_or("no ground under the eye")?;
            let gt = ground(t.x, t.z).ok_or("no ground under the target")?;
            shot.eye[i].y = ge + 1.7;
            let lift = std::env::var("PROBE_TARGET_LIFT")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(1.2);
            shot.target[i].y = gt + lift;
        }
        eprintln!(
            "ground camera: eye {:?} target {:?}",
            shot.eye[0], shot.target[0]
        );
    }
    let mut scene = Scene::upload(&gpu.device, &gpu.queue, FORMAT, prepared)?;
    let (rain, suny, bolt) = (
        id_of(b"rain").unwrap(),
        id_of(b"suny").unwrap(),
        id_of(b"bolt").unwrap(),
    );
    match args[0].as_str() {
        "shots" => {
            let out = PathBuf::from(args.get(6).ok_or(usage)?);
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let mut classic = match args.get(7) {
                Some(path) => Some(Weather::for_presentation(asset_cache::weather::read(
                    Path::new(path),
                )?)),
                None => None,
            };
            let size = (1280, 720);
            let quality = match std::env::var("PROBE_CLOUDS").as_deref() {
                Ok("low") => CloudQuality::Low,
                Ok("medium") => CloudQuality::Medium,
                _ => CloudQuality::High,
            };
            let t = 10.;
            let cases: [(&str, WeatherEffects, SkyStyle, Option<u8>); 9] = [
                ("01-original", WeatherEffects::Off, SkyStyle::Classic, None),
                (
                    "02-modern-sky-clear",
                    WeatherEffects::Off,
                    SkyStyle::Modern,
                    Some(suny),
                ),
                (
                    "03-modern-sky-scheduled",
                    WeatherEffects::Off,
                    SkyStyle::Modern,
                    None,
                ),
                (
                    "04-modern-both-clear",
                    WeatherEffects::Modern,
                    SkyStyle::Modern,
                    Some(suny),
                ),
                (
                    "05-modern-both-rain",
                    WeatherEffects::Modern,
                    SkyStyle::Modern,
                    Some(rain),
                ),
                (
                    "06-classic-sky-modern-rain",
                    WeatherEffects::Modern,
                    SkyStyle::Classic,
                    Some(rain),
                ),
                (
                    "07-modern-both-thunderstorm",
                    WeatherEffects::Modern,
                    SkyStyle::Modern,
                    Some(bolt),
                ),
                (
                    "08-classic-weather-clear",
                    WeatherEffects::Classic,
                    SkyStyle::Classic,
                    Some(suny),
                ),
                (
                    "09-classic-weather-rain",
                    WeatherEffects::Classic,
                    SkyStyle::Classic,
                    Some(rain),
                ),
            ];
            // re734: PROBE_CASES=<prefix,...> keeps only those cases;
            // PROBE_TAG=<tag> replaces the Classic cases' held weather.
            let only = std::env::var("PROBE_CASES").ok();
            let tag = std::env::var("PROBE_TAG")
                .ok()
                .map(|t| {
                    let t: [u8; 4] = t.as_bytes().try_into().map_err(|_| "bad PROBE_TAG")?;
                    id_of(&t).ok_or("unknown PROBE_TAG")
                })
                .transpose()?;
            for (name, weather, sky, mut forced) in cases {
                if weather == WeatherEffects::Classic && classic.is_none() {
                    continue;
                }
                if only
                    .as_deref()
                    .is_some_and(|o| !o.split(',').any(|c| name.starts_with(c)))
                {
                    continue;
                }
                if weather == WeatherEffects::Classic && tag.is_some() {
                    forced = tag;
                }
                // PROBE_SEQUENCE=<case> PROBE_FRAMES=<n>: that case only,
                // every frame written (30 frames a second) for a video.
                let sequence = std::env::var("PROBE_SEQUENCE").ok();
                if sequence.as_deref().is_some_and(|s| s != name) {
                    continue;
                }
                let mut frame = None;
                // Several frames at the same instant: the clouds' temporal
                // accumulation converges, owned particles warm up.
                // re738: PROBE_WARM=<n> replaces the warm-up frame count
                // (a short warm-up keeps a timed thunder strike in view).
                let warm = std::env::var("PROBE_WARM")
                    .ok()
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(if weather == WeatherEffects::Classic {
                        150
                    } else {
                        12
                    });
                let frames = std::env::var("PROBE_FRAMES")
                    .ok()
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|_| sequence.is_some())
                    .map_or(warm, |n| n + warm);
                for i in 0..frames {
                    if sequence.is_some() && i >= warm {
                        if let Some(f) = &frame {
                            let f: &renderer::OffscreenFrame = f;
                            let path = out.join(format!("{name}-{:04}.png", i - warm));
                            f.write_png(&path).map_err(|e| e.to_string())?;
                        }
                    }
                    // re738: PROBE_SCREEN=1 prints each frame's Classic
                    // screen effects.
                    if std::env::var_os("PROBE_SCREEN").is_some() {
                        if let Some(effects) = classic.as_ref().and_then(|w| w.screen_effects()) {
                            for flare in &effects.flares {
                                println!(
                                    "{i}: flare dir {:?} factor {} glare {:?} vertices {}",
                                    flare.direction,
                                    flare.factor,
                                    flare.glare,
                                    flare.vertices.len()
                                );
                            }
                            for flash in &effects.flashes {
                                println!("{i}: flash {flash:?}");
                            }
                        }
                    }
                    let weathering = Weathering {
                        settings: settings(weather, sky, quality),
                        weather: classic
                            .as_mut()
                            .filter(|_| weather == WeatherEffects::Classic),
                        forced,
                    };
                    frame = Some(scene.render_offscreen(
                        &gpu.device,
                        &gpu.queue,
                        FORMAT,
                        &shot,
                        t + i as f32 / 30.,
                        size,
                        GraphicsOptions::default(),
                        weathering,
                        &[],
                    )?);
                }
                let path = out.join(format!("{name}.png"));
                frame.unwrap().write_png(&path).map_err(|e| e.to_string())?;
                println!("wrote {}", path.display());
            }
        }
        "bench" => {
            let t = 10.;
            for size in [(1920, 1080), (2560, 1440)] {
                let mut run = |label: &str, s: AtmosphereSettings, forced: Option<u8>| {
                    let times = scene
                        .benchmark(
                            &gpu.device,
                            &gpu.queue,
                            FORMAT,
                            &shot,
                            t,
                            size,
                            GraphicsOptions::default(),
                            Weathering {
                                settings: s,
                                weather: None,
                                forced,
                            },
                            (30, 120),
                        )
                        .ok_or("no timestamp support")?;
                    let mut sorted = times.clone();
                    sorted.sort_by(f64::total_cmp);
                    let median = sorted[sorted.len() / 2];
                    let p95 = sorted[sorted.len() * 95 / 100];
                    println!(
                        "{}x{} {label}: median {median:.3} ms, p95 {p95:.3} ms ({} frames)",
                        size.0,
                        size.1,
                        sorted.len()
                    );
                    Ok::<f64, String>(median)
                };
                let base = run(
                    "original (weather off, classic sky)",
                    AtmosphereSettings::default(),
                    None,
                )?;
                for clouds in CloudQuality::ALL {
                    for (label, forced) in [("clear", suny), ("rain", rain)] {
                        let m = run(
                            &format!("modern sky {clouds:?} + modern weather, {label}"),
                            settings(WeatherEffects::Modern, SkyStyle::Modern, clouds),
                            Some(forced),
                        )?;
                        println!("    = +{:.3} ms over the original frame", m - base);
                    }
                }
                let m = run(
                    "classic sky + modern weather, rain",
                    settings(
                        WeatherEffects::Modern,
                        SkyStyle::Classic,
                        CloudQuality::Medium,
                    ),
                    Some(rain),
                )?;
                println!("    = +{:.3} ms over the original frame", m - base);
            }
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}
