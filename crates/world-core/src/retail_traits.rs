//! re788: the retail job-trait tiers re782's 51-75 audit found missing or at
//! other levels, from LandSandBoat's `traits` table
//! (`content/lsb/job-traits.tsv`, GPL-3.0-or-later data; read from the local re750
//! clone, never fetched). The table is data only: the consumers below are
//! the engine's own.
//!
//! - **Levels** are the table's for every family it holds. The families the
//!   engine already had keep their authored per-tier magnitude and take the
//!   table's levels (PLD Resist Sleep 20/40/60/75 and Shield Mastery
//!   25/50/75, RNG Resist Poison 20/40/60, SAM Resist Blind 5/25/45/65, WAR
//!   Resist Virus 5/35/55/70, SMN Clear Mind's fifth tier at 70, DRG
//!   Accuracy Bonus II at 60, DNC Subtle Blow 25/45/65); SCH Clear Mind
//!   already sat at the table's levels.
//! - **New families** take the table's value: BRD and SCH Resist Silence,
//!   NIN Resist Bind and COR Resist Paralyze remove that percent of the
//!   status's duration on the player (the engine's resist-trait rule, as
//!   DRK Resist Paralyze and SAM Resist Blind); DNC Accuracy and Evasion
//!   Bonus add that many points; SCH Conserve MP is a 25% chance (the
//!   engine's halving Conserve MP); SCH Max MP Boost adds 10% MP.
//! - **Resist Slow** (SMN, DNC) is carried and reported but has no consumer:
//!   nothing in the engine slows the player.
//!
//! A tier counts from the main job at its level and from the support job at
//! its (capped) support level, as retail traits do; the families the engine
//! already modelled keep their own main/support rule.
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/job-traits.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Trait {
    AccuracyBonus,
    EvasionBonus,
    MaxMpBoost,
    ConserveMp,
    ClearMind,
    ShieldMastery,
    SubtleBlow,
    ResistSleep,
    ResistPoison,
    ResistParalyze,
    ResistBlind,
    ResistSilence,
    ResistVirus,
    ResistBind,
    ResistSlow,
}
impl Trait {
    pub const ALL: [Self; 15] = [
        Self::AccuracyBonus,
        Self::EvasionBonus,
        Self::MaxMpBoost,
        Self::ConserveMp,
        Self::ClearMind,
        Self::ShieldMastery,
        Self::SubtleBlow,
        Self::ResistSleep,
        Self::ResistPoison,
        Self::ResistParalyze,
        Self::ResistBlind,
        Self::ResistSilence,
        Self::ResistVirus,
        Self::ResistBind,
        Self::ResistSlow,
    ];
    /// LandSandBoat's trait name (spaces as underscores).
    pub fn key(self) -> &'static str {
        match self {
            Self::AccuracyBonus => "accuracy_bonus",
            Self::EvasionBonus => "evasion_bonus",
            Self::MaxMpBoost => "max_mp_boost",
            Self::ConserveMp => "conserve_mp",
            Self::ClearMind => "clear_mind",
            Self::ShieldMastery => "shield_mastery",
            Self::SubtleBlow => "subtle_blow",
            Self::ResistSleep => "resist_sleep",
            Self::ResistPoison => "resist_poison",
            Self::ResistParalyze => "resist_paralyze",
            Self::ResistBlind => "resist_blind",
            Self::ResistSilence => "resist_silence",
            Self::ResistVirus => "resist_virus",
            Self::ResistBind => "resist_bind",
            Self::ResistSlow => "resist_slow",
        }
    }
    /// The trait's English name (the client's trait name).
    pub fn label(self) -> &'static str {
        match self {
            Self::AccuracyBonus => "Accuracy Bonus",
            Self::EvasionBonus => "Evasion Bonus",
            Self::MaxMpBoost => "Max MP Boost",
            Self::ConserveMp => "Conserve MP",
            Self::ClearMind => "Clear Mind",
            Self::ShieldMastery => "Shield Mastery",
            Self::SubtleBlow => "Subtle Blow",
            Self::ResistSleep => "Resist Sleep",
            Self::ResistPoison => "Resist Poison",
            Self::ResistParalyze => "Resist Paralyze",
            Self::ResistBlind => "Resist Blind",
            Self::ResistSilence => "Resist Silence",
            Self::ResistVirus => "Resist Virus",
            Self::ResistBind => "Resist Bind",
            Self::ResistSlow => "Resist Slow",
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    pub trait_: Trait,
    pub level: u8,
    pub rank: u8,
    /// LandSandBoat's trait id (the client's trait id).
    pub id: u8,
    /// LandSandBoat's modifier value at this rank.
    pub value: u16,
}

fn job_of(abbreviation: &str) -> Option<Job> {
    Some(match abbreviation {
        "WAR" => Job::Warrior,
        "PLD" => Job::Paladin,
        "BRD" => Job::Bard,
        "RNG" => Job::Ranger,
        "SAM" => Job::Samurai,
        "NIN" => Job::Ninja,
        "DRG" => Job::Dragoon,
        "SMN" => Job::Summoner,
        "COR" => Job::Corsair,
        "DNC" => Job::Dancer,
        "SCH" => Job::Scholar,
        _ => return None,
    })
}

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("job\ttrait\tlevel\trank\ttraitid\tmodifier\tvalue\tcontent") {
        return Err("job traits header".into());
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split('\t').collect();
        let [job, name, level, rank, id, _modifier, value, _content] = f.as_slice() else {
            return Err(format!("job traits row: {line}"));
        };
        let row = Row {
            job: job_of(job).ok_or_else(|| format!("job traits job: {line}"))?,
            trait_: Trait::from_key(name).ok_or_else(|| format!("job traits trait: {line}"))?,
            level: level
                .parse()
                .map_err(|_| format!("job traits level: {line}"))?,
            rank: rank
                .parse()
                .map_err(|_| format!("job traits rank: {line}"))?,
            id: id.parse().map_err(|_| format!("job traits id: {line}"))?,
            value: value
                .parse()
                .map_err(|_| format!("job traits value: {line}"))?,
        };
        // Each (job, trait) climbs ranks 1, 2, ... at rising levels.
        let previous = rows
            .iter()
            .rev()
            .find(|r| r.job == row.job && r.trait_ == row.trait_);
        let ok = (1..=75).contains(&row.level)
            && row.value > 0
            && match previous {
                None => row.rank == 1,
                Some(p) => row.rank == p.rank + 1 && row.level > p.level && row.id == p.id,
            };
        if !ok {
            return Err(format!("job traits ladder: {line}"));
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("valid retail job traits"))
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// The levels `job` earns each rank of `t` at (rank 1 first).
pub fn levels(job: Job, t: Trait) -> Vec<u8> {
    rows()
        .iter()
        .filter(|r| r.job == job && r.trait_ == t)
        .map(|r| r.level)
        .collect()
}

/// The highest rank of `t` `job` holds at `level` (0: none).
pub fn rank_at(job: Job, level: u8, t: Trait) -> u8 {
    rows()
        .iter()
        .filter(|r| r.job == job && r.trait_ == t && r.level <= level)
        .map(|r| r.rank)
        .max()
        .unwrap_or(0)
}

/// The table's value of the highest rank of `t` `job` holds at `level`.
/// Above 75 the retail tiers of `content/lsb/traits-99.tsv` continue the
/// ladder with their own value (`post75_traits`; nothing at or below 75
/// moves).
pub fn value_at(job: Job, level: u8, t: Trait) -> u16 {
    let to_75 = rows()
        .iter()
        .filter(|r| r.job == job && r.trait_ == t && r.level <= level)
        .max_by_key(|r| r.rank)
        .map_or(0, |r| r.value);
    crate::post75::trait_rows()
        .iter()
        .filter(|r| r.job == job && r.name == t.key() && r.level <= level)
        .max_by_key(|r| r.rank)
        .map_or(to_75, |r| {
            to_75.max(r.value.clamp(0, i32::from(u16::MAX)) as u16)
        })
}

/// The (job, level) pairs a career's traits count from: the main job at
/// its level and the selected support job at its capped level.
fn sources(c: Career) -> Vec<(Job, u8)> {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(main) = c.main() {
        if let Ok(p) = c.progress(main, rules) {
            out.push((main, p.level));
        }
    }
    if let Ok(Some(support)) = c.support_level_for_selected(rules) {
        out.push(support);
    }
    out
}

/// The strongest value of `t` from the career's main and support jobs,
/// counting only the given jobs (`[]`: every job in the table).
pub fn value_for(c: Career, t: Trait, jobs: &[Job]) -> u16 {
    sources(c)
        .into_iter()
        .filter(|(job, _)| jobs.is_empty() || jobs.contains(job))
        .map(|(job, level)| value_at(job, level, t))
        .max()
        .unwrap_or(0)
}

/// The main job's rank of `t` at its level (0 when `job` is not the main).
pub fn main_rank(c: Career, job: Job, t: Trait) -> u8 {
    if c.main() != Some(job) {
        return 0;
    }
    rank_at(job, crate::melee_skills::career_level(c), t)
}

/// BRD/SCH Resist Silence: percent of a Silence's duration removed.
pub fn resist_silence(c: Career) -> u16 {
    value_for(c, Trait::ResistSilence, &[]).min(100)
}
/// NIN Resist Bind: percent of a Bind's duration removed.
pub fn resist_bind(c: Career) -> u16 {
    value_for(c, Trait::ResistBind, &[]).min(100)
}
/// COR Resist Paralyze: percent of a Paralysis's duration removed (DRK's
/// family stays in `dark_knight`).
pub fn resist_paralyze(c: Career) -> u16 {
    value_for(c, Trait::ResistParalyze, &[Job::Corsair]).min(100)
}
/// SMN/DNC Resist Slow (no consumer: nothing slows the player).
pub fn resist_slow(c: Career) -> u16 {
    value_for(c, Trait::ResistSlow, &[]).min(100)
}
/// DNC Accuracy Bonus points (DRG's family stays in `dragoon`).
pub fn dancer_accuracy(c: Career) -> u16 {
    value_for(c, Trait::AccuracyBonus, &[Job::Dancer])
}
/// DNC Evasion Bonus points.
pub fn dancer_evasion(c: Career) -> u16 {
    value_for(c, Trait::EvasionBonus, &[Job::Dancer])
}
/// SCH Conserve MP chance (percent).
pub fn scholar_conserve_mp(c: Career) -> u8 {
    value_for(c, Trait::ConserveMp, &[Job::Scholar]).min(100) as u8
}
/// SCH Max MP Boost percent.
pub fn scholar_max_mp(c: Career) -> u16 {
    value_for(c, Trait::MaxMpBoost, &[Job::Scholar])
}

/// re788: the bytes a frozen record identity hashes: `source` with each
/// re-levelled trait line written back as it read before re788. A trait
/// tier is derived from the career's level and never saved, so moving a
/// tier changes no saved record's meaning; the records that bind their
/// content's identity (PLD1, RNG1, SAM1) keep loading in both directions.
pub fn frozen_source(source: &str, lines: &[(&str, &str)]) -> Vec<u8> {
    let mut out = source.to_owned();
    for (now, before) in lines {
        debug_assert!(out.contains(now), "re788 frozen line {now}");
        out = out.replacen(now, before, 1);
    }
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_with_climbing_ladders() {
        validate_definition().unwrap();
        assert_eq!(rows().len(), 59);
        assert_eq!(levels(Job::Paladin, Trait::ResistSleep), [20, 40, 60, 75]);
        assert_eq!(levels(Job::Paladin, Trait::ShieldMastery), [25, 50, 75]);
        assert_eq!(levels(Job::Ranger, Trait::ResistPoison), [20, 40, 60]);
        assert_eq!(levels(Job::Samurai, Trait::ResistBlind), [5, 25, 45, 65]);
        assert_eq!(levels(Job::Warrior, Trait::ResistVirus), [5, 35, 55, 70]);
        assert_eq!(
            levels(Job::Summoner, Trait::ClearMind),
            [15, 30, 45, 60, 70]
        );
        assert_eq!(levels(Job::Scholar, Trait::ClearMind), [20, 35, 50, 65]);
        assert_eq!(levels(Job::Dragoon, Trait::AccuracyBonus), [30, 60]);
        assert_eq!(levels(Job::Dancer, Trait::SubtleBlow), [25, 45, 65]);
        assert_eq!(value_at(Job::Bard, 64, Trait::ResistSilence), 20);
        assert_eq!(value_at(Job::Bard, 65, Trait::ResistSilence), 25);
        assert_eq!(value_at(Job::Ninja, 9, Trait::ResistBind), 0);
        assert_eq!(value_at(Job::Ninja, 70, Trait::ResistBind), 25);
        assert_eq!(value_at(Job::Dancer, 75, Trait::EvasionBonus), 35);
        assert_eq!(value_at(Job::Scholar, 25, Trait::ConserveMp), 25);
        assert_eq!(rank_at(Job::Corsair, 44, Trait::ResistParalyze), 2);
    }

    /// The records that bind their content's identity read the same value
    /// as before re788 (computed on master `4833f649`), so saves load both
    /// ways; DRG1 and SMN1 sources are untouched.
    #[test]
    fn record_identities_are_unchanged_by_re788() {
        assert_eq!(crate::paladin::identity(), 16_502_883_626_427_506_053);
        assert_eq!(crate::ranger::identity(), 13_262_888_589_921_470_420);
        assert_eq!(crate::samurai::identity(), 6_334_866_317_229_993_472);
        assert_eq!(crate::dragoon::identity(), 9_660_190_835_958_089_524);
        assert_eq!(crate::summoner::identity(), 8_911_502_470_502_202_995);
    }

    /// Above 75 the ladder continues with `traits-99.tsv`'s values; 75 holds.
    #[test]
    fn retail_tiers_continue_above_seventy_five() {
        for (job, t, l, at75, now) in [
            (Job::Bard, Trait::ResistSilence, 81, 25, 30),
            (Job::Scholar, Trait::ResistSilence, 81, 20, 25),
            (Job::Ninja, Trait::ResistBind, 90, 25, 30),
            (Job::Corsair, Trait::ResistParalyze, 81, 25, 30),
            (Job::Dancer, Trait::AccuracyBonus, 76, 22, 35),
            (Job::Dancer, Trait::EvasionBonus, 86, 35, 48),
            (Job::Scholar, Trait::MaxMpBoost, 88, 10, 20),
            (Job::Dragoon, Trait::AccuracyBonus, 76, 22, 35),
        ] {
            assert_eq!(value_at(job, 75, t), at75, "{job:?} {t:?}");
            assert_eq!(value_at(job, l - 1, t), at75, "{job:?} {t:?}");
            assert_eq!(value_at(job, l, t), now, "{job:?} {t:?}");
            assert_eq!(value_at(job, 99, t), now, "{job:?} {t:?}");
        }
        assert_eq!(crate::dragoon::accuracy_bonus_for(99), 35);
    }

    #[test]
    fn frozen_source_restores_the_lines_it_names() {
        let s = "a\ntrait x 20 40\nb\n";
        assert_eq!(
            frozen_source(s, &[("trait x 20 40", "trait x 5 25")]),
            b"a\ntrait x 5 25\nb\n"
        );
    }
}
