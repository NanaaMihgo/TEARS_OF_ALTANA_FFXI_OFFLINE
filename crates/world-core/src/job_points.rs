//! re799: retail job points and gifts — capacity points, LandSandBoat's 220
//! job point types for the 22 jobs and its 1,455 gifts
//! (`content/lsb/job-points.tsv`, GPL-3.0-or-later data).
//!
//! The rules are re-expressed from LandSandBoat's behaviour (reference only):
//! - **Capacity points.** A won fight pays capacity points to a main job at
//!   level 99 that holds the Job Breaker key item. The base is the cubic of
//!   the level difference to 99 (`0.0089 d³ + 0.0533 d² + 3.7439 d + 89.7`),
//!   raised by the Capacity Point Bonus gifts (whole percents), then by the
//!   Settings experience rate. Every 30,000 capacity points is a job point;
//!   a job holds at most 500, and at 500 the capacity points stop at 29,999.
//!   LandSandBoat pays only for creatures above 99 (its i-level monsters);
//!   the engine has none before phase 8, so a creature fighting at 99 pays
//!   the curve's level-difference-0 value (authored stand-in, provenance).
//!   Capacity chains (100+ creatures) are not modelled.
//! - **Types.** Ten per job (type id `0x20 * job + index`, the client's
//!   menu order); a type has 20 ranks and the next rank costs its own number
//!   of job points (1, 2 ... 20: 210 for a type, 2,100 for a job). Ranks are
//!   never lowered. Any job's points may be spent; a type's effect counts
//!   only for that job as main job at level 99 (its value per rank times the
//!   rank).
//! - **Gifts.** A job's gifts unlock by the job points spent on that job
//!   (cumulative: every gift at or below the spent total counts) and apply
//!   to it as main job at level 99.
//!
//! The ledger is per-job progress, saved as the JPT1 extent (save160 /
//! journal142). It rides beside the retail merit ledger in `merits::Book`.
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/job-points.tsv");
/// Jobs with job points (all 22).
pub const JOBS: usize = 22;
/// Types per job.
pub const PER_JOB: usize = 10;
pub const TYPES: usize = JOBS * PER_JOB;
/// LandSandBoat's gift rows.
pub const GIFTS: usize = 1_455;
/// The main level job points and gifts need.
pub const LEVEL: u8 = 99;
/// JPT1: magic, per job capacity points, job points and the ten ranks, and a
/// fingerprint keyed to the table.
pub const RECORD_SIZE: usize = 4 + JOBS * (2 + 2 + PER_JOB) + 8;
const MAGIC: &[u8; 4] = b"JPT1";

/// Modifier ids (LandSandBoat `xi.mod`) the engine consumes from gifts.
pub mod modifier {
    pub const DEFENSE: u16 = 1;
    pub const ATTACK: u16 = 23;
    pub const RANGED_ATTACK: u16 = 24;
    pub const ACCURACY: u16 = 25;
    pub const RANGED_ACCURACY: u16 = 26;
    pub const MAGIC_ATTACK: u16 = 28;
    pub const MAGIC_DEFENSE: u16 = 29;
    pub const MAGIC_ACCURACY: u16 = 30;
    pub const EVASION: u16 = 68;
    pub const CRITICAL_HIT_RATE: u16 = 165;
    pub const DOUBLE_ATTACK: u16 = 288;
    pub const CAPACITY_BONUS: u16 = 915;
    pub const STORE_TP: u16 = 73;
    pub const GUARD: u16 = 107;
    pub const ENHANCING: u16 = 113;
    pub const SINGING: u16 = 119;
    pub const STRING: u16 = 120;
    pub const WIND: u16 = 121;
    pub const FAST_CAST: u16 = 170;
    pub const SKILLCHAIN_BONUS: u16 = 174;
    pub const SUBTLE_BLOW: u16 = 289;
    pub const COUNTER: u16 = 291;
    pub const TRIPLE_ATTACK: u16 = 302;
    pub const RECYCLE: u16 = 305;
    pub const ZANSHIN: u16 = 306;
    pub const MAGIC_DAMAGE: u16 = 311;
    /// A magic burst's damage, in 100.
    pub const MAGIC_BURST: u16 = 274;
    pub const CURE_POTENCY: u16 = 374;
    pub const SHIELD_MASTERY_TP: u16 = 485;
    pub const CURE_CAST_TIME: u16 = 519;
    pub const ELEMENTAL_CELERITY: u16 = 901;
    pub const PET_ATTACK_DEFENSE: u16 = 990;
    pub const PET_ACCURACY_EVASION: u16 = 991;
    /// Every gift modifier with an engine consumer.
    pub const APPLIED: [u16; 33] = [
        DEFENSE,
        ATTACK,
        RANGED_ATTACK,
        ACCURACY,
        RANGED_ACCURACY,
        MAGIC_ATTACK,
        MAGIC_DEFENSE,
        MAGIC_ACCURACY,
        EVASION,
        CRITICAL_HIT_RATE,
        DOUBLE_ATTACK,
        CAPACITY_BONUS,
        STORE_TP,
        GUARD,
        ENHANCING,
        SINGING,
        STRING,
        WIND,
        FAST_CAST,
        SKILLCHAIN_BONUS,
        SUBTLE_BLOW,
        COUNTER,
        TRIPLE_ATTACK,
        RECYCLE,
        ZANSHIN,
        MAGIC_DAMAGE,
        MAGIC_BURST,
        CURE_POTENCY,
        SHIELD_MASTERY_TP,
        CURE_CAST_TIME,
        ELEMENTAL_CELERITY,
        PET_ATTACK_DEFENSE,
        PET_ACCURACY_EVASION,
    ];
}

/// One job point type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub id: u16,
    pub job: Job,
    pub index: u8,
    /// LandSandBoat's name (`None`: a type the client lists that
    /// LandSandBoat's table lacks; raisable, without effect).
    pub key: Option<String>,
    /// Value per rank.
    pub value: Option<u16>,
}
impl Category {
    /// The owned job point text row of the type's name (help at `+ 1`).
    pub fn text_row(&self) -> usize {
        2 * usize::from(self.id)
    }
    pub fn fallback_name(&self) -> String {
        self.key.as_deref().map_or_else(
            || format!("{} type {}", self.job.label(), self.index + 1),
            |k| {
                k.split('_')
                    .map(|w| {
                        let mut c = w.chars();
                        c.next().map_or_else(String::new, |f| {
                            f.to_ascii_uppercase().to_string() + c.as_str()
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        )
    }
}

/// One gift row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gift {
    pub job: Job,
    /// Job points spent on the job that unlock it.
    pub spent: u16,
    pub modifier: u16,
    pub modifier_name: String,
    pub value: i16,
    /// LandSandBoat's description (without its job prefix).
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    /// `TYPES` rows, job-major in type-id order.
    pub categories: Vec<Category>,
    /// Ordered by job, then spent.
    pub gifts: Vec<Gift>,
    pub capacity_per_point: u32,
    pub stock: u16,
    pub ranks: u8,
}

const JOB_TOKENS: [&str; JOBS] = [
    "war", "mnk", "whm", "blm", "rdm", "thf", "pld", "drk", "bst", "brd", "rng", "sam", "nin",
    "drg", "smn", "blu", "cor", "pup", "dnc", "sch", "geo", "run",
];
fn job_token(t: &str) -> Result<Job, String> {
    let i = JOB_TOKENS
        .iter()
        .position(|j| *j == t)
        .ok_or_else(|| format!("Unknown job point job {t}"))?;
    Job::decode(i as u8 + 1).map_err(|e| e.to_string())
}
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse()
        .map_err(|_| format!("Invalid job point number {s}"))
}

fn parse(text: &str) -> Result<Catalog, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_LSB_JOB_POINTS 1") {
        return Err("Unknown job point table".into());
    }
    let (mut capacity, mut stock, mut ranks) = (None, None, None);
    let mut categories = Vec::new();
    let mut gifts: Vec<Gift> = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        match (f[0], f.len()) {
            ("capacity", 2) => capacity = Some(number(f[1])?),
            ("stock", 2) => stock = Some(number(f[1])?),
            ("ranks", 2) => ranks = Some(number(f[1])?),
            ("category", 6) => {
                let id: u16 = number(f[1])?;
                let job = job_token(f[2])?;
                let index: u8 = number(f[3])?;
                let n = categories.len();
                if usize::from(id) != 0x20 * (n / PER_JOB + 1) + n % PER_JOB
                    || job as usize != n / PER_JOB + 1
                    || usize::from(index) != n % PER_JOB
                {
                    return Err("Job point types out of order".into());
                }
                let key = (f[4] != "-").then(|| f[4].to_string());
                let value = if f[5] == "-" {
                    None
                } else {
                    Some(number(f[5])?)
                };
                if key.is_some() != value.is_some() {
                    return Err("Job point type without its value".into());
                }
                categories.push(Category {
                    id,
                    job,
                    index,
                    key,
                    value,
                });
            }
            ("gift", 7) => {
                let g = Gift {
                    job: job_token(f[1])?,
                    spent: number(f[2])?,
                    modifier: number(f[3])?,
                    modifier_name: f[4].to_string(),
                    value: number(f[5])?,
                    description: f[6].to_string(),
                };
                if gifts
                    .last()
                    .is_some_and(|p| (p.job as u8, p.spent) > (g.job as u8, g.spent))
                    || g.spent == 0
                    || g.spent > 2_100
                {
                    return Err("Job point gifts out of order".into());
                }
                gifts.push(g);
            }
            _ => return Err(format!("Invalid job point row {line}")),
        }
    }
    if categories.len() != TYPES || gifts.len() != GIFTS {
        return Err("Job point table is not LandSandBoat's 220 types and 1,455 gifts".into());
    }
    let catalog = Catalog {
        categories,
        gifts,
        capacity_per_point: capacity.ok_or("Job point table has no capacity")?,
        stock: stock.ok_or("Job point table has no stock")?,
        ranks: ranks.ok_or("Job point table has no ranks")?,
    };
    if (catalog.capacity_per_point, catalog.stock, catalog.ranks) != (30_000, 500, 20) {
        return Err("Job point constants are not LandSandBoat's".into());
    }
    Ok(catalog)
}

pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| parse(SOURCE).expect("validated LandSandBoat job point table"))
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}
pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}
fn slot(job: Job) -> usize {
    job as usize - 1
}
/// A job's ten types, in menu order.
pub fn categories(job: Job) -> &'static [Category] {
    let at = slot(job) * PER_JOB;
    &catalog().categories[at..at + PER_JOB]
}
pub fn category(job: Job, index: usize) -> &'static Category {
    &categories(job)[index]
}
/// The index of a job's type by its LandSandBoat key (the first one).
pub fn index_of(job: Job, key: &str) -> Option<usize> {
    categories(job)
        .iter()
        .position(|c| c.key.as_deref() == Some(key))
}
/// A job's gifts, ordered by job points spent.
pub fn gifts(job: Job) -> impl Iterator<Item = &'static Gift> {
    catalog().gifts.iter().filter(move |g| g.job == job)
}
/// The job points every rank up to `rank` cost together.
pub fn spent_for(rank: u8) -> u16 {
    u16::from(rank) * (u16::from(rank) + 1) / 2
}

/// The base capacity points of a fight at `foe_level` (LandSandBoat's
/// curve over the level difference to 99; nothing below 99, see the module
/// note on the level-99 stand-in).
pub fn base_capacity(foe_level: u8) -> u32 {
    if foe_level < LEVEL {
        return 0;
    }
    let d = f64::from(foe_level - LEVEL);
    let v = 0.0089 * d.powi(3) + 0.0533 * d.powi(2) + 3.7439 * d + 89.7;
    v.max(0.) as u32
}

fn main_level(c: Career) -> u8 {
    crate::melee_skills::career_level(c)
}

/// One job's progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobRecord {
    capacity: u16,
    points: u16,
    ranks: [u8; PER_JOB],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    jobs: [JobRecord; JOBS],
}

impl Ledger {
    /// Something to save (JPT1).
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn capacity(self, job: Job) -> u16 {
        self.jobs[slot(job)].capacity
    }
    pub fn points(self, job: Job) -> u16 {
        self.jobs[slot(job)].points
    }
    pub fn rank(self, job: Job, index: usize) -> u8 {
        self.jobs[slot(job)].ranks[index]
    }
    /// Job points spent on a job (the sum of its ranks' costs).
    pub fn spent(self, job: Job) -> u16 {
        self.jobs[slot(job)]
            .ranks
            .iter()
            .map(|r| spent_for(*r))
            .sum()
    }
    /// Add capacity points to a job; returns the job points gained.
    pub fn add_capacity(&mut self, job: Job, amount: u32) -> u16 {
        let c = catalog();
        let r = &mut self.jobs[slot(job)];
        let total = u32::from(r.capacity).saturating_add(amount);
        if total < c.capacity_per_point {
            r.capacity = total as u16;
            return 0;
        }
        if r.points >= c.stock {
            r.capacity = (c.capacity_per_point - 1) as u16;
            return 0;
        }
        let points = (u32::from(r.points) + total / c.capacity_per_point).min(u32::from(c.stock));
        let gained = points as u16 - r.points;
        r.points = points as u16;
        r.capacity = (total % c.capacity_per_point) as u16;
        gained
    }
    /// The next rank's cost, or `None` at rank 20.
    pub fn next_cost(self, job: Job, index: usize) -> Option<u16> {
        let rank = self.rank(job, index);
        (rank < catalog().ranks).then(|| u16::from(rank) + 1)
    }
    pub fn raise_blocker(self, job: Job, index: usize) -> Option<&'static str> {
        let Some(cost) = self.next_cost(job, index) else {
            return Some("This category is at its highest rank");
        };
        if self.points(job) < cost {
            return Some("Not enough job points");
        }
        None
    }
    /// One rank; returns the job points it cost.
    pub fn raise(&mut self, job: Job, index: usize) -> Result<u16, String> {
        if let Some(reason) = self.raise_blocker(job, index) {
            return Err(reason.into());
        }
        let cost = self.next_cost(job, index).unwrap();
        let r = &mut self.jobs[slot(job)];
        r.points -= cost;
        r.ranks[index] += 1;
        Ok(cost)
    }
    /// The job that counts for effects: the main job at level 99.
    fn counting(career: Career) -> Option<Job> {
        career.main().filter(|_| main_level(career) >= LEVEL)
    }
    /// A type's effect for this career: rank times value, for the main job
    /// at 99 only (LandSandBoat's GetJobPointValue).
    pub fn value(self, job: Job, index: usize, career: Career) -> u16 {
        if Self::counting(career) != Some(job) {
            return 0;
        }
        u16::from(self.rank(job, index)) * category(job, index).value.unwrap_or(0)
    }
    /// [`Self::value`] of the main job's type with this key.
    pub fn value_of(self, key: &str, career: Career) -> u16 {
        Self::counting(career)
            .and_then(|job| index_of(job, key).map(|i| self.value(job, i, career)))
            .unwrap_or(0)
    }
    /// The gifts a job has unlocked (spent at or above their threshold).
    pub fn unlocked(self, job: Job) -> usize {
        let spent = self.spent(job);
        gifts(job).filter(|g| g.spent <= spent).count()
    }
    /// The sum of a modifier over the main job's unlocked gifts, at 99.
    pub fn gift(self, modifier: u16, career: Career) -> i32 {
        let Some(job) = Self::counting(career) else {
            return 0;
        };
        let spent = self.spent(job);
        gifts(job)
            .filter(|g| g.spent <= spent && g.modifier == modifier)
            .map(|g| i32::from(g.value))
            .sum()
    }
    /// [`Self::gift`] clamped to a non-negative `u16`.
    pub fn gift_bonus(self, modifier: u16, career: Career) -> u16 {
        self.gift(modifier, career).clamp(0, i32::from(u16::MAX)) as u16
    }
    /// The capacity points a fight at `foe_level` pays this career (before
    /// the Settings rate): the base curve and the Capacity Point Bonus gifts.
    pub fn fight_capacity(self, foe_level: u8, career: Career) -> u32 {
        let base = base_capacity(foe_level);
        let bonus = self.gift(modifier::CAPACITY_BONUS, career).max(0) as u32;
        base * (100 + bonus) / 100
    }
    pub fn validate(self) -> Result<(), String> {
        let c = catalog();
        if self.jobs.iter().any(|r| {
            u32::from(r.capacity) >= c.capacity_per_point
                || r.points > c.stock
                || r.ranks.iter().any(|k| *k > c.ranks)
        }) {
            return Err("Invalid job point record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        for (j, r) in self.jobs.iter().enumerate() {
            let at = 4 + j * (4 + PER_JOB);
            b[at..at + 2].copy_from_slice(&r.capacity.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&r.points.to_le_bytes());
            b[at + 4..at + 4 + PER_JOB].copy_from_slice(&r.ranks);
        }
        let end = RECORD_SIZE - 8;
        let sum = crate::area::fingerprint(&b[..end]) ^ identity();
        b[end..].copy_from_slice(&sum.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE || &b[..4] != MAGIC {
            return Err("Unknown job point extent; preserve save".into());
        }
        let end = RECORD_SIZE - 8;
        let sum = crate::area::fingerprint(&b[..end]) ^ identity();
        if b[end..] != sum.to_le_bytes() {
            return Err("Job point record checksum or table changed; preserve save".into());
        }
        let mut ledger = Self::default();
        for (j, r) in ledger.jobs.iter_mut().enumerate() {
            let at = 4 + j * (4 + PER_JOB);
            r.capacity = u16::from_le_bytes([b[at], b[at + 1]]);
            r.points = u16::from_le_bytes([b[at + 2], b[at + 3]]);
            r.ranks.copy_from_slice(&b[at + 4..at + 4 + PER_JOB]);
        }
        ledger.validate()?;
        if !ledger.used() {
            return Err("Noncanonical empty job point record; preserve save".into());
        }
        Ok(ledger)
    }
}

/// A job point menu command (request extension page 1, opcode 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Raise one type of one job by a rank.
    Raise { job: Job, index: u8 },
}
impl Intent {
    pub fn encode(self) -> [u8; 3] {
        match self {
            Self::Raise { job, index } => [0, job as u8, index],
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        match b {
            [0, job, index, ..] if usize::from(*index) < PER_JOB => Ok(Self::Raise {
                job: Job::decode(*job).map_err(|_| "Unknown job point intent".to_string())?,
                index: *index,
            }),
            _ => Err("Unknown job point intent".into()),
        }
    }
}

/// Why the job point menu cannot raise this type now.
pub fn raise_blocker(
    ledger: Ledger,
    keys: crate::key_items::KeyItems,
    job: Job,
    index: usize,
) -> Option<&'static str> {
    if !keys.has(crate::key_items::KeyItem::JobBreaker) {
        return Some("Job points need the Job Breaker (the Nomad Moogle, Ru'Lude Gardens)");
    }
    ledger.raise_blocker(job, index)
}

/// Whether this career earns capacity points: main job at 99 with the Job
/// Breaker.
pub fn earns_capacity(career: Career, keys: crate::key_items::KeyItems) -> bool {
    career.main().is_some()
        && main_level(career) >= LEVEL
        && keys.has(crate::key_items::KeyItem::JobBreaker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_landsandboats() {
        let c = catalog();
        assert_eq!(c.categories.len(), 220);
        assert_eq!(c.gifts.len(), 1_455);
        let war = categories(Job::Warrior);
        assert_eq!(war[0].key.as_deref(), Some("mighty_strikes_effect"));
        assert_eq!(
            (war[0].id, war[0].value, war[0].text_row()),
            (0x20, Some(2), 64)
        );
        assert_eq!(war[1].key.as_deref(), Some("berserk_effect"));
        let run = categories(Job::RuneFencer);
        assert_eq!(run[9].id, 0x2C9);
        // Three DRK types the client lists are not in LandSandBoat's table.
        let drk = categories(Job::DarkKnight);
        assert_eq!(drk.iter().filter(|c| c.key.is_none()).count(), 3);
        assert_eq!(c.categories.iter().filter(|c| c.key.is_some()).count(), 217);
        let first = gifts(Job::Warrior).next().unwrap();
        assert_eq!(
            (first.spent, first.modifier, first.value),
            (5, modifier::DEFENSE, 10)
        );
        assert_eq!(gifts(Job::Warrior).count(), 69);
        assert_eq!(spent_for(20), 210);
        assert_eq!(base_capacity(98), 0);
        assert_eq!(base_capacity(99), 89);
        assert_eq!(base_capacity(100), 93);
        assert_eq!(base_capacity(119), 257);
    }

    #[test]
    fn capacity_points_become_job_points_up_to_the_stock() {
        let mut l = Ledger::default();
        assert_eq!(l.add_capacity(Job::Warrior, 29_999), 0);
        assert_eq!(l.add_capacity(Job::Warrior, 1), 1);
        assert_eq!((l.points(Job::Warrior), l.capacity(Job::Warrior)), (1, 0));
        assert_eq!(l.add_capacity(Job::Warrior, 75_000), 2);
        assert_eq!(l.capacity(Job::Warrior), 15_000);
        assert_eq!(l.points(Job::Monk), 0, "per job");
        assert_eq!(l.add_capacity(Job::Warrior, 1_000_000_000), 497);
        assert_eq!(l.points(Job::Warrior), 500);
        assert_eq!(l.add_capacity(Job::Warrior, 40_000), 0);
        assert_eq!(l.capacity(Job::Warrior), 29_999);
        assert_eq!(Ledger::decode(&l.encode()).unwrap(), l);
    }

    #[test]
    fn ranks_cost_their_number_and_gifts_follow_the_spent_total() {
        let mut l = Ledger::default();
        l.add_capacity(Job::Warrior, 30_000 * 6);
        assert_eq!(l.raise(Job::Warrior, 1).unwrap(), 1);
        assert_eq!(l.raise(Job::Warrior, 1).unwrap(), 2);
        assert_eq!(l.raise(Job::Warrior, 1).unwrap(), 3);
        assert_eq!(
            l.raise_blocker(Job::Warrior, 1),
            Some("Not enough job points")
        );
        assert_eq!((l.points(Job::Warrior), l.spent(Job::Warrior)), (0, 6));
        assert_eq!(l.unlocked(Job::Warrior), 2);
        let c = Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        // Below 99 nothing counts.
        assert_eq!(l.gift(modifier::DEFENSE, c), 0);
        assert_eq!(l.value_of("berserk_effect", c), 0);
        let mut full = Ledger::default();
        for _ in 0..5 {
            full.add_capacity(Job::Warrior, 30_000 * 500);
            for i in 0..PER_JOB {
                while full.raise(Job::Warrior, i).is_ok() {}
            }
        }
        assert_eq!(full.spent(Job::Warrior), 2_100);
        assert_eq!(
            full.raise_blocker(Job::Warrior, 0),
            Some("This category is at its highest rank")
        );
        assert_eq!(full.unlocked(Job::Warrior), 69);
        assert_eq!(Ledger::decode(&full.encode()).unwrap(), full);
    }

    #[test]
    fn a_changed_record_is_refused() {
        let mut l = Ledger::default();
        l.add_capacity(Job::Geomancer, 12_345);
        let b = l.encode();
        assert_eq!(&b[..4], b"JPT1");
        let mut bad = b;
        bad[4] ^= 1;
        assert!(Ledger::decode(&bad).is_err());
        assert!(Ledger::decode(&Ledger::default().encode()).is_err());
        let i = Intent::Raise {
            job: Job::RuneFencer,
            index: 9,
        };
        assert_eq!(Intent::decode(&i.encode()).unwrap(), i);
        assert!(Intent::decode(&[0, 22, 10]).is_err());
        assert!(Intent::decode(&[0, 23, 0]).is_err());
        assert!(Intent::decode(&[1, 1, 0]).is_err());
    }
}
