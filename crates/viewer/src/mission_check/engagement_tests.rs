use super::*;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::Authority,
    collision::CollisionWorld,
};

const TARGET: u32 = 0x01000044;

fn fixture(wall: bool) -> Host {
    let scene = 0xfed0_0000_0000_1020;
    let mut triangles = vec![
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
    ];
    if wall {
        triangles.extend([
            [[-3., 0., 0.4], [3., 3., 0.4], [3., 0., 0.4]],
            [[-3., 0., 0.4], [-3., 3., 0.4], [3., 3., 0.4]],
        ]);
    }
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 1,
                entity_slot: 1,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: TARGET,
                source_row: 1,
                name: "Diagnostic foe".into(),
                home: Vec3::new(0., 0.02, 30.5),
                radius: 0.3,
                height: 1.5,
                role: Role::Hostile,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let authority =
        Authority::new_area(CollisionWorld::new(triangles), Vec2::ZERO, scene, area).unwrap();
    let mut host = Host::diagnostic(authority);
    let selected = send(&mut host, Command::SelectTarget(Some(TARGET))).unwrap();
    if wall {
        assert!(!selected, "ordinary target selection must respect the wall");
    } else {
        assert!(selected);
        assert_eq!(
            host.state().engage_blocker(),
            Some(world_core::authority::ENGAGE_REFUSAL)
        );
    }
    host
}

#[test]
fn admission_approach_walks_actual_host_into_strict_three_dimensional_range() {
    let mut host = fixture(false);
    let before = host.checkpoint();
    let before_position = host.state().player.position;
    let before_walked = host.state().player.distance_walked;
    let ticks = approach_engagement(&mut host, TARGET).unwrap();
    assert!((1..=180).contains(&ticks));
    assert_eq!(
        host.state().clock.ticks(),
        before.clock.ticks() + u64::from(ticks)
    );
    assert!(host.state().player.distance_walked > before_walked);
    assert!(host.state().player.position.z > before_position.z);
    assert!(
        host.state()
            .player
            .position
            .distance(host.state().npcs[0].position)
            <= world_core::authority::ENGAGE_LIMIT - 0.5
    );
    assert_eq!(host.state().engage_blocker(), None);
    assert_eq!(host.state().career, before.career);
    assert_eq!(host.state().wallet, before.wallet);
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().scene,
        0xfed0_0000_0000_1020
    );
    assert_eq!(host.pending_exit(), None);
    assert!(send(&mut host, Command::Engage).unwrap());
}

#[test]
fn admission_approach_never_bypasses_a_wall_or_an_unrelated_blocker() {
    let mut host = fixture(true);
    let before = host.checkpoint();
    assert_eq!(host.state().selected_target, None);
    assert_eq!(approach_engagement(&mut host, TARGET).unwrap(), 0);
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.pending_exit(), None);
    assert!(!send(&mut host, Command::Engage).unwrap());

    let mut host = fixture(false);
    assert!(send(&mut host, Command::TogglePause).unwrap());
    let before = host.checkpoint();
    assert_eq!(approach_engagement(&mut host, TARGET).unwrap(), 0);
    assert_eq!(host.checkpoint(), before);
    assert!(!send(&mut host, Command::Engage).unwrap());
}
