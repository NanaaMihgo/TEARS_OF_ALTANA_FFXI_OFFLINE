//! The Brigand's Chart, the Pirate's Chart, and Zaldon of Selbina, who opens
//! the fish they are found in.
//!
//! **Behaviour** (LandSandBoat's chart scripts and its Inside the Belly
//! quest read as a behaviour reference; data `content/lsb/charts.tsv`):
//! - Zaldon takes one fish at a time from a character of fishing skill 30 or
//!   more: he pays its worth, and now and then something was inside.
//! - The Brigand's Chart, given back to the sea at Buburimu Peninsula's
//!   ???, holds the character at level 20 for 180 seconds. What is fished
//!   up at the shimmering point meanwhile are Jade Etuis, one thing in each,
//!   five at most; from the fourth on every other one has the Penguin Ring
//!   and three Yellow Globes, and ends it.
//! - The Pirate's Chart, given back at the Valkurm Dunes' ??? by a party of
//!   three or fewer, holds them at level 20. After 50 seconds, in which the
//!   character must stay within 10 yalms, three monsters rise from the sea;
//!   when they have all fallen within 10 minutes, a Barnacled Box is left:
//!   one thing of each of its four groups, the last the Albatross Ring.
//!
//! **ENGINE-AUTHORED**: the ??? itself is the shimmering point; a cast there
//! is a row (rod and bait in hand, [`CAST`] ticks between two; one in four
//! brings up nothing, where the original hooks a pugil) and opens the etui
//! at once; Zaldon does not ask for his earlier quest; the box is opened at
//! the ???; the three hold their single-hour abilities back; what the scenes
//! say is left out but for the chill's lines.
use super::{entity, num, rows};
use crate::owned_text::Line;
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/charts.tsv");
pub const BRIGAND: u16 = 1873;
pub const PIRATE: u16 = 1874;
pub const PENGUIN_RING: u16 = 15556;
pub const YELLOW_GLOBE: (u16, u16) = (4403, 3);
pub const LEVEL_CAP: u8 = 20;
/// Ticks: the brigand's time and one cast in it.
pub const BRIGAND_TIME: u64 = 180 * 60;
pub const CAST: u64 = 20 * 60;
pub const ETUIS: u8 = 5;
/// Ticks: the chill before the monsters, the fight, the box's stay.
pub const CHILL: u64 = 50 * 60;
pub const FIGHT: u64 = 600 * 60;
pub const BOX_STAYS: u64 = 180 * 60;
/// How far one may stray while it is chill, and the companions one may have.
pub const REACH: f32 = 10.;
pub const COMPANIONS: usize = 2;
/// Zaldon, and the skill he asks for.
pub const ZALDON: (u16, u32) = (248, 0x010f_8017);
pub const SKILL: u8 = 30;
/// The two ??? (the client's rows, one below LandSandBoat's), server frame (y down): Buburimu Peninsula, Valkurm Dunes.
pub const SPOTS: [(u16, u32, [f32; 3]); 2] = [
    (118, 0x0107_6282, [-87.5, 20., -330.9]),
    (103, 0x0106_727b, [-168.6, 4., -131.4]),
];

pub mod lines {
    use super::Line;
    const TALLY: &str = "Tallying conquest results...";
    pub static BRIGAND_RETURNED: Line = Line::new(118, 7850, 1).anchored(7107, TALLY);
    pub static PIRATE_RETURNED: Line = Line::new(103, 7825, 1).anchored(7094, TALLY);
    pub static CHILL: Line = Line::new(103, 7742, 0).anchored(7094, TALLY);
    pub static STRAYED: Line = Line::new(103, 7863, 0).anchored(7094, TALLY);
}

#[derive(Clone, Debug)]
pub struct Mob {
    pub id: u32,
    pub name: &'static str,
    pub at: Vec3,
    pub level: u8,
    pub model: u16,
}

#[derive(Clone, Debug)]
pub struct Fish {
    pub item: u16,
    pub gil: u32,
    /// Chance (per mille), item, least and most.
    pub inside: Vec<(u16, u16, u16, u16)>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub mobs: Vec<Mob>,
    pub etui: Vec<(u32, u16)>,
    /// Group, weight, item.
    pub boxed: Vec<(u8, u32, u16)>,
    pub fish: Vec<Fish>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "charts.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}: {f:?}");
        match *f.as_slice() {
            ["mob", id, name, x, y, z, level, model] => {
                let axis = |s| num::<f32>(T, n, s);
                out.mobs.push(Mob {
                    id: entity(T, n, SPOTS[1].0, id)?,
                    name,
                    at: Vec3::new(axis(x)?, -axis(y)?, axis(z)?),
                    level: num(T, n, level)?,
                    model: num(T, n, model)?,
                });
            }
            ["etui", weight, item] => out.etui.push((num(T, n, weight)?, num(T, n, item)?)),
            ["box", group, weight, item] => {
                out.boxed
                    .push((num(T, n, group)?, num(T, n, weight)?, num(T, n, item)?));
            }
            ["fish", item, gil] => out.fish.push(Fish {
                item: num(T, n, item)?,
                gil: num(T, n, gil)?,
                inside: Vec::new(),
            }),
            ["inside", chance, item, least, most] => {
                let row = (
                    num(T, n, chance)?,
                    num(T, n, item)?,
                    num(T, n, least)?,
                    num(T, n, most)?,
                );
                if row.2 == 0 || row.2 > row.3 {
                    return Err(bad());
                }
                out.fish.last_mut().ok_or_else(bad)?.inside.push(row);
            }
            _ => return Err(bad()),
        }
    }
    if out.mobs.len() != 3 || out.etui.is_empty() || out.boxed.is_empty() {
        return Err(format!("{T} is not whole"));
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("charts.tsv"))
}

/// The one of `list` that `draw` falls on, by weight.
fn weighted(list: impl Iterator<Item = (u32, u16)> + Clone, draw: u64) -> Option<u16> {
    let all: u64 = list.clone().map(|l| u64::from(l.0)).sum();
    let mut at = draw.checked_rem(all)?;
    for (w, item) in list {
        if at < u64::from(w) {
            return Some(item);
        }
        at -= u64::from(w);
    }
    None
}

impl Fish {
    /// What was inside for `draw`, and how many.
    pub fn found(&self, draw: u64) -> Option<(u16, u16)> {
        let mut at = (draw % 1000) as u16;
        for (chance, item, least, most) in &self.inside {
            if at < *chance {
                let more = (draw >> 32) as u16 % (most - least + 1);
                return Some((*item, least + more));
            }
            at -= chance;
        }
        None
    }
}

/// Jade Etui number `n` (0 the first): what it holds, and whether it was the
/// last.
pub fn etui(n: u8, draw: u64) -> (Vec<(u16, u16)>, bool) {
    if n >= 3 && draw >> 40 & 1 == 1 {
        return (vec![(PENGUIN_RING, 1), YELLOW_GLOBE], true);
    }
    let one = weighted(table().etui.iter().copied(), draw & 0xffff_ffff);
    (one.map(|i| (i, 1)).into_iter().collect(), n + 1 >= ETUIS)
}

/// The Barnacled Box: one thing of each group.
pub fn barnacled_box(mut draw: impl FnMut() -> u64) -> Vec<u16> {
    let t = table();
    (1..=4)
        .filter_map(|g| {
            let group = t.boxed.iter().filter(move |b| b.0 == g).map(|b| (b.1, b.2));
            weighted(group, draw())
        })
        .collect()
}

/// The three as quest monsters (`crate::quest_spawns`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    table().mobs.iter().map(|m| crate::quest_spawns::Spawn {
        zone: SPOTS[1].0,
        id: m.id,
        name: m.name.to_owned(),
        at: m.at,
        levels: (m.level, m.level),
        model: m.model,
        caller: crate::quest_spawns::Caller::Chart,
        troop: false,
    })
}

/// A chart given back (session state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// Until; the next cast; the etuis opened.
    Brigand { until: u64, cast: u64, opened: u8 },
    /// The monsters come at `at`.
    Chill { at: u64 },
    /// Until; the fallen, by bit; the three have joined the area.
    Fight {
        until: u64,
        fallen: u8,
        joined: bool,
    },
    /// The box is there until.
    Box { until: u64 },
}

impl Run {
    pub fn zone(&self) -> u16 {
        match self {
            Self::Brigand { .. } => SPOTS[0].0,
            _ => SPOTS[1].0,
        }
    }
    /// The level cap ends when the box is there.
    pub fn capped(&self) -> bool {
        !matches!(self, Self::Box { .. })
    }
    /// Monster `id` stands.
    pub fn up(&self, id: u32) -> bool {
        matches!(self, Self::Fight { fallen, .. }
            if table().mobs.iter().position(|m| m.id == id).is_some_and(|i| fallen & 1 << i == 0))
    }
    /// Monster `id` fell; `true` when it was the last.
    pub fn defeat(&mut self, id: u32, now: u64) -> bool {
        if !self.up(id) {
            return false;
        }
        if let (Self::Fight { fallen, .. }, Some(i)) =
            (&mut *self, table().mobs.iter().position(|m| m.id == id))
        {
            *fallen |= 1 << i;
        }
        let last = !table().mobs.iter().any(|m| self.up(m.id));
        if last {
            *self = Self::Box {
                until: now + BOX_STAYS,
            };
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_charts_and_the_fish_give_is_carried() {
        let t = table();
        let all = t
            .etui
            .iter()
            .map(|e| e.1)
            .chain(t.boxed.iter().map(|b| b.2));
        let inside = t.fish.iter().flat_map(|f| f.inside.iter().map(|i| i.1));
        for i in all
            .chain(inside)
            .chain([BRIGAND, PIRATE, PENGUIN_RING, YELLOW_GLOBE.0])
        {
            assert!(crate::helm::known_item(i), "{i}");
        }
        let missing = t
            .fish
            .iter()
            .filter(|f| !crate::helm::known_item(f.item))
            .count();
        assert!(missing <= 8, "{missing} of {} fish", t.fish.len());
        // Both charts come out of a fish the engine has.
        for chart in [BRIGAND, PIRATE] {
            assert!(t
                .fish
                .iter()
                .any(|f| crate::fishing::item(f.item).is_some()
                    && f.inside.iter().any(|i| i.1 == chart)));
        }
    }

    #[test]
    fn a_fish_holds_things_by_their_chance() {
        let f = table()
            .fish
            .iter()
            .find(|f| f.inside.iter().any(|i| i.1 == BRIGAND))
            .unwrap();
        assert_eq!(f.found(0), Some((BRIGAND, 1)));
        assert_eq!(f.found(143), Some((PIRATE, 1)));
        assert_eq!(f.found(999), None);
        let several = Fish {
            item: 1,
            gil: 1,
            inside: vec![(1000, 745, 1, 4)],
        };
        assert_eq!(several.found(3 << 32), Some((745, 4)));
    }

    #[test]
    fn the_ring_comes_from_the_fourth_etui_on() {
        let ring = |n| etui(n, 1 << 40).0.contains(&(PENGUIN_RING, 1));
        assert!(!ring(0) && !ring(2) && ring(3) && ring(4));
        assert_eq!(etui(0, 0).0.len(), 1);
        assert!(!etui(3, 0).1 && etui(4, 0).1 && etui(3, 1 << 40).1);
        let b = barnacled_box(|| 0);
        assert_eq!(b.len(), 4);
        assert_eq!(b[3], 15552);
    }

    #[test]
    fn the_box_comes_when_all_three_have_fallen() {
        let mut r = Run::Fight {
            until: 100,
            fallen: 0,
            joined: true,
        };
        let m: Vec<u32> = table().mobs.iter().map(|m| m.id).collect();
        assert!(!r.defeat(m[0], 5) && !r.defeat(m[0], 5) && !r.defeat(m[1], 5));
        assert!(r.capped() && r.defeat(m[2], 5) && !r.capped());
        assert_eq!(
            r,
            Run::Box {
                until: 5 + BOX_STAYS
            }
        );
    }
}
