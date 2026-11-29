//! Private, read-only probe (re923): a bundle's visual images and the
//! triangles that draw each one.
//!
//! `visual_layers <bundle.bin> [<older bundle.bin>]`
//!
//! Per image layer: size, alpha range and the share of texels under the
//! cutout threshold (0.25), the mean colour of the opaque and of the
//! transparent texels, and the triangles drawing it by material (opaque,
//! cutout, blended) with their height and x/z ranges. With an older bundle,
//! layers whose pixels it does not hold are marked `new`, with an alpha
//! histogram. The layers `zone::rare_cutout_layers` names are listed. `--dump <layer> <out.rgba>` after the older
//! bundle writes that image's raw pixels (scratch only). Nothing else is
//! written.
use asset_cache::bundle::ExplorationBundle;
use engine::surface::AlphaMode;
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(args.first().ok_or("bundle")?))?;
    let older = match args.get(1) {
        Some(p) => Some(ExplorationBundle::read(std::path::Path::new(p))?),
        None => None,
    };
    let (mesh, surface) = bundle.visual.as_ref().ok_or("no visual")?;
    // `--dump <layer> <out.rgba>` (scratch only): that image's raw pixels.
    if let (Some("--dump"), Some(k), Some(out)) = (
        args.get(2).map(String::as_str),
        args.get(3).and_then(|k| k.parse::<usize>().ok()),
        args.get(4),
    ) {
        let image = surface.images.get(k).ok_or("layer")?;
        std::fs::write(out, &image.pixels).map_err(|e| e.to_string())?;
        println!("dumped {}x{}", image.width, image.height);
    }
    // re923: the layers whose cutout the zone conversion now drops.
    println!(
        "rare cutout layers: {:?}",
        asset_cache::zone::rare_cutout_layers(mesh, surface)
    );
    // layer -> material -> (triangles, min, max)
    type Use = (usize, [f32; 3], [f32; 3]);
    let mut uses: BTreeMap<u32, BTreeMap<String, Use>> = BTreeMap::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let s = &surface.vertices[t[0] as usize];
        let kind = match (s.alpha_mode, s.alpha_cutoff > 0.) {
            (AlphaMode::BLEND, _) => "blend",
            (_, true) => "cutout",
            _ => "opaque",
        };
        let e = uses
            .entry(s.layer)
            .or_default()
            .entry(kind.to_owned())
            .or_insert((0, [f32::MAX; 3], [f32::MIN; 3]));
        e.0 += 1;
        for i in t {
            let p = mesh.vertices[*i as usize].position;
            e.1 = [0, 1, 2].map(|k| e.1[k].min(p[k]));
            e.2 = [0, 1, 2].map(|k| e.2[k].max(p[k]));
        }
    }
    for (k, image) in surface.images.iter().enumerate() {
        let new = older.as_ref().is_some_and(|o| {
            !o.visual
                .as_ref()
                .is_some_and(|(_, s)| s.images.iter().any(|i| i == image))
        });
        let px = image.pixels.as_chunks::<4>().0;
        let (mut lo, mut hi) = (255u8, 0u8);
        let (mut clear, mut sum_o, mut sum_c, mut n_o) = (0usize, [0f64; 3], [0f64; 3], 0usize);
        for p in px {
            lo = lo.min(p[3]);
            hi = hi.max(p[3]);
            let acc = if p[3] < 64 {
                clear += 1;
                &mut sum_c
            } else {
                n_o += 1;
                &mut sum_o
            };
            for c in 0..3 {
                acc[c] += f64::from(p[c]);
            }
        }
        let mean = |s: [f64; 3], n: usize| s.map(|v| (v / n.max(1) as f64).round());
        println!(
            "image {k}{}: {}x{} alpha {lo}..{hi}, under-cutoff {:.2}, opaque mean {:?}, clear mean {:?}",
            if new { " new" } else { "" },
            image.width,
            image.height,
            clear as f64 / px.len().max(1) as f64,
            mean(sum_o, n_o),
            mean(sum_c, clear)
        );
        if new {
            let mut buckets = [0usize; 16];
            for p in px {
                buckets[usize::from(p[3] / 16)] += 1;
            }
            let mut low = [0usize; 16];
            for p in px.iter().filter(|p| p[3] < 16) {
                low[usize::from(p[3])] += 1;
            }
            println!("    alpha by 16s: {buckets:?}; 0..15 each: {low:?}");
        }
        for (kind, (n, lo, hi)) in uses.get(&(k as u32)).into_iter().flatten() {
            println!(
                "    {kind}: {n} triangles, y {:.1}..{:.1}, x {:.0}..{:.0}, z {:.0}..{:.0}",
                lo[1], hi[1], lo[0], hi[0], lo[2], hi[2]
            );
        }
    }
    Ok(())
}
