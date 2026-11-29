//! Task-1 invariants: the per-job tables carry twenty columns, and the encoded six
//! are untouched in behaviour *and* in identity.
//!
//! The identity half is the important half. `melee_skills`, `attributes` and the
//! campaign magic rows are fingerprinted from their own source text and those
//! fingerprints are stored in saves plus several dependent records. If widening the
//! tables had moved them, every existing save would have needed a record revision.
//! These tests pin the frozen side so that a future author cannot quietly re-open it.
use crate::jobs::{Job, Rules, SpellId, SpellRule, ROSTER_EXTRA};
use crate::melee_skills::Skill;

/// The frozen skill caps the six encoded jobs must keep, straight from the shipped
/// cap table: an A+ family at level 75 is 276 and an E family is 200.
#[test]
fn encoded_jobs_keep_their_frozen_skill_caps() {
    assert_eq!(
        crate::melee_skills::cap(Job::Monk, 75, Skill::HandToHand),
        276
    );
    assert_eq!(crate::melee_skills::cap(Job::Thief, 75, Skill::Dagger), 269);
    assert_eq!(
        crate::melee_skills::cap(Job::Warrior, 75, Skill::GreatSword),
        256
    );
    assert_eq!(crate::melee_skills::cap(Job::Warrior, 75, Skill::Axe), 269);
    assert_eq!(
        crate::melee_skills::cap(Job::Warrior, 75, Skill::GreatAxe),
        276
    );
    assert_eq!(
        crate::melee_skills::cap(Job::WhiteMage, 75, Skill::Club),
        256
    );
    assert_eq!(
        crate::melee_skills::cap(Job::BlackMage, 75, Skill::Staff),
        240
    );
    // A family an encoded job has no native rank in stays at zero.
    assert_eq!(
        crate::melee_skills::cap(Job::BlackMage, 75, Skill::HandToHand),
        0
    );
}

/// A roster-only job has no encoded column, so it resolves from the appended roster
/// table alone: unavailable while unauthored, authored values once graded, and never
/// a silent default either way.
#[test]
fn roster_only_jobs_read_only_the_roster_table() {
    for job in Job::ROSTER.into_iter().skip(crate::jobs::JOB_COUNT) {
        assert!(job.frozen().is_none(), "{job:?} must not be encoded");
        let authored = crate::roster_ranks::row(job).is_some();
        for skill in Skill::LEGACY {
            let grade = crate::roster_ranks::grade(job, skill);
            let cap = crate::melee_skills::cap(job, 75, skill);
            match grade {
                // An authored grade resolves through the shared cap table.
                Some(grade) => {
                    assert!(authored);
                    assert_eq!(
                        cap,
                        if grade == "C-" {
                            // This sole additive grade uses DEF1's independent
                            // curve; SKL1's nine-row table remains frozen.
                            assert!(!crate::melee_skills::RANKS.contains(&"C-"));
                            crate::defensive_skills::grade_cap(grade, 75)
                        } else {
                            crate::melee_skills::grade_cap(grade, 75)
                        },
                        "{job:?} {skill:?} must use its authored grade"
                    );
                }
                // No grade means no cap; a roster job never borrows an encoded one.
                None => assert_eq!(cap, 0, "{job:?} {skill:?} must stay unavailable"),
            }
        }
        assert_eq!(crate::roster_ranks::stats(job).is_some(), authored);
    }
}

/// The stat table keeps the encoded jobs' authored grades, gives an unauthored roster
/// job no job grade at all rather than a zero grade that would look graded, and moves
/// an authored one.
#[test]
fn attributes_keep_encoded_grades_and_leave_roster_jobs_ungraded() {
    for job in Job::ALL {
        let values = crate::attributes::base(crate::attributes::Race::Hume, job, 75, None);
        assert!(
            values.0.iter().all(|value| *value > 0),
            "{job:?} must keep authored stat grades"
        );
    }
    // An authored roster job must contribute a real grade; an unauthored one must
    // contribute nothing. HUME race grades are shared, so the job is the only
    // difference between these two projections.
    assert!(crate::roster_ranks::stats(Job::Paladin).is_some());
    // Every roster job is now authored (the last five rows landed with the
    // gated Ninja/Blue Mage/Corsair/Dancer/Scholar slices).
    for job in Job::ROSTER {
        if job.frozen().is_none() {
            assert!(crate::roster_ranks::stats(job).is_some(), "{job:?}");
        }
    }
    let hume = |job: Job| crate::attributes::base(crate::attributes::Race::Hume, job, 75, None);
    let paladin = hume(Job::Paladin);
    let scholar = hume(Job::Scholar);
    assert!(
        paladin.0.iter().zip(scholar.0).any(|(p, s)| *p != s),
        "distinct authored roster jobs must project differently"
    );
}

/// The spell rules identity hashes the encoded columns only. Authoring roster-only
/// eligibility must never change it, or every career record would fail validation.
#[test]
fn spell_roster_levels_are_excluded_from_the_rules_identity() {
    let id = SpellId::new(1).unwrap();
    let thresholds = vec![0, 100, 250, 500];
    let plain = Rules::new(
        thresholds.clone(),
        vec![SpellRule {
            id,
            levels: [1, 0, 0, 0, 0, 0],
            roster_levels: [0; ROSTER_EXTRA],
        }],
    )
    .unwrap();
    let mut authored = [0; ROSTER_EXTRA];
    authored[0] = 42;
    let widened = Rules::new(
        thresholds,
        vec![SpellRule {
            id,
            levels: [1, 0, 0, 0, 0, 0],
            roster_levels: authored,
        }],
    )
    .unwrap();
    assert_eq!(
        plain.identity(),
        widened.identity(),
        "roster eligibility must not move the stored rules identity"
    );
    // The level is still readable per job, which is what task-4 needs.
    let rule = SpellRule {
        id,
        levels: [1, 0, 0, 0, 0, 0],
        roster_levels: authored,
    };
    assert_eq!(rule.level_for(Job::Warrior), 1);
    assert_eq!(rule.level_for(Job::Paladin), 42);
    assert_eq!(rule.level_for(Job::Scholar), 0);
}

/// Widening must not have moved the frozen table identities themselves.
#[test]
fn encoded_table_identities_still_hash_only_their_own_sources() {
    assert_eq!(
        crate::melee_skills::identity(),
        crate::area::fingerprint(crate::melee_skills::SOURCE.as_bytes())
    );
    assert_eq!(
        crate::attributes::identity(),
        crate::area::fingerprint(
            &[
                crate::attributes::SOURCE.as_bytes(),
                crate::stat_gear::SOURCE.as_bytes()
            ]
            .concat()
        )
    );
    assert_eq!(
        crate::roster_ranks::identity(),
        crate::area::fingerprint(&crate::licence_text::as_identified(
            crate::roster_ranks::SOURCE
        ))
    );
    // The roster table is its own source, so it can never collide with them.
    assert_ne!(
        crate::roster_ranks::identity(),
        crate::melee_skills::identity()
    );
    assert_ne!(
        crate::roster_ranks::identity(),
        crate::attributes::identity()
    );
}

/// Task-3: Paladin is a real job, not a placeholder. Its authored rows drive the
/// shared resource, melee and skill paths, so nothing about it falls through to the
/// documented placeholder profile.
#[test]
fn paladin_uses_its_authored_rows_and_levels_under_the_campaign_cap() {
    use crate::campaign::Campaign;
    let job = Job::Paladin;
    crate::roster_ranks::validate_definition().unwrap();
    crate::roster_jobs::validate_definition().unwrap();
    crate::job_access::validate_runtime().unwrap();
    // Enabling is gated on authored content, so this must now be true.
    assert!(crate::job_access::enabled(job));
    assert_eq!(crate::job_access::blocker(job), None);

    // Authored grades resolved through the shared cap formula: B+ sword is 256 at
    // level 75 and A- shield is 269, while an absent family stays zero.
    assert_eq!(crate::melee_skills::cap(job, 75, Skill::Sword), 256);
    assert_eq!(crate::melee_skills::cap(job, 75, Skill::Shield), 269);
    assert_eq!(crate::melee_skills::cap(job, 75, Skill::Club), 240);
    assert_eq!(crate::melee_skills::cap(job, 75, Skill::GreatSword), 0);

    // Resource caps come from the authored row, not the placeholder.
    let career = crate::jobs::Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
    let caps = crate::resources::caps(career);
    assert_eq!(caps.mp, 30, "authored level-1 MP, not the placeholder zero");
    assert!(caps.hp >= 100);

    // The melee row exists and the blade is allowed, so damage resolves.
    let (unarmed, blade) = crate::roster_jobs::melee(job).expect("authored melee row");
    assert_eq!(unarmed, 8);
    assert_eq!(blade, Some(14));
    assert!(crate::job_content::blade_allowed(career));
    // The starter sword must actually be wearable, or "basic combat" is a claim
    // without a weapon. Equipment job masks are part of this job's own pack.
    assert_eq!(
        crate::equipment::starter(job),
        crate::inventory::Item::BronzeSword
    );
    assert!(
        crate::equipment::allowed(career, crate::inventory::Item::BronzeSword),
        "Paladin must be allowed the sword its ranks are built around"
    );
    let bag = crate::inventory::Bag::default();
    let damage = crate::job_content::strike_damage(
        career,
        bag,
        crate::progression::Progress::default(),
        crate::roles::Role::Guard,
    )
    .unwrap();
    assert!(
        damage > 0,
        "an unarmed Paladin still deals its authored damage"
    );

    // Levelling works through the ordinary EXP path on the roster word. The
    // ceiling here is the *campaign's* level cap, not the job's: Maat's limit-break
    // chain owns 50→75, so this proves the job itself imposes no lower ceiling and
    // that its EXP lands in the roster word rather than an encoded one.
    let mut career =
        crate::jobs::Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
    let rules = crate::job_content::rules_for(career).unwrap();
    let cap = rules.level_cap();
    assert_eq!(
        cap, 50,
        "the campaign cap gates 50 until the limit-break chain"
    );
    let mut guard = 0;
    while crate::melee_skills::career_level(career) < cap && guard < 100 {
        career.award(100_000, rules).unwrap();
        guard += 1;
    }
    assert_eq!(crate::melee_skills::career_level(career), cap);
    assert!(career.roster_xp_used(), "roster EXP carries the levels");
    assert!(
        Job::ALL.into_iter().all(|frozen| career.xp_of(frozen) == 0),
        "no encoded job word was touched"
    );
    // Awarding past the cap is discarded, exactly as for an encoded job.
    assert_eq!(career.award(100_000, rules).unwrap(), 0);
}
