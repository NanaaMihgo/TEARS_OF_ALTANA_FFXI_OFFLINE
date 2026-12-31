//! Records of Eminence: the timed objectives, Sparks of Eminence and the
//! Sparks shop.
//!
//! Data (LandSandBoat, GPL-3.0-or-later data tables, `content/lsb/`):
//! - `roe-timed.tsv`: the timed records (what counts, how many, the reward)
//!   and the order its weekly timetable runs them in;
//! - `roe-sparks.tsv`: the Sparks shop's stock, only the items the engine
//!   carries in the bag.
//!
//! Behaviour (LandSandBoat's `roe.lua` read as a behaviour reference; no code
//! copied): the running objective needs no undertaking; a defeat counts only
//! when it gives experience, and never in Abyssea; the first completion of an
//! objective pays three times its sparks; sparks are capped at 99,999.
//!
//! ENGINE-AUTHORED:
//! - **One objective every Vana'diel day** (57.6 minutes of play), in the
//!   timetable's order; the original changes them every four hours of real
//!   time. Unfinished progress is lost at midnight, as it is there when a
//!   slot ends. An objective repeats all day: complete, it counts from the
//!   start again and pays again.
//! - The "Gain Experience" objective counts the experience of defeats.
//! - The five alter ego ciphers are always for sale; the original sells them
//!   while an Alter Ego Extravaganza runs.
//! - Shantotto II's cipher is for sale beside them; the original gave it only
//!   in a login campaign.
//! - The messages are engine text.
//!
//! The objectives a character takes on are `objectives`'. Left out: the three
//! timed records `roe-timed.tsv` names, Unity
//! accolades and the Copper A.M.A.N. voucher.
use crate::objectives;
use std::sync::OnceLock;

const TIMED: &str = include_str!("../content/lsb/roe-timed.tsv");
const SPARKS: &str = include_str!("../content/lsb/roe-sparks.tsv");
/// ENGINE: what the shop sells beyond its own stock, in the same columns, at
/// the price of its other ciphers: Shantotto II's (the original gave it only
/// in a login campaign).
const ENGINE_SPARKS: &str = "10187\t500\t11";

/// The people who sell for sparks (LandSandBoat's sparks shop scripts), by
/// zone and name.
pub const SELLERS: [(u16, &str); 3] = [
    (230, "Rolandienne"),
    (235, "Isakoth"),
    (241, "Fhelm Jobeizat"),
];
/// The most sparks held.
pub const MAX_SPARKS: u32 = 99_999;
/// The first completion of an objective pays this many times its sparks.
pub(crate) const FIRST_TIME: u32 = 3;
const TICKS_PER_DAY: u64 = crate::clock::TICKS_PER_MINUTE * 1440;

/// What an objective counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counts {
    /// Defeats that give experience, of this ecosystem
    /// (`mob-family-system.tsv`).
    Defeats(&'static str),
    /// Experience points gained by defeats.
    Experience,
    /// Seals and crests obtained.
    Seals,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    pub id: u16,
    pub name: &'static str,
    pub counts: Counts,
    pub goal: u32,
    pub sparks: u32,
    pub exp: u32,
}

impl Objective {
    /// What to do, for a menu or the log.
    pub fn task(&self) -> String {
        match &self.counts {
            Counts::Defeats(kind) => format!("defeat {} {}", self.goal, plural(kind)),
            Counts::Experience => format!("gain {} experience points", self.goal),
            Counts::Seals => format!("obtain {} seals or crests", self.goal),
        }
    }
}

fn plural(kind: &str) -> &str {
    match kind {
        "aquan" => "aquans",
        "beast" => "beasts",
        "plantoid" => "plantoids",
        "lizard" => "lizards",
        "bird" => "birds",
        "amorph" => "amorphs",
        // Vermin, undead and arcana.
        other => other,
    }
}

/// A row of the Sparks shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub item: crate::inventory::Item,
    pub sparks: u32,
    /// Its category ([`category_name`]).
    pub category: u8,
}

struct Tables {
    objectives: Vec<Objective>,
    /// Indices into `objectives`, one a day.
    order: Vec<usize>,
    offers: Vec<Offer>,
}

fn rows(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
}

fn parse(timed: &'static str, sparks: &'static str) -> Result<Tables, String> {
    let num = |s: &str| s.parse::<u32>().map_err(|_| format!("roe number {s:?}"));
    let mut objectives: Vec<Objective> = Vec::new();
    let mut order = Vec::new();
    for f in rows(timed) {
        match f[..] {
            ["record", id, name, counts, goal, sparks, exp] if order.is_empty() => {
                let id = num(id)?.try_into().map_err(|_| "roe record id")?;
                let counts = match counts.split_once(':') {
                    Some(("defeat", kind)) => Counts::Defeats(kind),
                    None if counts == "experience" => Counts::Experience,
                    None if counts == "seals" => Counts::Seals,
                    _ => return Err(format!("roe record {id} counts {counts:?}")),
                };
                let o = Objective {
                    id,
                    name,
                    counts,
                    goal: num(goal)?,
                    sparks: num(sparks)?,
                    exp: num(exp)?,
                };
                if o.goal == 0 || objectives.last().is_some_and(|l| l.id >= o.id) {
                    return Err(format!("roe record {id}"));
                }
                objectives.push(o);
            }
            ["order", list] if order.is_empty() => {
                for id in list.split(',') {
                    let id = num(id)?;
                    order.push(
                        objectives
                            .iter()
                            .position(|o| u32::from(o.id) == id)
                            .ok_or_else(|| format!("roe order names {id}"))?,
                    );
                }
            }
            _ => return Err(format!("roe-timed.tsv row {f:?}")),
        }
    }
    // The completed set is a u32 of table rows.
    if order.is_empty() || objectives.len() > 32 {
        return Err("roe-timed.tsv extent".into());
    }
    let mut offers: Vec<Offer> = Vec::new();
    if rows(sparks).next().is_none() {
        return Err("roe-sparks.tsv extent".into());
    }
    for f in rows(sparks).chain(rows(ENGINE_SPARKS)) {
        let [item, sparks, category] = f[..] else {
            return Err(format!("roe-sparks.tsv row {f:?}"));
        };
        let offer = Offer {
            item: crate::inventory::Item::decode(num(item)?)?,
            sparks: num(sparks)?,
            category: num(category)? as u8,
        };
        if offer.sparks == 0
            || category_name(offer.category).is_none()
            || offers.last().is_some_and(|o| o.category > offer.category)
            || offers.iter().any(|o| o.item == offer.item)
        {
            return Err(format!("roe-sparks.tsv item {item}"));
        }
        offers.push(offer);
    }
    if offers.is_empty() || offers.len() > 1024 {
        return Err("roe-sparks.tsv extent".into());
    }
    Ok(Tables {
        objectives,
        order,
        offers,
    })
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(TIMED, SPARKS).expect("Records of Eminence tables"))
}

/// The shop's categories, by level as the original's.
pub fn category_name(category: u8) -> Option<&'static str> {
    Some(match category {
        1 => "Items",
        2 => "Skill books",
        3 => "Equipment (Lv. 1-9)",
        4 => "Equipment (Lv. 10-19)",
        5 => "Equipment (Lv. 20-29)",
        6 => "Equipment (Lv. 30-39)",
        7 => "Equipment (Lv. 40-50)",
        8 => "Equipment (Lv. 51-70)",
        9 => "Equipment (Lv. 71-98)",
        10 => "Equipment (Lv. 99)",
        11 => "Alter ego ciphers",
        _ => return None,
    })
}
/// The rows of one category.
pub fn category(category: u8) -> impl Iterator<Item = &'static Offer> {
    offers().iter().filter(move |o| o.category == category)
}
/// A menu row (`warp_network::Choice::Eminence`): below [`OPEN`] a row of the
/// open category, from it on a category to open, [`BACK`] the categories
/// again.
pub const OPEN: u8 = 200;
pub const BACK: u8 = 255;
pub fn is_row(row: u8) -> bool {
    row == BACK
        || row >= OPEN && category_name(row - OPEN).is_some()
        || (1..=11).any(|c| usize::from(row) < category(c).count())
}
/// The Sparks shop's rows, in its order.
pub fn offers() -> &'static [Offer] {
    &tables().offers
}

/// The Vana'diel day of a world clock's ticks.
pub fn day(ticks: u64) -> u32 {
    (ticks / TICKS_PER_DAY) as u32
}

/// Vana'diel minutes left in the day.
pub fn minutes_left(ticks: u64) -> u32 {
    1440 - (ticks % TICKS_PER_DAY / crate::clock::TICKS_PER_MINUTE) as u32
}

/// The objective of a Vana'diel day.
pub fn objective(day: u32) -> &'static Objective {
    let t = tables();
    &t.objectives[t.order[day as usize % t.order.len()]]
}

/// The area of an entity's owned id.
pub fn zone_of(id: u32) -> u16 {
    (id >> 12 & 0xfff) as u16
}

/// The ecosystem of a monster (its owned id), from the spawn tables.
pub fn ecosystem(id: u32) -> Option<&'static str> {
    let t = crate::lsb_mobs::tables().ok()?;
    let species = &t.pool(t.spawn(id)?)?.species;
    t.species.get(species).map(|s| s.ecosystem.as_str())
}

/// Its LandSandBoat number.
pub fn ecosystem_id(id: u32) -> Option<u8> {
    let t = crate::lsb_mobs::tables().ok()?;
    let species = &t.pool(t.spawn(id)?)?.species;
    t.species.get(species).map(|s| s.ecosystem_id)
}

/// Something that may count toward the objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A defeat that gave `exp` experience.
    Defeat {
        ecosystem: Option<&'static str>,
        exp: u32,
    },
    Seal,
}

/// What the log says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A new day's objective.
    New {
        day: u32,
    },
    Progress {
        day: u32,
        count: u32,
    },
    Complete {
        day: u32,
        sparks: u32,
        total: u32,
        exp: u32,
    },
    Bought {
        item: crate::inventory::Item,
        sparks: u32,
    },
    BagFull,
    /// An objective of `objectives`: taken on, given up, counted, complete.
    Taken(u16),
    GivenUp(u16),
    Counted {
        id: u16,
        count: u32,
    },
    Done {
        id: u16,
        sparks: u32,
        total: u32,
        exp: u32,
    },
    /// A bonus item of a first completion.
    Gift {
        item: u16,
        count: u8,
    },
    /// Its bonus items have no room: it waits.
    Waiting(u16),
}

impl Event {
    pub fn line(self) -> String {
        match self {
            Self::New { day } => {
                let o = objective(day);
                format!(
                    "Records of Eminence: a new objective for this Vana'diel day, {} ({}). It counts by itself and pays once.",
                    o.name,
                    o.task()
                )
            }
            Self::Progress { day, count } => {
                let o = objective(day);
                format!("Records of Eminence: {} {count}/{}.", o.name, o.goal)
            }
            Self::Complete {
                day,
                sparks,
                total,
                exp,
            } => {
                let gained = if exp > 0 {
                    format!(" and {exp} experience points")
                } else {
                    String::new()
                };
                format!(
                    "Records of Eminence: {} complete! You receive {sparks} sparks{gained} (sparks held: {total}). It counts again from the start.",
                    objective(day).name
                )
            }
            Self::Bought { item, sparks } => {
                format!("Obtained: {} for {sparks} sparks.", item.label())
            }
            Self::Taken(id) => match objectives::get(id) {
                Some(o) => format!("Objective taken on: {}.", o.name),
                None => String::new(),
            },
            Self::GivenUp(id) => match objectives::get(id) {
                Some(o) => format!("Objective given up: {}.", o.name),
                None => String::new(),
            },
            Self::Counted { id, count } => match objectives::get(id) {
                Some(o) => format!("Records of Eminence: {} {count}/{}.", o.name, o.goal),
                None => String::new(),
            },
            Self::Done {
                id,
                sparks,
                total,
                exp,
            } => match objectives::get(id) {
                Some(o) => format!(
                    "Records of Eminence: {} complete! You receive {sparks} sparks and {exp} experience points (sparks held: {total}). {}",
                    o.name,
                    o.again()
                )
                .trim_end()
                .to_owned(),
                None => String::new(),
            },
            Self::Gift { item, count } => {
                let name = crate::quest_log::item_name(item);
                match count {
                    1 => format!("Obtained: {name}."),
                    n => format!("Obtained: {n} {name}."),
                }
            }
            Self::Waiting(id) => match objectives::get(id) {
                Some(o) => format!(
                    "Records of Eminence: {} is complete. Make room in your bag for its bonus items.",
                    o.name
                ),
                None => String::new(),
            },
            Self::BagFull => "Your bag has no room for that. You keep your sparks.".into(),
        }
    }
}

pub const RECORD_SIZE: usize = 33;
const MAGIC: &[u8; 4] = b"ROE1";

/// The character's Records of Eminence, kept beside the save
/// (`world_host::roe`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    sparks: u32,
    /// The Vana'diel day `count` and `done` belong to.
    day: u32,
    count: u32,
    done: bool,
    /// The objectives completed at least once (table rows).
    completed: u32,
    /// The objectives taken on (`objectives`).
    pub ledger: objectives::Ledger,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    pub fn sparks(self) -> u32 {
        self.sparks
    }
    /// The count toward `day`'s objective.
    pub fn count(self, day: u32) -> u32 {
        if self.day == day {
            self.count
        } else {
            0
        }
    }
    /// Whether `day`'s objective was completed at least once.
    pub fn done(self, day: u32) -> bool {
        self.day == day && self.done
    }
    /// Turn to `day`: `true` when it is another day than the record's.
    pub fn turn(&mut self, day: u32) -> bool {
        if self.day == day {
            return false;
        }
        (self.day, self.count, self.done) = (day, 0, false);
        true
    }
    /// Count a deed on `day`: `None` when it does not count, else the new
    /// count and, when it completes the objective, the sparks received.
    pub fn count_deed(&mut self, day: u32, deed: Deed) -> Option<(u32, Option<u32>)> {
        self.turn(day);
        let o = objective(day);
        let add = match (&o.counts, deed) {
            (Counts::Defeats(kind), Deed::Defeat { ecosystem, exp })
                if exp > 0 && ecosystem == Some(*kind) =>
            {
                1
            }
            (Counts::Experience, Deed::Defeat { exp, .. }) => exp,
            (Counts::Seals, Deed::Seal) => 1,
            _ => 0,
        };
        if add == 0 {
            return None;
        }
        // Complete in a save from before it repeated.
        if self.count >= o.goal {
            self.count = 0;
        }
        self.count = self.count.saturating_add(add).min(o.goal);
        if self.count < o.goal {
            return Some((self.count, None));
        }
        self.done = true;
        let t = tables();
        let bit = 1 << t.order[day as usize % t.order.len()];
        let times = if self.completed & bit == 0 {
            FIRST_TIME
        } else {
            1
        };
        self.completed |= bit;
        let before = self.sparks;
        self.sparks = (before + o.sparks * times).min(MAX_SPARKS);
        self.count = 0;
        Some((o.goal, Some(self.sparks - before)))
    }
    /// Receive sparks: how many fit.
    pub fn earn(&mut self, amount: u32) -> u32 {
        let before = self.sparks;
        self.sparks = before.saturating_add(amount).min(MAX_SPARKS);
        self.sparks - before
    }
    /// Spend sparks: all or nothing.
    pub fn spend(&mut self, amount: u32) -> bool {
        let Some(left) = self.sparks.checked_sub(amount) else {
            return false;
        };
        self.sparks = left;
        true
    }
    /// The day's objective and how far it is, in lines.
    pub fn lines(self, ticks: u64) -> [String; 2] {
        let day = day(ticks);
        let o = objective(day);
        let left = minutes_left(ticks);
        let count = self.count(day) % o.goal;
        let again = if self.done(day) {
            "Completed today and counting again"
        } else {
            "It repeats until the day ends"
        };
        [
            format!(
                "Records of Eminence, objective of the day: {} ({}), {count}/{}. {again}.",
                o.name,
                o.task(),
                o.goal
            ),
            format!(
                "The next objective comes in {}:{:02} (Vana'diel time). Sparks held: {}.",
                left / 60,
                left % 60,
                self.sparks
            ),
        ]
    }
    pub fn validate(self) -> Result<(), String> {
        let t = tables();
        let known = u32::MAX >> (32 - t.objectives.len());
        let goal = objective(self.day).goal;
        if self.sparks > MAX_SPARKS
            || self.count > goal
            || self.count == goal && !self.done
            || self.completed & !known != 0
        {
            return Err("Invalid Records of Eminence record".into());
        }
        Ok(())
    }
    /// The sparks and the day's objective; `ledger` is kept after it
    /// (`world_host::roe`).
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        for (i, v) in [self.sparks, self.day, self.count, self.completed]
            .into_iter()
            .enumerate()
        {
            b[12 + 4 * i..16 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        b[28] = self.done.into();
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid Records of Eminence extent")?;
        if &b[..4] != MAGIC
            || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity()
            || b[28] > 1
            || b[29..] != [0; 4]
        {
            return Err("Invalid Records of Eminence rules/header".into());
        }
        let at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let r = Self {
            sparks: at(12),
            day: at(16),
            count: at(20),
            completed: at(24),
            done: b[28] == 1,
            ledger: Default::default(),
        };
        r.validate()?;
        Ok(r)
    }
}

/// The record's rules: its layout and what its day and rows mean (the
/// timed objectives and their order). The shop's stock is not part of it.
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let t = tables();
        let mut rules = String::from("roe-v1:one-a-vanadiel-day:cap99999");
        for o in &t.objectives {
            rules.push_str(&format!(";{}:{:?}:{}", o.id, o.counts, o.goal));
        }
        rules.push_str(&format!(";{:?}", t.order));
        crate::area::fingerprint(rules.as_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A day whose objective counts `counts`.
    fn day_of(counts: Counts) -> u32 {
        (0..64).find(|d| objective(*d).counts == counts).unwrap()
    }

    #[test]
    fn the_tables_parse_and_refuse_what_they_do_not_know() {
        let t = tables();
        assert_eq!((t.objectives.len(), t.order.len()), (11, 33));
        // Its own 476 and Shantotto II's cipher.
        assert_eq!(offers().len(), 477);
        for c in 1..=11 {
            assert!(category(c).count() < usize::from(OPEN), "{c}");
        }
        let kinds: Vec<_> = crate::lsb_mobs::tables()
            .unwrap()
            .species
            .values()
            .map(|s| s.ecosystem.clone())
            .collect();
        for o in &t.objectives {
            if let Counts::Defeats(kind) = o.counts {
                assert!(kinds.iter().any(|k| k == kind), "{kind}");
            }
        }
        for bad in [
            "",
            "record\t1\tA\tfish\t1\t1\t1\norder\t1",
            "record\t1\tA\tseals\t0\t1\t1\norder\t1",
            "record\t1\tA\tseals\t1\t1\t1\norder\t2",
            "record\t1\tA\tseals\t1\t1\norder\t1",
        ] {
            assert!(parse(bad, SPARKS).is_err(), "{bad:?}");
        }
        for bad in ["", "4181", "4181\t0", "65535\t10", "4181\t10\n4181\t10"] {
            assert!(parse(TIMED, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn every_day_has_another_objective() {
        for d in 0..100 {
            assert_ne!(objective(d).id, objective(d + 1).id, "day {d}");
        }
        assert_eq!((day(TICKS_PER_DAY - 1), day(TICKS_PER_DAY)), (0, 1));
        assert_eq!(minutes_left(0), 1440);
        assert_eq!(minutes_left(TICKS_PER_DAY - 1), 1);
    }

    #[test]
    fn deeds_count_repeat_and_pay_three_times_at_first() {
        let day = day_of(Counts::Defeats("beast"));
        let mut r = Record::default();
        let beast = |exp| Deed::Defeat {
            ecosystem: Some("beast"),
            exp,
        };
        let bird = Deed::Defeat {
            ecosystem: Some("bird"),
            exp: 50,
        };
        for none in [bird, beast(0), Deed::Seal] {
            assert_eq!(r.count_deed(day, none), None);
        }
        for n in 1..20 {
            assert_eq!(r.count_deed(day, beast(50)), Some((n, None)));
        }
        assert_eq!(r.count_deed(day, beast(50)), Some((20, Some(900))));
        assert!(r.done(day) && r.validate().is_ok());
        assert!(r.lines(0)[0].contains("Records of Eminence"));
        // It begins again at once; a save from before it did goes on too.
        let mut old = Record { count: 20, ..r };
        old.validate().unwrap();
        for r in [&mut old, &mut { r }] {
            assert_eq!(r.count_deed(day, beast(50)), Some((1, None)));
            for _ in 2..20 {
                r.count_deed(day, beast(50));
            }
            assert_eq!(r.count_deed(day, beast(50)), Some((20, Some(300))));
        }
        // The same objective on a later day pays its plain sparks.
        let again = day + 33;
        assert_eq!(objective(again), objective(day));
        for _ in 0..19 {
            r.count_deed(again, beast(50));
        }
        assert_eq!(r.count_deed(again, beast(50)), Some((20, Some(300))));
        assert_eq!(r.sparks(), 1200);
        assert!(!r.spend(1201) && r.spend(1200) && r.sparks() == 0);
    }

    #[test]
    fn a_new_day_drops_unfinished_progress() {
        let day = day_of(Counts::Experience);
        let mut r = Record::default();
        let kill = Deed::Defeat {
            ecosystem: None,
            exp: 3000,
        };
        assert_eq!(r.count_deed(day, kill), Some((3000, None)));
        assert!(!r.turn(day));
        assert!(r.turn(day + 1));
        assert_eq!((r.count(day), r.count(day + 1)), (0, 0));
        // More than the goal stops at it.
        r.count_deed(day, kill);
        assert_eq!(r.count_deed(day, kill), Some((5000, Some(900))));
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let day = day_of(Counts::Seals);
        let mut r = Record::default();
        r.count_deed(day, Deed::Seal);
        r.sparks = 77;
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        for (at, value) in [
            (0, 0),
            (4, 1),
            (12, 0xff),
            (20, 200),
            (27, 0x80),
            (28, 2),
            (32, 1),
        ] {
            let mut b = r.encode();
            b[at] ^= value;
            // 0xff in the lowest byte of the sparks is still a valid amount.
            if at == 0 {
                b[0] = b'X';
            }
            assert_eq!(Record::decode(&b).is_ok(), at == 12, "byte {at}");
        }
        assert!(Record::decode(&r.encode()[1..]).is_err());
    }
}
