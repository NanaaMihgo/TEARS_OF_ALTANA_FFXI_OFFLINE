//! Canonical native stat consumers: actual paid Surge, independent NPC source,
//! strongest earned traits and honest expiry. No job availability is granted.
use super::*;
use crate::{
    attributes::{Attribute, Values},
    dragoon::Ability,
    jobs::{Career, Job},
    melee_skills::Skill,
};
fn career(job: Job, level: u8) -> Career {
    let mut c =
        Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
    if level > 50 {
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
    }
    c.award(
        crate::campaign::progression()
            .unwrap()
            .threshold(level)
            .unwrap(),
        crate::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    c
}
fn fighter() -> crate::physical::Fighter {
    crate::physical::Fighter {
        level: 75,
        stats: Values([50; 7]),
        damage: 40,
        rank: 4,
        attack: 200,
        defense: 100,
        accuracy: 100,
        evasion: 100,
        staff: false,
        critical: false,
        critical_bonus: 0,
        critical_evasion: 0,
        critical_damage: 0,
        critical_defense: 0,
        immune: false,
    }
}
fn ranged_shot() -> crate::ranged_gear::Shot {
    crate::ranged_gear::shot_definition(None, Some(crate::inventory::Item::decode(17296).unwrap()))
        .unwrap()
}
#[test]
fn dragoon_stats_native_traits_compete_once_without_changing_unrelated_job_traits() {
    let mut h = dragoon_tests::fixture();
    let c = h.state.career;
    let mut f = fighter();
    crate::physical::trait_modifiers(c, true, true, &mut f);
    // re788: Accuracy Bonus II (+22) at 60.
    assert_eq!((f.attack, f.accuracy), (210, 122));
    dragoon_tests::earned_support(&mut h, Job::Ranger);
    assert_eq!(crate::ranger::accuracy_bonus(h.state.career), 22);
    let mut combined = fighter();
    crate::physical::trait_modifiers(h.state.career, true, true, &mut combined);
    assert_eq!(combined.accuracy, 122, "DRG/RNG selects22 rather than10+22");
    let shot = ranged_shot();
    let ranged = crate::ranged_combat::player(&h.state, shot);
    let expected = crate::physical::skill_accuracy(
        h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Throwing),
    ) + h.state.player_attributes().get(Attribute::Agility) / 2
        + 22
        + crate::merits::ranged_accuracy(h.state.career, h.state.merits)
        + h.state
            .dark_magic
            .stat_bonus(crate::dark_magic::Stat::Accuracy);
    assert_eq!(ranged.accuracy, expected);
    dragoon_tests::earned_support(&mut h, Job::DarkKnight);
    let mut drk = fighter();
    crate::physical::trait_modifiers(h.state.career, false, false, &mut drk);
    assert_eq!(drk.attack, 222, "supportDRK37 flat22 wins over nativeDRG10");
    dragoon_tests::earned_support(&mut h, Job::Warrior);
    let mut war = fighter();
    crate::physical::trait_modifiers(h.state.career, true, false, &mut war);
    assert_eq!(
        war.attack, 220,
        "earnedWAR37 tenpercent wins over nativeDRG10"
    );
    for (job, attack, accuracy) in [
        (Job::Warrior, 220, 100),
        (Job::DarkKnight, 235, 100),
        (Job::Ranger, 200, 100),
        (Job::Thief, 200, 100),
    ] {
        let mut old = fighter();
        crate::physical::trait_modifiers(career(job, 50), true, false, &mut old);
        assert_eq!((old.attack, old.accuracy), (attack, accuracy));
    }
}
#[test]
fn dragoon_stats_paid_surge_enters_shared_attributes_melee_ranged_and_continue_exactly_once() {
    let mut h = dragoon_tests::fixture();
    dragoon_tests::call(&mut h);
    let before = h.state.player_attributes();
    let melee = crate::physical::player(&h.state);
    let shot = ranged_shot();
    let ranged = crate::ranged_combat::player(&h.state, shot);
    assert!(dragoon_tests::send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    let bonus = h.state.dragoon.surge_strength_bonus();
    assert!(bonus > 0);
    let after = h.state.player_attributes();
    assert_eq!(
        after.get(Attribute::Strength),
        before.get(Attribute::Strength) + bonus
    );
    for a in Attribute::ALL {
        if a != Attribute::Strength {
            assert_eq!(after.get(a), before.get(a));
        }
    }
    let augmented = crate::physical::player(&h.state);
    let ranged_after = crate::ranged_combat::player(&h.state, shot);
    let attack_delta = after.get(Attribute::Strength) / 2 - before.get(Attribute::Strength) / 2;
    assert_eq!(augmented.attack, melee.attack + attack_delta);
    assert_eq!(augmented.accuracy, melee.accuracy + 25);
    assert_eq!(augmented.defense, melee.defense);
    assert_eq!(augmented.stats, after);
    assert_eq!(ranged_after.strength, after.get(Attribute::Strength));
    assert_eq!(ranged_after.attack, ranged.attack + attack_delta);
    assert_eq!(ranged_after.accuracy, ranged.accuracy + 25);
    let mut target = fighter();
    target.stats.0[Attribute::Vitality as usize] = before.get(Attribute::Strength);
    assert!(
        crate::weapon_skills::base_damage(
            crate::weapon_skills::Id::DoubleThrust,
            0,
            1000,
            augmented,
            target
        ) > crate::weapon_skills::base_damage(
            crate::weapon_skills::Id::DoubleThrust,
            0,
            1000,
            melee,
            target
        )
    );
    let cp = h.checkpoint();
    let mut continued = dragoon_tests::fixture();
    continued.restore(cp.clone()).unwrap();
    assert_eq!(continued.state.player_attributes(), after);
    assert_eq!(crate::physical::player(&continued.state), augmented);
    let other = career(Job::Warrior, 50);
    let mut untouched = Values([50; 7]);
    crate::attributes::apply_dragoon(&mut untouched, other, h.state.dragoon);
    assert_eq!(untouched, Values([50; 7]));
    for _ in 0..3600 {
        h.state.dragoon.tick(
            h.state.career,
            true,
            h.state.dragoon_rewards.merits(),
            h.state.pets.player(),
        );
    }
    dragoon_actions::reconcile(&mut h.state).unwrap();
    assert_eq!(h.state.player_attributes(), before);
    assert_eq!(crate::physical::player(&h.state), melee);
    assert_eq!(h.state.dragoon.surge_grace(), 30);
    assert_eq!(
        crate::ranged_combat::player(&h.state, shot).accuracy,
        ranged.accuracy
    );
}
#[test]
fn dragoon_stats_npc_surge_is_consumed_by_real_enemy_fighter_without_borrowing_master_modifiers() {
    let mut h = dragoon_tests::maat_host();
    assert!(h.admit_stars_trial().unwrap());
    assert!(dragoon_tests::send(
        &mut h,
        Command::SelectTarget(Some(crate::limit_break::stars::DRAGOON_MAAT))
    ));
    assert!(dragoon_tests::send(&mut h, Command::Engage));
    dragoon_tests::step(&mut h, 1);
    let round = h.state.practice.unwrap();
    let before = crate::physical::enemy(&h.state, round);
    let player = crate::physical::player(&h.state);
    assert_eq!(
        round.opponent,
        crate::practice::Opponent::Area(crate::limit_break::stars::DRAGOON_MAAT)
    );
    assert!(h.state.maat_opponent(round.opponent.npc_id()));
    assert_eq!(h.state.maat.job(), Some(Job::Dragoon));
    h.state.practice.as_mut().unwrap().enemy_hp = crate::limit_break::stars::DRAGOON_TRIAL.hp / 2;
    dragoon_tests::step(&mut h, 1);
    assert!(h.state.maat.dragoon_surge_remaining() > 0);
    let inherited = h.state.maat.dragoon_surge_strength();
    let after = crate::physical::enemy(&h.state, h.state.practice.unwrap());
    assert_eq!(
        after.stats.get(Attribute::Strength),
        before.stats.get(Attribute::Strength) + inherited
    );
    assert_eq!(
        after.attack,
        before.attack
            + (after.stats.get(Attribute::Strength) / 2
                - before.stats.get(Attribute::Strength) / 2)
    );
    assert_eq!(after.accuracy, before.accuracy + 25);
    assert_eq!(after.defense, before.defense);
    assert_eq!(crate::physical::player(&h.state), player);
    assert_eq!(h.state.practice.unwrap().opponent, round.opponent);
    assert!(h.state.maat_opponent(round.opponent.npc_id()));
}

#[test]
fn dragoon_stats_actual_hasso_and_surge_choose_one_attack_cycle_without_reducing_tp_delay() {
    let mut h = dragoon_tests::fixture();
    dragoon_tests::earned_support(&mut h, Job::Samurai);
    let spear = crate::inventory::Item::decode(16832).unwrap();
    assert!(h.state.inventory.add(spear, 1));
    assert!(dragoon_tests::send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Main,
            item: Some(spear)
        }
    ));
    let base = h.state.attack_cycle();
    let tp_delay = h.state.strike_delay();
    assert!(dragoon_tests::send(
        &mut h,
        Command::UseSamuraiAbility(crate::samurai::Ability::Hasso)
    ));
    assert_eq!(
        h.state.attack_cycle(),
        (u32::from(base) * 90 / 100).max(30) as u16
    );
    dragoon_tests::call(&mut h);
    assert!(dragoon_tests::send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    assert_eq!(
        h.state.attack_cycle(),
        (u32::from(base) * 75 / 100).max(30) as u16
    );
    assert_ne!(
        h.state.attack_cycle(),
        (u32::from(base) * 90 / 100 * 75 / 100).max(30) as u16
    );
    assert_eq!(h.state.strike_delay(), tp_delay);
    let cp = h.checkpoint();
    let mut restored = dragoon_tests::fixture();
    restored.restore(cp.clone()).unwrap();
    assert_eq!(restored.state.attack_cycle(), h.state.attack_cycle());
    assert_eq!(restored.state.strike_delay(), tp_delay);
}
