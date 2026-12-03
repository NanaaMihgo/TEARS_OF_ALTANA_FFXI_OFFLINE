//! Dynamis's statues and called monsters: the time extensions, the refill
//! statues, the notorious monsters their placeholders call, the ??? and the
//! monsters they call, and the megabosses whose fall wins an area.
//!
//! The data is LandSandBoat's (`content/lsb/dynamis-spawns.tsv`,
//! GPL-3.0-or-later data): its `IDs.lua` tables and mob scripts were read as
//! a behaviour reference (`globals/dynamis.lua`: `zoneOnInitialize`,
//! `timeExtensionOnDeath`, `refillStatueOnSpawn`, `refillStatueOnDeath`,
//! `qmOnTrade`, `qmOnTrigger`, `megaBossOnDeath`; `globals/mobs.lua`'s
//! `phOnDespawn`); no code is copied. The rules:
//!
//! - **Statues.** As a visit begins, one member of each time extension
//!   group and of each refill statue group is drawn and stands
//!   (`zoneOnInitialize`). A time extension's fall gives its granule (a key
//!   item of the visit, once each) and adds its minutes to the hour
//!   (`timeExtensionOnDeath`); another member of its group, drawn again,
//!   stands [`TIME_RESPAWN`] seconds later. A refill statue's fall restores
//!   the character's HP (green eye) or MP (blue eye) within
//!   [`REFILL_REACH`] metres (a red eye does nothing), and another member of
//!   its group stands [`REFILL_RESPAWN`] seconds later
//!   (`refillStatueOnDeath`).
//! - **Lottery monsters.** A notorious monster whose placeholder is a field
//!   spawn of the area is called where it stands in LandSandBoat's data one
//!   time in [`LOTTERY_ODDS`] as a placeholder falls, at most once in
//!   [`LOTTERY_COOLDOWN`] seconds (`phOnDespawn(mob, nm, 10, 1200)`).
//! - **Standing monsters.** The notorious monsters LandSandBoat spawns with
//!   the zone that drop a megaboss's pop item and are not field spawns of
//!   the engine stand from the visit's start, once.
//! - **The ???.** Examining a ??? while holding every item of one of its
//!   trades hands them over and calls its monster beside it; while a
//!   monster it calls stands it answers nothing (`qmOnTrade`). Without the
//!   items it names the first trade's (`qmOnTrigger`'s `OMINOUS_PRESENCE`).
//! - **Megabosses.** A megaboss's fall wins the area: its key item (the
//!   Hydra Corps items, the Dynamis slivers) is kept in the Dynamis record
//!   (`megaBossOnDeath`), which opens Beaucedine, Xarcabard and Tavnazia.
//!
//! ENGINE readings:
//! - There is no trade window: examining a ??? with its items held hands
//!   them over (as Abyssea's ??? do).
//! - A called monster stands beside the ??? that called it (LandSandBoat's
//!   `popFromQM` within 2 m), a lottery monster at its LandSandBoat spot.
//! - Everything here is session state: leaving the area, a restore or the
//!   hour's end sends the monsters away and forgets the granules. The
//!   standing monsters do not stand again within a visit (LandSandBoat
//!   respawns them after 15 to 20 minutes).
//! - Levels are LandSandBoat's top, bound to 75 as every called monster.
use crate::dynamis as dy;
use glam::Vec3;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The table (`content/lsb/dynamis-spawns.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/dynamis-spawns.tsv");

/// Seconds until another time extension stands (`setRespawnTime(85)`).
pub const TIME_RESPAWN: u64 = 85;
/// Seconds until another refill statue stands (`setRespawnTime(300)`).
pub const REFILL_RESPAWN: u64 = 300;
/// How near a refill statue's fall restores (`checkDistance < 30`).
pub const REFILL_REACH: f32 = 30.;
/// A placeholder's fall calls its notorious monster one time in this many.
pub const LOTTERY_ODDS: u64 = 10;
/// The least seconds between two calls of one lottery monster.
pub const LOTTERY_COOLDOWN: u64 = 1200;
const TICKS: u64 = dy::TICKS_PER_SECOND as u64;

/// A refill statue's eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    Red,
    Blue,
    Green,
}

/// What a monster of the table is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// A member of the area's n-th time extension group.
    Time(u8),
    /// A member of the n-th refill statue group.
    Refill(u8, Eye),
    /// Stands from the visit's start.
    Stand,
    /// Called by the fall of one of these field spawns.
    Lottery(Vec<u32>),
    /// Called at a ???.
    Qm,
    /// Called at a ???; its fall wins the area.
    Lord,
}

/// A monster of the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    pub zone: u16,
    pub id: u32,
    pub name: String,
    /// LandSandBoat's spot (server frame: y is down).
    pub at: [f32; 3],
    pub levels: (u8, u8),
    pub model: u16,
    /// Its LandSandBoat group (its drop list's key).
    pub template: String,
    pub notorious: bool,
    /// The family whose ancient currency it drops, if it drops any.
    pub coin: Option<&'static str>,
    pub role: Role,
}

impl Mob {
    /// Its spot in the engine frame (x, -y, z).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
}

/// One trade of a ???.
#[derive(Clone, Debug, PartialEq)]
pub struct Qm {
    pub zone: u16,
    /// Its owned entity id.
    pub id: u32,
    pub at: [f32; 3],
    pub items: Vec<u16>,
    /// The monsters it may call (one is drawn).
    pub monsters: Vec<u32>,
}

impl Qm {
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
}

struct Tables {
    mobs: Vec<Mob>,
    index: HashMap<u32, usize>,
    qms: Vec<Qm>,
}

fn parse(text: &str) -> Result<Tables, String> {
    let mut mobs: Vec<Mob> = Vec::new();
    let mut qms: Vec<Qm> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("dynamis spawn row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let num = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let zone_of = |s: &str| -> Result<u16, String> {
            let z: u16 = s.parse().map_err(|_| bad())?;
            dy::is_dynamis(z).then_some(z).ok_or_else(bad)
        };
        let own = |zone: u16, s: &str| -> Result<u32, String> {
            let id: u32 = s.parse().map_err(|_| bad())?;
            (id >> 12 == 0x01000 | u32::from(zone) && id & 0xfff != 0)
                .then_some(id)
                .ok_or_else(bad)
        };
        match f[..] {
            ["mob", zone, id, name, x, y, z, lo, hi, model, template, nm, coin, role] => {
                let zone = zone_of(zone)?;
                let id = own(zone, id)?;
                let levels: (u8, u8) = (
                    lo.parse().map_err(|_| bad())?,
                    hi.parse().map_err(|_| bad())?,
                );
                let role = if let Some(n) = role.strip_prefix("time:") {
                    Role::Time(n.parse().map_err(|_| bad())?)
                } else if let Some(r) = role.strip_prefix("refill:") {
                    let (n, eye) = r.split_once(':').ok_or_else(bad)?;
                    let eye = match eye {
                        "red" => Eye::Red,
                        "blue" => Eye::Blue,
                        "green" => Eye::Green,
                        _ => return Err(bad()),
                    };
                    Role::Refill(n.parse().map_err(|_| bad())?, eye)
                } else if let Some(p) = role.strip_prefix("lottery:") {
                    let phs = p
                        .split(',')
                        .map(|s| own(zone, s))
                        .collect::<Result<Vec<_>, _>>()?;
                    Role::Lottery(phs)
                } else {
                    match role {
                        "stand" => Role::Stand,
                        "qm" => Role::Qm,
                        "lord" => Role::Lord,
                        _ => return Err(bad()),
                    }
                };
                let coin = match coin {
                    "-" => None,
                    "orc" => Some("orc"),
                    "quadav" => Some("quadav"),
                    "yagudo" => Some("yagudo"),
                    "any" => Some("any"),
                    _ => return Err(bad()),
                };
                if name.is_empty()
                    || template.is_empty()
                    || levels.0 == 0
                    || levels.0 > levels.1
                    || mobs.iter().any(|m| m.id == id)
                {
                    return Err(bad());
                }
                mobs.push(Mob {
                    zone,
                    id,
                    name: name.to_owned(),
                    at: [num(x)?, num(y)?, num(z)?],
                    levels,
                    model: model.parse().map_err(|_| bad())?,
                    template: template.to_owned(),
                    notorious: match nm {
                        "nm" => true,
                        "troop" => false,
                        _ => return Err(bad()),
                    },
                    coin,
                    role,
                });
            }
            ["qm", zone, id, x, y, z, items, monsters] => {
                let zone = zone_of(zone)?;
                let id = own(zone, id)?;
                let items = items
                    .split(',')
                    .map(|s| s.parse::<u16>().map_err(|_| bad()))
                    .collect::<Result<Vec<_>, _>>()?;
                let monsters = monsters
                    .split(',')
                    .map(|s| own(zone, s))
                    .collect::<Result<Vec<_>, _>>()?;
                if items.is_empty() || items.contains(&0) || monsters.is_empty() {
                    return Err(bad());
                }
                qms.push(Qm {
                    zone,
                    id,
                    at: [num(x)?, num(y)?, num(z)?],
                    items,
                    monsters,
                });
            }
            _ => return Err(bad()),
        }
    }
    let index: HashMap<u32, usize> = mobs.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
    // Every ??? monster is a `qm` or `lord` row; every such row is called by
    // a ???; every time row names one of the area's five groups; a spot of
    // two rows of one ??? agrees.
    for q in &qms {
        for m in &q.monsters {
            let mob = index.get(m).map(|i| &mobs[*i]);
            if !mob.is_some_and(|m| matches!(m.role, Role::Qm | Role::Lord) && m.zone == q.zone) {
                return Err(format!("dynamis ??? {} monster {m}", q.id));
            }
        }
        if qms
            .iter()
            .any(|o| o.id == q.id && (o.at != q.at || o.zone != q.zone))
        {
            return Err(format!("dynamis ??? {} spots", q.id));
        }
    }
    for m in &mobs {
        let ok = match &m.role {
            Role::Qm | Role::Lord => qms.iter().any(|q| q.monsters.contains(&m.id)),
            Role::Time(n) => {
                usize::from(*n) < 5
                    && dy::time_extensions()
                        .iter()
                        .filter(|t| t.dynamis == m.zone)
                        .nth(usize::from(*n))
                        .is_some_and(|t| t.mobs.contains(&m.id))
            }
            _ => true,
        };
        if !ok {
            return Err(format!("dynamis monster {} of no ??? or group", m.id));
        }
    }
    Ok(Tables { mobs, index, qms })
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("dynamis-spawns.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

pub fn mobs() -> &'static [Mob] {
    &tables().mobs
}

pub fn qms() -> &'static [Qm] {
    &tables().qms
}

/// Monster `id` of the table.
pub fn mob(id: u32) -> Option<&'static Mob> {
    let t = tables();
    t.index.get(&id).map(|i| &t.mobs[*i])
}

/// The trades of ??? `id` of `zone`, in table order.
pub fn qm(zone: u16, id: u32) -> impl Iterator<Item = &'static Qm> {
    qms().iter().filter(move |q| q.zone == zone && q.id == id)
}

/// Whether `id` of `zone` is a ??? (an undrawn session object).
pub fn actor(zone: u16, id: u32) -> bool {
    qm(zone, id).next().is_some()
}

/// The ??? of `zone`, each once, with its spot (server frame).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, [f32; 3])> {
    qms()
        .iter()
        .enumerate()
        .filter(move |(i, q)| q.zone == zone && !qms()[..*i].iter().any(|o| o.id == q.id))
        .map(|(_, q)| (q.id, q.at))
}

/// The LandSandBoat template of a monster of the table (its drop list).
pub fn template(id: u32) -> Option<&'static str> {
    mob(id).map(|m| m.template.as_str())
}

/// The monsters as quest monsters (`crate::quest_spawns`, caller
/// `Dynamis`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    mobs().iter().map(|m| crate::quest_spawns::Spawn {
        zone: m.zone,
        id: m.id,
        name: m.name.clone(),
        at: m.spot(),
        levels: m.levels,
        model: m.model,
        caller: crate::quest_spawns::Caller::Dynamis,
        troop: !m.notorious,
    })
}

/// Every item a ??? asks for.
pub fn pop_items() -> Vec<u16> {
    let mut out: Vec<u16> = qms().iter().flat_map(|q| q.items.clone()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The key item a megaboss's fall gives, by the area's bit (LandSandBoat's
/// `beatKI`; display names after its `key_item` enum).
pub fn win_key_item(bit: u8) -> Option<&'static str> {
    Some(match bit {
        1 => "Hydra Corps Command Scepter",
        2 => "Hydra Corps Eyeglass",
        3 => "Hydra Corps Lantern",
        4 => "Hydra Corps Tactical Map",
        5 => "Hydra Corps Insignia",
        6 => "Hydra Corps Battle Standard",
        7 => "Dynamis - Valkurm Sliver",
        8 => "Dynamis - Buburimu Sliver",
        9 => "Dynamis - Qufim Sliver",
        10 => "Dynamis - Tavnazia Sliver",
        _ => return None,
    })
}

/// The granules of time, in the time rows' order (LandSandBoat's key items
/// `CRIMSON_GRANULES_OF_TIME` .. `OBSIDIAN_GRANULES_OF_TIME`).
pub const GRANULES: [&str; 5] = [
    "Crimson Granules of Time",
    "Azure Granules of Time",
    "Amber Granules of Time",
    "Alabaster Granules of Time",
    "Obsidian Granules of Time",
];

/// What a ??? does when examined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// Nothing: a monster it calls stands.
    Nothing,
    /// The items of its first trade are not held: it names them.
    Asks(&'static Qm),
    /// It takes the trade's items and calls this monster.
    Calls(&'static Qm, u32),
}

/// What a fall in Dynamis does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fell {
    Nothing,
    /// A time extension: its row index; `true` when its granule is new.
    Time(u8, bool),
    /// A refill statue and its eye.
    Refill(Eye),
    /// A megaboss: the area is won.
    Lord,
}

/// A rotating group of statues (time extension or refill).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group {
    members: Vec<u32>,
    drawn: u32,
    /// The tick from which the drawn member stands.
    back: u64,
}

/// A visit's statues and calls: session state, never saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub zone: u16,
    seed: u64,
    groups: Vec<Group>,
    /// The standing monsters that fell.
    fallen: Vec<u32>,
    /// The called monsters still standing, with the ??? that called each
    /// (0 for a lottery call).
    called: Vec<(u32, u32)>,
    /// The last call of each lottery monster (tick).
    calls: Vec<(u32, u64)>,
    /// The granules taken (bit per time row).
    granules: u8,
    /// The monsters no owned floor bears (never stood).
    unplaced: Vec<u32>,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Run {
    /// A visit to `zone` begins: one member of each group drawn from
    /// `seed`.
    pub fn begin(zone: u16, seed: u64) -> Self {
        let mut keys: Vec<(u8, u8)> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        for m in mobs().iter().filter(|m| m.zone == zone) {
            let key = match m.role {
                Role::Time(n) => (0, n),
                Role::Refill(n, _) => (1, n),
                _ => continue,
            };
            match keys.iter().position(|k| *k == key) {
                Some(i) => groups[i].members.push(m.id),
                None => {
                    keys.push(key);
                    groups.push(Group {
                        members: vec![m.id],
                        drawn: 0,
                        back: 0,
                    });
                }
            }
        }
        for (i, g) in groups.iter_mut().enumerate() {
            let d = mix(seed ^ (i as u64 + 1).wrapping_mul(0x2545_f491_4f6c_dd1d));
            g.drawn = g.members[(d % g.members.len() as u64) as usize];
        }
        Self {
            zone,
            seed,
            groups,
            fallen: Vec::new(),
            called: Vec::new(),
            calls: Vec::new(),
            granules: 0,
            unplaced: Vec::new(),
        }
    }

    /// Whether monster `id` stands at tick `now`.
    pub fn up(&self, id: u32, now: u64) -> bool {
        let Some(m) = mob(id).filter(|m| m.zone == self.zone) else {
            return false;
        };
        if self.unplaced.contains(&id) {
            return false;
        }
        match m.role {
            Role::Time(_) | Role::Refill(..) => {
                self.groups.iter().any(|g| g.drawn == id && now >= g.back)
            }
            Role::Stand => !self.fallen.contains(&id),
            _ => self.called.iter().any(|(c, _)| *c == id),
        }
    }

    /// The granule of time row `n` held.
    pub fn granule(&self, n: u8) -> bool {
        n < 8 && self.granules & (1 << n) != 0
    }

    /// Where called monster `id` stands: beside its ??? or at its own spot
    /// (engine frame).
    pub fn spot(&self, id: u32) -> Option<Vec3> {
        let (_, qm) = self.called.iter().find(|(c, _)| *c == id)?;
        match qms().iter().find(|q| q.zone == self.zone && q.id == *qm) {
            Some(q) => Some(q.spot()),
            None => mob(id).map(Mob::spot),
        }
    }

    /// Examining ??? `id`; `held` says whether an item is held. The run
    /// records a call.
    pub fn examine(&mut self, id: u32, held: impl Fn(u16) -> bool, draw: u64) -> Examined {
        let mut trades = qm(self.zone, id).peekable();
        let Some(first) = trades.peek().copied() else {
            return Examined::Nothing;
        };
        let all: Vec<&'static Qm> = trades.collect();
        if all
            .iter()
            .flat_map(|q| q.monsters.iter())
            .any(|m| self.called.iter().any(|(c, _)| c == m))
        {
            return Examined::Nothing;
        }
        for q in all {
            if q.items.iter().all(|i| held(*i)) {
                let monster = q.monsters[(mix(draw) % q.monsters.len() as u64) as usize];
                self.called.push((monster, q.id));
                return Examined::Calls(q, monster);
            }
        }
        Examined::Asks(first)
    }

    /// A call that cannot stand (no owned floor bears the monster) is
    /// dropped.
    pub fn forget(&mut self, id: u32) {
        self.called.retain(|(c, _)| *c != id);
    }

    /// A monster no owned floor bears: it never stands in this run.
    pub fn unplace(&mut self, id: u32) {
        self.forget(id);
        if !self.unplaced.contains(&id) {
            self.unplaced.push(id);
        }
    }

    /// The fall of field spawn `id` at tick `now`: the lottery monsters it
    /// calls (`draw` a uniform draw).
    pub fn placeholder_fell(&mut self, id: u32, now: u64, draw: u64) -> Vec<u32> {
        let mut out = Vec::new();
        for (n, m) in mobs()
            .iter()
            .filter(|m| m.zone == self.zone)
            .filter(|m| matches!(&m.role, Role::Lottery(phs) if phs.contains(&id)))
            .enumerate()
        {
            if self.up(m.id, now) {
                continue;
            }
            let last = self.calls.iter().find(|(c, _)| *c == m.id).map(|(_, t)| *t);
            if last.is_some_and(|t| now < t + LOTTERY_COOLDOWN * TICKS) {
                continue;
            }
            if !mix(draw ^ (n as u64 + 1).wrapping_mul(0x9e37_79b9)).is_multiple_of(LOTTERY_ODDS) {
                continue;
            }
            self.calls.retain(|(c, _)| *c != m.id);
            self.calls.push((m.id, now));
            self.called.push((m.id, 0));
            out.push(m.id);
        }
        out
    }

    /// The fall of monster `id` at tick `now` (`draw` a uniform draw for
    /// the next member of its group).
    pub fn fell(&mut self, id: u32, now: u64, draw: u64) -> Fell {
        let Some(m) = mob(id).filter(|m| m.zone == self.zone) else {
            return Fell::Nothing;
        };
        if !self.up(id, now) {
            return Fell::Nothing;
        }
        match m.role {
            Role::Time(n) | Role::Refill(n, _) => {
                let wait = if matches!(m.role, Role::Time(_)) {
                    TIME_RESPAWN
                } else {
                    REFILL_RESPAWN
                };
                if let Some(g) = self.groups.iter_mut().find(|g| g.drawn == id) {
                    g.drawn = g.members[(mix(draw ^ self.seed) % g.members.len() as u64) as usize];
                    g.back = now + wait * TICKS;
                }
                match m.role {
                    Role::Time(_) => {
                        let new = !self.granule(n);
                        self.granules |= 1 << n;
                        Fell::Time(n, new)
                    }
                    Role::Refill(_, eye) => Fell::Refill(eye),
                    _ => unreachable!(),
                }
            }
            Role::Stand => {
                self.fallen.push(id);
                Fell::Nothing
            }
            Role::Lottery(_) | Role::Qm => {
                self.forget(id);
                Fell::Nothing
            }
            Role::Lord => {
                self.forget(id);
                Fell::Lord
            }
        }
    }

    /// The monsters standing at `now`, in table order.
    pub fn standing(&self, now: u64) -> impl Iterator<Item = u32> + '_ {
        mobs()
            .iter()
            .filter(move |m| m.zone == self.zone && self.up(m.id, now))
            .map(|m| m.id)
    }
}

/// The hint of a ??? without its items (engine text after LandSandBoat's
/// `OMINOUS_PRESENCE`, "You feel an ominous presence, as if something
/// might happen if you possessed <item>.").
pub fn hint(q: &Qm) -> String {
    let names: Vec<&str> = q
        .items
        .iter()
        .map(|i| crate::inventory::Item::decode(u32::from(*i)).map_or("an item", |i| i.label()))
        .collect();
    format!(
        "You feel an ominous presence, as if something might happen if you possessed {}.",
        names.join(", ")
    )
}

/// The name of monster `id`.
pub fn name(id: u32) -> &'static str {
    mob(id).map_or("Something", |m| m.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_each_areas_statues_lords_and_qms() {
        validate().unwrap();
        for zone in [185, 186, 187, 188, 134, 135, 39, 40, 41, 42] {
            let of = |f: fn(&Role) -> bool| {
                mobs()
                    .iter()
                    .filter(|m| m.zone == zone && f(&m.role))
                    .count()
            };
            // Five time extension groups each, with a member each.
            for n in 0..5 {
                assert!(
                    mobs()
                        .iter()
                        .any(|m| m.zone == zone && m.role == Role::Time(n)),
                    "{zone} time {n}"
                );
            }
            assert!(of(|r| matches!(r, Role::Refill(..))) > 0, "{zone}");
            assert!(of(|r| *r == Role::Lord) > 0, "{zone} lord");
            assert!(markers(zone).count() > 0, "{zone}");
        }
        // Dynamis - San d'Oria: Overlord's Tombstone at the Barbaric Bijou's
        // ???.
        let tomb = mobs()
            .iter()
            .find(|m| m.name == "Overlord's Tombstone")
            .unwrap();
        assert_eq!(
            (tomb.zone, tomb.id, &tomb.role),
            (185, 17_534_977, &Role::Lord)
        );
        let q = qm(185, 17_535_223).next().unwrap();
        assert_eq!(
            (q.items.as_slice(), q.monsters.as_slice()),
            (&[3353][..], &[17_534_977][..])
        );
        // Tavnazia's ??? draws one of four Diabolos.
        assert_eq!(qm(42, 16_949_396).next().unwrap().monsters.len(), 4);
        // A refill statue of San d'Oria with its eye.
        assert_eq!(mob(17_535_004).unwrap().role, Role::Refill(0, Eye::Blue));
        // The first time extension of Xarcabard.
        assert_eq!(mob(17_330_531).unwrap().role, Role::Time(0));
        assert!(spawns().all(|s| s.caller == crate::quest_spawns::Caller::Dynamis));
        assert_eq!(win_key_item(10), Some("Dynamis - Tavnazia Sliver"));
        assert_eq!(win_key_item(11), None);
    }

    #[test]
    fn a_run_draws_one_statue_of_each_group_and_redraws_after_a_fall() {
        let mut run = Run::begin(185, 7);
        let standing: Vec<u32> = run.standing(0).collect();
        // Five time extensions and six refill statues.
        assert_eq!(standing.len(), 5 + 6 + 1, "{standing:?}");
        let te = standing
            .iter()
            .copied()
            .find(|id| matches!(mob(*id).unwrap().role, Role::Time(0)))
            .unwrap();
        assert_eq!(run.fell(te, 100, 1), Fell::Time(0, true));
        assert!(run.granule(0));
        // Its group's next member stands 85 seconds later.
        assert_eq!(run.standing(100).filter(|id| *id == te).count(), 0);
        let back = 100 + TIME_RESPAWN * TICKS;
        assert!(run
            .standing(back)
            .any(|id| matches!(mob(id).unwrap().role, Role::Time(0))));
        let again = run
            .standing(back)
            .find(|id| matches!(mob(*id).unwrap().role, Role::Time(0)))
            .unwrap();
        assert_eq!(run.fell(again, back, 2), Fell::Time(0, false));
        // A refill statue's eye.
        let rf = run
            .standing(back)
            .find(|id| matches!(mob(*id).unwrap().role, Role::Refill(..)))
            .unwrap();
        assert!(matches!(run.fell(rf, back, 3), Fell::Refill(_)));
        // Voidstreaker Butchnotch stands once.
        assert!(run.up(17_535_044, 0));
        assert_eq!(run.fell(17_535_044, 5, 0), Fell::Nothing);
        assert!(!run.up(17_535_044, 6));
    }

    #[test]
    fn a_qm_takes_its_items_and_calls_its_megaboss() {
        let mut run = Run::begin(185, 1);
        let none = |_: u16| false;
        let q = qm(185, 17_535_223).next().unwrap();
        assert_eq!(run.examine(q.id, none, 0), Examined::Asks(q));
        let bijou = |i: u16| i == 3353;
        assert_eq!(run.examine(q.id, bijou, 0), Examined::Calls(q, 17_534_977));
        assert!(run.up(17_534_977, 0));
        assert!(run.spot(17_534_977).unwrap().distance(q.spot()) < 0.01);
        // Nothing while he stands.
        assert_eq!(run.examine(q.id, bijou, 0), Examined::Nothing);
        assert_eq!(run.fell(17_534_977, 9, 0), Fell::Lord);
        assert!(!run.up(17_534_977, 10));
        // Another area's ??? is nothing here.
        assert_eq!(run.examine(17_539_322, bijou, 0), Examined::Nothing);
    }

    #[test]
    fn a_placeholder_calls_its_lottery_monster_one_time_in_ten() {
        let (nm, ph) = mobs()
            .iter()
            .find_map(|m| match &m.role {
                Role::Lottery(phs) if m.zone == 188 => Some((m.id, phs[0])),
                _ => None,
            })
            .unwrap();
        let mut calls = 0;
        for d in 0..1000u64 {
            let mut run = Run::begin(188, 0);
            if run.placeholder_fell(ph, 0, d * 7919) == [nm] {
                calls += 1;
                assert!(run.up(nm, 0));
                // Not again within twenty minutes once it fell.
                assert_eq!(run.fell(nm, 1, 0), Fell::Nothing);
                for e in 0..100 {
                    assert!(run.placeholder_fell(ph, 2, e).is_empty());
                }
                assert!(run.placeholder_fell(ph, LOTTERY_COOLDOWN * TICKS, 0).len() <= 1);
            }
        }
        assert!((60..=140).contains(&calls), "{calls}");
    }
}
