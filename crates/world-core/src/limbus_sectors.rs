//! Limbus's sectors: NW, SE and NE Apollyon, entered at Apollyon's inner
//! Swirling Vortexes, and Temenos's Northern Tower, entered at its Matter
//! Diffusion Module, each with the Cosmo-Cleanse and the sector's card
//! (and, for Central Apollyon, its chips).
//!
//! The data is LandSandBoat's (`content/lsb/limbus-sectors.tsv`,
//! GPL-3.0-or-later data): its legacy Limbus battlefield scripts (kept
//! under `documentation/limbus/`, live until 2025 and read here at the
//! 2024 commit whose ids are the owned client's), the sectors' spawn rows,
//! crates and portals. They were read as a behaviour reference; no code is
//! copied. The rules, as LandSandBoat's `Limbus` battlefield and the
//! sectors' scripts run them:
//!
//! - **Entry.** The sector's entry offers it while the Cosmo-Cleanse, one
//!   of the sector's cards and its chips are held; the Cosmo-Cleanse and
//!   the card are spent and the chips traded as the character goes in
//!   (`requiredKeyItems`, `requiredItems`). The time limit is the sector's,
//!   with LandSandBoat's warnings at 10 and 5 minutes, 1 minute, 30 and 10
//!   seconds; at its end the sector is lost and the character put out at
//!   the sector's loss exit.
//! - **Monsters.** A group's monsters stand from the entry (a battlefield's
//!   groups spawn with it), unless the group is `late` (LandSandBoat's
//!   `spawned = false`, or a group another group's fall adds): it stands
//!   when a rule calls it. They are quest monsters (`crate::quest_spawns`,
//!   caller [`crate::quest_spawns::Caller::Limbus`]), at the top of
//!   LandSandBoat's levels bound to 75 as every called monster; a NOTORIOUS
//!   pool takes the notorious profile.
//! - **Rules.** A group's rules say what a fall does: `death` (each fall of
//!   the group), `random` (the fall of the member drawn as the sector opens,
//!   LandSandBoat's `randomDeath`; `random2` to `random4` draw further,
//!   distinct members, as a script that shuffles its group and marks the
//!   first few), `all` (the group's last fall) or a count `n` (the group's
//!   `n`th fall). A rule opens a floor's gate, shows a crate at its place,
//!   shows a crate at the falling monster's place (`xi.limbus.spawnFrom`)
//!   or calls a late group. With a floor's gate open, walking into its
//!   trigger box carries the character to the next floor (LandSandBoat's
//!   trigger areas and teleport events).
//! - **Crates.** A crate shown from the entry stands from it; the others
//!   show when a rule shows them, at their own place, the falling monster's
//!   or a place drawn at entry from the sector's `spot` rows (SE Apollyon's
//!   third floor). Opening a time crate adds the sector's extension, a
//!   recovery crate restores HP and MP (its `wz_recover_all`), an item crate
//!   rolls its loot (each group its number of times, one row by weight a
//!   roll), the loot crate rolls its loot and wins the sector; 5 seconds
//!   later (`delayToExit`) the character is put out at the win exit. Each
//!   crate opens once; opening one of linked crates (LandSandBoat's
//!   `LINKED_CRATES`) empties the others.
//! - **Drops.** Each monster may drop an Ancient Beastcoin at its group's
//!   drop-list rate.
//!
//! ENGINE-AUTHORED:
//! - Where the entry and each floor teleport put a character is the client's
//!   event; here it is the floor's far end from its gate (a spot of the
//!   owned floor), searched for a standable spot near it.
//! - A monster LandSandBoat walks along a path stands at the path's first
//!   point (the engine has no patrol paths); a monster or crate whose place
//!   has no owned floor stands on the nearest floor within 4 m
//!   ([`nudges`]). The bosses' empowerment, the
//!   groups' resistance mods and mob mods are not carried.
//! - The crates are always-present session objects of the area: a crate not
//!   shown yet is sealed, an opened one empty; a shown crate is moved to its
//!   place as it shows (as a mining point's place moves).
//! - The run is session state (as Dynamis's hour, never saved): a restore,
//!   an arrival elsewhere or the character's fall ends it, and a character
//!   standing in a sector without a run is put out at the sector's loss exit.
use crate::bcnm::{Group as LootGroup, Loot};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/limbus-sectors.tsv");

/// Authority ticks a second.
pub const SECOND: u32 = 60;
/// LandSandBoat's time prompts (`xi.battlefield.SendTimePrompts`): seconds
/// left at which a warning is given.
pub const WARNINGS: [u32; 5] = [600, 300, 60, 30, 10];
/// LandSandBoat's `delayToExit`: from the loot crate's opening to the way
/// out (60 Hz ticks).
pub const EXIT_DELAY: u32 = 5 * SECOND;
/// Half a side of a gate's trigger box (LandSandBoat's 7 by 7 boxes) and
/// its height band (their `-4..4`).
pub const GATE_HALF: f32 = 3.5;
pub const GATE_BAND: f32 = 4.;
/// How far round a sector's places a character still stands in it (metres;
/// ENGINE-AUTHORED, for putting out a character without a run).
pub const FOOTPRINT_MARGIN: f32 = 40.;
/// Table bounds (the run's bit sets).
pub const MAX_MOBS: usize = 64;
pub const MAX_CRATES: usize = 64;
pub const MAX_GROUPS: usize = 16;
pub const MAX_FLOORS: usize = 8;
/// Distinct members a group may draw (`random` to `random4`).
pub const DRAWS: usize = 4;
/// The first action of `warp_network::Choice::Limbus` that enters a sector
/// (action `ENTER + sector index`).
pub const ENTER: u8 = 16;

/// What an Armoury Crate holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateKind {
    Item,
    Time,
    Recover,
    Loot,
}

/// How a crate starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Shown from the entry.
    Shown,
    /// Hidden until a rule shows it.
    Hidden,
    /// Hidden; its place is drawn at entry from the sector's spots.
    Spot,
}

/// When a group's rule fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Each fall of the group's monsters.
    Death,
    /// The fall of the member drawn as the sector opens (draw 0 to 3; the
    /// draws of one group are distinct members).
    Random(u8),
    /// The group's last fall.
    All,
    /// The group's `n`th fall.
    Count(u8),
}

/// What a rule does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open floor `n`'s gate.
    Gate(u8),
    /// Show crate (owned id) at its place.
    Crate(u32),
    /// Show crate (owned id) at the falling monster's place.
    Drop(u32),
    /// The late group stands.
    Call(u8),
}

/// One monster of a sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    /// Owned entity id.
    pub id: u32,
    pub name: String,
    /// Where it stands (server frame: y is down).
    pub at: [f32; 3],
    pub levels: (u8, u8),
    /// The pool's look model (`asset_cache::monster_models`).
    pub model: u16,
    pub notorious: bool,
    pub floor: u8,
    pub group: u8,
    /// Its Ancient Beastcoin drop rate (thousandths).
    pub coin: u16,
}

/// One Armoury Crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crate {
    pub id: u32,
    pub kind: CrateKind,
    /// Its own place (server frame).
    pub at: [f32; 3],
    pub start: Start,
}

/// One floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// Arrival (server frame; ENGINE-AUTHORED).
    pub arrive: [f32; 3],
    /// The gate to the next floor: the portal entity and the middle of its
    /// trigger box (server frame); `None` on the last floor.
    pub gate: Option<(u32, [f32; 3])>,
}

/// One rule of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub group: u8,
    pub on: Trigger,
    pub action: Action,
}

/// One sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub key: String,
    pub name: String,
    pub zone: u16,
    /// The owned entry that offers it.
    pub entry: u32,
    pub minutes: u16,
    /// Minutes a time crate adds.
    pub extend: u16,
    /// The card key items it takes (any one, spent with the Cosmo-Cleanse).
    pub cards: Vec<u16>,
    /// The items traded at the entry (one each; LandSandBoat's
    /// `requiredItems`).
    pub chips: Vec<u16>,
    /// Where a win and a loss put the character out (server frame).
    pub win: [f32; 3],
    pub lose: [f32; 3],
    pub floors: Vec<Floor>,
    pub mobs: Vec<Mob>,
    pub rules: Vec<Rule>,
    pub crates: Vec<Crate>,
    /// Each item or loot crate's loot groups.
    pub loot: Vec<(u32, Vec<LootGroup>)>,
    /// The groups that do not stand from the entry (bit `group - 1`).
    pub late: u16,
    /// The places a `Start::Spot` crate is drawn from (server frame).
    pub spots: Vec<[f32; 3]>,
    /// Linked crates: opening one empties the others.
    pub links: Vec<Vec<u32>>,
}

/// An entry vortex or module: where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub name: String,
    /// Server frame.
    pub at: [f32; 3],
    pub rot: u8,
}

/// The parsed table.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    pub sectors: Vec<Sector>,
}

/// A server-frame place in the engine frame (y up).
pub fn engine(at: [f32; 3]) -> Vec3 {
    Vec3::new(at[0], -at[1], at[2])
}

/// How far a monster or crate may be set off its place to stand on floor:
/// the place itself, then rings of 1 to 4 m (eight bearings each). Some
/// of LandSandBoat's places (Temenos's Thrym and Goblin Warlord and the
/// crates beside them) sit over a gap in the owned collision with floor
/// all round (ENGINE-AUTHORED, as a battlefield's placement).
pub fn nudges() -> impl Iterator<Item = Vec2> {
    std::iter::once(Vec2::ZERO).chain((1..=4).flat_map(|r| {
        (0..8).map(move |b| {
            let a = b as f32 * std::f32::consts::FRAC_PI_4;
            Vec2::new(a.cos(), a.sin()) * r as f32
        })
    }))
}

impl Sector {
    /// The time limit in 60 Hz ticks.
    pub fn limit(&self) -> u32 {
        u32::from(self.minutes) * 60 * SECOND
    }
    /// Floor `n`'s arrival (1-based), engine frame.
    pub fn arrival(&self, floor: u8) -> Option<Vec3> {
        let f = self.floors.get(usize::from(floor).checked_sub(1)?)?;
        Some(engine(f.arrive))
    }
    /// Floor `n`'s gate: its portal and the middle of its box, engine frame.
    pub fn gate(&self, floor: u8) -> Option<(u32, Vec3)> {
        let f = self.floors.get(usize::from(floor).checked_sub(1)?)?;
        f.gate.map(|(id, at)| (id, engine(at)))
    }
    pub fn mob_index(&self, id: u32) -> Option<usize> {
        self.mobs.iter().position(|m| m.id == id)
    }
    pub fn crate_index(&self, id: u32) -> Option<usize> {
        self.crates.iter().position(|c| c.id == id)
    }
    /// Crate `id`'s loot groups (none for a time or recovery crate).
    pub fn loot_of(&self, id: u32) -> &[LootGroup] {
        self.loot
            .iter()
            .find(|(c, _)| *c == id)
            .map_or(&[], |(_, g)| g.as_slice())
    }
    /// Whether group `group` stands from the entry.
    pub fn stands_from_entry(&self, group: u8) -> bool {
        group >= 1 && self.late & (1 << (group - 1)) == 0
    }
    /// The card label of the entry's menu: "Red Card" or "Red Card or
    /// Black Card".
    pub fn card_label(&self) -> String {
        self.cards
            .iter()
            .map(|c| crate::quest_log::key_item_name(*c))
            .collect::<Vec<_>>()
            .join(" or ")
    }
    /// Whether a place (engine frame) lies in the sector's footprint: within
    /// [`FOOTPRINT_MARGIN`] of the box round one of its floors (the floor's
    /// arrival, gate and monsters).
    pub fn holds(&self, at: Vec3) -> bool {
        let p = Vec2::new(at.x, at.z);
        (1..=self.floors.len() as u8).any(|n| {
            let f = &self.floors[usize::from(n) - 1];
            let places = std::iter::once(f.arrive)
                .chain(f.gate.map(|g| g.1))
                .chain(self.mobs.iter().filter(|m| m.floor == n).map(|m| m.at))
                .map(|p| Vec2::new(p[0], p[2]));
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for q in places {
                lo = lo.min(q);
                hi = hi.max(q);
            }
            p.cmpge(lo - FOOTPRINT_MARGIN).all() && p.cmple(hi + FOOTPRINT_MARGIN).all()
        })
    }
}

fn parse(text: &str) -> Result<Table, String> {
    let mut out: Vec<Sector> = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("limbus-sectors.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad("number"))
        };
        let int = |s: &str| s.parse::<u32>().map_err(|_| bad("integer"));
        let small = |s: &str| u8::try_from(int(s)?).map_err(|_| bad("small integer"));
        let short = |s: &str| u16::try_from(int(s)?).map_err(|_| bad("integer"));
        let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| bad("id"));
        let point = |x: &str, y: &str, z: &str| -> Result<[f32; 3], String> {
            Ok([float(x)?, float(y)?, float(z)?])
        };
        if f[0] == "entry" {
            let ["entry", zone, id, name, x, y, z, rot] = f[..] else {
                return Err(bad("entry columns"));
            };
            let zone = short(zone)?;
            let id = hex(id)?;
            if zone != crate::limbus::APOLLYON && zone != crate::limbus::TEMENOS
                || id >> 12 != 0x01000 | u32::from(zone)
                || name.is_empty()
                || entries.iter().any(|e| e.id == id)
            {
                return Err(bad("entry"));
            }
            entries.push(Entry {
                zone,
                id,
                name: name.into(),
                at: point(x, y, z)?,
                rot: small(rot)?,
            });
            continue;
        }
        if f[0] == "sector" {
            let ["sector", key, zone, entry, minutes, extend, cards, name] = f[..] else {
                return Err(bad("sector columns"));
            };
            if out.iter().any(|s| s.key == key) || name.is_empty() {
                return Err(bad("sector key"));
            }
            let zone = short(zone)?;
            let entry = hex(entry)?;
            if !entries.iter().any(|e| e.zone == zone && e.id == entry) {
                return Err(bad("an entry with no entry row"));
            }
            let cards = cards
                .split(',')
                .map(short)
                .collect::<Result<Vec<u16>, String>>()?;
            if cards.is_empty()
                || cards.iter().any(|c| {
                    ![
                        crate::limbus::WHITE_CARD,
                        crate::limbus::RED_CARD,
                        crate::limbus::BLACK_CARD,
                    ]
                    .contains(c)
                })
            {
                return Err(bad("card"));
            }
            let (minutes, extend) = (short(minutes)?, short(extend)?);
            if !(1..=90).contains(&minutes) || extend > 30 {
                return Err(bad("time"));
            }
            out.push(Sector {
                key: key.into(),
                name: name.into(),
                zone,
                entry,
                minutes,
                extend,
                cards,
                chips: Vec::new(),
                win: [0.; 3],
                lose: [0.; 3],
                floors: Vec::new(),
                mobs: Vec::new(),
                rules: Vec::new(),
                crates: Vec::new(),
                loot: Vec::new(),
                late: 0,
                spots: Vec::new(),
                links: Vec::new(),
            });
            continue;
        }
        let key = f.get(1).copied().unwrap_or("");
        let Some(s) = out.iter_mut().find(|s| s.key == key) else {
            return Err(bad("row before its sector"));
        };
        let in_zone = |id: u32| id >> 12 == 0x01000 | u32::from(s.zone) && id & 0xfff != 0;
        match f[..] {
            ["exit", _, kind, x, y, z] => {
                let at = point(x, y, z)?;
                match kind {
                    "win" => s.win = at,
                    "lose" => s.lose = at,
                    _ => return Err(bad("exit kind")),
                }
            }
            ["chip", _, item] => {
                let item = short(item)?;
                if crate::inventory::Item::decode(u32::from(item)).is_err()
                    || s.chips.contains(&item)
                {
                    return Err(bad("chip"));
                }
                s.chips.push(item);
            }
            ["floor", _, floor, x, y, z, gate, gx, gy, gz] => {
                if usize::from(small(floor)?) != s.floors.len() + 1 {
                    return Err(bad("floors out of order"));
                }
                let gate = match gate {
                    "-" => None,
                    g => {
                        let id = hex(g)?;
                        if !in_zone(id) {
                            return Err(bad("gate of another zone"));
                        }
                        Some((id, point(gx, gy, gz)?))
                    }
                };
                s.floors.push(Floor {
                    arrive: point(x, y, z)?,
                    gate,
                });
            }
            ["group", _, group, on, action, arg] => {
                let on = match on {
                    "death" => Trigger::Death,
                    "random" => Trigger::Random(0),
                    "random2" => Trigger::Random(1),
                    "random3" => Trigger::Random(2),
                    "random4" => Trigger::Random(3),
                    "all" => Trigger::All,
                    n => match small(n) {
                        Ok(n) if n > 0 => Trigger::Count(n),
                        _ => return Err(bad("trigger")),
                    },
                };
                let action = match action {
                    "gate" => Action::Gate(small(arg)?),
                    "crate" => Action::Crate(hex(arg)?),
                    "drop" => Action::Drop(hex(arg)?),
                    "call" => Action::Call(small(arg)?),
                    _ => return Err(bad("action")),
                };
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.rules.push(Rule { group, on, action });
            }
            ["late", _, group] => {
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.late |= 1 << (group - 1);
            }
            ["spot", _, x, y, z] => s.spots.push(point(x, y, z)?),
            ["link", _, ref ids @ ..] => {
                let ids = ids
                    .iter()
                    .map(|i| hex(i))
                    .collect::<Result<Vec<u32>, String>>()?;
                if ids.len() < 2 {
                    return Err(bad("link"));
                }
                s.links.push(ids);
            }
            ["mob", _, floor, group, id, name, x, y, z, at, lo, hi, model, kind, coin] => {
                let id = hex(id)?;
                let levels = (small(lo)?, small(hi)?);
                let notorious = match kind {
                    "nm" => true,
                    "troop" => false,
                    _ => return Err(bad("kind")),
                };
                if !in_zone(id)
                    || name.is_empty()
                    || !matches!(at, "spawn" | "path")
                    || levels.0 == 0
                    || levels.0 > levels.1
                    || levels.1 > 120
                {
                    return Err(bad("mob"));
                }
                let coin = short(coin)?;
                if coin > 1000 {
                    return Err(bad("coin rate"));
                }
                s.mobs.push(Mob {
                    id,
                    name: name.into(),
                    at: point(x, y, z)?,
                    levels,
                    model: short(model)?,
                    notorious,
                    floor: small(floor)?,
                    group: small(group)?,
                    coin,
                });
            }
            ["crate", _, id, kind, x, y, z, start] => {
                let id = hex(id)?;
                let kind = match kind {
                    "item" => CrateKind::Item,
                    "time" => CrateKind::Time,
                    "recover" => CrateKind::Recover,
                    "loot" => CrateKind::Loot,
                    _ => return Err(bad("crate kind")),
                };
                let start = match start {
                    "shown" => Start::Shown,
                    "hidden" => Start::Hidden,
                    "spot" => Start::Spot,
                    _ => return Err(bad("crate start")),
                };
                if !in_zone(id) {
                    return Err(bad("crate of another zone"));
                }
                s.crates.push(Crate {
                    id,
                    kind,
                    at: point(x, y, z)?,
                    start,
                });
            }
            ["loot", _, crate_id, group, rolls, item, weight] => {
                let crate_id = hex(crate_id)?;
                let group = small(group)?;
                let row = Loot {
                    item: short(item)?,
                    weight: short(weight)?,
                    amount: 1,
                };
                if row.weight == 0 || row.item == crate::bcnm::GIL {
                    return Err(bad("loot row"));
                }
                let rolls = small(rolls)?;
                let groups = match s.loot.iter_mut().find(|(c, _)| *c == crate_id) {
                    Some((_, g)) => g,
                    None => {
                        s.loot.push((crate_id, Vec::new()));
                        &mut s.loot.last_mut().unwrap().1
                    }
                };
                if usize::from(group) == groups.len() + 1 {
                    groups.push(LootGroup {
                        rolls,
                        rows: Vec::new(),
                    });
                } else if usize::from(group) != groups.len() {
                    return Err(bad("loot groups out of order"));
                }
                let g = groups.last_mut().unwrap();
                if g.rolls != rolls || rolls == 0 {
                    return Err(bad("loot rolls"));
                }
                g.rows.push(row);
            }
            _ => return Err(bad("row")),
        }
    }
    for s in &out {
        check(s)?;
    }
    // A monster or crate belongs to one sector.
    let mut ids: Vec<u32> = out
        .iter()
        .flat_map(|s| {
            s.mobs
                .iter()
                .map(|m| m.id)
                .chain(s.crates.iter().map(|c| c.id))
        })
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != all || out.len() > usize::from(u8::MAX - ENTER) {
        return Err("limbus-sectors.tsv: an id in two places".into());
    }
    if entries.iter().any(|e| !out.iter().any(|s| s.entry == e.id)) {
        return Err("limbus-sectors.tsv: an entry that offers no sector".into());
    }
    Ok(Table {
        entries,
        sectors: out,
    })
}

/// A sector's shape: every floor but the last has a gate a rule opens,
/// every crate a rule shows is a hidden crate, every late group is called,
/// a group has members for its draws, the spot crates have spots, the
/// links name the sector's crates, one loot crate, the bounds of the run's
/// bit sets.
fn check(s: &Sector) -> Result<(), String> {
    let bad = |what: &str| format!("limbus sector {}: {what}", s.key);
    let floors = s.floors.len();
    if floors == 0
        || floors > MAX_FLOORS
        || s.mobs.is_empty()
        || s.mobs.len() > MAX_MOBS
        || s.crates.len() > MAX_CRATES
        || s.win == [0.; 3]
        || s.lose == [0.; 3]
    {
        return Err(bad("shape"));
    }
    for (i, f) in s.floors.iter().enumerate() {
        let last = i + 1 == floors;
        if f.gate.is_some() == last {
            return Err(bad("gates"));
        }
        if !last
            && !s
                .rules
                .iter()
                .any(|r| r.action == Action::Gate(i as u8 + 1))
        {
            return Err(bad("a gate no rule opens"));
        }
    }
    for m in &s.mobs {
        if m.floor == 0
            || usize::from(m.floor) > floors
            || m.group == 0
            || usize::from(m.group) > MAX_GROUPS
        {
            return Err(bad("mob floor or group"));
        }
    }
    let members = |g: u8| s.mobs.iter().filter(|m| m.group == g).count();
    for r in &s.rules {
        if members(r.group) == 0 {
            return Err(bad("a rule of no group"));
        }
        match r.on {
            Trigger::Random(d) if usize::from(d) >= members(r.group) => {
                return Err(bad("more draws than members"))
            }
            Trigger::Count(n) if usize::from(n) > members(r.group) => {
                return Err(bad("a count past the group"))
            }
            _ => {}
        }
        match r.action {
            Action::Gate(n) if n == 0 || usize::from(n) >= floors => return Err(bad("gate rule")),
            Action::Crate(id) | Action::Drop(id) => {
                let c = s
                    .crates
                    .iter()
                    .find(|c| c.id == id)
                    .ok_or_else(|| bad("a rule's crate"))?;
                if c.start == Start::Shown {
                    return Err(bad("a rule shows a shown crate"));
                }
            }
            Action::Call(g) if s.stands_from_entry(g) || members(g) == 0 => {
                return Err(bad("a call of a group standing from the entry"))
            }
            _ => {}
        }
    }
    for g in 1..=MAX_GROUPS as u8 {
        let late = !s.stands_from_entry(g);
        if late
            && (members(g) == 0
                || !s.rules.iter().any(|r| r.action == Action::Call(g))
                || s.rules
                    .iter()
                    .any(|r| r.group == g && r.action == Action::Call(g)))
        {
            return Err(bad("a late group nothing calls"));
        }
    }
    for c in &s.crates {
        let has_loot = !s.loot_of(c.id).is_empty();
        if has_loot != matches!(c.kind, CrateKind::Item | CrateKind::Loot) {
            return Err(bad("crate loot"));
        }
    }
    let spot_crates = s.crates.iter().filter(|c| c.start == Start::Spot).count();
    if spot_crates > s.spots.len() || (spot_crates == 0) != s.spots.is_empty() {
        return Err(bad("spots"));
    }
    if s.links
        .iter()
        .flatten()
        .any(|id| s.crate_index(*id).is_none())
    {
        return Err(bad("a link of no crate"));
    }
    if s.loot.iter().any(|(c, _)| s.crate_index(*c).is_none())
        || s.crates
            .iter()
            .filter(|c| c.kind == CrateKind::Loot)
            .count()
            != 1
    {
        return Err(bad("loot crates"));
    }
    Ok(())
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("content/lsb/limbus-sectors.tsv"))
}

/// Every sector, in table order (the index of [`Run::sector`]).
pub fn sectors() -> &'static [Sector] {
    &table().sectors
}

pub fn sector(index: usize) -> Option<&'static Sector> {
    sectors().get(index)
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// The entries, in table order (the index of
/// `warp_network::Role::LimbusEntry`).
pub fn entries() -> &'static [Entry] {
    &table().entries
}

/// Whether warp action `index` enters a sector (`ENTER + sector index`).
pub fn action(index: u8) -> bool {
    index >= ENTER && sector(usize::from(index - ENTER)).is_some()
}

/// The sectors entry `id` of `zone` offers (indices).
pub fn at_entry(zone: u16, id: u32) -> impl Iterator<Item = usize> {
    sectors()
        .iter()
        .enumerate()
        .filter(move |(_, s)| s.zone == zone && s.entry == id)
        .map(|(i, _)| i)
}

/// The sector and index of monster `id`.
pub fn mob(id: u32) -> Option<(usize, usize)> {
    sectors()
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.mob_index(id).map(|m| (i, m)))
}

/// The sector and index of crate `id` of `zone`.
pub fn crate_of(zone: u16, id: u32) -> Option<(usize, usize)> {
    sectors()
        .iter()
        .enumerate()
        .filter(|(_, s)| s.zone == zone)
        .find_map(|(i, s)| s.crate_index(id).map(|c| (i, c)))
}

/// The crates of `zone` (session objects of the area).
pub fn markers(zone: u16) -> impl Iterator<Item = &'static Crate> {
    sectors()
        .iter()
        .filter(move |s| s.zone == zone)
        .flat_map(|s| s.crates.iter())
}

/// Whether `id` of `zone` is one of its sectors' crates (an object).
pub fn actor(zone: u16, id: u32) -> bool {
    crate_of(zone, id).is_some()
}

/// The sectors' monsters as quest monsters (`crate::quest_spawns`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    sectors().iter().flat_map(|s| {
        s.mobs.iter().map(move |m| crate::quest_spawns::Spawn {
            zone: s.zone,
            id: m.id,
            name: m.name.clone(),
            at: engine(m.at),
            levels: m.levels,
            model: m.model,
            caller: crate::quest_spawns::Caller::Limbus,
            troop: !m.notorious,
        })
    })
}

/// A logged sector event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Sector `index` entered with card key item `card` (it, the
    /// Cosmo-Cleanse and the sector's chips spent).
    Entered(u8, u16),
    /// Seconds left (a warning).
    TimeLeft(u32),
    /// Floor `n`'s gate opened, with the minutes left.
    Gate(u8, u32),
    /// Carried to floor `n`.
    Floor(u8),
    /// A time crate added this many minutes; the minutes left.
    Extended(u16, u32),
    /// A recovery crate restored HP and MP.
    Recovered,
    /// Loot rows the engine does not carry, left out of a crate.
    LeftOut(u8),
    Won(u8),
    TimedOut(u8),
    Fell(u8),
    /// It cannot be entered now (another battle, a round, a fall).
    Busy,
    /// No standable floor at the arrival (nothing spent).
    NoFloor,
}

impl Event {
    fn name(index: u8) -> &'static str {
        sector(usize::from(index)).map_or("the sector", |s| s.name.as_str())
    }
    /// The battle log line (engine text).
    pub fn line(self) -> String {
        match self {
            Self::Entered(i, card) => {
                let s = sector(usize::from(i));
                let chips = s.map_or(String::new(), |s| {
                    s.chips
                        .iter()
                        .filter_map(|c| crate::inventory::Item::decode(u32::from(*c)).ok())
                        .map(|c| format!(", the {}", c.label()))
                        .collect()
                });
                format!(
                    "The {}{chips} and the Cosmo-Cleanse are spent. You enter {}: {} minutes.",
                    crate::quest_log::key_item_name(card),
                    Self::name(i),
                    s.map_or(0, |s| s.minutes),
                )
            }
            Self::TimeLeft(s) if s >= 60 => format!("{} minute(s) remain in Limbus.", s / 60),
            Self::TimeLeft(s) => format!("{s} seconds remain in Limbus."),
            Self::Gate(n, m) => format!("A vortex opens on floor {n} ({m} minute(s) remain)."),
            Self::Floor(n) => format!("You are carried to floor {n}."),
            Self::Extended(add, left) => format!(
                "Your time in Limbus is extended by {add} minutes ({left} minute(s) remain)."
            ),
            Self::Recovered => "The crate restores your HP and MP.".into(),
            Self::LeftOut(n) => format!("{n} reward(s) the engine does not carry are left out."),
            Self::Won(i) => format!("{} is cleared. You will be carried out.", Self::name(i)),
            Self::TimedOut(i) => format!(
                "{}: time is up. You are carried out of Limbus.",
                Self::name(i)
            ),
            Self::Fell(i) => format!("{}: you have fallen. The sector is lost.", Self::name(i)),
            Self::Busy => "The sector cannot be entered now; nothing is spent.".into(),
            Self::NoFloor => "The sector cannot be entered here; nothing is spent.".into(),
        }
    }
}

/// How a run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Open,
    Won,
    TimedOut,
    Fell,
}

/// What opening a crate did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// Not shown yet (or not this run's sector).
    Sealed,
    /// Opened before (or a linked crate was).
    Empty,
    /// The time limit grew by this many minutes.
    Time(u16),
    Recover,
    /// An item crate's loot groups.
    Item(&'static [LootGroup]),
    /// The loot crate's groups; the sector is won.
    Loot(&'static [LootGroup]),
}

/// Where a crate a fall shows stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// At this place (server frame): its own, or its drawn spot.
    At([f32; 3]),
    /// At the falling monster's place.
    Fallen,
}

/// What a monster's fall did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fall {
    /// The events to log.
    pub events: Vec<Event>,
    /// The crates it showed and where.
    pub shown: Vec<(u32, Place)>,
    /// Whether it called a late group.
    pub called: bool,
}

/// A sector under way (session state, never saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The sector's table index.
    pub sector: u8,
    /// The floor the character is on (1-based).
    pub floor: u8,
    pub phase: Phase,
    /// Ticks left.
    remaining: u32,
    /// Gates open (bit `n - 1`: floor `n`'s).
    gates: u8,
    /// Defeated monsters (bit: the sector's monster index).
    defeated: u64,
    /// Crates shown and opened (bit: the sector's crate index).
    shown: u64,
    opened: u64,
    /// Each group's drawn members (index + 1 into the sector's monsters; 0
    /// none): the ones whose falls fire its `random` rules.
    drawn: [[u8; DRAWS]; MAX_GROUPS],
    /// Each group's falls so far.
    falls: [u8; MAX_GROUPS],
    /// The groups standing (bit `group - 1`).
    called: u16,
    /// Each spot crate's drawn spot (index + 1 into the sector's spots).
    spot: [u8; MAX_CRATES],
    /// The last warning given (seconds), so each is given once.
    warned: u32,
    /// Ticks from a win to the way out.
    exit_in: u32,
    /// The monsters' last call up failed (a spot that bears no body): not
    /// tried again until a rule calls a group.
    pub stranded: bool,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// `items` shuffled by `seed` (Fisher-Yates).
fn shuffle<T>(items: &mut [T], seed: u64) {
    for i in (1..items.len()).rev() {
        let j = (mix(seed ^ (i as u64).rotate_left(23)) % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

impl Run {
    /// Sector `index` opened, its random members and crate spots drawn from
    /// `seed`.
    pub fn open(index: usize, seed: u64) -> Option<Self> {
        let s = sector(index)?;
        let mut drawn = [[0u8; DRAWS]; MAX_GROUPS];
        for g in 1..=MAX_GROUPS as u8 {
            let draws = s
                .rules
                .iter()
                .filter_map(|r| match r.on {
                    Trigger::Random(d) if r.group == g => Some(usize::from(d) + 1),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            if draws == 0 {
                continue;
            }
            let mut members: Vec<usize> = (0..s.mobs.len())
                .filter(|m| s.mobs[*m].group == g)
                .collect();
            shuffle(&mut members, mix(seed ^ u64::from(g)));
            for (d, m) in members.iter().take(draws).enumerate() {
                drawn[usize::from(g) - 1][d] = *m as u8 + 1;
            }
        }
        let shown = s
            .crates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.start == Start::Shown)
            .fold(0u64, |b, (i, _)| b | 1 << i);
        let mut spots: Vec<u8> = (1..=s.spots.len() as u8).collect();
        shuffle(&mut spots, mix(seed.rotate_left(13) ^ 0x5bd1_e995));
        let mut spot = [0u8; MAX_CRATES];
        for (k, (i, _)) in s
            .crates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.start == Start::Spot)
            .enumerate()
        {
            spot[i] = spots[k];
        }
        Some(Self {
            sector: index as u8,
            floor: 1,
            phase: Phase::Open,
            remaining: s.limit(),
            gates: 0,
            defeated: 0,
            shown,
            opened: 0,
            drawn,
            falls: [0; MAX_GROUPS],
            called: !s.late,
            spot,
            warned: u32::MAX,
            exit_in: 0,
            stranded: false,
        })
    }
    pub fn definition(&self) -> &'static Sector {
        &sectors()[usize::from(self.sector)]
    }
    pub fn open_run(&self) -> bool {
        self.phase == Phase::Open
    }
    /// Whether group `group` stands (from the entry, or called).
    pub fn group_called(&self, group: u8) -> bool {
        (1..=MAX_GROUPS as u8).contains(&group) && self.called & (1 << (group - 1)) != 0
    }
    /// Whether monster `id` stands: one of this sector's, its group called,
    /// not defeated, while the run is open.
    pub fn up(&self, id: u32) -> bool {
        let s = self.definition();
        self.open_run()
            && s.mob_index(id).is_some_and(|i| {
                self.defeated & (1 << i) == 0 && self.group_called(s.mobs[i].group)
            })
    }
    pub fn is_defeated(&self, id: u32) -> bool {
        self.definition()
            .mob_index(id)
            .is_some_and(|i| self.defeated & (1 << i) != 0)
    }
    /// The member drawn for group `group`'s `random` rules.
    pub fn drawn(&self, group: u8) -> Option<u32> {
        self.drawn_at(group, 0)
    }
    /// The member of group `group`'s draw `draw` (0 for `random`, 1 for
    /// `random2`, ...).
    pub fn drawn_at(&self, group: u8, draw: u8) -> Option<u32> {
        let i = *self
            .drawn
            .get(usize::from(group).checked_sub(1)?)?
            .get(usize::from(draw))?;
        (i != 0).then(|| self.definition().mobs[usize::from(i) - 1].id)
    }
    pub fn gate_open(&self, floor: u8) -> bool {
        (1..=8).contains(&floor) && self.gates & (1 << (floor - 1)) != 0
    }
    pub fn crate_shown(&self, id: u32) -> bool {
        self.definition()
            .crate_index(id)
            .is_some_and(|i| self.shown & (1 << i) != 0)
    }
    pub fn crate_opened(&self, id: u32) -> bool {
        self.definition()
            .crate_index(id)
            .is_some_and(|i| self.opened & (1 << i) != 0)
    }
    /// Where crate `id` stands when a rule shows it at its place (server
    /// frame): its drawn spot, else its own place.
    pub fn crate_place(&self, id: u32) -> Option<[f32; 3]> {
        let s = self.definition();
        let i = s.crate_index(id)?;
        let spot = self.spot[i];
        Some(if spot != 0 {
            s.spots[usize::from(spot) - 1]
        } else {
            s.crates[i].at
        })
    }
    /// Ticks left.
    pub fn remaining(&self) -> u32 {
        self.remaining
    }
    /// Whole minutes left (rounded up, as the log says them).
    pub fn minutes_left(&self) -> u32 {
        self.remaining.div_ceil(60 * SECOND)
    }
    /// Monster `id` defeated: its group's rules fire. Nothing for a monster
    /// not standing.
    pub fn defeat(&mut self, id: u32) -> Fall {
        let mut out = Fall::default();
        if !self.up(id) {
            return out;
        }
        let s = self.definition();
        let i = s.mob_index(id).unwrap();
        self.defeated |= 1 << i;
        let group = s.mobs[i].group;
        let slot = usize::from(group) - 1;
        self.falls[slot] = self.falls[slot].saturating_add(1);
        let falls = self.falls[slot];
        let last = s
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group == group)
            .all(|(j, _)| self.defeated & (1 << j) != 0);
        for r in s.rules.iter().filter(|r| r.group == group) {
            let fires = match r.on {
                Trigger::Death => true,
                Trigger::Random(d) => self.drawn_at(group, d) == Some(id),
                Trigger::All => last,
                Trigger::Count(n) => falls == n,
            };
            if !fires {
                continue;
            }
            match r.action {
                Action::Gate(n) if !self.gate_open(n) => {
                    self.gates |= 1 << (n - 1);
                    out.events.push(Event::Gate(n, self.minutes_left()));
                }
                Action::Crate(c) | Action::Drop(c) => {
                    let Some(k) = s.crate_index(c) else {
                        continue;
                    };
                    if self.shown & (1 << k) != 0 || self.opened & (1 << k) != 0 {
                        continue;
                    }
                    self.shown |= 1 << k;
                    let place = match r.action {
                        Action::Drop(_) => Place::Fallen,
                        _ => Place::At(self.crate_place(c).unwrap_or(s.crates[k].at)),
                    };
                    out.shown.push((c, place));
                }
                Action::Call(g) if !self.group_called(g) => {
                    self.called |= 1 << (g - 1);
                    self.stranded = false;
                    out.called = true;
                }
                _ => {}
            }
        }
        out
    }
    /// Open crate `id` (once; its linked crates are emptied). A time crate's
    /// minutes are added here; the authority pays the rest.
    pub fn open_crate(&mut self, id: u32) -> Opened {
        let s = self.definition();
        let Some(k) = s.crate_index(id) else {
            return Opened::Sealed;
        };
        if !self.open_run() || self.shown & (1 << k) == 0 {
            return Opened::Sealed;
        }
        if self.opened & (1 << k) != 0 {
            return Opened::Empty;
        }
        self.opened |= 1 << k;
        for link in s.links.iter().filter(|l| l.contains(&id)) {
            for other in link {
                if let Some(o) = s.crate_index(*other) {
                    self.opened |= 1 << o;
                }
            }
        }
        match s.crates[k].kind {
            CrateKind::Time => {
                self.remaining = self
                    .remaining
                    .saturating_add(u32::from(s.extend) * 60 * SECOND);
                Opened::Time(s.extend)
            }
            CrateKind::Recover => Opened::Recover,
            CrateKind::Item => Opened::Item(s.loot_of(id)),
            CrateKind::Loot => {
                self.phase = Phase::Won;
                self.exit_in = EXIT_DELAY;
                Opened::Loot(s.loot_of(id))
            }
        }
    }
    /// One 60 Hz tick of an open run: a warning or the time-out; of a won
    /// one, the way out's delay.
    pub fn tick(&mut self) -> Option<Event> {
        match self.phase {
            Phase::Open => {
                self.remaining = self.remaining.saturating_sub(1);
                if self.remaining == 0 {
                    self.phase = Phase::TimedOut;
                    return Some(Event::TimedOut(self.sector));
                }
                let seconds = self.remaining / SECOND;
                let due = WARNINGS
                    .into_iter()
                    .find(|w| seconds < *w && self.warned > *w)?;
                self.warned = due;
                Some(Event::TimeLeft(due))
            }
            Phase::Won => {
                self.exit_in = self.exit_in.saturating_sub(1);
                None
            }
            Phase::TimedOut | Phase::Fell => None,
        }
    }
    /// The character fell: the run is lost.
    pub fn fall(&mut self) -> Option<Event> {
        if !self.open_run() {
            return None;
        }
        self.phase = Phase::Fell;
        Some(Event::Fell(self.sector))
    }
    /// Whether the run has ended and its way out is due.
    pub fn out_due(&self) -> bool {
        match self.phase {
            Phase::Open => false,
            Phase::Won => self.exit_in == 0,
            Phase::TimedOut | Phase::Fell => true,
        }
    }
    /// Where the way out puts the character (engine frame): the win exit
    /// after a win, else the loss exit.
    pub fn exit(&self) -> Vec3 {
        let s = self.definition();
        engine(if self.phase == Phase::Won {
            s.win
        } else {
            s.lose
        })
    }
    /// The next floor when `at` (engine frame) stands in the current floor's
    /// open gate's trigger box.
    pub fn at_gate(&self, at: Vec3) -> Option<u8> {
        if !self.open_run() || !self.gate_open(self.floor) {
            return None;
        }
        let (_, g) = self.definition().gate(self.floor)?;
        ((at.x - g.x).abs() <= GATE_HALF
            && (at.z - g.z).abs() <= GATE_HALF
            && (at.y - g.y).abs() <= GATE_BAND)
            .then_some(self.floor + 1)
    }
    /// Carried to floor `n`.
    pub fn arrive(&mut self, floor: u8) {
        self.floor = floor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(key: &str) -> usize {
        sectors().iter().position(|s| s.key == key).unwrap()
    }
    fn nw() -> usize {
        index("nw")
    }

    #[test]
    fn the_table_holds_nw_apollyon() {
        validate().unwrap();
        let s = &sectors()[nw()];
        assert_eq!((s.zone, s.entry), (crate::limbus::APOLLYON, 0x0102_6162));
        assert_eq!((s.minutes, s.extend), (30, 5));
        assert_eq!(s.cards, [crate::limbus::RED_CARD]);
        assert!(s.chips.is_empty());
        assert_eq!(s.floors.len(), 5);
        assert_eq!(s.mobs.len(), 34);
        assert_eq!(s.crates.len(), 21);
        // Four item crates and the loot crate hold loot.
        assert_eq!(s.loot.len(), 5);
        let kind = |k| s.crates.iter().filter(|c| c.kind == k).count();
        assert_eq!(
            (
                kind(CrateKind::Item),
                kind(CrateKind::Time),
                kind(CrateKind::Recover),
                kind(CrateKind::Loot)
            ),
            (4, 12, 4, 1)
        );
        // The gates are LandSandBoat's portals (PORTAL[1..4]).
        let gates: Vec<u32> = (1..=4).map(|f| s.gate(f).unwrap().0).collect();
        assert_eq!(gates, [0x0102_616a, 0x0102_616b, 0x0102_616c, 0x0102_6168]);
        assert!(s.gate(5).is_none());
        // Every monster is a quest monster of Apollyon (caller Limbus).
        let spawns: Vec<_> = spawns().filter(|sp| sp.zone == s.zone).collect();
        assert_eq!(spawns.len(), 34 + 36 + 51 + 1);
        assert!(spawns
            .iter()
            .all(|sp| sp.caller == crate::quest_spawns::Caller::Limbus));
        for s in sectors() {
            for m in &s.mobs {
                let q = crate::quest_spawns::spawn(m.id).expect("a quest spawn");
                assert_eq!(q.name, m.name);
                assert!(q.level() <= 75);
            }
            // Each crate is an object of its zone and of no other.
            let other = if s.zone == crate::limbus::APOLLYON {
                crate::limbus::TEMENOS
            } else {
                crate::limbus::APOLLYON
            };
            for c in &s.crates {
                assert!(actor(s.zone, c.id));
                assert!(!actor(other, c.id));
            }
            // The exits lie out of the sector's footprint, the arrivals in it.
            assert!(
                !s.holds(engine(s.win)) && !s.holds(engine(s.lose)),
                "{}",
                s.key
            );
            for f in 1..=s.floors.len() as u8 {
                assert!(s.holds(s.arrival(f).unwrap()), "{} {f}", s.key);
            }
            // No entry stands in a sector of its zone.
            for e in entries().iter().filter(|e| e.zone == s.zone) {
                assert!(!s.holds(engine(e.at)), "{} {:#010x}", s.key, e.id);
            }
        }
        let e = &entries()[0];
        assert_eq!(
            (e.zone, e.id, e.name.as_str()),
            (s.zone, s.entry, "Swirling Vortex")
        );
        assert_eq!(at_entry(crate::limbus::APOLLYON, 0x0102_6162).count(), 1);
        // The east vortex offers SE, NE and Central Apollyon; Temenos's
        // module its Northern Tower.
        let east: Vec<&str> = at_entry(crate::limbus::APOLLYON, 0x0102_6163)
            .map(|i| sectors()[i].key.as_str())
            .collect();
        assert_eq!(east, ["se", "ne", "ca"]);
        let module: Vec<&str> = at_entry(crate::limbus::TEMENOS, 0x0102_51a4)
            .map(|i| sectors()[i].key.as_str())
            .collect();
        assert_eq!(module, ["tn"]);
        assert_eq!(entries().len(), 3);
    }

    /// The other sectors' shapes, as their scripts hold them.
    #[test]
    fn the_table_holds_the_other_sectors() {
        let se = &sectors()[index("se")];
        assert_eq!((se.minutes, se.extend, se.floors.len()), (30, 10, 4));
        assert_eq!(se.cards, [crate::limbus::BLACK_CARD]);
        assert_eq!(
            (se.mobs.len(), se.crates.len(), se.spots.len()),
            (36, 10, 6)
        );
        assert_eq!(
            se.crates.iter().filter(|c| c.start == Start::Spot).count(),
            3
        );
        let ne = &sectors()[index("ne")];
        assert_eq!((ne.minutes, ne.extend, ne.floors.len()), (30, 5, 5));
        assert_eq!((ne.mobs.len(), ne.crates.len()), (51, 21));
        // Floor 3's sweeper and cleaners stand once floor 2's gate opens.
        assert_eq!(ne.late, 0b1110_0000);
        assert!(ne
            .mobs
            .iter()
            .filter(|m| m.floor == 3)
            .all(|m| !ne.stands_from_entry(m.group)));
        let tn = &sectors()[index("tn")];
        assert_eq!(
            (tn.zone, tn.minutes, tn.extend),
            (crate::limbus::TEMENOS, 30, 15)
        );
        assert_eq!(tn.cards, [crate::limbus::WHITE_CARD]);
        assert_eq!(
            (tn.floors.len(), tn.mobs.len(), tn.crates.len()),
            (7, 48, 19)
        );
        assert_eq!(tn.links.len(), 6);
        let ca = &sectors()[index("ca")];
        assert_eq!(
            ca.cards,
            [crate::limbus::RED_CARD, crate::limbus::BLACK_CARD]
        );
        assert_eq!(ca.chips, [1909, 1910, 1987, 1988]);
        assert_eq!((ca.floors.len(), ca.mobs.len()), (1, 1));
        assert_eq!(ca.card_label(), "Red Card or Black Card");
    }

    /// The run: random falls open the gates, boss falls show their crates,
    /// crates open once, a time crate extends, the loot crate wins.
    #[test]
    fn a_run_opens_its_gates_and_crates() {
        let s = &sectors()[nw()];
        let mut run = Run::open(nw(), 7).unwrap();
        assert_eq!(run.remaining(), 30 * 60 * 60);
        // The time and recovery crates stand from the entry; the item and
        // loot crates do not.
        for c in &s.crates {
            assert_eq!(
                run.crate_shown(c.id),
                matches!(c.kind, CrateKind::Time | CrateKind::Recover),
                "{:#010x}",
                c.id
            );
        }
        let item1 = 0x0102_6046;
        assert_eq!(run.open_crate(item1), Opened::Sealed);
        // Pluto's fall shows floor 1's item crate where Pluto fell.
        let fall = run.defeat(0x0102_6049);
        assert!(fall.events.is_empty());
        assert_eq!(fall.shown, [(item1, Place::Fallen)]);
        assert!(run.crate_shown(item1));
        assert!(matches!(run.open_crate(item1), Opened::Item(g) if g.len() == 4));
        assert_eq!(run.open_crate(item1), Opened::Empty);
        // A Bardha other than the drawn one opens nothing; the drawn one
        // opens floor 1's gate.
        let drawn = run.drawn(2).unwrap();
        assert_eq!(s.mobs[s.mob_index(drawn).unwrap()].name, "Bardha");
        for m in s.mobs.iter().filter(|m| m.group == 2 && m.id != drawn) {
            assert_eq!(run.defeat(m.id), Fall::default());
        }
        assert!(!run.gate_open(1));
        assert_eq!(run.defeat(drawn).events, vec![Event::Gate(1, 30)]);
        assert!(run.gate_open(1));
        // A defeated monster no longer stands and counts once.
        assert!(!run.up(drawn) && run.defeat(drawn) == Fall::default());
        // The gate's box carries the character to floor 2.
        let (_, g) = s.gate(1).unwrap();
        assert_eq!(run.at_gate(g + Vec3::new(3., 0., -3.)), Some(2));
        assert_eq!(run.at_gate(g + Vec3::new(4., 0., 0.)), None);
        run.arrive(2);
        assert_eq!(run.at_gate(g), None);
        // A time crate adds five minutes, once.
        let time = s.crates.iter().find(|c| c.kind == CrateKind::Time).unwrap();
        let before = run.remaining();
        assert_eq!(run.open_crate(time.id), Opened::Time(5));
        assert_eq!(run.remaining(), before + 5 * 60 * 60);
        assert_eq!(run.open_crate(time.id), Opened::Empty);
        // Kaiser Behemoth's fall shows the loot crate at its place; opening
        // it wins, and the way out follows five seconds later at the win
        // exit.
        let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
        assert_eq!(run.open_crate(loot.id), Opened::Sealed);
        assert_eq!(
            run.defeat(0x0102_6079).shown,
            [(loot.id, Place::At(loot.at))]
        );
        assert!(matches!(run.open_crate(loot.id), Opened::Loot(g) if g.len() == 5));
        assert_eq!(run.phase, Phase::Won);
        assert!(!run.up(0x0102_607a));
        for _ in 0..EXIT_DELAY - 1 {
            assert_eq!(run.tick(), None);
            assert!(!run.out_due());
        }
        run.tick();
        assert!(run.out_due());
        assert_eq!(run.exit(), engine(s.win));
    }

    /// SE Apollyon's count rules: the second, fourth and eighth falls of a
    /// floor's troop show its time, recovery and item crates; floor 3's go
    /// to three distinct drawn spots.
    #[test]
    fn counts_show_crates_and_spots_are_drawn() {
        let i = index("se");
        let s = &sectors()[i];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let run = Run::open(i, seed).unwrap();
            let places: Vec<[f32; 3]> = s
                .crates
                .iter()
                .filter(|c| c.start == Start::Spot)
                .map(|c| run.crate_place(c.id).unwrap())
                .collect();
            assert_eq!(places.len(), 3);
            for p in &places {
                assert!(s.spots.contains(p));
                seen.insert(p[0].to_bits());
            }
            assert!(places[0] != places[1] && places[1] != places[2] && places[0] != places[2]);
        }
        assert!(seen.len() > 3, "{seen:?}");
        let mut run = Run::open(i, 3).unwrap();
        assert!(s.crates.iter().all(|c| !run.crate_shown(c.id)));
        let amoebas: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 2)
            .map(|m| m.id)
            .collect();
        let mut shown = Vec::new();
        for (n, id) in amoebas.iter().enumerate() {
            let fall = run.defeat(*id);
            for (c, place) in fall.shown {
                assert_eq!(place, Place::Fallen);
                shown.push((n + 1, s.crates[s.crate_index(c).unwrap()].kind));
            }
        }
        assert_eq!(
            shown,
            [
                (2, CrateKind::Time),
                (4, CrateKind::Recover),
                (8, CrateKind::Item)
            ]
        );
        // Ghost Clot's fall opens the first gate.
        assert_eq!(run.defeat(0x0102_6080).events, [Event::Gate(1, 30)]);
        // Floor 3's crates show at their drawn spots.
        let inhumers: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 6)
            .map(|m| m.id)
            .collect();
        assert!(run.defeat(inhumers[0]).shown.is_empty());
        let fall = run.defeat(inhumers[1]);
        let (c, place) = fall.shown[0];
        assert_eq!(place, Place::At(run.crate_place(c).unwrap()));
        assert!(s.spots.contains(&run.crate_place(c).unwrap()));
    }

    /// NE Apollyon: floor 1's draws are distinct bosses; floor 3's groups
    /// stand once floor 2's drawn member falls.
    #[test]
    fn draws_are_distinct_and_late_groups_are_called() {
        let i = index("ne");
        let s = &sectors()[i];
        for seed in 0..64 {
            let run = Run::open(i, seed).unwrap();
            let (a, b) = (run.drawn_at(1, 0).unwrap(), run.drawn_at(1, 1).unwrap());
            assert_ne!(a, b);
            for id in [a, b] {
                assert_eq!(s.mobs[s.mob_index(id).unwrap()].group, 1);
            }
        }
        let mut run = Run::open(i, 5).unwrap();
        let sweeper = s.mobs.iter().find(|m| m.group == 6).unwrap().id;
        assert!(!run.up(sweeper) && !run.group_called(6));
        // A late monster's fall before its call counts for nothing.
        assert_eq!(run.defeat(sweeper), Fall::default());
        let drawn = run.drawn(5).unwrap();
        let fall = run.defeat(drawn);
        assert!(fall.called);
        assert_eq!(fall.events, [Event::Gate(2, 30)]);
        assert!(run.up(sweeper) && run.group_called(7) && run.group_called(8));
        // The second draw shows floor 1's item crate where it fell.
        let item = run.drawn_at(1, 1).unwrap();
        assert_eq!(run.defeat(item).shown, [(0x0102_60b1, Place::Fallen)]);
    }

    /// Temenos's Northern Tower: a floor's first fall of its vortex group
    /// opens the gate; its crate group's last fall shows three linked
    /// crates, and opening one empties the other two.
    #[test]
    fn linked_crates_open_once() {
        let i = index("tn");
        let s = &sectors()[i];
        let mut run = Run::open(i, 9).unwrap();
        let group = |g: u8| -> Vec<u32> {
            s.mobs
                .iter()
                .filter(|m| m.group == g)
                .map(|m| m.id)
                .collect()
        };
        let dustmen = group(1);
        assert_eq!(run.defeat(dustmen[1]).events, [Event::Gate(1, 30)]);
        assert!(run.defeat(dustmen[0]).events.is_empty());
        let slaughtermen = group(2);
        assert!(run.defeat(slaughtermen[0]).shown.is_empty());
        let shown = run.defeat(slaughtermen[1]).shown;
        assert_eq!(shown.len(), 3);
        let ids: Vec<u32> = shown.iter().map(|(c, _)| *c).collect();
        assert_eq!(run.open_crate(ids[1]), Opened::Time(15));
        assert_eq!(run.open_crate(ids[0]), Opened::Empty);
        assert_eq!(run.open_crate(ids[2]), Opened::Empty);
    }

    /// LandSandBoat's warnings come once each, then the time-out.
    #[test]
    fn the_clock_warns_and_runs_out() {
        let mut run = Run::open(nw(), 1).unwrap();
        let mut warned = Vec::new();
        let mut end = None;
        for _ in 0..30 * 60 * 60 {
            match run.tick() {
                Some(Event::TimeLeft(s)) => warned.push(s),
                Some(e) => end = Some(e),
                None => {}
            }
        }
        assert_eq!(warned, WARNINGS);
        assert_eq!(end, Some(Event::TimedOut(run.sector)));
        assert!(run.out_due());
        assert_eq!(run.exit(), engine(run.definition().lose));
        // A fall loses an open run only.
        let mut run = Run::open(nw(), 1).unwrap();
        assert_eq!(run.fall(), Some(Event::Fell(run.sector)));
        assert_eq!(run.fall(), None);
        assert!(run.out_due());
    }

    /// Every group with a `random` rule draws one of its own members, and
    /// the draw follows the seed.
    #[test]
    fn the_draws_are_members_of_their_groups() {
        let s = &sectors()[nw()];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let run = Run::open(nw(), seed).unwrap();
            for g in [2, 4, 6, 8] {
                let id = run.drawn(g).unwrap();
                assert_eq!(s.mobs[s.mob_index(id).unwrap()].group, g);
                if g == 2 {
                    seen.insert(id);
                }
            }
            assert_eq!(run.drawn(1), None);
        }
        assert!(seen.len() > 3, "{seen:?}");
    }

    #[test]
    fn a_malformed_table_is_refused() {
        let head = "entry\t38\t01026162\tV\t0\t0\t0\t0\nsector\tx\t38\t01026162\t30\t5\t350\tX\n";
        assert!(parse("floor\tx\t1\t0\t0\t0\t-\t0\t0\t0\n").is_err());
        assert!(parse(&format!("{head}sector\tx\t38\t01026162\t30\t5\t350\tX\n")).is_err());
        // A sector whose entry has no entry row, an entry of another zone.
        assert!(parse("sector\tx\t38\t01026162\t30\t5\t350\tX\n").is_err());
        assert!(parse("entry\t38\t01025162\tV\t0\t0\t0\t0\n").is_err());
        assert!(parse(&head.replace("\t350\t", "\t734\t")).is_err());
        assert!(parse(&head.replace("\t350\t", "\t350,734\t")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\tsometimes\tgate\t1\n")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\t0\tgate\t1\n")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\tdeath\tsummon\t1\n")).is_err());
        // A chip the bag does not hold.
        assert!(parse(&format!("{head}chip\tx\t65000\n")).is_err());
        // A sector with no floors is refused by its shape.
        assert!(parse(head).is_err());
        // A one-floor sector: a monster whose fall shows the loot crate.
        let one = format!(
            "{head}exit\tx\twin\t1\t0\t1\nexit\tx\tlose\t2\t0\t2\n\
             floor\tx\t1\t0\t0\t0\t-\t0\t0\t0\n\
             mob\tx\t1\t1\t01026001\tM\t0\t0\t0\tspawn\t1\t1\t1\tnm\t0\n\
             crate\tx\t01026002\tloot\t0\t0\t0\thidden\n\
             loot\tx\t01026002\t1\t1\t1875\t50\n\
             group\tx\t1\tdeath\tcrate\t01026002\n"
        );
        assert!(parse(&one).is_ok());
        // A late group nothing calls, a count past its group, a draw past
        // its members, a link of no crate.
        assert!(parse(&format!("{one}late\tx\t1\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\t2\tcrate\t01026002\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\trandom2\tcrate\t01026002\n")).is_err());
        assert!(parse(&format!("{one}link\tx\t01026002\t01026003\n")).is_err());
        // A spot crate with no spots.
        let spot = one.replace("0\thidden", "0\tspot");
        assert!(parse(&spot).is_err());
        assert!(parse(&format!("{spot}spot\tx\t1\t0\t1\n")).is_ok());
    }
}
