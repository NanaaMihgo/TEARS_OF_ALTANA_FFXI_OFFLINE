//! Unappraised items: what the Ancient Lockbox of an Assault and Nyzul
//! Isle's notorious monsters give, and what Drahbah of Aht Urhgan Whitegate
//! says it is.
//!
//! **Behaviour** (LandSandBoat's appraisal script read as a behaviour
//! reference; data `content/lsb/appraisal.tsv`): an unappraised item
//! remembers the mission or the monster it came from; for 500 gil it turns
//! into one of that origin's things.
//!
//! **ENGINE-AUTHORED**: the origins ride in a list beside the save, not in
//! the item: of two alike, the one found first is appraised first, and one
//! whose origin is not known is taken for any of its kind's. The lockbox of
//! a mission LandSandBoat has no list for gives a ??? Box in two of five,
//! else another kind that mission's origin knows; and a
//! notorious monster whose kind of item has no list at all leaves a ??? Box.
use super::{num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/appraisal.tsv");
pub const GIL: u32 = 500;
/// Drahbah.
pub const APPRAISER: (u16, u32) = (50, 0x0103_2086);
const BOX: u16 = 2286;
/// The most origins remembered (the oldest go).
const MOST: usize = 200;

#[derive(Debug, Default)]
pub struct Table {
    /// A notorious monster of Nyzul Isle, its origin and what it leaves.
    nyzul: Vec<(u32, u8, Vec<u16>)>,
    /// Unappraised item, origin, weight, result.
    results: Vec<(u16, u8, u16, u16)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "appraisal.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        match *f.as_slice() {
            ["nyzul", id, origin, items] => out.nyzul.push((
                super::entity(T, n, crate::landscapes::NYZUL_ISLE, id)?,
                num(T, n, origin)?,
                items
                    .split(',')
                    .map(|i| num(T, n, i))
                    .collect::<Result<_, _>>()?,
            )),
            ["result", item, origin, weight, result] => out.results.push((
                num(T, n, item)?,
                num(T, n, origin)?,
                num(T, n, weight)?,
                num(T, n, result)?,
            )),
            _ => return Err(format!("{T} line {n}: {f:?}")),
        }
    }
    if out.results.is_empty() || out.results.iter().any(|r| r.2 == 0) {
        return Err(format!("{T} is not whole"));
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("appraisal.tsv"))
}

/// The unappraised kinds, by id.
pub fn kinds() -> &'static [u16] {
    static T: OnceLock<Vec<u16>> = OnceLock::new();
    T.get_or_init(|| {
        let mut v: Vec<u16> = table().results.iter().map(|r| r.0).collect();
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// Everything an unappraised item can turn out to be.
pub fn results() -> impl Iterator<Item = u16> {
    table().results.iter().map(|r| r.3)
}

/// What the lockbox of Assault mission `mission` holds when its own list is
/// not known (`None`: that origin knows nothing).
pub fn lockbox(mission: u8, draw: u64) -> Option<u16> {
    let mut of: Vec<u16> = table()
        .results
        .iter()
        .filter(|r| r.1 == mission)
        .map(|r| r.0)
        .collect();
    of.sort_unstable();
    of.dedup();
    let boxed = of.contains(&BOX);
    let others: Vec<u16> = of.into_iter().filter(|i| *i != BOX).collect();
    if others.is_empty() || (boxed && draw % 5 < 2) {
        return boxed.then_some(BOX);
    }
    others.get((draw >> 8) as usize % others.len()).copied()
}

/// What notorious monster `id` of Nyzul Isle leaves: the item and its
/// origin.
pub fn nyzul(id: u32, draw: u64) -> Option<(u16, u8)> {
    let row = table().nyzul.iter().find(|r| r.0 == id)?;
    let item = *row.2.get(draw as usize % row.2.len().max(1))?;
    let item = if kinds().contains(&item) { item } else { BOX };
    Some((item, row.1))
}

/// What `item` of `origin` turns out to be.
pub fn result(item: u16, origin: Option<u8>, draw: u64) -> Option<u16> {
    let of = |o: Option<u8>| {
        let list: Vec<_> = table()
            .results
            .iter()
            .filter(|r| r.0 == item && o.is_none_or(|o| r.1 == o))
            .collect();
        let all: u64 = list.iter().map(|r| u64::from(r.2)).sum();
        let mut at = draw.checked_rem(all)?;
        for r in list {
            if at < u64::from(r.2) {
                return Some(r.3);
            }
            at -= u64::from(r.2);
        }
        None
    };
    of(origin).or_else(|| of(None))
}

/// Where the unappraised items came from, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins(Vec<(u16, u8)>);

impl Origins {
    pub fn found(&mut self, item: u16, origin: u8) {
        if self.0.len() >= MOST {
            self.0.remove(0);
        }
        self.0.push((item, origin));
    }
    /// The first origin of `item`, no longer remembered.
    pub fn take(&mut self, item: u16) -> Option<u8> {
        let at = self.0.iter().position(|o| o.0 == item)?;
        Some(self.0.remove(at).1)
    }
    pub fn encode(&self) -> Vec<u8> {
        self.0
            .iter()
            .flat_map(|(i, o)| [i.to_le_bytes()[0], i.to_le_bytes()[1], *o])
            .collect()
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if !b.len().is_multiple_of(3) || b.len() > MOST * 3 {
            return Err("appraisal extent".into());
        }
        let list: Vec<_> = b
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| (u16::from_le_bytes([c[0], c[1]]), c[2]))
            .collect();
        if list.iter().any(|(i, _)| !kinds().contains(i)) {
            return Err("appraisal item".into());
        }
        Ok(Self(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_and_result_is_carried() {
        assert_eq!(kinds().len(), 14);
        for i in kinds()
            .iter()
            .copied()
            .chain(table().results.iter().map(|r| r.3))
        {
            assert!(crate::helm::known_item(i), "{i}");
        }
        // Everything Nyzul Isle leaves can be appraised.
        for (id, origin, items) in &table().nyzul {
            assert!(crate::nyzul::mob(*id).is_some(), "{id:#x}");
            for draw in 0..items.len() as u64 {
                // One origin has no list: any of the kind's serves.
                let (i, _) = nyzul(*id, draw).unwrap();
                assert!(result(i, Some(*origin), 1).is_some(), "{i} of {origin}");
            }
        }
    }

    #[test]
    fn a_lockbox_gives_what_its_mission_knows() {
        assert_eq!(lockbox(1, 0), Some(BOX));
        assert_eq!(lockbox(1, 4), Some(2278));
        assert_eq!(lockbox(7, 0), Some(2190));
        assert_eq!(lockbox(50, 0), None);
    }

    #[test]
    fn the_first_found_is_appraised_first() {
        let mut o = Origins::default();
        o.found(2278, 1);
        o.found(2278, 11);
        assert_eq!(Origins::decode(&o.encode()).unwrap(), o);
        assert_eq!(o.take(2278), Some(1));
        assert_eq!(o.take(2278), Some(11));
        assert_eq!(o.take(2278), None);
        assert!(result(2278, None, 7).is_some());
        assert!(result(2278, Some(200), 7).is_some());
        assert!(Origins::decode(&[1, 0, 1]).is_err());
    }
}
