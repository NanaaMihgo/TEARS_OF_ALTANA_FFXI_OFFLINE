//! re759: engaging a roamed field monster. The engage leash is measured
//! where the monster stands now, so a player in engage range of a monster
//! that roamed to its 10 m roaming leash is admitted even when farther than
//! the 16 m home range from its home; pursuit still ends (and the monster
//! returns home) once the player is out of both.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use glam::Vec3Swizzles;

const ID: u32 = 0x01064046;
const HOME: Vec3 = Vec3::new(0., 0., 15.);

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn roaming() -> Authority {
    let area = Definition::new_with_spawn(
        Binding {
            scene: 42,
            area_ordinal: 100,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: ID,
            source_row: 1,
            name: "Orcish Fodder".into(),
            role: Role::Hostile,
            home: HOME,
            radius: 0.3,
            height: 1.,
        }],
        Vec3::ZERO,
    )
    .unwrap();
    Authority::new_area(
        CollisionWorld::new([
            [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
            [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
        ]),
        Vec2::ZERO,
        42,
        std::sync::Arc::new(area),
    )
    .unwrap()
    .with_roaming([])
}
/// Advance until the monster rests (not on a leg) at least 7 m from home.
fn roamed(h: &mut Authority) -> Vec3 {
    for _ in 0..60 * 3600 {
        h.advance(1. / 60.).unwrap();
        let at = h.state.area_motion.pose(ID).unwrap().position;
        if at.xz().distance(HOME.xz()) >= 7. && !h.state.roam.moving(ID) {
            return at;
        }
    }
    panic!("the monster never roamed 7 m from home");
}

#[test]
fn a_roamed_field_monster_is_engaged_in_engage_range_beyond_its_home_range() {
    let mut h = roaming();
    let at = roamed(&mut h);
    assert!(h.state.battle_group.field_actor(ID, 42));
    // 9.5 m past the monster, straight out from its home: in engage range
    // of the monster, beyond the 16 m home range of its home.
    let out = (at - HOME).with_y(0.).normalize();
    let player = at + out * 9.5;
    assert!(player.xz().distance(HOME.xz()) > crate::area_combat::HOME_RANGE);
    h.state.player.position = player;
    assert!(send(&mut h, Command::SelectTarget(Some(ID))));
    assert_eq!(h.state.engage_blocker(), None);
    assert!(send(&mut h, Command::Engage));
    h.advance(1. / 60.).unwrap();
    assert!(h.state.practice.is_some_and(|r| r.active()));
    // A saved fight there is valid.
    let saved = h.checkpoint();
    let mut resumed = roaming();
    resumed.restore(saved).unwrap();
    assert!(resumed.state.practice.is_some_and(|r| r.active()));
    // Pursuit keeps its leash: out of home range and of engage range of
    // the monster, the fight stops and the monster returns home.
    h.state.player.position = HOME + out * 40.;
    h.advance(1. / 60.).unwrap();
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.outcome == crate::practice::Outcome::Stopped));
    h.advance(1. / 60.).unwrap();
    assert!(h.state.area_motion.returning(ID));
}

#[test]
fn a_far_target_reports_engage_range_not_the_home_range() {
    let mut h = roaming();
    h.state.player.position = HOME + Vec3::new(0., 0., 30.);
    assert!(send(&mut h, Command::SelectTarget(Some(ID))));
    assert_eq!(h.state.engage_blocker(), Some("Attack target beyond 10m"));
    assert!(!send(&mut h, Command::Engage));
    // Beside it at home, engagement is unchanged.
    h.state.player.position = HOME + Vec3::new(1.5, 0., 0.);
    assert_eq!(h.state.engage_blocker(), None);
}
