//! re801: the shared spells past the frozen 208 slots, the Geomancer/Rune
//! Fencer gear and handbells, the Geomancy/Handbell skills in the potency
//! rule, and Valiance/Liement on the party.
use super::re796_tests::{cast, engage, expansion_at, intent, send, wait};
use super::*;
use crate::expansion_runtime::{Ability, Intent};
use crate::geomancy;
use crate::inventory::Item;
use crate::jobs::Job;
use crate::loadout::Slot;
use crate::rune_fencer::Rune;
use crate::spellbook::{Scroll, Spell};

/// The re796 fixture's `job` at `level` up to 99 (the level limit opened
/// through every Beyond quest, the re794 way).
pub(super) fn expansion_99(job: Job, level: u8) -> Authority {
    if level <= 75 {
        return expansion_at(job, level, None);
    }
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    let rules = |c| crate::job_content::rules_for(c).unwrap();
    for j in Job::EXPANSION {
        assert!(career.unlock_expansion_job(j));
    }
    let context = crate::jobs::ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    assert!(career.change_main(job, context, rules(career)).unwrap());
    for q in crate::limit_break::beyond::QUESTS {
        career.unlock_beyond(q.to).unwrap();
    }
    let xp = crate::campaign::progression_99()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules(career)).unwrap();
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.restore(cp).unwrap();
    h.state.magic.mana = h.state.resource_caps().mp;
    h
}

/// Adopts additional magic (the shared catalog's gate) as the existing
/// additional-magic fixtures do.
pub(super) fn with_additional(h: &mut Authority) {
    h.state.absorption_available = true;
    h.state.additional_available = true;
    let career = h.state.career;
    if !h.state.real_magic.additional_enabled() {
        h.state.real_magic.adopt_additional(career, true).unwrap();
    }
    assert!(h.state.real_magic.additional_enabled());
}

pub(super) fn learn(h: &mut Authority, scroll: Scroll) {
    assert!(h.state.inventory.add(scroll.item(), 1));
    let journey = h.state.journey;
    let mut career = h.state.career;
    assert!(h
        .state
        .real_magic
        .learn_scroll(&mut career, &mut h.state.inventory, scroll, journey)
        .unwrap());
    h.state.career = career;
}

pub(super) fn cast_real(h: &mut Authority, spell: Spell) {
    // The wait after the spell before is not what these tests are about.
    h.state.aftercast = Default::default();
    assert_eq!(h.state.real_spell_blocker(spell), None, "{spell:?}");
    assert!(send(h, Command::CastReal(spell)), "{spell:?}");
    wait(h, u64::from(spell.definition().casting_ticks) + 2);
}

#[test]
fn shared_spells_past_the_frozen_slots_learn_cast_and_recast() {
    let mut h = expansion_99(Job::RuneFencer, 99);
    with_additional(&mut h);
    assert_eq!(
        h.state.real_spell_blocker(Spell::ShellV),
        Some("Learn the scroll first")
    );
    learn(&mut h, Scroll::ShellV);
    assert!(h.state.real_magic.knows(h.state.career, Spell::ShellV));
    assert!(h.state.real_magic.expansion_used());
    // Shell V: the strongest of one effect counts in incoming magic.
    let before = h.state.real_magic.effects.magical(0, 1024);
    cast_real(&mut h, Spell::ShellV);
    assert!(
        h.state
            .real_magic
            .effects
            .expansion_remaining(0, Spell::ShellV)
            > 0
    );
    assert_eq!(
        h.state.real_magic.effects.magical(0, 1024),
        1024 - crate::expansion_magic::SHELL_V_POWER
    );
    assert!(h.state.real_magic.effects.magical(0, 1024) < before);
    assert!(h.state.real_magic.remaining(Spell::ShellV) > 0);
    // Crusade raises enmity 30%.
    learn(&mut h, Scroll::Crusade);
    wait(&mut h, 30);
    cast_real(&mut h, Spell::Crusade);
    assert_eq!(super::crusade_enmity(&h.state, 100), 130);
    // Regen IV pulses 30 HP every 3 s.
    learn(&mut h, Scroll::RegenIV);
    wait(&mut h, 30);
    cast_real(&mut h, Spell::RegenIV);
    let caps = h.state.resource_caps();
    h.state.health.hp = caps.hp / 2;
    let hp = h.state.health.hp;
    wait(&mut h, 181);
    assert!(h.state.health.hp >= hp + crate::expansion_magic::REGEN_IV_POWER);
    // A Geomancer may not learn Rune Fencer's Crusade.
    let mut g = expansion_99(Job::Geomancer, 99);
    with_additional(&mut g);
    assert!(!g.state.real_magic.can_learn(g.state.career, Spell::Crusade));
    assert!(g.state.real_magic.can_learn(g.state.career, Spell::AspirII));
}

#[test]
fn ra_spells_hit_around_the_target_and_theurgic_focus_raises_them() {
    let mut h = expansion_99(Job::Geomancer, 99);
    with_additional(&mut h);
    learn(&mut h, Scroll::Stonera);
    engage(&mut h);
    let hp = h.state.practice.unwrap().enemy_hp;
    cast_real(&mut h, Spell::Stonera);
    assert!(h.state.practice.is_none_or(|r| r.enemy_hp < hp));
    // Theurgic Focus (80): +50 magic attack on -ra spells.
    let plain = crate::campaign_magic::entry(Spell::Stonera).potency;
    assert!(intent(&mut h, Intent::Ability(Ability::TheurgicFocus)));
    assert!(h.state.expansion.active(
        crate::expansion_runtime::Timer::TheurgicFocus,
        h.state.clock.ticks()
    ));
    assert!(
        Spell::Stonera.ra() && Spell::Stonera.area_damage() && Spell::Stonera.elemental_attack()
    );
    assert!(plain > crate::elemental_area_magic::entry(Spell::Stonega).potency);
}

#[test]
fn geomancer_gear_handbells_and_skills_feed_the_potency_rule() {
    let mut h = expansion_99(Job::Geomancer, 99);
    let caps = h.state.resource_caps();
    let defense = h.state.inventory.loadout.defense();
    for item in [Item::GeomancyTunic, Item::Dunna] {
        assert!(h.state.inventory.add(item, 1));
    }
    let career = h.state.career;
    assert!(h
        .state
        .inventory
        .equip_slot(Slot::Body, Some(Item::GeomancyTunic), career));
    assert!(h
        .state
        .inventory
        .equip_slot(Slot::Range, Some(Item::Dunna), career));
    assert_eq!(h.state.inventory.loadout.defense(), defense + 91);
    assert_eq!(h.state.resource_caps().mp, caps.mp + 75);
    assert!(crate::expansion_gear::holds_new_items(
        &h.state.inventory,
        &h.state.storage
    ));
    // A handbell is the main Geomancer's: a Rune Fencer may not hold it.
    let r = expansion_99(Job::RuneFencer, 99);
    assert!(!crate::loadout::allowed(
        r.state.career,
        Slot::Range,
        Item::Dunna
    ));
    assert!(!crate::loadout::allowed(
        r.state.career,
        Slot::Body,
        Item::GeomancyTunic
    ));
    assert!(crate::loadout::allowed(
        r.state.career,
        Slot::Body,
        Item::RuneistCoat
    ));
    // The combined skill: Geomancy at the cap before adoption, the trained
    // Handbell skill (0) plus Dunna's +18, and "Geomancy +5".
    let cap = crate::expansion_gear::cap_tenths(99) / 10;
    assert_eq!(
        super::expansion_actions::geomancy_skill(&h.state, 99),
        (cap + 18, 5)
    );
    let fury = geomancy::by_name("Indi-Fury").unwrap();
    cast(&mut h, "Indi-Fury");
    let aura = h.state.expansion.indi.unwrap();
    assert_eq!(
        aura.potency_tenths,
        fury.potency_tenths(cap + 18) + 5 * fury.effect.bonus_multiplier_tenths()
    );
    // The cast adopted the skill record (Geomancy seeded at the cap) and
    // trained Handbell.
    let skills = h.state.real_magic.geomancy_skills;
    assert!(skills.adopted());
    assert_eq!(skills.raw().0, crate::expansion_gear::cap_tenths(99));
    assert!(skills.raw().1 > 0);
}

#[test]
fn valiance_and_liement_reach_the_party_within_ten_metres() {
    let mut h = expansion_99(Job::RuneFencer, 99);
    assert!(intent(&mut h, Intent::Rune(Rune::Unda)));
    // A companion the ward reached (the fixture's party may be empty: mark it).
    h.state.expansion.ward_runes = vec![Rune::Unda];
    h.state.expansion.ward_party = 1 << 1;
    let now = h.state.clock.ticks();
    h.state
        .expansion
        .start(crate::expansion_runtime::Timer::Valiance, now);
    let element = geomancy::Element::Fire;
    assert_eq!(
        h.state.expansion_elemental(1, element, 1000),
        crate::job_traits::reduce(1000, crate::rune_fencer::WARD_PERCENT)
    );
    assert_eq!(
        h.state.expansion_elemental(2, element, 1000),
        1000,
        "not reached"
    );
    h.state
        .expansion
        .end(crate::expansion_runtime::Timer::Valiance);
    h.state
        .expansion
        .start(crate::expansion_runtime::Timer::Liement, now);
    assert_eq!(h.state.expansion_elemental(1, element, 1000), 0);
    assert_eq!(h.state.expansion.member_absorbed[0].get(), 1000);
}

/// A character who has been a Bard carries the master tempo record into every
/// other job: with Haste on, every spell is paid without an error, whether or
/// not the record has a slot for it.
#[test]
fn a_former_bard_with_haste_pays_every_spell() {
    use crate::bard_tempo::Channel;
    let mut h = expansion_99(Job::RuneFencer, 99);
    with_additional(&mut h);
    assert!(h.state.bard_tempo.adopted());
    assert!(h.state.real_magic.effects.apply(0, Spell::Haste));
    let (mut with_slot, mut without) = (0, 0);
    for id in 1..=u16::MAX {
        let Ok(spell) = Spell::decode(id) else {
            continue;
        };
        let channel = Channel::PlayerSpell(spell);
        let base = u32::from(h.state.real_magic.definition(spell).recast_ticks);
        let mut hasted = h.state.clone();
        hasted.bard_tempo.retire(channel);
        let paid = bard_tempo_actions::prepare_spell(&hasted, channel, base, id)
            .unwrap_or_else(|e| panic!("{spell:?}: {e}"));
        assert_eq!(paid.is_some(), channel.index().is_some(), "{spell:?}");
        if let Some(paid) = paid {
            assert!(base < 2 || paid.receipt(channel).is_some(), "{spell:?}");
            with_slot += 1;
        } else {
            without += 1;
        }
    }
    assert!(with_slot > 200 && without > 20, "{with_slot} {without}");
}
