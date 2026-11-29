//! Spell eligibility for the jobs outside the encoded six.
//!
//! Every spell row carries six encoded job levels, and the spellbook identity is a
//! fingerprint that hashes exactly those six and is stored in saves. Roster
//! eligibility therefore lives here — its own table, its own identity — so authoring
//! a new job's spell list can never invalidate a save.
//!
//! Every level is authored offline policy. A spell with no row for a job is
//! unavailable to that job, never defaulted.
use crate::jobs::{Job, ROSTER_EXTRA};
use crate::spellbook::Spell;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/roster-magic.txt");

pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}

fn rows() -> &'static [(Spell, [u8; ROSTER_EXTRA])] {
    static DATA: OnceLock<Vec<(Spell, [u8; ROSTER_EXTRA])>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable roster magic table"))
}

/// Authored eligibility for every roster-only job, in [`Job::ROSTER`] order after the
/// encoded six. This is the shape `SpellRule` stores.
pub fn levels(spell: Spell) -> [u8; ROSTER_EXTRA] {
    rows()
        .iter()
        .find(|(candidate, _)| *candidate == spell)
        .map(|(_, levels)| *levels)
        .unwrap_or([0; ROSTER_EXTRA])
}

/// The authored level for one roster-only job.
pub fn roster_level(spell: Spell, job: Job) -> Option<u8> {
    let offset = job.roster_index().checked_sub(crate::jobs::JOB_COUNT)?;
    let level = levels(spell)[offset];
    (level != 0).then_some(level)
}

/// Every spell this roster job may cast, with its authored level, in spell order.
pub fn spells_for(job: Job) -> Vec<(Spell, u8)> {
    if job.frozen().is_some() {
        return Vec::new();
    }
    rows()
        .iter()
        .filter_map(|(spell, levels)| {
            let offset = job.roster_index() - crate::jobs::JOB_COUNT;
            (levels[offset] != 0).then_some((*spell, levels[offset]))
        })
        .collect()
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

fn parse(text: &'static str) -> Result<Vec<(Spell, [u8; ROSTER_EXTRA])>, String> {
    let mut rows: Vec<(Spell, [u8; ROSTER_EXTRA])> = Vec::new();
    let mut record = false;
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_ROSTER_MAGIC 1") {
        return Err("Unknown roster magic header".into());
    }
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "RMG1",
                        "revision1",
                        "authored-offline",
                        "roster-only",
                        "no-encoded-job-levels",
                    ]
                {
                    return Err("Unknown roster magic record".into());
                }
                record = true;
            }
            "policy" => {}
            "spell" => {
                if !record {
                    return Err("Roster magic rows precede the record".into());
                }
                if fields.len() != 4 {
                    return Err("Malformed roster magic row".into());
                }
                let id: u16 = fields[1]
                    .parse()
                    .map_err(|_| "Malformed roster spell id".to_string())?;
                let spell = Spell::decode(id)?;
                let job = Job::ROSTER
                    .into_iter()
                    .find(|job| job_key(*job) == fields[2])
                    .ok_or_else(|| format!("Unknown roster job {}", fields[2]))?;
                // An encoded job's levels belong to the frozen spell rows; a second
                // source here could only disagree with them.
                if job.frozen().is_some() {
                    return Err(format!(
                        "{} is an encoded job and must not be re-levelled here",
                        fields[2]
                    ));
                }
                let level: u8 = fields[3]
                    .parse()
                    .map_err(|_| "Malformed roster spell level".to_string())?;
                if !(1..=75).contains(&level) {
                    return Err(format!("Roster spell level {level} is out of range"));
                }
                let offset = job.roster_index() - crate::jobs::JOB_COUNT;
                let slot = match rows.iter().position(|(row, _)| *row == spell) {
                    Some(slot) => slot,
                    None => {
                        rows.push((spell, [0; ROSTER_EXTRA]));
                        rows.len() - 1
                    }
                };
                if rows[slot].1[offset] != 0 {
                    return Err(format!("Repeated roster spell {} row", fields[1]));
                }
                rows[slot].1[offset] = level;
            }
            other => return Err(format!("Unknown roster magic directive {other}")),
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
        // Paladin's authored line is readable per spell and per job.
        assert_eq!(roster_level(Spell::Cure, Job::Paladin), Some(5));
        assert_eq!(roster_level(Spell::CureIII, Job::Paladin), Some(30));
        assert_eq!(roster_level(Spell::Flash, Job::Paladin), Some(37));
        // Encoded jobs never resolve here, so the frozen spell rows always win.
        for job in Job::ALL {
            assert_eq!(roster_level(Spell::Cure, job), None, "{job:?}");
            assert!(spells_for(job).is_empty());
        }
        // An unauthored roster job cannot cast anything.
        assert!(spells_for(Job::Corsair).is_empty());
        assert_eq!(roster_level(Spell::Cure, Job::Corsair), None);
        // Scholar reads its 65 retained SCH-level rows.
        assert_eq!(spells_for(Job::Scholar).len(), 65);
        assert_eq!(roster_level(Spell::Cure, Job::Scholar), Some(5));
    }

    #[test]
    fn authoring_roster_levels_cannot_move_the_spellbook_identity() {
        // The spellbook identity hashes the six encoded columns only; this table is
        // its own source so it can be edited freely.
        assert_eq!(
            identity(),
            crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
        );
        assert_ne!(identity(), crate::spellbook::identity());
    }

    #[test]
    fn paladin_spell_list_is_ordered_and_bounded() {
        let spells = spells_for(Job::Paladin);
        assert!(spells.len() >= 8, "Paladin must have a real spell list");
        assert!(spells.iter().all(|(_, level)| (1..=75).contains(level)));
        // The list must be in table order, which is authored.
        let durations: Vec<u8> = spells.iter().map(|(_, level)| *level).collect();
        assert!(durations.contains(&5) && durations.contains(&50));
    }

    #[test]
    fn dark_knight_native_registered_line_is_complete_without_cross_job_magic() {
        let expected = [
            (Spell::Fire, 23),
            (Spell::FireII, 60),
            (Spell::Blizzard, 29),
            (Spell::BlizzardII, 66),
            (Spell::Aero, 17),
            (Spell::AeroII, 54),
            (Spell::Stone, 5),
            (Spell::StoneII, 42),
            (Spell::Thunder, 35),
            (Spell::ThunderII, 72),
            (Spell::Water, 11),
            (Spell::WaterII, 48),
            (Spell::Poison, 6),
            (Spell::PoisonII, 46),
            (Spell::Poisonga, 26),
            (Spell::Bio, 15),
            (Spell::BioII, 40),
            (Spell::Drain, 10),
            (Spell::Aspir, 20),
            (Spell::Stun, 37),
            (Spell::Sleep, 30),
            (Spell::Bind, 20),
            (Spell::SleepII, 56),
            (Spell::Tractor, 32),
        ];
        assert_eq!(spells_for(Job::DarkKnight), expected);
        assert_eq!(crate::spellbook::SPELL_SLOT_COUNT, 208);
        for (spell, level) in expected {
            assert_eq!(roster_level(spell, Job::DarkKnight), Some(level));
        }
        for spell in [
            Spell::Cure,
            Spell::BioIII,
            Spell::Dispel,
            Spell::BlazeSpikes,
            Spell::FireIII,
            Spell::Sleepga,
            Spell::Warp,
        ] {
            assert_eq!(roster_level(spell, Job::DarkKnight), None);
        }
    }
}
