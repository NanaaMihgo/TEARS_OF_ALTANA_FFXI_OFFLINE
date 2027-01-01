//! Porter Moogles: a storage slip keeps the pieces of its list, one of
//! each, off the character's hands.
//!
//! **Behaviour** (LandSandBoat's Porter Moogle script read as a behaviour
//! reference; data `content/lsb/porter-slips.tsv`): 28 slips at 1,000 gil
//! each; a slip takes one of each item on its list and gives it back.
//!
//! **ENGINE-AUTHORED**: the slips bought are remembered rather than carried,
//! and the moogle takes every piece the character carries that a slip lists
//! and does not hold yet; the slips' own events are menus.
use super::{num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/porter-slips.tsv");
pub const PRICE: u32 = 1000;
pub const NAME: &str = "Porter Moogle";

pub fn parse(source: &'static str) -> Result<Vec<Vec<u16>>, String> {
    const T: &str = "porter-slips.tsv";
    let mut out: Vec<Vec<u16>> = Vec::new();
    for (n, f) in rows(source) {
        let ["slip", number, items] = f[..] else {
            return Err(format!("{T} line {n}"));
        };
        if num::<usize>(T, n, number)? != out.len() + 1 {
            return Err(format!("{T} line {n}: out of order"));
        }
        out.push(
            items
                .split(',')
                .map(|i| num(T, n, i))
                .collect::<Result<_, _>>()?,
        );
    }
    Ok(out)
}

/// The slips' lists, slip 1 first.
pub fn slips() -> &'static [Vec<u16>] {
    static TABLE: OnceLock<Vec<Vec<u16>>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/porter-slips.tsv"))
}

/// The slip that lists `item` (from 0).
pub fn slip_of(item: u16) -> Option<u8> {
    slips()
        .iter()
        .position(|s| s.contains(&item))
        .map(|i| i as u8)
}

/// The slips held (a bit each) and the pieces on them, ascending.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slips {
    pub held: u32,
    pub stored: Vec<u16>,
}

impl Slips {
    pub fn has(&self, slip: u8) -> bool {
        self.held & (1 << slip) != 0
    }
    /// Whether `item` can go on a slip held now.
    pub fn takes(&self, item: u16) -> bool {
        slip_of(item).is_some_and(|s| self.has(s)) && self.stored.binary_search(&item).is_err()
    }
    pub fn store(&mut self, item: u16) -> bool {
        if !self.takes(item) {
            return false;
        }
        if let Err(at) = self.stored.binary_search(&item) {
            self.stored.insert(at, item);
        }
        true
    }
    pub fn retrieve(&mut self, item: u16) -> bool {
        self.stored
            .binary_search(&item)
            .map(|at| self.stored.remove(at))
            .is_ok()
    }
    /// Whether `item` is on one of them.
    pub fn holds(&self, item: u16) -> bool {
        self.stored.binary_search(&item).is_ok()
    }
    /// The pieces on `slip`, in its order.
    pub fn on(&self, slip: u8) -> impl Iterator<Item = u16> + '_ {
        slips()
            .get(usize::from(slip))
            .into_iter()
            .flatten()
            .copied()
            .filter(|i| self.stored.binary_search(i).is_ok())
    }
    pub fn validate(&self) -> Result<(), String> {
        (self.held >> slips().len() == 0 && self.stored.windows(2).all(|w| w[0] < w[1]))
            .then_some(())
            .ok_or_else(|| "storage slips".into())
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.held.to_le_bytes().to_vec();
        for i in &self.stored {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() < 4 || !b.len().is_multiple_of(2) {
            return Err("storage slip section".into());
        }
        Ok(Self {
            held: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            stored: b[4..]
                .as_chunks()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_keeps_one_of_each_piece() {
        assert_eq!(slips().len(), 28);
        assert!(slips().iter().all(|s| (1..=192).contains(&s.len())));
        let item = slips()[2][0];
        let mut s = Slips::default();
        assert!(!s.store(item), "no slip");
        s.held |= 1 << 2;
        assert!(s.store(item) && !s.store(item));
        assert_eq!(s.on(2).collect::<Vec<_>>(), [item]);
        s.validate().unwrap();
        assert_eq!(Slips::decode(&s.encode()).unwrap(), s);
        assert!(s.retrieve(item) && !s.retrieve(item));
        s.held = 1 << 28;
        assert!(s.validate().is_err());
    }

    #[test]
    fn the_whole_store_fits_a_record() {
        let all: usize = slips().iter().map(Vec::len).sum();
        assert!(all * 2 + 4 <= usize::from(u16::MAX));
    }
}
