//! Field monsters that rise again in play (`crate::field_reraise`): an
//! Om'aern of Al'Taieu falls in a won fight; a fall that raises it pays its
//! EXP but no drop, and 12 seconds later it stands where it fell at full
//! HP, fighting the character; its one rise spent, its next fall is for
//! good and waits its ordinary respawn. A fall that does not raise it is
//! for good at once, and a restore forgets a rise under way.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use glam::Vec3Swizzles;

const AL_TAIEU: u16 = 33;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn omaern() -> &'static crate::field_spawns::Spawn {
    crate::field_spawns::zone_spawns(AL_TAIEU)
        .find(|s| s.name == "Om'aern")
        .unwrap()
}

/// Al'Taieu on one flat floor with one Om'aern at its spawn, a level-24
/// San d'Oria Warrior beside it; `wait` ticks pass first (each host so
/// draws its own falls).
fn host(wait: u32) -> Authority {
    let spawn = omaern();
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
    for _ in 0..wait {
        h.advance(1. / 60.).unwrap();
    }
    h
}

/// Advance one tick with the character kept whole (the Om'aern is level
/// 75).
fn tick(h: &mut Authority) {
    let caps = crate::resources::caps(h.state.career);
    h.state.as_mut().health.hp = caps.hp;
    h.advance(1. / 60.).unwrap();
}

/// The last battle sequence.
fn sequence(h: &Authority) -> u64 {
    h.state.battle.entries().back().map_or(0, |e| e.sequence)
}

/// Win the fight under way (engaging the Om'aern when none is): its last
/// blow lands (the character's level-24 swings rarely hit a level-75 foe),
/// settled as the authority settles a won fight. The battle sequence
/// before the fall.
fn win(h: &mut Authority, id: u32) -> u64 {
    if !h.state.practice.is_some_and(|r| r.active()) {
        assert!(send(h, Command::SelectTarget(Some(id))));
        assert!(send(h, Command::Engage));
        tick(h);
    }
    let before = sequence(h);
    let state = h.state.as_mut();
    let mut round = state.practice.unwrap();
    assert_eq!(round.opponent, crate::practice::Opponent::Area(id));
    assert!(round.active());
    round.enemy_hp = 0;
    round.finish(crate::practice::Outcome::Won);
    state.practice = Some(round);
    state.area_combat.resolve(Some(round));
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, Some(round));
    award_victory(state).unwrap();
    before
}

fn since(h: &Authority, after: u64) -> Vec<crate::battle::Kind> {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > after)
        .map(|e| e.kind)
        .collect()
}

#[test]
fn a_field_aern_rises_where_it_fell_and_then_falls_for_good() {
    let id = omaern().id;
    let rule = crate::field_reraise::rule(id).unwrap();
    assert_eq!(
        (rule.times, rule.chance, rule.hp, rule.seconds),
        (1, 40, 100, 12)
    );
    let respawn = crate::area_combat::respawn_ticks(id);
    assert!(respawn > rule.delay_ticks() + 60);
    let (mut rose, mut fell) = (false, false);
    for wait in 0..40 {
        if rose && fell {
            break;
        }
        let mut h = host(wait);
        let before = win(&mut h, id);
        let events = since(&h, before);
        assert!(events
            .iter()
            .any(|k| matches!(k, crate::battle::Kind::Won { xp, .. } if *xp > 0)));
        if !h.state.field_rises.rising(id) {
            // Fell for good: its ordinary respawn.
            fell = true;
            assert_eq!(h.state.field_rises.risen(id), 0);
            tick(&mut h);
            assert!(h.state.area_combat.remaining(id).unwrap() > rule.delay_ticks());
            continue;
        }
        rose = true;
        // A rising fall drops nothing.
        assert!(
            !events
                .iter()
                .any(|k| matches!(k, crate::battle::Kind::FieldDrop(_))),
            "{events:?}"
        );
        let fallen = h.state.area_actor_position(id);
        // A restore forgets the rise: it stays down for its respawn.
        let mut restored = host(0);
        restored.restore(h.checkpoint()).unwrap();
        assert!(!restored.state.field_rises.rising(id));
        // Down for the rule's wait.
        for _ in 0..rule.delay_ticks() - 2 {
            tick(&mut h);
            assert!(!h.state.round_for_actor(id).is_some_and(|r| r.active()));
        }
        for _ in 0..10 {
            tick(&mut h);
        }
        // Risen where it fell, whole, set on the character.
        let r = h.state.round_for_actor(id).unwrap();
        assert!(r.active());
        assert_eq!(r.enemy_hp, r.max_hp());
        assert!(h.state.npc_visible(id));
        assert!(h.state.area_actor_position(id).xz().distance(fallen.xz()) < 1.5);
        assert_eq!(h.state.field_rises.risen(id), 1);
        assert!(!h.state.field_rises.rising(id));
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| e.kind == crate::battle::Kind::LimitBreakEvent("A fallen foe rises again!")));
        // Its one rise spent: the next fall is for good.
        win(&mut h, id);
        assert!(!h.state.field_rises.rising(id));
        assert_eq!(h.state.field_rises.risen(id), 0);
        tick(&mut h);
        assert!(h.state.area_combat.remaining(id).unwrap() > rule.delay_ticks());
        for _ in 0..rule.delay_ticks() + 60 {
            tick(&mut h);
        }
        assert!(!h.state.round_for_actor(id).is_some_and(|r| r.active()));
    }
    assert!(rose && fell, "rose {rose}, fell {fell}");
}

/// Whether an entry after `after` is the monster's own act on the
/// character: a swing that hit, or a spell.
fn acted(h: &Authority, id: u32, after: u64) -> bool {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > after)
        .any(|e| match e.kind {
            crate::battle::Kind::Hit {
                opponent,
                outgoing: false,
                ..
            }
            | crate::battle::Kind::MonsterSpell { opponent, .. } => opponent.npc_id() == id,
            _ => false,
        })
}

#[test]
fn a_risen_aern_cannot_act_for_three_seconds() {
    let id = omaern().id;
    let rule = crate::field_reraise::rule(id).unwrap();
    for wait in 0..40 {
        let mut h = host(wait);
        win(&mut h, id);
        if !h.state.field_rises.rising(id) {
            continue;
        }
        let mut ticks = 0;
        while !h.state.round_for_actor(id).is_some_and(|r| r.active()) {
            tick(&mut h);
            ticks += 1;
            assert!(ticks < rule.delay_ticks() + 60);
        }
        // Risen at the tick just run (the clock moves on at a tick's end):
        // it cannot act for 3 seconds.
        let stun = crate::monster_reraise::STUN_TICKS;
        let rose = h.state.clock.ticks() - 1;
        let after = sequence(&h);
        // The same fight without the stun, for comparison.
        let mut unheld = h.clone();
        unheld.state.as_mut().rising = Default::default();
        let first_act = |h: &mut Authority, check: bool| {
            for _ in 0..30 * 60 {
                let now = h.state.clock.ticks();
                if check {
                    let held = now < rose + stun;
                    assert_eq!(h.state.rising.stunned(id, now), held, "tick {now}");
                    assert_eq!(super::monster_skill_actions::held(&h.state, id), held);
                }
                tick(h);
                if acted(h, id, after) {
                    return h.state.clock.ticks() - 1;
                }
            }
            panic!("the risen Om'aern never acted");
        };
        let stunned = first_act(&mut h, true);
        let free = first_act(&mut unheld, false);
        assert!(stunned >= rose + stun, "acted at {stunned}, rose at {rose}");
        // Without the stun it would have acted sooner.
        assert!(free < stunned, "unheld {free}, held {stunned}");
        return;
    }
    panic!("no fall raised the Om'aern");
}
