//! Private, read-only drawn-floor audit (re739): for each catalog area, is
//! every walkable collision floor drawn?
//!
//! `zone_holes <catalog .areas | bundle.bin[:ordinal]>... --out <NEW dir>
//! [--subareas <event.subareas>] [--step <m>] [--only <name>[,<name>]]`
//!
//! A lattice (`--step`, default 1 m) is laid over every walkable collision
//! triangle (normal y >= 0.65, the controller's rule). Each sample casts a
//! vertical ray through the drawn zone mesh (the bundle's visual mesh, its
//! water layers, and the sub-area models the zone's boxes and stand-ins name,
//! as the client draws one loaded: re710/re718). A sample is
//! - `ok`: an up-facing (front from above under the renderer's back-face
//!   culling) drawn surface within 0.5 m whose texel survives the alpha test;
//! - `culled`: drawn surfaces within 0.5 m all face down (wound away);
//! - `cutout`: up-facing within 0.5 m, but every one discards its texel;
//! - `water`: only a water layer, up to 1 m over or 40 m under the floor;
//! - `hole`: no drawn surface within 0.5 m (`void` when none within 3 m).
//!
//! Connected patches of non-ok samples are listed, and a top-down image per
//! area shows the worst class of each column over the drawn coverage.
//! Geometry only: fog, sky and depth are not modelled. No asset bytes are
//! written; the images are coverage diagrams.
use asset_cache::bundle::ExplorationBundle;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt::Write as _,
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "support/drawn_floor.rs"]
mod drawn_floor;
use drawn_floor::*;

const COLORS: [[u8; 3]; 6] = [
    [96, 150, 96],
    [60, 140, 220],
    [235, 200, 40],
    [220, 40, 220],
    [235, 40, 40],
    [255, 140, 0],
];

fn image(
    path: &Path,
    samples: &[Sample],
    drawn: &Drawn,
    step: f32,
    bounds: ([i32; 2], [i32; 2]),
) -> Result<(), String> {
    let ([i0, j0], [i1, j1]) = bounds;
    // Keep an image at most 2048 px on a side: one pixel per `scale` samples.
    let span = (i1 - i0 + 1).max(j1 - j0 + 1);
    let scale = (span as f32 / 2048.).ceil().max(1.) as i32;
    let w = ((i1 - i0) / scale + 1) as u32;
    let h = ((j1 - j0) / scale + 1) as u32;
    let mut px = vec![[16u8, 18, 24]; (w * h) as usize];
    let at = |i: i32, j: i32| -> Option<usize> {
        let x = (i - i0) / scale;
        // +Z north at the top.
        let y = (j1 - j) / scale;
        (x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h)
            .then(|| (y as u32 * w + x as u32) as usize)
    };
    // Drawn coverage (any drawn triangle over the pixel): grey.
    let pstep = step * scale as f32;
    for t in &drawn.tris {
        let (x0, x1) = minmax(t.p.map(|v| v[0]));
        let (z0, z1) = minmax(t.p.map(|v| v[2]));
        let (a, b) = ((x0 / pstep).ceil() as i32, (x1 / pstep).floor() as i32);
        let (c, d) = ((z0 / pstep).ceil() as i32, (z1 / pstep).floor() as i32);
        for pi in a..=b {
            for pj in c..=d {
                let (x, z) = (pi as f32 * pstep, pj as f32 * pstep);
                if bary(t.p[0], t.p[1], t.p[2], x, z).is_some() {
                    if let Some(k) = at(pi * scale, pj * scale) {
                        if px[k] == [16, 18, 24] {
                            px[k] = if t.water { [40, 70, 110] } else { [70, 70, 76] };
                        }
                    }
                }
            }
        }
    }
    // Reachable floor outranks unreachable floor; unreachable faults dimmed.
    let mut worst: HashMap<usize, (bool, Class)> = HashMap::new();
    for s in samples {
        if let Some(k) = at(s.i, s.j) {
            let v = (s.reach && s.class != Class::Ok, s.class);
            let e = worst.entry(k).or_insert(v);
            *e = (*e).max(v);
        }
    }
    for (k, (reach, c)) in worst {
        px[k] = COLORS[c as usize];
        if !reach && c != Class::Ok {
            px[k] = px[k].map(|v| v / 2 + 20);
        }
    }
    let frame = renderer::offscreen::OffscreenFrame {
        width: w,
        height: h,
        bytes_per_row: w * 4,
        pixels: px.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
    };
    std::fs::write(path, frame.png_bytes()).map_err(|e| e.to_string())
}

struct Target {
    name: String,
    bundle: PathBuf,
    ordinal: Option<u16>,
    seeds: Vec<[f32; 3]>,
}

fn catalog(path: &Path) -> Result<Vec<Target>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 3 {
            continue;
        }
        let definition = (cols[2] != "-")
            .then(|| asset_cache::area::read(&dir.join(cols[2])))
            .transpose()?;
        let ordinal = definition.as_ref().map(|d| d.binding().area_ordinal);
        let seeds = definition.as_ref().map_or(Vec::new(), |d| {
            d.spawn()
                .into_iter()
                .chain(d.actors().iter().map(|a| a.home))
                .map(|v| v.to_array())
                .collect()
        });
        out.push(Target {
            name: cols[0].to_owned(),
            bundle: dir.join(cols[1]),
            ordinal,
            seeds,
        });
    }
    Ok(out)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut inputs, mut out, mut subareas, mut step, mut only) =
        (Vec::new(), None, None, 1.0f32, None::<BTreeSet<String>>);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            "--subareas" => subareas = args.next().map(PathBuf::from),
            "--step" => step = args.next().ok_or("--step")?.parse().map_err(|_| "--step")?,
            "--only" => {
                only = Some(
                    args.next()
                        .ok_or("--only")?
                        .split(',')
                        .map(str::to_owned)
                        .collect(),
                )
            }
            _ => inputs.push(a),
        }
    }
    let out = out.ok_or("--out <NEW dir>")?;
    if out.exists() {
        return Err("output directory exists; never overwrite an audit".into());
    }
    std::fs::create_dir_all(out.join("maps")).map_err(|e| e.to_string())?;
    let subareas = subareas
        .map(|p| asset_cache::event_subareas::SubAreaCache::open(&p))
        .transpose()?;
    let mut targets = Vec::new();
    for input in &inputs {
        if input.ends_with(".areas") {
            targets.extend(catalog(Path::new(input))?);
        } else {
            let (path, ordinal) = match input.rsplit_once(':') {
                Some((p, o)) if o.parse::<u16>().is_ok() => (p, o.parse().ok()),
                _ => (input.as_str(), None),
            };
            let bundle = PathBuf::from(path);
            let name = bundle.file_stem().unwrap().to_string_lossy().into_owned();
            // A stage bundle's area file sits beside it.
            let seeds = asset_cache::area::read(&bundle.with_extension("area"))
                .map(|d| {
                    d.spawn()
                        .into_iter()
                        .chain(d.actors().iter().map(|a| a.home))
                        .map(|v| v.to_array())
                        .collect()
                })
                .unwrap_or_default();
            targets.push(Target {
                name,
                bundle,
                ordinal,
                seeds,
            });
        }
    }
    // One audit per bundle file (several catalog rows can share one).
    let mut seen = HashSet::new();
    targets.retain(|t| seen.insert(t.bundle.clone()));
    if let Some(only) = &only {
        targets.retain(|t| {
            only.contains(&t.name)
                || only.contains(&t.bundle.file_name().unwrap().to_string_lossy().into_owned())
        });
    }
    let mut summary = String::from(
        "area\tbundle\tordinal\tsub-areas\tsamples\tok\twater\tcutout\tculled\thole\tvoid\tpatches>=4\tlargest\tseeds\treachable\tr_ok\tr_water\tr_cutout\tr_culled\tr_hole\tr_void\tr_patches>=4\tr_largest\n",
    );
    let mut list = String::from(
        "area\tbundle\tclass\treach\tm2\tx\ty\tz\tmin_x\tmin_z\tmax_x\tmax_z\tat_x\tat_y\tat_z\n",
    );
    for t in &targets {
        let started = std::time::Instant::now();
        let bundle = ExplorationBundle::read(&t.bundle)?;
        let mut drawn = Drawn::new();
        if let Some((mesh, surface)) = &bundle.visual {
            drawn.add(mesh, Some(surface), false);
        }
        // re742: subtractive and darkening layers only darken what is behind
        // them; they draw no surface of their own and do not count.
        for layer in bundle.water.iter().filter(|l| {
            !matches!(
                l.blend,
                engine::water::WaterBlend::Subtractive | engine::water::WaterBlend::Darken
            )
        }) {
            drawn.add(&layer.mesh, None, true);
        }
        let mut loaded = BTreeSet::new();
        if let (Some(cache), Some(zone)) = (&subareas, t.ordinal) {
            let mut named: BTreeSet<u16> = cache
                .lookup(zone)
                .map(|l| l.boxes.iter().map(|b| b.area).filter(|a| *a != 0).collect())
                .unwrap_or_default();
            named.extend(
                cache
                    .stand_ins
                    .iter()
                    .filter(|s| s.zone == zone)
                    .map(|s| s.area),
            );
            for area in named {
                if let Some(model) = cache.model(area)? {
                    drawn.add(&model.mesh, Some(&model.surface), false);
                    loaded.insert(area);
                }
            }
        }
        // re742: every drawn surface over `FFXI_HOLES_PROBE=x,z`.
        if let Some(probe) = std::env::var_os("FFXI_HOLES_PROBE") {
            let probe = probe.to_string_lossy().into_owned();
            if let Some((x, z)) = probe.split_once(',') {
                let (x, z): (f32, f32) = (x.parse().unwrap_or(0.), z.parse().unwrap_or(0.));
                let mut hits = Vec::new();
                drawn.hits(x, z, &mut hits);
                for (h, id, w) in &hits {
                    let tri = &drawn.tris[*id as usize];
                    let texel = tri.surface.map(|(s, c)| {
                        let v = &drawn.surfaces[s].vertices[c[0] as usize];
                        let image = drawn.surfaces[s].images.get(v.layer as usize);
                        (v.layer, v.alpha_cutoff, image.map(|i| (i.width, i.height)))
                    });
                    eprintln!(
                        "probe ({x}, {z}): h {h:.3} up {} water {} kept {} (layer, cutoff, image) {texel:?}",
                        tri.up,
                        tri.water,
                        drawn.kept(*id, *w)
                    );
                }
            }
        }
        let mut samples = walkable_samples(&bundle.terrain, step);
        let mut hits = Vec::new();
        let mut counts = [0usize; 6];
        let mut reached = [0usize; 6];
        // re742: the flood steps only where a body passes (collision
        // segment at `BODY` over the floor), so sealed floors stay unreached.
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let reachable = reach_through(&mut samples, &t.seeds, step, &|a, b| {
            let lift = glam::Vec3::Y * BODY;
            collision
                .segment_hit(glam::Vec3::from(a) + lift, glam::Vec3::from(b) + lift)
                .is_none()
        });
        for s in &mut samples {
            s.class = classify(&drawn, s.i as f32 * step, s.j as f32 * step, s.y, &mut hits);
            counts[s.class as usize] += 1;
            if s.reach {
                reached[s.class as usize] += 1;
            }
        }
        let found = patches(&samples, step);
        let area_m2 = step * step;
        let big: Vec<&Patch> = found
            .iter()
            .filter(|p| p.cells as f32 * area_m2 >= 4.)
            .collect();
        let name = t.bundle.file_name().unwrap().to_string_lossy().into_owned();
        for p in &big {
            let c = p.sum.map(|v| v / p.cells as f64);
            writeln!(
                list,
                "{}\t{name}\t{}\t{}\t{:.0}\t{:.1}\t{:.1}\t{:.1}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.1}\t{:.2}\t{:.1}",
                t.name,
                NAMES[p.class as usize],
                if p.reach { "reach" } else { "-" },
                p.cells as f32 * area_m2,
                c[0],
                c[1],
                c[2],
                p.min[0],
                p.min[1],
                p.max[0],
                p.max[1],
                p.at[0],
                p.at[1],
                p.at[2]
            )
            .unwrap();
        }
        let largest = big.first().map_or("-".into(), |p| {
            let c = p.sum.map(|v| v / p.cells as f64);
            format!(
                "{} {:.0}m2 ({:.0},{:.0},{:.0})",
                NAMES[p.class as usize],
                p.cells as f32 * area_m2,
                c[0],
                c[1],
                c[2]
            )
        });
        let rbig: Vec<&&Patch> = big.iter().filter(|p| p.reach).collect();
        let rlargest = rbig.first().map_or("-".into(), |p| {
            let c = p.sum.map(|v| v / p.cells as f64);
            format!(
                "{} {:.0}m2 ({:.0},{:.0},{:.0})",
                NAMES[p.class as usize],
                p.cells as f32 * area_m2,
                c[0],
                c[1],
                c[2]
            )
        });
        writeln!(
            summary,
            "{}\t{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{largest}\t{}\t{reachable}\t{}\t{}\t{rlargest}",
            t.name,
            t.ordinal.map_or("-".into(), |o| o.to_string()),
            loaded.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(","),
            samples.len(),
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            counts[4],
            counts[5],
            big.len(),
            t.seeds.len(),
            reached.map(|c| c.to_string()).join("\t"),
            rbig.len()
        )
        .unwrap();
        if !samples.is_empty() {
            let i = samples.iter().map(|s| s.i);
            let j = samples.iter().map(|s| s.j);
            let bounds = (
                [i.clone().min().unwrap(), j.clone().min().unwrap()],
                [i.max().unwrap(), j.max().unwrap()],
            );
            image(
                &out.join("maps")
                    .join(format!("{}.png", name.trim_end_matches(".bin"))),
                &samples,
                &drawn,
                step,
                bounds,
            )?;
        }
        eprintln!(
            "{name}: water layers {} ({} triangles), sky {}",
            bundle.water.len(),
            bundle
                .water
                .iter()
                .map(|w| w.mesh.indices.len() / 3)
                .sum::<usize>(),
            bundle.sky.is_some()
        );
        eprintln!(
            "{name}: {} samples, ok {} culled {} cutout {} hole {} void {} water {}, {} patches >= 4 m2, {:.1}s",
            samples.len(),
            counts[0],
            counts[3],
            counts[2],
            counts[4],
            counts[5],
            counts[1],
            big.len(),
            started.elapsed().as_secs_f32()
        );
    }
    std::fs::write(out.join("summary.tsv"), summary).map_err(|e| e.to_string())?;
    std::fs::write(out.join("patches.tsv"), list).map_err(|e| e.to_string())?;
    Ok(())
}
