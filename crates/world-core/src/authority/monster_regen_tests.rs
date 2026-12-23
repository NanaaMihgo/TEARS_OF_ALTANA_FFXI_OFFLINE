//! Monsters' regen and rest in play (`crate::monster_regen`): an
//! Om'hpemde of Al'Taieu (the Hpemde family's 10 HP every 3 seconds)
//! regains its regen at each beat of its fight; out of its fight it rests,
//! a tenth of its most HP every 10 seconds, and fights again with the HP
//! it has; Jailer of Love's 260 a beat ends once nine Qn'xzomit and nine
//! Qn'hpemde have fallen.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use crate::monster_regen::{Amount, BEAT_TICKS, REST_TICKS};
use glam::Vec3Swizzles;

const AL_TAIEU: u16 = 33;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn hpemde() -> &'static crate::field_spawns::Spawn {
    crate::field_spawns::zone_spawns(AL_TAIEU)
        .find(|s| s.name == "Om'hpemde" && crate::field_spawns::lottery(s.id).is_none())
        .unwrap()
}

/// Al'Taieu on one flat floor with one Om'hpemde at its spawn, a level-24
/// San d'Oria Warrior beside it.
fn host() -> Authority {
    let spawn = hpemde();
    let home = spawn.home;
    let scene = crate::warp_network::scene(AL_TAIEU).unwrap();
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: AL_TAIEU,
                entity_slot: 6720 + u32::from(AL_TAIEU),
                entity_source: 91,
                area_source: 97,
            },
            vec![Actor {
                id: spawn.id,
                source_row: spawn.source_row,
                name: spawn.name.clone(),
                role: Role::Hostile,
                home,
                radius: spawn.radius,
                height: spawn.height,
            }],
            home + Vec3::new(1.2, 0., 0.),
        )
        .unwrap(),
    );
    const H: f32 = 60.;
    let (x, y, z) = (home.x, home.y, home.z);
    let floor = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    let mut h = Authority::new_area(floor, home.xz(), scene, area)
        .unwrap()
        .with_character_storage()
        .unwrap();
    // `leave` stays on the floor.
    h.set_chase_range(30.);
    let mut career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    let rules = crate::job_content::rules_for(career).unwrap();
    while career
        .progress(crate::jobs::Job::Warrior, rules)
        .unwrap()
        .level
        < 24
    {
        career.award(5_000, rules).unwrap();
    }
    let mut checkpoint = h.checkpoint();
    checkpoint.career = career;
    checkpoint.position = home + Vec3::new(1.2, 0., 0.);
    let caps = crate::resources::caps(career);
    checkpoint.health.hp = caps.hp;
    checkpoint.magic.mana = caps.mp;
    h.restore(checkpoint).unwrap();
    h
}

/// The tick the authority's last advance ran (its clock moves on at the
/// end of a tick).
fn ran(h: &Authority) -> u64 {
    h.state.clock.ticks() - 1
}

/// The character leaves: far past the monster's home, which ends its
/// fight (it walks home).
fn leave(h: &mut Authority, id: u32) {
    let home = hpemde().home;
    h.state.as_mut().player.position = home + Vec3::new(0., 0., 45.);
    tick(h);
    tick(h);
    assert!(!h.state.round_for_actor(id).is_some_and(|r| r.active()));
}

/// The character comes back beside the monster's home.
fn come_back(h: &mut Authority) {
    let home = hpemde().home;
    h.state.as_mut().player.position = home + Vec3::new(1.2, 0., 0.);
}

/// Advance one tick with the character kept whole.
fn tick(h: &mut Authority) {
    let caps = crate::resources::caps(h.state.career);
    h.state.as_mut().health.hp = caps.hp;
    h.advance(1. / 60.).unwrap();
}

fn engage(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    tick(h);
    assert!(h.state.round_for_actor(id).is_some_and(|r| r.active()));
}

/// The damage the character dealt `id` in the entries after `after`.
fn dealt(h: &Authority, id: u32, after: u64) -> u16 {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > after)
        .map(|e| match e.kind {
            crate::battle::Kind::Hit {
                opponent,
                outgoing: true,
                amount,
                ..
            } if opponent.npc_id() == id => amount,
            _ => 0,
        })
        .sum()
}

fn sequence(h: &Authority) -> u64 {
    h.state.battle.entries().back().map_or(0, |e| e.sequence)
}

fn enemy_hp(h: &Authority, id: u32) -> u16 {
    h.state.round_for_actor(id).unwrap().enemy_hp
}

#[test]
fn an_om_hpemde_regains_ten_hp_every_three_seconds_of_its_fight() {
    let id = hpemde().id;
    assert_eq!(
        crate::monster_regen::row(id).unwrap().amount,
        Amount::Flat(10)
    );
    let mut h = host();
    engage(&mut h, id);
    let round = h.state.round_for_actor(id).unwrap();
    let max = round.max_hp();
    let regen = Amount::Flat(10).of(max, round.hp_percent());
    assert_eq!(
        regen,
        (10 * u32::from(round.hp_percent()) / 100).max(1) as u16
    );
    let set = |h: &mut Authority, hp: u16| {
        let s = h.state.as_mut();
        if let Some(r) = s.practice.as_mut().filter(|r| r.opponent.npc_id() == id) {
            r.enemy_hp = hp;
        }
    };
    set(&mut h, max / 2);
    let mut beats = 0;
    for _ in 0..3 * BEAT_TICKS + 2 {
        let (before, seq) = (enemy_hp(&h, id), sequence(&h));
        tick(&mut h);
        let after = enemy_hp(&h, id);
        let gained = i32::from(after) - i32::from(before) + i32::from(dealt(&h, id, seq));
        if ran(&h).is_multiple_of(BEAT_TICKS) {
            beats += 1;
            assert_eq!(gained, i32::from(regen), "beat {beats}");
        } else {
            assert_eq!(gained, 0, "tick {}", ran(&h));
        }
    }
    assert_eq!(beats, 3);
    // Whole, it regains nothing more.
    set(&mut h, max);
    for _ in 0..BEAT_TICKS + 1 {
        let seq = sequence(&h);
        tick(&mut h);
        assert_eq!(enemy_hp(&h, id) + dealt(&h, id, seq), max);
    }
}

#[test]
fn out_of_its_fight_a_monster_rests_a_tenth_every_ten_seconds_and_fights_with_what_it_has() {
    let id = hpemde().id;
    let mut h = host();
    engage(&mut h, id);
    let round = h.state.round_for_actor(id).unwrap();
    let (max, percent) = (round.max_hp(), round.hp_percent());
    let regen = Amount::Flat(10).of(max, percent);
    let low = max * 3 / 10;
    {
        let s = h.state.as_mut();
        s.practice.as_mut().unwrap().enemy_hp = low;
    }
    // Out of the fight: the character leaves.
    let home = hpemde().home;
    h.state.as_mut().player.position = home + Vec3::new(0., 0., 45.);
    let mut hp = low;
    let mut left = None;
    let mut rests = 0;
    for _ in 0..25 * 60 {
        tick(&mut h);
        let now = ran(&h);
        let resting = h.state.monster_regen.resting(id);
        let Some(since) = left else {
            if resting.is_none() {
                continue;
            }
            // It left its fight at the last tick: it rests with the HP it
            // had (and a beat's regen if this tick is one).
            assert!(!h.state.round_for_actor(id).is_some_and(|r| r.active()));
            if now.is_multiple_of(BEAT_TICKS) {
                hp += regen;
            }
            assert_eq!(resting, Some(hp));
            left = Some(now);
            continue;
        };
        assert!(!h.state.round_for_actor(id).is_some_and(|r| r.active()));
        if now.is_multiple_of(BEAT_TICKS) {
            hp += regen;
        }
        if (now - since).is_multiple_of(REST_TICKS) {
            hp += (u32::from(max) / 10) as u16;
            rests += 1;
        }
        assert_eq!(resting, Some(hp), "tick {now}");
    }
    assert_eq!(rests, 2);
    assert!(h.state.area_combat.available(id));
    // Engaged again, it fights with the HP it has.
    come_back(&mut h);
    let seq = sequence(&h);
    assert!(send(&mut h, Command::SelectTarget(Some(id))));
    assert!(send(&mut h, Command::Engage));
    let before = h.state.monster_regen.resting(id).unwrap();
    tick(&mut h);
    let r = h.state.round_for_actor(id).unwrap();
    assert!(r.active());
    assert_eq!(r.enemy_hp + dealt(&h, id, seq), before);
    assert_eq!(h.state.monster_regen.resting(id), None);
}

#[test]
fn a_rest_runs_until_the_monster_is_whole_and_a_restore_forgets_it() {
    let id = hpemde().id;
    let mut h = host();
    engage(&mut h, id);
    let max = h.state.round_for_actor(id).unwrap().max_hp();
    h.state.as_mut().practice.as_mut().unwrap().enemy_hp = max - max / 20;
    leave(&mut h, id);
    assert!(h.state.monster_regen.resting(id).is_some());
    // A restore forgets the rest: it fights whole again.
    let mut restored = host();
    restored.restore(h.checkpoint()).unwrap();
    assert_eq!(restored.state.monster_regen.resting(id), None);
    // One rest makes it whole: forgotten, and its next fight begins whole.
    for _ in 0..REST_TICKS + 1 {
        tick(&mut h);
    }
    assert_eq!(h.state.monster_regen.resting(id), None);
    for _ in 0..30 * 60 {
        tick(&mut h);
    }
    come_back(&mut h);
    engage(&mut h, id);
    let r = h.state.round_for_actor(id).unwrap();
    assert!(r.enemy_hp + max / 10 >= r.max_hp());
}

#[test]
fn jailer_of_loves_regen_ends_once_nine_of_each_minion_have_fallen() {
    const JAILER: u32 = 0x0102_11d0;
    let mut h = host();
    let career = h.state.career;
    let mut round = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(JAILER),
        h.state.health.hp,
        career,
    )
    .unwrap();
    round.adopt_hp_percent(100);
    let max = round.max_hp();
    // His HP at a 100 percent rate (the engine's notorious profile): 260 a
    // beat is about 4.3 percent of it.
    assert_eq!(max, 6000);
    round.enemy_hp = max / 2;
    let state = h.state.as_mut();
    state.practice = Some(round);
    let hp = |s: &State| s.practice.unwrap().enemy_hp;
    // Up to a beat: 260 HP.
    let beat = |s: &mut State| {
        s.clock.tick();
        while !s.clock.ticks().is_multiple_of(BEAT_TICKS) {
            s.clock.tick();
            monster_regen_actions::tick(s);
        }
        let before = hp(s);
        monster_regen_actions::tick(s);
        hp(s) - before
    };
    assert_eq!(beat(state), 260);
    // Eight of each fallen: still 260.
    for i in 0..8 {
        state.monster_regen.fell(JAILER + 10 + i);
        state.monster_regen.fell(JAILER + 19 + i);
    }
    // A Ru'phuabo's fall is not counted.
    state.monster_regen.fell(JAILER + 1);
    assert_eq!(state.monster_regen.counted(JAILER), vec![8, 8]);
    assert_eq!(beat(state), 260);
    // The ninth Qn'xzomit: still; the ninth Qn'hpemde: cut.
    state.monster_regen.fell(JAILER + 18);
    assert_eq!(beat(state), 260);
    state.monster_regen.fell(JAILER + 27);
    assert!(state.monster_regen.cut(JAILER));
    assert_eq!(beat(state), 0);
    assert_eq!(beat(state), 0);
}

/// The authority reads the Vana'diel hour for a row's hours (Fraelissa's
/// 25 from hour 4 to 20, none at night) and Absolute Virtue's share of
/// Jailer of Love's minions at his last fall.
#[test]
fn the_hour_and_jailers_falls_set_the_conditional_regen() {
    const JAILER: u32 = 0x0102_11d0;
    let fraelissa = crate::field_spawns::zone_spawns(104)
        .find(|s| s.name == "Fraelissa")
        .unwrap()
        .id;
    let mut h = host();
    let career = h.state.career;
    let health = h.state.health.hp;
    let state = h.state.as_mut();
    let fight = |id: u32| {
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Area(id), health, career)
                .unwrap();
        round.adopt_hp_percent(100);
        round.enemy_hp = round.max_hp() / 2;
        round
    };
    let hp = |s: &State| s.practice.unwrap().enemy_hp;
    // The regen of the beat that begins Vana'diel hour `hour`.
    let beat_at = |s: &mut State, hour: u64| {
        let start = hour * 60 * crate::clock::TICKS_PER_MINUTE;
        s.clock = crate::clock::WorldClock::decode(start - 1).unwrap();
        monster_regen_actions::tick(s);
        s.clock.tick();
        let before = hp(s);
        monster_regen_actions::tick(s);
        hp(s) - before
    };
    state.practice = Some(fight(fraelissa));
    assert_eq!(beat_at(state, 12), 25);
    assert_eq!(beat_at(state, 4), 25);
    assert_eq!(beat_at(state, 21), 0);
    assert_eq!(beat_at(state, 2), 0);
    // Nine Qn'xzomit and nine Qn'hpemde, then Jailer of Love: Virtue
    // regains 250 and 125 for each kind.
    for i in 0..9 {
        state.monster_regen.fell(JAILER + 10 + i);
        state.monster_regen.fell(JAILER + 19 + i);
    }
    state.monster_regen.fell(JAILER);
    state.practice = Some(fight(crate::sea::ABSOLUTE_VIRTUE));
    assert_eq!(beat_at(state, 12), 500);
}
