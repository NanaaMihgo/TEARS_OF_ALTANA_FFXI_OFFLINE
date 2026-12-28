//! Garrison: the beastmen storm an outpost, and the character who brought
//! its overseer their token of war holds it.
//!
//! **Behaviour** (LandSandBoat's garrison script read as a behaviour
//! reference; data `content/lsb/garrison.tsv`):
//! - The overseer of the character's own nation takes the area's item from a
//!   character of rank 2 or more, once in a conquest tally.
//! - The character is held at the area's level cap. Four waves of 2, 4, 6
//!   and 8 beastmen come, two at a time, 15 seconds apart; a wave starts 15
//!   seconds after the one before has fallen. The leader joins the last wave
//!   15 seconds after its last two.
//! - All of them must fall within 30 minutes. Then the character gets 100
//!   gil for each level of the cap and one thing of the cap's list.
//!
//! **ENGINE-AUTHORED**: the conquest tally, which the engine does not
//! count, is one Vana'diel week of eight days here; no soldiers of the
//! outpost fight along (the character's own companions do), so the beastmen
//! below the leader stand at the bottom of their level range; the attackers
//! make for the character; what the character has no room for waits with the
//! overseer; leaving the area gives the outpost up; and the nation need not
//! hold the region (LandSandBoat asks it), because the engine's map of the
//! regions never changes and half of these are the beastmen's on it.
use super::{entity, num, rows};
use crate::owned_text::Line;
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/garrison.tsv");
/// The lowest rank the overseers trust.
pub const RANK: u8 = 2;
/// Vana'diel days until the next one.
pub const WEEK: u32 = 8;
/// Ticks between two groups, before a wave, and in all.
pub const GROUP: u64 = 15 * 60;
pub const LIMIT: u64 = 1800 * 60;
/// Attackers of a site: eight and their leader.
pub const MOBS: usize = 9;
pub const WAVES: u8 = 4;

#[derive(Clone, Debug)]
pub struct Mob {
    pub id: u32,
    pub name: &'static str,
    /// Engine frame, before grounding.
    pub at: Vec3,
    pub levels: (u8, u8),
    pub model: u16,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub zone: u16,
    /// 99: none.
    pub cap: u8,
    pub item: u16,
    /// The outpost is held; it is not; not again so soon; no experience of
    /// battle.
    pub won: Line,
    pub lost: Line,
    pub again: Line,
    pub green: Line,
    pub mobs: Vec<Mob>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub sites: Vec<Site>,
    /// Cap, weight, item.
    pub loot: Vec<(u8, u32, u16)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "garrison.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}: {f:?}");
        match *f.as_slice() {
            ["site", zone, cap, item, message, conquest] => {
                let zone = num(T, n, zone)?;
                let (first, tally): (u32, u32) = (num(T, n, message)?, num(T, n, conquest)?);
                let line = |k| {
                    Line::new(zone, first + k, 0).anchored(tally, "Tallying conquest results...")
                };
                out.sites.push(Site {
                    zone,
                    cap: num(T, n, cap)?,
                    item: num(T, n, item)?,
                    won: line(36),
                    lost: line(39),
                    again: line(40),
                    green: line(4),
                    mobs: Vec::new(),
                });
            }
            ["mob", id, name, x, y, z, lowest, highest, model] => {
                let site = out.sites.last_mut().ok_or_else(bad)?;
                let axis = |s| num::<f32>(T, n, s);
                let levels = (num(T, n, lowest)?, num(T, n, highest)?);
                if levels.0 == 0 || levels.0 > levels.1 {
                    return Err(bad());
                }
                site.mobs.push(Mob {
                    id: entity(T, n, site.zone, id)?,
                    name,
                    at: Vec3::new(axis(x)?, -axis(y)?, axis(z)?),
                    levels,
                    model: num(T, n, model)?,
                });
            }
            ["loot", cap, weight, item] => {
                let row = (num(T, n, cap)?, num(T, n, weight)?, num(T, n, item)?);
                if row.1 == 0 {
                    return Err(bad());
                }
                out.loot.push(row);
            }
            _ => return Err(bad()),
        }
    }
    for s in &out.sites {
        if s.mobs.len() != MOBS || !out.loot.iter().any(|l| l.0 == s.cap) {
            return Err(format!("{T}: the site of zone {} is not whole", s.zone));
        }
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("garrison.tsv"))
}

pub fn site(zone: u16) -> Option<&'static Site> {
    table().sites.iter().find(|s| s.zone == zone)
}

impl Site {
    pub fn gil(&self) -> u32 {
        u32::from(self.cap) * 100
    }
    fn index(&self, id: u32) -> Option<u8> {
        self.mobs.iter().position(|m| m.id == id).map(|i| i as u8)
    }
    /// The reward `draw` picks of those `fits` takes, else of all.
    pub fn reward(&self, draw: u64, fits: impl Fn(u16) -> bool) -> u16 {
        let of = |ok: &dyn Fn(u16) -> bool| {
            let list: Vec<_> = table()
                .loot
                .iter()
                .filter(|l| l.0 == self.cap && ok(l.2))
                .collect();
            let all: u64 = list.iter().map(|l| u64::from(l.1)).sum();
            let mut at = draw.checked_rem(all)?;
            list.iter()
                .find(|l| {
                    let here = at < u64::from(l.1);
                    at = at.saturating_sub(u64::from(l.1));
                    here
                })
                .map(|l| l.2)
        };
        of(&fits).or_else(|| of(&|_| true)).unwrap_or(0)
    }
}

/// The attackers as quest monsters (`crate::quest_spawns`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    table().sites.iter().flat_map(|s| {
        s.mobs.iter().enumerate().map(|(i, m)| {
            let leader = i + 1 == MOBS;
            crate::quest_spawns::Spawn {
                zone: s.zone,
                id: m.id,
                name: m.name.to_owned(),
                at: m.at,
                levels: if leader {
                    m.levels
                } else {
                    (m.levels.0, m.levels.0)
                },
                model: m.model,
                caller: crate::quest_spawns::Caller::Garrison,
                troop: !leader,
            }
        })
    })
}

/// One under way (session state: it ends with the area).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub zone: u16,
    /// 0 to 3.
    pub wave: u8,
    /// The tick the wave's first group comes, and the last of all.
    pub at: u64,
    pub until: u64,
    /// The wave's fallen, by bit.
    fallen: u16,
    /// The wave's attackers have joined the area.
    pub joined: bool,
}

impl Run {
    pub fn start(zone: u16, now: u64) -> Self {
        Self {
            zone,
            wave: 0,
            at: now + GROUP,
            until: now + LIMIT,
            fallen: 0,
            joined: false,
        }
    }
    pub fn site(&self) -> &'static Site {
        site(self.zone).expect("a garrison's site")
    }
    /// The group of attacker `i` in this wave, unless it is not of it.
    fn group(&self, i: u8) -> Option<u64> {
        if i < 2 * (self.wave + 1) {
            Some(u64::from(i / 2))
        } else {
            (self.wave + 1 == WAVES && usize::from(i) + 1 == MOBS).then_some(u64::from(WAVES))
        }
    }
    /// `id` still has to fall in this wave.
    pub fn wants(&self, id: u32) -> bool {
        self.site()
            .index(id)
            .is_some_and(|i| self.fallen & 1 << i == 0 && self.group(i).is_some())
    }
    /// `id` has come.
    pub fn up(&self, id: u32, now: u64) -> bool {
        self.joined
            && self.wants(id)
            && self
                .site()
                .index(id)
                .and_then(|i| self.group(i))
                .is_some_and(|g| now >= self.at + g * GROUP)
    }
    /// `id` fell: `Some(true)` when it was the last of all.
    pub fn defeat(&mut self, id: u32, now: u64) -> Option<bool> {
        if !self.up(id, now) {
            return None;
        }
        self.fallen |= 1 << self.site().index(id)?;
        if self.site().mobs.iter().any(|m| self.wants(m.id)) {
            return Some(false);
        }
        if self.wave + 1 == WAVES {
            return Some(true);
        }
        self.wave += 1;
        self.fallen = 0;
        self.joined = false;
        self.at = now + GROUP;
        Some(false)
    }
}

/// What is kept: the day of the last one, and a reward not yet handed over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The day after which it was, 0 for never.
    pub next: u32,
    pub owed: u16,
}

impl Kept {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.next.to_le_bytes().to_vec();
        out.extend_from_slice(&self.owed.to_le_bytes());
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: [u8; 6] = b.try_into().map_err(|_| "garrison extent")?;
        let out = Self {
            next: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            owed: u16::from_le_bytes([b[4], b[5]]),
        };
        out.validate()?;
        Ok(out)
    }
    pub fn validate(&self) -> Result<(), String> {
        (self.owed == 0 || table().loot.iter().any(|l| l.2 == self.owed))
            .then_some(())
            .ok_or_else(|| "garrison reward".into())
    }
    /// Days until the next one may be.
    pub fn wait(&self, today: u32) -> u32 {
        // A clock set back cannot hold it longer than its week.
        self.next.saturating_sub(today).min(WEEK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_outposts_whose_rewards_and_items_are_carried() {
        let t = table();
        assert_eq!(t.sites.len(), 16);
        assert_eq!(spawns().count(), 16 * MOBS);
        for s in &t.sites {
            assert!(crate::helm::known_item(s.item), "{}", s.item);
            assert!(crate::field_drops::yields(s.item), "{}", s.item);
        }
        for l in &t.loot {
            assert!(crate::helm::known_item(l.2), "{}", l.2);
        }
    }

    #[test]
    fn four_waves_come_in_twos_and_the_leader_last() {
        let s = site(100).unwrap();
        let mut run = Run::start(100, 1000);
        let mut now = run.at;
        for wave in 0..WAVES {
            assert!(!run.up(s.mobs[0].id, now), "not before they joined");
            run.joined = true;
            assert_eq!(run.wave, wave);
            let up = |r: &Run, t| s.mobs.iter().filter(|m| r.up(m.id, t)).count();
            assert_eq!(up(&run, run.at - 1), 0);
            assert_eq!(up(&run, run.at), 2);
            let all = 2 * usize::from(wave + 1);
            assert_eq!(up(&run, run.at + GROUP * u64::from(wave)), all);
            now = run.at + GROUP * u64::from(WAVES);
            let members: Vec<u32> = s
                .mobs
                .iter()
                .map(|m| m.id)
                .filter(|m| run.wants(*m))
                .collect();
            assert_eq!(members.len(), all + usize::from(wave == 3));
            for (i, m) in members.iter().enumerate() {
                let last = wave == 3 && i + 1 == members.len();
                assert_eq!(run.defeat(*m, now), Some(last));
                assert_eq!(run.defeat(*m, now), None);
            }
            now = run.at;
        }
    }

    #[test]
    fn the_reward_follows_the_weights_and_what_fits() {
        let s = site(100).unwrap();
        assert_eq!(s.reward(0, |_| true), 4198);
        assert_eq!(s.reward(999, |_| true), 4198);
        assert_ne!(s.reward(1000, |_| true), 4198);
        assert_ne!(s.reward(0, |i| i != 4198), 4198);
        assert_eq!(s.reward(0, |_| false), 4198);
    }

    #[test]
    fn what_is_kept_round_trips() {
        let k = Kept {
            next: 90,
            owed: 4198,
        };
        assert_eq!(Kept::decode(&k.encode()).unwrap(), k);
        assert_eq!((k.wait(85), k.wait(90), k.wait(3)), (5, 0, WEEK));
        assert!(Kept::decode(&[0; 5]).is_err());
        assert!(Kept { next: 0, owed: 1 }.validate().is_err());
    }
}
