//! Treasure Caskets: the blue and brown chests a fallen monster was hiding.
//!
//! **Behaviour** (LandSandBoat's casket script read as a behaviour
//! reference; data `content/lsb/caskets.tsv`):
//! - ENGINE: one defeat in five ([`PERCENT`]; LandSandBoat's
//!   `CASKET_DROP_RATE` is one in ten) of a casket zone's monsters leaves one
//!   where the monster fell, whatever the session's drop rate; it goes
//!   after three minutes, and its place in the zone's row of caskets is free again five minutes after it came.
//! - 15 in 100 are brown: locked, with ordinary items (one to four). The
//!   others are blue: open, with temporary items (one to three).
//! - The lock is a number from 10 to 99, with four to six chances. A guess
//!   says whether the number is greater or less; examining the lock takes a
//!   chance and gives one of seven hunches, each once. With the last chance
//!   gone the number is told and the casket goes.
//! - A Thief's Tools give a range without taking a chance: always the first
//!   time, then one time in five.
//! - In zones of two level ranges the loot is by the monster's level. One
//!   brown item in twenty is the zone's own (`regional`) in the first place.
//!
//! **ENGINE-AUTHORED**: a loot item the engine does not carry is another of
//! the table; only the first six of a zone's sixteen casket rows are used,
//! four for blue caskets and two for brown ([`is_brown`]: the look is the
//! row's); no Kupower raises the rate.
use super::{entity, num, rows, Event};
use crate::owned_text::Line;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/caskets.tsv");
/// How many of a zone's casket rows the engine places.
pub const PLACES: u32 = 6;
/// The first of them that are blue.
const BLUE: u32 = 4;
/// ENGINE: how many defeats in a hundred leave a casket.
pub const PERCENT: u64 = 20;
pub const BROWN_PERCENT: u64 = 15;
/// Three minutes until it goes, five until its row serves again.
pub const STAY: u64 = 180 * 60;
pub const REUSE: u64 = 300 * 60;
/// How many the bundled items come by.
const BUNDLE: u16 = 33;

/// The owned lines, by their numbers in West Ronfaure, counted from the
/// quoted "already possess" line (LandSandBoat's `ALREADY_POSSESS_TEMP`).
pub mod lines {
    use super::Line;
    const fn l(message: u32, values: u8) -> Line {
        Line::new(100, message, values).anchored(8056, "You already possess that temporary item.")
    }
    pub static GREATER_LESS: Line = l(8062, 2);
    pub static CORRECT: Line = l(8064, 1);
    pub static BETWEEN: Line = l(8068, 2);
    pub static ONE_DIGIT: Line = l(8071, 1);
    pub static SECOND_IS: Line = l(8072, 3);
    pub static FIRST_IS: Line = l(8073, 3);
    pub static NO_HINT: Line = l(8074, 0);
    pub static CONCEALED: Line = l(8076, 0);
}

pub const CONCEALED: Event = Event::owned(
    &lines::CONCEALED,
    "The monster was hiding a treasure casket!",
    [0; 4],
);
pub const NO_HINT: Event = Event::owned(
    &lines::NO_HINT,
    "Your look at the lock tells you nothing.",
    [0; 4],
);

/// A level-dependent list: 0 any monster, 1 to level 50, 2 above.
#[derive(Clone, Debug)]
struct List {
    brown: bool,
    tier: u8,
    items: Vec<(u16, u32)>,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub zone: u16,
    pub first: u32,
    regional: Vec<u16>,
    lists: Vec<List>,
}

#[derive(Debug)]
pub struct Table {
    zones: Vec<Zone>,
    many: Vec<u16>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "caskets.tsv";
    let mut out = Table {
        zones: Vec::new(),
        many: Vec::new(),
    };
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}");
        if let ["many", item] = f[..] {
            out.many.push(num(T, n, item)?);
            continue;
        }
        let zone: u16 = num(T, n, f.get(1).ok_or_else(bad)?)?;
        if let ["zone", _, id] = f[..] {
            if out.zones.iter().any(|z| z.zone == zone) {
                return Err(bad());
            }
            out.zones.push(Zone {
                zone,
                first: entity(T, n, zone, id)?,
                regional: Vec::new(),
                lists: Vec::new(),
            });
            continue;
        }
        let z = out
            .zones
            .last_mut()
            .filter(|z| z.zone == zone)
            .ok_or_else(bad)?;
        match f[..] {
            ["regional", _, item] => z.regional.push(num(T, n, item)?),
            [kind @ ("temps" | "items"), _, tier, list] => z.lists.push(List {
                brown: kind == "items",
                tier: num(T, n, tier)?,
                items: list
                    .split(',')
                    .map(|e| {
                        let (i, w) = e.split_once(':').ok_or_else(bad)?;
                        Ok((num(T, n, i)?, num(T, n, w)?))
                    })
                    .collect::<Result<_, String>>()?,
            }),
            _ => return Err(bad()),
        }
    }
    for z in &out.zones {
        for level in [1, 99] {
            for brown in [false, true] {
                if z.list(brown, level).is_none() {
                    return Err(format!("{T}: zone {} lacks a list", z.zone));
                }
            }
        }
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/caskets.tsv"))
}

pub fn zones() -> impl Iterator<Item = &'static Zone> {
    table().zones.iter()
}

pub fn zone(zone: u16) -> Option<&'static Zone> {
    zones().find(|z| z.zone == zone)
}

/// Whether `id` is one of `zone`'s placed casket rows.
pub fn is_casket(zone_id: u16, id: u32) -> bool {
    zone(zone_id).is_some_and(|z| (z.first..z.first + PLACES).contains(&id))
}

/// Whether casket `id` of `zone` is a brown one.
pub fn is_brown(zone_id: u16, id: u32) -> bool {
    zone(zone_id).is_some_and(|z| id >= z.first + BLUE)
}

/// Whether the engine can hand `item` over from a blue (temporary) or a
/// brown casket.
pub fn carried(brown: bool, item: u16) -> bool {
    if brown {
        crate::helm::known_item(item)
    } else {
        crate::temporary_items::item(item)
            .is_some_and(|i| i.use_ != crate::temporary_items::Use::None)
    }
}

impl Zone {
    fn list(&self, brown: bool, level: u8) -> Option<&List> {
        self.lists.iter().find(|l| {
            l.brown == brown
                && match l.tier {
                    0 => true,
                    1 => level <= 50,
                    _ => level > 50,
                }
        })
    }
    /// One item of the list by weight, among those the engine carries.
    fn pick(&self, brown: bool, level: u8, draw: u64) -> Option<u16> {
        let list = &self.list(brown, level)?.items;
        let held = || list.iter().filter(|(i, _)| carried(brown, *i));
        let total: u64 = held().map(|(_, w)| u64::from(*w)).sum();
        let mut left = draw % total.max(1);
        held()
            .find(|(_, w)| {
                let here = left < u64::from(*w);
                left = left.wrapping_sub(u64::from(*w));
                here
            })
            .map(|(i, _)| *i)
    }
}

/// How many of `item` a casket gives at once.
pub fn count(item: u16) -> u16 {
    if table().many.contains(&item) {
        BUNDLE
    } else {
        1
    }
}

/// One casket standing.
#[derive(Clone, Debug, PartialEq)]
pub struct Casket {
    pub id: u32,
    pub came: u64,
    pub brown: bool,
    /// The number, while it is locked.
    pub lock: Option<Lock>,
    pub opened: bool,
    pub items: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lock {
    pub(crate) number: u8,
    pub chances: u8,
    /// The hunches given (a bit each).
    hints: u8,
    /// Whether Thief's Tools were used on it.
    picked: bool,
}

/// What a try at the lock did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tried {
    Opened,
    Hunch(Event),
    /// The last chance is gone: the hunch and the number.
    Lost(Event, Event),
}

/// A hunch at the number's range: the tens digit's ten either way.
fn between(number: u8, a: u64, b: u64) -> Event {
    let tens = i32::from(number / 10);
    let (low, high) = match tens {
        1 => (10, 21 + (b % 9) as i32),
        9 => (81 + (a % 9) as i32, 99),
        t => (t * 10 - 9 + (a % 9) as i32, t * 10 + 11 + (b % 9) as i32),
    };
    Event::owned(
        &lines::BETWEEN,
        "The number seems to be greater than {0} and less than {1}.",
        [low, high, 0, 0],
    )
}

impl Lock {
    pub fn new(number: u8, chances: u8) -> Self {
        Self {
            number: number.clamp(10, 99),
            chances: chances.max(1),
            hints: 0,
            picked: false,
        }
    }
    fn spend(&mut self, hunch: Event) -> Tried {
        self.chances -= 1;
        if self.chances > 0 {
            return Tried::Hunch(hunch);
        }
        Tried::Lost(
            hunch,
            Event::owned(
                &lines::CORRECT,
                "The number was {0}. The lock will not open now.",
                [i32::from(self.number), 0, 0, 0],
            ),
        )
    }
    pub fn guess(&mut self, number: u8) -> Tried {
        if number == self.number {
            return Tried::Opened;
        }
        // The owned line picks "less" on 1.
        let less = number > self.number;
        let words = if less {
            "The number seems to be less than {0}."
        } else {
            "The number seems to be greater than {0}."
        };
        self.spend(Event::owned(
            &lines::GREATER_LESS,
            words,
            [i32::from(number), i32::from(less), 0, 0],
        ))
    }
    /// One of the hunches not given yet.
    pub fn examine(&mut self, draws: [u64; 3]) -> Tried {
        let left: Vec<u8> = (0..7).filter(|b| self.hints & (1 << b) == 0).collect();
        let Some(hint) = left.get((draws[0] % left.len().max(1) as u64) as usize) else {
            return Tried::Hunch(NO_HINT);
        };
        self.hints |= 1 << hint;
        let digits = [self.number / 10, self.number % 10];
        let digit = i32::from(digits[usize::from(hint % 2)]);
        let first = hint % 2 == 0;
        let hunch = match hint {
            0 | 1 => {
                let words = match (first, digit % 2) {
                    (true, 0) => "The first digit seems to be even.",
                    (true, _) => "The first digit seems to be odd.",
                    (false, 0) => "The second digit seems to be even.",
                    (false, _) => "The second digit seems to be odd.",
                };
                Event::new(words, [0; 4])
            }
            2 | 3 => {
                let low = match digit {
                    0..=6 => digit,
                    9 => 7,
                    d => d - 1,
                };
                Event::owned(
                    if first {
                        &lines::FIRST_IS
                    } else {
                        &lines::SECOND_IS
                    },
                    if first {
                        "The first digit seems to be {0}, {1} or {2}."
                    } else {
                        "The second digit seems to be {0}, {1} or {2}."
                    },
                    [low, low + 1, low + 2, 0],
                )
            }
            4 | 5 => Event::owned(
                &lines::ONE_DIGIT,
                "One of the two digits seems to be {0}.",
                [digit, 0, 0, 0],
            ),
            _ => between(self.number, draws[1], draws[2]),
        };
        self.spend(hunch)
    }
    /// Thief's Tools: a range the first time, then one time in five.
    pub fn pick(&mut self, draws: [u64; 3]) -> Event {
        let tells = !self.picked || draws[0] % 100 < 20;
        self.picked = true;
        if tells {
            between(self.number, draws[1], draws[2])
        } else {
            NO_HINT
        }
    }
}

/// The caskets standing in the area (transient).
#[derive(Clone, Debug, Default)]
pub struct Field {
    standing: Vec<Casket>,
    /// The rows used and when each serves again.
    used: Vec<(u32, u64)>,
    /// The tens digit chosen for the number being entered.
    pub tens: Option<u8>,
}

impl Field {
    pub fn get(&self, id: u32) -> Option<&Casket> {
        self.standing.iter().find(|c| c.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Casket> {
        self.standing.iter_mut().find(|c| c.id == id)
    }
    /// A monster of `level` that hid a casket fell in `zone`: the casket,
    /// by the draws; none when every row is taken.
    pub fn defeat(
        &mut self,
        zone_id: u16,
        level: u8,
        now: u64,
        mut draw: impl FnMut() -> u64,
    ) -> Option<u32> {
        let z = zone(zone_id)?;
        self.used.retain(|(_, until)| now < *until);
        let brown = draw() % 100 < BROWN_PERCENT;
        let places = if brown { BLUE..PLACES } else { 0..BLUE };
        let id = places
            .map(|n| z.first + n)
            .find(|id| self.get(*id).is_none() && !self.used.iter().any(|(u, _)| u == id))?;
        const TEMPS: [usize; 12] = [1, 3, 1, 2, 1, 2, 1, 1, 3, 1, 2, 1];
        const ITEMS: [usize; 12] = [1, 4, 1, 3, 1, 1, 2, 1, 3, 1, 2, 1];
        let n = if brown { ITEMS } else { TEMPS }[(draw() % 12) as usize];
        let mut items: Vec<u16> = Vec::new();
        for _ in 0..n {
            let regional: Vec<u16> = z
                .regional
                .iter()
                .copied()
                .filter(|i| carried(true, *i))
                .collect();
            if brown && !regional.is_empty() && draw() % 100 < 5 {
                let own = regional[(draw() % regional.len() as u64) as usize];
                match items.first_mut() {
                    Some(first) => *first = own,
                    None => items.push(own),
                }
            } else {
                items.extend(z.pick(brown, level, draw()));
            }
        }
        if items.is_empty() {
            return None;
        }
        self.used.push((id, now + REUSE));
        self.standing.push(Casket {
            id,
            came: now,
            brown,
            lock: brown.then(|| Lock::new(10 + (draw() % 90) as u8, 4 + (draw() % 3) as u8)),
            opened: false,
            items,
        });
        Some(id)
    }
    /// Take casket `id` away.
    pub fn remove(&mut self, id: u32) {
        self.standing.retain(|c| c.id != id);
    }
    /// Those whose time is up go.
    pub fn tick(&mut self, now: u64) {
        self.standing.retain(|c| now < c.came + STAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draws(seed: u64) -> impl FnMut() -> u64 {
        let mut n = seed;
        move || {
            n = n.wrapping_add(1);
            crate::treasure::mix(n)
        }
    }

    #[test]
    fn every_zone_has_items_the_engine_carries() {
        assert_eq!(zones().count(), 60);
        // Powders, oils and juices are not temporary items of the engine's.
        for z in zones() {
            for level in [10, 80] {
                for brown in [false, true] {
                    let list = &z.list(brown, level).unwrap().items;
                    let held = list.iter().filter(|(i, _)| carried(brown, *i)).count();
                    assert!(
                        held * 2 > list.len(),
                        "zone {} brown {brown}: {held} of {}",
                        z.zone,
                        list.len()
                    );
                }
            }
        }
    }

    #[test]
    fn a_casket_comes_goes_and_frees_its_row() {
        let mut f = Field::default();
        let mut d = draws(1);
        let mut ids = std::collections::BTreeSet::new();
        // One finds no free row of its colour now and then.
        for _ in 0..500 {
            ids.extend(f.defeat(100, 5, 0, &mut d));
        }
        assert_eq!(ids.len(), PLACES as usize);
        assert!(ids.iter().all(|i| is_casket(100, *i)));
        assert_eq!(f.defeat(100, 5, 0, &mut d), None);
        f.tick(STAY);
        assert!(ids.iter().all(|i| f.get(*i).is_none()));
        assert_eq!(f.defeat(100, 5, STAY, &mut d), None);
        assert!(f.defeat(100, 5, REUSE, &mut d).is_some());
        // No casket in a town.
        assert_eq!(f.defeat(230, 5, REUSE, &mut d), None);
    }

    #[test]
    fn brown_ones_are_one_in_seven_and_locked() {
        let (mut brown, mut d) = (0, draws(7));
        for _ in 0..2000 {
            let mut f = Field::default();
            let id = f.defeat(100, 5, 0, &mut d).unwrap();
            let c = f.get(id).unwrap();
            assert_eq!(c.brown, c.lock.is_some());
            assert!(c.items.len() <= if c.brown { 4 } else { 3 });
            assert!(c.items.iter().all(|i| carried(c.brown, *i)));
            brown += usize::from(c.brown);
        }
        assert!((240..360).contains(&brown), "{brown}");
    }

    #[test]
    fn the_lock_tells_the_truth_and_runs_out() {
        for number in 10..=99u8 {
            // Halving on the hunches of the guesses finds it.
            let mut lock = Lock::new(number, 7);
            let (mut low, mut high) = (10u8, 99u8);
            loop {
                let guess = (low + high) / 2;
                match lock.guess(guess) {
                    Tried::Opened => break,
                    Tried::Hunch(e) if e.engine.contains("less") => high = guess - 1,
                    Tried::Hunch(_) => low = guess + 1,
                    Tried::Lost(..) => panic!("{number}"),
                }
            }
            // Each hunch once, and true.
            let mut lock = Lock::new(number, 8);
            for i in 0..7u64 {
                let Tried::Hunch(e) = lock.examine([i * 5, i, i * 3]) else {
                    panic!()
                };
                if e.engine.contains("greater than {0}") {
                    let n = i32::from(number);
                    // Ten and ninety-nine are the ends themselves.
                    assert!(e.n[0] <= n && n <= e.n[1], "{number} {:?}", e.n);
                }
            }
            assert_eq!(lock.examine([0; 3]), Tried::Hunch(NO_HINT));
            assert_eq!(lock.chances, 1);
            let wrong = if number == 50 { 51 } else { 50 };
            let Tried::Lost(_, told) = lock.guess(wrong) else {
                panic!()
            };
            assert_eq!(told.n[0], i32::from(number));
        }
    }
}
