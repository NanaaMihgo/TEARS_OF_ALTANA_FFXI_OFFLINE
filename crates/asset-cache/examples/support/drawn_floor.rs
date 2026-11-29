//! Shared drawn-floor analysis (re739): walkable collision lattice samples
//! classified against a drawn mesh by vertical rays. Used by `zone_holes`
//! (audit) and `bake_zone_water` (coverage-selected water).
use engine::{mesh::MeshData, surface::MeshSurface};
use std::collections::{HashMap, VecDeque};

pub const CELL: f32 = 4.0;
pub const NEAR: f32 = 0.5;
/// A water surface may lie this far above the walkable floor (the wading
/// floor: Port Bastok's sea sits 0.7 m from its collision floor) ...
pub const NEAR_WATER: f32 = 1.0;
/// ... or this far below it: the client's sea under a floor the collision
/// holds but nothing draws (Lower Jeuno's sea is 11.5 m under its quay
/// collision), which the camera sees through to.
pub const WATER_BELOW: f32 = 40.0;

/// A water surface at `h` is the drawn counterpart of a floor at `y`.
pub fn water_under(h: f32, y: f32) -> bool {
    h <= y + NEAR_WATER && h >= y - WATER_BELOW
}
pub const FAR: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Class {
    Ok = 0,
    Water = 1,
    Cutout = 2,
    Culled = 3,
    Hole = 4,
    Void = 5,
}
pub const NAMES: [&str; 6] = ["ok", "water", "cutout", "culled", "hole", "void"];

pub struct Tri {
    pub p: [[f32; 3]; 3],
    pub up: bool,
    pub water: bool,
    /// Index into the surface list and the corners, for the alpha test.
    pub surface: Option<(usize, [u32; 3])>,
}

pub struct Drawn {
    pub tris: Vec<Tri>,
    pub surfaces: Vec<MeshSurface>,
    pub cells: HashMap<(i32, i32), Vec<u32>>,
}

pub fn cell(x: f32) -> i32 {
    (x / CELL).floor() as i32
}

impl Drawn {
    pub fn new() -> Self {
        Self {
            tris: Vec::new(),
            surfaces: Vec::new(),
            cells: HashMap::new(),
        }
    }
    pub fn add(&mut self, mesh: &MeshData, surface: Option<&MeshSurface>, water: bool) {
        let s = surface.map(|s| {
            self.surfaces.push(s.clone());
            self.surfaces.len() - 1
        });
        for t in mesh.indices.as_chunks::<3>().0 {
            let p = t.map(|i| mesh.vertices[i as usize].position);
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            // A vertical ray never meets an edge-on triangle.
            if n[1].abs() < 1e-7 {
                continue;
            }
            let id = self.tris.len() as u32;
            self.tris.push(Tri {
                p,
                up: n[1] > 0.,
                water,
                surface: s.map(|s| (s, *t)),
            });
            let (x0, x1) = minmax(p.map(|v| v[0]));
            let (z0, z1) = minmax(p.map(|v| v[2]));
            for cx in cell(x0)..=cell(x1) {
                for cz in cell(z0)..=cell(z1) {
                    self.cells.entry((cx, cz)).or_default().push(id);
                }
            }
        }
    }
    /// Heights of every drawn surface over (x, z), with its triangle.
    pub fn hits(&self, x: f32, z: f32, out: &mut Vec<(f32, u32, [f32; 3])>) {
        out.clear();
        let Some(list) = self.cells.get(&(cell(x), cell(z))) else {
            return;
        };
        for &id in list {
            let [a, b, c] = self.tris[id as usize].p;
            if let Some(w) = bary(a, b, c, x, z) {
                out.push((w[0] * a[1] + w[1] * b[1] + w[2] * c[1], id, w));
            }
        }
    }
    /// Does the fragment of `id` at barycentric `w` survive the alpha test?
    pub fn kept(&self, id: u32, w: [f32; 3]) -> bool {
        let tri = &self.tris[id as usize];
        let Some((s, corners)) = tri.surface else {
            return true;
        };
        let surface = &self.surfaces[s];
        let [a, b, c] = corners.map(|k| &surface.vertices[k as usize]);
        let v0 = a;
        if v0.alpha_cutoff <= 0. {
            return true;
        }
        let uv = [
            w[0] * a.uv[0] + w[1] * b.uv[0] + w[2] * c.uv[0],
            w[0] * a.uv[1] + w[1] * b.uv[1] + w[2] * c.uv[1],
        ];
        let Some(image) = surface.images.get(v0.layer as usize) else {
            return true;
        };
        let fx = uv[0] - uv[0].floor();
        let fy = uv[1] - uv[1].floor();
        let x = ((fx * image.width as f32) as u32).min(image.width - 1);
        let y = ((fy * image.height as f32) as u32).min(image.height - 1);
        let alpha = image.pixels[((y * image.width + x) * 4 + 3) as usize] as f32 / 255.;
        alpha >= v0.alpha_cutoff
    }
}

pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn cross(u: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}
pub fn minmax(v: [f32; 3]) -> (f32, f32) {
    (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]))
}
pub fn bary(a: [f32; 3], b: [f32; 3], c: [f32; 3], x: f32, z: f32) -> Option<[f32; 3]> {
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() < 1e-9 {
        return None;
    }
    let l0 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
    let l1 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
    let l2 = 1. - l0 - l1;
    let e = -1e-4;
    (l0 >= e && l1 >= e && l2 >= e).then_some([l0, l1, l2])
}

pub struct Sample {
    pub i: i32,
    pub j: i32,
    pub y: f32,
    pub class: Class,
    /// Walkable from the area's spawn or an actor's home (lattice steps of
    /// at most 1.2 rise per metre).
    pub reach: bool,
}

/// Flood the lattice from the seeds; returns the number reached.
pub fn reach(samples: &mut [Sample], seeds: &[[f32; 3]], step: f32) -> usize {
    reach_through(samples, seeds, step, &|_, _| true)
}

/// Body height (m over each floor sample) at which a lattice step must be
/// clear of collision (re742): walls, hill sides and room partitions stop
/// the flood, so a collision floor sealed behind them (Al'Taieu's plane
/// under its solid island terrain, a Spire's square outside its octagonal
/// room) is not counted reachable.
pub const BODY: f32 = 1.0;

/// [`reach`] where a step from `a` to `b` is taken only when `open(a, b)`.
pub fn reach_through(
    samples: &mut [Sample],
    seeds: &[[f32; 3]],
    step: f32,
    open: &dyn Fn([f32; 3], [f32; 3]) -> bool,
) -> usize {
    let mut at: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, s) in samples.iter().enumerate() {
        at.entry((s.i, s.j)).or_default().push(k);
    }
    let mut queue = VecDeque::new();
    for seed in seeds {
        let (ci, cj) = (
            (seed[0] / step).round() as i32,
            (seed[2] / step).round() as i32,
        );
        let mut best: Option<(f32, usize)> = None;
        for di in -2..=2 {
            for dj in -2..=2 {
                for &k in at.get(&(ci + di, cj + dj)).into_iter().flatten() {
                    let d = (samples[k].y - seed[1]).abs();
                    if d <= 2.0 && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, k));
                    }
                }
            }
        }
        if let Some((_, k)) = best {
            if !samples[k].reach {
                samples[k].reach = true;
                queue.push_back(k);
            }
        }
    }
    let rise = 1.2 * step;
    while let Some(k) = queue.pop_front() {
        let (i, j, y) = (samples[k].i, samples[k].j, samples[k].y);
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for &m in at.get(&(i + di, j + dj)).into_iter().flatten() {
                if !samples[m].reach
                    && (samples[m].y - y).abs() <= rise
                    && open(
                        [i as f32 * step, y, j as f32 * step],
                        [(i + di) as f32 * step, samples[m].y, (j + dj) as f32 * step],
                    )
                {
                    samples[m].reach = true;
                    queue.push_back(m);
                }
            }
        }
    }
    samples.iter().filter(|s| s.reach).count()
}

pub fn classify(
    drawn: &Drawn,
    x: f32,
    z: f32,
    y: f32,
    hits: &mut Vec<(f32, u32, [f32; 3])>,
) -> Class {
    drawn.hits(x, z, hits);
    let near = |h: f32| (h - y).abs() <= NEAR;
    let (mut any, mut down, mut cut, mut water) = (false, false, false, false);
    for &(h, id, w) in hits.iter() {
        let tri = &drawn.tris[id as usize];
        if tri.water {
            water |= water_under(h, y);
            continue;
        }
        if !near(h) {
            continue;
        }
        if !tri.up {
            down = true;
            continue;
        }
        if drawn.kept(id, w) {
            return Class::Ok;
        }
        cut = true;
        any = true;
    }
    if any && cut {
        Class::Cutout
    } else if down {
        Class::Culled
    } else if water {
        Class::Water
    } else if hits.iter().any(|&(h, _, _)| (h - y).abs() <= FAR) {
        Class::Hole
    } else {
        Class::Void
    }
}

pub struct Patch {
    pub class: Class,
    pub reach: bool,
    /// One sample of the patch (its first), for probes.
    pub at: [f32; 3],
    pub cells: usize,
    pub sum: [f64; 3],
    pub min: [f32; 2],
    pub max: [f32; 2],
}

pub fn patches(samples: &[Sample], step: f32) -> Vec<Patch> {
    let mut at: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, s) in samples.iter().enumerate() {
        if s.class != Class::Ok {
            at.entry((s.i, s.j)).or_default().push(k);
        }
    }
    let mut seen = vec![false; samples.len()];
    let mut out = Vec::new();
    for k in 0..samples.len() {
        if seen[k] || samples[k].class == Class::Ok {
            continue;
        }
        let group = |c: Class| match c {
            Class::Hole | Class::Void => 0,
            c => c as u8,
        };
        let g = group(samples[k].class);
        let mut p = Patch {
            class: samples[k].class,
            reach: false,
            at: [
                samples[k].i as f32 * step,
                samples[k].y,
                samples[k].j as f32 * step,
            ],
            cells: 0,
            sum: [0.; 3],
            min: [f32::MAX; 2],
            max: [f32::MIN; 2],
        };
        let mut queue = VecDeque::from([k]);
        seen[k] = true;
        while let Some(n) = queue.pop_front() {
            let s = &samples[n];
            p.cells += 1;
            p.class = p.class.max(s.class);
            p.reach |= s.reach;
            let (x, z) = (s.i as f32 * step, s.j as f32 * step);
            p.sum[0] += x as f64;
            p.sum[1] += s.y as f64;
            p.sum[2] += z as f64;
            p.min = [p.min[0].min(x), p.min[1].min(z)];
            p.max = [p.max[0].max(x), p.max[1].max(z)];
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for &m in at.get(&(s.i + di, s.j + dj)).into_iter().flatten() {
                    if !seen[m] && group(samples[m].class) == g && (samples[m].y - s.y).abs() < 1.0
                    {
                        seen[m] = true;
                        queue.push_back(m);
                    }
                }
            }
        }
        out.push(p);
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.cells));
    out
}

/// Lattice samples (`step` metres) over every walkable collision triangle
/// (normal y >= 0.65, the controller's rule), one per (column, height).
pub fn walkable_samples(terrain: &MeshData, step: f32) -> Vec<Sample> {
    let mut samples = Vec::new();
    let mut keys = std::collections::HashSet::new();
    for tri in terrain.indices.as_chunks::<3>().0 {
        let p = tri.map(|i| terrain.vertices[i as usize].position);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-9 || n[1] / len < 0.65 {
            continue;
        }
        let (x0, x1) = minmax(p.map(|v| v[0]));
        let (z0, z1) = minmax(p.map(|v| v[2]));
        for i in (x0 / step).ceil() as i32..=(x1 / step).floor() as i32 {
            for j in (z0 / step).ceil() as i32..=(z1 / step).floor() as i32 {
                let (x, z) = (i as f32 * step, j as f32 * step);
                let Some(w) = bary(p[0], p[1], p[2], x, z) else {
                    continue;
                };
                let y = w[0] * p[0][1] + w[1] * p[1][1] + w[2] * p[2][1];
                if keys.insert((i, j, (y * 4.).round() as i32)) {
                    samples.push(Sample {
                        i,
                        j,
                        y,
                        class: Class::Ok,
                        reach: false,
                    });
                }
            }
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::mesh::MeshVertex;

    /// A 10 m square at height `y`, facing up (+y) or down.
    fn square(y: f32, up: bool) -> MeshData {
        let mut mesh = MeshData::new();
        for v in [[0., y, 0.], [10., y, 0.], [10., y, 10.], [0., y, 10.]] {
            mesh.vertices
                .push(MeshVertex::new(v, [0., 1., 0.], [1.; 3]));
        }
        let tris: [[u32; 3]; 2] = if up {
            [[0, 3, 2], [0, 2, 1]]
        } else {
            [[0, 2, 3], [0, 1, 2]]
        };
        mesh.indices = tris.concat();
        mesh
    }

    #[test]
    fn walkable_lattice_is_classified_against_the_drawn_mesh() {
        // 11 x 11 lattice points on a 10 m square (edges included).
        assert_eq!(walkable_samples(&square(0., true), 1.).len(), 121);
        assert!(
            walkable_samples(&square(0., false), 1.).is_empty(),
            "downward faces are not walkable"
        );
        let class = |drawn: &Drawn, y: f32| classify(drawn, 5., 5., y, &mut Vec::new());
        let mut up = Drawn::new();
        up.add(&square(0.2, true), None, false);
        assert_eq!(class(&up, 0.), Class::Ok);
        assert_eq!(class(&up, 2.), Class::Hole, "drawn 1.8 m away");
        assert_eq!(class(&up, 10.), Class::Void, "nothing within 3 m");
        let mut down = Drawn::new();
        down.add(&square(0., false), None, false);
        assert_eq!(
            class(&down, 0.),
            Class::Culled,
            "wound away from the camera"
        );
        let mut water = Drawn::new();
        water.add(&square(-11.5, true), None, true);
        assert_eq!(class(&water, 0.), Class::Water, "a sea under the quay");
        assert_eq!(class(&water, -50.), Class::Void, "water above a floor");
        assert!(water_under(-0.7, 0.) && water_under(0.9, 0.) && !water_under(1.1, 0.));
    }
}
