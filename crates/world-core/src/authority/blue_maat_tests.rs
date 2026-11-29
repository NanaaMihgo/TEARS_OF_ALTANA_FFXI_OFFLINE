//! Blue Mage Maat trial on the retained Horlais arena fixture. Analytical Blue
//! Mage career under the Blue Mage policy; no admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{jobs::Job, limit_break::stars};

fn blue_maat_host() -> Authority {
    maat_host_for(Job::BlueMage, |h| h.with_blue_content(true).unwrap())
}
fn engaged() -> Authority {
    let mut h = blue_maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::BLUE_MAAT))));
    assert!(send(&mut h, Command::Engage));
    h
}
fn count(h: &Authority, f: impl Fn(&crate::battle::Kind) -> bool) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| f(&e.kind))
        .count()
}

#[test]
fn blue_maat_trial_definition_is_unique_and_identity_extends_ninja() {
    stars::validate_definition().unwrap();
    let row = stars::BLUE_SOURCE_ROW;
    for other in stars::SOURCES.iter().chain([
        &stars::PALADIN_SOURCE_ROW,
        &stars::DARK_KNIGHT_SOURCE_ROW,
        &stars::RANGER_SOURCE_ROW,
        &stars::SAMURAI_SOURCE_ROW,
        &stars::BEASTMASTER_SOURCE_ROW,
        &stars::DRAGOON_SOURCE_ROW,
        &stars::SUMMONER_SOURCE_ROW,
        &stars::BARD_SOURCE_ROW,
        &stars::NINJA_SOURCE_ROW,
    ]) {
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::BlueMage).testimony,
        crate::inventory::Item::BlueMageTestimony
    );
    assert_ne!(stars::blue_identity(), stars::ninja_identity());
    assert_eq!(stars::Progress::arena_name(Job::BlueMage), "Horlais Peak");
}

#[test]
fn blue_maat_strikes_the_player_and_uses_azure_lore_once_at_half_hp() {
    let mut h = engaged();
    let hp = h.state.health.hp;
    let mut frames = 0;
    while count(&h, |k| {
        matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::BlueStrike { .. })
        )
    }) == 0
        && frames < 2000
    {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.health.hp < hp, "actual player HP debit");
    // Revision-11 records restore exactly mid-duel.
    let cp = h.checkpoint();
    assert_eq!(&cp.stars.encode().unwrap()[8..12], &11u32.to_le_bytes());
    assert_eq!(&cp.maat.encode().unwrap()[8..12], &11u32.to_le_bytes());
    let mut cold = blue_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Half HP opens Azure Lore once; it never repeats.
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.blue_azure_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.blue_azure_used());
    step(&mut h, 600);
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::AzureLore)
        )),
        1
    );
}

#[test]
fn blank_gaze_casts_on_maat_and_dispels_one_effect_through_the_shared_consumer() {
    let mut h = blue_maat_host();
    let spell = crate::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == "Blank Gaze")
        .unwrap()
        .native;
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::BLUE_MAAT))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    // A real cast resolves: the Blue Maat carries no effects, so nothing is
    // removed and the release records an unapplied enfeeble.
    let mana = crate::resources::caps(h.state.career).mp;
    h.state.magic.mana = mana;
    assert!(send(&mut h, Command::CastBlueMagic(spell)));
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        step(&mut h, 1);
    }
    assert!(h.state.magic.mana < mana, "Blank Gaze was paid");
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::BlueMagicEnfeeble { applied: false, .. }
        )),
        1
    );
    // The shared consumer removes exactly one saved effect.
    h.state.maat.grant_test_protect_shell();
    let id = stars::BLUE_MAAT;
    assert!(super::blue_actions::dispel_one(&mut h.state, id, 0));
    assert!(h.state.maat.dispel(0).is_some());
    assert!(h.state.maat.dispel(0).is_none());
    assert!(!super::blue_actions::dispel_one(&mut h.state, id, 0));
}

#[test]
fn voracious_trunk_steals_one_of_maats_effects_into_the_shared_support_store() {
    let mut h = blue_maat_host();
    let spell = crate::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == "Voracious Trunk")
        .unwrap()
        .native;
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::BLUE_MAAT))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    // A real cast resolves through the steal path (nothing to take here).
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::CastBlueMagic(spell)));
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        step(&mut h, 1);
    }
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::BlueMagicEnfeeble { applied: false, .. }
        )),
        1
    );
    // The steal removes one Maat effect; with the shared support policy the
    // caster gains that same effect.
    h.state.maat.grant_test_protect_shell();
    let supported = h.state.real_magic.support_enabled()
        || h.state.real_magic.adopt_support(h.state.career).is_ok();
    assert!(
        supported,
        "the Maat fixture admits the shared support policy"
    );
    assert!(super::blue_actions::steal_one(
        &mut h.state,
        stars::BLUE_MAAT,
        0
    ));
    assert!(h.state.maat.dispel(0).is_some(), "one effect left on Maat");
    assert!(h.state.maat.dispel(0).is_none());
    let protect = h
        .state
        .real_magic
        .effects
        .buff_for(0, crate::spellbook::Spell::ProtectIV)
        .spell;
    let shell = h
        .state
        .real_magic
        .effects
        .buff_for(0, crate::spellbook::Spell::ShellIV)
        .spell;
    assert_eq!(
        protect.is_some() || shell.is_some(),
        supported,
        "stolen into the shared store only under its policy"
    );
}
