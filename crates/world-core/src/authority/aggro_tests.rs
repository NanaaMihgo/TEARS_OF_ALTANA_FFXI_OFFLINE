//! re774: field monster aggression and linking through the host. The
//! actors are West Ronfaure's LandSandBoat field spawns (their entity ids
//! and names), placed on a flat analytical floor.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role},
    party_battle::Order,
    practice::{Opponent, Outcome},
    session_rules::Rules,
};

const SCENE: u64 = 42;
/// Three Orcish Fodder of one camp (levels 7, 7, 6): aggressive, sight,
/// linking (family 63).
const ORC: u32 = 0x0106_4084;
const ORC2: u32 = 0x0106_4087;
const ORC3: u32 = 0x0106_408a;
/// A Wild Rabbit: never aggressive, never links.
const RABBIT: u32 = 0x0106_4009;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn step(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn on() -> Rules {
    Rules::DEFAULT.with_aggression(true)
}

/// A level-`level` player at the origin; each actor at its home, facing
/// +z (heading 0). The ordinary ambient roster is available.
pub(super) fn field(level: u8, actors: &[(u32, &str, Vec3)], rules: Rules) -> Authority {
    field_in(100, level, actors, rules)
}
pub(super) fn field_in(
    zone: u16,
    level: u8,
    actors: &[(u32, &str, Vec3)],
    rules: Rules,
) -> Authority {
    let source = bard_actions::tests::enfeebling_fixture(level, true, false, false);
    let actors = actors
        .iter()
        .enumerate()
        .map(|(i, &(id, name, home))| Actor {
            id,
            source_row: i as u32 + 1,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: zone,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            actors,
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-80., 0., -80.], [80., 0., 80.], [80., 0., -80.]],
            [[-80., 0., -80.], [-80., 0., 80.], [80., 0., 80.]],
        ]),
        Vec2::ZERO,
        SCENE,
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap()
    .with_ambient_content(true)
    .unwrap()
    .with_session_rules(rules);
    let fresh = h.checkpoint();
    let mut cp = source.checkpoint();
    cp.area_identity = fresh.area_identity;
    cp.area_combat = fresh.area_combat;
    cp.area_motion = fresh.area_motion;
    cp.practice = None;
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    cp.poison = Default::default();
    {
        let cp = cp.data_mut();
        cp.party_abilities
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.abilities,
                true,
            )
            .unwrap();
    }
    cp.party_battle.set_order(Order::Hold);
    h.restore(cp).unwrap();
    h
}
/// Engage `id` and act on it: a held target (`engage_actions`) is
/// provoked the way a first action on it would.
fn engage_and_act(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    if let Some(opponent) = engage_actions::pending(&h.state) {
        assert!(engage_actions::provoke(&mut h.state, opponent));
    }
}
pub(super) fn fighting(h: &Authority, id: u32) -> bool {
    h.state.round_for_actor(id).is_some_and(|r| r.active())
}
fn focus(h: &Authority) -> Option<u32> {
    h.state
        .practice
        .filter(|r| r.active())
        .map(|r| r.opponent.npc_id())
}

#[test]
fn an_aggressive_monster_that_sees_the_player_engages_after_the_grace() {
    // 8 m ahead of the orc, inside its sight cone.
    let mut h = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))], on());
    // The arrival grace: nothing for the first seconds.
    step(&mut h, crate::aggro::GRACE_TICKS - 10);
    assert_eq!(focus(&h), None);
    step(&mut h, 10 + crate::aggro::SCAN_TICKS as u32 + 1);
    assert_eq!(focus(&h), Some(ORC));
    // The player is not made to swing; the orc attacks.
    assert_eq!(h.state.auto_attack, None);
    let hp = h.state.health.hp;
    step(&mut h, 60 * 20);
    assert!(h.state.health.hp < hp, "the orc never hit");
    // The player engages it back the ordinary way.
    assert!(send(&mut h, Command::SelectTarget(Some(ORC))));
    assert!(send(&mut h, Command::Engage));
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(ORC)));
}

#[test]
fn aggression_is_off_by_default_and_by_the_rule() {
    for rules in [
        Rules::DEFAULT,
        Rules::new(200, 200, 200, 100, 100, 100, 100),
    ] {
        let mut h = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))], rules);
        step(&mut h, 60 * 15);
        assert_eq!(focus(&h), None);
    }
    // Turning it on mid-session starts a grace, then it engages.
    let mut h = field(
        5,
        &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))],
        Rules::DEFAULT,
    );
    step(&mut h, 60 * 10);
    h.set_session_rules(on());
    step(&mut h, crate::aggro::GRACE_TICKS - 5);
    assert_eq!(focus(&h), None);
    step(&mut h, 60);
    assert_eq!(focus(&h), Some(ORC));
}

#[test]
fn sight_needs_the_cone_range_and_line_of_sight_and_non_aggressors_never_engage() {
    // Behind a sight-detector (it faces +z, the player is at -z of it).
    let mut h = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., 6.))], on());
    step(&mut h, 60 * 15);
    assert_eq!(focus(&h), None, "seen from behind");
    // Ahead but beyond its 15 m sight.
    let mut h = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -16.))], on());
    step(&mut h, 60 * 15);
    assert_eq!(focus(&h), None, "seen beyond sight range");
    // A rabbit right beside the player never aggroes.
    let mut h = field(1, &[(RABBIT, "Wild Rabbit", Vec3::new(0., 0., -2.))], on());
    step(&mut h, 60 * 15);
    assert_eq!(focus(&h), None, "a rabbit aggroed");
}

#[test]
fn a_monster_that_checks_too_weak_leaves_the_player_alone_unless_resting() {
    let mut h = field(20, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))], on());
    assert_eq!(h.state.enemy_difficulty(ORC), Some("Too weak"));
    step(&mut h, 60 * 15);
    assert_eq!(focus(&h), None);
    // Resting draws it whatever the level.
    h.state.health.hp -= 10;
    assert!(send(&mut h, Command::Rest));
    assert!(h.state.health.resting.is_some());
    step(&mut h, 60 * 2);
    assert_eq!(focus(&h), Some(ORC));
    assert!(
        h.state.health.resting.is_none(),
        "the aggro woke the player"
    );
}

#[test]
fn linking_kin_join_a_fight_the_player_starts_and_park_beside_the_focus() {
    let camp = [
        (ORC, "Orcish Fodder", Vec3::new(0., 0., 6.)),
        (ORC2, "Orcish Fodder", Vec3::new(2., 0., 2.)),
        (ORC3, "Orcish Fodder", Vec3::new(-2., 0., 2.)),
    ];
    // The orcs face away from the player (+z): no sight aggro; the player
    // pulls the one ahead of the other two (sight-only linkers link only
    // to kin they face).
    let mut off = field(5, &camp, Rules::DEFAULT);
    let mut h = field(5, &camp, on());
    for h in [&mut off, &mut h] {
        // Past the arrival grace (no link is called during it).
        step(h, crate::aggro::GRACE_TICKS + 1);
        engage_and_act(h, ORC);
        step(h, 60);
    }
    assert_eq!(focus(&off), Some(ORC));
    assert!(
        !fighting(&off, ORC2) && !fighting(&off, ORC3),
        "linked with aggression off"
    );
    assert_eq!(focus(&h), Some(ORC));
    assert!(fighting(&h, ORC2) && fighting(&h, ORC3), "no link");
    // The focus stays the player's own target.
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(ORC)));
    assert_eq!(h.state.ambient.len(), 2);
    // A save taken mid-fight with the linked bodies restores exactly.
    let saved = h.checkpoint();
    let mut resumed = field(5, &camp, on());
    resumed.restore(saved.clone()).unwrap();
    assert_eq!(resumed.checkpoint(), saved);
    assert!(fighting(&resumed, ORC2) && fighting(&resumed, ORC3));
}

#[test]
fn an_aggressor_disengages_past_its_leash_and_walks_home() {
    let mut h = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))], on());
    step(&mut h, crate::aggro::GRACE_TICKS + 60);
    assert_eq!(focus(&h), Some(ORC));
    // The player leaves: past the chase range (cut to this floor's size).
    h.set_chase_range(30.);
    h.state.player.position = Vec3::new(0., 0., 40.);
    step(&mut h, 2);
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.outcome == Outcome::Stopped));
    assert!(h.state.area_motion.returning(ORC));
    // While it returns it does not aggro again; at home, far from the
    // player, it stays.
    step(&mut h, 60 * 30);
    assert_eq!(focus(&h), None);
    assert!(h.state.area_combat.available(ORC));
}

#[test]
fn magic_and_abilities_are_noticed_only_by_their_detectors() {
    let mut s = crate::aggro::Session::default();
    let mut state = field(5, &[], on()).state;
    state.aggro = s.clone();
    aggro_actions::note(&mut state, &Command::CastSpark);
    assert!(state.aggro.casting(state.clock.ticks()));
    assert!(!state.aggro.ability(state.clock.ticks()));
    aggro_actions::note(&mut state, &Command::Combo);
    assert!(state.aggro.ability(state.clock.ticks()));
    s.note_ability(0);
    assert!(!s.casting(0));
}

#[test]
fn aggression_never_reaches_the_save() {
    let mut plain = field(
        5,
        &[(ORC, "Orcish Fodder", Vec3::new(0., 0., 30.))],
        Rules::DEFAULT,
    );
    let mut ruled = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., 30.))], on());
    step(&mut plain, 60 * 12);
    step(&mut ruled, 60 * 12);
    assert_eq!(focus(&ruled), None);
    assert_eq!(plain.checkpoint(), ruled.checkpoint());
}

/// re774: the cost with a 299-actor area (Pashhow Marshlands' field spawns,
/// all of them) (a 4 m grid around the player; every one checks "Too weak" to a
/// level-50 player, so each scan walks every rule without engaging): the
/// host tick with aggression on against off, printed for the record.
#[test]
fn a_scan_over_a_full_area_is_cheap() {
    let ids: Vec<u32> = crate::field_spawns::table()
        .unwrap()
        .iter()
        .filter(|s| s.zone == 109)
        .map(|s| s.id)
        .take(crate::area::MAX_ACTORS)
        .collect();
    let names: Vec<String> = ids
        .iter()
        .map(|id| crate::field_spawns::spawn(*id).unwrap().name.clone())
        .collect();
    let actors: Vec<(u32, &str, Vec3)> = ids
        .iter()
        .zip(&names)
        .enumerate()
        .map(|(i, (id, name))| {
            let (x, z) = ((i % 20) as f32 * 4. - 38., (i / 20) as f32 * 4. - 38.);
            (*id, name.as_str(), Vec3::new(x, 0., z))
        })
        .collect();
    let time = |rules: Rules| {
        let mut h = field_in(109, 50, &actors, rules);
        step(&mut h, crate::aggro::GRACE_TICKS + 1);
        let ticks = 24 * 50;
        let start = std::time::Instant::now();
        step(&mut h, ticks);
        let per = start.elapsed() / ticks;
        assert_eq!(focus(&h), None);
        per
    };
    let off = time(Rules::DEFAULT);
    let with = time(on());
    // The scan itself, timed directly (one in SCAN_TICKS ticks scans).
    let mut h = field_in(109, 50, &actors, on());
    step(&mut h, crate::aggro::GRACE_TICKS + 1);
    let mut s = h.state.clone();
    let scans = 100u32;
    let start = std::time::Instant::now();
    for _ in 0..scans {
        while !s.clock.ticks().is_multiple_of(crate::aggro::SCAN_TICKS) {
            s.clock.tick();
        }
        let admitted = aggro_actions::tick(&mut s);
        assert!(admitted.is_empty(), "{admitted:x?}");
        s.clock.tick();
    }
    let scan = start.elapsed() / scans;
    eprintln!(
        "re774 {} actors: tick off {off:?}, on {with:?}; one scan {scan:?} (every {} ticks)",
        actors.len(),
        crate::aggro::SCAN_TICKS
    );
    assert!(actors.len() >= 299);
    assert!(scan < std::time::Duration::from_millis(20), "{scan:?}");
}

/// re778: East Ronfaure's Goblin Thug (level 4): aggressive, sight only (no
/// scent).
const GOBLIN: u32 = 0x0106_50be;

/// re778: a floor and a closed box of walls around `at` (5 m half side, 4 m
/// tall): nothing outside sees or reaches inside, nor comes within melee
/// reach of its centre.
fn boxed(at: Vec3) -> std::sync::Arc<CollisionWorld> {
    boxed_by(at, 5.)
}
/// The same box, `h` from its centre to a side.
fn boxed_by(at: Vec3, h: f32) -> std::sync::Arc<CollisionWorld> {
    let mut tris = vec![
        [[-80., 0., -80.], [80., 0., 80.], [80., 0., -80.]],
        [[-80., 0., -80.], [-80., 0., 80.], [80., 0., 80.]],
    ];
    let corners = [
        Vec3::new(-h, 0., -h),
        Vec3::new(h, 0., -h),
        Vec3::new(h, 0., h),
        Vec3::new(-h, 0., h),
    ];
    for i in 0..4 {
        let (a, b) = (at + corners[i], at + corners[(i + 1) % 4]);
        let (a2, b2) = (a + Vec3::Y * 4., b + Vec3::Y * 4.);
        tris.push([a.to_array(), b.to_array(), b2.to_array()]);
        tris.push([a.to_array(), b2.to_array(), a2.to_array()]);
    }
    std::sync::Arc::new(CollisionWorld::new(tris))
}

/// re778: a fighting monster that cannot detect its target (here a closed
/// box: no line of sight beyond its melee reach) keeps fighting for 25 s,
/// then loses interest and walks home; one that tracks by scent (the
/// orcs) keeps fighting.
#[test]
fn a_monster_that_loses_its_target_for_25_seconds_walks_home() {
    let goblin = field_in(
        101,
        5,
        &[(GOBLIN, "Goblin Thug", Vec3::new(0., 0., -8.))],
        on(),
    );
    let orc = field(5, &[(ORC, "Orcish Fodder", Vec3::new(0., 0., -8.))], on());
    for (mut h, id, scent) in [(goblin, GOBLIN, false), (orc, ORC, true)] {
        assert_eq!(
            crate::aggro::behaviour(id).unwrap().detects & crate::aggro::SCENT != 0,
            scent
        );
        step(&mut h, crate::aggro::GRACE_TICKS + 60 * 2);
        assert_eq!(focus(&h), Some(id), "{id:#x}");
        // The player steps into a closed box 7 m from where it fights.
        let hide = Vec3::new(0., 0., 6.);
        h.state.collision = boxed(hide);
        h.state.player.position = hide;
        h.state.auto_attack = None;
        step(&mut h, 60 * 20);
        assert_eq!(focus(&h), Some(id), "{id:#x} lost interest early");
        step(&mut h, 60 * 6);
        if scent {
            assert_eq!(focus(&h), Some(id), "a scent tracker lost interest");
        } else {
            assert!(
                h.state
                    .practice
                    .is_some_and(|r| r.outcome == Outcome::Stopped),
                "{:?}",
                h.state.practice.map(|r| r.outcome)
            );
            assert!(h.state.area_motion.returning(id));
        }
        h.state.health.hp = h.state.resource_caps().hp;
    }
}

/// A blow asks for reach and facing alone, on both sides: two with a thin wall
/// between them that neither can go round hit each other. They stood there for
/// ever. A weapon skill still asks for a clear line.
#[test]
fn a_thin_wall_does_not_end_a_fight() {
    let at = Vec3::new(0., 0., -1.6);
    let mut h = field(5, &[(ORC, "Orcish Fodder", at)], Rules::DEFAULT);
    engage_and_act(&mut h, ORC);
    step(&mut h, 2);
    assert!(fighting(&h, ORC));
    h.state.collision = boxed_by(h.state.player.position, 0.7);
    assert!(npc_reachable(&h.state, ORC) && !npc_in_sight(&h.state, ORC));
    assert_eq!(
        h.state.weapon_skill_activity_blocker(),
        Some("Target out of melee reach")
    );
    let (mine, theirs) = (h.state.health.hp, h.state.practice.unwrap().enemy_hp);
    let (mut hit, mut struck) = (false, false);
    for _ in 0..60 * 30 {
        h.advance(1. / 60.).unwrap();
        hit |= h.state.practice.is_none_or(|r| r.enemy_hp < theirs);
        struck |= h.state.health.hp < mine;
    }
    assert!(hit, "the player's blows did not land");
    assert!(struck, "the monster's blows did not land");
}

/// re778: with aggression off the scan does not run and nothing loses
/// interest.
#[test]
fn losing_interest_needs_the_aggression_rule() {
    let mut h = field_in(
        101,
        5,
        &[(GOBLIN, "Goblin Thug", Vec3::new(0., 0., -3.))],
        Rules::DEFAULT,
    );
    step(&mut h, crate::aggro::GRACE_TICKS + 1);
    engage_and_act(&mut h, GOBLIN);
    step(&mut h, 60);
    assert_eq!(focus(&h), Some(GOBLIN));
    let hide = Vec3::new(0., 0., 5.);
    h.state.collision = boxed(hide);
    h.state.player.position = hide;
    h.state.auto_attack = None;
    step(&mut h, 60 * 30);
    assert_eq!(focus(&h), Some(GOBLIN));
}

/// re778: a companion's own Sneak and Invisible (and HP) reach the
/// monsters' senses, as the player's do.
#[test]
fn companions_carry_their_own_sneak_and_invisible() {
    let mut h = field(5, &[], on());
    let companion = aggro_actions::senses(&h.state, 1);
    assert!(!companion.sneak && !companion.invisible);
    let effects = &mut h.state.real_magic.additional.effects;
    assert!(effects.apply(1, crate::spellbook::Spell::Sneak, 1));
    assert!(effects.apply(2, crate::spellbook::Spell::Invisible, 1));
    let (one, two) = (
        aggro_actions::senses(&h.state, 1),
        aggro_actions::senses(&h.state, 2),
    );
    assert!(one.sneak && !one.invisible);
    assert!(two.invisible && !two.sneak);
    let player = aggro_actions::senses(&h.state, 0);
    assert!(!player.sneak && !player.invisible);
    // Heard by bones from behind, unless Sneak.
    let bones = crate::aggro::table().unwrap()[&(100, "Enchanted_Bones_war".to_string())];
    let behind = Vec3::new(0., 0., -5.);
    assert!(!crate::aggro::notices(&bones, Vec3::ZERO, 0., behind, one));
    assert!(crate::aggro::notices(&bones, Vec3::ZERO, 0., behind, two));
}

/// Tester report 0.141.0 (`engage_actions`): engaging a monster that does
/// not aggro draws the weapon and holds it, but it does nothing until the
/// player acts on it; the fight begins when the player reaches it, with the
/// player's swing first.
#[test]
fn engaging_a_distant_non_aggressor_holds_it_until_the_player_reaches_it() {
    let home = Vec3::new(0., 0., -20.);
    let mut h = field(1, &[(RABBIT, "Wild Rabbit", home)], on());
    step(&mut h, crate::aggro::GRACE_TICKS + 1);
    let hp = h.state.health.hp;
    let at = h.state.area_motion.pose(RABBIT).unwrap().position;
    assert!(send(&mut h, Command::SelectTarget(Some(RABBIT))));
    assert_eq!(h.state.engage_blocker(), None);
    let before = h.checkpoint();
    assert!(send(&mut h, Command::Engage));
    // Engaged (weapon drawn), but nothing saved changed and no fight began.
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(RABBIT)));
    assert_eq!(engage_actions::pending(&h.state), h.state.auto_attack);
    assert_eq!(h.checkpoint(), before);
    step(&mut h, 60 * 15);
    assert!(!fighting(&h, RABBIT), "the rabbit was provoked by Engage");
    assert_eq!(h.state.health.hp, hp);
    assert_eq!(h.state.area_motion.pose(RABBIT).unwrap().position, at);
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(RABBIT)));
    // A save taken while it is pending holds no engagement: restored, the
    // player is simply not engaged and the rabbit is idle.
    let saved = h.checkpoint();
    let mut resumed = field(1, &[(RABBIT, "Wild Rabbit", home)], on());
    resumed.restore(saved.clone()).unwrap();
    assert_eq!(resumed.state.auto_attack, None);
    assert_eq!(engage_actions::pending(&resumed.state), None);
    assert!(!fighting(&resumed, RABBIT));
    assert_eq!(resumed.checkpoint(), saved);
    // Walking up to it begins the fight; the player swings first.
    let mut started = false;
    for _ in 0..60 * 10 {
        let walk = !fighting(&h, RABBIT);
        assert!(send(
            &mut h,
            Command::Input {
                movement: if walk { Vec2::Y } else { Vec2::ZERO },
                yaw: 0.,
            }
        ));
        step(&mut h, 1);
        if fighting(&h, RABBIT) {
            started = true;
            break;
        }
    }
    assert!(started, "walking into reach never began the fight");
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        }
    ));
    assert_eq!(focus(&h), Some(RABBIT));
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(RABBIT)));
    assert_eq!(engage_actions::pending(&h.state), None);
    let round = h.state.practice.unwrap();
    assert!(round.player_swing.is_some(), "the player did not swing");
    assert!(round.enemy_swing.is_none());
    // Until the player's first swing lands, the rabbit has not struck.
    for _ in 0..600 {
        if h.state.practice.is_none_or(|r| r.player_swing.is_none()) {
            break;
        }
        assert_eq!(h.state.health.hp, hp, "the rabbit struck first");
        step(&mut h, 1);
    }
    assert!(h.state.practice.is_none_or(|r| r.player_swing.is_none()));
}

/// An aggressive monster still attacks a player who never touched it,
/// and a pending engagement on another monster is kept.
#[test]
fn an_aggressor_still_attacks_while_another_target_is_held() {
    let mut h = field(
        5,
        &[
            (RABBIT, "Wild Rabbit", Vec3::new(20., 0., 0.)),
            (ORC, "Orcish Fodder", Vec3::new(0., 0., -8.)),
        ],
        on(),
    );
    assert!(send(&mut h, Command::SelectTarget(Some(RABBIT))));
    assert!(send(&mut h, Command::Engage));
    assert!(engage_actions::pending(&h.state).is_some());
    let hp = h.state.health.hp;
    step(&mut h, crate::aggro::GRACE_TICKS + 60 * 20);
    assert_eq!(focus(&h), Some(ORC));
    assert!(h.state.health.hp < hp, "the orc never hit");
    assert!(!fighting(&h, RABBIT));
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(RABBIT)));
    assert_eq!(
        engage_actions::pending(&h.state),
        Some(Opponent::Area(RABBIT))
    );
}

/// Engaging needs the target within the engage limit; a refused self
/// action while a target is held changes nothing and provokes nothing.
#[test]
fn engage_beyond_the_limit_is_refused_and_refusals_do_not_provoke() {
    let mut h = field(1, &[(RABBIT, "Wild Rabbit", Vec3::new(0., 0., -35.))], on());
    assert!(send(&mut h, Command::SelectTarget(Some(RABBIT))));
    assert_eq!(h.state.engage_blocker(), Some(engage_actions::BEYOND_LIMIT));
    assert!(!send(&mut h, Command::Engage));
    assert_eq!(h.state.auto_attack, None);
    h.state.player.position = Vec3::new(0., 0., -6.);
    assert_eq!(h.state.engage_blocker(), None);
    assert!(send(&mut h, Command::Engage));
    let held = h.checkpoint();
    // Already at full HP: the salve is refused with or without a fight.
    assert_eq!(h.state.health.hp, h.state.resource_caps().hp);
    assert!(!send(&mut h, Command::UseSalve));
    assert_eq!(h.checkpoint(), held);
    assert!(!fighting(&h, RABBIT));
    assert!(engage_actions::pending(&h.state).is_some());
    // Disengaging lets it go.
    assert!(send(&mut h, Command::Disengage));
    step(&mut h, 1);
    assert_eq!(h.state.auto_attack, None);
    assert_eq!(engage_actions::pending(&h.state), None);
}

/// Melee reach follows the monster's size: the biggest West Ronfaure
/// monster is struck from where the smallest is out of reach.
#[test]
fn a_big_monster_is_in_melee_reach_from_farther_than_a_small_one() {
    let sized: Vec<_> = crate::field_spawns::table()
        .unwrap()
        .iter()
        .filter(|s| s.zone == 100 && s.window.is_none())
        .map(|s| (s.id, s.name.clone(), crate::monster_size::body(s.id)))
        .collect();
    let small = sized.iter().min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
    let big = sized.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
    assert!(big.2 > small.2, "{small:?} {big:?}");
    // Between the two reaches, in front of each monster.
    let gap =
        (crate::monster_size::melee_reach(small.0) + crate::monster_size::melee_reach(big.0)) / 2.;
    let h = field(
        5,
        &[
            (small.0, &small.1, Vec3::new(-20., 0., gap)),
            (big.0, &big.1, Vec3::new(20., 0., gap)),
        ],
        Rules::DEFAULT,
    );
    let mut near_small = h.state.clone();
    near_small.player.position = Vec3::new(-20., 0., 0.);
    let mut near_big = h.state.clone();
    near_big.player.position = Vec3::new(20., 0., 0.);
    assert!(!npc_reachable(&near_small, small.0), "{small:?} at {gap}");
    assert!(npc_reachable(&near_big, big.0), "{big:?} at {gap}");
    // Each is reached at its own reach.
    near_small.player.position.z = gap - crate::monster_size::melee_reach(small.0) + 0.01;
    assert!(npc_reachable(&near_small, small.0));
}

/// A monster that fights the player's pet does not walk home because the
/// player stands out of its sight, and its swings at the pet are the pet's
/// own lines, never a miss on the player.
#[test]
fn a_monster_fighting_the_pet_stays_when_the_player_is_out_of_sight() {
    let mut h = field_in(
        101,
        5,
        &[(GOBLIN, "Goblin Thug", Vec3::new(0., 0., -8.))],
        on(),
    );
    step(&mut h, crate::aggro::GRACE_TICKS + 60 * 2);
    assert_eq!(focus(&h), Some(GOBLIN));
    // (A Beastmaster's career, so the pet has an owner who may keep it.)
    h.state.career = beastmaster_tests::at_level(20).state.career;
    let (scene, population) = pet_actions::scene(&h.state);
    let jug = crate::beastmaster::JugId::CarrotBroth.definition().profile;
    let mut pet =
        crate::pets::Admission::called(crate::pets::Owner::Player, jug, 20, scene, population)
            .unwrap();
    pet.position = h.state.area_actor_position(GOBLIN) + Vec3::X;
    pet.placed = true;
    let hide = Vec3::new(0., 0., 6.);
    h.state.collision = boxed(hide);
    h.state.player.position = hide;
    h.state.auto_attack = None;
    let p = h.state.pets.player_mut();
    p.admit(pet).unwrap();
    let _ = p.enmity_claim(GOBLIN, 9000, 9000);
    let from = h.state.clock.ticks();
    for _ in 0..30 * 60 {
        let p = h.state.pets.player_mut();
        p.heal(u16::MAX);
        let _ = p.enmity_claim(GOBLIN, 9000, 9000);
        step(&mut h, 1);
    }
    assert!(h.state.pets.player().alive());
    assert_eq!(focus(&h), Some(GOBLIN), "walked away from the pet");
    let entries = h.state.battle.entries();
    let since = || entries.iter().filter(|e| e.tick > from + 60);
    use crate::battle::Kind;
    assert!(since().any(|e| matches!(
        e.kind,
        Kind::PetHit {
            outgoing: false,
            ..
        }
    )));
    assert!(!since().any(|e| matches!(
        e.kind,
        Kind::Hit {
            outgoing: false,
            ..
        }
    )));
}
/// Alter egos out with the player do not wake a distant monster when it is
/// engaged: only the first swing does.
#[test]
fn engaging_from_afar_with_alter_egos_out_does_not_wake_the_target() {
    let home = Vec3::new(0., 0., -20.);
    let mut h = field(50, &[(RABBIT, "Wild Rabbit", home)], on());
    h.state.trust.quests[0] = crate::trust::Status::Completed;
    assert!(h.state.trust.learn(899));
    assert!(
        send(&mut h, Command::Trust(trust_actions::Intent::Call(899))),
        "{:?}",
        h.state
            .trust_call_blocker(&trust_actions::Calling::Trust(899))
    );
    step(&mut h, 200);
    assert_eq!(h.state.trust.called(), 1);
    assert!(send(&mut h, Command::SelectTarget(Some(RABBIT))));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 60 * 10);
    assert!(!fighting(&h, RABBIT), "Engage woke the distant rabbit");
    assert_eq!(engage_actions::pending(&h.state), h.state.auto_attack);
}

/// Tester report rc28: monsters that hunt by sight went for the alter egos
/// of a player they could not see. Only the player is noticed.
#[test]
fn a_monster_never_notices_an_alter_ego_on_its_own() {
    let orc = Vec3::new(0., 0., -8.);
    let mut h = field(5, &[(ORC, "Orcish Fodder", orc)], Rules::default());
    h.state.trust.quests[0] = crate::trust::Status::Completed;
    assert!(h.state.trust.learn(899));
    assert!(
        send(&mut h, Command::Trust(trust_actions::Intent::Call(899))),
        "{:?}",
        h.state
            .trust_call_blocker(&trust_actions::Calling::Trust(899))
    );
    step(&mut h, 200);
    assert_eq!(h.state.trust.called(), 1);
    // The alter ego stands in the orc's sight, the player behind its back.
    let member = h.state.career.party().members().next().unwrap();
    let ego = h.state.party_battle.actor(member);
    assert!(ego.hp > 0);
    let b = crate::aggro::behaviour(ORC).unwrap();
    let shown = aggro_actions::senses(&h.state, member as u8);
    assert!(crate::aggro::notices(&b, orc, 0., ego.position, shown));
    assert_eq!(aggro_actions::aggressor(&h.state), Some(ORC));
    h.state.player.position = Vec3::new(0., 0., -20.);
    assert_eq!(aggro_actions::aggressor(&h.state), None);
}
