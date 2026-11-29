//! re740 bloom probe: offscreen captures of one zone bundle from a fixed
//! camera with bloom off and at several intensities, plus how much each
//! changes the frame (share of pixels moved by more than 2/255 and the mean
//! channel change) against bloom off.
//!
//! ```text
//! bloom_probe <bundle> <area> "<eye x,y,z>" "<target x,y,z>" <HH:MM> <out-dir> [label]
//! ```
//! `PROBE_BLOOM=50,100,200` picks the intensities (default `50,100,200`);
//! `PROBE_SKY=modern` uses the Modern sky (default Classic, no weather).
//! Owned bundles are only read; nothing is written but PNGs.
use renderer::{GraphicsOptions, OffscreenFrame};
use std::path::{Path, PathBuf};
use viewer::settings::{AtmosphereSettings, SkyStyle, WeatherEffects};
use viewer::title_scenery::{self, Scene, Weathering};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn difference(a: &OffscreenFrame, b: &OffscreenFrame) -> (f64, f64) {
    let (mut moved, mut sum) = (0usize, 0u64);
    for (p, q) in a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.pixels.as_chunks::<4>().0)
    {
        let d = (0..3).map(|i| p[i].abs_diff(q[i])).collect::<Vec<_>>();
        moved += usize::from(d.iter().any(|&d| d > 2));
        sum += d.iter().map(|&d| u64::from(d)).sum::<u64>();
    }
    let n = a.pixels.len() / 4;
    (100. * moved as f64 / n as f64, sum as f64 / (3 * n) as f64)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 6 {
        return Err("bloom_probe <bundle> <area> <eye> <target> <HH:MM> <out-dir> [label]".into());
    }
    let bundle = PathBuf::from(&args[0]);
    let area: u16 = args[1].parse().map_err(|_| "bad area")?;
    let row = format!(
        "{}\nprobe\t{}\t{}\t60\t{eye}\t{eye}\t{target}\t{target}\t55\t{area}\n",
        title_scenery::MAGIC,
        bundle
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("bundle name")?,
        args[4],
        eye = args[2],
        target = args[3],
    );
    let shot = title_scenery::parse(&row, bundle.parent().unwrap_or(Path::new(".")))?.remove(0);
    let out = PathBuf::from(&args[5]);
    let label = args.get(6).map_or("new", String::as_str);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let gpu = renderer::Headless::new().ok_or("no GPU adapter")?;
    let mut scene = Scene::upload(
        &gpu.device,
        &gpu.queue,
        FORMAT,
        title_scenery::prepare(0, &shot)?,
    )?;
    let sky = match std::env::var("PROBE_SKY").as_deref() {
        Ok("modern") => SkyStyle::Modern,
        _ => SkyStyle::Classic,
    };
    let mut render = |graphics: GraphicsOptions| {
        let mut frame = None;
        for i in 0..12 {
            frame = Some(scene.render_offscreen(
                &gpu.device,
                &gpu.queue,
                FORMAT,
                &shot,
                10. + i as f32 / 30.,
                (1280, 720),
                graphics,
                Weathering {
                    settings: AtmosphereSettings {
                        weather: WeatherEffects::Off,
                        sky,
                        ..AtmosphereSettings::default()
                    },
                    weather: None,
                    forced: None,
                },
                &[],
            )?);
        }
        Ok::<_, String>(frame.unwrap())
    };
    let off = render(GraphicsOptions::default())?;
    off.write_png(&out.join("off.png"))
        .map_err(|e| e.to_string())?;
    let list = std::env::var("PROBE_BLOOM").unwrap_or_else(|_| "50,100,200".into());
    for n in list.split(',') {
        let intensity: u16 = n.trim().parse().map_err(|_| "bad PROBE_BLOOM")?;
        let frame = render(GraphicsOptions {
            bloom: true,
            bloom_intensity: intensity,
            ..GraphicsOptions::default()
        })?;
        let name = format!("{label}-{intensity:03}.png");
        frame
            .write_png(&out.join(&name))
            .map_err(|e| e.to_string())?;
        let (moved, mean) = difference(&off, &frame);
        println!("{name}: {moved:.1}% of pixels moved >2/255, mean change {mean:.2}/255");
    }
    Ok(())
}
