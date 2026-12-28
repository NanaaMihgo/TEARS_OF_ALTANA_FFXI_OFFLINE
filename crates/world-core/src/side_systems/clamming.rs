//! Clamming in Bibiki Bay: Toh Zonikki lends a kit for 500 gil and its
//! bucket is filled at the clamming points of the island.
//!
//! **Behaviour** (LandSandBoat's clamming logic read as a behaviour
//! reference; data `content/lsb/clamming.tsv`):
//! - The bucket holds 50 ponzes. Within 5 of its size she offers one 50
//!   larger, up to 200.
//! - A dig finds one thing of the point's list by weight and puts it in the
//!   bucket; the next dig waits ten seconds. More than the bucket holds
//!   breaks it and all in it is lost; a bucket of 200 breaks one dig in ten
//!   whatever it holds (five in a hundred with the gear for it).
//! - She takes the kit back and hands over what the bucket holds; what does
//!   not fit in the bag waits with her.
//!
//! **ENGINE-AUTHORED**: the kit and its bucket are kept with the character
//! (LandSandBoat loses the contents on leaving the area); her event and the
//! point's question are menus. The points' own weights with improved
//! results gear are left out.
use super::{entity, num, rows};
use crate::owned_text::Line;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/clamming.tsv");
pub const ZONE: u16 = 4;
/// Toh Zonikki (owned row; `lsb_npcs`).
pub const KEEPER: u32 = 0x0100_413f;
pub const PRICE: u32 = 500;
pub const SMALLEST: u16 = 50;
pub const LARGEST: u16 = 200;
/// Ten seconds between digs.
pub const WAIT: u64 = 10 * 60;

/// The owned lines, by Bibiki Bay's message numbers.
pub mod lines {
    use super::Line;
    const fn l(message: u32, values: u8) -> Line {
        Line::new(4, message, values)
            .anchored(7251, "You cannot collect any clams with a broken bucket!")
    }
    pub static WELCOME: Line = l(7224, 1);
    pub static ENOUGH: Line = l(7234, 0);
    pub static NO_ROOM: Line = l(7238, 0);
    pub static READY: Line = l(7239, 0);
    pub static BUSTED: Line = l(7241, 0);
    pub static LITTERED: Line = l(7247, 0);
    pub static BROKEN: Line = l(7251, 0);
    pub static DUG: Line = l(7252, 0);
    pub static JUMPS: Line = l(7263, 0);
}

#[derive(Clone, Debug)]
pub struct Point {
    pub id: u32,
    /// Server frame (y down).
    pub spot: [f32; 3],
    list: Vec<(u16, u16)>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub points: Vec<Point>,
    weights: Vec<(u16, u16)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "clamming.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}");
        match f[..] {
            ["weight", item, ponzes] => out.weights.push((num(T, n, item)?, num(T, n, ponzes)?)),
            ["point", id, x, y, z, list] => out.points.push(Point {
                id: entity(T, n, ZONE, id)?,
                spot: [num(T, n, x)?, num(T, n, y)?, num(T, n, z)?],
                list: list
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
    if out
        .points
        .iter()
        .flat_map(|p| &p.list)
        .any(|(i, w)| *w == 0 || !out.weights.iter().any(|(k, _)| k == i))
    {
        return Err(format!("{T}: an item without a weight"));
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/clamming.tsv"))
}

pub fn point(id: u32) -> Option<&'static Point> {
    table().points.iter().find(|p| p.id == id)
}

/// What came of a dig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dug {
    Found(u16),
    /// Found, but too heavy: the bucket broke.
    Broke(u16),
    /// Something jumped into the bucket.
    Jumped,
}

/// The kit in hand, its bucket, and what she still owes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kit {
    /// The bucket's size; 0 without a kit.
    pub size: u16,
    pub weight: u16,
    pub broken: bool,
    /// (item, count): in the bucket, or without a kit owed.
    pub items: Vec<(u16, u16)>,
}

impl Kit {
    pub fn new() -> Self {
        Self {
            size: SMALLEST,
            ..Self::default()
        }
    }
    /// Whether she offers the next size.
    pub fn grows(&self) -> bool {
        self.size > 0 && !self.broken && self.size < LARGEST && self.weight + 5 >= self.size
    }
    /// Dig at `point`; `None` without a whole bucket.
    pub fn dig(
        &mut self,
        point: &Point,
        incident: u64,
        mut draw: impl FnMut() -> u64,
    ) -> Option<Dug> {
        if self.size == 0 || self.broken {
            return None;
        }
        if self.size == LARGEST && draw() % 100 < incident {
            self.broken = true;
            self.items.clear();
            return Some(Dug::Jumped);
        }
        let held = || {
            point
                .list
                .iter()
                .filter(|(i, _)| crate::helm::known_item(*i))
        };
        let total: u64 = held().map(|(_, w)| u64::from(*w)).sum();
        let mut left = draw() % total.max(1);
        let item = held()
            .find(|(_, w)| {
                let here = left < u64::from(*w);
                left = left.saturating_sub(u64::from(*w));
                here
            })?
            .0;
        let ponzes = table().weights.iter().find(|(i, _)| *i == item)?.1;
        self.weight += ponzes;
        if self.weight > self.size {
            self.broken = true;
            self.items.clear();
            return Some(Dug::Broke(item));
        }
        match self.items.iter_mut().find(|(i, _)| *i == item) {
            Some((_, n)) => *n += 1,
            None => self.items.push((item, 1)),
        }
        Some(Dug::Found(item))
    }
    pub fn validate(&self) -> Result<(), String> {
        (self.size <= LARGEST
            && self.size.is_multiple_of(SMALLEST)
            && self.items.len() <= 64
            && self.items.iter().all(|(i, n)| *i != 0 && *n != 0))
        .then_some(())
        .ok_or_else(|| "clamming kit".into())
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.size, self.weight, u16::from(self.broken)] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for (i, n) in &self.items {
            out.extend_from_slice(&i.to_le_bytes());
            out.extend_from_slice(&n.to_le_bytes());
        }
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() < 6 || !(b.len() - 6).is_multiple_of(4) {
            return Err("clamming section".into());
        }
        let v: Vec<u16> = b
            .as_chunks()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        Ok(Self {
            size: v[0],
            weight: v[1],
            broken: v[2] != 0,
            items: v[3..].as_chunks().0.iter().map(|&[i, n]| (i, n)).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_find_is_carried() {
        let t = table();
        assert_eq!(t.points.len(), 8);
        let missing: Vec<u16> = t
            .weights
            .iter()
            .map(|(i, _)| *i)
            .filter(|i| !crate::helm::known_item(*i))
            .collect();
        assert!(missing.len() <= 2, "{missing:?}");
    }

    #[test]
    fn a_bucket_fills_grows_and_breaks() {
        let mut n = 0u64;
        let mut draw = || {
            n += 1;
            crate::treasure::mix(n)
        };
        let (mut grew, mut broke) = (0, 0);
        for _ in 0..200 {
            let mut kit = Kit::new();
            loop {
                let before = kit.weight;
                match kit.dig(&table().points[0], 10, &mut draw).unwrap() {
                    Dug::Found(_) => assert!(kit.weight > before && kit.weight <= kit.size),
                    Dug::Broke(_) | Dug::Jumped => {
                        assert!(kit.broken && kit.items.is_empty());
                        broke += 1;
                        break;
                    }
                }
                assert_eq!(Kit::decode(&kit.encode()).unwrap(), kit);
                kit.validate().unwrap();
                if kit.grows() {
                    kit.size += SMALLEST;
                    grew += 1;
                }
            }
            assert!(kit.dig(&table().points[0], 10, &mut draw).is_none());
        }
        assert_eq!(broke, 200);
        assert!(grew > 0);
    }
}
