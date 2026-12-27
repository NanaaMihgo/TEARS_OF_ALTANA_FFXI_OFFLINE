//! Orb battlefields (BCNMs): fights entered by spending an orb at an
//! arena's Burning Circle.
//!
//! **Data.** `content/lsb/bcnm.tsv` (LandSandBoat, GPL-3.0-or-later, a data
//! copy with its source commit in the header): for the Cloudy, Sky, Star,
//! Comet and Moon Orb fights of the five arenas the engine builds whose
//! monsters all have an owned rig and whose script asks only that every
//! monster be defeated, the orb, LandSandBoat's level cap and time limit,
//! the monsters of its first battlefield area (owned entity rows, positions,
//! levels, looks) and the loot groups. The table header lists the fights
//! left out and why.
//!
//! **Behaviour** (LandSandBoat's battlefield scripts read as a behaviour
//! reference; no code copied):
//! - The fight is won when every one of its monsters is defeated, and lost
//!   when the time limit runs out or the character falls.
//! - The orb is spent on entering, whatever the outcome.
//! - A win rolls each loot group its number of times, one row by weight per
//!   roll; a row may give nothing, an item or gil (LandSandBoat's amount
//!   for a party of one).
//!
//! **ENGINE-AUTHORED.**
//! - There is no trade window and no fight menu: examining the arena's
//!   entrance actor (its Burning Circle; Ghelsba Outpost's Hut Door) while
//!   holding an orb of one of its fights enters a fight at once. Where the
//!   held orbs open several fights there, the first in table order is
//!   entered, and each later entry in the session takes the next one.
//! - The character is carried into the arena beside the fight's monsters
//!   and, once the fight ends (and no monster is still fighting), back to
//!   the area's entrance. The fight is session state only: it is never
//!   saved, and a restore, a departure or a new area ends it (the orb stays
//!   spent).
//! - The monsters are quest monsters (`crate::quest_spawns`, caller
//!   [`crate::quest_spawns::Caller::Orb`]) on the engine's level profiles:
//!   a pool LandSandBoat marks NOTORIOUS takes the notorious profile, the
//!   rest the ordinary one, at the top of the level range (at most 75).
//!   They use the special moves of their skill lists as every monster does
//!   (`crate::monster_skills`); their own scripts (pets, phases) are not
//!   carried.
//! - The level cap holds every job's level while the fight is open
//!   (`crate::jobs::Career::set_level_cap`): gear above it comes off, and
//!   goes back on afterwards (the original leaves that to the player).
//!   Companions and alter egos fight at their own levels.
//! - Loot the engine does not carry (an item without an engine definition)
//!   is left out; it is not replaced by gil. A bag item goes to the
//!   treasure pool, a crafting item to the satchel. The loot is in the
//!   Armoury Crate that appears as the fight is won; the fight's clock runs
//!   on until it is opened, and at its end the loot is given unopened.
//!
//! **Mission battlefields.** A row with orb 0 is a nation mission's (the
//! rank 2 one of Horlais Peak): it costs nothing, opens only while the
//! mission asks for it (`nation_events::Trigger::Fight`) and its win is the
//! mission's step, with no crate.
//!
//! **Source.** Shami in Port Jeuno sells the five orbs for Beastmen's Seals,
//! which field monsters drop (`crate::seals`).
//!
//! **Left out.** Themis, Clotho, Lachesis and Atropos Orb fights (KSNMs)
//! and the scripted fights the table header names are not carried.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/bcnm.tsv");

/// The loot item id of gil (LandSandBoat's `xi.item.GIL`).
pub const GIL: u16 = 65535;

/// The five orbs: Cloudy, Sky, Star, Comet and Moon.
pub const ORBS: [u16; 5] = [1551, 1552, 1131, 1177, 1130];

/// The five arenas (area ordinals): Horlais Peak, Ghelsba Outpost,
/// Waughroon Shrine, Balga's Dais and Qu'Bia Arena.
pub const ARENAS: [u16; 5] = [139, 140, 144, 146, 206];

/// The Armoury Crate of an arena (LandSandBoat's npc_list row of its first
/// battlefield area): the area, the owned entity id and the place (server
/// frame: y is down). It is not there until a fight is won.
pub const CRATES: [(u16, u32, [f32; 3]); 5] = [
    (139, 0x0108_b025, [-396.159, 94.211, -64.397]),
    (140, 0x0108_c114, [-188.704, -10.547, 45.326]),
    (144, 0x0109_0031, [-177.0, 60.0, -142.0]),
    (146, 0x0109_2028, [-139.016, 56.044, -224.25]),
    (206, 0x010c_e04c, [-400.0, -202.125, 400.0]),
];

/// The arena of crate `id`.
pub fn crate_zone(id: u32) -> Option<u16> {
    CRATES.iter().find(|c| c.1 == id).map(|c| c.0)
}

/// One monster of a fight.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    /// Owned entity id.
    pub id: u32,
    pub name: String,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
    pub levels: (u8, u8),
    /// The pool's look model (`asset_cache::monster_models`).
    pub model: u16,
    /// The pool's NOTORIOUS bit.
    pub notorious: bool,
}

/// One loot row: nothing (`item` 0), gil (`item` [`GIL`], `amount` gil) or
/// one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loot {
    pub item: u16,
    pub weight: u16,
    pub amount: u32,
}

/// A loot group: rolled `rolls` times, each roll one row by weight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub rolls: u8,
    pub rows: Vec<Loot>,
}

/// One orb battlefield.
#[derive(Clone, Debug, PartialEq)]
pub struct Fight {
    pub key: String,
    pub name: String,
    /// Area ordinal of the arena.
    pub zone: u16,
    /// The entrance actor that opens it.
    pub circle: u32,
    /// The orb spent to enter; 0: a mission battlefield.
    pub orb: u16,
    /// LandSandBoat's level cap.
    pub level_cap: u8,
    /// LandSandBoat's time limit.
    pub minutes: u16,
    pub mobs: Vec<Mob>,
    pub loot: Vec<Group>,
}

impl Fight {
    /// The time limit in 60 Hz ticks.
    pub fn limit(&self) -> u32 {
        u32::from(self.minutes) * 60 * 60
    }
    /// A nation mission's battlefield, entered without an orb.
    pub fn mission(&self) -> bool {
        self.orb == 0
    }
    /// The orb's name.
    pub fn orb_name(&self) -> &'static str {
        crate::inventory::Item::decode(u32::from(self.orb)).map_or("orb", |i| i.label())
    }
    /// The monsters' spots in the engine frame (y up), before grounding.
    pub fn spots(&self) -> impl Iterator<Item = glam::Vec3> + '_ {
        self.mobs
            .iter()
            .map(|m| glam::Vec3::new(m.at[0], -m.at[1], m.at[2]))
    }
    /// The middle of the monsters' spots (engine frame).
    pub fn centre(&self) -> glam::Vec3 {
        self.spots().sum::<glam::Vec3>() / self.mobs.len() as f32
    }
    /// One win's loot from `seed`, in group order (nothing rolled is left
    /// out).
    pub fn roll(&self, seed: u64) -> Vec<Prize> {
        roll_groups(&self.loot, seed)
    }
}

/// Loot groups `groups` rolled from `seed`, in group order: each group its
/// number of times, one row by weight a roll (LandSandBoat's
/// `handleLootRolls`); nothing rolled is left out. Limbus's crates
/// (`crate::limbus_sectors`) roll theirs the same way.
pub fn roll_groups(groups: &[Group], seed: u64) -> Vec<Prize> {
    let mut out = Vec::new();
    let mut n = 0u64;
    for g in groups {
        let total: u32 = g.rows.iter().map(|r| u32::from(r.weight)).sum();
        if total == 0 {
            continue;
        }
        for _ in 0..g.rolls {
            n += 1;
            let roll =
                (mix(seed ^ n.wrapping_mul(0x2545_f491_4f6c_dd1d)) % u64::from(total)) as u32 + 1;
            let mut sum = 0;
            let Some(row) = g.rows.iter().find(|r| {
                sum += u32::from(r.weight);
                roll <= sum
            }) else {
                continue;
            };
            match row.item {
                0 => {}
                GIL => out.push(Prize::Gil(row.amount)),
                item => out.push(Prize::Item(item)),
            }
        }
    }
    out
}

/// What a win gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    Gil(u32),
    Item(u16),
}

pub fn parse(source: &str) -> Result<Vec<Fight>, String> {
    let mut out: Vec<Fight> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("bcnm.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 2 {
            return Err(bad("columns"));
        }
        if f[0] == "fight" {
            if f.len() != 8 {
                return Err(bad("columns"));
            }
            let zone: u16 = f[2].parse().map_err(|_| bad("zone"))?;
            if !ARENAS.contains(&zone) {
                return Err(bad("not an arena the engine builds"));
            }
            let circle = u32::from_str_radix(f[3], 16).map_err(|_| bad("circle"))?;
            if circle >> 12 != 0x01000 | u32::from(zone) {
                return Err(bad("circle not of the zone"));
            }
            let orb: u16 = f[4].parse().map_err(|_| bad("orb"))?;
            if orb != 0 && !ORBS.contains(&orb) {
                return Err(bad("not an orb"));
            }
            let level_cap: u8 = f[5].parse().map_err(|_| bad("level cap"))?;
            let minutes: u16 = f[6].parse().map_err(|_| bad("minutes"))?;
            if !(1..=99).contains(&level_cap) || !(1..=60).contains(&minutes) || f[7].is_empty() {
                return Err(bad("fight"));
            }
            if f[1].is_empty() || out.iter().any(|o| o.key == f[1]) {
                return Err(bad("key"));
            }
            out.push(Fight {
                key: f[1].to_owned(),
                name: f[7].to_owned(),
                zone,
                circle,
                orb,
                level_cap,
                minutes,
                mobs: Vec::new(),
                loot: Vec::new(),
            });
            continue;
        }
        let fight = out
            .last_mut()
            .filter(|o| o.key == f[1])
            .ok_or_else(|| bad("a row outside its fight"))?;
        match (f[0], f.len()) {
            ("mob", 11) => {
                let id = u32::from_str_radix(f[2], 16).map_err(|_| bad("id"))?;
                if id >> 12 != 0x01000 | u32::from(fight.zone) || f[3].is_empty() {
                    return Err(bad("mob not of the zone"));
                }
                let mut at = [0f32; 3];
                for (v, s) in at.iter_mut().zip(&f[4..7]) {
                    *v = s
                        .parse()
                        .ok()
                        .filter(|v: &f32| v.is_finite())
                        .ok_or_else(|| bad("position"))?;
                }
                let levels: (u8, u8) = (
                    f[7].parse().map_err(|_| bad("level"))?,
                    f[8].parse().map_err(|_| bad("level"))?,
                );
                if levels.0 == 0 || levels.0 > levels.1 || levels.1 > 99 {
                    return Err(bad("levels"));
                }
                let notorious = match f[10] {
                    "nm" => true,
                    "troop" => false,
                    _ => return Err(bad("kind")),
                };
                fight.mobs.push(Mob {
                    id,
                    name: f[3].to_owned(),
                    at,
                    levels,
                    model: f[9].parse().map_err(|_| bad("model"))?,
                    notorious,
                });
            }
            ("loot", 7) => {
                let group: usize = f[2].parse().map_err(|_| bad("group"))?;
                let rolls: u8 = f[3].parse().map_err(|_| bad("rolls"))?;
                let item: u16 = f[4].parse().map_err(|_| bad("item"))?;
                let weight: u16 = f[5].parse().map_err(|_| bad("weight"))?;
                let amount: u32 = f[6].parse().map_err(|_| bad("amount"))?;
                if rolls == 0 || weight == 0 || amount == 0 || (item != GIL && amount != 1) {
                    return Err(bad("loot"));
                }
                // Groups are numbered from 1, in order.
                if group == fight.loot.len() + 1 {
                    fight.loot.push(Group {
                        rolls,
                        rows: Vec::new(),
                    });
                }
                if group != fight.loot.len() {
                    return Err(bad("group out of order"));
                }
                let g = fight.loot.last_mut().ok_or_else(|| bad("group"))?;
                if g.rolls != rolls {
                    return Err(bad("rolls differ within a group"));
                }
                g.rows.push(Loot {
                    item,
                    weight,
                    amount,
                });
            }
            _ => return Err(bad("row")),
        }
    }
    for f in &out {
        // One defeat bit per monster.
        if f.mobs.is_empty() || f.mobs.len() > 32 || f.loot.is_empty() {
            return Err(format!("bcnm.tsv: {} needs monsters and loot", f.key));
        }
    }
    let mut ids: Vec<u32> = out
        .iter()
        .flat_map(|f| f.mobs.iter().map(|m| m.id))
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != all || out.len() > usize::from(u8::MAX) {
        return Err("bcnm.tsv: a monster in two fights".into());
    }
    Ok(out)
}

/// Every fight, in table order.
pub fn table() -> &'static [Fight] {
    static TABLE: OnceLock<Vec<Fight>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/bcnm.tsv"))
}

/// Fight `index`.
pub fn fight(index: usize) -> Option<&'static Fight> {
    table().get(index)
}

/// The fight monster `id` belongs to.
pub fn of(id: u32) -> Option<usize> {
    table()
        .iter()
        .position(|f| f.mobs.iter().any(|m| m.id == id))
}

/// The fights entrance actor `circle` of `zone` opens (indices, table
/// order).
pub fn at_circle(zone: u16, circle: u32) -> impl Iterator<Item = usize> {
    table()
        .iter()
        .enumerate()
        .filter(move |(_, f)| f.zone == zone && f.circle == circle)
        .map(|(i, _)| i)
}

/// The fights' monsters as quest monsters (`crate::quest_spawns`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    table().iter().enumerate().flat_map(|(i, f)| {
        f.mobs.iter().map(move |m| crate::quest_spawns::Spawn {
            zone: f.zone,
            id: m.id,
            name: m.name.clone(),
            at: glam::Vec3::new(m.at[0], -m.at[1], m.at[2]),
            levels: m.levels,
            model: m.model,
            caller: crate::quest_spawns::Caller::Orb(i as u8),
            troop: !m.notorious,
        })
    })
}

/// A logged orb battlefield event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Fight `index` entered (its orb spent).
    Entered(u8),
    Won(u8),
    /// The won fight's Armoury Crate appeared.
    Crate,
    /// The time limit ran out.
    TimedOut(u8),
    /// The character fell.
    Fell(u8),
    /// Loot rows the engine does not carry, left out of a win.
    LeftOut(u8),
    /// The arena's floor does not bear the fight here (the orb is kept).
    NoFloor,
    /// It cannot be entered now: another fight, battle or round is on, or
    /// the character cannot fight here (the orb is kept).
    Busy,
}

impl Event {
    fn name(index: u8) -> &'static str {
        fight(usize::from(index)).map_or("the battlefield", |f| f.name.as_str())
    }
    /// The battle log line.
    pub fn line(self) -> String {
        match self {
            Self::Entered(i) => {
                let f = fight(usize::from(i));
                if let Some(f) = f.filter(|f| f.mission()) {
                    return format!(
                        "{}: defeat every foe within {} minutes. Your level is held at {}.",
                        f.name, f.minutes, f.level_cap
                    );
                }
                format!(
                    "The {} is spent. {}: defeat every foe within {} minutes. Your level is held at {}.",
                    f.map_or("orb", |f| f.orb_name()),
                    Self::name(i),
                    f.map_or(0, |f| f.minutes),
                    f.map_or(0, |f| f.level_cap),
                )
            }
            Self::Won(i) => format!("{}: victory!", Self::name(i)),
            Self::Crate => "An Armoury Crate appears. Open it to claim the spoils.".into(),
            Self::TimedOut(i) => format!("{}: time is up. The battlefield is lost.", Self::name(i)),
            Self::Fell(i) => format!(
                "{}: you have fallen. The battlefield is lost.",
                Self::name(i)
            ),
            Self::LeftOut(n) => format!("{n} reward(s) the engine does not carry are left out."),
            Self::NoFloor => "The battlefield cannot be fought here; an orb is kept.".into(),
            Self::Busy => "The battlefield cannot be entered now; an orb is kept.".into(),
        }
    }
}

/// An open orb battlefield (session state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battle {
    /// The fight's table index.
    pub fight: u8,
    /// Defeated monsters (bit `n`: the fight's `n`th monster).
    defeated: u32,
    /// Ticks spent.
    spent: u32,
    won: bool,
    lost: bool,
    /// Won, its Armoury Crate standing unopened.
    waits: bool,
}

impl Battle {
    pub fn open(fight: usize) -> Self {
        Self {
            fight: fight as u8,
            defeated: 0,
            spent: 0,
            won: false,
            lost: false,
            waits: false,
        }
    }
    pub fn definition(self) -> &'static Fight {
        &table()[usize::from(self.fight)]
    }
    fn index(self, id: u32) -> Option<usize> {
        self.definition().mobs.iter().position(|m| m.id == id)
    }
    /// Whether monster `id` is up: one of this fight's, not yet defeated,
    /// while the fight is neither won nor lost.
    pub fn calls(self, id: u32) -> bool {
        !self.won
            && !self.lost
            && self
                .index(id)
                .is_some_and(|i| self.defeated & (1 << i) == 0)
    }
    /// `id` defeated: `true` when it counted.
    pub fn defeat(&mut self, id: u32) -> bool {
        if !self.calls(id) {
            return false;
        }
        self.defeated |= 1 << self.index(id).unwrap();
        true
    }
    pub fn defeats(self) -> usize {
        self.defeated.count_ones() as usize
    }
    /// Every monster defeated, not yet credited.
    pub fn winning(self) -> bool {
        !self.won && !self.lost && self.defeats() == self.definition().mobs.len()
    }
    pub fn credit(&mut self) {
        self.won = true;
    }
    /// The won fight's crate has appeared.
    pub fn show_crate(&mut self) {
        self.waits = self.won;
    }
    /// The won fight's crate stands unopened.
    pub fn crate_waits(self) -> bool {
        self.waits
    }
    /// Open the crate: `true` once.
    pub fn open_crate(&mut self) -> bool {
        std::mem::take(&mut self.waits)
    }
    pub fn won(self) -> bool {
        self.won
    }
    pub fn lost(self) -> bool {
        self.lost
    }
    pub fn lose(&mut self) {
        if !self.won {
            self.lost = true;
        }
    }
    /// Neither won nor lost.
    pub fn open_fight(self) -> bool {
        !self.won && !self.lost
    }
    /// One 60 Hz tick; `true` at the time limit, which also runs while a won
    /// fight's crate stands unopened (a won or lost fight without one never
    /// times out).
    pub fn tick(&mut self) -> bool {
        if !self.open_fight() && !self.waits {
            return false;
        }
        self.spent = self.spent.saturating_add(1);
        self.spent >= self.definition().limit()
    }
    /// The ticks left.
    pub fn remaining(self) -> u32 {
        self.definition().limit().saturating_sub(self.spent)
    }
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_holds_the_built_arenas_orb_fights() {
        let t = table();
        assert_eq!(t.len(), 31);
        assert_eq!(t.iter().map(|f| f.mobs.len()).sum::<usize>(), 127);
        for f in t {
            assert!(crate::landscapes::VERIFIED.iter().any(|l| l.area == f.zone));
            // The orb is an item the engine carries.
            assert!(f.mission() || crate::inventory::Item::decode(u32::from(f.orb)).is_ok());
            for g in &f.loot {
                assert!(g.rows.iter().map(|r| u32::from(r.weight)).sum::<u32>() > 0);
            }
            // Every monster's spot lies within the arena (one battlefield
            // area, not three).
            let c = f.centre();
            for s in f.spots() {
                assert!(s.distance(c) < 30., "{} {s}", f.key);
            }
            for m in &f.mobs {
                assert_eq!(of(m.id), t.iter().position(|o| o.key == f.key));
                // Never a field spawn.
                assert!(crate::field_spawns::spawn(m.id).is_none());
            }
        }
        let crabs = &t[t
            .iter()
            .position(|f| f.key == "crustacean-conundrum")
            .unwrap()];
        assert_eq!(
            (crabs.zone, crabs.orb, crabs.level_cap, crabs.minutes),
            (144, 1551, 20, 15)
        );
        assert_eq!(crabs.mobs[0].name, "Heavy Metal Crab");
        assert_eq!(
            crabs.loot[0].rows[0],
            Loot {
                item: GIL,
                weight: 10000,
                amount: 1500
            }
        );
        assert_eq!(crabs.loot[1].rolls, 2);
        // Waughroon Shrine's circle opens its six.
        assert_eq!(at_circle(144, 0x0109_02db).count(), 6);
        assert_eq!(at_circle(144, 0x0109_02dc).count(), 0);
    }

    /// Loot rows the engine does not carry are counted (they are left out
    /// of a win).
    #[test]
    fn the_loot_the_engine_does_not_carry_is_counted() {
        let rows: Vec<&Loot> = table()
            .iter()
            .flat_map(|f| f.loot.iter().flat_map(|g| g.rows.iter()))
            .filter(|r| r.item != 0 && r.item != GIL)
            .collect();
        let carried = rows
            .iter()
            .filter(|r| crate::treasure::carried(r.item))
            .count();
        // The Sky gods' items (`crate::sky`) brought four rows in.
        assert_eq!((rows.len(), carried), (1599, 1255));
    }

    #[test]
    fn the_table_refuses_malformed_rows() {
        let fight = "fight\tk\t144\t010902db\t1551\t20\t15\tK";
        let mob = "mob\tk\t0109002e\tCrab\t1\t2\t3\t22\t22\t356\ttroop";
        let loot = "loot\tk\t1\t1\t65535\t10000\t1500";
        let ok = format!("{fight}\n{mob}\n{loot}");
        assert_eq!(parse(&ok).unwrap().len(), 1);
        for bad in [
            // An arena the engine does not build, a circle of another zone,
            // an item that is no orb.
            format!("fight\tk\t145\t010902db\t1551\t20\t15\tK\n{mob}\n{loot}"),
            format!("fight\tk\t144\t010912db\t1551\t20\t15\tK\n{mob}\n{loot}"),
            format!("fight\tk\t144\t010902db\t1553\t20\t15\tK\n{mob}\n{loot}"),
            // A monster of another zone, an unknown kind, bad levels.
            format!("{fight}\nmob\tk\t0109102e\tCrab\t1\t2\t3\t22\t22\t356\ttroop\n{loot}"),
            format!("{fight}\nmob\tk\t0109002e\tCrab\t1\t2\t3\t22\t22\t356\tboss\n{loot}"),
            format!("{fight}\nmob\tk\t0109002e\tCrab\t1\t2\t3\t23\t22\t356\ttroop\n{loot}"),
            // Loot groups out of order, rolls differing, an item amount.
            format!("{fight}\n{mob}\nloot\tk\t2\t1\t65535\t10000\t1500"),
            format!("{fight}\n{mob}\n{loot}\nloot\tk\t1\t2\t749\t100\t1"),
            format!("{fight}\n{mob}\n{loot}\nloot\tk\t1\t1\t749\t100\t2"),
            // No monsters, no loot, a row of another fight.
            format!("{fight}\n{loot}"),
            format!("{fight}\n{mob}"),
            format!("{fight}\nmob\tj\t0109002e\tCrab\t1\t2\t3\t22\t22\t356\ttroop\n{loot}"),
            // The same monster in two fights.
            format!("{ok}\nfight\tj\t144\t010902db\t1551\t20\t15\tJ\nmob\tj\t0109002e\tCrab\t1\t2\t3\t22\t22\t356\ttroop\nloot\tj\t1\t1\t0\t1\t1"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_win_rolls_each_group_its_number_of_times() {
        let crabs = &table()[table()
            .iter()
            .position(|f| f.key == "crustacean-conundrum")
            .unwrap()];
        for seed in 0..64 {
            let prizes = crabs.roll(seed);
            // The gil group always pays 1500; the group of two rolls gives
            // two items; the meat group one.
            assert_eq!(prizes[0], Prize::Gil(1500));
            assert_eq!(
                prizes.iter().filter(|p| matches!(p, Prize::Gil(_))).count(),
                1
            );
            assert!(prizes.contains(&Prize::Item(4400)), "{prizes:?}");
            assert!((6..=8).contains(&prizes.len()), "{prizes:?}");
        }
    }

    #[test]
    fn a_battle_counts_each_defeat_once_and_wins_when_all_are_down() {
        let i = table()
            .iter()
            .position(|f| f.key == "crustacean-conundrum")
            .unwrap();
        let mut b = Battle::open(i);
        let ids: Vec<u32> = b.definition().mobs.iter().map(|m| m.id).collect();
        assert!(!b.defeat(0x0109_0001));
        for id in &ids[..2] {
            assert!(b.calls(*id) && b.defeat(*id) && !b.defeat(*id));
        }
        assert!(!b.winning());
        assert!(b.defeat(ids[2]) && b.winning());
        b.credit();
        assert!(b.won() && !b.winning() && !b.calls(ids[0]));
        // The time limit: lost once, at fifteen minutes.
        let mut t = Battle::open(i);
        for _ in 1..15 * 60 * 60 {
            assert!(!t.tick());
        }
        assert!(t.tick());
        t.lose();
        assert!(t.lost() && !t.calls(ids[0]) && !t.defeat(ids[0]) && !t.tick());
    }
}
