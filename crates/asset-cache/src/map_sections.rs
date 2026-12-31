//! Which of a zone's area maps each piece of its floor lies on, read from
//! the owned area file, and the regions made of it
//! (`world-core/content/map-sections.tsv`, `world_core::map_grid`).
//!
//! Every placed collision piece names its map
//! (`formats::mzb::MzbTerrainMatrix::map_section`). ENGINE-AUTHORED: the
//! floor is sampled every [`STEP`] metres and space is cut along the axes
//! until each part holds the floor of one map, so a place's map is one look
//! into a short list of boxes and needs neither the install nor a cache.
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::path::Path;
use world_core::collision::CollisionWorld;
use world_core::map_grid;

/// Metres between floor samples.
pub const STEP: f32 = 1.;
/// Floor on no map this near a map's own floor takes that map.
const NEAR: f32 = 12.;

/// A place on the walkable floor (engine frame) and its map's section.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: Vec3,
    pub section: u8,
}

/// The walkable floor of `zone`, sampled.
pub fn floor(root: &Path, zone: u16) -> Result<Vec<Sample>, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let slot = tables
        .resolve(formats::event::zone_area_file(u32::from(zone)) as usize)
        .ok_or("no area file")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &slot))
        .map_err(|e| e.to_string())?;
    floor_of(&bytes)
}

fn floor_of(bytes: &[u8]) -> Result<Vec<Sample>, String> {
    let mut sections = Vec::new();
    for r in formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())? {
        let Some(payload) = bytes.get(r.payload_at()..r.offset + r.region()) else {
            continue;
        };
        if r.declared & 0x7f != 28 && !formats::mzb::looks_like_mzb(payload) {
            continue;
        }
        let terrain = formats::mzb::parse_terrain(payload).map_err(|e| e.to_string())?;
        for b in &terrain.blocks {
            sections.extend(b.triangles.iter().map(|_| b.section.unwrap_or(0)));
        }
    }
    let mesh = crate::zone::terrain_mesh(bytes).map_err(|e| e.to_string())?;
    let triangles: Vec<[[f32; 3]; 3]> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| [0, 1, 2].map(|i| mesh.vertices[t[i] as usize].position))
        .collect();
    if triangles.len() != sections.len() {
        return Err("the terrain's faces and sections disagree".into());
    }
    let world = CollisionWorld::new(triangles.iter().copied());
    let mut out = Vec::new();
    for (t, section) in triangles.iter().zip(sections) {
        let [a, b, c] = t.map(Vec3::from);
        let n = (b - a).cross(c - a);
        if n.y.abs() < 1e-6 {
            continue;
        }
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let cells = |lo: f32, hi: f32| (lo / STEP).floor() as i32..=(hi / STEP).floor() as i32;
        for z in cells(lo.z, hi.z) {
            for x in cells(lo.x, hi.x) {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * STEP;
                let side = |p0: Vec3, p1: Vec3| {
                    (p1.x - p0.x) * (p.y - p0.z) - (p1.z - p0.z) * (p.x - p0.x)
                };
                let s = [side(a, b), side(b, c), side(c, a)];
                if s.iter().any(|v| *v < 0.) && s.iter().any(|v| *v > 0.) {
                    continue;
                }
                let y = a.y - (n.x * (p.x - a.x) + n.z * (p.y - a.z)) / n.y;
                let at = Vec3::new(p.x, y, p.y);
                // The floor itself, with room to stand.
                if world
                    .ground(p, y + 0.02)
                    .is_some_and(|g| (g.height - y).abs() < 0.03)
                    && world
                        .segment_hit(at + Vec3::Y * 0.4, at + Vec3::Y * 1.6)
                        .is_none()
                {
                    out.push(Sample { at, section });
                }
            }
        }
    }
    Ok(out)
}

/// A sample with every section its place may count as (pieces of two maps
/// overlap where they join).
struct Point {
    at: Vec3,
    may: u32,
}

/// The samples as the regions must answer them: floor on no map beside a
/// map's floor takes any answer (it is left out).
fn points(samples: &[Sample], maps: &[u8]) -> Vec<Point> {
    let known = |s: u8| maps.contains(&s);
    let key = |v: Vec3, m: f32| {
        (
            (v.x / m).floor() as i32,
            (v.y / m).floor() as i32,
            (v.z / m).floor() as i32,
        )
    };
    let mut near: HashMap<(i32, i32, i32), Vec<Vec3>> = HashMap::new();
    let mut columns: HashMap<(i32, i32), Vec<(f32, u8)>> = HashMap::new();
    for s in samples {
        if known(s.section) {
            near.entry(key(s.at, NEAR)).or_default().push(s.at);
        }
        let (x, _, z) = key(s.at, STEP);
        let section = if known(s.section) { s.section } else { 31 };
        columns.entry((x, z)).or_default().push((s.at.y, section));
    }
    samples
        .iter()
        .filter_map(|s| {
            if !known(s.section) {
                let (x, y, z) = key(s.at, NEAR);
                let beside = (-1..=1).any(|dx| {
                    (-1..=1).any(|dy| {
                        (-1..=1).any(|dz| {
                            near.get(&(x + dx, y + dy, z + dz))
                                .is_some_and(|v| v.iter().any(|p| p.distance(s.at) < NEAR))
                        })
                    })
                });
                if beside {
                    return None;
                }
            }
            let (x, _, z) = key(s.at, STEP);
            let may = columns[&(x, z)]
                .iter()
                .filter(|(y, _)| (y - s.at.y).abs() < 0.5)
                .fold(0, |m, (_, section)| m | 1u32 << section);
            Some(Point { at: s.at, may })
        })
        .collect()
}

/// The section most of `points` may count as, and how many may not.
fn best(points: &[Point]) -> (u8, usize) {
    (0..32)
        .map(|s| (s, points.iter().filter(|p| p.may >> s & 1 == 0).count()))
        .min_by_key(|(_, wrong)| *wrong)
        .unwrap_or((0, 0))
}

fn axis(p: Vec3, i: usize) -> f32 {
    p.to_array()[i]
}

/// The cut (axis, place) that sorts `points` best by section.
fn cut(points: &mut [Point]) -> Option<(usize, f32)> {
    let mut found: Option<(f32, usize, f32)> = None;
    let mut whole = [0f32; 32];
    let count = |c: &mut [f32; 32], p: &Point, by: f32| {
        for (s, n) in c.iter_mut().enumerate() {
            if p.may >> s & 1 == 1 {
                *n += by;
            }
        }
    };
    for p in points.iter() {
        count(&mut whole, p, 1.);
    }
    for i in [0, 2, 1] {
        points.sort_by(|a, b| axis(a.at, i).total_cmp(&axis(b.at, i)));
        let mut left = [0f32; 32];
        let gap = if i == 1 { 0.5 } else { 0.9 };
        for n in 1..points.len() {
            count(&mut left, &points[n - 1], 1.);
            let (a, b) = (axis(points[n - 1].at, i), axis(points[n].at, i));
            if b - a < gap {
                continue;
            }
            // How mixed each side stays (by its squares, 0: one map).
            let mixed = |n: f32, c: &dyn Fn(usize) -> f32| {
                n - (0..32).map(|s| c(s).powi(2)).sum::<f32>() / n.max(1.)
            };
            let (l, r) = (n as f32, (points.len() - n) as f32);
            let score = mixed(l, &|s| left[s]) + mixed(r, &|s| whole[s] - left[s]);
            // Cuts across the floor before cuts between storeys.
            let score = score + if i == 1 { l.min(r) * 0.02 } else { 0. };
            if found.is_none_or(|f| score < f.0) {
                found = Some((score, i, (a + b) / 2.));
            }
        }
    }
    found.map(|f| (f.1, f.2))
}

/// Regions that tell which map any place of the floor lies on.
pub fn regions(zone: u16, samples: &[Sample]) -> Vec<map_grid::Region> {
    let maps: Vec<u8> = map_grid::maps(zone).iter().map(|m| m.section).collect();
    let mut out = Vec::new();
    let mut points = points(samples, &maps);
    let everywhere = ([f32::NEG_INFINITY; 3], [f32::INFINITY; 3]);
    split(&mut points, everywhere, &mut out);
    out
}

fn split(points: &mut [Point], (lo, hi): ([f32; 3], [f32; 3]), out: &mut Vec<map_grid::Region>) {
    let (section, wrong) = best(points);
    let few = wrong <= 6 || wrong * 500 < points.len();
    let at = (!few).then(|| cut(points)).flatten();
    let Some((i, at)) = at else {
        out.push(map_grid::Region {
            // 31 marks floor on none of the maps.
            section: (section != 31).then_some(section),
            lo,
            hi,
        });
        return;
    };
    let at = (at * 10.).round() / 10.;
    points.sort_by(|a, b| axis(a.at, i).total_cmp(&axis(b.at, i)));
    let n = points.partition_point(|p| axis(p.at, i) < at);
    if n == 0 || n == points.len() {
        out.push(map_grid::Region {
            section: (section != 31).then_some(section),
            lo,
            hi,
        });
        return;
    }
    let (mut left_hi, mut right_lo) = (hi, lo);
    left_hi[i] = at;
    right_lo[i] = at;
    let (l, r) = points.split_at_mut(n);
    split(l, (lo, left_hi), out);
    split(r, (right_lo, hi), out);
}

/// How much of a zone's walkable floor the engine knows the map of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Audit {
    /// Floor samples, those the area file puts on one of the zone's maps,
    /// those the engine puts on some map, on the area file's own, and those
    /// that lie in a square of it.
    pub floor: usize,
    pub mapped: usize,
    pub answered: usize,
    pub agree: usize,
    pub square: usize,
}

pub fn audit(zone: u16, samples: &[Sample]) -> Audit {
    let maps = map_grid::maps(zone);
    let mut a = Audit::default();
    for s in samples {
        a.floor += 1;
        // One map: the whole zone is on it.
        let own = maps.len() == 1 || maps.iter().any(|m| m.section == s.section);
        a.mapped += usize::from(own);
        let Some(m) = map_grid::map_at(zone, s.at) else {
            continue;
        };
        a.answered += 1;
        a.agree += usize::from(own && (maps.len() == 1 || m.section == s.section));
        a.square += usize::from(m.grid.square(s.at).is_some());
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(x: std::ops::Range<i32>, y: f32, section: u8) -> Vec<Sample> {
        x.flat_map(|x| (0..20).map(move |z| (x, z)))
            .map(|(x, z)| Sample {
                at: Vec3::new(x as f32 + 0.5, y, z as f32 + 0.5),
                section,
            })
            .collect()
    }

    /// Two maps side by side with a third under one of them: every place
    /// answers its own, and floor on no map only where no map is near.
    #[test]
    fn regions_tell_maps_apart_beside_and_below() {
        // Korroloka Tunnel's five maps.
        let mut floor = slab(0..40, 0., 1);
        floor.extend(slab(40..80, 0., 2));
        floor.extend(slab(0..40, -20., 3));
        floor.extend(slab(80..84, 0., 0));
        floor.extend(slab(200..240, 0., 0));
        let r = regions(173, &floor);
        let at = |x: f32, y: f32| map_grid::section_in(&r, Vec3::new(x, y, 5.));
        assert_eq!(at(10., 0.), Some(1));
        assert_eq!(at(60., 0.), Some(2));
        assert_eq!(at(10., -20.), Some(3));
        assert_eq!(at(82., 0.), Some(2), "a joining piece takes its neighbour");
        assert_eq!(at(220., 0.), None);
        assert!(r.len() < 8, "{}", r.len());
    }

    /// The committed regions are the reference install's: every zone of
    /// several maps knows the map of its floor.
    #[test]
    fn committed_regions_agree_with_the_owned_area_files() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for zone in [173, 151, 195, 9] {
            let floor = floor(Path::new(&root), zone).unwrap();
            let a = audit(zone, &floor);
            assert!(a.mapped > 1000, "{zone}: {a:?}");
            assert!(a.agree * 100 >= a.mapped * 98, "{zone}: {a:?}");
        }
    }
}
