//! re759: engaging a roamed field monster. The engage leash is measured
//! where the monster stands now, so a player in engage range of a monster
//! that roamed to its 10 m roaming leash is admitted even when farther than
//! the 16 m home range from its home. The fight then goes on wherever it
//! leads, until the two are `battle_group::CHASE_RANGE` apart.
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
    // The leash admits a fight there (an action on the monster may begin
    // one); Engage alone only holds the target until the player reaches
    // it (`engage_actions`).
    assert_eq!(h.state.encounter_target_blocker(ID), None);
    assert!(send(&mut h, Command::Engage));
    h.advance(1. / 60.).unwrap();
    assert!(h.state.practice.is_none());
    assert!(engage_actions::pending(&h.state).is_some());
    let mut fight = h.clone();
    assert!(engage_actions::provoke(
        &mut fight.state,
        crate::practice::Opponent::Area(ID)
    ));
    let mut h = fight;
    h.advance(1. / 60.).unwrap();
    assert!(h.state.practice.is_some_and(|r| r.active()));
    // A saved fight there is valid.
    let saved = h.checkpoint();
    let mut resumed = roaming();
    resumed.restore(saved).unwrap();
    assert!(resumed.state.practice.is_some_and(|r| r.active()));
    // Past the chase range the fight stops and the monster returns home.
    h.state.player.position = at - out * (crate::battle_group::CHASE_RANGE + 5.);
    h.advance(1. / 60.).unwrap();
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.outcome == crate::practice::Outcome::Stopped));
    h.advance(1. / 60.).unwrap();
    assert!(h.state.area_motion.returning(ID));
}

/// Tester report 0.142.0-rc14: a fight goes on wherever the player leads
/// it, well past the 16 m home range; a save taken out there resumes; and
/// the monster is back home once it gives up.
#[test]
fn a_fight_goes_on_far_from_the_monsters_home() {
    let mut h = roaming();
    h.state.player.position = HOME + Vec3::new(3., 0., 0.);
    assert!(send(&mut h, Command::SelectTarget(Some(ID))));
    assert!(engage_actions::provoke(
        &mut h.state,
        crate::practice::Opponent::Area(ID)
    ));
    // The player backs off along the open floor, the monster behind.
    for tick in 0..60 * 14 {
        h.state.player.position = HOME + Vec3::new(3. + tick as f32 * 2.5 / 60., 0., 0.);
        h.state.health.hp = h.state.resource_caps().hp;
        if let Some(round) = &mut h.state.practice {
            round.player_hp = h.state.health.hp;
            round.enemy_hp = crate::practice::Round::for_opponent(round.opponent, 100).enemy_hp;
        }
        h.advance(1. / 60.).unwrap();
        assert!(
            h.state.practice.is_some_and(|r| r.active()),
            "stopped at {}: {:?}, monster {:?}",
            h.state.player.position,
            h.state.practice,
            h.state.area_motion.pose(ID)
        );
    }
    let at = h.state.area_motion.pose(ID).unwrap().position;
    assert!(at.xz().distance(HOME.xz()) > 25., "{at}");
    // Spells and attacks are still taken on it there.
    assert_eq!(h.state.encounter_target_blocker(ID), None);
    let mut resumed = roaming();
    resumed.restore(h.checkpoint()).unwrap();
    assert!(resumed.state.practice.is_some_and(|r| r.active()));
    // Past the chase range it gives up and walks back.
    h.state.player.position = at + Vec3::new(-crate::battle_group::CHASE_RANGE - 5., 0., 0.);
    for _ in 0..2 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.area_motion.returning(ID));
    let mut resumed = roaming();
    resumed.restore(h.checkpoint()).unwrap();
    for host in [&mut h, &mut resumed] {
        // Out of its senses, so it stays home.
        for _ in 0..60 * 20 {
            host.advance(1. / 60.).unwrap();
        }
        let at = host.state.area_motion.pose(ID).unwrap().position;
        assert!(!host.state.area_motion.returning(ID), "{at}");
        assert!(at.xz().distance(HOME.xz()) <= crate::area_motion::ROAM_LEASH + 0.1);
    }
}

#[test]
fn a_far_target_reports_engage_range_not_the_home_range() {
    let mut h = roaming();
    h.state.player.position = HOME + Vec3::new(0., 0., 31.);
    assert!(send(&mut h, Command::SelectTarget(Some(ID))));
    assert_eq!(h.state.engage_blocker(), Some("Attack target beyond 30m"));
    assert!(!send(&mut h, Command::Engage));
    // Inside the engage limit nothing refuses it for its home.
    h.state.player.position = HOME + Vec3::new(0., 0., 25.);
    assert_eq!(h.state.encounter_target_blocker(ID), None);
    assert_eq!(h.state.engage_blocker(), None);
    // Beside it at home, engagement is unchanged.
    h.state.player.position = HOME + Vec3::new(1.5, 0., 0.);
    assert_eq!(h.state.engage_blocker(), None);
}

/// Tester report 0.141.0: a spell on a held (engaged, not yet fought)
/// target provokes it, and the player stays engaged on it.
#[test]
fn a_song_on_a_held_target_provokes_it() {
    use crate::{bard_catalog::SongId, pets::Target};
    const ENEMY: u32 = 0x0107c006;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    let song = SongId::new(368).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(&mut h, Command::LearnBardSong(song)));
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == ENEMY)
        .unwrap()
        .position;
    h.state.player.position = at + Vec3::new(0., 0., 8.);
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    for _ in 0..30 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.round_for_actor(ENEMY).is_none_or(|r| !r.active()));
    assert!(engage_actions::pending(&h.state).is_some());
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song,
            target: BardTarget::Hostile(Target::Enemy(ENEMY)),
        }
    ));
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.active() && r.opponent.npc_id() == ENEMY));
    assert_eq!(
        h.state.auto_attack,
        Some(crate::practice::Opponent::Area(ENEMY))
    );
    assert_eq!(engage_actions::pending(&h.state), None);
    // It knows of the song when the song reaches it, not before.
    let mut singing = 0;
    while h
        .state
        .bard_runtime
        .pending(crate::bard_music::Source::Player)
        .is_some()
    {
        assert!(h.state.aggro.unaware(ENEMY));
        h.advance(1. / 60.).unwrap();
        singing += 1;
        assert!(singing < 1200);
    }
    assert!(singing > 20 && !h.state.aggro.unaware(ENEMY));
    assert!(h.state.practice.is_some_and(|r| r.active()));
}

/// Tester report 0.142.0-rc14: Leaping Lizzy does come up in play. Her
/// placeholder is fought and defeated through the authority, its respawn
/// runs out, and within a fair number of rounds she stands in its place,
/// can be targeted and fought, and hides the placeholder.
#[test]
fn leaping_lizzy_comes_up_for_her_placeholder() {
    use crate::practice::{Opponent, Outcome};
    const LIZZY: u32 = 0x0106b17c;
    let (placeholder, chance) = crate::field_spawns::lottery(LIZZY).unwrap();
    assert_eq!((placeholder, chance), (0x0106b17b, 8));
    let actor = |id: u32, home: Vec3| {
        let row = crate::field_spawns::spawn(id).unwrap();
        Actor {
            id,
            source_row: row.source_row,
            name: row.name.clone(),
            role: Role::Hostile,
            home,
            radius: row.radius,
            height: row.height,
        }
    };
    let area = Definition::new_with_spawn(
        Binding {
            scene: 107,
            area_ordinal: 107,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![
            actor(placeholder, HOME),
            actor(LIZZY, HOME + Vec3::new(20., 0., 0.)),
        ],
        Vec3::ZERO,
    )
    .unwrap();
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
            [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
        ]),
        Vec2::ZERO,
        107,
        std::sync::Arc::new(area),
    )
    .unwrap()
    .with_roaming([]);
    // Wide Scan's list names her beside her placeholder only.
    assert_eq!(
        h.state.placeholder_of(placeholder).as_deref(),
        Some("Leaping Lizzy")
    );
    assert_eq!(h.state.placeholder_of(LIZZY), None);
    let mut defeats = 0;
    while !h.state.area_combat.lottery_up(LIZZY) {
        assert!(defeats < 120, "never up in {defeats} defeats");
        let at = h.state.area_motion.pose(placeholder).unwrap().position;
        h.state.player.position = at + Vec3::new(2., 0., 0.);
        assert!(engage_actions::provoke(
            &mut h.state,
            Opponent::Area(placeholder)
        ));
        h.advance(1. / 60.).unwrap();
        h.state.practice.as_mut().unwrap().finish(Outcome::Won);
        h.advance(1. / 60.).unwrap();
        defeats += 1;
        // Out of the way, and the five minutes run short.
        h.state.player.position = Vec3::new(-40., 0., -40.);
        for _ in 0..60 * 20 {
            // Once the body's fall is over.
            h.state.area_combat.hasten(u32::MAX, 30);
            h.advance(1. / 60.).unwrap();
            if h.state.area_combat.available(placeholder) {
                break;
            }
        }
        assert!(
            h.state.area_combat.available(placeholder),
            "the placeholder respawns"
        );
    }
    println!("Leaping Lizzy up after {defeats} defeats");
    h.advance(1. / 60.).unwrap();
    let at = h.state.area_motion.pose(LIZZY).unwrap().position;
    h.state.player.position = at + Vec3::new(2., 0., 0.);
    assert!(!send(&mut h, Command::SelectTarget(Some(placeholder))));
    assert!(send(&mut h, Command::SelectTarget(Some(LIZZY))));
    assert_eq!(h.state.encounter_target_blocker(LIZZY), None);
    // Tester report 0.142.0-rc17: a fight she gives up is no defeat. She
    // walks home in sight, keeps the placeholder hidden and can be fought
    // again (she vanished and stayed away).
    assert!(send(&mut h, Command::Engage));
    for _ in 0..30 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.practice.is_some_and(|r| r.active()));
    let mut gave_up = false;
    for _ in 0..60 * 60 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.player.position = Vec3::new(-55., 0., -55.);
        h.advance(1. / 60.).unwrap();
        gave_up |= h.state.area_motion.returning(LIZZY);
        assert!(h.state.npc_visible(LIZZY), "she stays in sight");
        assert!(!h.state.npc_visible(placeholder));
        if gave_up && h.state.area_combat.available(LIZZY) {
            break;
        }
    }
    assert!(gave_up, "she gives up the chase");
    assert!(h.state.area_combat.available(LIZZY));
    let at = h.state.area_motion.pose(LIZZY).unwrap().position;
    h.state.player.position = at + Vec3::new(2., 0., 0.);
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.encounter_target_blocker(LIZZY), None);
}

/// A tester's report: a monster stood at the top of a cliff for ever while
/// the player shot it from below. It comes down; and one that cannot reach
/// the player at all goes home.
#[test]
fn a_monster_held_at_a_cliff_comes_down_or_gives_up() {
    let build = |top: f32| {
        let mut h = roaming();
        let quad = |x0: f32, x1: f32, y0: f32, y1: f32| {
            [
                [[x0, y0, -60.], [x1, y1, 60.], [x1, y1, -60.]],
                [[x0, y0, -60.], [x0, y0, 60.], [x1, y1, 60.]],
            ]
        };
        // The monster's half at 0, the player's at `top`, a cliff between.
        h.state.collision = std::sync::Arc::new(CollisionWorld::new(
            quad(-60., 6., 0., 0.)
                .into_iter()
                .chain(quad(6., 6.01, 0., top))
                .chain(quad(6.01, 60., top, top)),
        ));
        for n in h.area_navigation.values_mut() {
            *n = crate::navigation::Navigator::with_radius(
                h.state.collision.clone(),
                HOME,
                Vec::new(),
                16.,
            );
        }
        h.state.player.position = HOME + Vec3::new(3., 0., 0.);
        assert!(send(&mut h, Command::SelectTarget(Some(ID))));
        assert!(engage_actions::provoke(
            &mut h.state,
            crate::practice::Opponent::Area(ID)
        ));
        h.state.player.position = Vec3::new(10., top, 15.);
        h
    };
    let run = |h: &mut Authority, ticks: usize| {
        let at = h.state.player.position;
        for _ in 0..ticks {
            h.state.player.position = at;
            h.state.auto_attack = None;
            h.state.health.hp = h.state.resource_caps().hp;
            if let Some(round) = &mut h.state.practice {
                round.player_hp = h.state.health.hp;
            }
            h.advance(1. / 60.).unwrap();
        }
    };
    let mut down = build(-12.);
    run(&mut down, 60 * 8);
    let at = down.state.area_motion.pose(ID).unwrap().position;
    assert!((at.y + 12.).abs() < 0.01, "{at}");
    assert!(down.state.practice.is_some_and(|r| r.active()));
    let mut up = build(12.);
    run(&mut up, 60 * 20);
    assert!(up.state.practice.is_some_and(|r| r.active()));
    run(&mut up, 60 * 14);
    assert!(up
        .state
        .practice
        .is_some_and(|r| r.outcome == crate::practice::Outcome::Stopped));
    assert!(up.state.area_motion.returning(ID));
    run(&mut up, 60 * 6);
    let at = up.state.area_motion.pose(ID).unwrap().position;
    assert!(at.distance(HOME) < 0.1, "{at}");
}
