//! Every battlefield's start on the install's own collision: the character
//! can stand there, away from the monsters, and walk to them.
use glam::{Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
use world_core::collision::{CollisionWorld, Player};
use world_core::{arenas, landscapes, navigation::Reach};

/// The authored homes of the area plans' hostiles.
fn homes() -> BTreeMap<u32, Vec3> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe/world");
    let mut out = BTreeMap::new();
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if !path.to_string_lossy().ends_with(".area-plan") {
            continue;
        }
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if let [id, "hostile", x, y, z, ..] = f[..] {
                let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap();
                let at = [x, y, z].map(|v| v.parse().unwrap());
                out.insert(id, Vec3::from(at));
            }
        }
    }
    out
}

fn across(to: Vec3, from: Vec3) -> glam::Vec2 {
    glam::Vec2::new(to.x - from.x, to.z - from.z)
}

/// The input that walks along `to` (the camera at yaw 0 looks along -Z).
fn ahead(to: glam::Vec2) -> glam::Vec2 {
    glam::Vec2::new(to.x, -to.y).normalize()
}

#[test]
fn owned_battlefields_start_on_their_arenas_floor() {
    let Some(root) = owned_tests::install() else {
        return;
    };
    let root = std::path::Path::new(&root);
    let tables = formats::ftable::FileTables::open(root).unwrap();
    let mut fights: BTreeMap<u16, Vec<(String, Vec<Vec3>)>> = BTreeMap::new();
    for f in world_core::bcnm::table() {
        let spots = f.spots().collect();
        fights
            .entry(f.zone)
            .or_default()
            .push((f.key.clone(), spots));
    }
    let homes = homes();
    let catalog = world_core::battle_group::builtin().unwrap();
    for m in arenas::MISSIONS {
        let f = catalog.current(m.formation).unwrap();
        // The later nations' last fights have monsters in no area plan yet.
        let spots: Vec<Vec3> = f
            .members
            .iter()
            .filter_map(|id| homes.get(id).copied())
            .collect();
        if spots.is_empty() {
            println!("{}: its monsters are in no plan", f.key);
            continue;
        }
        fights
            .entry(f.area)
            .or_default()
            .push((f.key.clone(), spots));
    }
    let mut bad = Vec::new();
    for (zone, list) in fights {
        let slot = formats::ftable::zone_slot(u32::from(zone));
        let file = tables.resolve(slot).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file)).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let world = CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        // The area's own walking rule.
        let world = match landscapes::VERIFIED.iter().find(|l| l.area == zone) {
            Some(l) => world.for_scene(l.scene),
            None => world,
        };
        for (key, spots) in list {
            // San d'Oria 9-1's birds are fought in the field, in no arena: the
            // character is set down eight yalms from the first of them
            // (`State::battlefield_destination`).
            if zone == 105 {
                let beside = [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X].map(|v| v * 8.);
                let stands = beside.into_iter().any(|by| {
                    let at = spots[0] + by;
                    world.ground(at.xz(), at.y + 0.6).is_some_and(|g| {
                        (g.height - at.y).abs() <= 0.6 && world.can_stand(at.with_y(g.height), 0.3)
                    })
                });
                if !stands {
                    bad.push(format!("{zone} {key}: no floor beside the monsters"));
                }
                continue;
            }
            let placed = arenas::place(&world, zone, &spots, |_| false)
                .map(|p| (p, "start"))
                .or_else(|| arenas::ring(&world, zone, &spots, |_| false).map(|p| (p, "ring")));
            let Some(((at, _), how)) = placed else {
                bad.push(format!("{zone} {key}: no start"));
                continue;
            };
            let near = spots
                .iter()
                .map(|s| s.distance(at))
                .fold(f32::MAX, f32::min);
            // In steps of three yalms, then of one for a narrow way.
            let walk = [3., 1.].into_iter().find_map(|cell| {
                spots.iter().find_map(|goal| {
                    Reach::by_player_toward(&world, at, *goal, &[], cell, (400., 400_000))
                        .distance_to(*goal)
                })
            });
            // The grid can stop on rough ground which the character walks
            // over: the walk itself, straight on.
            let walk = walk.or_else(|| {
                let mut player = Player::new(at);
                for _ in 0..60 * 60 {
                    let to = across(spots[0], player.position);
                    if to.length() < 4. {
                        return Some(player.distance_walked);
                    }
                    player.tick(&world, ahead(to), 0., 1. / 60.);
                }
                println!("{zone} {key}: stopped at {}", player.position);
                None
            });
            for e in arenas::EXITS.iter().filter(|e| e.0 == zone) {
                let circle = Vec3::from(e.3);
                if circle.distance(at) < 40. {
                    let mut player = Player::new(at);
                    for _ in 0..30 * 60 {
                        let to = across(circle, player.position);
                        if to.length() < 2. {
                            break;
                        }
                        player.tick(&world, ahead(to), 0., 1. / 60.);
                    }
                    if across(circle, player.position).length() > 2.5 {
                        bad.push(format!(
                            "{zone} {key}: no way back to the circle {circle} from {at}, at {}",
                            player.position
                        ));
                    }
                }
            }
            println!("{zone} {key}: {how} {at:.1}, {near:.0} m off, walk {walk:.0?}");
            if near < 15. || walk.is_none() {
                bad.push(format!("{zone} {key}: {near:.0} m, walk {walk:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
