//! Private, read-only probe (re744): the floor a body can reach from a
//! start point by the engine's own movement, as a lattice flood.
//!
//! `body_flood <bundle.bin> <x> <y> <z> <step> <x0> <z0> <x1> <z1> [<map.ppm>]`
//!
//! From each reached lattice point the player's body (original rules)
//! walks toward each of its eight neighbours `step` metres away; the
//! neighbour is reached when the body ends within a fifth of a step of it.
//! The flood stays inside the square. Prints the reached count by floor
//! height (0.25 m bins) and, with a map path, writes reached points over
//! the collision floor (green reached, grey floor, black none).
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::Write;
use world_core::collision::{CollisionWorld, Player, Rules};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(&a[0]))?;
    let f = |i: usize| a[i].parse::<f32>().map_err(|_| "number");
    let start = Vec3::new(f(1)?, f(2)?, f(3)?);
    let step = f(4)?;
    let (x0, z0, x1, z1) = (f(5)?, f(6)?, f(7)?, f(8)?);
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    )
    .for_scene(bundle.zone);
    let key = |p: Vec3| {
        (
            ((p.x - start.x) / step).round() as i32,
            ((p.z - start.z) / step).round() as i32,
        )
    };
    let mut seen: HashMap<(i32, i32), Vec3> = HashMap::new();
    let mut queue = VecDeque::new();
    let mut settle = Player::new(start);
    for _ in 0..30 {
        settle.tick_with_rules(&world, Vec2::ZERO, (0., 1.), 1. / 60., &[], Rules::ORIGINAL);
    }
    seen.insert(key(settle.position), settle.position);
    queue.push_back(settle.position);
    let ticks = ((step / 5.) * 60.).ceil() as usize + 2;
    while let Some(p) = queue.pop_front() {
        let (i, j) = key(p);
        for (di, dj) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let k = (i + di, j + dj);
            if seen.contains_key(&k) {
                continue;
            }
            let target = Vec2::new(start.x + k.0 as f32 * step, start.z + k.1 as f32 * step);
            if target.x < x0 || target.x > x1 || target.y < z0 || target.y > z1 {
                continue;
            }
            let mut body = Player::new(p);
            for _ in 0..ticks {
                let d = target - Vec2::new(body.position.x, body.position.z);
                if d.length() < 0.02 {
                    break;
                }
                // Heading: forward is (-sin yaw, -cos yaw).
                let yaw = (-d.x).atan2(-d.y);
                let speed = (d.length() / (5. / 60.)).min(1.);
                body.tick_with_rules(
                    &world,
                    Vec2::new(0., 1.),
                    (yaw, speed),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                );
            }
            let end = Vec2::new(body.position.x, body.position.z);
            if end.distance(target) <= step * 0.2 && !body.motion.airborne() {
                seen.insert(k, body.position);
                queue.push_back(body.position);
            }
        }
    }
    let mut bins: BTreeMap<i32, usize> = BTreeMap::new();
    for p in seen.values() {
        *bins.entry((p.y * 4.).floor() as i32).or_default() += 1;
    }
    println!("reached {} points", seen.len());
    for (b, n) in &bins {
        println!(
            "  floor {:.2}..{:.2}: {n}",
            *b as f32 / 4.,
            (*b + 1) as f32 / 4.
        );
    }
    if let Some(path) = a.get(9) {
        let w = ((x1 - x0) / step) as usize + 1;
        let h = ((z1 - z0) / step) as usize + 1;
        let mut px = vec![0u8; w * h * 3];
        for j in 0..h {
            for i in 0..w {
                let p = Vec2::new(x0 + i as f32 * step, z0 + j as f32 * step);
                let row = h - 1 - j;
                let c = if world.ground(p, 1000.).is_some() {
                    [90, 90, 90]
                } else {
                    [0, 0, 0]
                };
                px[(row * w + i) * 3..(row * w + i) * 3 + 3].copy_from_slice(&c);
            }
        }
        for p in seen.values() {
            let i = ((p.x - x0) / step).round() as isize;
            let j = ((p.z - z0) / step).round() as isize;
            if i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h {
                let row = h - 1 - j as usize;
                let at = (row * w + i as usize) * 3;
                px[at..at + 3].copy_from_slice(&[60, 200, 80]);
            }
        }
        let mut out = std::fs::File::create(path).map_err(|e| e.to_string())?;
        write!(out, "P6\n{w} {h}\n255\n").map_err(|e| e.to_string())?;
        out.write_all(&px).map_err(|e| e.to_string())?;
    }
    Ok(())
}
