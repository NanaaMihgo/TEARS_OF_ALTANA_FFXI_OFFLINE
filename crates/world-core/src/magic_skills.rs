//! Magic skills: Healing, Divine, Enhancing, Enfeebling, Elemental and Dark
//! Magic, Ninjutsu, Singing and Blue Magic. A finished cast can raise the
//! skill of its spell, up to the caster's cap, as a landed blow raises a
//! weapon's skill (`melee_skills::State::train`: the same chance, gain and
//! Settings > Gameplay skill-up rate).
//!
//! Each job's grade and each spell's skill are LandSandBoat's data
//! (`content/lsb/magic-skills.tsv`); a grade's cap at a level is the one the
//! combat skills use. Summoning Magic, Geomancy and Handbell are not here:
//! the engine keeps them at their level's cap.
//!
//! ENGINE rules:
//! - a skill below its cap makes a spell more easily resisted: one point of
//!   the hundred for every three missing, at most 25 ([`State::penalty`]).
//!   At the cap nothing changes, so the caps are the balance the spells had
//!   before there were skills. Healing sets what cures restore
//!   (`crate::spell_power`). Enhancing and Singing (no resist check) are
//!   trained and shown, and change nothing yet;
//! - a character from before magic skills starts with four fifths of the caps
//!   its job levels give ([`START_PERCENT`]), so its casts have something to
//!   teach. A level 1 character starts at 0.
//!
//! Kept beside the save (`world_host::magic_skills`, `.mgs`).
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/magic-skills.tsv");
pub const COUNT: usize = 9;
/// The size of [`State::encode`].
pub const RECORD_SIZE: usize = 4 + 8 + 8 + COUNT * 2 + 2;
const MAGIC: &[u8; 4] = b"MGS1";
/// How much of its caps a character from before magic skills starts with.
const START_PERCENT: u16 = 80;
/// The most a shortfall takes off a spell's chance to land unresisted.
pub const MOST_PENALTY: i16 = 25;

/// A magic skill, by its retail skill number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Skill {
    Divine = 32,
    Healing = 33,
    Enhancing = 34,
    Enfeebling = 35,
    Elemental = 36,
    Dark = 37,
    Ninjutsu = 39,
    Singing = 40,
    Blue = 43,
}
impl Skill {
    /// In record order.
    pub const ALL: [Self; COUNT] = [
        Self::Divine,
        Self::Healing,
        Self::Enhancing,
        Self::Enfeebling,
        Self::Elemental,
        Self::Dark,
        Self::Ninjutsu,
        Self::Singing,
        Self::Blue,
    ];
    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap()
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Divine => "Divine Magic",
            Self::Healing => "Healing Magic",
            Self::Enhancing => "Enhancing Magic",
            Self::Enfeebling => "Enfeebling Magic",
            Self::Elemental => "Elemental Magic",
            Self::Dark => "Dark Magic",
            Self::Ninjutsu => "Ninjutsu",
            Self::Singing => "Singing",
            Self::Blue => "Blue Magic",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Divine => "divine",
            Self::Healing => "healing",
            Self::Enhancing => "enhancing",
            Self::Enfeebling => "enfeebling",
            Self::Elemental => "elemental",
            Self::Dark => "dark",
            Self::Ninjutsu => "ninjutsu",
            Self::Singing => "singing",
            Self::Blue => "blue",
        }
    }
    /// The skill of the spell with this retail id.
    pub fn of(spell: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|s| {
            table().spells[s.index()]
                .iter()
                .any(|(a, b)| (*a..=*b).contains(&spell))
        })
    }
}

struct Table {
    /// Each skill's grade per job, Warrior first.
    grades: [[Option<&'static str>; crate::jobs::ROSTER_COUNT]; COUNT],
    /// Each skill's spell ids, as inclusive ranges.
    spells: [Vec<(u16, u16)>; COUNT],
}

fn parse(source: &'static str) -> Result<Table, String> {
    let mut grades = [None; COUNT];
    let mut spells: [Option<Vec<(u16, u16)>>; COUNT] = Default::default();
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("Invalid magic skill row: {line}");
        let f: Vec<&'static str> = line.split('\t').collect();
        let skill = Skill::ALL
            .iter()
            .position(|s| f.get(1) == Some(&s.key()))
            .ok_or_else(bad)?;
        match f[0] {
            "rank" if f.len() == 2 + crate::jobs::ROSTER_COUNT && grades[skill].is_none() => {
                let mut row = [None; crate::jobs::ROSTER_COUNT];
                for (slot, grade) in row.iter_mut().zip(&f[2..]) {
                    if *grade != "--" {
                        if grade_cap(grade, 1) == 0 {
                            return Err(bad());
                        }
                        *slot = Some(*grade);
                    }
                }
                grades[skill] = Some(row);
            }
            "spells" if f.len() == 3 && spells[skill].is_none() => {
                let mut ranges = Vec::new();
                let mut last = 0;
                for part in f[2].split(',') {
                    let (a, b) = part.split_once('-').unwrap_or((part, part));
                    let (a, b) = (
                        a.parse::<u16>().map_err(|_| bad())?,
                        b.parse::<u16>().map_err(|_| bad())?,
                    );
                    if a <= last || b < a {
                        return Err(bad());
                    }
                    last = b;
                    ranges.push((a, b));
                }
                spells[skill] = Some(ranges);
            }
            _ => return Err(bad()),
        }
    }
    if grades.iter().any(Option::is_none) || spells.iter().any(Option::is_none) {
        return Err("Missing magic skill rows".into());
    }
    Ok(Table {
        grades: grades.map(Option::unwrap),
        spells: spells.map(Option::unwrap),
    })
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/magic-skills.tsv"))
}

fn grade_cap(grade: &str, level: u8) -> u16 {
    match crate::melee_skills::grade_cap(grade, level) {
        0 => crate::defensive_skills::grade_cap(grade, level),
        cap => cap,
    }
}

/// The most `job` can have of `skill` at `level` (0: it has none).
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    Job::ROSTER
        .iter()
        .position(|j| *j == job)
        .and_then(|j| table().grades[skill.index()][j])
        .map_or(0, |grade| grade_cap(grade, level))
}

/// The jobs in play and their levels: the main job, then the support job.
pub(crate) fn jobs(career: Career) -> impl Iterator<Item = (Job, u8)> {
    let support = crate::job_content::rules_for(career)
        .ok()
        .and_then(|rules| career.support_level_for_selected(rules).ok())
        .flatten();
    career
        .main()
        .map(|job| (job, crate::melee_skills::career_level(career)))
        .into_iter()
        .chain(support)
}

/// The cap of the jobs in play: the higher of the main and support job's.
pub fn active_cap(career: Career, skill: Skill) -> u16 {
    jobs(career)
        .map(|(job, level)| cap(job, level, skill))
        .max()
        .unwrap_or(0)
}

/// What a character from before magic skills starts with, in tenths.
fn start(career: Career, skill: Skill) -> u16 {
    earned(career, skill) * 10 / 100 * START_PERCENT
        + earned(career, skill) * 10 % 100 * START_PERCENT / 100
}

/// The highest cap a character's job levels give.
fn earned(career: Career, skill: Skill) -> u16 {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return 0;
    };
    Job::ROSTER
        .into_iter()
        .filter_map(|job| Some((job, career.progress(job, rules).ok()?.level)))
        .filter(|(_, level)| *level > 1)
        .map(|(job, level)| cap(job, level, skill))
        .max()
        .unwrap_or(0)
}

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(b"magic-skills-v1:tenths:divine,healing,enhancing,enfeebling,elemental,dark,ninjutsu,singing,blue")
}

/// A character's magic skills, in tenths. The default is a character that
/// has not finished a cast since magic skills exist: its skills read as
/// [`start`] until the first cast writes them down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The skill-ups' own random stream (0: not started).
    rng: u64,
    values: [u16; COUNT],
}

impl State {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The skill in tenths.
    pub fn raw(self, career: Career, skill: Skill) -> u16 {
        if self.rng == 0 {
            start(career, skill)
        } else {
            self.values[skill.index()]
        }
    }
    /// The skill the jobs in play can use.
    pub fn effective(self, career: Career, skill: Skill) -> u16 {
        (self.raw(career, skill) / 10).min(active_cap(career, skill))
    }
    /// What a shortfall below the cap adds to a spell's chance to land
    /// unresisted: 0 at the cap, else negative.
    pub fn penalty(self, career: Career, skill: Skill) -> i16 {
        let missing = active_cap(career, skill) - self.effective(career, skill);
        -(missing.div_ceil(3).min(MOST_PENALTY as u16) as i16)
    }
    fn random(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 32) as u32
    }
    /// A finished cast of `skill` against a foe of level `target` (the
    /// caster's own level for a friendly spell): the gain in tenths.
    pub fn train(
        &mut self,
        career: Career,
        skill: Skill,
        target: u8,
        rate: crate::melee_skills::State,
    ) -> u16 {
        let own = active_cap(career, skill);
        if own == 0 {
            return 0;
        }
        if self.rng == 0 {
            self.values = Skill::ALL.map(|s| start(career, s));
            self.rng = 0x9e6d_4b1f_38c7_a205;
        }
        // A foe far below the caster teaches only what its level allows.
        let worth = jobs(career)
            .map(|(job, level)| cap(job, target.min(level), skill))
            .max()
            .unwrap_or(0);
        let most = own.min(worth) * 10;
        let before = self.values[skill.index()];
        if before >= most || self.random() % 100 >= u32::from(rate.skill_up_chance()) {
            return 0;
        }
        let gain = rate.skill_up_gain((self.random() % 5 + 1) as u16);
        self.values[skill.index()] = most.min(before + gain);
        self.values[skill.index()] - before
    }
    /// A character with no magic skill at all.
    #[cfg(test)]
    pub(crate) fn untrained() -> Self {
        Self {
            rng: 1,
            values: [0; COUNT],
        }
    }
    /// A record of the first build with magic skills, which gave a character
    /// its full caps and so nothing to train: a skill still at them goes to
    /// today's start. One below its cap was trained and stays.
    pub fn regrade(mut self, career: Career) -> Self {
        for skill in Skill::ALL {
            let full = earned(career, skill) * 10;
            let value = &mut self.values[skill.index()];
            if full > 0 && *value >= full {
                *value = start(career, skill);
            }
        }
        self
    }
    pub fn validate(self) -> Result<(), String> {
        let most = |s: Skill| {
            Job::ROSTER
                .into_iter()
                .map(|j| cap(j, 99, s))
                .max()
                .unwrap_or(0)
                * 10
        };
        if self.rng == 0 && self.values != [0; COUNT]
            || Skill::ALL
                .into_iter()
                .any(|s| self.values[s.index()] > most(s))
        {
            return Err("Invalid magic skills".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12..20].copy_from_slice(&self.rng.to_le_bytes());
        for (i, v) in self.values.iter().enumerate() {
            b[20 + i * 2..22 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid magic skill record extent")?;
        if &b[..4] != MAGIC
            || b[4..12] != identity().to_le_bytes()
            || b[RECORD_SIZE - 2..] != [0; 2]
        {
            return Err("Invalid magic skill record rules/header".into());
        }
        let state = Self {
            rng: u64::from_le_bytes(b[12..20].try_into().unwrap()),
            values: std::array::from_fn(|i| u16::from_le_bytes([b[20 + i * 2], b[21 + i * 2]])),
        };
        state.validate()?;
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn career(job: Job, level: u8) -> Career {
        let nation = crate::campaign::Campaign::SanDoria;
        let mut c = Career::start_campaign_encounters(job, nation).unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        while crate::melee_skills::career_level(c) < level {
            assert!(c.award(200, rules).unwrap() > 0, "level limit");
        }
        c
    }

    #[test]
    fn spells_and_grades_follow_the_table() {
        assert_eq!(Skill::of(144), Some(Skill::Elemental), "Fire");
        assert_eq!(Skill::of(1), Some(Skill::Healing), "Cure");
        assert_eq!(Skill::of(56), Some(Skill::Enfeebling), "Slow");
        assert_eq!(Skill::of(230), Some(Skill::Dark), "Bio");
        assert_eq!(Skill::of(338), Some(Skill::Ninjutsu), "Utsusemi: Ichi");
        assert_eq!(Skill::of(0), None);
        assert_eq!(cap(Job::BlackMage, 1, Skill::Elemental), 6);
        assert!(
            cap(Job::BlackMage, 75, Skill::Elemental) > cap(Job::RedMage, 75, Skill::Elemental)
        );
        assert_eq!(cap(Job::Warrior, 75, Skill::Elemental), 0);
        assert!(cap(Job::Scholar, 75, Skill::Healing) > 0);
    }

    #[test]
    fn a_new_mage_learns_by_casting_up_to_the_cap() {
        let c = career(Job::BlackMage, 1);
        let rate = crate::melee_skills::State::default();
        let mut s = State::default();
        assert_eq!(s.raw(c, Skill::Elemental), 0);
        let mut casts = 0;
        while s.raw(c, Skill::Elemental) < 60 {
            s.train(c, Skill::Elemental, 1, rate);
            casts += 1;
            assert!(casts < 500, "never reached the cap");
        }
        assert!(casts > 5);
        assert_eq!(s.train(c, Skill::Elemental, 1, rate), 0, "at the cap");
        assert_eq!(s.penalty(c, Skill::Elemental), 0);
        // A job without the skill learns nothing.
        assert_eq!(s.train(c, Skill::Blue, 1, rate), 0);
    }

    #[test]
    fn an_older_character_starts_below_its_caps_and_trains_up_to_them() {
        let c = career(Job::BlackMage, 5);
        let mut s = State::default();
        let cap = active_cap(c, Skill::Elemental);
        assert_eq!(s.raw(c, Skill::Elemental), cap * 8);
        assert!(s.penalty(c, Skill::Elemental) < 0);
        let rate = crate::melee_skills::State::default();
        assert!((0..50).any(|_| s.train(c, Skill::Elemental, 5, rate) > 0));
        for _ in 0..500 {
            s.train(c, Skill::Elemental, 5, rate);
        }
        assert_eq!(s.raw(c, Skill::Elemental), cap * 10);
        assert_eq!(s.penalty(c, Skill::Elemental), 0);
        // The first build's capped records get the same room; a skill below
        // its cap keeps what it has.
        let mut old = s;
        old.values[Skill::Dark.index()] = 1;
        let new = old.regrade(c);
        assert_eq!(new.raw(c, Skill::Elemental), cap * 8);
        assert_eq!(new.raw(c, Skill::Dark), 1);
        assert_eq!(new.regrade(c), new);
        let c = career(Job::BlackMage, 15);
        assert!(s.penalty(c, Skill::Elemental) < 0, "{s:?}");
        assert!(s.penalty(c, Skill::Elemental) >= -MOST_PENALTY);
        // A foe at the old level has nothing left to teach.
        for _ in 0..50 {
            assert_eq!(s.train(c, Skill::Elemental, 5, rate), 0);
        }
        assert!((0..50).any(|_| s.train(c, Skill::Elemental, 15, rate) > 0));
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let c = career(Job::RedMage, 10);
        let mut s = State::default();
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.train(
            c,
            Skill::Enfeebling,
            10,
            crate::melee_skills::State::default(),
        );
        assert!(!s.is_default());
        let b = s.encode();
        assert_eq!(State::decode(&b).unwrap(), s);
        for i in 0..12 {
            let mut bad = b;
            bad[i] ^= 1;
            assert!(State::decode(&bad).is_err());
        }
        let mut bad = b;
        bad[20..22].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode(&bad).is_err());
    }
}
