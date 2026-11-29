//! The Temple of Uggalepih's Lightbringer access edits over a baked Temple
//! bundle, as `bake_jungle_access` makes them (support/temple_access.rs):
//!
//! `bake_temple_access <Temple bundle> <NEW bundle>`
//!
//! Closes the Guardian and Prelate door apertures with collision panels and
//! replaces the western stairwell and western descent with stone inclines,
//! then checks with the motor that neither door can be walked through, that
//! each door's arrival is walkable, and that both inclines are walked; writes
//! the new bundle only when every check holds. Every other field is carried.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::path::Path;
use world_core::collision::{CollisionWorld, Player};
use world_core::nation_mission::finale::lightbringer::{access, TEMPLE};

#[path = "support/temple_access.rs"]
mod temple_access;

fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
}

fn feet(w: &CollisionWorld, p: Vec3) -> Result<Vec3, String> {
    let hit = w
        .ground(Vec2::new(p.x, p.z), p.y + 1.)
        .ok_or(format!("no floor at {p:?}"))?;
    let actual = p.with_y(hit.height);
    if (hit.height - p.y).abs() > 1. || !w.can_stand(actual, 0.3) {
        return Err(format!("wrong floor or no room at {p:?} -> {actual:?}"));
    }
    Ok(actual)
}

fn walk(w: &CollisionWorld, start: Vec3, input: Vec2, yaw: f32, ticks: usize) -> Player {
    let mut p = Player::new(start);
    for _ in 0..ticks {
        p.tick(w, input, yaw, 1. / 60.);
    }
    p
}

fn check(bundle: &ExplorationBundle) -> Result<(), String> {
    let w = collision(bundle);
    for door in access::DOORS {
        for actor in [door.front, door.back] {
            let start = feet(
                &w,
                if actor == door.front {
                    door.outside
                } else {
                    door.inside
                },
            )?;
            let input = if actor == door.front {
                Vec2::NEG_X
            } else {
                Vec2::X
            };
            let p = walk(&w, start, input, 0., 120);
            if (p.position.x > door.panel_x) != (actor == door.front) {
                return Err(format!("the closed door {actor:08x} can be walked through"));
            }
            let arrival = feet(&w, door.destination(actor))?;
            let away = [input, Vec2::Y, Vec2::NEG_Y].into_iter().any(|d| {
                let p = walk(&w, arrival, d, 0., 60);
                p.distance_walked >= 2.5
                    && !p.motion.airborne()
                    && (p.position.x > door.panel_x) == (actor == door.back)
            });
            if !away {
                return Err(format!(
                    "the door {actor:08x}'s arrival {arrival:?} cannot be walked away from"
                ));
            }
        }
    }
    let start = feet(&w, Vec3::new(28., 0., -141.))?;
    let top = feet(&w, Vec3::new(24.5, 2., -141.))?;
    let d = top.xz() - start.xz();
    let p = walk(&w, start, Vec2::Y, (-d.x).atan2(-d.y), 60);
    if p.motion.airborne() || p.position.x > 25.5 || (p.position.y - 2.).abs() > 0.6 {
        return Err(format!(
            "the western stair incline is not walked: {start:?} -> {:?}",
            p.position
        ));
    }
    let start = feet(&w, Vec3::new(14., 2., -138.))?;
    let p = walk(&w, start, Vec2::Y, std::f32::consts::FRAC_PI_2, 300);
    if p.motion.airborne() || p.position.x > 9.5 {
        return Err(format!(
            "the western descent is not walked: {start:?} -> {:?}",
            p.position
        ));
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [input, output] = args.as_slice() else {
        return Err("bake_temple_access <Temple bundle> <NEW bundle>".into());
    };
    let output = Path::new(output);
    if output.exists() {
        return Err("output exists; never overwrite a bake".into());
    }
    let mut bundle = ExplorationBundle::read(Path::new(input))?;
    if bundle.zone != TEMPLE {
        return Err("not the Temple of Uggalepih's bundle".into());
    }
    temple_access::close_temple_doors(&mut bundle);
    temple_access::append_temple_stairs(&mut bundle)?;
    check(&bundle)?;
    bundle.write(output)?;
    println!(
        "PASS Temple access: doors closed, inclines walked; wrote {}",
        output.display()
    );
    Ok(())
}
