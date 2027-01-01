use super::session_rules_tests::camp;
use super::*;
use crate::gear_mods::Mod;

fn won(h: &Authority) -> (u32, u16) {
    h.state
        .battle
        .entries()
        .iter()
        .rev()
        .find_map(|e| match e.kind {
            crate::battle::Kind::Won { xp, chain, .. } => Some((xp, chain)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_defeat_within_the_time_pays_the_chains_bonus() {
    let mut first = camp::enemy(None);
    let round = |h: &Authority| h.state.practice.unwrap();
    camp::win(&mut first);
    let level = crate::melee_skills::career_level(first.state.career);
    let base = crate::check::base(crate::melee_skills::foe_level(round(&first)), level);
    assert!(base >= 200, "the camp's monster counts: {base}");
    let (plain, chain) = won(&first);
    assert_eq!(chain, 0);
    assert_eq!(first.state.job_kit.chain.parts().0, 1);
    // The same fight with a chain of three behind it.
    let mut third = camp::enemy(None);
    for _ in 0..3 {
        third.state.job_kit.chain.defeat(level, 200);
    }
    camp::win(&mut third);
    assert_eq!(won(&third), (plain * 130 / 100, 3));
    // The record travels with the checkpoint, and its clock runs.
    let saved = third.checkpoint();
    let mut back = camp::enemy(None);
    back.restore(saved).unwrap();
    assert_eq!(back.state.job_kit, third.state.job_kit);
    let left = back.state.job_kit.chain.parts().1;
    back.advance(1. / 60.).unwrap();
    assert_eq!(back.state.job_kit.chain.parts().1, left - 1);
}

#[test]
fn a_meal_gives_what_worn_gear_can_give_too() {
    let mut h = camp::enemy(None);
    let eat = |h: &mut Authority, f: &crate::meals::Food| {
        h.state.meal = crate::meals::Meal::eat(f);
    };
    let food = |m: Mod| {
        crate::meals::foods()
            .iter()
            .find(|f| f.more.iter().any(|(have, _)| *have == m))
            .unwrap()
    };
    for m in [
        Mod::RestHp,
        Mod::RestMp,
        Mod::StoreTp,
        Mod::RangedAccuracy,
        Mod::SleepResist,
        Mod::UndeadKiller,
        Mod::MagicAccuracy,
    ] {
        h.state.meal = Default::default();
        let before = h.state.gear(m);
        eat(&mut h, food(m));
        assert!(h.state.gear(m) > before, "{m:?}");
    }
    // Enmity: the meal's percent of a hit's threat.
    h.state.meal = Default::default();
    assert_eq!(h.state.scale_enmity(100), 100);
    let hot = food(Mod::Enmity);
    eat(&mut h, hot);
    let points = h.state.meal.modifier(Mod::Enmity);
    assert_eq!(i32::from(h.state.scale_enmity(100)), 100 + points);
    // Ranged attack and accuracy, by percent.
    let shot = crate::meals::foods()
        .iter()
        .find(|f| f.effects.ranged_attack_percent.0 > 0)
        .unwrap();
    assert!(shot
        .labels()
        .iter()
        .any(|l| l.starts_with("Ranged Attack +")));
}

use super::merit_tests::with;
use super::re794_tests::{camp_at, send, ENEMY};
use crate::job_kit::{Ability, Effect, Mark, TICKS};
use crate::jobs::Job;

/// A camp at 75 whose main `job` may use its kit.
fn kit(job: Job, level: u8) -> Authority {
    let mut h = camp_at(job, 75, level, true);
    h.state.dancer_available = true;
    h.state.scholar_available = true;
    h
}
fn engage(h: &mut Authority) {
    assert!(send(h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(h, Command::Engage));
}
fn used(h: &mut Authority, a: Ability) -> bool {
    send(h, Command::JobKit(a))
}

#[test]
fn every_ability_is_refused_to_other_jobs_and_below_its_level() {
    let h = kit(Job::Warrior, 75);
    for a in Ability::ALL {
        assert!(h.state.job_kit_blocker(*a).is_some(), "{a:?}");
    }
    let mut low = kit(Job::Dancer, 39);
    low.state.tactical.weapon_skill_return(3000);
    assert_eq!(
        low.state.job_kit_blocker(Ability::HasteSamba),
        Some("Your level is too low")
    );
    assert_eq!(low.state.job_kit_blocker(Ability::HealingWaltz), None);
    // A merit ability waits for its merit.
    let mut full = kit(Job::Dancer, 75);
    assert!(full.state.job_kit_blocker(Ability::SaberDance).is_some());
    with(&mut full, "saber_dance", 1);
    assert_eq!(full.state.job_kit_blocker(Ability::SaberDance), None);
}

#[test]
fn haste_samba_costs_tp_gives_haste_and_survives_a_save() {
    let mut h = kit(Job::Dancer, 75);
    assert!(!used(&mut h, Ability::HasteSamba), "no TP");
    h.state.tactical.weapon_skill_return(1000);
    let before = h.state.gear(Mod::Haste);
    let tp = h.state.tactical.amount();
    assert!(used(&mut h, Ability::HasteSamba));
    assert_eq!(h.state.tactical.amount(), tp - 350);
    assert_eq!(h.state.gear(Mod::Haste), before + 500);
    assert!(!used(&mut h, Ability::HasteSamba), "the sambas' recast");
    let saved = h.checkpoint();
    let mut back = kit(Job::Dancer, 75);
    back.restore(saved).unwrap();
    assert!(back.state.job_kit.active(Effect::HasteSamba));
    for _ in 0..120 * TICKS {
        super::job_kit_actions::tick(&mut back.state);
    }
    assert!(!back.state.job_kit.active(Effect::HasteSamba));
}

#[test]
fn steps_and_flourishes_trade_finishing_moves() {
    let mut h = kit(Job::Dancer, 75);
    assert_eq!(
        h.state.job_kit_blocker(Ability::BuildingFlourish),
        Some("No Finishing Moves")
    );
    engage(&mut h);
    h.state.dancer_state.add_finishing_moves(3);
    let before = h.state.tactical.amount();
    assert!(used(&mut h, Ability::ReverseFlourish));
    // Three moves: 95 each and five times their square.
    assert_eq!(h.state.tactical.amount(), before + 95 * 3 + 45);
    assert_eq!(h.state.dancer_state.finishing_moves(), 0);
    // One family: Building Flourish waits with it.
    h.state.dancer_state.add_finishing_moves(1);
    assert_eq!(
        h.state.job_kit_blocker(Ability::BuildingFlourish),
        Some("Ability cooldown")
    );
    assert!(used(&mut h, Ability::AnimatedFlourish));
    // Stutter Step: a daze a landed step, up to five.
    h.state.tactical.weapon_skill_return(3000);
    let mut landed = 0;
    for _ in 0..12 {
        h.state.dancer_state.dance_step(false);
        for _ in 0..6 * TICKS {
            h.state.dancer_state.tick();
            super::job_kit_actions::tick(&mut h.state);
        }
        if h.state.job_kit_blocker(Ability::StutterStep).is_none() {
            h.state.tactical.weapon_skill_return(100);
            used(&mut h, Ability::StutterStep);
            landed = h
                .state
                .job_kit
                .mark(ENEMY, Mark::Weakened)
                .map_or(landed, |m| m.power);
        }
    }
    assert!(landed >= 2, "{landed}");
    assert!(super::job_kit_actions::weakened(&h.state, ENEMY) >= 15);
}

#[test]
fn a_stratagem_needs_its_arts_and_takes_a_charge() {
    let mut h = kit(Job::Scholar, 75);
    assert_eq!(
        h.state.job_kit_blocker(Ability::Celerity),
        Some("Requires Light Arts")
    );
    assert!(send(&mut h, Command::UseArts(crate::scholar::Arts::Light)));
    let charges = h.state.scholar_state.charges(75);
    assert!(used(&mut h, Ability::Celerity));
    assert!(used(&mut h, Ability::AddendumWhite));
    assert_eq!(h.state.scholar_state.charges(75), charges - 2);
    // The original's one-second wait, then the effect itself.
    assert_eq!(
        h.state.job_kit_blocker(Ability::Celerity),
        Some("Ability cooldown")
    );
    h.state.job_kit.ready(Ability::Celerity);
    assert_eq!(
        h.state.job_kit_blocker(Ability::Celerity),
        Some("The effect is already active")
    );
    assert!(h.state.job_kit_blocker(Ability::Alacrity).is_some());
    // The other Arts end both.
    let mut other = h.checkpoint();
    other.scholar_state.hasten(u32::MAX);
    h.restore(other).unwrap();
    h.advance(1. / 60.).unwrap();
    assert!(send(&mut h, Command::UseArts(crate::scholar::Arts::Dark)));
    assert!(!h.state.job_kit.active(Effect::AddendumWhite));
    assert!(!h.state.job_kit.active(Effect::Celerity));
}

#[test]
fn addenda_open_their_spells_and_accession_doubles_the_cost() {
    use super::scholar_kit_actions as kit_magic;
    use crate::spellbook::Spell;
    let mut h = kit(Job::Scholar, 75);
    assert_eq!(
        kit_magic::addendum_blocker(&h.state, Spell::Poisona),
        Some("Requires Addendum: White")
    );
    assert_eq!(kit_magic::addendum_blocker(&h.state, Spell::Cure), None);
    h.state
        .job_kit
        .raise(0, Effect::AddendumWhite, 7200 * TICKS, 0);
    assert_eq!(kit_magic::addendum_blocker(&h.state, Spell::Poisona), None);
    assert!(kit_magic::addendum_blocker(&h.state, Spell::Sleep).is_some());
    // Enlightenment opens both.
    h.state
        .job_kit
        .raise(0, Effect::Enlightenment, 60 * TICKS, 0);
    assert_eq!(kit_magic::addendum_blocker(&h.state, Spell::Sleep), None);
    // Another job needs no Addendum.
    let mage = kit(Job::WhiteMage, 75);
    assert_eq!(
        kit_magic::addendum_blocker(&mage.state, Spell::Poisona),
        None
    );
    assert_eq!(kit_magic::cost_percent(&h.state, Spell::Cure as u16), None);
    h.state.job_kit.raise(0, Effect::Accession, 60 * TICKS, 0);
    assert_eq!(
        kit_magic::cost_percent(&h.state, Spell::Cure as u16),
        Some(200)
    );
    kit_magic::finished(&mut h.state, Spell::Cure).unwrap();
    assert!(!h.state.job_kit.active(Effect::Accession));
    assert!(!h.state.job_kit.active(Effect::Enlightenment));
    assert!(h.state.job_kit.active(Effect::AddendumWhite));
}

#[test]
fn sublimation_stores_mp_for_hp_and_gives_it_back() {
    let mut h = kit(Job::Scholar, 75);
    h.state.magic.mana = 0;
    let hp = h.state.health.hp;
    assert!(used(&mut h, Ability::Sublimation));
    assert_eq!(h.state.job_kit.recast(Ability::Sublimation), 0);
    for _ in 0..30 * TICKS {
        super::job_kit_actions::tick(&mut h.state);
    }
    // Ten pulses of (75 - 15) / 10 MP and two HP.
    assert_eq!(h.state.job_kit.power(Effect::Sublimation), Some(60));
    assert_eq!(h.state.health.hp, hp - 20);
    assert!(used(&mut h, Ability::Sublimation));
    assert_eq!(h.state.magic.mana, 60);
    assert_eq!(
        h.state.job_kit.recast(Ability::Sublimation),
        30 * TICKS,
        "the wait begins now"
    );
    // Low HP completes it.
    h.state.job_kit.ready(Ability::Sublimation);
    h.state.health.hp = h.state.resource_caps().hp / 2;
    assert!(used(&mut h, Ability::Sublimation));
    for _ in 0..3 * TICKS {
        super::job_kit_actions::tick(&mut h.state);
    }
    assert!(h.state.job_kit.active(Effect::SublimationComplete));
}

#[test]
fn scholar_gear_helps_sublimation_and_the_quick_stratagems() {
    use super::{gear_tests::wear, scholar_kit_actions as kit_magic};
    use crate::spellbook::Spell;
    let mut h = kit(Job::Scholar, 75);
    // Argute Gown: one more MP and one more HP a pulse.
    wear(&mut h, &[11307]);
    let hp = h.state.health.hp;
    assert!(used(&mut h, Ability::Sublimation));
    for _ in 0..30 * TICKS {
        super::job_kit_actions::tick(&mut h.state);
    }
    assert_eq!(h.state.job_kit.power(Effect::Sublimation), Some(70));
    assert_eq!(h.state.health.hp, hp - 30);
    // Argute Loafers count only in the spell's own weather.
    wear(&mut h, &[11398]);
    let fire = Spell::Fire as u16;
    h.state.job_kit.raise(0, Effect::Hailstorm, 180 * TICKS, 0);
    assert_eq!(kit_magic::quick_gear(&h.state, fire), 0);
    h.state.job_kit.end(0, Effect::Hailstorm);
    h.state.job_kit.raise(0, Effect::Firestorm, 180 * TICKS, 0);
    assert_eq!(kit_magic::quick_gear(&h.state, fire), 10);
}

#[test]
fn consume_mana_turns_every_mp_into_the_next_hit() {
    let mut h = kit(Job::DarkKnight, 75);
    h.state.magic.mana = 0;
    assert_eq!(
        h.state.job_kit_blocker(Ability::ConsumeMana),
        Some("You have no MP")
    );
    h.state.magic.mana = 80;
    assert!(used(&mut h, Ability::ConsumeMana));
    assert_eq!(super::job_kit_actions::consumed(&h.state), Some(8));
    engage(&mut h);
    for _ in 0..60 * 50 {
        if h.state.practice.is_some_and(|r| !r.active()) {
            break;
        }
        if !h.state.job_kit.active(Effect::ConsumeMana) {
            break;
        }
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.job_kit.active(Effect::ConsumeMana));
    assert!(h.state.magic.mana < 8, "{}", h.state.magic.mana);
}

#[test]
fn konzen_ittai_majesty_and_apogee() {
    let mut h = kit(Job::Samurai, 75);
    assert_eq!(
        h.state.job_kit_blocker(Ability::KonzenIttai),
        Some("Engage an enemy first")
    );
    engage(&mut h);
    assert!(used(&mut h, Ability::KonzenIttai));
    assert_eq!(h.state.dancer_chainbound.map(|c| c.0), Some(ENEMY));

    let mut p = kit(Job::Paladin, 75);
    let before = p.state.gear_cure_potency();
    assert!(used(&mut p, Ability::Majesty));
    assert_eq!(p.state.gear_cure_potency(), before + 25);

    let mut s = kit(Job::Summoner, 75);
    assert!(used(&mut s, Ability::Apogee));
    assert!(s.state.job_kit.active(Effect::Apogee));

    // Without a pet or its tools the pet abilities say why.
    let d = kit(Job::Dragoon, 75);
    assert_eq!(
        d.state.job_kit_blocker(Ability::SpiritBond),
        Some("Call your wyvern first")
    );
    let b = kit(Job::Beastmaster, 75);
    assert_eq!(
        b.state.job_kit_blocker(Ability::BestialLoyalty),
        Some("Equip an eligible jug")
    );
}

#[test]
fn deus_ex_automata_brings_a_weak_automaton() {
    let mut h = super::puppetmaster_actions::fixture(75);
    assert!(used(&mut h, Ability::DeusExAutomata));
    let pet = h.state.pets.player();
    assert!(pet.present());
    let caps = super::puppetmaster_actions::effective_caps(&h.state, pet);
    assert_eq!(pet.hp(), caps.hp / 4, "a quarter at 75");
    assert_eq!(
        h.state.job_kit_blocker(Ability::Maintenance),
        Some("Equip an eligible automaton oil in Ammo")
    );
}
