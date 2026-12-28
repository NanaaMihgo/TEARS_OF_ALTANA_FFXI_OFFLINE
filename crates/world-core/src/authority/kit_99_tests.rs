use super::re796_tests::{engage, send, wait};
use super::re801_tests::{cast_real, expansion_99, learn, with_additional};
use super::*;
use crate::{
    gear_mods::Mod,
    job_kit::{perpetuated, Ability, Effect, Mark, Record, TICKS},
    jobs::Job,
    spellbook::{Scroll, Spell},
};

fn ready(job: Job) -> Authority {
    let mut h = expansion_99(job, 99);
    with_additional(&mut h);
    h.state.dancer_available = true;
    h.state.scholar_available = true;
    h
}
fn used(h: &mut Authority, a: Ability) -> bool {
    send(h, Command::JobKit(a))
}

const NEW: [Ability; 10] = [
    Ability::Restraint,
    Ability::ManaWall,
    Ability::DoubleShot,
    Ability::Presto,
    Ability::Impetus,
    Ability::Saboteur,
    Ability::Hagakure,
    Ability::TripleShot,
    Ability::Perpetuance,
    Ability::Convergence,
];

#[test]
fn each_job_can_use_its_own_and_the_save_keeps_them() {
    for a in NEW {
        let d = a.definition();
        let mut h = ready(d.job);
        if let Some(merit) = d.merit {
            assert_eq!(
                h.state.job_kit_blocker(a),
                Some("A merit teaches this ability"),
                "{merit}"
            );
            continue;
        }
        if a == Ability::Perpetuance {
            assert_eq!(h.state.job_kit_blocker(a), Some("Requires Light Arts"));
            assert!(send(&mut h, Command::UseArts(crate::scholar::Arts::Light)));
        }
        h.state.magic.mana = h.state.resource_caps().mp;
        assert!(used(&mut h, a), "{:?}", h.state.job_kit_blocker(a));
        let (effect, _) = a.effect().unwrap();
        assert!(h.state.job_kit.active(effect), "{a:?}");
        assert!(h.state.job_kit.recast(a) > 0);
        assert!(!used(&mut h, a), "{a:?} waits");
        let kept = Record::decode(&h.state.job_kit.encode()).unwrap();
        assert_eq!(kept, h.state.job_kit);
        // Not for another job, nor below its level.
        // (The fixture's Warrior is past the level already.)
        let low = expansion_99(d.job, d.level - 1);
        assert!(
            d.job == Job::Warrior || low.state.job_kit_blocker(a).is_some(),
            "{a:?}"
        );
    }
}

#[test]
fn impetus_counts_hits_and_restraint_rounds() {
    let mut h = ready(Job::Monk);
    assert!(used(&mut h, Ability::Impetus));
    let s = h.state.as_mut();
    let (attack, critical) = (s.gear(Mod::Attack), s.gear(Mod::Critical));
    kit_99::swung(s, &[true, true, true]);
    assert_eq!(s.gear(Mod::Attack), attack + 6);
    assert_eq!(s.gear(Mod::Critical), critical + 3);
    kit_99::swung(s, &[true; 80]);
    assert_eq!(s.gear(Mod::Critical), critical + 50);
    kit_99::swung(s, &[false]);
    assert_eq!(s.gear(Mod::Critical), critical);
    // In a real fight the count goes up too.
    engage(&mut h);
    assert!(send(&mut h, Command::SetAutoAttack(true)));
    let mut most = 0;
    for _ in 0..40 {
        wait(&mut h, 30);
        most = most.max(h.state.job_kit.power(Effect::Impetus).unwrap_or(0));
    }
    assert!(most > 0, "no swing was counted");

    let mut h = ready(Job::Warrior);
    assert!(used(&mut h, Ability::Restraint));
    let s = h.state.as_mut();
    let mut f = crate::physical::player(s);
    let plain = f.damage;
    kit_99::restraint(s, &mut f);
    assert_eq!(f.damage, plain);
    for _ in 0..200 {
        kit_99::swung(s, &[false]);
    }
    assert_eq!(s.job_kit.power(Effect::Restraint), Some(3000));
    kit_99::restraint(s, &mut f);
    assert_eq!(f.damage, (u32::from(plain) * 130 / 100) as u16);
}

#[test]
fn mana_wall_halves_damage_and_takes_the_rest_from_mp() {
    let mut h = ready(Job::BlackMage);
    let caps = h.state.resource_caps();
    (h.state.health.hp, h.state.magic.mana) = (caps.hp, caps.mp);
    assert!(used(&mut h, Ability::ManaWall));
    let mana = h.state.magic.mana;
    let s = h.state.as_mut();
    let half = s.gear_taken(100, Mod::PhysicalTaken);
    assert_eq!(half, 50);
    s.health.hp -= half;
    s.gear_damage_to_mp(half, false);
    job_kit_actions::tick(s);
    assert_eq!((s.health.hp, s.magic.mana), (caps.hp, mana - 50));
    // The last of the MP takes its own share and ends it.
    s.magic.mana = 10;
    s.health.hp -= half;
    s.gear_damage_to_mp(half, false);
    job_kit_actions::tick(s);
    assert_eq!((s.health.hp, s.magic.mana), (caps.hp - 40, 0));
    assert!(!s.job_kit.active(Effect::ManaWall));
}

#[test]
fn hagakure_keeps_tp_and_presto_gives_five_moves() {
    let mut h = ready(Job::Samurai);
    assert_eq!(kit_99::hagakure(&mut h.state), 0);
    assert!(used(&mut h, Ability::Hagakure));
    h.state.tactical.clear();
    assert_eq!(kit_99::hagakure(&mut h.state), 1000);
    assert_eq!(h.state.tactical.amount(), 400);
    assert_eq!(kit_99::hagakure(&mut h.state), 0, "spent");

    let mut h = ready(Job::Dancer);
    engage(&mut h);
    assert_eq!(h.state.job_kit_blocker(Ability::Presto), None);
    assert!(used(&mut h, Ability::Presto));
    for _ in 0..40 {
        h.state.tactical.weapon_skill_return(1000);
        h.state.dancer_state.hasten(u32::MAX);
        send(&mut h, Command::UseStep(crate::dancer::Step::Quickstep));
        if !h.state.job_kit.active(Effect::Presto) {
            break;
        }
        assert_eq!(h.state.dancer_state.finishing_moves(), 0, "a miss");
        h.state.job_kit.raise(0, Effect::Presto, 30 * TICKS, 0);
        wait(&mut h, 5);
    }
    assert_eq!(h.state.dancer_state.finishing_moves(), 5);
    let id = h.state.practice.unwrap().opponent.npc_id();
    assert_eq!(h.state.dancer_state.step_penalty(id).0, 25);
}

#[test]
fn triple_shot_uses_more_ammunition_for_more_damage() {
    let mut h = ready(Job::Corsair);
    let item = crate::inventory::Item::decode(17296).unwrap();
    assert!(h.state.inventory.add(item, 60));
    h.state
        .inventory
        .loadout
        .set(crate::loadout::Slot::Ammo, Some(item));
    let shot = crate::ranged_gear::Shot {
        range: None,
        ammo: Some(item),
        skill: crate::melee_skills::Skill::Throwing,
        class: crate::ranged_gear::Class::Thrown,
        damage: 5,
        launcher_delay: 0,
        ammo_delay: 276,
        consume: Some(item),
    };
    assert_eq!(kit_99::more_shots(&mut h.state, shot), 0);
    assert!(used(&mut h, Ability::TripleShot));
    let had = h.state.inventory.count(item);
    let more: u16 = (0..20)
        .map(|_| kit_99::more_shots(&mut h.state, shot))
        .sum();
    assert!((2..40).contains(&more) && more.is_multiple_of(2), "{more}");
    assert_eq!(h.state.inventory.count(item), had - more);
}

#[test]
fn perpetuance_and_saboteur_double_what_a_spell_lasts() {
    let mut h = ready(Job::RedMage);
    learn(&mut h, Scroll::HasteII);
    learn(&mut h, Scroll::RefreshII);
    // Without it a spell runs down at once.
    cast_real(&mut h, Spell::HasteII);
    let plain = h.state.job_kit.held(0, Effect::HasteII).unwrap().left;
    wait(&mut h, 60);
    assert!(h.state.job_kit.held(0, Effect::HasteII).unwrap().left <= plain - 60);
    h.state.job_kit.end(0, Effect::HasteII);
    let recast = u64::from(h.state.real_magic.remaining(Spell::HasteII));
    wait(&mut h, recast + 1);
    for spell in [Spell::HasteII, Spell::RefreshII] {
        h.state.job_kit.raise(0, Effect::Perpetuance, 60 * TICKS, 0);
        let caps = h.state.resource_caps();
        h.state.magic.mana = caps.mp;
        cast_real(&mut h, spell);
        assert!(!h.state.job_kit.active(Effect::Perpetuance), "spent");
        let left = |h: &Authority| match spell {
            Spell::HasteII => h.state.job_kit.held(0, Effect::HasteII).unwrap().left,
            _ => h.state.real_magic.effects.left(0, spell).unwrap(),
        };
        let first = left(&h);
        wait(&mut h, 120);
        assert!(left(&h) + 1 >= first, "{spell:?} stands still");
        let key = perpetuated(0, spell as u16);
        let mark = h.state.job_kit.mark(key, Mark::Perpetuated).unwrap();
        assert!(mark.left + 130 >= first, "for as long again");
        // Leaving the area forgets monsters, not this.
        h.state.job_kit.forget_all();
        assert!(h.state.job_kit.mark(key, Mark::Perpetuated).is_some());
        h.state
            .job_kit
            .set_mark(key, Mark::Perpetuated, 1, spell as u16);
        wait(&mut h, 10);
        let after = left(&h);
        wait(&mut h, 60);
        assert!(left(&h) + 59 <= after, "then it runs down");
    }
    engage(&mut h);
    learn(&mut h, Scroll::Distract);
    for _ in 0..30 {
        h.state.job_kit.raise(0, Effect::Saboteur, 60 * TICKS, 0);
        h.state.magic.mana = h.state.resource_caps().mp;
        let recast = u64::from(h.state.real_magic.remaining(Spell::Distract));
        wait(&mut h, recast + 1);
        if h.state.practice.is_none_or(|r| !r.active()) {
            engage(&mut h);
        }
        cast_real(&mut h, Spell::Distract);
        let id = h.state.practice.unwrap().opponent.npc_id();
        if let Some(m) = h.state.job_kit.mark(id, Mark::Distracted) {
            assert!(!h.state.job_kit.active(Effect::Saboteur));
            // Two minutes unresisted, so only Saboteur gives more.
            if m.left > 200 * TICKS {
                return;
            }
        }
    }
    panic!("no whole Distract landed");
}

#[test]
fn battuta_raises_the_parry_rate_and_answers_a_parry() {
    let mut h = ready(Job::RuneFencer);
    engage(&mut h);
    assert_eq!(h.state.battuta_parry(), 0);
    let now = h.state.clock.ticks();
    let s = h.state.as_mut();
    s.expansion
        .start(crate::expansion_runtime::Timer::Battuta, now);
    s.expansion.ward_runes = vec![crate::rune_fencer::Rune::Ignis; 3];
    assert_eq!(s.battuta_parry(), 36);
    let round = s.practice.unwrap();
    let parry = crate::battle::Kind::Defended {
        opponent: round.opponent,
        recipient: 0,
        skill: crate::melee_skills::Skill::Parry,
    };
    s.battle.push(now - 1, parry);
    let before = round.enemy_hp;
    kit_99::tick(s);
    let after = s.practice.unwrap().enemy_hp;
    assert_eq!(after, before.saturating_sub(3 * 6));
}

#[test]
fn correlation_and_convergence_change_blue_magic() {
    let mut h = ready(Job::BlueMage);
    assert_eq!(kit_99::converge(&mut h.state), 0);
    h.state.job_kit.raise(0, Effect::Convergence, 60 * TICKS, 0);
    kit_99::converge(&mut h.state);
    assert!(!h.state.job_kit.active(Effect::Convergence));
    let t = crate::lsb_mobs::tables().unwrap();
    let of = |kind: &str| {
        t.spawns
            .iter()
            .map(|s| s.id)
            .find(|id| crate::roe::ecosystem(*id) == Some(kind))
            .unwrap()
    };
    // Sprout Smack is a plantoid's: strong against beasts, weak to vermin.
    let smack = crate::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == "Sprout Smack")
        .unwrap()
        .native;
    assert_eq!(kit_99::correlation(&h.state, smack, of("beast")), 1250);
    assert_eq!(kit_99::correlation(&h.state, smack, of("vermin")), 750);
    assert_eq!(kit_99::correlation(&h.state, smack, of("bird")), 1000);
}
