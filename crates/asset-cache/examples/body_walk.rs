//! Private, read-only probe (re744): where the player's own body can walk
//! from a start point in a bundle, by the engine's movement rules.
//!
//! `body_walk <bundle.bin> <x> <y> <z> [<cx> <cz> <radius>]`
//!
//! Walks two legs from the start (every heading in 10° steps for 8 s, then
//! every heading for 30 s, original rules, 60 ticks per second) and prints
//! the farthest point from (`cx`, `cz`) any walk reached, and every final
//! point beyond `radius` of it.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};
use world_core::collision::{CollisionWorld, Player, Rules};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(&a[0]))?;
    let f = |i: usize| a[i].parse::<f32>().map_err(|_| "number");
    let start = Vec3::new(f(1)?, f(2)?, f(3)?);
    let (centre, radius) = if a.len() > 6 {
        (Vec2::new(f(4)?, f(5)?), f(6)?)
    } else {
        (start.truncate(), 40.)
    };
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
    let walk = |p: &mut Player, heading: f32, seconds: f32| {
        for _ in 0..(seconds * 60.) as usize {
            p.tick_with_rules(
                &world,
                Vec2::new(0., 1.),
                (heading, 1.),
                1. / 60.,
                &[],
                Rules::ORIGINAL,
            );
        }
    };
    let mut far = (0f32, Vec3::ZERO);
    let mut out = 0;
    for h1 in (0..36).map(|k| (k as f32 * 10.).to_radians()) {
        for h2 in (0..36).map(|k| (k as f32 * 10.).to_radians()) {
            let mut p = Player::new(start);
            walk(&mut p, h1, 8.);
            walk(&mut p, h2, 30.);
            // The entrance corridor (|x| < 3 m south of the room) is a way out.
            if std::env::var_os("BODY_WALK_SKIP_CORRIDOR").is_some()
                && (p.position.x - centre.x).abs() < 3.
                && p.position.z < centre.y - 30.
            {
                continue;
            }
            let d = Vec2::new(p.position.x, p.position.z).distance(centre);
            if d > far.0 {
                far = (d, p.position);
            }
            if d > radius {
                out += 1;
                if out <= 20 {
                    println!(
                        "  {:.0}° then {:.0}°: {:?} ({d:.1} m)",
                        h1.to_degrees(),
                        h2.to_degrees(),
                        p.position
                    );
                }
            }
        }
    }
    println!(
        "farthest {:.1} m at {:?}; {out} of 1296 walks end beyond {radius} m",
        far.0, far.1
    );
    Ok(())
}
