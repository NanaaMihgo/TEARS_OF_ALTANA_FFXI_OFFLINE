//! Corsair Maat trial on the retained Horlais arena fixture. Analytical Corsair
//! career under the Corsair policy; no admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{jobs::Job, limit_break::stars};

fn corsair_maat_host() -> Authority {
    maat_host_for(Job::Corsair, |h| h.with_corsair_content(true).unwrap())
}
fn engaged() -> Authority {
    let mut h = corsair_maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::CORSAIR_MAAT))
    ));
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
fn corsair_maat_trial_definition_is_unique_and_identity_extends_blue() {
    stars::validate_definition().unwrap();
    let row = stars::CORSAIR_SOURCE_ROW;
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
        &stars::BLUE_SOURCE_ROW,
    ]) {
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::Corsair).testimony,
        crate::inventory::Item::CorsairTestimony
    );
    assert_eq!(crate::inventory::Item::CorsairTestimony as u32, 2332);
    assert_ne!(stars::corsair_identity(), stars::blue_identity());
    assert_eq!(stars::Progress::arena_name(Job::Corsair), "Horlais Peak");
}

#[test]
fn corsair_maat_quick_draws_the_player_and_uses_wild_card_once_at_half_hp() {
    let mut h = engaged();
    let hp = h.state.health.hp;
    let mut frames = 0;
    while count(&h, |k| {
        matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::CorsairDraw)
        )
    }) == 0
        && frames < 2000
    {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.health.hp < hp, "actual player HP debit");
    assert!(!h.state.maat.corsair_wild_card_used());
    // Half HP uses Wild Card once; it never repeats.
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.corsair_wild_card_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.corsair_wild_card_used());
    step(&mut h, 600);
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::WildCard)
        )),
        1
    );
}

#[test]
fn corsair_maat_records_use_revision_twelve_and_restore_cold_and_exact() {
    let mut h = engaged();
    step(&mut h, 300);
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.corsair_wild_card_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.corsair_wild_card_used());
    let cp = h.checkpoint();
    let star = cp.stars.encode().unwrap();
    let maat = cp.maat.encode().unwrap();
    assert_eq!(&star[8..12], &12u32.to_le_bytes());
    assert_eq!(&maat[8..12], &12u32.to_le_bytes());
    assert_eq!(&star[12..20], &stars::corsair_identity().to_le_bytes());
    assert_eq!(maat[137], 1, "Wild Card used bit");
    let mut cold = corsair_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(cold.state.maat.corsair_wild_card_used());
    // A revision-12 record must carry the Corsair identity.
    let mut forged = star;
    forged[12..20].copy_from_slice(&stars::blue_identity().to_le_bytes());
    assert!(stars::Progress::decode(&forged).is_err());
    let mut forged = maat;
    forged[12..20].copy_from_slice(&[0; 8]);
    assert!(crate::maat::Duel::decode(&forged).is_err());
    // Corsair state cannot hide in an older revision.
    let mut older = maat;
    older[8..12].copy_from_slice(&11u32.to_le_bytes());
    assert!(crate::maat::Duel::decode(&older).is_err());
}

#[test]
fn non_corsair_maat_records_keep_the_wild_card_byte_zero() {
    let mut duel = crate::maat::Duel::default();
    duel.start(Job::Corsair, 1).unwrap();
    let b = duel.encode().unwrap();
    assert_eq!(&b[8..12], &12u32.to_le_bytes());
    assert_eq!(b[137], 0);
    assert_eq!(crate::maat::Duel::decode(&b).unwrap(), duel);
    // A Blue Mage record never uses byte 137.
    let mut blue = crate::maat::Duel::default();
    blue.start(Job::BlueMage, 1).unwrap();
    let mut b = blue.encode().unwrap();
    assert_eq!(&b[8..12], &11u32.to_le_bytes());
    assert_eq!(b[137], 0);
    b[137] = 1;
    assert!(crate::maat::Duel::decode(&b).is_err());
}
