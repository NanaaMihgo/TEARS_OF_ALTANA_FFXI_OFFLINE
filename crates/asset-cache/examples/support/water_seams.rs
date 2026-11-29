//! Water layer seams (re742). Program-placed seas are many tiles (one per
//! placed triangle group or MMB piece), each placed by its own transform,
//! so neighbouring tiles' shared corners differ in the last bits and a
//! tile's corner can lie on its neighbour's edge (a T-junction). Either
//! leaves rasterisation cracks: the hairline seams between sea tiles.
//!
//! `weld` closes them without moving any surface: positions within
//! `WELD` of each other take the first one met (in triangle order, so the
//! result is deterministic), then every triangle with another vertex of the
//! layer inside one of its edges is split there (attributes interpolated
//! along that edge, winding kept), until no edge carries one. Triangles that
//! the snap collapses are dropped. A layer without cracks or T-junctions is
//! returned unchanged.
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{MeshSurface, SurfaceVertex},
};
use std::collections::HashMap;

/// Corners closer than this are one corner (1 cm; sea tiles are metres).
pub const WELD: f32 = 0.01;
/// A vertex this close to an edge's line (and strictly inside it) lies on it.
pub const ON_EDGE: f32 = 0.002;
/// Spatial cell for the searches (m).
const CELL: f32 = 2.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Survey {
    pub positions: usize,
    pub cracks: usize,
    pub t_junctions: usize,
}

fn cell(p: [f32; 3]) -> (i32, i32, i32) {
    (
        (p[0] / CELL).floor() as i32,
        (p[1] / CELL).floor() as i32,
        (p[2] / CELL).floor() as i32,
    )
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

/// Distinct positions of the mesh, in first-use order.
fn positions(mesh: &MeshData) -> Vec<[f32; 3]> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for &i in &mesh.indices {
        let p = mesh.vertices[i as usize].position;
        if seen.insert(p.map(f32::to_bits)) {
            out.push(p);
        }
    }
    out
}

struct Grid {
    cells: HashMap<(i32, i32, i32), Vec<usize>>,
}

impl Grid {
    fn new(points: &[[f32; 3]]) -> Self {
        let mut cells: HashMap<_, Vec<usize>> = HashMap::new();
        for (k, p) in points.iter().enumerate() {
            cells.entry(cell(*p)).or_default().push(k);
        }
        Self { cells }
    }
    /// Points in the cells overlapping the box `lo..hi`.
    fn around(&self, lo: [f32; 3], hi: [f32; 3], out: &mut Vec<usize>) {
        out.clear();
        let (a, b) = (cell(lo), cell(hi));
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                for z in a.2..=b.2 {
                    if let Some(list) = self.cells.get(&(x, y, z)) {
                        out.extend_from_slice(list);
                    }
                }
            }
        }
    }
}

/// Parameter of `p` strictly inside edge `a`-`b`, when it lies on it.
fn on_edge(a: [f32; 3], b: [f32; 3], p: [f32; 3]) -> Option<f32> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if len2 <= WELD * WELD {
        return None;
    }
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2;
    let margin = WELD / len2.sqrt();
    if t <= margin || t >= 1. - margin {
        return None;
    }
    let q = [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
    (dist2(p, q) <= ON_EDGE * ON_EDGE).then_some(t)
}

fn snap_map(points: &[[f32; 3]]) -> HashMap<[u32; 3], [f32; 3]> {
    let grid = Grid::new(points);
    let mut rep: Vec<Option<usize>> = vec![None; points.len()];
    let mut near = Vec::new();
    for k in 0..points.len() {
        if rep[k].is_some() {
            continue;
        }
        rep[k] = Some(k);
        let p = points[k];
        grid.around(p.map(|v| v - WELD), p.map(|v| v + WELD), &mut near);
        for &m in &near {
            if rep[m].is_none() && dist2(p, points[m]) <= WELD * WELD {
                rep[m] = Some(k);
            }
        }
    }
    points
        .iter()
        .zip(rep)
        .map(|(p, r)| (p.map(f32::to_bits), points[r.unwrap()]))
        .collect()
}

/// Cracks and T-junctions of one mesh.
pub fn survey(mesh: &MeshData) -> Survey {
    let points = positions(mesh);
    let snapped = snap_map(&points);
    let cracks = points
        .iter()
        .filter(|p| snapped[&p.map(f32::to_bits)] != **p)
        .count();
    let welded: Vec<[f32; 3]> = {
        let mut seen = std::collections::HashSet::new();
        snapped
            .values()
            .filter(|p| seen.insert(p.map(f32::to_bits)))
            .copied()
            .collect()
    };
    let grid = Grid::new(&welded);
    let mut near = Vec::new();
    let mut t_junctions = std::collections::HashSet::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let p = t.map(|i| snapped[&mesh.vertices[i as usize].position.map(f32::to_bits)]);
        for e in 0..3 {
            let (a, b) = (p[e], p[(e + 1) % 3]);
            let lo = std::array::from_fn(|i| a[i].min(b[i]) - ON_EDGE);
            let hi = std::array::from_fn(|i| a[i].max(b[i]) + ON_EDGE);
            grid.around(lo, hi, &mut near);
            for &k in &near {
                if on_edge(a, b, welded[k]).is_some() {
                    t_junctions.insert(k);
                }
            }
        }
    }
    Survey {
        positions: points.len(),
        cracks,
        t_junctions: t_junctions.len(),
    }
}

#[derive(Clone, Copy)]
struct Corner {
    vertex: MeshVertex,
    surface: SurfaceVertex,
    opacity: f32,
}

fn lerp(a: &Corner, b: &Corner, t: f32, at: [f32; 3]) -> Corner {
    let mix3 = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|i| x[i] + (y[i] - x[i]) * t);
    let mut surface = a.surface;
    surface.uv = std::array::from_fn(|i| a.surface.uv[i] + (b.surface.uv[i] - a.surface.uv[i]) * t);
    Corner {
        vertex: MeshVertex::new(
            at,
            mix3(a.vertex.normal, b.vertex.normal),
            mix3(a.vertex.color, b.vertex.color),
        ),
        surface,
        opacity: a.opacity + (b.opacity - a.opacity) * t,
    }
}

/// Weld a water layer's corners and split its T-junctions (module header).
/// Returns the new geometry and the survey before welding.
pub fn weld(
    mesh: &MeshData,
    surface: &MeshSurface,
    opacity: &[f32],
) -> (MeshData, MeshSurface, Vec<f32>, Survey) {
    let before = survey(mesh);
    if before.cracks == 0 && before.t_junctions == 0 {
        return (mesh.clone(), surface.clone(), opacity.to_vec(), before);
    }
    let snapped = snap_map(&positions(mesh));
    let mut triangles: Vec<[Corner; 3]> = Vec::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let c = t.map(|i| {
            let i = i as usize;
            let mut vertex = mesh.vertices[i];
            vertex.position = snapped[&vertex.position.map(f32::to_bits)];
            Corner {
                vertex,
                surface: surface.vertices[i],
                opacity: opacity[i],
            }
        });
        let p = c.map(|c| c.vertex.position);
        if p[0] == p[1] || p[1] == p[2] || p[0] == p[2] {
            continue;
        }
        triangles.push(c);
    }
    let welded: Vec<[f32; 3]> = {
        let mut seen = std::collections::HashSet::new();
        triangles
            .iter()
            .flat_map(|t| t.map(|c| c.vertex.position))
            .filter(|p| seen.insert(p.map(f32::to_bits)))
            .collect()
    };
    let grid = Grid::new(&welded);
    let mut near = Vec::new();
    let mut out = Vec::new();
    let mut todo = triangles;
    todo.reverse();
    // Each split strictly shortens an edge, so this ends; the guard bounds
    // pathological input.
    let mut guard = 0usize;
    while let Some(t) = todo.pop() {
        guard += 1;
        let p = t.map(|c| c.vertex.position);
        let mut split = None;
        'edges: for e in 0..3 {
            let (a, b) = (p[e], p[(e + 1) % 3]);
            let lo = std::array::from_fn(|i| a[i].min(b[i]) - ON_EDGE);
            let hi = std::array::from_fn(|i| a[i].max(b[i]) + ON_EDGE);
            grid.around(lo, hi, &mut near);
            // The nearest-to-`a` point first: deterministic.
            let mut best: Option<(f32, usize)> = None;
            for &k in &near {
                if let Some(s) = on_edge(a, b, welded[k]) {
                    if best.is_none_or(|(bs, bk)| s < bs || (s == bs && k < bk)) {
                        best = Some((s, k));
                    }
                }
            }
            if let Some((s, k)) = best {
                split = Some((e, s, welded[k]));
                break 'edges;
            }
        }
        match split {
            Some((e, s, at)) if guard < 4_000_000 => {
                let (a, b, c) = (t[e], t[(e + 1) % 3], t[(e + 2) % 3]);
                let m = lerp(&a, &b, s, at);
                // a-m-c then m-b-c keep the winding of a-b-c (a rotation of
                // the source triangle).
                todo.push([m, b, c]);
                todo.push([a, m, c]);
            }
            _ => out.push(t),
        }
    }
    let mut new_mesh = MeshData::new();
    let mut new_surface = MeshSurface {
        repeat: surface.repeat,
        vertices: Vec::new(),
        images: surface.images.clone(),
    };
    let mut new_opacity = Vec::new();
    for t in out {
        for c in t {
            new_mesh.indices.push(new_mesh.vertices.len() as u32);
            new_mesh.vertices.push(c.vertex);
            new_surface.vertices.push(c.surface);
            new_opacity.push(c.opacity);
        }
    }
    (new_mesh, new_surface, new_opacity, before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::surface::AlphaMode;

    fn layer(tris: &[[[f32; 3]; 3]]) -> (MeshData, MeshSurface, Vec<f32>) {
        let mut mesh = MeshData::new();
        let mut surface = MeshSurface {
            repeat: true,
            vertices: Vec::new(),
            images: Vec::new(),
        };
        for t in tris {
            for p in t {
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices
                    .push(MeshVertex::new(*p, [0., 1., 0.], [1.; 3]));
                surface.vertices.push(SurfaceVertex {
                    uv: [p[0], p[2]],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::BLEND,
                    opacity: 1.,
                });
            }
        }
        let n = mesh.vertices.len();
        (mesh, surface, vec![1.; n])
    }

    fn area(mesh: &MeshData) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.vertices[i as usize].position);
                ((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])).abs() / 2.
            })
            .sum()
    }

    #[test]
    fn cracks_weld_and_t_junctions_split_without_moving_the_surface() {
        // A 2 x 1 tile beside two 1 x 1 tiles whose shared corner (1, 0, 1)
        // lies on the big tile's top edge, and a 3 mm crack at (2, 0, 0).
        let (mesh, surface, opacity) = layer(&[
            [[0., 0., 0.], [0., 0., 1.], [2., 0., 0.]],
            [[2., 0., 0.], [0., 0., 1.], [2., 0., 1.]],
            [[0., 0., 1.], [0., 0., 2.], [1., 0., 1.]],
            [[1., 0., 1.], [0., 0., 2.], [1., 0., 2.]],
            [[1., 0., 1.], [1., 0., 2.], [2.003, 0., 1.]],
            [[2.003, 0., 1.], [1., 0., 2.], [2., 0., 2.]],
        ]);
        let before = survey(&mesh);
        assert_eq!(before.cracks, 1);
        assert_eq!(before.t_junctions, 1);
        let (welded, s, o, _) = weld(&mesh, &surface, &opacity);
        assert_eq!(
            survey(&welded),
            Survey {
                positions: 8,
                cracks: 0,
                t_junctions: 0
            }
        );
        assert!((area(&welded) - area(&mesh)).abs() < 0.01);
        assert_eq!(s.vertices.len(), welded.vertices.len());
        assert_eq!(o.len(), welded.vertices.len());
        // Winding kept: every face still faces the same way.
        for t in welded.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| welded.vertices[i as usize].position);
            assert!((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]) < 0.);
        }
        // The split corner's UV is interpolated along the edge (= its x, z).
        let k = welded
            .vertices
            .iter()
            .position(|v| v.position == [1., 0., 1.])
            .unwrap();
        assert_eq!(s.vertices[k].uv, [1., 1.]);
        // Clean input is returned as it was.
        let (again, ..) = weld(&welded, &s, &o);
        assert_eq!(again, welded);
    }
}
