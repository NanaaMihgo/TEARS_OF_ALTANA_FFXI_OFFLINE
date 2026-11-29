//! Dancer Maat trial on the retained Horlais arena fixture. Analytical Dancer
//! career under the Dancer policy; no admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{jobs::Job, limit_break::stars};

fn dancer_maat_host() -> Authority {
    maat_host_for(Job::Dancer, |h| h.with_dancer_content(true).unwrap())
}
fn engaged() -> Authority {
    let mut h = dancer_maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DANCER_MAAT))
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
fn dancer_maat_trial_definition_is_unique_and_identity_extends_corsair() {
    stars::validate_definition().unwrap();
    let row = stars::DANCER_SOURCE_ROW;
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
        &stars::CORSAIR_SOURCE_ROW,
    ]) {
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::Dancer).testimony,
        crate::inventory::Item::DancerTestimony
    );
    assert_eq!(crate::inventory::Item::DancerTestimony as u32, 2556);
    assert_ne!(stars::dancer_identity(), stars::corsair_identity());
    assert_eq!(stars::Progress::arena_name(Job::Dancer), "Horlais Peak");
}

#[test]
fn dancer_maat_flourishes_the_player_and_uses_trance_once_at_half_hp() {
    let mut h = engaged();
    let hp = h.state.health.hp;
    let mut frames = 0;
    while count(&h, |k| {
        matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::DancerFlourish)
        )
    }) == 0
        && frames < 2000
    {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.health.hp < hp, "actual player HP debit");
    assert!(!h.state.maat.dancer_trance_used());
    // Half HP uses Trance once; it never repeats.
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.dancer_trance_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.dancer_trance_used());
    step(&mut h, 600);
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::Trance)
        )),
        1
    );
}

#[test]
fn dancer_maat_records_use_revision_thirteen_and_restore_cold_and_exact() {
    let mut h = engaged();
    step(&mut h, 300);
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.dancer_trance_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.dancer_trance_used());
    let cp = h.checkpoint();
    let star = cp.stars.encode().unwrap();
    let maat = cp.maat.encode().unwrap();
    assert_eq!(&star[8..12], &13u32.to_le_bytes());
    assert_eq!(&maat[8..12], &13u32.to_le_bytes());
    assert_eq!(&star[12..20], &stars::dancer_identity().to_le_bytes());
    assert_eq!(maat[150], 1, "Trance used bit");
    let mut cold = dancer_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(cold.state.maat.dancer_trance_used());
    // A revision-13 record must carry the Dancer identity.
    let mut forged = star;
    forged[12..20].copy_from_slice(&stars::corsair_identity().to_le_bytes());
    assert!(stars::Progress::decode(&forged).is_err());
    let mut forged = maat;
    forged[12..20].copy_from_slice(&[0; 8]);
    assert!(crate::maat::Duel::decode(&forged).is_err());
    // Dancer state cannot hide in an older revision.
    let mut older = maat;
    older[8..12].copy_from_slice(&12u32.to_le_bytes());
    assert!(crate::maat::Duel::decode(&older).is_err());
}

#[test]
fn non_dancer_maat_records_keep_the_trance_byte_zero() {
    let mut duel = crate::maat::Duel::default();
    duel.start(Job::Dancer, 1).unwrap();
    let b = duel.encode().unwrap();
    assert_eq!(&b[8..12], &13u32.to_le_bytes());
    assert_eq!(b[150], 0);
    assert_eq!(crate::maat::Duel::decode(&b).unwrap(), duel);
    // Violent Flourish is a job ability: silence does not block it.
    let max_hp = stars::trial(Job::Dancer).hp;
    let c = crate::maat::Context {
        job: Job::Dancer,
        attempt: 1,
        engaged: true,
        running: true,
        hp: max_hp,
        max_hp,
        asleep: false,
        silenced: true,
        stunned: false,
        in_range: true,
        player_asleep: false,
    };
    let mut silenced = duel;
    let mut used = false;
    for _ in 0..600 {
        used |= silenced
            .tick(c)
            .unwrap()
            .contains(&crate::maat::Event::DancerFlourish);
    }
    assert!(used);
    // Corsair and Blue Mage records never use byte 150.
    for (job, revision) in [(Job::Corsair, 12u32), (Job::BlueMage, 11)] {
        let mut other = crate::maat::Duel::default();
        other.start(job, 1).unwrap();
        let mut b = other.encode().unwrap();
        assert_eq!(&b[8..12], &revision.to_le_bytes());
        assert_eq!(b[150], 0);
        b[150] = 1;
        assert!(crate::maat::Duel::decode(&b).is_err());
    }
}
