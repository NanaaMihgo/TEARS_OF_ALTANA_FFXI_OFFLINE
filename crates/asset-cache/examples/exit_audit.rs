//! Read-only ground/walking survey of an owned cache's candidate zone exit.
//! Coordinates are engine upward-Y. No asset bytes or captures are written.
use glam::{Vec2, Vec3};
use world_core::collision::{CollisionWorld, Player};

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(
        matches!(args.len(), 6 | 7),
        "exit_audit <bundle> <x> <y> <z> <dx> <dz> [approach-metres]"
    );
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&args[0]))
        .expect("validated owned bundle");
    let p: Vec<_> = args[1..]
        .iter()
        .map(|s| s.parse::<f32>().unwrap())
        .collect();
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    println!(
        "zone={:016x} bounds={:?}",
        bundle.zone,
        bundle.terrain.bounds()
    );
    let center = Vec3::new(p[0], p[1], p[2]);
    let forward = Vec3::new(p[3], 0., p[4]).normalize();
    let right = Vec3::new(-forward.z, 0., forward.x);
    println!("ground/standing survey: rows forward -12..12, columns lateral -8..8 (2m)");
    for along in -6..=6 {
        let row: Vec<_> = (-4..=4)
            .map(|side| {
                let pos = center + forward * (along * 2) as f32 + right * (side * 2) as f32;
                collision
                    .ground(Vec2::new(pos.x, pos.z), center.y + 2.)
                    .map_or("  --  ".into(), |hit| {
                        format!(
                            "{:5.1}{}",
                            hit.height,
                            if collision.can_stand(Vec3::new(pos.x, hit.height, pos.z), 0.3) {
                                ' '
                            } else {
                                '!'
                            }
                        )
                    })
            })
            .collect();
        println!("{:+3} {}", along * 2, row.join(" "));
    }
    let approach = p.get(5).copied().unwrap_or(12.);
    assert!(approach.is_finite() && (0.5..=12.).contains(&approach));
    let pos = center - forward * approach;
    let hit = collision
        .ground(Vec2::new(pos.x, pos.z), center.y + 2.)
        .expect("approach support");
    let mut player = Player::new(Vec3::new(pos.x, hit.height, pos.z));
    assert!(
        collision.can_stand(player.position, 0.3),
        "approach standing clearance"
    );
    let yaw = (-forward.x).atan2(-forward.z);
    let mut was_airborne = false;
    for tick in 0..480 {
        player.tick(&collision, Vec2::Y, yaw, 1. / 60.);
        if player.motion.airborne() != was_airborne {
            println!(
                "motion transition tick={} position={:?} motion={:?}",
                tick + 1,
                player.position,
                player.motion
            );
            was_airborne = player.motion.airborne();
        }
        if tick % 30 == 29 {
            println!(
                "tick={} position={:?} walked={:.3} motion={:?}",
                tick + 1,
                player.position,
                player.distance_walked,
                player.motion
            );
        }
    }
}
