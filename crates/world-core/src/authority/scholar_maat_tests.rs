//! Scholar Maat trial on the retained Horlais arena fixture. Analytical Scholar
//! career under the Scholar policy; no admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{jobs::Job, limit_break::stars};

fn scholar_maat_host() -> Authority {
    maat_host_for(Job::Scholar, |h| h.with_scholar_content(true).unwrap())
}
fn engaged() -> Authority {
    let mut h = scholar_maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SCHOLAR_MAAT))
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
fn scholar_maat_trial_definition_is_unique_and_identity_extends_dancer() {
    stars::validate_definition().unwrap();
    let row = stars::SCHOLAR_SOURCE_ROW;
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
        &stars::DANCER_SOURCE_ROW,
    ]) {
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::Scholar).testimony,
        crate::inventory::Item::ScholarTestimony
    );
    assert_eq!(crate::inventory::Item::ScholarTestimony as u32, 2557);
    assert_ne!(stars::scholar_identity(), stars::dancer_identity());
    assert_eq!(stars::Progress::arena_name(Job::Scholar), "Horlais Peak");
}

#[test]
fn scholar_maat_helixes_the_player_and_uses_tabula_rasa_once_at_half_hp() {
    let mut h = engaged();
    let hp = h.state.health.hp;
    let mut frames = 0;
    while count(&h, |k| {
        matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::ScholarHelix)
        )
    }) == 0
        && frames < 2000
    {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.health.hp < hp, "actual player HP debit");
    assert!(!h.state.maat.scholar_tabula_used());
    // Half HP uses Tabula Rasa once; it never repeats.
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.scholar_tabula_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.scholar_tabula_used());
    step(&mut h, 600);
    assert_eq!(
        count(&h, |k| matches!(
            k,
            crate::battle::Kind::MaatAction(crate::maat::Event::TabulaRasa)
        )),
        1
    );
}

#[test]
fn scholar_maat_records_use_revision_fourteen_and_restore_cold_and_exact() {
    let mut h = engaged();
    step(&mut h, 300);
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1500;
    }
    let mut frames = 0;
    while !h.state.maat.scholar_tabula_used() && frames < 2000 {
        step(&mut h, 1);
        frames += 1;
    }
    assert!(h.state.maat.scholar_tabula_used());
    let cp = h.checkpoint();
    let star = cp.stars.encode().unwrap();
    let maat = cp.maat.encode().unwrap();
    assert_eq!(&star[8..12], &14u32.to_le_bytes());
    assert_eq!(&maat[8..12], &14u32.to_le_bytes());
    assert_eq!(&star[12..20], &stars::scholar_identity().to_le_bytes());
    assert_eq!(maat[151], 1, "Tabula Rasa used bit");
    let mut cold = scholar_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(cold.state.maat.scholar_tabula_used());
    // A revision-14 record must carry the Scholar identity.
    let mut forged = star;
    forged[12..20].copy_from_slice(&stars::dancer_identity().to_le_bytes());
    assert!(stars::Progress::decode(&forged).is_err());
    let mut forged = maat;
    forged[12..20].copy_from_slice(&[0; 8]);
    assert!(crate::maat::Duel::decode(&forged).is_err());
    // Scholar state cannot hide in an older revision.
    let mut older = maat;
    older[8..12].copy_from_slice(&13u32.to_le_bytes());
    assert!(crate::maat::Duel::decode(&older).is_err());
}

#[test]
fn non_scholar_maat_records_keep_the_tabula_rasa_byte_zero() {
    let mut duel = crate::maat::Duel::default();
    duel.start(Job::Scholar, 1).unwrap();
    let b = duel.encode().unwrap();
    assert_eq!(&b[8..12], &14u32.to_le_bytes());
    assert_eq!(b[151], 0);
    assert_eq!(crate::maat::Duel::decode(&b).unwrap(), duel);
    // Helix is a spell: silence blocks it, an unsilenced Maat casts it.
    let max_hp = stars::trial(Job::Scholar).hp;
    let mut c = crate::maat::Context {
        job: Job::Scholar,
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
    for _ in 0..600 {
        assert!(!silenced
            .tick(c)
            .unwrap()
            .contains(&crate::maat::Event::ScholarHelix));
    }
    c.silenced = false;
    let mut cast = false;
    for _ in 0..600 {
        cast |= silenced
            .tick(c)
            .unwrap()
            .contains(&crate::maat::Event::ScholarHelix);
    }
    assert!(cast);
    // Dancer, Corsair and Blue Mage records never use byte 151.
    for (job, revision) in [
        (Job::Dancer, 13u32),
        (Job::Corsair, 12),
        (Job::BlueMage, 11),
    ] {
        let mut other = crate::maat::Duel::default();
        other.start(job, 1).unwrap();
        let mut b = other.encode().unwrap();
        assert_eq!(&b[8..12], &revision.to_le_bytes());
        assert_eq!(b[151], 0);
        b[151] = 1;
        assert!(crate::maat::Duel::decode(&b).is_err());
    }
}
