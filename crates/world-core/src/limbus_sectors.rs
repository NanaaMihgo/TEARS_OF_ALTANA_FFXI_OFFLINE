//! Limbus's sectors: NW Apollyon, entered at Apollyon's inner Swirling
//! Vortex with the Cosmo-Cleanse and the Red Card.
//!
//! The data is LandSandBoat's (`content/lsb/limbus-sectors.tsv`,
//! GPL-3.0-or-later data): its legacy Limbus battlefield scripts (kept
//! under `documentation/limbus/`, live until 2025 and read here at the
//! 2024 commit whose ids are the owned client's), the sector's spawn rows,
//! crates and portals. They were read as a behaviour reference; no code is
//! copied. The rules, as LandSandBoat's `Limbus` battlefield and
//! `nw_apollyon.lua` run them:
//!
//! - **Entry.** The sector's entry vortex offers it while the Cosmo-Cleanse
//!   and the sector's card are held; both are spent as the character goes
//!   in (`requiredKeyItems`, removed on entry). The time limit is the
//!   sector's (30 minutes for NW Apollyon), with LandSandBoat's warnings at
//!   10 and 5 minutes, 1 minute, 30 and 10 seconds; at its end the sector
//!   is lost and the character put out at the sector's loss exit.
//! - **Monsters.** Every group's monsters stand from the entry (a
//!   battlefield's groups spawn with it), as quest monsters
//!   (`crate::quest_spawns`, caller [`crate::quest_spawns::Caller::Limbus`]),
//!   at the top of LandSandBoat's levels bound to 75 as every called
//!   monster; a NOTORIOUS pool takes the notorious profile.
//! - **Gates.** A group's rules say what a fall does: `random` (the fall of
//!   the one member drawn as the sector opens, LandSandBoat's
//!   `randomDeath`) opens a floor's gate; `death` (each fall of the group)
//!   shows a crate; `all` (the group's last fall). With a floor's gate
//!   open, walking into its 7 by 7 trigger box carries the character to the
//!   next floor (LandSandBoat's trigger areas and teleport events).
//! - **Crates.** The time crates and recovery crates stand from the entry
//!   (`onBattlefieldInitialize` shows them); an item crate shows when its
//!   boss falls and the loot crate when the last boss falls. Opening a time
//!   crate adds the sector's extension (5 minutes), a recovery crate restores
//!   HP and MP (its `wz_recover_all`), an item crate rolls its loot (each
//!   group its number of times, one row by weight), the loot crate rolls its
//!   loot and wins the sector; 5 seconds later (`delayToExit`) the character
//!   is put out at the win exit. Each crate opens once.
//! - **Drops.** Each monster may drop an Ancient Beastcoin at its group's
//!   drop-list rate.
//!
//! ENGINE-AUTHORED:
//! - Where the entry and each floor teleport put a character is the client's
//!   event; here it is the floor's far end from its gate (a teleport pad of
//!   the owned floor), searched for a standable spot near it.
//! - A monster LandSandBoat walks along a path stands at the path's first
//!   point (the engine has no patrol paths). The bosses' empowerment
//!   (attack and accuracy until their group falls), the groups' resistance
//!   mods and mob mods are not carried.
//! - The crates are always-present session objects of the area (the engine
//!   does not hide or move an area's objects during play): a crate not
//!   shown yet is sealed, an opened one empty; an item crate stands at its
//!   own place (LandSandBoat moves it to its boss's), beside the floor's
//!   gate.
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

/// When a group's rule fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Each fall of the group's monsters.
    Death,
    /// The fall of the member drawn as the sector opens.
    Random,
    /// The group's last fall.
    All,
}

/// What a rule does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open floor `n`'s gate.
    Gate(u8),
    /// Show crate (owned id).
    Crate(u32),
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
    /// Server frame.
    pub at: [f32; 3],
    /// Shown from the entry.
    pub shown: bool,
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
    /// The owned entry vortex that offers it.
    pub entry: u32,
    pub minutes: u16,
    /// Minutes a time crate adds.
    pub extend: u16,
    /// The card key item asked and spent (with the Cosmo-Cleanse).
    pub card: u16,
    /// Where a win and a loss put the character out (server frame).
    pub win: [f32; 3],
    pub lose: [f32; 3],
    pub floors: Vec<Floor>,
    pub mobs: Vec<Mob>,
    pub rules: Vec<Rule>,
    pub crates: Vec<Crate>,
    /// Each item or loot crate's loot groups.
    pub loot: Vec<(u32, Vec<LootGroup>)>,
}

/// An entry vortex: where it stands.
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
    /// Whether a place (engine frame) lies in the sector's footprint: within
    /// [`FOOTPRINT_MARGIN`] of the box round its floors, monsters, crates
    /// and gates.
    pub fn holds(&self, at: Vec3) -> bool {
        let places = self
            .floors
            .iter()
            .map(|f| f.arrive)
            .chain(self.floors.iter().filter_map(|f| f.gate.map(|g| g.1)))
            .chain(self.mobs.iter().map(|m| m.at))
            .chain(self.crates.iter().map(|c| c.at))
            .map(|p| Vec2::new(p[0], p[2]));
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in places {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let p = Vec2::new(at.x, at.z);
        p.cmpge(lo - FOOTPRINT_MARGIN).all() && p.cmple(hi + FOOTPRINT_MARGIN).all()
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
            let ["sector", key, zone, entry, minutes, extend, card, name] = f[..] else {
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
            let card = short(card)?;
            if ![
                crate::limbus::WHITE_CARD,
                crate::limbus::RED_CARD,
                crate::limbus::BLACK_CARD,
            ]
            .contains(&card)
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
                card,
                win: [0.; 3],
                lose: [0.; 3],
                floors: Vec::new(),
                mobs: Vec::new(),
                rules: Vec::new(),
                crates: Vec::new(),
                loot: Vec::new(),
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
                    "random" => Trigger::Random,
                    "all" => Trigger::All,
                    _ => return Err(bad("trigger")),
                };
                let action = match action {
                    "gate" => Action::Gate(small(arg)?),
                    "crate" => Action::Crate(hex(arg)?),
                    _ => return Err(bad("action")),
                };
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.rules.push(Rule { group, on, action });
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
                let shown = match start {
                    "shown" => true,
                    "hidden" => false,
                    _ => return Err(bad("crate start")),
                };
                if !in_zone(id) {
                    return Err(bad("crate of another zone"));
                }
                s.crates.push(Crate {
                    id,
                    kind,
                    at: point(x, y, z)?,
                    shown,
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

/// A sector's shape: every floor but the last has a gate a `random` rule
/// opens, every crate a rule shows is a hidden item or loot crate with
/// loot, one loot crate, the bounds of the run's bit sets.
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
                .any(|r| r.on == Trigger::Random && r.action == Action::Gate(i as u8 + 1))
        {
            return Err(bad("a gate no rule opens"));
        }
    }
    for m in &s.mobs {
        if m.floor == 0 || usize::from(m.floor) > floors || m.group == 0 {
            return Err(bad("mob floor or group"));
        }
    }
    for r in &s.rules {
        if !s.mobs.iter().any(|m| m.group == r.group) {
            return Err(bad("a rule of no group"));
        }
        match r.action {
            Action::Gate(n) if n == 0 || usize::from(n) >= floors => return Err(bad("gate rule")),
            Action::Crate(id) => {
                let c = s
                    .crates
                    .iter()
                    .find(|c| c.id == id)
                    .ok_or_else(|| bad("a rule's crate"))?;
                if c.shown || !matches!(c.kind, CrateKind::Item | CrateKind::Loot) {
                    return Err(bad("a rule shows a shown or plain crate"));
                }
            }
            _ => {}
        }
    }
    for c in &s.crates {
        let has_loot = !s.loot_of(c.id).is_empty();
        if has_loot != matches!(c.kind, CrateKind::Item | CrateKind::Loot) {
            return Err(bad("crate loot"));
        }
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

/// The entry vortexes, in table order (the index of
/// `warp_network::Role::LimbusEntry`).
pub fn entries() -> &'static [Entry] {
    &table().entries
}

/// Whether warp action `index` enters a sector (`ENTER + sector index`).
pub fn action(index: u8) -> bool {
    index >= ENTER && sector(usize::from(index - ENTER)).is_some()
}

/// The sectors entry vortex `id` of `zone` offers (indices).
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
    /// Sector `index` entered (its card and the Cosmo-Cleanse spent).
    Entered(u8),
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
            Self::Entered(i) => {
                let s = sector(usize::from(i));
                format!(
                    "The {} and the Cosmo-Cleanse are spent. You enter {}: {} minutes.",
                    s.map_or("card".into(), |s| crate::quest_log::key_item_name(s.card)),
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
    /// Opened before.
    Empty,
    /// The time limit grew by this many minutes.
    Time(u16),
    Recover,
    /// An item crate's loot groups.
    Item(&'static [LootGroup]),
    /// The loot crate's groups; the sector is won.
    Loot(&'static [LootGroup]),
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
    /// Each group's drawn member (index + 1 into the sector's monsters; 0
    /// none): the one whose fall fires its `random` rules.
    drawn: [u8; MAX_GROUPS],
    /// The last warning given (seconds), so each is given once.
    warned: u32,
    /// Ticks from a win to the way out.
    exit_in: u32,
    /// The monsters' last call up failed (a spot that bears no body): not
    /// tried again this run.
    pub stranded: bool,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Run {
    /// Sector `index` opened, its random members drawn from `seed`.
    pub fn open(index: usize, seed: u64) -> Option<Self> {
        let s = sector(index)?;
        let mut drawn = [0u8; MAX_GROUPS];
        for r in s.rules.iter().filter(|r| r.on == Trigger::Random) {
            let slot = usize::from(r.group) - 1;
            if drawn[slot] != 0 {
                continue;
            }
            let members: Vec<usize> = (0..s.mobs.len())
                .filter(|m| s.mobs[*m].group == r.group)
                .collect();
            let pick = members[(mix(seed ^ u64::from(r.group)) % members.len() as u64) as usize];
            drawn[slot] = pick as u8 + 1;
        }
        let shown = s
            .crates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.shown)
            .fold(0u64, |b, (i, _)| b | 1 << i);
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
    /// Whether monster `id` stands: one of this sector's, not defeated, while
    /// the run is open.
    pub fn up(&self, id: u32) -> bool {
        self.open_run()
            && self
                .definition()
                .mob_index(id)
                .is_some_and(|i| self.defeated & (1 << i) == 0)
    }
    pub fn is_defeated(&self, id: u32) -> bool {
        self.definition()
            .mob_index(id)
            .is_some_and(|i| self.defeated & (1 << i) != 0)
    }
    /// The member drawn for group `group`'s `random` rules.
    pub fn drawn(&self, group: u8) -> Option<u32> {
        let i = *self.drawn.get(usize::from(group).checked_sub(1)?)?;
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
    /// Ticks left.
    pub fn remaining(&self) -> u32 {
        self.remaining
    }
    /// Whole minutes left (rounded up, as the log says them).
    pub fn minutes_left(&self) -> u32 {
        self.remaining.div_ceil(60 * SECOND)
    }
    /// Monster `id` defeated: its group's rules fire; the events to log.
    /// Nothing for a monster not standing.
    pub fn defeat(&mut self, id: u32) -> Vec<Event> {
        if !self.up(id) {
            return Vec::new();
        }
        let s = self.definition();
        let i = s.mob_index(id).unwrap();
        self.defeated |= 1 << i;
        let group = s.mobs[i].group;
        let last = s
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group == group)
            .all(|(j, _)| self.defeated & (1 << j) != 0);
        let drawn = self.drawn(group) == Some(id);
        let mut out = Vec::new();
        for r in s.rules.iter().filter(|r| r.group == group) {
            let fires = match r.on {
                Trigger::Death => true,
                Trigger::Random => drawn,
                Trigger::All => last,
            };
            if !fires {
                continue;
            }
            match r.action {
                Action::Gate(n) if !self.gate_open(n) => {
                    self.gates |= 1 << (n - 1);
                    out.push(Event::Gate(n, self.minutes_left()));
                }
                Action::Crate(c) => {
                    if let Some(k) = s.crate_index(c) {
                        self.shown |= 1 << k;
                    }
                }
                _ => {}
            }
        }
        out
    }
    /// Open crate `id` (once). A time crate's minutes are added here; the
    /// authority pays the rest.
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

    fn nw() -> usize {
        sectors().iter().position(|s| s.key == "nw").unwrap()
    }

    #[test]
    fn the_table_holds_nw_apollyon() {
        validate().unwrap();
        let s = &sectors()[nw()];
        assert_eq!((s.zone, s.entry), (crate::limbus::APOLLYON, 0x0102_6162));
        assert_eq!((s.minutes, s.extend), (30, 5));
        assert_eq!(s.card, crate::limbus::RED_CARD);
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
        assert_eq!(spawns.len(), 34);
        assert!(spawns
            .iter()
            .all(|sp| sp.caller == crate::quest_spawns::Caller::Limbus));
        for m in &s.mobs {
            let q = crate::quest_spawns::spawn(m.id).expect("a quest spawn");
            assert_eq!(q.name, m.name);
            assert!(q.level() <= 75);
        }
        // Each crate is an object of Apollyon and of no other zone.
        for c in &s.crates {
            assert!(actor(crate::limbus::APOLLYON, c.id));
            assert!(!actor(crate::limbus::TEMENOS, c.id));
        }
        let e = &entries()[0];
        assert_eq!(entries().len(), 1);
        assert_eq!(
            (e.zone, e.id, e.name.as_str()),
            (s.zone, s.entry, "Swirling Vortex")
        );
        assert_eq!(at_entry(crate::limbus::APOLLYON, 0x0102_6162).count(), 1);
        // The exits and arrivals lie in the sector's footprint or out of it.
        assert!(!s.holds(engine(s.win)) && !s.holds(engine(s.lose)));
        for f in 1..=5 {
            assert!(s.holds(s.arrival(f).unwrap()));
        }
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
        // Pluto's fall shows floor 1's item crate.
        assert!(run.defeat(0x0102_6049).is_empty());
        assert!(run.crate_shown(item1));
        assert!(matches!(run.open_crate(item1), Opened::Item(g) if g.len() == 4));
        assert_eq!(run.open_crate(item1), Opened::Empty);
        // A Bardha other than the drawn one opens nothing; the drawn one
        // opens floor 1's gate.
        let drawn = run.drawn(2).unwrap();
        assert_eq!(s.mobs[s.mob_index(drawn).unwrap()].name, "Bardha");
        for m in s.mobs.iter().filter(|m| m.group == 2 && m.id != drawn) {
            assert!(run.defeat(m.id).is_empty());
        }
        assert!(!run.gate_open(1));
        assert_eq!(run.defeat(drawn), vec![Event::Gate(1, 30)]);
        assert!(run.gate_open(1));
        // A defeated monster no longer stands and counts once.
        assert!(!run.up(drawn) && run.defeat(drawn).is_empty());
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
        // Kaiser Behemoth's fall shows the loot crate; opening it wins, and
        // the way out follows five seconds later at the win exit.
        let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
        assert_eq!(run.open_crate(loot.id), Opened::Sealed);
        run.defeat(0x0102_6079);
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
        assert!(parse(&format!("{head}group\tx\t1\tsometimes\tgate\t1\n")).is_err());
        // A sector with no floors is refused by its shape.
        assert!(parse(head).is_err());
    }
}
