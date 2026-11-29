//! Read-only floor checks at explicit authored/sourced poses. Unlike a top-down
//! survey, this never adopts a roof or unrelated floor far from the stated Y.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};
use std::{io::Read, path::Path};
use world_core::collision::CollisionWorld;
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    // Travellers use the collision motor's standing rule. Stationary actor
    // homes also require their entire footprint to remain on the stated floor.
    let player = args.first().is_some_and(|a| a == "--player");
    if player {
        args.remove(0);
    }
    let radius = if args.first().is_some_and(|a| a == "--radius") {
        args.remove(0);
        if args.is_empty() {
            return Err("--radius requires metres".into());
        }
        let radius = args
            .remove(0)
            .parse::<f32>()
            .map_err(|_| "Invalid standing radius")?;
        if !radius.is_finite() || !(0.1..=2.).contains(&radius) {
            return Err("Standing radius must be0.1..2m".into());
        }
        radius
    } else {
        0.3
    };
    if args.len() != 2 {
        return Err(
            "ground_points [--player] [--radius metres] <bundle> <points.tsv>; rows: label x y z"
                .into(),
        );
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut bytes = Vec::new();
    std::fs::File::open(&args[1])
        .map_err(|e| e.to_string())?
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("Point plan exceeds 64 KiB".into());
    }
    let source = std::str::from_utf8(&bytes).map_err(|_| "Point plan must be UTF-8")?;
    println!(
        "scene={:016x} bounds={:?}",
        bundle.zone,
        bundle.terrain.bounds()
    );
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let row = line.split_whitespace().collect::<Vec<_>>();
        if row.len() != 4 {
            return Err("Point needs label and three coordinates".into());
        }
        let n = |i: usize| row[i].parse::<f32>().map_err(|e| e.to_string());
        let p = Vec3::new(n(1)?, n(2)?, n(3)?);
        if !p.is_finite() || p.abs().max_element() > 1_000_000. {
            return Err("Invalid point".into());
        }
        if let Some(hit) = world.ground(Vec2::new(p.x, p.z), p.y + 2.) {
            let feet = Vec3::new(p.x, hit.height, p.z);
            println!(
                "{}\t{:.6}\t{:.6}\t{:.6}\t{}\t{:.6}",
                row[0],
                feet.x,
                feet.y,
                feet.z,
                world.can_stand(feet, radius)
                    && (feet.y - p.y).abs() <= 2.
                    && (player
                        || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                            .iter()
                            .all(|offset| world
                                .ground(Vec2::new(feet.x, feet.z) + *offset * radius, feet.y + 0.1)
                                .is_some_and(|hit| (hit.height - feet.y).abs() <= 0.1))),
                feet.y - p.y
            );
        } else {
            println!("{}\tNO_SUPPORT", row[0]);
        }
    }
    Ok(())
}
