//! Guild points: a union representative takes the day's item of the guild
//! the character has a contract with, for points, and gives gear, tools,
//! furniture, bright crystals and the guild's key items for them.
//!
//! **Behaviour** (LandSandBoat's guild point scripts read as a behaviour
//! reference; data `content/lsb/guild-points.tsv`):
//! - A contract with one guild at a time, from the rank of Novice. Changing
//!   it ends the day's dealing.
//! - Each day a guild asks one item for each rank; each piece pays its
//!   points until the item's most for the day is reached.
//! - A reward asks a craft rank and points of its own guild.
//!
//! **ENGINE-AUTHORED**: the day is one of [`DAYS`] Vana'diel days (one Earth
//! day) and its item is drawn from the day's number and the character's rank
//! among those the engine carries; the representative's event is a menu; the
//! key items also stay for sale in the Synthesis menu for gil.
use super::{num, rows};
use crate::crafting::{Craft, CRAFTS};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/guild-points.tsv");
pub const DAYS: u32 = 25;
/// The rank a contract needs (Novice).
pub const CONTRACT: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    pub guild: u8,
    rank: u8,
    pattern: u8,
    pub item: u16,
    pub points: u16,
    pub most: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reward {
    /// `None`: every guild's.
    pub guild: Option<u8>,
    pub rank: u8,
    pub points: u32,
    pub item: u16,
}

#[derive(Debug, Default)]
pub struct Table {
    npcs: Vec<(u32, u8)>,
    pub wants: Vec<Want>,
    pub rewards: Vec<Reward>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "guild-points.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}");
        let guild = |s: &str| {
            num::<u8>(T, n, s)
                .ok()
                .filter(|g| usize::from(*g) < CRAFTS)
                .ok_or_else(bad)
        };
        match f[..] {
            ["npc", id, g] => out
                .npcs
                .push((u32::from_str_radix(id, 16).map_err(|_| bad())?, guild(g)?)),
            ["want", g, rank, pattern, item, points, most] => {
                let w = Want {
                    guild: guild(g)?,
                    rank: num(T, n, rank)?,
                    pattern: num(T, n, pattern)?,
                    item: num(T, n, item)?,
                    points: num(T, n, points)?,
                    most: num(T, n, most)?,
                };
                if w.points == 0 || w.item == 0 {
                    return Err(bad());
                }
                out.wants.push(w);
            }
            ["reward", g, rank, points, item] => out.rewards.push(Reward {
                guild: if g == "*" { None } else { Some(guild(g)?) },
                rank: num(T, n, rank)?,
                points: num(T, n, points)?,
                item: num(T, n, item)?,
            }),
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/guild-points.tsv"))
}

/// The guild union representative `id` speaks for.
pub fn representative(id: u32) -> Option<Craft> {
    let g = table().npcs.iter().find(|(n, _)| *n == id)?.1;
    Craft::decode(g).ok()
}

/// What `guild` asks of a character of `rank` on `day` (a Vana'diel day).
pub fn wanted(guild: Craft, rank: u8, day: u32) -> Option<&'static Want> {
    let g = guild.index() as u8;
    let day = day / DAYS;
    let row = u32::from(rank.clamp(3, 9)) + 1;
    let (asked, pattern) = (
        (day % row) as u8,
        (crate::treasure::mix(u64::from(day)) % 8) as u8,
    );
    let mut of: Vec<&Want> = table()
        .wants
        .iter()
        .filter(|w| w.guild == g && w.rank == asked && crate::helm::known_item(w.item))
        .collect();
    of.sort_by_key(|w| (w.pattern + 8 - pattern) % 8);
    of.first().copied()
}

/// The contract, the points of each guild and the day's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Points {
    /// The guild of the contract, and one (0 none).
    contract: u8,
    pub held: [u32; CRAFTS],
    day: u32,
    earned: u16,
    /// No more dealing on `day`: the guild was changed.
    barred: bool,
}

impl Points {
    pub fn contract(self) -> Option<Craft> {
        Craft::decode(self.contract.checked_sub(1)?).ok()
    }
    pub fn sign(&mut self, guild: Craft, day: u32) {
        let had = self.contract != 0;
        self.contract = guild.index() as u8 + 1;
        (self.day, self.earned, self.barred) = (day / DAYS, 0, had);
    }
    /// How many of today's item are still taken.
    pub fn room(self, want: &Want, day: u32) -> u16 {
        let (earned, barred) = if self.day == day / DAYS {
            (self.earned, self.barred)
        } else {
            (0, false)
        };
        if barred || earned >= want.most {
            0
        } else {
            (want.most - earned).div_ceil(want.points)
        }
    }
    /// `n` of today's item handed in; the points paid.
    pub fn hand_in(&mut self, want: &Want, n: u16, day: u32) -> u16 {
        let n = n.min(self.room(want, day));
        if n == 0 {
            return 0;
        }
        if self.day != day / DAYS {
            (self.day, self.earned, self.barred) = (day / DAYS, 0, false);
        }
        let paid = (u32::from(want.points) * u32::from(n)).min(u32::from(want.most - self.earned));
        self.earned += paid as u16;
        self.held[usize::from(want.guild)] += paid;
        paid as u16
    }
    pub fn validate(&self) -> Result<(), String> {
        (usize::from(self.contract) <= CRAFTS)
            .then_some(())
            .ok_or_else(|| "guild contract".into())
    }
    pub fn encode(self) -> Vec<u8> {
        let mut out = vec![self.contract, u8::from(self.barred)];
        for v in self.held {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.day.to_le_bytes());
        out.extend_from_slice(&self.earned.to_le_bytes());
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 2 + 4 * CRAFTS + 6 {
            return Err("guild points section".into());
        }
        let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let mut held = [0; CRAFTS];
        for (i, v) in held.iter_mut().enumerate() {
            *v = word(2 + 4 * i);
        }
        let end = 2 + 4 * CRAFTS;
        Ok(Self {
            contract: b[0],
            barred: b[1] != 0,
            held,
            day: word(end),
            earned: u16::from_le_bytes([b[end + 4], b[end + 5]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guild_asks_an_item_every_day_at_every_rank() {
        for c in Craft::ALL {
            for rank in 0..=10 {
                for day in 0..40 {
                    assert!(wanted(c, rank, day * DAYS).is_some(), "{c:?} {rank} {day}");
                }
            }
        }
    }

    #[test]
    fn most_rewards_are_carried() {
        let t = table();
        let missing: Vec<u16> = t
            .rewards
            .iter()
            .map(|r| r.item)
            .filter(|i| !crate::helm::known_item(*i))
            .collect();
        assert!(
            missing.len() * 2 < t.rewards.len(),
            "{} of {}: {missing:?}",
            missing.len(),
            t.rewards.len()
        );
    }

    #[test]
    fn the_day_has_a_most_and_a_change_of_guild_ends_it() {
        let want = Want {
            guild: 1,
            rank: 3,
            pattern: 0,
            item: 1,
            points: 30,
            most: 100,
        };
        let mut p = Points::default();
        p.sign(Craft::Woodworking, 25);
        assert_eq!(p.room(&want, 25), 4);
        assert_eq!(p.hand_in(&want, 2, 25), 60);
        assert_eq!(p.hand_in(&want, 9, 26), 40);
        assert_eq!(p.hand_in(&want, 1, 49), 0);
        assert_eq!(p.hand_in(&want, 1, 50), 30, "the next day");
        assert_eq!(p.held[1], 130);
        assert_eq!(Points::decode(&p.encode()).unwrap(), p);
        p.sign(Craft::Smithing, 50);
        assert_eq!(p.room(&want, 50), 0);
        assert_eq!(p.room(&want, 75), 4);
        p.validate().unwrap();
    }
}
