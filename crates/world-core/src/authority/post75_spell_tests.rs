//! The level 76-99 tiers of the engine's existing spell families
//! (`expansion_magic`): a level-99 character of the job learns and casts
//! each family's new tier, and the tier works at its own magnitude, not the
//! lower tier's.
use super::re796_tests::{engage, send, wait};
use super::re801_tests::{cast_real, expansion_99, learn, with_additional};
use super::*;
use crate::expansion_magic as xm;
use crate::jobs::Job;
use crate::spellbook::{Scroll, Spell};

fn ready(job: Job, level: u8) -> Authority {
    let mut h = expansion_99(job, level);
    with_additional(&mut h);
    h
}

#[test]
fn the_new_tiers_are_their_jobs_at_the_tables_levels_only() {
    // Learnable from the tier's level, never at 75 or by another job.
    for (job, spell, level) in [
        (Job::WhiteMage, Spell::CureVI, 80),
        (Job::BlackMage, Spell::FireV, 86),
        (Job::Scholar, Spell::StoneV, 79),
        (Job::BlackMage, Spell::Stoneja, 81),
        (Job::RedMage, Spell::ProtectV, 77),
        (Job::RedMage, Spell::RefreshII, 82),
        (Job::Scholar, Spell::RegenV, 99),
        (Job::Paladin, Spell::HolyII, 99),
    ] {
        assert_eq!(xm::level(spell, job), Some(level), "{spell:?}");
        let h = ready(job, 75);
        assert!(
            !h.state.real_magic.can_learn(h.state.career, spell),
            "{spell:?} at 75"
        );
        let h = ready(job, level);
        assert!(
            h.state.real_magic.can_learn(h.state.career, spell),
            "{spell:?}"
        );
    }
    let h = ready(Job::RedMage, 99);
    assert!(!h.state.real_magic.can_learn(h.state.career, Spell::CureVI));
    assert!(!h.state.real_magic.can_learn(h.state.career, Spell::Firaja));
}

#[test]
fn tier_v_nukes_and_the_ja_spells_hit_through_the_shared_damage_paths() {
    let mut h = ready(Job::BlackMage, 99);
    learn(&mut h, Scroll::FireV);
    learn(&mut h, Scroll::Firaja);
    engage(&mut h);
    let hp = h.state.practice.unwrap().enemy_hp;
    cast_real(&mut h, Spell::FireV);
    assert!(h.state.practice.is_none_or(|r| r.enemy_hp < hp));
    assert!(h.state.real_magic.remaining(Spell::FireV) > 0);
    assert!(Spell::FireV.elemental_attack() && !Spell::FireV.area_damage());
    assert!(Spell::Firaja.elemental_attack() && Spell::Firaja.area_damage());
    if h.state.practice.is_some_and(|r| r.active()) {
        let hp = h.state.practice.unwrap().enemy_hp;
        h.state.magic.mana = h.state.resource_caps().mp;
        cast_real(&mut h, Spell::Firaja);
        assert!(h.state.practice.is_none_or(|r| r.enemy_hp < hp));
    }
}

#[test]
fn holy_ii_strikes_the_target() {
    let mut h = ready(Job::WhiteMage, 99);
    learn(&mut h, Scroll::HolyII);
    engage(&mut h);
    let hp = h.state.practice.unwrap().enemy_hp;
    cast_real(&mut h, Spell::HolyII);
    assert!(h.state.practice.is_none_or(|r| r.enemy_hp < hp));
    assert!(Spell::HolyII.divine_attack());
}

#[test]
fn the_new_cures_heal_by_their_own_power() {
    let mut h = ready(Job::WhiteMage, 99);
    learn(&mut h, Scroll::CureVI);
    learn(&mut h, Scroll::CuragaV);
    learn(&mut h, Scroll::CuraII);
    let cure_v = crate::campaign_magic::entry(Spell::CureV).potency;
    let cure_vi = xm::entry(Spell::CureVI).potency;
    assert!(cure_vi > cure_v);
    let caps = h.state.resource_caps();
    for spell in [Spell::CureVI, Spell::CuragaV] {
        h.state.health.hp = 1;
        h.state.magic.mana = caps.mp;
        cast_real(&mut h, spell);
        let healed = h
            .state
            .spell_healing_potency(spell, h.state.spell_healing_base(spell));
        assert_eq!(h.state.health.hp, (1 + healed).min(caps.hp), "{spell:?}");
        wait(&mut h, 60);
    }
    h.state.health.hp = 1;
    h.state.magic.mana = caps.mp;
    cast_real(&mut h, Spell::CuraII);
    let expected = h.state.tactical.abilities.healing_amount(
        0,
        Spell::CuraII,
        h.state
            .spell_healing_potency(Spell::CuraII, h.state.spell_healing_base(Spell::CuraII)),
    );
    assert!(expected < caps.hp);
    assert_eq!(h.state.health.hp - 1, expected);
}

#[test]
fn protect_v_regen_v_and_refresh_ii_hold_their_own_power() {
    // Protect V on the party: the Defense the support book's Protect IV
    // would give is exceeded.
    let mut h = ready(Job::RedMage, 99);
    learn(&mut h, Scroll::ProtectV);
    learn(&mut h, Scroll::RefreshII);
    cast_real(&mut h, Spell::ProtectV);
    let protect_iv = crate::support_magic::entry(Spell::ProtectIV).potency;
    assert_eq!(
        h.state.real_magic.effects.power(0, 0),
        xm::entry(Spell::ProtectV).potency
    );
    assert!(xm::entry(Spell::ProtectV).potency > protect_iv);
    wait(&mut h, 30);
    cast_real(&mut h, Spell::RefreshII);
    assert_eq!(h.state.real_magic.effects.power(0, 3), 6);
    // The overlay needs revision 2 of the record; it round-trips.
    let record = h.state.real_magic.encode_expansion().unwrap();
    assert_eq!(xm::Book::revision(&record), Ok(2));
    let back =
        crate::real_magic::State::decode_expansion(h.state.real_magic.without_expansion(), &record)
            .unwrap();
    assert_eq!(back, h.state.real_magic);

    // Regen V pulses its own 40 HP every 3 s (Regen IV: 30).
    let mut s = ready(Job::Scholar, 99);
    learn(&mut s, Scroll::RegenV);
    cast_real(&mut s, Spell::RegenV);
    assert_eq!(xm::entry(Spell::RegenV).potency, 40);
    assert_eq!(s.state.real_magic.effects.power(0, 2), 40);
    let caps = s.state.resource_caps();
    s.state.health.hp = caps.hp / 2;
    let hp = s.state.health.hp;
    wait(&mut s, 181);
    assert!(s.state.health.hp >= hp + 40);
}

#[test]
fn the_record_keeps_revision_one_until_the_new_state_needs_two() {
    let mut h = ready(Job::WhiteMage, 99);
    learn(&mut h, Scroll::ShellV);
    let record = h.state.real_magic.encode_expansion().unwrap();
    assert_eq!(xm::Book::revision(&record), Ok(1));
    // A new tier learned still fits revision 1 (keyed by id).
    learn(&mut h, Scroll::CureVI);
    let record = h.state.real_magic.encode_expansion().unwrap();
    assert_eq!(xm::Book::revision(&record), Ok(1));
    assert_eq!(
        crate::real_magic::State::decode_expansion(h.state.real_magic.without_expansion(), &record)
            .unwrap(),
        h.state.real_magic
    );
    // A record of re801's table identity still decodes.
    let mut old = record;
    old[8..16].copy_from_slice(&xm::predecessors()[0].to_le_bytes());
    assert!(crate::real_magic::State::decode_expansion(
        h.state.real_magic.without_expansion(),
        &old
    )
    .is_ok());
}

#[test]
fn a_cure_sets_the_swing_aside_and_the_next_waits_for_its_animation() {
    let mut h = ready(Job::WhiteMage, 99);
    learn(&mut h, Scroll::Cure);
    learn(&mut h, Scroll::CureII);
    h.state.health.hp = 1;
    // Mid-swing the cure still starts; a swing that had not landed comes
    // again at once.
    let mut round = crate::practice::Round::default();
    (round.player_swing, round.cooldown, round.player_hp) = (Some(5), 90, 1);
    h.state.practice = Some(round);
    assert_eq!(h.state.real_spell_blocker(Spell::Cure), None);
    assert!(send(&mut h, Command::CastReal(Spell::Cure)));
    let round = h.state.practice.unwrap();
    assert_eq!((round.player_swing, round.cooldown), (None, 0));
    h.state.practice = None;
    wait(
        &mut h,
        u64::from(Spell::Cure.definition().casting_ticks) + 2,
    );
    assert!(h.state.real_magic.cast().is_none());
    assert_eq!(
        h.state.real_spell_blocker(Spell::CureII),
        Some("Recovering after spellcasting")
    );
    wait(&mut h, 120);
    assert_eq!(h.state.real_spell_blocker(Spell::CureII), None);
}

#[test]
fn the_sheet_tells_what_gear_and_food_add() {
    let mut h = ready(Job::WhiteMage, 99);
    let bare = h.state.player_sheet();
    let sheet = |h: &Authority| h.state.player_sheet();
    let now = h.state.player_attributes();
    for i in 0..7 {
        assert_eq!(
            i32::from(bare[i + 2].0) + bare[i + 2].1,
            i32::from(now.0[i])
        );
    }
    h.state.meal = crate::meals::Meal::eat(crate::meals::food(4381).unwrap());
    let fed = sheet(&h);
    assert_eq!(fed[2], (bare[2].0, bare[2].1 + 5));
    assert_eq!(fed[6], (bare[6].0, bare[6].1 - 2));
}
