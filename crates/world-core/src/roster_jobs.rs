//! Combat and resource rows for the jobs outside the encoded six.
//!
//! [`crate::resources`] and [`crate::job_content`] hold their rows as fixed six-job
//! arrays whose identity is a fingerprint of the source text, and those fingerprints
//! are stored. Adding fourteen rows in place would move them, so the roster
//! counterpart lives here with its own identity: authoring a job here cannot disturb
//! an encoded job.
//!
//! Every value is authored offline policy. A job with no row is unavailable — the
//! resource caps keep their documented placeholder and melee refuses it — so an
//! unauthored job can never silently fight.
use crate::jobs::Job;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/roster-jobs.txt");

pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}

/// One authored roster job row, in the same shape as the encoded tables so the same
/// formulas apply unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    /// Level-1 Max HP and the per-level addition.
    pub hp: u16,
    pub hp_growth: u16,
    /// Level-1 Max MP and the per-level addition.
    pub mp: u16,
    pub mp_growth: u16,
    /// Base damage without a weapon, and with the job's ordinary weapon.
    pub unarmed: u16,
    pub blade: Option<u16>,
}

fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable roster job table"))
}

/// The authored row for this job. Encoded jobs never have one: their rows are the
/// frozen tables, and duplicating them here would let the two disagree.
pub fn row(job: Job) -> Option<&'static Row> {
    if job.frozen().is_some() {
        return None;
    }
    rows().iter().find(|row| row.job == job)
}

/// The `(hp, hp_growth, mp, mp_growth)` tuple for a roster job.
pub fn profile(job: Job) -> Option<(u16, u16, u16, u16)> {
    row(job).map(|row| (row.hp, row.hp_growth, row.mp, row.mp_growth))
}

/// The `(unarmed, blade)` melee row for a roster job.
pub fn melee(job: Job) -> Option<(u16, Option<u16>)> {
    row(job).map(|row| (row.unarmed, row.blade))
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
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
    if lines.next() != Some("FFXI_ROSTER_JOBS 1") {
        return Err("Unknown roster job header".into());
    }
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "RJB1",
                        "revision1",
                        "authored-offline",
                        "roster-only",
                        "no-encoded-job-rows",
                    ]
                {
                    return Err("Unknown roster job record".into());
                }
                record = true;
            }
            "policy" => {}
            "job" => {
                if !record {
                    return Err("Roster job rows precede the record".into());
                }
                let job = Job::ROSTER
                    .into_iter()
                    .find(|job| job_key(*job) == fields[1])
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
                // Key/value pairs keep the row readable and order-independent.
                let mut hp = None;
                let mut hp_growth = None;
                let mut mp = None;
                let mut mp_growth = None;
                let mut unarmed = None;
                let mut blade = None;
                let mut at = 2;
                while at + 1 < fields.len() {
                    let value = fields[at + 1];
                    let parse = || {
                        value
                            .parse::<u16>()
                            .map_err(|_| format!("Malformed roster value {value}"))
                    };
                    match fields[at] {
                        "hp" => hp = Some(parse()?),
                        "hp-grow" => hp_growth = Some(parse()?),
                        "mp" => mp = Some(parse()?),
                        "mp-grow" => mp_growth = Some(parse()?),
                        "unarmed" => unarmed = Some(parse()?),
                        // `blade -` is the authored spelling of "no ordinary
                        // weapon"; it is stored as zero and normalised below.
                        "blade" => blade = Some(if value == "-" { 0 } else { parse()? }),
                        other => return Err(format!("Unknown roster job field {other}")),
                    }
                    at += 2;
                }
                let nonzero = |value: Option<u16>| value.is_some_and(|value| value > 0);
                if at != fields.len()
                    || !nonzero(hp)
                    || !nonzero(hp_growth)
                    || mp.is_none()
                    || mp_growth.is_none()
                    || !nonzero(unarmed)
                {
                    return Err(format!("Roster job {} is incomplete", fields[1]));
                }
                rows.push(Row {
                    job,
                    hp: hp.unwrap(),
                    hp_growth: hp_growth.unwrap(),
                    mp: mp.unwrap(),
                    mp_growth: mp_growth.unwrap(),
                    unarmed: unarmed.unwrap(),
                    blade: blade.and_then(|value| (value > 0).then_some(value)),
                });
            }
            other => return Err(format!("Unknown roster job directive {other}")),
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn career(job: Job, level: u8) -> crate::jobs::Career {
        let mut c = crate::jobs::Career::start_campaign_encounters(
            job,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }

    #[test]
    fn table_is_valid_and_never_claims_an_encoded_job() {
        validate_definition().unwrap();
        for row in rows() {
            assert!(row.job.frozen().is_none(), "{:?} is encoded", row.job);
            assert!(row.hp > 0 && row.hp_growth > 0);
            assert!(row.unarmed > 0);
            assert_eq!(super::row(row.job), Some(row));
        }
        for job in Job::ALL {
            assert!(super::row(job).is_none(), "{job:?} must not be re-graded");
            assert!(profile(job).is_none());
            assert!(melee(job).is_none());
        }
    }

    #[test]
    fn unauthored_roster_jobs_answer_none() {
        for job in Job::ROSTER.into_iter().skip(crate::jobs::JOB_COUNT) {
            let authored = super::row(job).is_some();
            assert_eq!(profile(job).is_some(), authored, "{job:?} profile");
            assert_eq!(melee(job).is_some(), authored, "{job:?} melee");
        }
    }

    #[test]
    fn identity_is_its_own_source() {
        assert_eq!(
            identity(),
            crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
        );
        assert_ne!(identity(), crate::roster_ranks::identity());
        assert_ne!(identity(), crate::resources::identity());
    }

    #[test]
    fn dark_knight_authored_resource_and_melee_row_grows_through75_without_grants() {
        assert_eq!(profile(Job::DarkKnight), Some((100, 8, 25, 2)));
        assert_eq!(melee(Job::DarkKnight), Some((8, Some(16))));
        for level in 1..=75 {
            let c = career(Job::DarkKnight, level);
            let caps = crate::resources::caps(c);
            assert_eq!(caps.hp, 100 + 8 * u16::from(level - 1));
            assert_eq!(caps.mp, 25 + 2 * u16::from(level - 1));
            assert!(
                caps.hp <= crate::resources::MAX_RESOURCE
                    && caps.mp <= crate::resources::MAX_RESOURCE
            );
            assert_eq!(crate::melee_skills::career_level(c), level);
        }
        assert_eq!(
            crate::resources::caps(career(Job::DarkKnight, 75)),
            crate::resources::Caps { hp: 692, mp: 173 }
        );
        // Appending this roster row changes neither the existing Paladin values
        // nor the encoded six's lookup ownership.
        assert_eq!(profile(Job::Paladin), Some((100, 10, 30, 3)));
        assert_eq!(melee(Job::Paladin), Some((8, Some(14))));
        for job in Job::ALL {
            assert_eq!(profile(job), None);
            assert_eq!(melee(job), None);
        }
        for job in [
            Job::Warrior,
            Job::Monk,
            Job::WhiteMage,
            Job::BlackMage,
            Job::RedMage,
            Job::Thief,
        ] {
            let first = crate::resources::caps(career(job, 1));
            assert_eq!(first.hp, 100);
            assert_eq!(
                first.mp,
                if matches!(job, Job::WhiteMage | Job::BlackMage | Job::RedMage) {
                    40
                } else {
                    0
                }
            );
        }
    }

    #[test]
    fn dark_knight_support_uses_only_earned_half_level_resources_and_native_caps() {
        use crate::melee_skills::{active_cap, cap, Skill};
        let mut c = career(Job::WhiteMage, 75);
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let main_caps = crate::resources::caps(c);
        assert!(c
            .change_main(
                Job::DarkKnight,
                context,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(20)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c
            .change_main(
                Job::WhiteMage,
                context,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        assert!(c.select_support(Some(Job::DarkKnight), context).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::DarkKnight, 20))
        );
        let support_caps = crate::resources::caps(c);
        assert_eq!(support_caps.hp - main_caps.hp, (100 + 8 * 19) / 2);
        assert_eq!(support_caps.mp - main_caps.mp, (25 + 2 * 19) / 2);
        assert_eq!(
            active_cap(c, Skill::Scythe),
            cap(Job::DarkKnight, 20, Skill::Scythe)
        );
        assert_eq!(
            active_cap(c, Skill::Club),
            cap(Job::WhiteMage, 75, Skill::Club)
        );

        assert!(c.select_support(None, context).unwrap());
        assert!(c
            .change_main(
                Job::DarkKnight,
                context,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        let target = crate::campaign::progression()
            .unwrap()
            .threshold(75)
            .unwrap();
        c.award(
            target - c.xp_of(Job::DarkKnight),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c
            .change_main(
                Job::WhiteMage,
                context,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        assert!(c.select_support(Some(Job::DarkKnight), context).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::DarkKnight, 37))
        );
        assert_eq!(
            crate::resources::caps(c).mp - main_caps.mp,
            (25 + 2 * 36) / 2
        );
        for skill in [
            Skill::Scythe,
            Skill::GreatSword,
            Skill::Axe,
            Skill::GreatAxe,
            Skill::Marksmanship,
        ] {
            assert_eq!(active_cap(c, skill), cap(Job::DarkKnight, 37, skill));
            assert!(active_cap(c, skill) < cap(Job::DarkKnight, 75, skill));
        }
    }

    #[test]
    fn ranger_authored_growth_has_zero_native_mp_and_preserves_previous_job_rows() {
        assert_eq!(profile(Job::Ranger), Some((100, 7, 0, 0)));
        assert_eq!(melee(Job::Ranger), Some((8, Some(12))));
        for level in 1..=75 {
            let c = career(Job::Ranger, level);
            assert_eq!(
                crate::resources::caps(c),
                crate::resources::Caps {
                    hp: 100 + 7 * u16::from(level - 1),
                    mp: 0,
                }
            );
        }
        assert_eq!(profile(Job::Paladin), Some((100, 10, 30, 3)));
        assert_eq!(profile(Job::DarkKnight), Some((100, 8, 25, 2)));
        assert!(
            crate::roster_magic::spells_for(Job::Ranger).is_empty(),
            "no native Ranger spells"
        );
        for job in Job::ALL {
            assert_eq!(profile(job), None);
        }
    }

    #[test]
    fn ranger_support_magic_resources_require_the_other_jobs_actual_earned_levels() {
        let mut c = career(Job::Ranger, 75);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let ctx = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        assert!(c
            .change_main(
                Job::BlackMage,
                ctx,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(20)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c
            .change_main(Job::Ranger, ctx, crate::job_content::rules_for(c).unwrap())
            .unwrap());
        assert!(c.select_support(Some(Job::BlackMage), ctx).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::BlackMage, 20))
        );
        assert_eq!(crate::resources::caps(c).mp, (40 + 4 * 19) / 2);
        assert!(c.select_support(None, ctx).unwrap());
        assert_eq!(
            crate::resources::caps(c).mp,
            0,
            "removing support removes its MP contribution"
        );
        assert!(c
            .change_main(
                Job::BlackMage,
                ctx,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        let target = crate::campaign::progression()
            .unwrap()
            .threshold(75)
            .unwrap();
        c.award(
            target - c.xp_of(Job::BlackMage),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::Ranger), ctx).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::Ranger, 37))
        );
        for skill in [
            crate::melee_skills::Skill::Archery,
            crate::melee_skills::Skill::Marksmanship,
        ] {
            assert_eq!(
                crate::melee_skills::active_cap(c, skill),
                crate::melee_skills::cap(Job::Ranger, 37, skill)
            );
            assert!(
                crate::melee_skills::active_cap(c, skill)
                    < crate::melee_skills::cap(Job::Ranger, 75, skill)
            );
        }
    }
    #[test]
    fn samurai_and_gated_dragoon_foundations_have_explicit_growth_without_native_mp() {
        for job in [Job::Samurai, Job::Dragoon] {
            assert_eq!(profile(job), Some((100, 9, 0, 0)));
            assert_eq!(melee(job), Some((8, Some(16))));
            for level in 1u8..=75 {
                let row = row(job).unwrap();
                assert_eq!(
                    row.hp + row.hp_growth * u16::from(level - 1),
                    100 + 9 * u16::from(level - 1)
                );
                assert_eq!(row.mp + row.mp_growth * u16::from(level - 1), 0);
            }
        }
        for level in 1..=75 {
            assert_eq!(
                crate::resources::caps(career(Job::Samurai, level)),
                crate::resources::Caps {
                    hp: 100 + 9 * u16::from(level - 1),
                    mp: 0
                }
            );
        }
        assert_eq!(profile(Job::Ranger), Some((100, 7, 0, 0)));
        assert_eq!(profile(Job::DarkKnight), Some((100, 8, 25, 2)));
        assert_eq!(profile(Job::Paladin), Some((100, 10, 30, 3)));
        for job in Job::ALL {
            assert_eq!(profile(job), None);
        }
    }
    #[test]
    fn beastmaster_owned_axe_uses_native_family_damage_and_never_invents_native_mp() {
        use crate::{
            inventory::{Bag, Item},
            loadout::Slot,
            melee_skills::Skill,
        };
        for level in 1..=75 {
            let c = career(Job::Beastmaster, level);
            assert_eq!(crate::resources::caps(c).mp, 0);
            assert!(crate::resources::caps(c).hp > 0);
        }
        let c = career(Job::Beastmaster, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        let unarmed = crate::job_content::strike_damage(
            c,
            bag,
            Default::default(),
            crate::roles::Role::Guard,
        )
        .unwrap();
        let axe = Item::decode(16640).unwrap();
        assert!(bag.add(axe, 1));
        assert!(bag.equip_slot(Slot::Main, Some(axe), c));
        assert_eq!(crate::melee_skills::weapon(bag), Skill::Axe);
        assert!(
            crate::job_content::strike_damage(
                c,
                bag,
                Default::default(),
                crate::roles::Role::Guard
            )
            .unwrap()
                > unarmed
        );
        assert!(crate::melee_skills::active_cap(c, Skill::Axe) >= 250);
        assert_eq!(crate::melee_skills::active_cap(c, Skill::Archery), 0);
        assert_eq!(crate::melee_skills::active_cap(c, Skill::Marksmanship), 0);
        assert_eq!(crate::melee_skills::active_cap(c, Skill::GreatSword), 0);
    }
}
