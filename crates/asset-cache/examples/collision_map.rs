//! Private, read-only probe (re744): a top-down map of a bundle's collision
//! against its drawn mesh over a square.
//!
//! `collision_map <bundle.bin> <x0> <z0> <x1> <z1> <cell> <out.ppm> [<y0> <y1>]`
//!
//! Each cell: grey by the highest walkable collision floor (darker lower);
//! red where a steep collision triangle crosses the cell; blue where a
//! steep drawn triangle crosses it and no steep collision does (a drawn
//! wall without collision); black where there is no floor. With `<y0>
//! <y1>` only triangles reaching into that height band count.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::io::Write;

fn triangles(mesh: &engine::mesh::MeshData) -> Vec<[Vec3; 3]> {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| Vec3::from_array(mesh.vertices[i as usize].position)))
        .collect()
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(&a[0]))?;
    let f = |i: usize| a[i].parse::<f32>().map_err(|_| "number");
    let (x0, z0, x1, z1, cell) = (f(1)?, f(2)?, f(3)?, f(4)?, f(5)?);
    let band = if a.len() > 8 {
        Some((f(7)?, f(8)?))
    } else {
        None
    };
    let w = ((x1 - x0) / cell).ceil() as usize;
    let h = ((z1 - z0) / cell).ceil() as usize;
    let mut floor = vec![f32::NEG_INFINITY; w * h];
    let mut wall = vec![false; w * h];
    let mut drawn = vec![false; w * h];
    let in_band = |t: &[Vec3; 3]| {
        band.is_none_or(|(lo, hi)| {
            let a = t.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let b = t.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            b >= lo && a <= hi
        })
    };
    let mark = |t: &[Vec3; 3], out: &mut Vec<bool>| {
        // Rasterise the triangle's footprint by sampling its edges densely.
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let n = ((p.xz() - q.xz()).length() / (cell * 0.25)).ceil().max(1.) as usize;
            for s in 0..=n {
                let r: Vec2 = p.xz().lerp(q.xz(), s as f32 / n as f32);
                let (i, j) = (((r.x - x0) / cell).floor(), ((r.y - z0) / cell).floor());
                if i >= 0. && j >= 0. && (i as usize) < w && (j as usize) < h {
                    out[j as usize * w + i as usize] = true;
                }
            }
        }
    };
    let coll = triangles(&bundle.terrain);
    for t in &coll {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        if n.y.abs() < 0.65 && in_band(t) {
            mark(t, &mut wall);
        }
    }
    if let Some((visual, _)) = &bundle.visual {
        for t in triangles(visual) {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            if n.y.abs() < 0.3 && in_band(&t) {
                mark(&t, &mut drawn);
            }
        }
    }
    let world =
        world_core::collision::CollisionWorld::new(coll.iter().map(|t| t.map(|p| p.to_array())));
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for j in 0..h {
        for i in 0..w {
            let p = Vec2::new(x0 + (i as f32 + 0.5) * cell, z0 + (j as f32 + 0.5) * cell);
            let top = band.map_or(1000., |b| b.1);
            if let Some(g) = world.ground(p, top) {
                floor[j * w + i] = g.height;
                lo = lo.min(g.height);
                hi = hi.max(g.height);
            }
        }
    }
    let mut out = std::fs::File::create(&a[6]).map_err(|e| e.to_string())?;
    write!(out, "P6\n{w} {h}\n255\n").map_err(|e| e.to_string())?;
    let mut px = Vec::with_capacity(w * h * 3);
    // Rows from +z at the top.
    for j in (0..h).rev() {
        for i in 0..w {
            let k = j * w + i;
            let c = if wall[k] {
                [220, 40, 40]
            } else if drawn[k] {
                [40, 80, 230]
            } else if floor[k].is_finite() {
                let g = (60. + 180. * (floor[k] - lo) / (hi - lo).max(0.01)) as u8;
                [g, g, g]
            } else {
                [0, 0, 0]
            };
            px.extend(c);
        }
    }
    out.write_all(&px).map_err(|e| e.to_string())?;
    println!("{w}x{h} floors {lo:.2}..{hi:.2}");
    Ok(())
}
