//! Private, read-only probe (re923): where a walk can test fishing in a
//! bundle: a walkable spot on open ground (the 5 x 5 m around it walkable
//! at its height) at its water's edge (dry, water within 3 m
//! horizontally and 0.3-6 m below the feet) and one away from all water
//! (no water within six 8 m cells, over 40 m), on the collision lattice.
//!
//! `fishing_spots <bundle.bin>... [--near x,z]`
//!
//! Prints `edge x,z,y` and `away x,z,y` (engine frame) per bundle, each the
//! spot nearest `--near` (default the first found). Nothing is written.
#[allow(dead_code)]
#[path = "support/drawn_floor.rs"]
mod drawn_floor;
use asset_cache::bundle::ExplorationBundle;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let near = args
        .iter()
        .position(|a| a == "--near")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| {
            let p: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
            (p.len() == 2).then(|| [p[0], p[1]])
        });
    for path in args.iter().filter(|a| a.ends_with(".bin")) {
        let bundle = ExplorationBundle::read(std::path::Path::new(path))?;
        let tris: Vec<[[f32; 3]; 3]> = bundle
            .water
            .iter()
            .flat_map(|l| {
                let v = &l.mesh.vertices;
                l.mesh
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| v[i as usize].position))
                    .collect::<Vec<_>>()
            })
            .collect();
        if tris.is_empty() {
            println!("{path}: no water");
            continue;
        }
        // Horizontal distance from (x, z) to a triangle, and its top.
        let reach = |x: f32, z: f32, t: &[[f32; 3]; 3]| {
            let p = glam::Vec2::new(x, z);
            let a = t.map(|v| glam::Vec2::new(v[0], v[2]));
            let cross = |o: glam::Vec2, u: glam::Vec2, v: glam::Vec2| (u - o).perp_dot(v - o);
            let d = [
                cross(a[0], a[1], p),
                cross(a[1], a[2], p),
                cross(a[2], a[0], p),
            ];
            if d.iter().all(|v| *v >= 0.) || d.iter().all(|v| *v <= 0.) {
                return 0.;
            }
            let seg = |u: glam::Vec2, v: glam::Vec2| {
                let e = v - u;
                let t = ((p - u).dot(e) / e.length_squared().max(1e-6)).clamp(0., 1.);
                (u + e * t).distance(p)
            };
            seg(a[0], a[1]).min(seg(a[1], a[2])).min(seg(a[2], a[0]))
        };
        // 8 m cells: each triangle under every cell its box (3 m wider)
        // touches; a spot is away when no cell within 6 holds water.
        const CELL: f32 = 8.;
        let cell = |v: f32| (v / CELL).floor() as i32;
        let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        for (k, t) in tris.iter().enumerate() {
            let (x0, x1) = (
                t.iter().map(|v| v[0]).fold(f32::MAX, f32::min),
                t.iter().map(|v| v[0]).fold(f32::MIN, f32::max),
            );
            let (z0, z1) = (
                t.iter().map(|v| v[2]).fold(f32::MAX, f32::min),
                t.iter().map(|v| v[2]).fold(f32::MIN, f32::max),
            );
            for i in cell(x0 - 3.)..=cell(x1 + 3.) {
                for j in cell(z0 - 3.)..=cell(z1 + 3.) {
                    grid.entry((i, j)).or_default().push(k);
                }
            }
        }
        let samples = drawn_floor::walkable_samples(&bundle.terrain, 1.);
        // Open ground: every lattice column within 2 m walkable within 0.5 m
        // of this height (no wall, ledge or zone edge to stand against).
        let mut heights: std::collections::HashMap<(i32, i32), Vec<f32>> = Default::default();
        for s in &samples {
            heights.entry((s.i, s.j)).or_default().push(s.y);
        }
        let open = |i: i32, j: i32, y: f32| {
            (i - 2..=i + 2).all(|a| {
                (j - 2..=j + 2).all(|b| {
                    heights
                        .get(&(a, b))
                        .is_some_and(|h| h.iter().any(|v| (v - y).abs() < 0.5))
                })
            })
        };
        let (mut edge, mut away) = (None::<(f32, [f32; 3])>, None::<(f32, [f32; 3])>);
        for s in &samples {
            let (x, z, y) = (s.i as f32, s.j as f32, s.y);
            if !open(s.i, s.j, y) {
                continue;
            }
            let (ci, cj) = (cell(x), cell(z));
            let score = near.map_or(0., |n| (n[0] - x).hypot(n[1] - z));
            if away.is_none_or(|(best, _)| score < best)
                && (ci - 6..=ci + 6).all(|i| (cj - 6..=cj + 6).all(|j| !grid.contains_key(&(i, j))))
            {
                away = Some((score, [x, z, y]));
            }
            let Some(near_tris) = grid.get(&(ci, cj)) else {
                continue;
            };
            let mut dry = true;
            let mut wet = false;
            for t in near_tris.iter().map(|k| &tris[*k]) {
                let top = t.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
                let r = reach(x, z, t);
                if r == 0. && top > y - 0.3 {
                    dry = false;
                }
                if r <= 3. && top <= y - 0.3 && top >= y - 6. {
                    wet = true;
                }
            }
            if dry && wet && edge.is_none_or(|(best, _)| score < best) {
                edge = Some((score, [x, z, y]));
            }
        }
        let f = |p: Option<[f32; 3]>| {
            p.map_or("none".into(), |p| format!("{},{},{:.2}", p[0], p[1], p[2]))
        };
        println!(
            "{path}: {} water triangles, edge {}, away {}",
            tris.len(),
            f(edge.map(|e| e.1)),
            f(away.map(|a| a.1))
        );
    }
    Ok(())
}
