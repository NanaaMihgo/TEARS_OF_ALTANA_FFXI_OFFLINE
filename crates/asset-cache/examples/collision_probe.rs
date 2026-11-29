//! Private, read-only probe (re742): a bundle's collision along segments.
//!
//! `collision_probe <bundle.bin> <x0> <y0> <z0> <x1> <y1> <z1> [<samples>]`
//!
//! Prints the first collision hit along the segment, and, with `<samples>`,
//! the collision floors (height, normal y) under evenly spaced points.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(&args[0]))?;
    let v: Vec<f32> = args[1..7]
        .iter()
        .map(|s| s.parse().map_err(|_| "number"))
        .collect::<Result<_, _>>()?;
    let (a, b) = (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    match world.segment_hit(a, b) {
        Some(t) => println!("hit at t {t:.3}: {:?}", a + (b - a) * t),
        None => println!("clear"),
    }
    let n: usize = args.get(7).map_or(0, |s| s.parse().unwrap_or(0));
    for k in 0..n {
        let p = a + (b - a) * (k as f32 / (n.max(2) - 1) as f32);
        let g = world.ground(Vec2::new(p.x, p.z), p.y + 50.);
        println!(
            "  ({:.1}, {:.1}): {:?}",
            p.x,
            p.z,
            g.map(|g| (g.height, g.normal.y))
        );
    }
    Ok(())
}
