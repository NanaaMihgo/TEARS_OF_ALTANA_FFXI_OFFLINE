//! The Strange Apparatus in eight dungeons: an Infinity Core and the chip
//! of its colour bring out a piece of Rune equipment, metal or crystals.
//!
//! **Behaviour** (LandSandBoat's strange apparatus script read as a
//! behaviour reference; data `content/lsb/strange-apparatus.tsv`):
//! - It takes an Infinity Core and its own chip for one prize.
//! - To one it does not know it gives two clusters of its element instead,
//!   every other time. A password made of the first three letters of the
//!   character's name makes it know the character
//!   for two days.
//!
//! **ENGINE-AUTHORED**: a row enters the password for the character, who
//! need not work it out or type it; two days of the Earth are
//! [`KNOWN`] Vana'diel days; a chip of another colour is refused, so the
//! elemental that would answer it does not come.
use super::{entity, num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/strange-apparatus.tsv");
pub const CORE: u16 = 1474;
/// Vana'diel days it knows a character.
pub const KNOWN: u32 = 50;
/// Clusters for one it does not know.
pub const CLUSTERS: u16 = 2;
const SITES: usize = 8;

#[derive(Clone, Debug)]
pub struct Site {
    pub zone: u16,
    pub id: u32,
    /// Before it, server frame (y down).
    pub at: [f32; 3],
    pub chip: u16,
    pub cluster: u16,
}

#[derive(Debug, Default)]
pub struct Table {
    pub sites: Vec<Site>,
    /// Share (per mille), item, count.
    pub prizes: Vec<(u16, u16, u16)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "strange-apparatus.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        match *f.as_slice() {
            ["site", zone, id, x, y, z, chip, cluster] => {
                let zone = num(T, n, zone)?;
                out.sites.push(Site {
                    zone,
                    id: entity(T, n, zone, id)?,
                    at: [num(T, n, x)?, num(T, n, y)?, num(T, n, z)?],
                    chip: num(T, n, chip)?,
                    cluster: num(T, n, cluster)?,
                });
            }
            ["prize", share, item, count] => {
                out.prizes
                    .push((num(T, n, share)?, num(T, n, item)?, num(T, n, count)?));
            }
            _ => return Err(format!("{T} line {n}: {f:?}")),
        }
    }
    let shares: u16 = out.prizes.iter().map(|p| p.0).sum();
    if out.sites.len() != SITES || shares != 1000 {
        return Err(format!("{T}: {} sites, {shares}", out.sites.len()));
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("strange-apparatus.tsv"))
}

/// The place of `id` in the table.
pub fn site(id: u32) -> Option<(usize, &'static Site)> {
    table().sites.iter().enumerate().find(|(_, s)| s.id == id)
}

impl Site {
    /// What comes out for `draw`; `known`: it knows the character.
    pub fn prize(&self, known: bool, draw: u64) -> (u16, u16) {
        if !known && draw >> 32 & 1 == 0 {
            return (self.cluster, CLUSTERS);
        }
        let mut at = (draw & 0xffff_ffff) % 1000;
        for (share, item, count) in &table().prizes {
            if at < u64::from(*share) {
                return (*item, *count);
            }
            at -= u64::from(*share);
        }
        (self.cluster, CLUSTERS)
    }
}

/// The day up to which each apparatus knows the character (0: it does not).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Known([u32; SITES]);

impl Known {
    pub fn knows(&self, site: usize, today: u32) -> bool {
        self.0
            .get(site)
            .is_some_and(|until| (today..=today + KNOWN).contains(until) && *until > 0)
    }
    pub fn learn(&mut self, site: usize, today: u32) {
        if let Some(until) = self.0.get_mut(site) {
            *until = today + KNOWN;
        }
    }
    pub fn encode(&self) -> Vec<u8> {
        self.0.iter().flat_map(|d| d.to_le_bytes()).collect()
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != SITES * 4 {
            return Err("strange apparatus extent".into());
        }
        let mut out = Self::default();
        for (d, c) in out.0.iter_mut().zip(b.as_chunks().0) {
            *d = u32::from_le_bytes(*c);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prizes_and_chips_are_carried() {
        let t = table();
        for i in t
            .prizes
            .iter()
            .map(|p| p.1)
            .chain(t.sites.iter().flat_map(|s| [s.chip, s.cluster]))
            .chain([CORE])
        {
            assert!(crate::helm::known_item(i), "{i}");
        }
        for s in &t.sites {
            // The orb battlefields' crates hold them.
            let mut won = crate::bcnm::table()
                .iter()
                .flat_map(|f| &f.loot)
                .flat_map(|g| &g.rows);
            assert!(won.any(|r| r.item == s.chip), "{}", s.chip);
        }
        assert!(crate::field_drops::yields(CORE));
    }

    #[test]
    fn a_stranger_gets_clusters_every_other_time() {
        let s = &table().sites[0];
        assert_eq!(s.prize(false, 0), (s.cluster, 2));
        assert_eq!(s.prize(true, 0), (17093, 1));
        assert_eq!(s.prize(false, 1 << 32), (17093, 1));
        assert_eq!(s.prize(true, 999), (931, 8));
        let mut k = Known::default();
        assert!(!k.knows(0, 0));
        k.learn(0, 10);
        assert!(k.knows(0, 60) && !k.knows(0, 61) && !k.knows(1, 20));
        assert_eq!(Known::decode(&k.encode()).unwrap(), k);
    }
}
