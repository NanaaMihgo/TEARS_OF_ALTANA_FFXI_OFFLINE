//! Combat-skill grades and stat grades for the jobs outside the encoded six.
//!
//! The encoded six jobs take their ranks from [`crate::melee_skills`] and
//! [`crate::extra_skills`], whose identity is a fingerprint of their own source
//! text and is stored in saves plus several dependent records. Adding fourteen job
//! columns to those files would move every one of those identities and cascade a
//! record revision through the whole combat stack for no player-visible reason.
//!
//! So the roster columns live here instead. This module is the only source of a
//! roster-only job's grades, and it deliberately has its own identity: nothing that
//! already exists changes when a row is added, removed or corrected.
//!
//! A job with no authored row is unavailable, not defaulted: [`grade`] answers
//! `None` and every consumer treats that as "no native rank", exactly as an encoded
//! job with `--` in its row does.
use crate::jobs::Job;
use crate::melee_skills::Skill;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/roster-ranks.txt");
/// Seven signed attributes, in the shared `STR DEX VIT AGI INT MND CHR` order.
pub const STATS: usize = 7;

/// The authored row for one roster-only job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    /// One optional grade per frozen [`Skill::LEGACY`] entry, in that order.
    pub ranks: [Option<&'static str>; 17],
    /// Grades as indices into `A..=G`, or `None` when no stats are authored.
    pub stats: Option<[usize; STATS]>,
}

pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}

fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable roster rank table"))
}

/// The authored row for this job, if any. Encoded jobs never have one.
pub fn row(job: Job) -> Option<&'static Row> {
    if job.frozen().is_some() {
        return None;
    }
    rows().iter().find(|row| row.job == job)
}

/// The authored grade for a roster-only job's skill.
pub fn grade(job: Job, skill: Skill) -> Option<&'static str> {
    row(job)?.ranks.get(skill.index()).copied().flatten()
}

/// The authored stat grades for a roster-only job.
pub fn stats(job: Job) -> Option<[usize; STATS]> {
    row(job)?.stats
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

fn skill_from_key(key: &str) -> Option<Skill> {
    Skill::LEGACY.into_iter().find(|skill| skill.key() == key)
}

fn job_from_key(key: &str) -> Option<Job> {
    Job::ROSTER.into_iter().find(|job| job_key(*job) == key)
}

fn job_key(job: Job) -> &'static str {
    match job {
        Job::Warrior => "war",
        Job::Monk => "mnk",
        Job::WhiteMage => "whm",
        Job::BlackMage => "blm",
        Job::RedMage => "rdm",
        Job::Thief => "thf",
        Job::Paladin => "pld",
        Job::DarkKnight => "drk",
        Job::Beastmaster => "bst",
        Job::Bard => "brd",
        Job::Ranger => "rng",
        Job::Samurai => "sam",
        Job::Ninja => "nin",
        Job::Dragoon => "drg",
        Job::Summoner => "smn",
        Job::BlueMage => "blu",
        Job::Corsair => "cor",
        Job::Puppetmaster => "pup",
        Job::Dancer => "dnc",
        Job::Scholar => "sch",
        Job::Geomancer => "geo",
        Job::RuneFencer => "run",
    }
}

fn parse(text: &'static str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut record = false;
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_ROSTER_RANKS 1") {
        return Err("Unknown roster rank header".into());
    }
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "RRK1",
                        "revision1",
                        "roster-columns-only",
                        "authored-offline",
                        "no-effect-on-encoded-six",
                    ]
                {
                    return Err("Unknown roster rank record".into());
                }
                record = true;
            }
            "policy" => {}
            "ranks" => {
                if !record {
                    return Err("Roster rank rows precede the record".into());
                }
                let job = job_from_key(fields[1])
                    .ok_or_else(|| format!("Unknown roster job {}", fields[1]))?;
                if job.frozen().is_some() {
                    return Err(format!(
                        "{} is an encoded job and must not be re-graded here",
                        fields[1]
                    ));
                }
                if rows.iter().any(|row| row.job == job) {
                    return Err(format!("Repeated roster job {}", fields[1]));
                }
                let mut ranks = [None; 17];
                let mut seen = [false; 17];
                for pair in &fields[2..] {
                    let (key, grade) = pair
                        .split_once(':')
                        .ok_or_else(|| format!("Malformed grade {pair}"))?;
                    let skill =
                        skill_from_key(key).ok_or_else(|| format!("Unknown skill {key}"))?;
                    let slot = skill.index();
                    if seen[slot] {
                        return Err(format!("Repeated skill {key}"));
                    }
                    seen[slot] = true;
                    ranks[slot] = if grade == "-" {
                        None
                    } else if grade == "C-"
                        && (job == Job::Bard && skill == Skill::Sword || job.expansion().is_some())
                    {
                        // Additive contextual grade: never insert into frozen
                        // SKL1's nine-row rank identity or reinterpret old caps.
                        // re795: Geomancer's dagger and Rune Fencer's club are
                        // LandSandBoat's C- too (DEF1's curve).
                        Some("C-")
                    } else {
                        Some(
                            crate::melee_skills::RANKS
                                .iter()
                                .copied()
                                .find(|candidate| *candidate == grade)
                                .ok_or_else(|| format!("Unknown grade {grade}"))?,
                        )
                    };
                }
                if seen.iter().any(|slot| !*slot) {
                    return Err(format!("{} must grade all seventeen skills", fields[1]));
                }
                rows.push(Row {
                    job,
                    ranks,
                    stats: None,
                });
            }
            "stats" => {
                if !record {
                    return Err("Roster stat rows precede the record".into());
                }
                if fields.len() != 2 + STATS {
                    return Err("Malformed roster stat row".into());
                }
                let job = job_from_key(fields[1])
                    .ok_or_else(|| format!("Unknown roster job {}", fields[1]))?;
                if job.frozen().is_some() {
                    return Err(format!(
                        "{} is an encoded job and must not be re-graded here",
                        fields[1]
                    ));
                }
                let slot = rows
                    .iter()
                    .position(|row| row.job == job)
                    .ok_or_else(|| format!("Roster stats for {} have no ranks row", fields[1]))?;
                if rows[slot].stats.is_some() {
                    return Err(format!("Repeated roster stats for {}", fields[1]));
                }
                let mut values = [0; STATS];
                for (index, token) in fields[2..].iter().enumerate() {
                    let byte = token.as_bytes();
                    if byte.len() != 1 || !(b'A'..=b'G').contains(&byte[0]) {
                        return Err("Invalid roster stat grade".into());
                    }
                    values[index] = usize::from(byte[0] - b'A');
                }
                rows[slot].stats = Some(values);
            }
            other => return Err(format!("Unknown roster rank directive {other}")),
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_valid_and_never_claims_an_encoded_job() {
        validate_definition().unwrap();
        for row in rows() {
            assert!(row.job.frozen().is_none(), "{:?} is encoded", row.job);
            assert_eq!(row.ranks.len(), Skill::LEGACY.len());
            // A row must be reachable by both accessors.
            assert_eq!(super::row(row.job), Some(row));
        }
        // Encoded jobs never resolve here, so the frozen tables always win.
        for job in Job::ALL {
            assert!(super::row(job).is_none(), "{job:?} must not be regraded");
            assert!(stats(job).is_none());
            assert!(grade(job, Skill::Sword).is_none());
        }
    }

    #[test]
    fn identity_is_independent_of_the_encoded_tables() {
        // This table has its own identity precisely so adding, correcting or
        // removing a roster row never moves a stored record of the encoded six.
        let before = identity();
        assert_eq!(identity(), before);
        assert_ne!(before, crate::melee_skills::identity());
        assert_ne!(before, crate::attributes::identity());
    }
    #[test]
    fn appended_blade_families_cannot_be_inserted_into_frozen_seventeen_columns() {
        let forged: &'static str = Box::leak(
            SOURCE
                .replace("ranks pld ", "ranks pld katana:E ")
                .into_boxed_str(),
        );
        assert!(parse(forged).unwrap_err().contains("Unknown skill"));
        assert_eq!(grade(Job::Paladin, Skill::Katana), None);
        assert_eq!(grade(Job::Paladin, Skill::GreatKatana), None);
    }

    #[test]
    fn unauthored_roster_jobs_answer_none_rather_than_a_default() {
        for job in Job::ROSTER.into_iter().skip(crate::jobs::JOB_COUNT) {
            let authored = super::row(job).is_some();
            assert_eq!(
                Skill::EVERY
                    .into_iter()
                    .any(|skill| grade(job, skill).is_some()),
                authored,
                "{job:?} grade presence must follow authorship"
            );
            assert_eq!(stats(job).is_some(), authored, "{job:?} stats presence");
        }
    }

    #[test]
    fn dark_knight_authored_native_caps_cover_melee_ranged_and_defense_through75() {
        let expected = [
            (Skill::Scythe, "A+", 276),
            (Skill::GreatSword, "A-", 269),
            (Skill::Axe, "B-", 240),
            (Skill::GreatAxe, "B-", 240),
            (Skill::Sword, "B-", 240),
            (Skill::Dagger, "C", 225),
            (Skill::Club, "C", 225),
            (Skill::Marksmanship, "E", 200),
            (Skill::Evasion, "C", 225),
            (Skill::Parry, "E", 200),
        ];
        for (skill, rank, endpoint) in expected {
            assert_eq!(grade(Job::DarkKnight, skill), Some(rank));
            let mut previous = 0;
            for level in 1..=75 {
                let cap = crate::melee_skills::cap(Job::DarkKnight, level, skill);
                assert!(cap > previous, "{skill:?} does not grow at {level}");
                previous = cap;
            }
            assert_eq!(previous, endpoint);
            // re791: above 75 the cap continues with retail's grade.
            assert_eq!(
                crate::melee_skills::cap(Job::DarkKnight, 99, skill),
                crate::post75::continue_cap(endpoint, 99)
            );
        }
        for skill in [
            Skill::HandToHand,
            Skill::Polearm,
            Skill::Staff,
            Skill::Archery,
            Skill::Throwing,
            Skill::Guard,
            Skill::Shield,
        ] {
            assert_eq!(grade(Job::DarkKnight, skill), None);
            assert_eq!(crate::melee_skills::cap(Job::DarkKnight, 75, skill), 0);
        }
    }

    #[test]
    fn dark_knight_attribute_grades_supply_main_and_bounded_support_contributions() {
        use crate::attributes::{base, Race, Values};
        assert_eq!(stats(Job::DarkKnight), Some([0, 2, 2, 3, 1, 6, 6]));
        assert_eq!(
            base(Race::Hume, Job::DarkKnight, 1, None),
            Values([8, 7, 7, 6, 7, 5, 5])
        );
        assert_eq!(
            base(Race::Hume, Job::DarkKnight, 75, None),
            Values([70, 61, 61, 56, 65, 44, 44])
        );
        let main = base(Race::Hume, Job::WhiteMage, 75, None);
        let support = base(Race::Hume, Job::WhiteMage, 75, Some((Job::DarkKnight, 37)));
        assert_eq!(
            std::array::from_fn::<_, 7, _>(|i| support.0[i] - main.0[i]),
            [11, 9, 9, 7, 10, 4, 4]
        );
        assert_eq!(
            base(Race::Hume, Job::Paladin, 1, None),
            Values([7, 6, 7, 6, 6, 6, 6])
        );
        assert_eq!(
            base(Race::Hume, Job::Warrior, 1, None),
            Values([8, 7, 6, 7, 5, 5, 6])
        );
        assert_eq!(
            base(Race::Hume, Job::BlackMage, 1, None),
            Values([5, 7, 5, 7, 8, 6, 6])
        );
    }

    #[test]
    fn dark_knight_append_preserves_paladin_and_encoded_skill_values() {
        assert_eq!(grade(Job::Paladin, Skill::Sword), Some("B+"));
        assert_eq!(
            crate::melee_skills::cap(Job::Paladin, 75, Skill::Sword),
            256
        );
        assert_eq!(grade(Job::Paladin, Skill::Shield), Some("A-"));
        let expected = [
            (Skill::Sword, [250, 0, 0, 0, 250, 210]),
            (Skill::HandToHand, [210, 276, 0, 0, 0, 200]),
            (Skill::Dagger, [240, 0, 0, 210, 250, 269]),
            (Skill::Club, [240, 230, 256, 230, 210, 200]),
            (Skill::Staff, [250, 250, 230, 240, 0, 0]),
            (Skill::Evasion, [225, 256, 200, 200, 210, 276]),
        ];
        for (skill, endpoints) in expected {
            for (job, endpoint) in Job::ALL.into_iter().zip(endpoints) {
                assert_eq!(
                    crate::melee_skills::cap(job, 75, skill),
                    endpoint,
                    "{job:?} {skill:?}"
                );
            }
        }
    }

    #[test]
    fn ranger_native_families_grow_through75_and_reach_every_authored_ranged_ws() {
        let native = [
            (Skill::Dagger, "B-", 240),
            (Skill::Sword, "D", 210),
            (Skill::Axe, "B-", 240),
            (Skill::Club, "E", 200),
            (Skill::Archery, "A+", 276),
            (Skill::Marksmanship, "A+", 276),
            (Skill::Throwing, "C", 225),
            (Skill::Evasion, "D", 210),
            (Skill::Parry, "E", 200),
        ];
        for (skill, rank, endpoint) in native {
            assert_eq!(grade(Job::Ranger, skill), Some(rank));
            let mut previous = 0;
            for level in 1..=75 {
                let current = crate::melee_skills::cap(Job::Ranger, level, skill);
                assert!(current > previous, "{skill:?} {level}");
                previous = current;
            }
            assert_eq!(previous, endpoint);
        }
        for skill in [
            Skill::HandToHand,
            Skill::GreatSword,
            Skill::GreatAxe,
            Skill::Scythe,
            Skill::Polearm,
            Skill::Staff,
            Skill::Guard,
            Skill::Shield,
        ] {
            assert_eq!(grade(Job::Ranger, skill), None);
            assert_eq!(crate::melee_skills::cap(Job::Ranger, 75, skill), 0);
        }
        for id in crate::ranged_weapon_skills::EVERY {
            assert!(
                crate::melee_skills::cap(Job::Ranger, 75, crate::ranged_weapon_skills::family(id))
                    >= crate::ranged_weapon_skills::threshold(id),
                "{id:?}"
            );
        }
        assert_eq!(grade(Job::DarkKnight, Skill::Scythe), Some("A+"));
        assert_eq!(grade(Job::Paladin, Skill::Shield), Some("A-"));
    }

    #[test]
    fn ranger_authored_attributes_apply_native_and_half_support_grades() {
        use crate::attributes::{base, Race, Values};
        assert_eq!(stats(Job::Ranger), Some([3, 2, 3, 0, 4, 3, 4]));
        assert_eq!(
            base(Race::Hume, Job::Ranger, 1, None),
            Values([6, 7, 6, 8, 6, 6, 6])
        );
        assert_eq!(
            base(Race::Hume, Job::Ranger, 75, None),
            Values([56, 61, 56, 70, 53, 56, 53])
        );
        let main = base(Race::Hume, Job::Warrior, 75, None);
        let supported = base(Race::Hume, Job::Warrior, 75, Some((Job::Ranger, 37)));
        assert_eq!(
            std::array::from_fn::<_, 7, _>(|i| supported.0[i] - main.0[i]),
            [7, 9, 7, 11, 6, 7, 6]
        );
    }
    #[test]
    fn samurai_and_gated_dragoon_grades_cover_native_families_without_defaults() {
        for level in 1..=75 {
            for (job, skill, rank) in [
                (Job::Samurai, Skill::Polearm, "B"),
                (Job::Samurai, Skill::Sword, "C+"),
                (Job::Samurai, Skill::Archery, "C+"),
                (Job::Samurai, Skill::Parry, "A+"),
                (Job::Dragoon, Skill::Polearm, "A+"),
                (Job::Dragoon, Skill::Staff, "B-"),
                (Job::Dragoon, Skill::Sword, "C+"),
                (Job::Dragoon, Skill::Evasion, "B"),
            ] {
                assert_eq!(grade(job, skill), Some(rank));
                assert_eq!(
                    crate::melee_skills::cap(job, level, skill),
                    crate::melee_skills::grade_cap(rank, level)
                );
            }
            for job in [Job::Samurai, Job::Dragoon] {
                for skill in [
                    Skill::GreatSword,
                    Skill::Axe,
                    Skill::GreatAxe,
                    Skill::Scythe,
                    Skill::Marksmanship,
                    Skill::Shield,
                    Skill::Guard,
                ] {
                    assert_eq!(grade(job, skill), None);
                    assert_eq!(crate::melee_skills::cap(job, level, skill), 0);
                }
            }
        }
        assert_eq!(
            crate::blade_skills::cap(Job::Samurai, 75, Skill::GreatKatana),
            276
        );
        assert_eq!(
            crate::blade_skills::cap(Job::Samurai, 37, Skill::GreatKatana),
            114
        );
        assert_eq!(grade(Job::Ranger, Skill::Archery), Some("A+"));
        assert_eq!(grade(Job::DarkKnight, Skill::Scythe), Some("A+"));
        assert_eq!(grade(Job::Paladin, Skill::Shield), Some("A-"));
    }
    #[test]
    fn samurai_dragoon_attribute_rows_apply_native_and_bounded_support_contributions() {
        use crate::attributes::{base, Race, Values};
        assert_eq!(stats(Job::Samurai), Some([1, 2, 2, 3, 4, 3, 3]));
        assert_eq!(stats(Job::Dragoon), Some([1, 3, 2, 4, 4, 3, 2]));
        assert_eq!(
            base(Race::Hume, Job::Samurai, 1, None),
            Values([7, 7, 7, 6, 6, 6, 6])
        );
        assert_eq!(
            base(Race::Hume, Job::Samurai, 75, None),
            Values([65, 61, 61, 56, 53, 56, 56])
        );
        assert_eq!(
            base(Race::Hume, Job::Dragoon, 75, None),
            Values([65, 56, 61, 53, 53, 56, 61])
        );
        let solo = base(Race::Hume, Job::WhiteMage, 75, None);
        let sub = base(Race::Hume, Job::WhiteMage, 75, Some((Job::Samurai, 37)));
        assert_eq!(
            std::array::from_fn::<_, 7, _>(|i| sub.0[i] - solo.0[i]),
            [10, 9, 9, 7, 6, 7, 7]
        );
    }
}
