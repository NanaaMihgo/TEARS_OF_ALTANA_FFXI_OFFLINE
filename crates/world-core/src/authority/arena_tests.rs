//! A mission's fight in its arena, from the way in to the way out, on Balga's
//! Dais' own places (the floors are synthetic).
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use crate::arenas;
use crate::other_nations::Nation;

const DAIS: u16 = 146;
const FORMATION: u32 = 3;
const CIRCLE: u32 = 0x0109_2241;
const EXIT: u32 = 0x0109_2242;
const DRAGON: u32 = 0x0109_2001;
const EYE: u32 = 0x0109_2002;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// A Bastok character at the Burning Circle with the rank 2 fight before
/// them.
fn dais() -> Authority {
    arena_actions::UNCAPPED.set(false);
    let scene = crate::battle_group::builtin()
        .unwrap()
        .current(FORMATION)
        .unwrap()
        .scene;
    let entrance = Vec3::new(5., 0., 10.);
    let exit = Vec3::from(arenas::EXITS.iter().find(|e| e.1 == EXIT).unwrap().3);
    let actor = |id: u32, home: Vec3, role| Actor {
        id,
        source_row: id & 1023,
        name: format!("Fixture {id}"),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let area = Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: DAIS,
            entity_slot: 6720 + u32::from(DAIS),
            entity_source: 91,
            area_source: 92,
        },
        vec![
            actor(CIRCLE, entrance, Role::Interactable),
            // Authored for the solo trial that borrows it, in another place.
            actor(EXIT, Vec3::new(18., 0., 18.), Role::Interactable),
            actor(DRAGON, Vec3::new(-140., exit.y, -220.), Role::Hostile),
            actor(EYE, Vec3::new(-134., exit.y, -220.), Role::Hostile),
        ],
        entrance + Vec3::Z * 2.,
    )
    .unwrap();
    let floor = |c: Vec3, r: f32| {
        [
            [[-r, 0., -r], [r, 0., r], [r, 0., -r]],
            [[-r, 0., -r], [-r, 0., r], [r, 0., r]],
        ]
        .map(|t| t.map(|p| (Vec3::from(p) + c).to_array()))
    };
    let collision = CollisionWorld::new(
        floor(entrance, 20.)
            .into_iter()
            .chain(floor(Vec3::new(-140., exit.y, -190.), 75.)),
    );
    let mut h = Authority::new_area(
        collision,
        area.spawn().unwrap().xz(),
        scene,
        std::sync::Arc::new(area),
    )
    .unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::Bastok,
    )
    .unwrap();
    h.state.other_nations = at_the_fight();
    nation_event_actions::refresh_pages(&mut h.state);
    h
}

fn at_the_fight() -> crate::other_nations::State {
    let mut s = crate::other_nations::State::default();
    s.adopt(Nation::Bastok).unwrap();
    for _ in 0..200 {
        if crate::nation_events::step_formation(s) == Some(FORMATION) {
            return s;
        }
        assert!(s.perform_step(Nation::Bastok).is_some());
    }
    panic!("the rank 2 fight is not reached");
}

fn enter() -> Authority {
    let mut h = dais();
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.battlefield_entry_blocker(), None);
    assert!(send(&mut h, Command::EnterBattlefield));
    h
}

fn walk_to(h: &mut Authority, at: Vec3) {
    h.state.player = Player::new(at);
    h.advance(1. / 60.).unwrap();
}

fn cue(h: &State) -> Option<(u16, u16, [i32; 8])> {
    h.maw_event.map(|(z, e, _, p)| (z, e, p.unwrap()))
}

#[test]
fn a_mission_fight_starts_in_the_tunnel_with_its_scene_and_its_cap() {
    let mut h = dais();
    // A character over the cap: the fight brings them down to it.
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    h.state.career.award(u32::MAX / 2, rules).unwrap();
    let level = |h: &Authority| {
        let c = h.state.career;
        c.progress(crate::jobs::Job::Warrior, rules).unwrap().level
    };
    let own = level(&h);
    assert!(own > 25);
    h.state.health.hp = h.state.resource_caps().hp;
    assert!(send(&mut h, Command::Interact));
    assert!(send(&mut h, Command::EnterBattlefield));
    let start = arenas::start(DAIS, &[Vec3::new(-140., -56., -220.)]).unwrap();
    assert!(h.state.player.position.distance(start) < 4.);
    assert!(h.state.arena_wait.is_some());
    assert!(!h.state.battle_group.active(), "time to prepare");
    assert_eq!(
        cue(&h.state),
        Some((DAIS, arenas::ENTRY, [0, 0, 0, 0, 0, 0, 0, 1]))
    );
    assert_eq!(level(&h), 25);
    // The monsters stand there, and are not fought from the tunnel.
    assert!(h.state.npc_visible(DRAGON) && h.state.npc_visible(EYE));
    assert!(!send(&mut h, Command::EnterBattlefield));
    for _ in 0..120 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.arena_wait.is_some() && !h.state.battle_group.active());
    // Coming near begins it, in the place the character has reached.
    let near = Vec3::new(-140., start.y, -202.);
    walk_to(&mut h, near);
    assert!(h.state.arena_wait.is_none() && h.state.battle_group.active());
    assert!(h.state.player.position.distance(near) < 1.);
    assert_eq!(h.state.battle_group.formation_id(), Some(FORMATION));
    assert_eq!(level(&h), 25);
    // The save opens again.
    let saved = h.checkpoint();
    assert_eq!(saved.career.level_cap(), None);
    let mut fresh = dais();
    fresh.restore(saved.clone()).unwrap();
    assert_eq!(fresh.checkpoint(), saved);
}

/// The arenas that also hold a repeatable circuit hide its monsters; a
/// mission's own stay in sight while its character walks up to them.
#[test]
fn a_mission_s_opponents_stand_in_an_arena_with_a_circuit() {
    use crate::qubia_challenge as circuit;
    let f = crate::battle_group::builtin().unwrap().current(4).unwrap();
    let actor = |id: u32, home: Vec3, role| Actor {
        id,
        source_row: id & 1023,
        name: format!("Fixture {id}"),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let circle = Vec3::new(0., 0., 24.);
    let mut actors = vec![actor(circuit::ENTRY_ACTOR, circle, Role::Interactable)];
    for (i, id) in f.members.iter().enumerate() {
        actors.push(actor(
            *id,
            Vec3::new(i as f32 * 2., 0., -10.),
            Role::Hostile,
        ));
    }
    let area = Definition::new_with_spawn(
        Binding {
            scene: f.scene,
            area_ordinal: circuit::AREA,
            entity_slot: 6720 + u32::from(circuit::AREA),
            entity_source: 91,
            area_source: 92,
        },
        actors,
        circle + Vec3::Z * 2.,
    )
    .unwrap();
    let floor = [
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
    ];
    let mut h = Authority::new_area(
        CollisionWorld::new(floor),
        area.spawn().unwrap().xz(),
        f.scene,
        std::sync::Arc::new(area),
    )
    .unwrap();
    h.state.qubia_challenge_available = true;
    let boss = f.members[0];
    assert!(!h.state.npc_visible(boss), "the circuit is not under way");
    h.state.arena_wait = Some(arena_actions::Waiting {
        formation: 4,
        wake: 21.,
    });
    assert!(h.state.npc_visible(boss));
}

#[test]
fn an_arena_has_no_line_that_ends_the_fight() {
    let mut h = enter();
    let y = h.state.player.position.y;
    walk_to(&mut h, Vec3::new(-140., y, -202.));
    assert!(h.state.battle_group.active());
    h.state.health.hp = h.state.resource_caps().hp;
    // All the way back into the tunnel, and beyond the old 16 yalm bound.
    let mut at = h.state.player.position;
    while at.z < -145. {
        at.z += 1.;
        h.state.player.position = at;
        h.advance(1. / 60.).unwrap();
        assert!(h.state.battle_group.active(), "ended at {at}");
        assert!(h.state.player.position.y < -50., "carried away");
    }
}

#[test]
fn the_circle_inside_the_arena_leads_out() {
    for fighting in [false, true] {
        let mut h = enter();
        if fighting {
            let y = h.state.player.position.y;
            walk_to(&mut h, Vec3::new(-140., y, -202.));
            assert!(h.state.battle_group.active());
        }
        // The character walks back to the circle and examines it.
        h.advance(1. / 60.).unwrap();
        assert!(h.state.npc_visible(EXIT));
        let circle = Vec3::from(arenas::EXITS.iter().find(|e| e.1 == EXIT).unwrap().3);
        h.state.player = Player::new(circle - Vec3::Z);
        let position = h.state.player.position;
        assert!(send(&mut h, Command::Interact));
        assert_eq!(cue(&h.state).unwrap().1, arenas::LEAVE);
        // "Stay" changes nothing.
        assert!(h.state.event_answer.is_some());
        event_answer_actions::answer(&mut h.state, DAIS, arenas::LEAVE, true, 0, 0);
        assert_eq!(h.state.player.position, position);
        assert_eq!(h.state.battle_group.active(), fighting);
        assert!(send(&mut h, Command::Interact));
        event_answer_actions::answer(&mut h.state, DAIS, arenas::LEAVE, true, arenas::RUN_AWAY, 0);
        for _ in 0..3 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(!h.state.battle_group.active() && h.state.arena_wait.is_none());
        assert!(h.state.player.position.distance(Vec3::new(5., 0., 10.)) < 8.);
        assert_eq!(h.state.other_nations, at_the_fight(), "nothing is won");
        assert_eq!(h.state.career.level_cap(), None, "the cap is lifted");
    }
}

#[test]
fn a_win_shows_its_scene() {
    let mut h = enter();
    let y = h.state.player.position.y;
    walk_to(&mut h, Vec3::new(-140., y, -202.));
    let mut rounds = h.state.battle_group.rounds(h.state.practice);
    for round in rounds.iter_mut().flatten().skip(1) {
        round.finish(crate::practice::Outcome::Won);
        h.state.battle_group.update_enemy(*round);
    }
    h.state
        .practice
        .as_mut()
        .unwrap()
        .finish(crate::practice::Outcome::Won);
    let room = arena_actions::Room::open(&h.state).unwrap().unwrap();
    room.win_scene(&mut h.state);
    let (zone, event, params) = cue(&h.state).unwrap();
    assert_eq!((zone, event), (DAIS, arenas::WIN));
    assert_eq!((params[0], params[4], params[5]), (1, 146, 0));
}
