//! Bake/check bounded private owned weather records; no source bytes in Git.
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let cache = match args.first().map(String::as_str) {
        Some("check") if args.len() == 2 => asset_cache::weather::read(Path::new(&args[1]))?,
        // re924: each area's weathers in the zone weather table's form
        // (`<area>\t<tags>`), and whether they agree with the engine's table.
        Some("census") if args.len() == 2 => {
            let cache = asset_cache::weather::read_lazy(Path::new(&args[1]))?;
            for (zone, tags) in asset_cache::weather::census(&cache) {
                println!("{zone}\t{}", tags.join(" "));
            }
            let disagree = asset_cache::weather::table_disagreements(
                &cache,
                world_core::zone_weather::TABLE,
                true,
            );
            for line in &disagree {
                println!("FAIL {line}");
            }
            if !disagree.is_empty() {
                return Err(format!(
                    "{} areas disagree with the engine's zone weather table",
                    disagree.len()
                ));
            }
            println!("PASS every area agrees with the engine's zone weather table");
            return Ok(());
        }
        // re731: the engine's lazy route; every area is read on demand.
        Some("check-lazy") if args.len() == 2 => {
            let start = std::time::Instant::now();
            let mut cache = asset_cache::weather::read_lazy(Path::new(&args[1]))?;
            println!("lazy index read in {:?}", start.elapsed());
            for area in cache.effect_areas() {
                cache.load_area(area, 1)?;
            }
            let mut waves = 0;
            for wave in cache
                .audio
                .folders
                .values()
                .flat_map(|f| f.values())
                .flat_map(|f| f.ambient.iter().map(|a| a.wave))
            {
                cache.wave_pcm(wave).ok_or("lazy wave unreadable")?;
                waves += 1;
            }
            println!(
                "PASS lazy weather cache: every area and {waves} ambient waves read and checked"
            );
            return Ok(());
        }
        // re734: one area's time records, decoded (world and actor groups,
        // background, sky rings): `lights <cache> <area> [tag]`.
        Some("lights") if args.len() >= 3 => {
            let cache = asset_cache::weather::read_lazy(Path::new(&args[1]))?;
            let area: u16 = args[2].parse().map_err(|_| "invalid area")?;
            let area = cache.areas.get(&area).ok_or("area absent")?;
            for (tag, records) in &area.folders {
                let name = String::from_utf8_lossy(tag);
                if args.get(3).is_some_and(|t| *t != name) {
                    continue;
                }
                for record in records {
                    let s = record.sample()?;
                    let c = |v: [f32; 3]| v.map(|x| (x * 255.).round() as u8);
                    println!(
                        "{name} {:02}:{:02} flags={:02x?}",
                        record.minute / 60,
                        record.minute % 60,
                        &record.raw[..4]
                    );
                    for (label, g) in ["actor", "world"].iter().zip(s.lights) {
                        println!(
                            "  {label}: A={:?} B={:?} dir={:?} amb={:?} fog={:?} near={} far={} s={}",
                            c(g.direct),
                            c(g.secondary),
                            g.direction,
                            c(g.ambient),
                            c(g.fog),
                            g.near,
                            g.far,
                            g.intensity
                        );
                    }
                    println!(
                        "  bg={:?} sky={} rings={:?} elev={:?}",
                        c(s.background),
                        s.sky_enabled,
                        s.sky_colors.map(c),
                        s.sky_elevations
                    );
                    println!("  raw4c..6c={:02x?}", &record.raw[0x4c..0x6c]);
                }
            }
            return Ok(());
        }
        // re738: run one folder's owner (programs included) from HH:MM for
        // N frames with the eye at the origin, printing each frame's draws
        // per generator (count, nearest/farthest offset from the eye, tint):
        // `strikes <cache> <area> <tag> <HH:MM> <frames>`.
        Some("strikes") if args.len() == 6 => {
            use asset_cache::weather::runtime::{Owners, Selection};
            let mut cache = asset_cache::weather::read_lazy(Path::new(&args[1]))?;
            let area: u16 = args[2].parse().map_err(|_| "invalid area")?;
            cache.load_area(area, 1)?;
            let tag: [u8; 4] = args[3].as_bytes().try_into().map_err(|_| "bad tag")?;
            let (h, m) = args[4].split_once(':').ok_or("bad HH:MM")?;
            let minute = h.parse::<f32>().map_err(|_| "bad hour")? * 60.
                + m.parse::<f32>().map_err(|_| "bad minute")?;
            let frames: u64 = args[5].parse().map_err(|_| "bad frames")?;
            let effects = cache
                .effects
                .get(&area)
                .and_then(|f| f.get(&tag))
                .ok_or("folder absent")?;
            let audio = cache
                .audio
                .folders
                .get(&area)
                .and_then(|f| f.get(&tag))
                .cloned()
                .map(std::sync::Arc::new);
            let names: Vec<String> = effects
                .particles
                .generators()
                .iter()
                .map(|g| String::from_utf8_lossy(&g.name()).into_owned())
                .collect();
            for program in audio.iter().flat_map(|a| &a.programs) {
                let ops: Vec<String> = program
                    .commands
                    .iter()
                    .map(|c| match c.op {
                        asset_cache::weather::audio::Op::Launch(g) => {
                            format!("launch G{g} {}", names[g as usize])
                        }
                        op => format!("{op:?}"),
                    })
                    .collect();
                println!(
                    "program {}{}: {}",
                    String::from_utf8_lossy(&program.name),
                    if program.auto { "*" } else { "" },
                    ops.join("; ")
                );
            }
            let camera = asset_cache::original_emote_particle::weather::Camera {
                view: glam::Mat4::IDENTITY,
                distance: 100.,
            };
            let selection = Selection {
                area,
                tag,
                source: effects.source,
            };
            let mut owners = Owners::default();
            for tick in 1..=frames {
                // 25 clock units a frame (5,184,000 a day).
                let phase = (minute * 3600. + 25. * tick as f32) / 5_184_000.;
                owners.select_with_audio(
                    selection,
                    Some(effects),
                    audio.clone(),
                    tick,
                    0,
                    camera,
                    None,
                    phase.fract(),
                )?;
                for event in owners.drain_audio() {
                    println!("t{tick} audio {event:?}");
                }
                let mut per: std::collections::BTreeMap<usize, (usize, f32, f32, [f32; 4], f32)> =
                    Default::default();
                for frame in owners.frames(camera)? {
                    for d in &frame.draws {
                        let r = d.matrix.w_axis.truncate().length();
                        let e = per
                            .entry(d.generator)
                            .or_insert((0, f32::MAX, 0., d.tint, 0.));
                        e.0 += 1;
                        e.1 = e.1.min(r);
                        e.2 = e.2.max(r);
                        e.4 = e.4.max(d.matrix.x_axis.truncate().length());
                    }
                }
                let line: Vec<String> = per
                    .iter()
                    .filter(|(g, _)| std::env::var_os("STRIKES_ALL").is_some() || **g >= 5)
                    .map(|(g, (n, lo, hi, tint, s))| {
                        format!(
                            "{}x{n} r={lo:.0}..{hi:.0} s={s:.2} tint={:.2?}",
                            names[*g], tint
                        )
                    })
                    .collect();
                if !line.is_empty() {
                    println!("t{tick} {}", line.join(" | "));
                }
            }
            return Ok(());
        }
        // re734: one area folder's cached generators and visuals (Debug
        // form): `gens <cache> <area> <tag> [name]`.
        Some("gens") if args.len() >= 4 => {
            let mut cache = asset_cache::weather::read_lazy(Path::new(&args[1]))?;
            let area: u16 = args[2].parse().map_err(|_| "invalid area")?;
            cache.load_area(area, 1)?;
            let tag: [u8; 4] = args[3].as_bytes().try_into().map_err(|_| "bad tag")?;
            let effects = cache
                .effects
                .get(&area)
                .and_then(|f| f.get(&tag))
                .ok_or("folder absent")?;
            println!("direct {:?}", effects.direct);
            for (i, g) in effects.particles.generators().iter().enumerate() {
                let text = format!("{g:?}");
                if args
                    .get(4)
                    .is_some_and(|n| !text.contains(&format!("{:?}", n.as_bytes())))
                {
                    continue;
                }
                println!("G{i} {text}");
            }
            for (i, v) in effects.particles.visuals().iter().enumerate() {
                let layer = v.layer();
                let alpha = |img: &engine::surface::RgbaImage| {
                    let a: Vec<u8> = img.pixels.chunks(4).map(|p| p[3]).collect();
                    let rgb: Vec<u8> = img
                        .pixels
                        .chunks(4)
                        .map(|p| p[0].max(p[1]).max(p[2]))
                        .collect();
                    (
                        a.iter().min().copied(),
                        a.iter().max().copied(),
                        rgb.iter().min().copied(),
                        rgb.iter().max().copied(),
                    )
                };
                let colours: std::collections::BTreeSet<[u8; 3]> = layer
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| v.color.map(|c| (c * 255.).round() as u8))
                    .collect();
                let opacity = layer
                    .opacity
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), o| (lo.min(*o), hi.max(*o)));
                println!(
                    "V{i} {:?} {:?} verts={} images={:?} vcol={} opacity={opacity:?} blend={:?} fog={} sections={}",
                    String::from_utf8_lossy(&v.name()),
                    v.kind(),
                    layer.mesh.vertices.len(),
                    layer
                        .surface
                        .images
                        .iter()
                        .map(|img| (img.width, img.height, alpha(img)))
                        .collect::<Vec<_>>(),
                    colours.len(),
                    layer.blend,
                    layer.fog,
                    v.mmb_sections().len()
                );
                if std::env::var_os("GENS_UV").is_some() {
                    let uv: Vec<_> = layer
                        .surface
                        .vertices
                        .iter()
                        .take(12)
                        .map(|v| (v.uv, v.layer))
                        .collect();
                    let pos: Vec<_> = layer
                        .mesh
                        .vertices
                        .iter()
                        .take(6)
                        .map(|v| v.position)
                        .collect();
                    println!("   uv {uv:?}\n   pos {pos:?}");
                }
            }
            for d in &effects.diagnostics {
                println!("GAP {d}");
            }
            return Ok(());
        }
        Some("bake") if args.len() > 3 => {
            let root = Path::new(&args[1])
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let out = Path::new(&args[2]);
            let parent = out
                .parent()
                .ok_or("weather output parent absent")?
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if asset_cache::local_path::in_source_tree(&parent) || parent.starts_with(&root) {
                return Err(
                    "weather cache must be outside repository and owned installation".into(),
                );
            }
            let zones: Vec<u16> = args[3..]
                .iter()
                .map(|z| z.parse().map_err(|_| "invalid weather zone"))
                .collect::<Result<_, _>>()?;
            let cache = asset_cache::weather::bake(&root, &zones)?;
            // re924: the scheduler picks an area's weathers from the engine's
            // table and lights only those the cache holds, so a baked area
            // must hold exactly its table row's weathers.
            let disagree = asset_cache::weather::table_disagreements(
                &cache,
                world_core::zone_weather::TABLE,
                false,
            );
            // An install whose areas hold other weathers (a later client)
            // still bakes: the game lights the table's weathers the cache
            // holds and the area's baseline for the rest. Each such area is
            // a compat row.
            for line in &disagree {
                eprintln!("DIFFERS {line}");
                let (area, detail) = line.split_once(": ").unwrap_or((line, ""));
                eprintln!(
                    "{}",
                    formats::client_profile::compat_line(
                        "weather",
                        area,
                        formats::client_profile::CompatStatus::Degraded,
                        &format!("{detail}; the game shows only the weathers both hold"),
                    )
                );
            }
            asset_cache::weather::write(out, &cache)?;
            asset_cache::weather::read(out)?
        }
        _ => return Err("weather bake <owned-root> <NEW-cache> <zone...> | check <cache>".into()),
    };
    for (zone, area) in &cache.areas {
        println!(
            "area {zone}: {} weather folders, {} time records",
            area.folders.len(),
            area.folders.values().map(Vec::len).sum::<usize>()
        );
        if let Some(folders) = cache.effects.get(zone) {
            for (tag, effects) in folders {
                println!(
                    "  {}: {} direct generators, {} visuals, {} diagnostics",
                    String::from_utf8_lossy(tag),
                    effects.direct.len(),
                    effects.particles.visuals().len(),
                    effects.diagnostics.len()
                );
                if let Err(error) =
                    asset_cache::original_emote_particle::weather::WeatherSimulation::new(
                        std::sync::Arc::new(effects.particles.clone()),
                        &effects.direct,
                        1,
                    )
                {
                    println!("  SIMFAIL {}: {error}", String::from_utf8_lossy(tag));
                }
                for diagnostic in &effects.diagnostics {
                    println!("  GAP {}: {diagnostic}", String::from_utf8_lossy(tag));
                }
            }
        }
    }
    // re731: weather sounds and programs.
    for (zone, folders) in &cache.audio.folders {
        for (tag, f) in folders {
            let labels: Vec<_> = f
                .ambient
                .iter()
                .map(|a| {
                    format!(
                        "{}{}={}",
                        if a.indoor { "indo/" } else { "" },
                        String::from_utf8_lossy(&a.label),
                        a.wave
                    )
                })
                .collect();
            let programs: Vec<_> = f
                .programs
                .iter()
                .map(|p| {
                    format!(
                        "{}{}({})",
                        String::from_utf8_lossy(&p.name),
                        if p.auto { "*" } else { "" },
                        p.commands.len()
                    )
                })
                .collect();
            println!(
                "audio area {zone} {}: ambient [{}] programs [{}]",
                String::from_utf8_lossy(tag),
                labels.join(" "),
                programs.join(" ")
            );
        }
    }
    println!(
        "weather waves: {} ({} bytes)",
        cache.audio.waves.len(),
        cache.audio.waves.values().map(Vec::len).sum::<usize>()
    );
    // Light intensity census (record floats 0x24 actor / 0x44 world).
    let mut range = [[f32::INFINITY, f32::NEG_INFINITY]; 2];
    for record in cache
        .areas
        .values()
        .flat_map(|a| a.folders.values().flatten())
    {
        let Ok(sample) = record.sample() else {
            continue;
        };
        for (group, light) in range.iter_mut().zip(sample.lights) {
            group[0] = group[0].min(light.intensity);
            group[1] = group[1].max(light.intensity);
        }
    }
    println!(
        "light intensity range: actor {:?}, world {:?}",
        range[0], range[1]
    );
    println!("PASS owned-weather cache: {} areas; records and scoped direct-generator graphs; unsupported paths remain explicit diagnostics", cache.areas.len());
    Ok(())
}
