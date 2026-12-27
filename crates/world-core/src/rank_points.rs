//! Rank points: the bar a nation's missions fill and ask for.
//!
//! Data: `content/lsb/rank-points.tsv` (LandSandBoat, GPL-3.0-or-later).
//! Behaviour (LandSandBoat's `missions.lua` and `conquest.lua` read as a
//! behaviour reference; no code copied): the bar holds [`CAP`] points. A
//! completed mission adds its points; one that raises the rank empties the
//! bar. A nation's guard takes crystals for points from rank 2 on, and what
//! the full bar has no room for becomes conquest points. A mission is
//! offered once the bar holds what it needs.
//!
//! The bar rides in the conquest record (`crate::conquest::Record`).
//!
//! ENGINE-AUTHORED: a character from a build without the bar starts with
//! what the missions of its present rank would have given, or with what its
//! next mission and the one after it need when that is more, so none is held
//! back by the upgrade. A mission already accepted is never asked for points. San
//! d'Oria's repeated missions add none.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/rank-points.tsv");
/// The full bar.
pub const CAP: u16 = 4000;
/// The nations' missions in order (the owned mission numbers).
pub const MISSIONS: [&str; 20] = [
    "1-1", "1-2", "1-3", "2-1", "2-2", "2-3", "3-1", "3-2", "3-3", "4-1", "5-1", "5-2", "6-1",
    "6-2", "7-1", "7-2", "8-1", "8-2", "9-1", "9-2",
];

#[derive(Default)]
struct Table {
    need: [u16; 20],
    reward: [[u16; 20]; 3],
    crystals: Vec<(u16, u16)>,
}

fn parse(source: &str) -> Result<Table, String> {
    let mut t = Table::default();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("rank-points.tsv line {}", n + 1);
        let points = |s: &str| s.parse::<u16>().ok().filter(|p| *p <= CAP).ok_or_else(bad);
        let f: Vec<&str> = line.split('\t').collect();
        match f[..] {
            ["need", m, p] => t.need[index(m).ok_or_else(bad)?] = points(p)?,
            ["reward", nation, m, p] => {
                let nation = ["san-doria", "bastok", "windurst"]
                    .iter()
                    .position(|x| *x == nation)
                    .ok_or_else(bad)?;
                t.reward[nation][index(m).ok_or_else(bad)?] = points(p)?;
            }
            ["crystal", item, weight] => t.crystals.push((
                item.parse().map_err(|_| bad())?,
                weight.parse().ok().filter(|w| *w < 24).ok_or_else(bad)?,
            )),
            _ => return Err(bad()),
        }
    }
    Ok(t)
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/rank-points.tsv"))
}

/// Where mission `id` ("2-1") stands in [`MISSIONS`].
pub fn index(id: &str) -> Option<usize> {
    MISSIONS.iter().position(|m| *m == id)
}

/// The points mission `i` needs (0 for none).
pub fn need(i: usize) -> u16 {
    table().need.get(i).copied().unwrap_or(0)
}

/// Whether completing mission `i` raises the rank.
fn raises(i: usize) -> bool {
    MISSIONS.get(i + 1).map(|m| m.as_bytes()[0]) != Some(MISSIONS[i].as_bytes()[0])
}

/// The bar once mission `i` of `nation` (0 San d'Oria, 1 Bastok, 2
/// Windurst) is complete.
pub fn completed(bar: u16, nation: u8, i: usize) -> u16 {
    if raises(i) {
        return 0;
    }
    let reward = table().reward.get(usize::from(nation)).map_or(0, |r| r[i]);
    bar.saturating_add(reward).min(CAP)
}

/// The bar of a character from a build without one, `done` missions in:
/// what its rank's missions gave, or what the next one needs, and enough
/// for the one after it in the same rank (the next may be under way).
pub fn fair_start(nation: u8, done: usize) -> u16 {
    let earned = (0..done.min(MISSIONS.len())).fold(0, |bar, i| completed(bar, nation, i));
    let after = if done + 1 < MISSIONS.len() && !raises(done) {
        need(done + 1).saturating_sub(completed(0, nation, done))
    } else {
        0
    };
    earned.max(need(done)).max(after)
}

/// The crystals a guard takes, in table order.
pub fn crystals() -> impl Iterator<Item = u16> {
    table().crystals.iter().map(|(i, _)| *i)
}

/// What one `item` is worth at `rank` (`None`: no crystal, or rank 1).
pub fn worth(item: u16, rank: u8) -> Option<u16> {
    let (_, weight) = table().crystals.iter().find(|(i, _)| *i == item)?;
    (rank > 1).then(|| CAP / (u16::from(rank) * 12 - weight))
}

/// The bar drawn in ten marks, as every window shows it.
pub fn bar(points: u16) -> String {
    let full = usize::from(points.min(CAP)) * 10 / usize::from(CAP);
    format!("[{}{}]", "#".repeat(full), "-".repeat(10 - full))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_covers_the_missions_and_crystals() {
        assert_eq!(crystals().count(), 16);
        assert_eq!((0..3).map(need).sum::<u16>(), 0, "rank 1 needs none");
        assert_eq!(need(3), 672);
        // Three crystals open 2-1 (BG-Wiki, Bastok Mission 2-1, read
        // 2026-12-26: "3 crystals" are enough).
        assert_eq!(worth(4096, 2), Some(333));
        assert!((need(3)).div_ceil(333) <= 3);
        assert_eq!(worth(4102, 2), Some(500));
        assert_eq!(worth(4096, 1), None);
        assert_eq!(worth(4362, 2), None);
        for bad in [
            "need\t2-9\t1",
            "need\t2-1\t4001",
            "reward\tjeuno\t1-1\t1",
            "x",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn missions_fill_the_bar_and_a_rank_empties_it() {
        assert_eq!(completed(100, 1, 3), 300);
        assert_eq!(completed(3950, 1, 4), CAP);
        assert_eq!(completed(3950, 1, 5), 0);
        assert_eq!(completed(10, 1, 9), 0, "4-1 alone raises the rank");
        assert_eq!(completed(10, 1, 19), 0);
        // A Bastok character past 2-2: 450 earned, but 2-3 needs more.
        assert_eq!(fair_start(1, 5), need(5));
        for nation in 0..3 {
            for done in 0..=20 {
                let bar = fair_start(nation, done);
                assert!(bar >= need(done));
                if done < 19 {
                    let next = completed(bar, nation, done);
                    assert!(raises(done) || next >= need(done + 1));
                }
            }
        }
        assert_eq!(bar(0), "[----------]");
        assert_eq!(bar(1200), "[###-------]");
        assert_eq!(bar(CAP), "[##########]");
    }
}
