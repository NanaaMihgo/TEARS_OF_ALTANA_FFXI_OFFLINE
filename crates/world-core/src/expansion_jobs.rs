//! re795: Geomancer and Rune Fencer, the first slice of post-75 phase 3.
//!
//! What this slice gives the two jobs:
//! - the roster ids 21 and 22 ([`Job::EXPANSION`]), with their EXP and
//!   unlock in the XJ2 sidecar (`jobs::Career::encode_expansion`), so neither
//!   the frozen career record nor XJ1 widens;
//! - skill and attribute grades (`roster-ranks.txt`), HP/MP rows
//!   (`roster-jobs.txt`) and the 76-99 HP/MP grades (`growth-99.tsv`), all
//!   from LandSandBoat's data tables;
//! - their LandSandBoat traits ([`TRAITS`]), of which Max HP Boost and Max MP
//!   Boost apply to the resource caps;
//! - an authored unlock at the home job station ([`unlock_blocker`]), standing
//!   in for retail's Adoulin quests ("Dances with Luopans", "Children of the
//!   Rune") until phase 7 brought Adoulin (re816: Children of the Rune;
//!   re817: Dances with Luopans; the station now unlocks neither).
//!
//! Not yet: the luopan, Indi-/Geo- spells, runes, Ward/Effusion, Lunge, the
//! two jobs' abilities and their Armor 2 gear (later phase 3 tasks).
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const TRAITS: &str = include_str!("../content/lsb/expansion-traits.tsv");

/// One LandSandBoat trait tier of an expansion job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraitRow {
    pub job: Job,
    pub name: &'static str,
    pub level: u8,
    pub rank: u8,
    pub trait_id: u16,
    pub modifier: u16,
    pub value: i32,
}

pub fn traits() -> &'static [TraitRow] {
    static DATA: OnceLock<Result<Vec<TraitRow>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_traits(TRAITS))
        .as_ref()
        .map(|v| v.as_slice())
        .expect("bundled expansion job traits")
}

fn parse_traits(source: &'static str) -> Result<Vec<TraitRow>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("job\ttrait\tlevel\trank\ttraitid\tmodifier\tvalue\tcontent") {
        return Err("Unknown expansion trait header".into());
    }
    let mut out: Vec<TraitRow> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err("Malformed expansion trait row".into());
        }
        let job = match f[0] {
            "GEO" => Job::Geomancer,
            "RUN" => Job::RuneFencer,
            _ => return Err(format!("Unknown expansion trait job {}", f[0])),
        };
        let row = TraitRow {
            job,
            name: f[1],
            level: f[2].parse().map_err(|_| "Invalid trait level")?,
            rank: f[3].parse().map_err(|_| "Invalid trait rank")?,
            trait_id: f[4].parse().map_err(|_| "Invalid trait id")?,
            modifier: f[5].parse().map_err(|_| "Invalid trait modifier")?,
            value: f[6].parse().map_err(|_| "Invalid trait value")?,
        };
        if !(1..=99).contains(&row.level) || row.rank == 0 || row.name.is_empty() {
            return Err("Expansion trait outside 1-99".into());
        }
        // Ranks of one trait rise with level, one row each.
        if let Some(last) = out
            .iter()
            .rev()
            .find(|r| r.job == row.job && r.name == row.name)
        {
            if last.rank + 1 != row.rank || last.level > row.level {
                return Err(format!("Expansion trait {} out of order", row.name));
            }
        } else if row.rank != 1 {
            return Err(format!("Expansion trait {} starts above rank 1", row.name));
        }
        out.push(row);
    }
    for job in Job::EXPANSION {
        if !out.iter().any(|r| r.job == job) {
            return Err(format!("{} has no traits", job.label()));
        }
    }
    Ok(out)
}

pub fn validate_definition() -> Result<(), String> {
    parse_traits(TRAITS).map(|_| ())
}

/// The highest tier of `name` a `job` holds at `level`.
pub fn tier(job: Job, level: u8, name: &str) -> Option<&'static TraitRow> {
    traits()
        .iter()
        .filter(|r| r.job == job && r.name == name && r.level <= level)
        .max_by_key(|r| r.rank)
}

/// The trait's value at `level` (0: not yet held, or not the job's trait).
pub fn value_at(job: Job, level: u8, name: &str) -> i32 {
    tier(job, level, name).map_or(0, |r| r.value)
}

/// The expansion jobs a career holds with their levels: the main job, and
/// the support job at its effective level.
fn held(career: Career) -> Vec<(Job, u8)> {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(main) = career.main().filter(|j| j.expansion().is_some()) {
        if let Ok(p) = career.progress(main, rules) {
            out.push((main, p.level));
        }
    }
    if let Ok(Some((sub, level))) = career.support_level_for_selected(rules) {
        if sub.expansion().is_some() {
            out.push((sub, level));
        }
    }
    out
}

fn strongest(career: Career, name: &str) -> u16 {
    held(career)
        .into_iter()
        .map(|(job, level)| value_at(job, level, name).max(0) as u16)
        .max()
        .unwrap_or(0)
}

/// Rune Fencer's Max HP Boost: flat HP (LandSandBoat's 30-240; no percent
/// reading of 240 is possible).
pub fn max_hp_bonus(career: Career) -> u16 {
    strongest(career, "max_hp_boost")
}

/// Geomancer's Max MP Boost: flat MP (10/20/40), read the same way.
pub fn max_mp_bonus(career: Career) -> u16 {
    strongest(career, "max_mp_boost")
}

/// re795: why the home job station cannot grant `job` now, or `None`. The
/// authored stand-in for the Adoulin unlock quests: any job of the career at
/// level 30 or more (the level retail's two quests ask of a job) and the job
/// not yet held.
pub fn unlock_blocker(career: Career, job: Job) -> Option<&'static str> {
    if job.expansion().is_none() {
        return Some("Only Geomancer and Rune Fencer are unlocked here");
    }
    if career.job_unlocked(job) {
        return Some("This job is already unlocked");
    }
    // re816: retail's Children of the Rune (Octavien, Eastern Adoulin) now
    // works, so it is the Rune Fencer's only unlock; re817: so does Dances
    // with Luopans (Sylvie, Western Adoulin; the Petrified Log is a field
    // drop), the Geomancer's only unlock.
    if job == Job::RuneFencer {
        return Some(RUNE_FENCER_QUEST);
    }
    if job == Job::Geomancer {
        return Some(GEOMANCER_QUEST);
    }
    if career.main().is_none() {
        return Some("Choose a main job first");
    }
    let highest = crate::job_content::rules_for(career)
        .ok()
        .and_then(|rules| {
            Job::ROSTER
                .into_iter()
                .filter_map(|j| career.progress(j, rules).ok().map(|p| p.level))
                .max()
        })
        .unwrap_or(0);
    (highest < UNLOCK_LEVEL).then_some("Reach level 30 on any job first")
}

/// re817: what the job station says of the Geomancer.
pub const GEOMANCER_QUEST: &str =
    "Geomancer is learned through Dances with Luopans (Sylvie, Western Adoulin)";

/// re816: what the job station says of the Rune Fencer.
pub const RUNE_FENCER_QUEST: &str =
    "Rune Fencer is learned through Children of the Rune (Octavien, Eastern Adoulin)";

/// The job level the unlock asks for (retail's Adoulin quests ask 30).
pub const UNLOCK_LEVEL: u8 = 30;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lsb_traits_parse_for_both_jobs() {
        validate_definition().unwrap();
        assert_eq!(value_at(Job::RuneFencer, 19, "max_hp_boost"), 0);
        assert_eq!(value_at(Job::RuneFencer, 20, "max_hp_boost"), 30);
        assert_eq!(value_at(Job::RuneFencer, 99, "max_hp_boost"), 240);
        assert_eq!(value_at(Job::Geomancer, 30, "max_mp_boost"), 10);
        assert_eq!(value_at(Job::Geomancer, 99, "max_mp_boost"), 40);
        assert_eq!(value_at(Job::Geomancer, 99, "conserve_mp"), 43);
        assert_eq!(value_at(Job::RuneFencer, 99, "magic_def_bonus"), 22);
        assert_eq!(value_at(Job::RuneFencer, 99, "max_mp_boost"), 0);
        // No row of a 1-75 job.
        assert!(traits().iter().all(|r| r.job.expansion().is_some()));
        assert!(parse_traits("bad").is_err());
    }
}
