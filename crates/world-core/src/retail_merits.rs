//! re794: retail merits — limit points, merit points and LandSandBoat's 274
//! merits in 50 categories (`content/lsb/merits.tsv`, GPL-3.0-or-later data).
//!
//! The rules are re-expressed from LandSandBoat's behaviour (reference only):
//! - **Limit points.** EXP becomes limit points when the main job is 75 or
//!   above and either limit mode is on, or the job sits at its level limit
//!   with its EXP already banked to one short of the next level. Every 10,000
//!   limit points is a merit point; at the stock limit the limit points stop
//!   at 9,999. Limit mode can be switched on only at main level 75+ with the
//!   Nomad Moogle's Limit Breaker key item.
//! - **Stock.** 30 merit points, plus one per upgrade of Maximum Merit
//!   Points (whose own cost table is 1, 3, 5 ... 51 for 45 upgrades).
//! - **Upgrades.** A merit's upgrade count is its cost table's length; the
//!   next upgrade costs that table's entry at the current count. A category
//!   holds at most its `max upgrades`. Lowering a merit returns no points.
//!   A merit's spell or weapon skill is learned with its first upgrade.
//! - **Value.** General categories (HP/MP, attributes, skills, others) count
//!   for every job; the rest only for their jobs at main level 75+. The
//!   upgrades that count are capped by main level (10 at 75, 15 at 80+),
//!   except Maximum Merit Points; weapon-skill merits count from 96. The
//!   value is the counted upgrades times the merit's per-upgrade value.
//!
//! The ledger is character-wide progress, saved as the RMT1 extent
//! (save157 / journal139). `active` is not saved: the host sets it when a
//! character is created or loaded on this build (`authority::retail_merit_actions`).
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/merits.tsv");
/// LandSandBoat's merit count (`data/merits.yaml`).
pub const COUNT: usize = 274;
/// LandSandBoat's category count.
pub const CATEGORIES: usize = 50;
/// Limit points per merit point (LandSandBoat `MAX_LIMIT_POINTS`).
pub const LIMIT_PER_POINT: u32 = 10_000;
/// The main level limit mode and job merits need.
pub const LEVEL: u8 = 75;
/// Weapon-skill merits count from this main level.
pub const WEAPON_SKILL_LEVEL: u8 = 96;
/// RMT1: magic, flags, limit points, merit points, refunded points still owed,
/// the 274 upgrade counts and a fingerprint.
pub const RECORD_SIZE: usize = 4 + 1 + 2 + 1 + 2 + COUNT + 8;
const RANKS_AT: usize = 10;
const MAGIC: &[u8; 4] = b"RMT1";
/// The general categories end at Others (id 0x140); weapon skills are 0x680.
const OTHERS: u16 = 0x0140;
const WEAPON_SKILLS: u16 = 0x0680;
const GROUP_TWO: u16 = 0x0800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub key: String,
    pub id: u16,
    /// The most upgrades the category holds.
    pub max: u16,
    /// Job bits (1 << (job - 1)); 0 = every job.
    pub jobs: u32,
}
impl Category {
    /// HP/MP, attributes, combat and magic skills, others.
    pub fn general(&self) -> bool {
        self.id <= OTHERS
    }
    pub fn weapon_skills(&self) -> bool {
        self.id == WEAPON_SKILLS
    }
    /// 1 or 2 for a job's groups, 0 otherwise.
    pub fn group(&self) -> u8 {
        if self.general() || self.weapon_skills() {
            0
        } else if self.id >= GROUP_TWO {
            2
        } else {
            1
        }
    }
    /// The owned menu text row of the category's name (slot 55686); a job's
    /// group 2 shares its group 1 row.
    pub fn text_row(&self) -> usize {
        let base = if self.id >= GROUP_TWO {
            // Group 2 ids run 0x800 + 0x40 * (job - 1); group 1 0x180 + 0x40 * (job - 1).
            self.id - GROUP_TWO + 0x180
        } else {
            self.id
        };
        2 + 2 * usize::from(base / 0x40 - 1)
    }
    /// The engine job of a job category.
    pub fn job(&self) -> Option<Job> {
        if self.jobs.count_ones() != 1 {
            return None;
        }
        job_of(self.jobs.trailing_zeros() as u8 + 1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merit {
    pub key: String,
    pub id: u16,
    pub category: usize,
    pub value: u16,
    pub costs: Vec<u8>,
    /// Job bits; 0 = every job.
    pub jobs: u32,
    /// Retail skill ids the merit raises.
    pub skills: Vec<u8>,
    pub weapon_skill: Option<String>,
}
impl Merit {
    pub fn upgrades(&self) -> u8 {
        self.costs.len() as u8
    }
    /// The owned menu text rows (slot 55686): name, then help.
    pub fn text_row(&self) -> usize {
        usize::from(self.id)
    }
    /// A readable name from the key ("warriors_charge" -> "Warriors Charge"),
    /// used when the owned menu text is not baked.
    pub fn fallback_name(&self) -> String {
        self.key
            .split('_')
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn for_job(&self, job: Job) -> bool {
        self.jobs == 0 || self.jobs & job_bit(job) != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub merits: Vec<Merit>,
    /// Upgrades that count, by main level 0..=99.
    pub level_caps: [u8; 100],
    pub stock: u8,
}

pub fn job_bit(job: Job) -> u32 {
    1 << (job as u8 - 1)
}
fn job_of(id: u8) -> Option<Job> {
    crate::jobs::Job::decode(id).ok()
}
fn job_token(t: &str) -> Result<u32, String> {
    const JOBS: [&str; 22] = [
        "war", "mnk", "whm", "blm", "rdm", "thf", "pld", "drk", "bst", "brd", "rng", "sam", "nin",
        "drg", "smn", "blu", "cor", "pup", "dnc", "sch", "geo", "run",
    ];
    JOBS.iter()
        .position(|j| *j == t)
        .map(|i| 1 << i)
        .ok_or_else(|| format!("Unknown merit job {t}"))
}
fn jobs(field: &str) -> Result<u32, String> {
    if field == "-" {
        return Ok(0);
    }
    field.split(',').try_fold(0, |m, t| Ok(m | job_token(t)?))
}
/// Retail skill ids (LandSandBoat `xi.skill`).
pub fn skill_id(name: &str) -> Option<u8> {
    Some(match name {
        "hand_to_hand" => 1,
        "dagger" => 2,
        "sword" => 3,
        "great_sword" => 4,
        "axe" => 5,
        "great_axe" => 6,
        "scythe" => 7,
        "polearm" => 8,
        "katana" => 9,
        "great_katana" => 10,
        "club" => 11,
        "staff" => 12,
        "automaton_melee" => 22,
        "automaton_ranged" => 23,
        "automaton_magic" => 24,
        "archery" => 25,
        "marksmanship" => 26,
        "throwing" => 27,
        "guard" => 28,
        "evasion" => 29,
        "shield" => 30,
        "parry" => 31,
        "divine_magic" => 32,
        "healing_magic" => 33,
        "enhancing_magic" => 34,
        "enfeebling_magic" => 35,
        "elemental_magic" => 36,
        "dark_magic" => 37,
        "summoning_magic" => 38,
        "ninjutsu" => 39,
        "singing" => 40,
        "string_instrument" => 41,
        "wind_instrument" => 42,
        "blue_magic" => 43,
        "geomancy" => 44,
        "handbell" => 45,
        _ => return None,
    })
}

fn parse(text: &str) -> Result<Catalog, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next() != Some("FFXI_LSB_MERITS 1") {
        return Err("Unknown merit table".into());
    }
    let mut costs: Vec<(String, Vec<u8>)> = Vec::new();
    let mut caps: Vec<(u8, u8)> = Vec::new();
    let mut stock = None;
    let mut categories: Vec<Category> = Vec::new();
    let mut merits: Vec<Merit> = Vec::new();
    let num = |s: &str| -> Result<u16, String> {
        match s.strip_prefix("0x") {
            Some(h) => u16::from_str_radix(h, 16),
            None => s.parse(),
        }
        .map_err(|_| format!("Bad merit number {s}"))
    };
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        match (f[0], f.len()) {
            ("costs", 3) => {
                let v = f[2]
                    .split(',')
                    .map(|c| c.parse::<u8>().map_err(|_| "Bad merit cost".to_string()))
                    .collect::<Result<Vec<_>, _>>()?;
                if v.is_empty() || costs.iter().any(|(k, _)| k == f[1]) {
                    return Err("Bad merit cost table".into());
                }
                costs.push((f[1].into(), v));
            }
            ("levelcap", 3) => caps.push((num(f[1])? as u8, num(f[2])? as u8)),
            ("stock", 2) => stock = Some(num(f[1])? as u8),
            ("category", 5) => {
                let id = num(f[2])?;
                if id % 0x40 != 0 || categories.iter().any(|c| c.id == id || c.key == f[1]) {
                    return Err("Bad merit category".into());
                }
                categories.push(Category {
                    key: f[1].into(),
                    id,
                    max: num(f[3])?,
                    jobs: jobs(f[4])?,
                })
            }
            ("merit", 9) => {
                let id = num(f[2])?;
                let category = categories
                    .iter()
                    .position(|c| c.key == f[3])
                    .ok_or("Merit names an unknown category")?;
                let c = &categories[category];
                if id - id % 0x40 != c.id || id % 2 != 0 || merits.iter().any(|m| m.id == id) {
                    return Err(format!("Bad merit id {id:#06x}"));
                }
                let table = costs
                    .iter()
                    .find(|(k, _)| k == f[5])
                    .ok_or("Merit names an unknown cost table")?;
                let own = jobs(f[6])?;
                merits.push(Merit {
                    key: f[1].into(),
                    id,
                    category,
                    value: num(f[4])?,
                    costs: table.1.clone(),
                    // A merit's own jobs win, then its category's, then every job.
                    jobs: if own != 0 { own } else { c.jobs },
                    skills: if f[7] == "-" {
                        Vec::new()
                    } else {
                        f[7].split(',')
                            .map(|s| skill_id(s).ok_or(format!("Unknown merit skill {s}")))
                            .collect::<Result<Vec<_>, _>>()?
                    },
                    weapon_skill: (f[8] != "-").then(|| f[8].to_string()),
                });
            }
            _ => return Err(format!("Malformed merit row: {line}")),
        }
    }
    if caps.first().map(|c| c.0) != Some(0) || caps.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err("Merit level caps out of order".into());
    }
    let mut level_caps = [0; 100];
    for (i, (level, cap)) in caps.iter().enumerate() {
        let next = caps.get(i + 1).map_or(100, |c| usize::from(c.0));
        for slot in level_caps.iter_mut().take(next).skip(usize::from(*level)) {
            *slot = *cap;
        }
    }
    if merits.len() != COUNT || categories.len() != CATEGORIES {
        return Err("Merit table is not LandSandBoat's 274 merits in 50 categories".into());
    }
    Ok(Catalog {
        categories,
        merits,
        level_caps,
        stock: stock.ok_or("Merit table has no stock")?,
    })
}

pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| parse(SOURCE).expect("validated LandSandBoat merit table"))
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}
pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}
/// The index of a merit by its LandSandBoat key.
pub fn index(key: &str) -> Option<usize> {
    catalog().merits.iter().position(|m| m.key == key)
}
pub fn merit(i: usize) -> &'static Merit {
    &catalog().merits[i]
}
pub fn by_key(key: &str) -> &'static Merit {
    merit(index(key).unwrap_or_else(|| panic!("LandSandBoat merit {key}")))
}
pub fn category(i: usize) -> &'static Category {
    &catalog().categories[i]
}
/// The merits of category `c`, in table order.
pub fn in_category(c: usize) -> impl Iterator<Item = usize> {
    catalog()
        .merits
        .iter()
        .enumerate()
        .filter(move |(_, m)| m.category == c)
        .map(|(i, _)| i)
}

fn main_level(c: Career) -> u8 {
    crate::melee_skills::career_level(c)
}
/// The merits no rule of the engine reads: the menu says so and takes no
/// points for them. Ranks bought before stay as they are.
pub const UNWIRED: [&str; 11] = [
    // Adds TP to Chain Affinity's spell, whose bonus here is not by TP.
    "enchainment",
    "immunobreak_chance",
    "con_anima",
    "con_brio",
    "bust_duration",
    "loaded_deck",
    "modus_veritas_duration",
    "primeval_zeal",
    "lunge_effect",
    "sange",
    "diffusion",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ledger {
    active: bool,
    limit_mode: bool,
    limit: u16,
    points: u8,
    /// re794: refunded authored points the stock could not hold yet; they
    /// flow in as the stock frees (the save upgrade's refund only).
    owed: u16,
    ranks: [u8; COUNT],
}
impl Default for Ledger {
    fn default() -> Self {
        Self {
            active: false,
            limit_mode: false,
            limit: 0,
            points: 0,
            owed: 0,
            ranks: [0; COUNT],
        }
    }
}

impl Ledger {
    /// True once this build owns the character's merits (never saved).
    pub fn active(self) -> bool {
        self.active
    }
    pub fn activate(&mut self) {
        self.active = true;
    }
    pub fn limit_mode(self) -> bool {
        self.limit_mode
    }
    pub fn limit(self) -> u16 {
        self.limit
    }
    pub fn points(self) -> u8 {
        self.points
    }
    pub fn owed(self) -> u16 {
        self.owed
    }
    fn settle(&mut self) {
        let room = u16::from(self.stock_cap().saturating_sub(self.points));
        let paid = room.min(self.owed);
        self.points += paid as u8;
        self.owed -= paid;
    }
    pub fn rank(self, i: usize) -> u8 {
        self.ranks[i]
    }
    pub fn rank_of(self, key: &str) -> u8 {
        index(key).map_or(0, |i| self.ranks[i])
    }
    /// Something to save (RMT1): the active flag alone is not.
    pub fn used(self) -> bool {
        self.limit_mode
            || self.limit > 0
            || self.points > 0
            || self.owed > 0
            || self.ranks.iter().any(|r| *r > 0)
    }
    /// The merit-point stock limit: 30 plus Maximum Merit Points.
    pub fn stock_cap(self) -> u8 {
        let max = by_key("max_merit");
        catalog().stock + self.rank_of("max_merit") * max.value as u8
    }
    pub fn set_limit_mode(&mut self, on: bool) {
        self.limit_mode = on;
    }
    /// Add EXP as limit points; returns the merit points gained.
    pub fn add_limit(&mut self, exp: u32) -> u8 {
        let cap = self.stock_cap();
        let total = u32::from(self.limit).saturating_add(exp);
        if total < LIMIT_PER_POINT {
            self.limit = total as u16;
            return 0;
        }
        if self.points >= cap {
            self.limit = (LIMIT_PER_POINT - 1) as u16;
            return 0;
        }
        let gained = (total / LIMIT_PER_POINT).min(u32::from(cap - self.points)) as u8;
        self.points += gained;
        self.limit = (total % LIMIT_PER_POINT) as u16;
        gained
    }
    /// Merit points granted outside play (the save upgrade's refund): what
    /// the stock cannot hold is owed and flows in as points are spent.
    pub fn grant_points(&mut self, n: u32) {
        self.owed = (u32::from(self.owed) + n).min(u32::from(u16::MAX)) as u16;
        self.settle();
    }
    /// Spend merit points on a non-merit cost (the Nomad Moogle's limit breaks).
    pub fn spend_points(&mut self, n: u8) -> Result<(), String> {
        if self.points < n {
            return Err("Not enough merit points".into());
        }
        self.points -= n;
        self.settle();
        Ok(())
    }
    /// The next upgrade's cost, or `None` at the merit's last upgrade.
    pub fn next_cost(self, i: usize) -> Option<u8> {
        let m = merit(i);
        (self.ranks[i] < m.upgrades()).then(|| m.costs[usize::from(self.ranks[i])])
    }
    pub fn category_spent(self, c: usize) -> u16 {
        in_category(c).map(|i| u16::from(self.ranks[i])).sum()
    }
    pub fn raise_blocker(self, i: usize) -> Option<&'static str> {
        let m = merit(i);
        if UNWIRED.contains(&m.key.as_str()) {
            return Some("No effect in this version");
        }
        let Some(cost) = self.next_cost(i) else {
            return Some("This merit cannot be raised further");
        };
        if self.category_spent(m.category) >= category(m.category).max {
            return Some("This category is at its maximum");
        }
        if self.points < cost {
            return Some("Not enough merit points");
        }
        None
    }
    /// One upgrade; returns the points it cost.
    pub fn raise(&mut self, i: usize) -> Result<u8, String> {
        if let Some(reason) = self.raise_blocker(i) {
            return Err(reason.into());
        }
        let cost = self.next_cost(i).unwrap();
        self.points -= cost;
        self.ranks[i] += 1;
        self.settle();
        Ok(cost)
    }
    /// One upgrade off; no points return (retail).
    pub fn lower(&mut self, i: usize) -> Result<(), String> {
        if self.ranks[i] == 0 {
            return Err("This merit has no upgrades".into());
        }
        if i == index("max_merit").unwrap()
            && self.points > self.stock_cap() - by_key("max_merit").value as u8
        {
            return Err("Spend merit points before lowering Maximum Merit Points".into());
        }
        self.ranks[i] -= 1;
        Ok(())
    }
    /// The upgrades that count for this career (LandSandBoat's GetMeritValue).
    pub fn counted(self, i: usize, career: Career) -> u8 {
        let m = merit(i);
        let c = category(m.category);
        let level = main_level(career);
        let applies =
            c.general() || (career.main().is_some_and(|j| m.for_job(j)) && level >= LEVEL);
        if !applies || (c.weapon_skills() && level < WEAPON_SKILL_LEVEL) {
            return 0;
        }
        if m.key == "max_merit" {
            return self.ranks[i];
        }
        self.ranks[i].min(catalog().level_caps[usize::from(level.min(99))])
    }
    /// The merit's value for this career: counted upgrades times its value.
    pub fn value(self, i: usize, career: Career) -> u16 {
        if !self.active {
            return 0;
        }
        u16::from(self.counted(i, career)) * merit(i).value
    }
    pub fn value_of(self, key: &str, career: Career) -> u16 {
        index(key).map_or(0, |i| self.value(i, career))
    }
    /// The merit bonus to a retail skill id (combat, magic, defensive).
    pub fn skill_bonus(self, skill: u8, career: Career) -> u16 {
        if !self.active {
            return 0;
        }
        catalog()
            .merits
            .iter()
            .enumerate()
            .filter(|(_, m)| m.skills.contains(&skill))
            .map(|(i, _)| self.value(i, career))
            .sum()
    }
    /// A merit weapon skill is learned with the merit's first upgrade.
    pub fn knows_weapon_skill(self, name: &str) -> bool {
        catalog()
            .merits
            .iter()
            .enumerate()
            .any(|(i, m)| m.weapon_skill.as_deref() == Some(name) && self.ranks[i] > 0)
    }
    pub fn validate(self) -> Result<(), String> {
        let c = catalog();
        let ranks_ok = c
            .merits
            .iter()
            .enumerate()
            .all(|(i, m)| self.ranks[i] <= m.upgrades());
        let categories_ok =
            (0..c.categories.len()).all(|k| self.category_spent(k) <= c.categories[k].max);
        if !ranks_ok
            || !categories_ok
            || u32::from(self.limit) >= LIMIT_PER_POINT
            || self.points > self.stock_cap()
            || (self.owed > 0 && self.points < self.stock_cap())
        {
            return Err("Invalid retail merit record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4] = u8::from(self.limit_mode);
        b[5..7].copy_from_slice(&self.limit.to_le_bytes());
        b[7] = self.points;
        b[8..10].copy_from_slice(&self.owed.to_le_bytes());
        b[RANKS_AT..RANKS_AT + COUNT].copy_from_slice(&self.ranks);
        let sum = crate::area::fingerprint(&b[..RANKS_AT + COUNT]) ^ identity();
        b[RANKS_AT + COUNT..].copy_from_slice(&sum.to_le_bytes());
        b
    }
    /// A decoded ledger is active: only this build writes RMT1.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE || &b[..4] != MAGIC || b[4] > 1 {
            return Err("Unknown retail merit extent; preserve save".into());
        }
        let sum = crate::area::fingerprint(&b[..RANKS_AT + COUNT]) ^ identity();
        if b[RANKS_AT + COUNT..] != sum.to_le_bytes() {
            return Err("Retail merit record checksum or table changed; preserve save".into());
        }
        let ledger = Self {
            active: true,
            limit_mode: b[4] == 1,
            limit: u16::from_le_bytes([b[5], b[6]]),
            points: b[7],
            owed: u16::from_le_bytes([b[8], b[9]]),
            ranks: b[RANKS_AT..RANKS_AT + COUNT].try_into().unwrap(),
        };
        ledger.validate()?;
        Ok(ledger)
    }
}

/// The attribute merits, in the engine's attribute order.
pub const ATTRIBUTES: [(crate::attributes::Attribute, &str); 7] = [
    (crate::attributes::Attribute::Strength, "str"),
    (crate::attributes::Attribute::Dexterity, "dex"),
    (crate::attributes::Attribute::Vitality, "vit"),
    (crate::attributes::Attribute::Agility, "agi"),
    (crate::attributes::Attribute::Intelligence, "int"),
    (crate::attributes::Attribute::Mind, "mnd"),
    (crate::attributes::Attribute::Charisma, "chr"),
];

/// Max HP / Max MP merits on top of the engine's caps (at most 9,999).
pub fn apply_caps(
    mut caps: crate::resources::Caps,
    ledger: Ledger,
    career: Career,
) -> crate::resources::Caps {
    caps.hp = caps
        .hp
        .saturating_add(ledger.value_of("max_hp", career))
        .min(crate::resources::MAX_RESOURCE);
    caps.mp = caps
        .mp
        .saturating_add(ledger.value_of("max_mp", career))
        .min(crate::resources::MAX_RESOURCE);
    caps
}

/// The LandSandBoat key of a weapon skill's name ("Blade: Shun" -> "blade_shun").
pub fn weapon_skill_key(name: &str) -> String {
    name.to_ascii_lowercase()
        .replace(": ", "_")
        .replace([' ', '-'], "_")
        .replace('\'', "")
}

/// A merit-menu command (authority opcode 255).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Raise(u16),
    Lower(u16),
    LimitMode(bool),
}
impl Intent {
    pub fn encode(self) -> [u8; 3] {
        let (op, value) = match self {
            Self::Raise(i) => (0, i),
            Self::Lower(i) => (1, i),
            Self::LimitMode(on) => (2 + u8::from(on), 0),
        };
        let v = value.to_le_bytes();
        [op, v[0], v[1]]
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let value = u16::from_le_bytes([b[1], b[2]]);
        let merit = |v: u16| {
            (usize::from(v) < COUNT)
                .then_some(v)
                .ok_or_else(|| "Unknown retail merit intent".to_string())
        };
        match b[0] {
            0 => Ok(Self::Raise(merit(value)?)),
            1 => Ok(Self::Lower(merit(value)?)),
            2 | 3 if value == 0 => Ok(Self::LimitMode(b[0] == 3)),
            _ => Err("Unknown retail merit intent".into()),
        }
    }
}

/// Why limit mode cannot be switched on now.
pub fn limit_mode_blocker(
    career: Career,
    keys: crate::key_items::KeyItems,
    ledger: Ledger,
) -> Option<&'static str> {
    if !ledger.active() {
        return Some("Retail merits are not active");
    }
    if main_level(career) < LEVEL {
        return Some("Limit mode needs main job level 75");
    }
    if !keys.has(crate::key_items::KeyItem::LimitBreaker) {
        return Some("Limit mode needs the Limit Breaker (the Nomad Moogle, Ru'Lude Gardens)");
    }
    None
}

/// Whether the career may switch limit mode on (LandSandBoat: main level 75+
/// and the Limit Breaker key item).
pub fn limit_mode_available(career: Career, keys: crate::key_items::KeyItems) -> bool {
    career.main().is_some()
        && main_level(career) >= LEVEL
        && keys.has(crate::key_items::KeyItem::LimitBreaker)
}

/// Whether this EXP becomes limit points: main level 75+, and limit mode on
/// or the job at its level limit with its EXP banked to the most it can hold.
pub fn earns_limit(career: Career, rules: &crate::jobs::Rules, ledger: Ledger) -> bool {
    let Some(job) = career.main() else {
        return false;
    };
    let Ok(progress) = career.progress(job, rules) else {
        return false;
    };
    if !ledger.active || progress.level < LEVEL {
        return false;
    }
    ledger.limit_mode
        || (progress.level >= rules.level_cap() && progress.total_xp >= rules.banked_maximum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_landsandboats() {
        let c = catalog();
        assert_eq!(c.merits.len(), 274);
        assert_eq!(c.categories.len(), 50);
        assert_eq!(c.stock, 30);
        assert_eq!(c.level_caps[74], 9);
        assert_eq!(c.level_caps[75], 10);
        assert_eq!(c.level_caps[80], 15);
        assert_eq!(c.level_caps[99], 15);
        assert_eq!(c.level_caps[9], 0);
        let hp = by_key("max_hp");
        assert_eq!((hp.id, hp.value, hp.upgrades()), (0x40, 10, 15));
        assert_eq!(by_key("str").costs[..3], [3, 6, 9]);
        assert_eq!(by_key("max_merit").upgrades(), 45);
        let sange = by_key("sange");
        assert_eq!((sange.id, category(sange.category).group()), (0x0B00, 2));
        assert_eq!(category(sange.category).job(), Some(Job::Ninja));
        assert_eq!(
            by_key("requiescat").weapon_skill.as_deref(),
            Some("requiescat")
        );
        assert_eq!(by_key("sword_skill").skills, vec![3]);
        // The owned text rows: Max HP at row 0x40, Warrior at 12, its group 2 too.
        assert_eq!(hp.text_row(), 64);
        assert_eq!(category(by_key("berserk_recast").category).text_row(), 12);
        assert_eq!(category(by_key("warriors_charge").category).text_row(), 12);
        assert_eq!(category(by_key("requiescat").category).text_row(), 52);
        assert_eq!(category(by_key("rune_enhance").category).text_row(), 56);
        let caps: u32 = c.categories.iter().map(|c| u32::from(c.max)).sum();
        assert!(caps > 0);
    }

    #[test]
    fn limit_points_become_merit_points_up_to_the_stock() {
        let mut l = Ledger::default();
        l.activate();
        assert_eq!(l.add_limit(9_999), 0);
        assert_eq!(l.limit(), 9_999);
        assert_eq!(l.add_limit(1), 1);
        assert_eq!((l.points(), l.limit()), (1, 0));
        assert_eq!(l.add_limit(25_000), 2);
        assert_eq!((l.points(), l.limit()), (3, 5_000));
        assert_eq!(l.add_limit(10_000_000), 27);
        assert_eq!(l.points(), 30);
        assert_eq!(l.add_limit(20_000), 0);
        assert_eq!(l.limit(), 9_999);
    }

    #[test]
    fn upgrades_cost_their_table_and_categories_cap() {
        let mut l = Ledger::default();
        l.activate();
        l.grant_points(30);
        let str_ = index("str").unwrap();
        assert_eq!(l.raise(str_).unwrap(), 3);
        assert_eq!(l.raise(str_).unwrap(), 6);
        assert_eq!(l.points(), 21);
        l.lower(str_).unwrap();
        assert_eq!((l.rank(str_), l.points()), (1, 21));
        // Job group 1: five upgrades a merit, ten a category.
        let berserk = index("berserk_recast").unwrap();
        let defender = index("defender_recast").unwrap();
        let warcry = index("warcry_recast").unwrap();
        let mut rich = Ledger::default();
        rich.activate();
        for _ in 0..10 {
            rich.points = 30;
            if rich.rank(berserk) < 5 {
                rich.raise(berserk).unwrap();
            } else {
                rich.raise(defender).unwrap();
            }
        }
        assert_eq!(
            rich.raise_blocker(berserk),
            Some("This merit cannot be raised further")
        );
        rich.points = 30;
        assert_eq!(
            rich.raise_blocker(warcry),
            Some("This category is at its maximum")
        );
        assert_eq!(Ledger::decode(&rich.encode()).unwrap(), rich);
    }

    #[test]
    fn maximum_merit_points_raises_the_stock() {
        let mut l = Ledger::default();
        l.activate();
        l.grant_points(40);
        assert_eq!((l.points(), l.owed()), (30, 10));
        let max = index("max_merit").unwrap();
        l.raise(max).unwrap();
        // The raise freed a point and the cap grew: two owed points flow in.
        assert_eq!((l.stock_cap(), l.points(), l.owed()), (31, 31, 8));
        assert_eq!(Ledger::decode(&l.encode()).unwrap(), l);
        assert!(l.lower(max).is_err());
        let mut plain = Ledger::default();
        plain.activate();
        plain.add_limit(20_000);
        assert_eq!(plain.points(), 2);
    }

    #[test]
    fn a_changed_record_is_refused() {
        let mut l = Ledger::default();
        l.grant_points(5);
        let mut b = l.encode();
        b[7] = 6;
        assert!(Ledger::decode(&b).is_err());
        let mut over = l.encode();
        over[RANKS_AT] = 16; // Max HP has 15 upgrades
        assert!(Ledger::decode(&over).is_err());
    }
}
