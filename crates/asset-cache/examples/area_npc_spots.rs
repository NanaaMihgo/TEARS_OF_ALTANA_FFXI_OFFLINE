//! Whether the mission people, doors, levers and points of the areas outside
//! the towns can stand at their retail spots: read only.
//!
//! `area_npc_spots <package dir> <catalog file name> <spots file>`
//!
//! The spots file has the columns of `world-core/content/lsb/area-npcs.tsv`.
//! For each row whose area the catalog builds, one line: the floor at the
//! spot (its height against the row's), how far the character walks to it
//! from the area's entry (`navigation::Reach::by_player_toward`), and where
//! it stands to reach it. `unreached` rows stay out of the table.
use glam::{Vec2, Vec3};
use std::path::Path;
use world_core::collision::CollisionWorld;
use world_core::navigation::Reach;

/// The floor beside `at` nearest to it: at the spot itself, else on a ring
/// around it (a door or a pond has none of its own).
fn beside(world: &CollisionWorld, at: Vec3) -> Vec<Vec3> {
    let mut out = Vec::new();
    for r in [0., 0.6, 1.2, 1.8, 2.4] {
        for k in 0..if r == 0. { 1 } else { 12 } {
            let a = std::f32::consts::TAU * k as f32 / 12.;
            let p = at + Vec3::new(a.cos(), 0., a.sin()) * r;
            if let Some(g) = world.ground(Vec2::new(p.x, p.z), at.y + 1.) {
                if (g.height - at.y).abs() <= 3.6 && g.normal.y >= 0.7 {
                    out.push(Vec3::new(p.x, g.height, p.z));
                }
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let catalog = std::fs::read_to_string(dir.join(&args[1])).unwrap();
    let spots = std::fs::read_to_string(&args[2]).unwrap();
    let mut seen = std::collections::HashSet::new();
    let mut jobs = Vec::new();
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, bin, area_file, ..] = f[..] else {
            continue;
        };
        if bin == "-" {
            continue;
        }
        let area = asset_cache::area::read(&dir.join(area_file)).unwrap();
        let zone = area.binding().area_ordinal;
        let rows: Vec<Vec<&str>> = spots
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .filter(|r| r[1] == zone.to_string())
            .collect();
        if !rows.is_empty() && seen.insert(zone) {
            jobs.push((name.to_owned(), bin.to_owned(), area, rows));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, bin, area, rows)) = jobs.get(n) else {
                    return;
                };
                let bundle = asset_cache::bundle::ExplorationBundle::read(&dir.join(bin)).unwrap();
                let mesh = &bundle.terrain;
                let world = CollisionWorld::new(
                    mesh.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
                );
                let Some(entry) = area.spawn() else {
                    println!("{name}: no entry");
                    continue;
                };
                for r in rows {
                    let v = |i: usize| r[i].parse::<f32>().unwrap();
                    let at = Vec3::new(v(3), -v(4), v(5));
                    let near = beside(&world, at);
                    let home = u32::from_str_radix(r[0], 16)
                        .ok()
                        .and_then(|id| area.actor(id))
                        .map(|a| a.home);
                    let own = world
                        .ground(Vec2::new(at.x, at.z), at.y + 1.)
                        .map(|g| g.height - at.y);
                    let found = near.first().and_then(|goal| {
                        let reach = Reach::by_player_toward(
                            &world,
                            entry,
                            *goal,
                            &[],
                            1.,
                            (f32::INFINITY, 600_000),
                        );
                        near.iter().find_map(|p| Some((*p, reach.distance_to(*p)?)))
                    });
                    let state = match found {
                        Some((p, d)) => format!(
                            "reached\t{d:.0}\tfrom {:.1} m",
                            Vec2::new(p.x, p.z).distance(Vec2::new(at.x, at.z))
                        ),
                        None if near.is_empty() => "no floor\t-\t-".into(),
                        None => "unreached\t-\t-".into(),
                    };
                    println!(
                        "{}\t{}\t{}\t{state}\tfloor {own:.2?}\thome {:.0?}",
                        r[0],
                        r[1],
                        r[2],
                        home.map(|h| h.distance(at))
                    );
                }
            });
        }
    });
}
