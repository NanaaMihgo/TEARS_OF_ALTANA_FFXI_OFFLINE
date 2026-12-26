//! re791: retail growth from level 76 to 99.
//!
//! Levels 1-75 keep every engine curve exactly (pinned by
//! `level_band_tests::levels_one_to_seventy_five_are_unchanged`). Above 75
//! the engine adds LandSandBoat's per-level retail rows on top of each
//! level-75 value: skill caps per grade (`content/lsb/skill-caps-99.tsv`),
//! HP and MP per job grade and the attribute points every character gains
//! (`content/lsb/growth-99.tsv`). Data only; the rules here are the engine's.
use crate::jobs::Job;
use std::sync::OnceLock;

pub const SKILL_CAPS: &str = include_str!("../content/lsb/skill-caps-99.tsv");
pub const GROWTH: &str = include_str!("../content/lsb/growth-99.tsv");
/// The highest level the engine plays.
pub const MAX_LEVEL: u8 = 99;
/// The last level the frozen 1-75 tables describe.
pub const FROZEN_LEVEL: u8 = 75;
/// Levels above 75 the tables carry.
const SPAN: usize = (MAX_LEVEL - FROZEN_LEVEL) as usize;
/// The engine's skill grades, in the table's order.
pub const GRADES: [&str; 12] = [
    "A+", "A-", "B+", "B", "B-", "C+", "C", "C-", "D", "E", "F", "G",
];

struct Caps {
    /// The cap at 75 (index 0) through 99 (index 24), per grade.
    rows: [[u16; SPAN + 1]; 12],
}

fn caps() -> &'static Caps {
    static DATA: OnceLock<Result<Caps, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_caps(SKILL_CAPS))
        .as_ref()
        .expect("bundled level-99 skill caps")
}

fn parse_caps(source: &str) -> Result<Caps, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    let header: Vec<_> = lines
        .next()
        .ok_or("Missing cap header")?
        .split('\t')
        .collect();
    if header.len() != SPAN + 2
        || header[0] != "grade"
        || header[1..]
            .iter()
            .enumerate()
            .any(|(i, l)| *l != (75 + i).to_string())
    {
        return Err("Unknown level-99 cap header".into());
    }
    let mut out = Caps {
        rows: [[0; SPAN + 1]; 12],
    };
    let mut seen = 0;
    for (i, line) in lines.enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        if i >= 12 || f.len() != SPAN + 2 || f[0] != GRADES[i] {
            return Err("Unknown level-99 cap row".into());
        }
        for (n, v) in f[1..].iter().enumerate() {
            out.rows[i][n] = v.parse().map_err(|_| "Invalid level-99 cap")?;
        }
        if out.rows[i].windows(2).any(|w| w[1] <= w[0]) {
            return Err("Level-99 caps must rise every level".into());
        }
        seen += 1;
    }
    if seen != 12 {
        return Err("Level-99 caps need twelve grades".into());
    }
    Ok(out)
}

/// The retail cap of `grade` at `level` above 75 (`None` at or below 75 or for
/// an unknown grade: the frozen tables answer those).
pub fn skill_cap(grade: &str, level: u8) -> Option<u16> {
    if level <= FROZEN_LEVEL {
        return None;
    }
    let g = GRADES.iter().position(|g| *g == grade)?;
    Some(caps().rows[g][usize::from(level.min(MAX_LEVEL) - FROZEN_LEVEL)])
}

/// The retail rise of `grade` from 75 to `level` (0 at or below 75).
pub fn skill_rise(grade: &str, level: u8) -> u16 {
    let Some(g) = GRADES.iter().position(|g| *g == grade) else {
        return 0;
    };
    skill_cap(grade, level).map_or(0, |cap| cap - caps().rows[g][0])
}

/// A frozen level-75 cap continued above 75: `cap75` plus the rise of the
/// retail grade whose level-75 cap it equals (the engine's tables share
/// LandSandBoat's numbers at 75); an unmatched cap rises with the nearest
/// grade below it.
pub fn continue_cap(cap75: u16, level: u8) -> u16 {
    if level <= FROZEN_LEVEL || cap75 == 0 {
        return cap75;
    }
    let rows = &caps().rows;
    let g = (0..12).find(|g| rows[*g][0] <= cap75).unwrap_or(11);
    cap75 + skill_rise(GRADES[g], level)
}

struct Growth {
    /// Per job (id - 1): HP grade, MP grade (`None`: no MP).
    jobs: [(usize, Option<usize>); 22],
    hp: [[u16; SPAN]; 7],
    mp: [[u16; SPAN]; 7],
    attr: [u16; SPAN],
}

fn growth() -> &'static Growth {
    static DATA: OnceLock<Result<Growth, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_growth(GROWTH))
        .as_ref()
        .expect("bundled level-99 growth")
}

const JOB_KEYS: [&str; 22] = [
    "war", "mnk", "whm", "blm", "rdm", "thf", "pld", "drk", "bst", "brd", "rng", "sam", "nin",
    "drg", "smn", "blu", "cor", "pup", "dnc", "sch", "geo", "run",
];

fn grade_index(g: &str) -> Result<usize, String> {
    match g {
        "a" => Ok(0),
        "b" => Ok(1),
        "c" => Ok(2),
        "d" => Ok(3),
        "e" => Ok(4),
        "f" => Ok(5),
        "g" => Ok(6),
        _ => Err(format!("Unknown growth grade {g}")),
    }
}

fn parse_growth(source: &str) -> Result<Growth, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_GROWTH_99 1") {
        return Err("Unknown level-99 growth definition".into());
    }
    let mut out = Growth {
        jobs: [(0, None); 22],
        hp: [[0; SPAN]; 7],
        mp: [[0; SPAN]; 7],
        attr: [0; SPAN],
    };
    let (mut jobs, mut hp, mut mp, mut attr) = (0, 0, 0, 0);
    let row = |f: &[&str]| -> Result<[u16; SPAN], String> {
        if f.len() != SPAN {
            return Err("Level-99 growth rows hold 24 levels".into());
        }
        let mut r = [0; SPAN];
        for (i, v) in f.iter().enumerate() {
            r[i] = v.parse().map_err(|_| "Invalid growth value")?;
            if r[i] > 20 {
                return Err("Growth per level out of range".into());
            }
        }
        Ok(r)
    };
    for line in lines {
        let f: Vec<_> = line.split('\t').collect();
        match f[0] {
            "job" if f.len() == 4 && jobs < 22 && f[1] == JOB_KEYS[jobs] => {
                out.jobs[jobs] = (
                    grade_index(f[2])?,
                    if f[3] == "-" {
                        None
                    } else {
                        Some(grade_index(f[3])?)
                    },
                );
                jobs += 1;
            }
            "hp" if f.len() == SPAN + 2 => {
                out.hp[grade_index(f[1])?] = row(&f[2..])?;
                hp += 1;
            }
            "mp" if f.len() == SPAN + 2 => {
                out.mp[grade_index(f[1])?] = row(&f[2..])?;
                mp += 1;
            }
            "attr" if f.len() == SPAN + 1 => {
                out.attr = row(&f[1..])?;
                attr += 1;
            }
            _ => return Err("Unknown level-99 growth row".into()),
        }
    }
    if jobs != 22 || hp != 7 || mp != 5 || attr != 1 {
        return Err("Incomplete level-99 growth definition".into());
    }
    // Every MP grade a job names must have its row.
    if out
        .jobs
        .iter()
        .filter_map(|(_, m)| *m)
        .any(|m| out.mp[m] == [0; SPAN])
    {
        return Err("A job's MP grade has no level-99 row".into());
    }
    Ok(out)
}

fn sum(row: &[u16; SPAN], level: u8) -> u16 {
    let n = usize::from(level.clamp(FROZEN_LEVEL, MAX_LEVEL) - FROZEN_LEVEL);
    row[..n].iter().sum()
}

/// A job's HP grade and MP grade (0 is A; no MP: `None`).
pub fn grades(job: Job) -> (usize, Option<usize>) {
    growth().jobs[job as usize - 1]
}

/// HP a main job gains from 75 to `level` (0 at or below 75).
pub fn hp_rise(job: Job, level: u8) -> u16 {
    let (grade, _) = growth().jobs[job as usize - 1];
    sum(&growth().hp[grade], level)
}

/// MP a main job gains from 75 to `level` (0 at or below 75, and for a job
/// without MP).
pub fn mp_rise(job: Job, level: u8) -> u16 {
    growth().jobs[job as usize - 1]
        .1
        .map_or(0, |grade| sum(&growth().mp[grade], level))
}

/// Points every attribute gains from 75 to `level`, once per character (the
/// support job adds none: it never passes 49).
pub fn attribute_rise(level: u8) -> u16 {
    sum(&growth().attr, level)
}

/// Creatures the engine restages above 75: every creature whose catalog level
/// is at least this tracks a main job above 75 (authored stand-in for the
/// retail 76-99 areas the engine does not have; docs/research/provenance.md).
pub const SCALING_FLOOR: u8 = 70;

/// The level a creature fights and pays at against `player` (authored): a
/// creature of level 70 or more gains one level for each level the player
/// stands above 75, never past 99. Identity at or below 75 and below 70.
pub fn scaled_level(catalog: u8, player: u8) -> u8 {
    if player <= FROZEN_LEVEL || catalog < SCALING_FLOOR {
        return catalog;
    }
    catalog
        .saturating_add(player.min(MAX_LEVEL) - FROZEN_LEVEL)
        .min(MAX_LEVEL)
}

/// A restaged creature's base EXP keeps its ratio to the regional base EXP
/// of its catalog level (unchanged when not restaged).
pub fn scaled_base_exp(base: u32, catalog: u8, level: u8) -> u32 {
    if level == catalog {
        return base;
    }
    match (
        crate::regional_content::base_exp(catalog),
        crate::regional_content::base_exp(level),
    ) {
        (Ok(from), Ok(to)) if from > 0 => {
            (u64::from(base) * u64::from(to) / u64::from(from)) as u32
        }
        _ => base,
    }
}

/// A restaged creature's HP: four percent more per level gained (authored).
pub fn scaled_hp(hp: u16, catalog: u8, level: u8) -> u16 {
    let gained = u32::from(level.saturating_sub(catalog));
    (u32::from(hp) * (100 + 4 * gained) / 100).min(u32::from(u16::MAX)) as u16
}

pub const TRAITS: &str = include_str!("../content/lsb/traits-99.tsv");

/// One retail trait tier that arrives from 76 to 99.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraitRow {
    pub job: Job,
    /// LandSandBoat's trait id.
    pub trait_id: u16,
    pub name: &'static str,
    pub level: u8,
    pub rank: u8,
    pub value: i32,
    /// The value of the same job's highest tier at or below 75 (0: none).
    pub v75: i32,
}

pub fn trait_rows() -> &'static [TraitRow] {
    static DATA: OnceLock<Result<Vec<TraitRow>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_traits(TRAITS))
        .as_ref()
        .map(|v| v.as_slice())
        .expect("bundled level-99 traits")
}

fn parse_traits(source: &'static str) -> Result<Vec<TraitRow>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("job\ttrait\tname\tlevel\trank\tvalue\tv75\tcontent") {
        return Err("Unknown level-99 trait header".into());
    }
    let mut out = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err("Malformed level-99 trait row".into());
        }
        let job = JOB_KEYS
            .iter()
            .position(|k| *k == f[0])
            .ok_or("Unknown level-99 trait job")?;
        let row = TraitRow {
            job: Job::decode(job as u8 + 1)?,
            trait_id: f[1].parse().map_err(|_| "Invalid trait id")?,
            name: f[2],
            level: f[3].parse().map_err(|_| "Invalid trait level")?,
            rank: f[4].parse().map_err(|_| "Invalid trait rank")?,
            value: f[5].parse().map_err(|_| "Invalid trait value")?,
            v75: f[6].parse().map_err(|_| "Invalid trait v75")?,
        };
        if !(76..=MAX_LEVEL).contains(&row.level) || row.name.is_empty() {
            return Err("Level-99 trait outside 76-99".into());
        }
        out.push(row);
    }
    Ok(out)
}

/// The engine's own tiers continued past 75 for one (retail trait, job): each
/// retail tier above 75 becomes the next engine rank, its magnitude the
/// engine's level-75 `base` scaled by the retail rise (`value / v75`), capped
/// at `cap`. A trait the job had no retail tier of at 75 is not continued (its
/// engine scale is unknown). Returns (level, rank, magnitude) in level order.
pub fn continue_trait(
    trait_id: u16,
    job: Job,
    last_rank: u8,
    base: u32,
    cap: u32,
) -> Vec<(u8, u8, u32)> {
    let mut out = Vec::new();
    let mut previous = base;
    for row in trait_rows()
        .iter()
        .filter(|r| r.trait_id == trait_id && r.job == job && r.v75 > 0 && r.value > r.v75)
    {
        let value =
            (u64::from(base) * row.value as u64 / row.v75 as u64).min(u64::from(cap)) as u32;
        if value <= previous {
            continue;
        }
        previous = value;
        out.push((row.level, last_rank + out.len() as u8 + 1, value));
    }
    out
}

pub const SPELLS: &str = include_str!("../content/lsb/spells-99.tsv");

/// One retail spell a job learns from 76 to 99.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellRow {
    /// The client spell id (the engine's `Spell` discriminant).
    pub id: u16,
    pub key: &'static str,
    pub job: Job,
    pub level: u8,
}

pub fn spell_rows() -> &'static [SpellRow] {
    static DATA: OnceLock<Result<Vec<SpellRow>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_spells(SPELLS))
        .as_ref()
        .map(|v| v.as_slice())
        .expect("bundled level-99 spells")
}

fn parse_spells(source: &'static str) -> Result<Vec<SpellRow>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("id\tname\tjob\tlevel\tcontent") {
        return Err("Unknown level-99 spell header".into());
    }
    let mut out = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 5 {
            return Err("Malformed level-99 spell row".into());
        }
        let job = JOB_KEYS
            .iter()
            .position(|k| *k == f[2])
            .ok_or("Unknown level-99 spell job")?;
        let row = SpellRow {
            id: f[0].parse().map_err(|_| "Invalid spell id")?,
            key: f[1],
            job: Job::decode(job as u8 + 1)?,
            level: f[3].parse().map_err(|_| "Invalid spell level")?,
        };
        if !(76..=MAX_LEVEL).contains(&row.level) {
            return Err("Level-99 spell outside 76-99".into());
        }
        out.push(row);
    }
    Ok(out)
}

/// The level-76-99 level at which `job` learns spell `id` in retail (the
/// spellbook consults it only where its own tables give the job no level).
pub fn spell_level(id: u16, job: Job) -> Option<u8> {
    spell_rows()
        .iter()
        .find(|r| r.id == id && r.job == job)
        .map(|r| r.level)
}

pub fn validate_definition() -> Result<(), String> {
    parse_caps(SKILL_CAPS)?;
    parse_growth(GROWTH)?;
    parse_traits(TRAITS)?;
    parse_spells(SPELLS)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_parse_and_start_at_the_engines_level_seventy_five() {
        validate_definition().unwrap();
        // Column 75 equals every engine grade's own level-75 cap.
        for g in ["A+", "A-", "B+", "B", "B-", "C+", "C", "D", "E"] {
            assert_eq!(
                caps().rows[GRADES.iter().position(|x| *x == g).unwrap()][0],
                crate::melee_skills::grade_cap(g, 75),
                "{g}"
            );
        }
        for g in ["C-", "F"] {
            assert_eq!(
                caps().rows[GRADES.iter().position(|x| *x == g).unwrap()][0],
                crate::defensive_skills::grade_cap(g, 75),
                "{g}"
            );
        }
        // Retail: A+ 424 and E 300 at 99; nothing answers at or below 75.
        assert_eq!(skill_cap("A+", 99), Some(424));
        assert_eq!(skill_cap("E", 99), Some(300));
        assert_eq!(skill_cap("A+", 75), None);
        assert_eq!(continue_cap(276, 99), 424);
        assert_eq!(continue_cap(0, 99), 0);
        assert_eq!(continue_cap(250, 75), 250);
        // Eighteen attribute points by 99, none at 76.
        assert_eq!(attribute_rise(75), 0);
        assert_eq!(attribute_rise(76), 0);
        assert_eq!(attribute_rise(99), 18);
        assert_eq!(hp_rise(Job::Warrior, 75), 0);
        assert!(hp_rise(Job::Warrior, 99) > 200);
        assert_eq!(mp_rise(Job::Warrior, 99), 0);
        assert!(mp_rise(Job::BlackMage, 99) > 200);
    }
}
