//! re848: the story reward medicines kept beside the save
//! (`inventory::Item::kept_beside`): the Elixir (Perils of the Griffon) and
//! the Hi-Elixir (The Tigress Stirs).
//!
//! `content/lsb/kept-uses.tsv` holds LandSandBoat's `item_usable` rows and
//! the share of maximum HP and MP each script restores. They are used from
//! the Items window (`authority::item_use_command`: the medicine intent, so
//! the request protocol does not change), refused while HP and MP are both
//! full, and restore at once: **ENGINE-AUTHORED** timing (LandSandBoat's
//! activation column is kept in the table; the engine's medicine channel and
//! its saved timers are not used, so no save record changes). The amount is
//! added as LandSandBoat's `addHP`/`addMP` (no healing modifiers).
use crate::inventory::Item;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/kept-uses.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub name: &'static str,
    /// LandSandBoat's `validTargets` (1: the user).
    pub target: u8,
    /// LandSandBoat's `activation` column, as given.
    pub activation: u8,
    pub hp_percent: u8,
    pub mp_percent: u8,
}

impl Row {
    /// The HP and MP restored for these maximums (whole points, rounded
    /// down).
    pub fn amounts(self, max_hp: u16, max_mp: u16) -> (u16, u16) {
        let share = |max: u16, p: u8| (u32::from(max) * u32::from(p) / 100) as u16;
        (
            share(max_hp, self.hp_percent),
            share(max_mp, self.mp_percent),
        )
    }
}

fn parse() -> Result<Vec<Row>, String> {
    let mut lines = SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next() != Some("id\tname\ttarget\tactivation\thp_percent\tmp_percent") {
        return Err("Invalid kept use header".into());
    }
    let mut out: Vec<Row> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 6 {
            return Err("Invalid kept use row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u32>()
                .map_err(|_| format!("Invalid kept use number: {line}"))
        };
        let row = Row {
            item: Item::decode(n(0)?)?,
            name: f[1],
            target: n(2)? as u8,
            activation: n(3)? as u8,
            hp_percent: n(4)? as u8,
            mp_percent: n(5)? as u8,
        };
        if !row.item.kept_beside()
            || row.target != 1
            || row.hp_percent > 100
            || row.mp_percent > 100
            || row.hp_percent + row.mp_percent == 0
            || crate::kept_gear::is_gear(row.item)
            || out.iter().any(|r| r.item == row.item)
        {
            return Err(format!("Invalid kept use row {}", row.name));
        }
        out.push(row);
    }
    Ok(out)
}

pub fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse().expect("bundled kept use table"))
}
pub fn row(item: Item) -> Option<Row> {
    rows().iter().copied().find(|r| r.item == item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_elixirs_restore_their_lsb_share_of_hp_and_mp() {
        assert_eq!(rows().len(), 2);
        let elixir = row(Item::Elixir).unwrap();
        assert_eq!((elixir.hp_percent, elixir.mp_percent), (25, 25));
        assert_eq!(elixir.amounts(403, 98), (100, 24));
        let hi = row(Item::HiElixir).unwrap();
        assert_eq!(hi.amounts(403, 98), (201, 49));
        assert!(row(Item::FullmetalBullet).is_none());
    }
}
