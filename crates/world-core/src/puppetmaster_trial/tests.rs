//! Domain/codec integration checks; these are not host/disk/arena acceptance.
use super::*;
use crate::{
    artifact_chains::Piece,
    campaign::Campaign,
    inventory::Item,
    jobs::Job,
    puppetmaster_rewards::{Book, Component},
};

fn career() -> Career {
    let mut c = Career::start_campaign_encounters(Job::Puppetmaster, Campaign::SanDoria).unwrap();
    c.unlock_first_limit_break().unwrap();
    c.unlock_mountains().unwrap();
    c.unlock_crests().unwrap();
    c.unlock_clouds().unwrap();
    c.award(
        crate::campaign::progression()
            .unwrap()
            .threshold(66)
            .unwrap(),
        crate::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    c
}
fn rewards() -> Book {
    let mut b = Book::default();
    b.acquire_component(Component::Starter).unwrap();
    for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
        .into_iter()
        .enumerate()
    {
        let step = crate::puppetmaster_gear::step(piece);
        assert!(b.start_quest(piece, 10 + i as u64 * 2).unwrap());
        assert!(b
            .record_victory(step.area, step.actor, 11 + i as u64 * 2)
            .unwrap());
        assert!(b.claim(piece).unwrap());
    }
    assert!(b.three_artifact_quests_complete());
    b
}
fn issued() -> (Field, Career, Bag) {
    let c = career();
    let mut f = Field::default();
    let mut b = Bag::default();
    assert!(f.accept_proof(c, true, b, Storage::default()).unwrap());
    let cycle = f.proof.cycle();
    assert!(!f.proof.record_victory(162, 0x010a2007, cycle).unwrap());
    assert!(!f.proof.record_victory(162, 0x010a20bf, cycle + 1).unwrap());
    assert!(f.proof.record_victory(162, 0x010a20bf, cycle).unwrap());
    assert!(f.proof.claim(&mut b, Storage::default()).unwrap());
    assert!(f.invite(true).unwrap());
    (f, c, b)
}
fn stamp(number: u32) -> progress::Attempt {
    progress::Attempt {
        number,
        scene: ARENA_SCENE,
        population: 0x1234_5678,
        owner: MENTOR_ACTOR,
    }
}

#[test]
fn puppetmaster_trial_envelope_is_canonical_and_does_not_adopt_old_saves() {
    validate_definition().unwrap();
    assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
    assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
    let (f, c, b) = issued();
    let original = f.encode().unwrap();
    assert_eq!(Field::decode(&original).unwrap(), f);
    for offset in [0, 8, 12, 24, 63, 832, RECORD_SIZE - 1] {
        let mut invalid = original;
        invalid[offset] ^= 1;
        assert!(Field::decode(&invalid).is_err(), "offset {offset}");
    }
    assert!(Field::decode(&original[..RECORD_SIZE - 1]).is_err());
    assert!(Field::default()
        .validated_stars_context(
            c,
            stars::Progress::default(),
            Book::default(),
            Default::default()
        )
        .unwrap()
        .is_none());
    assert_eq!(b.count(Item::PuppetmasterTestimony), 1);
    assert!(crate::job_access::capabilities(Job::Puppetmaster).complete());
}

#[test]
fn puppetmaster_trial_paid_domain_admission_is_atomic_and_not_a_battlefield() {
    let (mut f, _, mut b) = issued();
    let before = f;
    assert!(b.remove(Item::PuppetmasterTestimony, 1));
    let empty = b;
    assert!(f
        .admit_attempt(stamp(1), &mut b, Storage::default())
        .is_err());
    assert_eq!((f, b), (before, empty));
    assert!(b.add(Item::PuppetmasterTestimony, 1));
    let mut wrong = stamp(1);
    wrong.owner = crate::limit_break::stars::maat_actor(Job::Warrior);
    let original = (f, b);
    assert!(f.admit_attempt(wrong, &mut b, Storage::default()).is_err());
    assert_eq!((f, b), original);
    assert!(f
        .admit_attempt(stamp(1), &mut b, Storage::default())
        .unwrap());
    assert_eq!(b.count(Item::PuppetmasterTestimony), 0);
    assert_eq!(f.last_admitted_cycle(), 1);
    assert_eq!(f.boss.attempt(), Some(stamp(1)));
    assert!(!f
        .admit_attempt(stamp(2), &mut b, Storage::default())
        .unwrap());
    assert!(!f.leave_attempt().unwrap());
    let restored = Field::decode(&f.encode().unwrap()).unwrap();
    assert_eq!(restored, f);
    assert_eq!(Field::decode(&restored.encode().unwrap()).unwrap(), f);
    // A domain decode is intentionally not a real disk Continue or NPC spawn.
}

#[test]
fn puppetmaster_trial_retry_consumes_a_new_earned_cycle_and_does_not_refund() {
    let (mut f, c, mut b) = issued();
    assert!(f
        .admit_attempt(stamp(1), &mut b, Storage::default())
        .unwrap());
    assert!(f.progress.withdraw());
    f.validate().unwrap();
    assert!(!f.accept_proof(c, true, b, Storage::default()).unwrap());
    assert!(f.leave_attempt().unwrap());
    assert_eq!(b.count(Item::PuppetmasterTestimony), 0);
    assert!(!f.invite(true).unwrap());
    assert!(f.accept_proof(c, true, b, Storage::default()).unwrap());
    assert_eq!(f.proof.cycle(), 2);
    assert!(!f.proof.record_victory(162, 0x010a20bf, 1).unwrap());
    assert!(f.proof.record_victory(162, 0x010a20bf, 2).unwrap());
    assert!(f.proof.claim(&mut b, Storage::default()).unwrap());
    assert!(f.invite(true).unwrap());
    assert!(f
        .admit_attempt(stamp(2), &mut b, Storage::default())
        .unwrap());
    assert_eq!(f.last_admitted_cycle(), 2);
    assert_eq!(b.count(Item::PuppetmasterTestimony), 0);
}

#[test]
fn puppetmaster_trial_discarded_cycles_cannot_replay_a_previously_spent_proof() {
    let c = career();
    let mut f = Field::default();
    let mut b = Bag::default();
    for cycle in 1..=5 {
        assert!(f.accept_proof(c, true, b, Storage::default()).unwrap());
        assert_eq!(f.proof.cycle(), cycle);
        assert!(f.proof.record_victory(162, 0x010a20bf, cycle).unwrap());
        assert!(f.proof.claim(&mut b, Storage::default()).unwrap());
        if cycle < 5 {
            assert!(b.remove(Item::PuppetmasterTestimony, 1));
        }
    }
    let old_issued = f.proof;
    assert!(f.invite(true).unwrap());
    assert!(f
        .admit_attempt(stamp(1), &mut b, Storage::default())
        .unwrap());
    assert!(f.progress.withdraw());
    assert!(f.leave_attempt().unwrap());
    let valid = f;
    assert_eq!(f.progress.attempts(), 1);
    assert_eq!(f.last_admitted_cycle(), 5);
    f.proof = old_issued;
    assert!(f.validate().is_err());
    assert!(f.encode().is_err());
    assert!(f.invite(true).is_err());
    f = valid;
    assert!(f.accept_proof(c, true, b, Storage::default()).unwrap());
    assert_eq!(f.proof.cycle(), 6);
}

#[test]
fn puppetmaster_trial_cap_report_is_atomic_and_never_changes_stars_identity_or_wins() {
    let (mut f, mut c, mut b) = issued();
    let mut toolkit = crate::puppetmaster_toolkit::Field::default();
    toolkit.adopt();
    let artifacts = rewards();
    let stars = stars::Progress::default();
    let original_stars = stars.encode().unwrap();
    assert!(f
        .admit_attempt(stamp(1), &mut b, Storage::default())
        .unwrap());
    c.set_solo_trial(true).unwrap();
    let ctx = f
        .validated_stars_context(c, stars, artifacts, toolkit)
        .unwrap();
    assert!(stars.validate(c, true, b, Storage::default()).is_err());
    stars
        .validate_with_context(c, true, b, Storage::default(), ctx)
        .unwrap();
    assert!(!f.report(&mut c, stars, artifacts, toolkit).unwrap());
    assert!(f.progress.engage());
    assert!(!f.progress.observe(progress::Outcome {
        player_alive: true,
        owner_hp: 1000,
        owner_max_hp: 1000,
        valkeng_alive: false,
    }));
    assert!(f.progress.observe(progress::Outcome {
        player_alive: true,
        owner_hp: 250,
        owner_max_hp: 1000,
        valkeng_alive: false,
    }));
    assert!(!f.report(&mut c, stars, artifacts, toolkit).unwrap());
    assert!(f.leave_attempt().unwrap());
    c.set_solo_trial(false).unwrap();
    assert!(f.report(&mut c, stars, artifacts, toolkit).unwrap());
    assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 75);
    assert!(f.progress.completed());
    assert_eq!(stars.encode().unwrap(), original_stars);
    assert!(!stars.completed());
    assert!(!stars.won(Job::Puppetmaster));
    assert!(stars.validate(c, true, b, Storage::default()).is_err());
    let ctx = f
        .validated_stars_context(c, stars, artifacts, toolkit)
        .unwrap();
    stars
        .validate_with_context(c, true, b, Storage::default(), ctx)
        .unwrap();
    let original = (f, c);
    assert!(!f.report(&mut c, stars, artifacts, toolkit).unwrap());
    assert_eq!((f, c), original);
    assert!(f
        .validated_stars_context(c, stars, Book::default(), toolkit)
        .is_err());
    assert!(f
        .validated_stars_context(c, stars, artifacts, Default::default())
        .is_err());
}
