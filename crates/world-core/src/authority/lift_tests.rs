//! Lifts through the authority (`crate::lifts`): a body on the platform
//! rides it without falling, walks off at the landing it stands at, and a
//! closed landing gate keeps a body out of the empty shaft. The host clock
//! runs from the game's time, so the tests wait for a phase.
use super::*;
use crate::field_doors::Door;
use crate::lifts::{Catalog, Lift, ZoneLifts, CYCLE_TICKS};
use std::sync::Arc;

fn gate(z: f32, y: f32, tag: &[u8; 4]) -> Door {
    Door {
        id: 0,
        name: String::new(),
        tag: *tag,
        centre: Vec3::new(0., y, z),
        extent: Vec3::new(6., 2.8, 0.5),
        yaw: 0.,
        locked: false,
        opens: Vec::new(),
    }
}

/// A shaft at the origin (5 m square) with stops at 10 m (where the
/// platform starts) and -2 m; the upper landing beyond z = 2.5 at 10 m, the
/// lower landing beyond z = -3 at -2 m (half a metre of pit between it and
/// the shaft box, as in Metalworks), the pit floor everywhere else at
/// -2.6 m.
fn metalworks() -> Authority {
    let scene = crate::campaign::SOUTHERN_SAN_DORIA;
    let area = Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: 237,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: 0x010ed011,
                source_row: 16,
                name: "Guard".into(),
                home: Vec3::new(-30., -2.6, -30.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::new(0., 10., 6.),
        )
        .unwrap(),
    );
    let catalog = Arc::new(Catalog {
        zones: vec![ZoneLifts {
            zone: 237,
            lifts: vec![Lift {
                tag: *b"@6l0",
                centre: Vec3::new(0., 13., 0.),
                extent: Vec3::new(5., 31., 5.),
                yaw: 0.,
                stops: [10., -2.],
                ride: 480,
                gates: vec![(gate(2.8, 11., b"_6ls"), 0), (gate(-2.8, -1., b"_6lt"), 1)],
            }],
        }],
    });
    Authority::new_area(
        CollisionWorld::new([
            [[-40., -2.6, -40.], [40., -2.6, 40.], [40., -2.6, -40.]],
            [[-40., -2.6, -40.], [-40., -2.6, 40.], [40., -2.6, 40.]],
            [[-20., 10., 2.5], [20., 10., 40.], [20., 10., 2.5]],
            [[-20., 10., 2.5], [-20., 10., 40.], [20., 10., 40.]],
            [[-20., -2., -40.], [20., -2., -3.], [20., -2., -40.]],
            [[-20., -2., -40.], [-20., -2., -3.], [20., -2., -3.]],
        ]),
        Vec2::new(0., 6.),
        scene,
        area,
    )
    .unwrap()
    .with_lifts(catalog)
}

fn walk(host: &mut Authority, yaw: f32, ticks: usize) {
    host.state.player.heading = yaw;
    let bytes = Request {
        sequence: host.next_sequence(),
        command: Command::Input {
            movement: Vec2::Y,
            yaw,
        },
    }
    .encode()
    .unwrap();
    host.receive(&bytes).unwrap();
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
    let bytes = Request {
        sequence: host.next_sequence(),
        command: Command::Input {
            movement: Vec2::ZERO,
            yaw,
        },
    }
    .encode()
    .unwrap();
    host.receive(&bytes).unwrap();
}

fn wait_until(host: &mut Authority, tick: u64) {
    while host.state.clock.ticks() < tick {
        host.advance(1. / 60.).unwrap();
    }
}

/// Wait until the platform has stood at `stop` for 10 ticks (the host
/// clock runs from the game's time, so a ride may be under way).
fn stand_at(host: &mut Authority, stop: u64) -> u64 {
    loop {
        let t = host.state.clock.ticks();
        if (t / CYCLE_TICKS) % 2 == stop && t % CYCLE_TICKS == 490 {
            return t;
        }
        host.advance(1. / 60.).unwrap();
    }
}

#[test]
fn a_body_on_the_platform_rides_it_down_and_walks_off() {
    let mut host = metalworks();
    let stood = stand_at(&mut host, 0);
    host.state.player = crate::collision::Player::new(Vec3::new(0., 10., 0.));
    let hp = host.state.health.hp;
    // Standing at the top: no fall into the shaft below.
    wait_until(&mut host, stood + 60);
    assert!((host.state.player.position.y - 10.).abs() < 1e-3);
    assert!(!host.state.player.motion.airborne());
    // It walks about the platform without falling.
    walk(&mut host, std::f32::consts::FRAC_PI_2, 10);
    assert!((host.state.player.position.y - 10.).abs() < 1e-3);
    // The ride down: half way, then at the bottom stop.
    let start = stood - stood % CYCLE_TICKS + CYCLE_TICKS;
    wait_until(&mut host, start + 240);
    let y = host.state.player.position.y;
    assert!((y - 4.).abs() < 0.1, "half way down at {y}");
    wait_until(&mut host, start + 500);
    assert!((host.state.player.position.y + 2.).abs() < 1e-3);
    assert_eq!(host.state.health.hp, hp, "no fall on the ride");
    // The bottom gate is open now: it walks out onto the lower landing
    // over the gap between the shaft and the landing's edge.
    walk(&mut host, 0., 90);
    let p = host.state.player.position;
    assert!(p.z < -3.5, "out through the bottom gate at {p}");
    assert!((p.y + 2.).abs() < 1e-3, "on the lower landing at {p}");
    assert!(!host.state.player.motion.airborne());
}

#[test]
fn the_top_gate_holds_a_body_out_of_the_empty_shaft_and_opens_with_the_platform() {
    let mut host = metalworks();
    let stood = stand_at(&mut host, 0);
    host.state.player = crate::collision::Player::new(Vec3::new(0., 10., 6.));
    // The platform stands at the top: walk onto it (toward -z).
    walk(&mut host, 0., 54);
    let p = host.state.player.position;
    assert!(
        p.z < 2. && (p.y - 10.).abs() < 1e-3,
        "on the platform at {p}"
    );
    // Back to the landing, and wait for the platform to leave.
    walk(&mut host, std::f32::consts::PI, 60);
    assert!(host.state.player.position.z > 3.5);
    wait_until(&mut host, stood - stood % CYCLE_TICKS + CYCLE_TICKS + 10);
    walk(&mut host, 0., 120);
    let p = host.state.player.position;
    assert!(
        p.z > 2.5 && (p.y - 10.).abs() < 1e-3,
        "held at the gate at {p}"
    );
}
