use super::re794_tests::camp_at;
use super::*;
use crate::gear_mods::Mod;
use crate::jobs::Job;
use crate::retail_merits as rm;

pub(super) fn with(h: &mut Authority, key: &str, ranks: u8) {
    let i = rm::index(key).unwrap();
    let l = &mut h.state.merits.retail;
    while l.rank(i) < ranks {
        l.grant_points(u32::from(l.next_cost(i).unwrap()));
        l.raise(i).unwrap();
    }
}

#[test]
fn the_plain_merits_reach_the_modifiers_the_gear_has() {
    for (job, key, m, each) in [
        (Job::Warrior, "enmity_increase", Mod::Enmity, 1),
        (Job::Warrior, "enmity_decrease", Mod::Enmity, -1),
        (Job::Warrior, "enemy_crit_rate", Mod::CriticalEvasion, 1),
        (
            Job::Warrior,
            "spell_interruption_rate",
            Mod::SpellInterruption,
            2,
        ),
        (Job::Monk, "kick_attack_rate", Mod::KickAttack, 1),
        (Job::Samurai, "store_tp_effect", Mod::StoreTp, 2),
        (Job::Samurai, "zanshin_attack_rate", Mod::Zanshin, 1),
        (Job::Ranger, "rapid_shot_rate", Mod::RapidShot, 1),
        (Job::RedMage, "enspell_damage", Mod::EnspellDamage, 3),
        (Job::RedMage, "magic_accuracy", Mod::MagicAccuracy, 5),
        (Job::WhiteMage, "cure_cast_time", Mod::CureCast, 4),
        (Job::WhiteMage, "bar_spell_effect", Mod::BarspellEvasion, 2),
    ] {
        let mut h = camp_at(job, 75, 75, true);
        let before = h.state.gear(m);
        with(&mut h, key, 3);
        assert_eq!(h.state.gear(m) - before, 3 * each, "{key}");
    }
    // A merit of another job gives nothing.
    let mut h = camp_at(Job::Warrior, 75, 75, true);
    with(&mut h, "kick_attack_rate", 3);
    assert_eq!(h.state.gear(Mod::KickAttack), 0);
}

#[test]
fn elemental_merits_raise_the_damage_and_the_accuracy_of_their_element() {
    use crate::spellbook::Spell;
    let mut h = camp_at(Job::BlackMage, 75, 75, true);
    let (fire, flare) = (Spell::FireIII as u16, Spell::Flare as u16);
    assert_eq!(merit_actions::spell_potency(&h.state, fire), 100);
    with(&mut h, "fire_magic_potency", 5);
    let attack = 100 + u32::from(h.state.magic_atk_bonus_percent());
    let with_ten = (100 * (attack + 10) / attack) as u16;
    assert_eq!(merit_actions::spell_potency(&h.state, fire), with_ten);
    assert_eq!(
        merit_actions::spell_potency(&h.state, Spell::BlizzardIII as u16),
        100
    );
    with(&mut h, "ancient_magic_burst_dmg", 2);
    assert_eq!(merit_actions::burst_damage(&h.state, flare), 6);
    assert_eq!(merit_actions::burst_damage(&h.state, fire), 0);
    with(&mut h, "elemental_magic_accuracy", 2);
    assert_eq!(merit_actions::spell_accuracy(&h.state, fire), 10);
    assert_eq!(
        merit_actions::spell_accuracy(&h.state, Spell::Slow as u16),
        0
    );
}

#[test]
fn a_recast_merit_cuts_a_wait_once_as_it_begins() {
    let mut h = camp_at(Job::Warrior, 75, 75, true);
    with(&mut h, "berserk_recast", 5);
    let a = crate::job_abilities::Ability::Berserk;
    h.request(Request {
        sequence: h.next_sequence(),
        command: Command::UseJobAbility(a),
    })
    .unwrap();
    let full = u32::from(a.definition().recast);
    for _ in 0..3 {
        h.advance(1. / 60.).unwrap();
    }
    let left = u32::from(h.state.tactical.abilities.recast(0, a));
    assert!(
        (full - 3010..=full - 2990).contains(&left),
        "{left} of {full}"
    );
    for _ in 0..60 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        u32::from(h.state.tactical.abilities.recast(0, a)),
        left - 60
    );
    // The save's own checks still hold.
    let saved = h.checkpoint();
    camp_at(Job::Warrior, 75, 75, true).restore(saved).unwrap();
}

#[test]
fn a_merit_without_a_rule_takes_no_points() {
    let mut l = rm::Ledger::default();
    l.activate();
    l.grant_points(30);
    for key in rm::UNWIRED {
        let i = rm::index(key).unwrap_or_else(|| panic!("{key} is no merit"));
        assert!(l.raise(i).is_err(), "{key}");
    }
    assert_eq!(l.points(), 30);
}

#[test]
fn a_longer_effect_stands_still_for_its_extra_ticks() {
    let stood = (0..3600 + 600)
        .filter(|n| crate::ability_wait::held(3600, 600, *n))
        .count();
    assert_eq!(stood, 600);
    assert!(!crate::ability_wait::held(3600, 0, 5));
}
