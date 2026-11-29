//! Ninja Maat trial on the retained Horlais arena fixture. Analytical Ninja
//! career under the Ninja policy; no Ninja admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{jobs::Job, limit_break::stars};

fn ninja_maat_host() -> Authority {
    // The shared builder carries the testimony and invite for non-Bard jobs.
    maat_host_for(Job::Ninja, |h| h.with_ninja_content(true).unwrap())
}
fn engaged() -> Authority {
    let mut h = ninja_maat_host();
    // An ordinary owned weapon, so landed hits carry damage.
    assert!(h
        .state
        .inventory
        .add(crate::inventory::Item::BronzeKnife, 1));
    assert!(send(
        &mut h,
        Command::EquipWeapon(Some(crate::inventory::Item::BronzeKnife))
    ));
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::NINJA_MAAT))));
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
fn ninja_maat_trial_definition_is_unique_and_identity_extends_bard() {
    stars::validate_definition().unwrap();
    let row = stars::NINJA_SOURCE_ROW;
    for other in stars::SOURCES.iter().chain([
        &stars::PALADIN_SOURCE_ROW,
        &stars::DARK_KNIGHT_SOURCE_ROW,
        &stars::RANGER_SOURCE_ROW,
        &stars::SAMURAI_SOURCE_ROW,
        &stars::BEASTMASTER_SOURCE_ROW,
        &stars::DRAGOON_SOURCE_ROW,
        &stars::SUMMONER_SOURCE_ROW,
        &stars::BARD_SOURCE_ROW,
    ]) {
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::Ninja).testimony,
        crate::inventory::Item::NinjaTestimony
    );
    assert_eq!(stars::maat_actor(Job::Ninja), stars::BARD_MAAT);
    assert_ne!(stars::ninja_identity(), stars::bard_identity());
    assert_eq!(stars::Progress::arena_name(Job::Ninja), "Horlais Peak");
}

#[test]
fn ninja_maat_casts_utsusemi_whose_shadows_refund_landed_player_hits() {
    let mut h = engaged();
    let mut frames = 0;
    while h.state.maat.ninja_shadows() == 0 && frames < 600 {
        step(&mut h, 1);
        frames += 1;
    }
    assert_eq!(h.state.maat.ninja_shadows(), crate::maat::NINJA_SHADOWS);
    assert!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::NinjaUtsusemi)
        )) == 1
    );
    // The impact hook on the actual engaged round: a landed strike's applied
    // damage is refunded and the strike becomes zero. (The fixture's level-66
    // unskilled dagger rarely lands, so the hook is driven directly here.)
    let mut round = h.state.practice.unwrap();
    let before = round.enemy_hp;
    let mut amount = round.apply_extra_damage(100);
    assert!(amount > 0);
    assert_eq!(
        ninja_actions::maat_shadow_absorb(&mut h.state.maat, &mut round, &mut amount),
        Some(2)
    );
    assert_eq!((round.enemy_hp, amount), (before, 0));
    // A would-be lethal hit is absorbed too and the duel continues.
    round.enemy_hp = 10;
    let mut amount = round.apply_extra_damage(100);
    assert_eq!(round.outcome, crate::practice::Outcome::Won);
    assert_eq!(
        ninja_actions::maat_shadow_absorb(&mut h.state.maat, &mut round, &mut amount),
        Some(1)
    );
    assert!(round.active() && round.enemy_hp == 10);
    // Zero hits spend nothing.
    let mut zero = 0;
    assert_eq!(
        ninja_actions::maat_shadow_absorb(&mut h.state.maat, &mut round, &mut zero),
        None
    );
    assert_eq!(h.state.maat.ninja_shadows(), 1);
    // Revision-10 Stars and Maat records restore exactly with a spent shadow.
    let cp = h.checkpoint();
    assert_eq!(&cp.stars.encode().unwrap()[8..12], &10u32.to_le_bytes());
    assert_eq!(&cp.maat.encode().unwrap()[8..12], &10u32.to_le_bytes());
    let mut cold = ninja_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

#[test]
fn ninja_maat_mijin_gakure_once_at_half_hp_deals_a_quarter_of_its_hp_to_the_player() {
    let mut h = engaged();
    step(&mut h, 300);
    // Analytical: Maat at 1500 HP (under half, above the 20% concession).
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    let mut before = h.state.health.hp;
    while !h.state.maat.ninja_mijin_used() && frames < 2000 {
        before = h.state.health.hp;
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.ninja_mijin_used());
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::MijinGakure)
        )),
        1
    );
    assert!(h.state.health.hp < before, "actual player HP debit");
    assert!(
        before - h.state.health.hp <= 1500 / 4 + 400,
        "a quarter plus one melee round at most"
    );
    // Used once: it never repeats, and the record restores.
    step(&mut h, 600);
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::MijinGakure)
        )),
        1
    );
    if h.state.health.hp > 0 && h.state.stars.in_trial() {
        let cp = h.checkpoint();
        let mut cold = ninja_maat_host();
        cold.restore(cp.clone()).unwrap();
        assert_eq!(cold.checkpoint(), cp);
    }
}
