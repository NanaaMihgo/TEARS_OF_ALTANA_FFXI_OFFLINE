//! Private, read-only probe (re742): seams in a bundle's water layers.
//!
//! `water_seams <bundle.bin>...`
//!
//! Per layer: triangles, distinct vertex positions, positions within 1 cm of
//! another without being equal (cracks), vertices lying inside another
//! triangle's edge (T-junctions), open edges (used by one triangle), and the
//! layer's height range, tint and blend. Nothing is written.
use asset_cache::bundle::ExplorationBundle;
use std::collections::HashMap;

#[allow(dead_code)]
#[path = "support/water_seams.rs"]
mod water_seams;

fn main() -> Result<(), String> {
    for path in std::env::args().skip(1) {
        let bundle = ExplorationBundle::read(std::path::Path::new(&path))?;
        println!("{path}: {} layers", bundle.water.len());
        // re923: the static world effects too (a water program drawn as one
        // would be drawn twice if also baked as a layer).
        for (k, e) in bundle.world_effects.iter().enumerate() {
            let b = e.mesh.bounds();
            println!(
                "  effect {k}: {} tris, y {:?}, xz {:?}, blend {:?}",
                e.mesh.indices.len() / 3,
                b.map(|b| (b.min[1], b.max[1])),
                b.map(|b| ([b.min[0], b.min[2]], [b.max[0], b.max[2]])),
                e.blend
            );
        }
        for (k, layer) in bundle.water.iter().enumerate() {
            let m = &layer.mesh;
            let report = water_seams::survey(m);
            let mut edges: HashMap<([u32; 3], [u32; 3]), usize> = HashMap::new();
            let key = |p: [f32; 3]| p.map(f32::to_bits);
            for t in m.indices.as_chunks::<3>().0 {
                for e in 0..3 {
                    let (a, b) = (
                        key(m.vertices[t[e] as usize].position),
                        key(m.vertices[t[(e + 1) % 3] as usize].position),
                    );
                    *edges
                        .entry(if a < b { (a, b) } else { (b, a) })
                        .or_default() += 1;
                }
            }
            let open = edges.values().filter(|c| **c == 1).count();
            let b = m.bounds();
            println!(
                "  layer {k}: {} tris, {} positions, cracks {}, t-junctions {}, open edges {open}, y {:?}, xz {:?}, tint {:?}, blend {:?}",
                m.indices.len() / 3,
                report.positions,
                report.cracks,
                report.t_junctions,
                b.map(|b| (b.min[1], b.max[1])),
                b.map(|b| ([b.min[0], b.min[2]], [b.max[0], b.max[2]])),
                layer.tint,
                layer.blend
            );
            // Image border texels against the interior (mean RGBA), and the
            // UV span of the layer.
            for (n, image) in layer.surface.images.iter().enumerate() {
                let (w, h) = (image.width as usize, image.height as usize);
                let mut border = [0f64; 4];
                let mut inner = [0f64; 4];
                let (mut nb, mut ni) = (0f64, 0f64);
                for y in 0..h {
                    for x in 0..w {
                        let px = &image.pixels[(y * w + x) * 4..(y * w + x) * 4 + 4];
                        let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                        let (acc, count) = if edge {
                            (&mut border, &mut nb)
                        } else {
                            (&mut inner, &mut ni)
                        };
                        for c in 0..4 {
                            acc[c] += f64::from(px[c]);
                        }
                        *count += 1.;
                    }
                }
                println!(
                    "    image {n}: {w}x{h} border mean {:?} interior mean {:?}",
                    border.map(|v| (v / nb.max(1.)).round()),
                    inner.map(|v| (v / ni.max(1.)).round())
                );
            }
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for v in &layer.surface.vertices {
                for i in 0..2 {
                    lo[i] = lo[i].min(v.uv[i]);
                    hi[i] = hi[i].max(v.uv[i]);
                }
            }
            let first: Vec<[f32; 2]> = layer
                .surface
                .vertices
                .iter()
                .take(6)
                .map(|v| v.uv)
                .collect();
            let opacity = layer
                .opacity
                .iter()
                .fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            println!("    uv {lo:?}..{hi:?}, first {first:?}, opacity {opacity:?}");
        }
    }
    Ok(())
}
