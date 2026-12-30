//! Explicit offline inputs for otherwise missing actor state. These are
//! authored approximations using owned room anchors, not recovered spawns or
//! instructions to run unreachable entries. Never apply on an area switch.
use super::Request;
use engine::event::Player;
use glam::Vec3;

const STAR_SIBYL: u32 = 0x01098014;
const KARAHA_BARUHA: u32 = 0x01098015;
const STAR: Vec3 = Vec3::new(142.992, -12.999, -22.261);
const KARAHA: Vec3 = Vec3::new(144.063, -12.999, -19.724);
// Camera sightlines and the floor height established by later owned movement
// inform this offline-authored spacing and facing; these are not source spawns.
const OZTROJA_CAST: [(u32, Vec3); 3] = [
    (0x01098016, Vec3::new(-101.9, 72., 106.)),
    (0x01098017, Vec3::new(-97., 72., 105.)),
    (0x01098018, Vec3::new(-104., 72., 103.5)),
];

#[derive(Clone, Copy, Debug)]
struct Seed {
    actor: u32,
    position: Vec3,
    heading: f32,
    area: u16,
}
fn candidates(request: Request) -> Vec<Seed> {
    if request.zone != 152 || request.event != 44 {
        // A battlefield's scenes: their cast stands where the original
        // server keeps it (a walk from anywhere else may never end).
        let zone = request.zone as u16;
        return world_core::arenas::cast(zone, request.event)
            .into_iter()
            .map(|(actor, position, heading)| Seed {
                actor,
                position,
                heading,
                area: zone,
            })
            .collect();
    }
    let facing = |from: Vec3, to: Vec3| {
        let d = to - from;
        d.x.atan2(d.z)
    };
    let mut seeds = vec![
        Seed {
            actor: STAR_SIBYL,
            position: STAR,
            heading: facing(STAR, KARAHA),
            area: 169,
        },
        Seed {
            actor: KARAHA_BARUHA,
            position: KARAHA,
            heading: facing(KARAHA, STAR),
            area: 169,
        },
    ];
    let ajido = Vec3::new(-99.816, 72., 98.236);
    seeds.extend(OZTROJA_CAST.into_iter().map(|(actor, position)| Seed {
        actor,
        position,
        heading: facing(position, ajido),
        area: 151,
    }));
    seeds
}

pub(super) fn apply(
    request: Request,
    player: &mut Player,
    missing: &std::collections::HashSet<u32>,
) {
    if player.zone() != request.zone || player.event() != request.event {
        return;
    }
    for seed in candidates(request) {
        if missing.contains(&seed.actor)
            && player.seed_unplaced_actor(seed.actor, seed.position, seed.heading)
        {
            log::info!("engine-authored initial event pose: {}/{} actor={:08x} stage-area={} position={:?} heading={} provenance=owned-scene-anchor assignment=offline-authoring confidence=approximation; owned later movement takes precedence",request.zone,request.event,seed.actor,seed.area,seed.position,seed.heading);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(zone: u32, event: u16) -> Request {
        Request {
            zone,
            event,
            opening: false,
            params: None,
            mission: true,
            mission_receipt: None,
            table: None,
        }
    }
    #[test]
    fn event_staging_library_candidates_are_scoped_and_use_engine_coordinates_once() {
        assert!(candidates(request(152, 43)).is_empty());
        assert!(candidates(request(169, 44)).is_empty());
        assert!(candidates(request(242, 44)).is_empty());
        let seeds = candidates(request(152, 44));
        assert_eq!(seeds.len(), 5);
        assert_eq!(seeds[0].position, Vec3::new(142.992, -12.999, -22.261));
        assert_eq!(seeds[1].position, Vec3::new(144.063, -12.999, -19.724));
        for (seed, (actor, position)) in seeds[2..].iter().zip(OZTROJA_CAST) {
            assert_eq!(
                (seed.actor, seed.position, seed.area),
                (actor, position, 151)
            );
            assert!(seed.position.distance(Vec3::new(-343.405, -25.249, 41.482)) > 100.);
        }
        for (actor, other) in [(seeds[0], seeds[1]), (seeds[1], seeds[0])] {
            let forward = Vec3::new(actor.heading.sin(), 0., actor.heading.cos());
            assert!(forward.dot((other.position - actor.position).normalize()) > 0.99999);
        }
        // Pickup parameters retain exactly the same initial library policy;
        // they are not interpreted, changed, or replaced by this layer.
        let mut pickup = request(152, 44);
        pickup.params = Some([0, 3, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            candidates(pickup)
                .iter()
                .map(|s| s.actor)
                .collect::<Vec<_>>(),
            [
                STAR_SIBYL,
                KARAHA_BARUHA,
                0x01098016,
                0x01098017,
                0x01098018
            ]
        );
        assert_eq!(pickup.params.unwrap()[1], 3);
    }
    #[test]
    fn a_battlefield_scenes_cast_stands_in_the_arena() {
        let seeds = candidates(request(146, 32000));
        assert!(seeds.iter().any(|s| s.actor == 0x0109_224c));
        assert!(candidates(request(146, 5)).is_empty());
    }
    #[test]
    fn event_staging_applies_only_to_missing_actors_in_the_matching_runner() {
        use engine::event::{Actor, CameraView, Setup, ZoneData};
        use formats::event::{script, text, PLAYER_ACTOR};
        use std::{
            collections::{BTreeMap, HashSet},
            sync::Arc,
        };
        let block = |actor| script::Block {
            actor,
            entries: vec![
                script::Entry {
                    offset: 0,
                    id: 0xffff,
                },
                script::Entry { offset: 1, id: 44 },
            ],
            constants: vec![1000],
            code: vec![0, 0x1c, 0, 0x80, 0],
        };
        let data = ZoneData {
            zone: 152,
            script: Arc::new(script::ScriptFile {
                blocks: vec![block(PLAYER_ACTOR), block(STAR_SIBYL), block(KARAHA_BARUHA)],
            }),
            messages: Arc::new(text::MessageFile::from_strings(vec![])),
            effects: Arc::new(BTreeMap::new()),
            items: Arc::new(BTreeMap::new()),
        };
        let fallback = Vec3::new(500., 10., 500.);
        let actor = |id, spawned| Actor {
            id,
            name: String::new(),
            position: fallback,
            heading: 0.,
            spawned,
        };
        let mut player = Player::start(
            data,
            44,
            Setup {
                player: actor(PLAYER_ACTOR, false),
                female: false,
                actors: vec![actor(STAR_SIBYL, true), actor(KARAHA_BARUHA, true)],
                camera: CameraView {
                    eye: Vec3::Y,
                    target: Vec3::ZERO,
                    fov: 1.,
                    roll: 0.,
                },
                params: [0; 8],
            },
        )
        .unwrap();
        let missing = HashSet::from([STAR_SIBYL]);
        apply(request(151, 44), &mut player, &missing);
        assert_eq!(player.actor(STAR_SIBYL).unwrap().position, fallback);
        apply(request(152, 44), &mut player, &missing);
        assert_eq!(player.actor(STAR_SIBYL).unwrap().position, STAR);
        assert_eq!(
            player.actor(KARAHA_BARUHA).unwrap().position,
            fallback,
            "provided initial context must win even if its body had to be spawned"
        );
        assert!(player.actor(STAR_SIBYL).unwrap().hidden);
        assert_eq!(player.actor(PLAYER_ACTOR).unwrap().position, fallback);
        assert_eq!(player.player_commit(), None);
        player.step(1. / 60., &|_| None);
        apply(
            request(152, 44),
            &mut player,
            &HashSet::from([KARAHA_BARUHA]),
        );
        assert_eq!(
            player.actor(KARAHA_BARUHA).unwrap().position,
            fallback,
            "policy is not a per-stage teleport"
        );
    }
}
