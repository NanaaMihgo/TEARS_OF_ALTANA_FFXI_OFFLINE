//! Nyzul Isle Investigation: Assault mission 51, a climb of up to a hundred
//! generated floors under Alzadaal, paid in tokens.
//!
//! LandSandBoat ships it switched off and builds every floor by script
//! (`globals/nyzul.lua`, `globals/nyzul/floor_generation.lua` and
//! `pathos.lua`, the Nyzul Isle instance, rune, lamp and Sorrowful Sage
//! scripts), read here as a behaviour reference; no code is copied. Its
//! tables (the layouts, spots, starting floors, monster ranges and Vigil
//! weapons) are data (`content/lsb/nyzul.tsv`, GPL-3.0-or-later), with
//! BG-Wiki facts named in the table's header. The rules:
//!
//! - **Orders.** The Sorrowful Sage in Whitegate (owned event 278; 284 to a
//!   character of no rank) gives the Nyzul Isle Assault Orders and map for
//!   the Imperial Army ID tag (answer `1 | 51 << 4`): mission 51 is taken in
//!   the Assault record (`crate::assault::Record`), so Rytaal settles it.
//! - **Entry.** The Alzadaal Undersea Ruins' Runic Seal carries a holder of
//!   the orders, of main level [`Rules::level`] or more, to the entry room;
//!   the orders are spent (LandSandBoat's `afterInstanceRegister`) and the
//!   character leads (the armband holder's +10 %). The clock runs from here.
//! - **The disc and the floor.** The entry room's Rune of Transfer issues
//!   the Runic Disc (a quest-log key item) to a new user; with it, its menu
//!   (owned event 94) offers the starting floors the disc has reached (floor
//!   `5 n + 1` once the disc records floor `5 n` or more) for their tokens.
//! - **Floors.** Each floor is drawn by [`generate`] from the run's seed and
//!   the floor's number: every twentieth a boss floor (an Archaic Rampart
//!   and a boss of its band; its fall meets the objective); else a free
//!   floor at 1 in 30 once a run, or one of the five objectives other than
//!   the last floor's, a layout, the Archaic Gears and their rule at 5 in
//!   30, the Ramparts, Dahak, up to two notorious monsters of the floor's
//!   band and parity, and 6 to 12 of one family, each on a distinct spot of
//!   the layout.
//! - **Objectives.** Eliminate the enemy leader, the specified enemies
//!   (all of a group), the specified enemy (the first of the family drawn),
//!   all enemies (the gears excepted), activate all lamps (one to register;
//!   three at once; three to five in order), or nothing (a free floor's is
//!   met 9 s after the arrival). The objective met, the Rune of Transfer at
//!   the layout's spot leads up a floor (100 leads to 1) or out.
//! - **Gears.** Avoid discovery: a gear that notices the character takes a
//!   penalty; do not destroy: a gear's fall takes one. The floor's penalty
//!   is time (1 minute), tokens (117) or pathos.
//! - **Tokens.** Each cleared floor adds 200 and 10 more for every five
//!   floors climbed before it ([`floor_tokens`]); leaving at a Rune of
//!   Transfer pays them, less the penalties, +10 % to the leader, and
//!   records the highest floor reached on the disc. Time running out, or
//!   three minutes fallen, ends the run with nothing paid.
//! - **Floor 100.** Its boss's fall gives the Runic Key to a disc holder who
//!   started from a floor the disc had reached.
//!
//! **ENGINE-AUTHORED** (documented in `docs/STATUS.md`): the party is the
//! character alone; the lamps are examined (no lamp event), lit 60 s at a
//! time, and in the ordered rule a wrongly pressed lamp goes out while a
//! rightly pressed one stays lit for the next round; a pathos penalty and
//! the rune's left/right menu's pathos are shown, not applied (no pathos
//! effects); the floor transfer plays no cutscene; the notorious monsters'
//! unappraised items (`crate::side_systems::appraisal`) are handed over as
//! they fall, without the Armoury Crate (the Vending Box and the other
//! crates hand over temporary items: `crate::temporary_items`). The Vigil weapons are kept gear with their weapon numbers
//! (`crate::kept_gear`; the Inferno Claws a saved item).
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/nyzul.tsv");

/// Assault mission 51 and its area (`xi.assault.assaultArea.NYZUL_ISLE`).
pub const MISSION: u8 = 51;
pub const AREA: u8 = 5;
/// The orders and map (`crate::assault`), the Runic Disc and the Runic Key
/// (LandSandBoat key items, quest-log key items here).
pub const ORDERS: u16 = crate::assault::NYZUL_ORDERS;
pub const MAP: u16 = crate::assault::NYZUL_MAP;
pub const DISC: u16 = 879;
pub const KEY: u16 = 880;
/// The highest floor.
pub const FLOORS: u8 = 100;
/// The authority clock's rate.
pub const TICKS_PER_SECOND: u32 = 60;
/// The seconds left at which the time limit warns (as Assault's).
pub const WARNINGS: [u32; 5] = crate::assault::WARNINGS;
/// How long a fallen character may lie before the run fails.
pub const FALLEN_SECONDS: u32 = crate::assault::FALLEN_SECONDS;
/// The Sorrowful Sage's owned events (his menu; no rank).
pub const SAGE_EVENT: u16 = 278;
pub const SAGE_CLOSED: u16 = 284;
/// The entry room rune's floor menu and the Rune of Transfer's menu
/// (owned events of Nyzul Isle).
pub const MENU_EVENT: u16 = 94;
pub const RUNE_EVENT: u16 = 201;
/// The `warp_network::Network::Assault` indices of the way in and out
/// (above every Assault mission's `assault::way`).
pub const WAY_IN: u8 = 240;
pub const WAY_OUT: u8 = 241;

/// LandSandBoat's message texts (`Nyzul_Isle/IDs.lua` comments).
pub mod text {
    pub const COMMENCE: &str =
        "Commencing Nyzul Isle Investigation! Objective: Complete on-site objectives";
    pub const TIME_TO_COMPLETE: &str =
        "You have {n} minutes (Earth time) to complete this mission.";
    pub const MISSION_FAILED: &str = "The mission has failed. Leaving area.";
    pub const MINUTES_LEFT: &str = "Time remaining: {n} minutes (Earth time).";
    pub const SECONDS_LEFT: &str = "Time remaining: {n} seconds (Earth time).";
    pub const FALLEN: &str =
        "All party members have fallen in battle. Mission failure in 3 minutes.";
    pub const OBJECTIVE_COMPLETE: &str =
        "Floor {n} objective complete. Rune of Transfer activated.";
    pub const LAMP_REGISTERED: &str = "Your certification code has been registered.";
    pub const LAMP_ACTIVE: &str = "This lamp has already been activated.";
    pub const LAMP_SAME_TIME: &str =
        "This lamp cannot be activated unless all other lamps are activated at the same time.";
    pub const LAMP_CANNOT: &str = "It appears you cannot activate this lamp for some time...";
    pub const LAMP_ORDER: &str = "Apparently, this lamp must be activated in a specific order...";
    pub const LAMP_NOT_ALL: &str = "Not all lights have been activated...";
    pub const CONFIRMING: &str = "Confirming operation procedure...";
    pub const AVOID_DISCOVERY: &str = "Avoid discovery by archaic gears!";
    pub const DO_NOT_DESTROY: &str = "Do not destroy archaic gears!";
    pub const TIME_LOSS: &str = "Time limit has been reduced by 1 minute.";
    pub const MALFUNCTION: &str = "Security field malfunction.";
    pub const TOKEN_LOSS: &str = "Potential token reward reduced.";
    pub const NEW_USER: &str = "New user confirmed. Issuing Runic Disc.";
    pub const INSUFFICIENT: &str = "Insufficient tokens.";
    pub const OBTAIN_TOKENS: &str = "You obtain {n} tokens!";
    pub const FLOOR_RECORD: &str =
        "Data up to and including Floor {n} has been recorded on your Runic Disc.";
    pub const WELCOME: &str = "Transfer complete. Welcome to Floor {n}.";
    pub const OBTAINED_ORDERS: &str = "Obtained key item: Nyzul Isle Assault Orders.";
    pub const OBTAINED_KEY: &str = "Obtained key item: Runic Key.";
    pub const LOST_ORDERS: &str = "Lost key item: Nyzul Isle Assault Orders.";
    /// ENGINE-AUTHORED lines.
    pub const SEAL: &str = "A runic seal. It responds to Nyzul Isle Assault Orders.";
    pub const LEVEL: &str = "Players who have not reached level {n} cannot undertake this mission.";
    pub const RUNE: &str = "A Rune of Transfer. It awaits the floor's objective.";
    pub const LAMP: &str = "A Runic Lamp.";
    pub const PATHOS: &str = "(Pathos is not applied in this build.)";
}

/// A floor's objective (LandSandBoat's `xi.nyzul.objective`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Objective {
    Leader = 1,
    SpecifiedEnemies = 2,
    Lamps = 3,
    SpecifiedEnemy = 4,
    AllEnemies = 5,
    Free = 6,
}

impl Objective {
    pub const DRAWN: [Self; 5] = [
        Self::Leader,
        Self::SpecifiedEnemies,
        Self::Lamps,
        Self::SpecifiedEnemy,
        Self::AllEnemies,
    ];
    fn from_number(n: u8) -> Option<Self> {
        Self::DRAWN
            .into_iter()
            .chain([Self::Free])
            .find(|o| *o as u8 == n)
    }
    /// Its announcement (the table's line; none for a free floor).
    pub fn line(self) -> Option<&'static str> {
        tables()
            .objectives
            .iter()
            .find(|(n, _)| *n == self as u8)
            .and_then(|(_, l)| *l)
    }
}

/// An Archaic Gear restriction (`xi.nyzul.gearObjective`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearRule {
    AvoidDiscovery,
    DoNotDestroy,
}

/// A gear penalty's kind (`xi.nyzul.penalty`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Penalty {
    Time,
    Tokens,
    Pathos,
}

/// A lamp floor's rule (`xi.nyzul.lampsObjective`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampRule {
    /// One lamp; every party member registers (here, the character).
    Register,
    /// Every lamp lit at once.
    AllAtOnce,
    /// Every lamp in its order.
    Order,
}

/// A monster's part in the floor tables (the table's `kind` and `group`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rampart,
    Dahak,
    /// A boss floor's boss; the last floor of its band (40 or 100).
    Boss(u8),
    Leader,
    /// A specified group (1-7).
    Specified(u8),
    /// A notorious monster of band 1-5 (floors 1-20, 21-40, ...), of even
    /// or odd floors.
    Nm {
        band: u8,
        even: bool,
    },
    /// A family (1-16).
    Family(u8),
    Gear,
}

/// One monster.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    pub id: u32,
    pub name: &'static str,
    pub levels: (u8, u8),
    /// The pool's look model (`asset_cache::monster_models`).
    pub look: u16,
    pub kind: Kind,
}

/// The generation and reward numbers (the table's `rule` rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub minutes: u32,
    pub level: u8,
    /// A free floor: `n` in `d`, met after `seconds`.
    pub free: (u32, u32, u32),
    /// Gears on `n` floors in `d`.
    pub gear: (u32, u32),
    /// A time penalty's seconds, a token penalty's tokens.
    pub penalty: (u32, u32),
    /// Notorious monster tries and their chance in 100.
    pub nm: (u8, u32),
    /// The first and second Rampart's chance in 100.
    pub rampart: (u32, u32),
    pub dahak: u32,
    /// A family's count, at least and at most.
    pub enemies: (u8, u8),
    /// Tokens: base, step, floors per step, the leader's percent.
    pub tokens: (u32, u32, u32, u32),
    /// A lamp's lit seconds and its wait after.
    pub lamp: (u32, u32),
}

/// The whole table.
#[derive(Debug)]
pub struct Tables {
    pub rules: Rules,
    /// Objective number and line.
    pub objectives: Vec<(u8, Option<&'static str>)>,
    pub entry: Point,
    pub exit: Point,
    pub sage: u32,
    pub seal: u32,
    /// The entry room's rune and its place (server frame).
    pub start: (u32, [f32; 3]),
    pub runes: [u32; 2],
    pub lamps: [u32; 5],
    /// The boss floors' Rampart and boss spots (server frame).
    pub boss_spots: ([f32; 3], [f32; 3]),
    /// Job number, item, name.
    pub weapons: Vec<(u8, u16, &'static str)>,
    /// Each layout's arrival and rune (server frame), by layout number.
    pub layouts: Vec<[f32; 3]>,
    /// Each starting floor and its cost, by group 1-20.
    pub costs: Vec<(u8, u32)>,
    /// Each layout's monster spots (server frame).
    pub points: Vec<Vec<[f32; 3]>>,
    /// Each layout's lamp spots (server frame).
    pub lamp_spots: Vec<Vec<[f32; 3]>>,
    pub mobs: Vec<Mob>,
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 16).ok()
}

/// Parse the table (`text` is [`SOURCE`] or a test's).
pub fn parse(text: &'static str) -> Result<Tables, String> {
    let mut rules = std::collections::HashMap::new();
    let mut t = Tables {
        rules: Rules {
            minutes: 0,
            level: 0,
            free: (0, 0, 0),
            gear: (0, 0),
            penalty: (0, 0),
            nm: (0, 0),
            rampart: (0, 0),
            dahak: 0,
            enemies: (0, 0),
            tokens: (0, 0, 0, 0),
            lamp: (0, 0),
        },
        objectives: Vec::new(),
        entry: server_point(0, 0., 0., 0., 0),
        exit: server_point(0, 0., 0., 0., 0),
        sage: 0,
        seal: 0,
        start: (0, [0.; 3]),
        runes: [0; 2],
        lamps: [0; 5],
        boss_spots: ([0.; 3], [0.; 3]),
        weapons: Vec::new(),
        layouts: Vec::new(),
        costs: Vec::new(),
        points: Vec::new(),
        lamp_spots: Vec::new(),
        mobs: Vec::new(),
    };
    let (mut entry, mut exit, mut runes, mut lamps) = (false, false, 0, 0);
    let mut boss = (false, false);
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("Nyzul table line {}", n + 1);
        let f: Vec<&'static str> = line.split('\t').collect();
        let num = |i: usize| -> Result<f32, String> {
            f.get(i)
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let int = |i: usize| -> Result<u32, String> {
            f.get(i).and_then(|s| s.parse::<u32>().ok()).ok_or_else(bad)
        };
        let xyz =
            |i: usize| -> Result<[f32; 3], String> { Ok([num(i)?, num(i + 1)?, num(i + 2)?]) };
        let count = |k: usize| if f.len() == k { Ok(()) } else { Err(bad()) };
        match f[0] {
            "rule" => {
                let values: Vec<u32> = (2..f.len()).map(int).collect::<Result<_, _>>()?;
                if f.len() < 3 || rules.insert(f[1], values).is_some() {
                    return Err(bad());
                }
            }
            "objective" => {
                count(4)?;
                let id = u8::try_from(int(1)?).map_err(|_| bad())?;
                let key = Objective::from_number(id).ok_or_else(bad)?;
                let expected = [
                    "leader",
                    "specified-enemies",
                    "lamps",
                    "specified-enemy",
                    "all-enemies",
                    "free",
                ][usize::from(id - 1)];
                if f[2] != expected || t.objectives.iter().any(|(o, _)| *o == key as u8) {
                    return Err(bad());
                }
                let line = (f[3] != "-").then_some(f[3]);
                if line.is_none() != (key == Objective::Free) {
                    return Err(bad());
                }
                t.objectives.push((id, line));
            }
            "entry" | "exit" => {
                count(6)?;
                let zone = u16::try_from(int(1)?).map_err(|_| bad())?;
                let at = xyz(2)?;
                let rot = u8::try_from(int(5)?).map_err(|_| bad())?;
                let p = server_point(zone, at[0], at[1], at[2], rot);
                let seen = if f[0] == "entry" {
                    t.entry = p;
                    &mut entry
                } else {
                    t.exit = p;
                    &mut exit
                };
                if std::mem::replace(seen, true) {
                    return Err(bad());
                }
            }
            "npc" => {
                let zone = u16::try_from(int(2)?).map_err(|_| bad())?;
                let id = hex(f.get(3).copied().unwrap_or("")).ok_or_else(bad)?;
                if id >> 12 != 0x01000 | u32::from(zone) {
                    return Err(bad());
                }
                let expected = match f[1] {
                    "sage" => (50, "Sorrowful Sage", 5),
                    "seal" => (72, "Runic Seal", 5),
                    "start" => (77, "Rune of Transfer", 8),
                    "rune" => (77, "Rune of Transfer", 5),
                    "lamp" => (77, "Runic Lamp", 5),
                    _ => return Err(bad()),
                };
                if (zone, f.get(4).copied()) != (expected.0, Some(expected.1)) {
                    return Err(bad());
                }
                count(expected.2)?;
                match f[1] {
                    "sage" if t.sage == 0 => t.sage = id,
                    "seal" if t.seal == 0 => t.seal = id,
                    "start" if t.start.0 == 0 => t.start = (id, xyz(5)?),
                    "rune" if runes < 2 => {
                        t.runes[runes] = id;
                        runes += 1;
                    }
                    "lamp" if lamps < 5 => {
                        t.lamps[lamps] = id;
                        lamps += 1;
                    }
                    _ => return Err(bad()),
                }
            }
            "boss" => {
                count(5)?;
                let at = xyz(2)?;
                match f[1] {
                    "rampart" if !boss.0 => {
                        t.boss_spots.0 = at;
                        boss.0 = true;
                    }
                    "boss" if !boss.1 => {
                        t.boss_spots.1 = at;
                        boss.1 = true;
                    }
                    _ => return Err(bad()),
                }
            }
            "weapon" => {
                count(4)?;
                let job = u8::try_from(int(1)?).map_err(|_| bad())?;
                let item = u16::try_from(int(2)?).map_err(|_| bad())?;
                if usize::from(job) != t.weapons.len() + 1 || f[3].is_empty() {
                    return Err(bad());
                }
                t.weapons.push((job, item, f[3]));
            }
            "layout" => {
                count(5)?;
                if int(1)? as usize != t.layouts.len() {
                    return Err(bad());
                }
                t.layouts.push(xyz(2)?);
            }
            "cost" => {
                count(4)?;
                let group = int(1)? as usize;
                let floor = u8::try_from(int(2)?).map_err(|_| bad())?;
                if group != t.costs.len() + 1 || usize::from(floor) != 5 * group - 4 {
                    return Err(bad());
                }
                t.costs.push((floor, int(3)?));
            }
            "point" | "lamp" => {
                count(5)?;
                let layout = int(1)? as usize;
                let at = xyz(2)?;
                let list = if f[0] == "point" {
                    &mut t.points
                } else {
                    &mut t.lamp_spots
                };
                if layout == 0 || layout < list.len() || layout > list.len() + 1 {
                    return Err(bad());
                }
                if layout > list.len() {
                    list.push(Vec::new());
                }
                list[layout - 1].push(at);
            }
            "mob" => {
                count(8)?;
                let id = hex(f[1]).ok_or_else(bad)?;
                let levels = (
                    u8::try_from(int(3)?).map_err(|_| bad())?,
                    u8::try_from(int(4)?).map_err(|_| bad())?,
                );
                let look = u16::try_from(int(5)?).map_err(|_| bad())?;
                let group = u8::try_from(int(7)?).map_err(|_| bad())?;
                let kind = match (f[6], group) {
                    ("rampart", 0) => Kind::Rampart,
                    ("dahak", 0) => Kind::Dahak,
                    ("boss", 40 | 100) => Kind::Boss(group),
                    ("leader", 0) => Kind::Leader,
                    ("specified", 1..=7) => Kind::Specified(group),
                    ("nm-even", 1..=5) => Kind::Nm {
                        band: group,
                        even: true,
                    },
                    ("nm-odd", 1..=5) => Kind::Nm {
                        band: group,
                        even: false,
                    },
                    ("family", 1..=16) => Kind::Family(group),
                    ("gear", 0) => Kind::Gear,
                    _ => return Err(bad()),
                };
                if id >> 12 != 0x0104d
                    || f[2].is_empty()
                    || levels.0 == 0
                    || levels.0 > levels.1
                    || look == 0
                    || t.mobs.iter().any(|m| m.id == id)
                {
                    return Err(bad());
                }
                t.mobs.push(Mob {
                    id,
                    name: f[2],
                    levels,
                    look,
                    kind,
                });
            }
            _ => return Err(bad()),
        }
    }
    let rule = |name: &str, len: usize| -> Result<&Vec<u32>, String> {
        rules
            .get(name)
            .filter(|v| v.len() == len)
            .ok_or_else(|| format!("Nyzul table rule {name}"))
    };
    let r = |name: &str, i: usize, len: usize| rule(name, len).map(|v| v[i]);
    t.rules = Rules {
        minutes: r("minutes", 0, 1)?,
        level: u8::try_from(r("level", 0, 1)?).map_err(|_| "Nyzul level")?,
        free: (r("free", 0, 3)?, r("free", 1, 3)?, r("free", 2, 3)?),
        gear: (r("gear", 0, 2)?, r("gear", 1, 2)?),
        penalty: (r("penalty", 0, 2)?, r("penalty", 1, 2)?),
        nm: (
            u8::try_from(r("nm", 0, 2)?).map_err(|_| "Nyzul nm")?,
            r("nm", 1, 2)?,
        ),
        rampart: (r("rampart", 0, 2)?, r("rampart", 1, 2)?),
        dahak: r("dahak", 0, 1)?,
        enemies: (
            u8::try_from(r("enemies", 0, 2)?).map_err(|_| "Nyzul enemies")?,
            u8::try_from(r("enemies", 1, 2)?).map_err(|_| "Nyzul enemies")?,
        ),
        tokens: (
            r("tokens", 0, 4)?,
            r("tokens", 1, 4)?,
            r("tokens", 2, 4)?,
            r("tokens", 3, 4)?,
        ),
        lamp: (r("lamp", 0, 2)?, r("lamp", 1, 2)?),
    };
    if rules.len() != 11 {
        return Err("Nyzul table rules".into());
    }
    let ru = t.rules;
    let complete = entry
        && exit
        && t.sage != 0
        && t.seal != 0
        && t.start.0 != 0
        && runes == 2
        && lamps == 5
        && boss == (true, true)
        && t.objectives.len() == 6
        && t.weapons.len() == 20
        && t.costs.len() == 20
        && t.layouts.len() >= 2
        && t.points.len() == t.layouts.len() - 1
        && t.lamp_spots.len() == t.layouts.len() - 1
        // A lamp floor needs five spots; a floor its gears and family.
        && t.lamp_spots.iter().all(|l| l.len() >= 5)
        && t.points.iter().all(|p| p.len() >= 16)
        && ru.free.1 > 0
        && ru.gear.1 > 0
        && ru.enemies.0 >= 1
        && ru.enemies.0 <= ru.enemies.1
        && ru.tokens.2 > 0
        && ru.minutes > 0;
    if !complete {
        return Err("Nyzul table incomplete".into());
    }
    // Every range the generator draws from is filled.
    let has = |k: &dyn Fn(Kind) -> bool, n: usize| t.mobs.iter().filter(|m| k(m.kind)).count() >= n;
    let ok = has(&|k| k == Kind::Rampart, 2)
        && has(&|k| k == Kind::Dahak, 1)
        && has(&|k| k == Kind::Leader, 1)
        && has(&|k| k == Kind::Gear, 1)
        && [40, 100].iter().all(|b| has(&|k| k == Kind::Boss(*b), 1))
        && (1..=7).all(|g| has(&|k| k == Kind::Specified(g), 2))
        && (1..=16).all(|g| has(&|k| k == Kind::Family(g), usize::from(ru.enemies.0)))
        && (1..=5).all(|b| {
            [true, false].iter().all(|e| {
                has(
                    &|k| k == Kind::Nm { band: b, even: *e },
                    usize::from(ru.nm.0),
                )
            })
        });
    if !ok {
        return Err("Nyzul table monster ranges".into());
    }
    Ok(t)
}

/// The parsed table.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("Nyzul table"))
}

pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Monster `id`, when it is one of Nyzul's.
pub fn mob(id: u32) -> Option<&'static Mob> {
    tables().mobs.iter().find(|m| m.id == id)
}

/// Whether `id` is one of Nyzul Isle's session objects in `zone`: the
/// entry room's rune, the floors' Runes of Transfer and Runic Lamps.
pub fn marker(zone: u16, id: u32) -> bool {
    let t = tables();
    zone == crate::landscapes::NYZUL_ISLE
        && (id == t.start.0 || t.runes.contains(&id) || t.lamps.contains(&id))
}

/// Server frame to engine frame.
pub fn engine(at: [f32; 3]) -> Vec3 {
    Vec3::new(at[0], -at[1], at[2])
}

/// The Vigil weapon of job number `job` (1 Warrior .. 20 Scholar).
pub fn weapon(job: u8) -> Option<u16> {
    tables().weapons.iter().find(|w| w.0 == job).map(|w| w.1)
}

/// The tokens floor `relative` (a floor climbed past 100 counts on: 101,
/// 102, ...) adds once cleared (`calculateTokens` for a party of one):
/// 200, and 10 more for each five floors before it.
pub fn floor_tokens(relative: u16) -> u32 {
    let (base, step, every, _) = tables().rules.tokens;
    base + step * ((u32::from(relative).max(1) - 1) / every)
}

/// The starting floors open to a disc that records floor `progress`:
/// floor `5 n + 1` once `progress` is `5 n` or more (floor 1 always).
pub fn open_floor(progress: u8, floor: u8) -> bool {
    floor == 1 || floor <= progress.saturating_add(1)
}

/// The floor menu's last parameter (event 94): bits 0 and 1 clear, and bit
/// `n` clear for each starting-floor group `n` (2-21: floor `5 n - 4`)
/// beyond the first the disc reaches; the rest set.
pub fn menu_mask(progress: u8) -> u32 {
    let reached = u32::from(progress / 5);
    let bits = ((1u64 << reached) - 1) << 2;
    0xffff_fffc & !(bits as u32)
}

/// The deterministic dice of a floor (SplitMix64).
#[derive(Clone, Copy, Debug)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number in `lo..=hi`.
    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + (self.next() % u64::from(hi - lo + 1)) as u32
    }
    /// `n` in `d`.
    fn chance(&mut self, n: u32, d: u32) -> bool {
        self.range(1, d) <= n
    }
    /// Take one entry of `list` out.
    fn take<T>(&mut self, list: &mut Vec<T>) -> Option<T> {
        if list.is_empty() {
            return None;
        }
        let i = self.range(0, list.len() as u32 - 1) as usize;
        Some(list.swap_remove(i))
    }
}

/// A monster's part on its floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Its fall meets the objective (the leader, the boss, the specified
    /// enemy).
    Decisive,
    /// Its fall counts toward the floor's count.
    Counted,
    /// An Archaic Gear.
    Gear,
    /// Neither.
    Other,
}

/// One monster on a floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub id: u32,
    /// Its spot (server frame).
    pub at: [f32; 3],
    pub part: Part,
}

/// One lamp on a floor: its spot (server frame) and its order (1-based;
/// 0 outside the ordered rule).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub order: u8,
}

/// A generated floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Floor {
    pub number: u8,
    pub relative: u16,
    /// Its layout (0: the boss floors').
    pub layout: u8,
    pub objective: Objective,
    pub gear: Option<(GearRule, Penalty)>,
    pub mobs: Vec<Placed>,
    /// The falls that meet a counted objective.
    pub eliminate: u8,
    pub lamp_rule: Option<LampRule>,
    pub lamps: Vec<Lamp>,
}

impl Floor {
    /// The arrival and the Rune of Transfer's spot (server frame).
    pub fn rune(&self) -> [f32; 3] {
        tables().layouts[usize::from(self.layout)]
    }
    pub fn boss(&self) -> bool {
        self.number.is_multiple_of(20)
    }
    pub fn holds(&self, id: u32) -> bool {
        self.mobs.iter().any(|m| m.id == id)
    }
    pub fn part(&self, id: u32) -> Option<Part> {
        self.mobs.iter().find(|m| m.id == id).map(|m| m.part)
    }
}

fn of_kind(k: impl Fn(Kind) -> bool) -> Vec<u32> {
    tables()
        .mobs
        .iter()
        .filter(|m| k(m.kind))
        .map(|m| m.id)
        .collect()
}

/// Draw floor `number` (`relative`: the floors climbed count on past 100)
/// of a run from `seed`, after a floor of objective `previous` (none on
/// the first), a free floor drawn already or not.
pub fn generate(
    seed: u64,
    number: u8,
    relative: u16,
    previous: Option<Objective>,
    free_used: bool,
) -> Floor {
    let t = tables();
    let r = t.rules;
    let mut dice = Dice(seed ^ u64::from(relative).wrapping_mul(0xd6e8_feb8_6659_fd93));
    let mut floor = Floor {
        number,
        relative,
        layout: 0,
        objective: Objective::Leader,
        gear: None,
        mobs: Vec::new(),
        eliminate: 0,
        lamp_rule: None,
        lamps: Vec::new(),
    };
    // Every twentieth floor: a Rampart and a boss of its band.
    if number.is_multiple_of(20) {
        let band = if number <= 40 { 40 } else { 100 };
        let mut bosses = of_kind(|k| k == Kind::Boss(band));
        let boss = dice.take(&mut bosses).unwrap_or(0);
        let rampart = of_kind(|k| k == Kind::Rampart)[0];
        floor.mobs.push(Placed {
            id: rampart,
            at: t.boss_spots.0,
            part: Part::Other,
        });
        floor.mobs.push(Placed {
            id: boss,
            at: t.boss_spots.1,
            part: Part::Decisive,
        });
        return floor;
    }
    floor.layout = dice.range(1, t.layouts.len() as u32 - 1) as u8;
    if !free_used && dice.chance(r.free.0, r.free.1) {
        floor.objective = Objective::Free;
        return floor;
    }
    let choices: Vec<Objective> = Objective::DRAWN
        .into_iter()
        .filter(|o| Some(*o) != previous)
        .collect();
    floor.objective = choices[dice.range(0, choices.len() as u32 - 1) as usize];
    if dice.chance(r.gear.0, r.gear.1) {
        let rule = if dice.chance(1, 2) {
            GearRule::AvoidDiscovery
        } else {
            GearRule::DoNotDestroy
        };
        let penalty = [Penalty::Time, Penalty::Tokens, Penalty::Pathos][dice.range(0, 2) as usize];
        floor.gear = Some((rule, penalty));
    }
    let layout = usize::from(floor.layout - 1);
    let mut spots = t.points[layout].clone();
    let all = floor.objective == Objective::AllEnemies;
    let mut place = |dice: &mut Dice, floor: &mut Floor, id: u32, part: Part| -> bool {
        let Some(at) = dice.take(&mut spots) else {
            return false;
        };
        if part == Part::Counted {
            floor.eliminate += 1;
        }
        floor.mobs.push(Placed { id, at, part });
        true
    };
    let counted = if all { Part::Counted } else { Part::Other };
    match floor.objective {
        Objective::Leader => {
            let mut leaders = of_kind(|k| k == Kind::Leader);
            if let Some(id) = dice.take(&mut leaders) {
                place(&mut dice, &mut floor, id, Part::Decisive);
            }
        }
        Objective::SpecifiedEnemies => {
            let group = dice.range(1, 7) as u8;
            let mut members = of_kind(|k| k == Kind::Specified(group));
            let n = dice.range(2, members.len() as u32);
            for _ in 0..n {
                if let Some(id) = dice.take(&mut members) {
                    place(&mut dice, &mut floor, id, Part::Counted);
                }
            }
        }
        Objective::AllEnemies => {
            if dice.chance(r.dahak, 100) {
                place(
                    &mut dice,
                    &mut floor,
                    of_kind(|k| k == Kind::Dahak)[0],
                    Part::Counted,
                );
            }
        }
        Objective::Lamps => {
            let rule = [LampRule::Register, LampRule::AllAtOnce, LampRule::Order]
                [dice.range(0, 2) as usize];
            // A party of one: one lamp to register; three at once
            // (LandSandBoat's 2 + 1 for a party below three); three to
            // five in order.
            let count = match rule {
                LampRule::Register => 1,
                LampRule::AllAtOnce => 3,
                LampRule::Order => dice.range(3, 5) as usize,
            };
            let mut lamp_spots = t.lamp_spots[layout].clone();
            let mut orders: Vec<u8> = (1..=count as u8).collect();
            for _ in 0..count {
                let Some(at) = dice.take(&mut lamp_spots) else {
                    break;
                };
                let order = if rule == LampRule::Order {
                    dice.take(&mut orders).unwrap_or(0)
                } else {
                    0
                };
                floor.lamps.push(Lamp { at, order });
            }
            floor.lamp_rule = Some(rule);
        }
        Objective::SpecifiedEnemy | Objective::Free => {}
    }
    let ramparts = of_kind(|k| k == Kind::Rampart);
    if dice.chance(r.rampart.0, 100) {
        place(&mut dice, &mut floor, ramparts[0], counted);
    }
    if dice.chance(r.rampart.1, 100) {
        place(&mut dice, &mut floor, ramparts[1], counted);
    }
    if floor.gear.is_some() {
        for id in of_kind(|k| k == Kind::Gear) {
            place(&mut dice, &mut floor, id, Part::Gear);
        }
    }
    let nms = (0..r.nm.0).filter(|_| dice.chance(r.nm.1, 100)).count();
    let band = (u32::from(number) / 20 + 1).min(5) as u8;
    let mut pool = of_kind(|k| {
        k == Kind::Nm {
            band,
            even: number.is_multiple_of(2),
        }
    });
    for _ in 0..nms {
        if let Some(id) = dice.take(&mut pool) {
            place(&mut dice, &mut floor, id, counted);
        }
    }
    let family = dice.range(1, 16) as u8;
    let mut kin = of_kind(|k| k == Kind::Family(family));
    let n = dice.range(u32::from(r.enemies.0), u32::from(r.enemies.1));
    let mut specified = floor.objective != Objective::SpecifiedEnemy;
    for _ in 0..n {
        let Some(id) = dice.take(&mut kin) else {
            break;
        };
        let part = if !specified {
            specified = true;
            Part::Decisive
        } else {
            counted
        };
        if !place(&mut dice, &mut floor, id, part) {
            break;
        }
    }
    floor
}

/// The size of [`Record::encode`].
pub const RECORD_SIZE: usize = 20;
const MAGIC: &[u8; 4] = b"NYZ1";

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(b"nyzul-v1:disc-floor-0-100:tokens-u32")
}

/// A character's Nyzul Isle progress kept beside the save
/// (`world_host::nyzul`): the highest floor its Runic Disc records and its
/// tokens. The disc, the key, the orders and the map are key items of the
/// quest log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    progress: u8,
    tokens: u32,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The highest floor the disc records.
    pub fn progress(self) -> u8 {
        self.progress
    }
    pub fn tokens(self) -> u32 {
        self.tokens
    }
    pub fn credit(&mut self, tokens: u32) {
        self.tokens = self.tokens.saturating_add(tokens);
    }
    /// Spend `cost` tokens; `false` without enough.
    pub fn spend(&mut self, cost: u32) -> bool {
        if self.tokens < cost {
            return false;
        }
        self.tokens -= cost;
        true
    }
    /// Leaving a run begun at `start`, its current floor `relative`
    /// cleared: the disc records it (at most 100) when the run began on a
    /// floor the disc had reached and it is higher. The floor recorded, if
    /// any.
    pub fn record(&mut self, start: u8, relative: u16) -> Option<u8> {
        let reached = relative.clamp(1, u16::from(FLOORS)) as u8;
        (u16::from(self.progress) + 1 >= u16::from(start) && self.progress < reached).then(|| {
            self.progress = reached;
            reached
        })
    }
    pub fn validate(self) -> Result<(), String> {
        if self.progress > FLOORS {
            return Err("Invalid Nyzul record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.progress;
        b[14..18].copy_from_slice(&self.tokens.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b.try_into().map_err(|_| "Invalid Nyzul record extent")?;
        if &b[..4] != MAGIC
            || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity()
            || b[13] != 0
            || b[18..] != [0; 2]
        {
            return Err("Invalid Nyzul record rules/header".into());
        }
        let out = Self {
            progress: b[12],
            tokens: u32::from_le_bytes(b[14..18].try_into().unwrap()),
        };
        out.validate()?;
        Ok(out)
    }
}

/// A logged Nyzul Isle event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Orders,
    Entered,
    Disc,
    Insufficient,
    /// Floor `n` reached and its objective.
    Welcome(u8),
    Objective(Objective),
    Gear(GearRule),
    /// A gear penalty of this kind.
    Penalty(Penalty),
    /// Floor `n`'s objective met.
    Complete(u8),
    Remaining(u32),
    Fallen,
    Failed,
    Tokens(u32),
    Recorded(u8),
    Key,
    LampRegistered,
    LampActive,
    LampSameTime,
    LampCannot,
    LampOrder,
    LampNotAll,
    Confirming,
    /// A Vigil weapon dropped (an item the engine carries).
    Vigil(u16),
}

impl Event {
    /// The battle log line.
    pub fn line(self) -> String {
        let n = |s: &str, v: u32| s.replace("{n}", &v.to_string());
        match self {
            Self::Orders => text::OBTAINED_ORDERS.into(),
            Self::Entered => format!(
                "{} {}",
                text::COMMENCE,
                n(text::TIME_TO_COMPLETE, tables().rules.minutes)
            ),
            Self::Disc => text::NEW_USER.into(),
            Self::Insufficient => text::INSUFFICIENT.into(),
            Self::Welcome(f) => n(text::WELCOME, f.into()),
            Self::Objective(o) => o.line().unwrap_or("").into(),
            Self::Gear(GearRule::AvoidDiscovery) => text::AVOID_DISCOVERY.into(),
            Self::Gear(GearRule::DoNotDestroy) => text::DO_NOT_DESTROY.into(),
            Self::Penalty(Penalty::Time) => format!("{} {}", text::MALFUNCTION, text::TIME_LOSS),
            Self::Penalty(Penalty::Tokens) => {
                format!("{} {}", text::MALFUNCTION, text::TOKEN_LOSS)
            }
            Self::Penalty(Penalty::Pathos) => format!("{} {}", text::MALFUNCTION, text::PATHOS),
            Self::Complete(f) => n(text::OBJECTIVE_COMPLETE, f.into()),
            Self::Remaining(s) if s >= 60 => n(text::MINUTES_LEFT, s / 60),
            Self::Remaining(s) => n(text::SECONDS_LEFT, s),
            Self::Fallen => text::FALLEN.into(),
            Self::Failed => text::MISSION_FAILED.into(),
            Self::Tokens(t) => n(text::OBTAIN_TOKENS, t),
            Self::Recorded(f) => n(text::FLOOR_RECORD, f.into()),
            Self::Key => text::OBTAINED_KEY.into(),
            Self::LampRegistered => text::LAMP_REGISTERED.into(),
            Self::LampActive => text::LAMP_ACTIVE.into(),
            Self::LampSameTime => text::LAMP_SAME_TIME.into(),
            Self::LampCannot => text::LAMP_CANNOT.into(),
            Self::LampOrder => text::LAMP_ORDER.into(),
            Self::LampNotAll => text::LAMP_NOT_ALL.into(),
            Self::Confirming => text::CONFIRMING.into(),
            Self::Vigil(_) => "A Vigil weapon drops.".into(),
        }
    }
}

/// A lamp's state on the floor under way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LampState {
    /// Lit until this tick (all at once), or lit for good.
    lit_until: u32,
    /// Not to be lit again before this tick.
    wait_until: u32,
    /// Its press in the ordered rule's round.
    press: u8,
    /// Pressed rightly: stays lit.
    locked: bool,
}

/// A run under way (session state, never saved).
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    seed: u64,
    /// The starting floor (0 in the entry room, before the menu).
    pub start: u8,
    /// The floor under way, drawn.
    pub floor: Option<Floor>,
    previous: Option<Objective>,
    free_used: bool,
    defeated: Vec<u32>,
    /// The floor's objective met: its Rune of Transfer leads on.
    pub done: bool,
    /// Floors cleared this run.
    pub cleared: u16,
    potential: u32,
    penalties: u32,
    /// Ticks spent, the time limit (ticks), ticks fallen, last warning.
    spent: u32,
    limit: u32,
    fallen: u32,
    warned: u32,
    /// The tick the character reached the floor.
    arrived: u32,
    lamps: [LampState; 5],
    /// The gears that found the character on this floor.
    found: Vec<u32>,
    pub failed: bool,
    /// The floor changed: its monsters are to be replaced.
    pub moved: bool,
    /// A call of the floor's monsters failed (a spot that bears no body):
    /// not tried again on this floor.
    pub stranded: bool,
    /// The character leads (entered with the orders).
    pub leader: bool,
}

impl Run {
    /// A run begun in the entry room (the clock running).
    pub fn open(seed: u64) -> Self {
        Self {
            seed,
            start: 0,
            floor: None,
            previous: None,
            free_used: false,
            defeated: Vec::new(),
            done: false,
            cleared: 0,
            potential: 0,
            penalties: 0,
            spent: 0,
            limit: tables().rules.minutes * 60 * TICKS_PER_SECOND,
            fallen: 0,
            warned: 0,
            arrived: 0,
            lamps: [LampState::default(); 5],
            found: Vec::new(),
            failed: false,
            moved: false,
            stranded: false,
            leader: true,
        }
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    /// The floor's relative number (past 100: 101, ...).
    pub fn relative(&self) -> u16 {
        self.floor.as_ref().map_or(0, |f| f.relative)
    }
    fn arrive(&mut self, number: u8, relative: u16) -> Vec<Event> {
        let floor = generate(self.seed, number, relative, self.previous, self.free_used);
        // After a free floor any objective may follow.
        if floor.objective == Objective::Free {
            self.free_used = true;
        }
        self.previous = (floor.objective != Objective::Free).then_some(floor.objective);
        let mut out = vec![Event::Welcome(number)];
        if floor.objective != Objective::Free {
            out.push(Event::Objective(floor.objective));
        }
        if let Some((rule, _)) = floor.gear {
            out.push(Event::Gear(rule));
        }
        self.floor = Some(floor);
        self.defeated.clear();
        self.found.clear();
        self.lamps = [LampState::default(); 5];
        self.done = false;
        self.arrived = self.spent;
        self.moved = true;
        self.stranded = false;
        out
    }
    /// The starting floor chosen at the entry room's rune.
    pub fn begin(&mut self, start: u8) -> Vec<Event> {
        self.start = start;
        self.arrive(start, u16::from(start))
    }
    /// Up a floor through the Rune of Transfer (100 leads to 1).
    pub fn advance(&mut self) -> Vec<Event> {
        let Some(f) = self.floor.as_ref() else {
            return Vec::new();
        };
        if !self.done || self.failed {
            return Vec::new();
        }
        let next = if f.number >= FLOORS { 1 } else { f.number + 1 };
        let relative = f.relative + 1;
        self.arrive(next, relative)
    }
    /// Whether monster `id` stands: one of the floor's, not fallen, while
    /// the run lasts.
    pub fn up(&self, id: u32) -> bool {
        !self.failed
            && self.floor.as_ref().is_some_and(|f| f.holds(id))
            && !self.defeated.contains(&id)
    }
    fn meet(&mut self) -> Vec<Event> {
        if self.done {
            return Vec::new();
        }
        self.done = true;
        self.cleared += 1;
        self.potential = self.potential.saturating_add(floor_tokens(self.relative()));
        let number = self.floor.as_ref().map_or(0, |f| f.number);
        vec![Event::Complete(number)]
    }
    fn penalty(&mut self) -> Vec<Event> {
        let Some((_, p)) = self.floor.as_ref().and_then(|f| f.gear) else {
            return Vec::new();
        };
        match p {
            Penalty::Time => {
                let cut = tables().rules.penalty.0 * TICKS_PER_SECOND;
                self.limit = self.limit.saturating_sub(cut);
            }
            Penalty::Tokens => self.penalties += 1,
            Penalty::Pathos => {}
        }
        vec![Event::Penalty(p)]
    }
    /// Monster `id` fell: `None` when it was not standing.
    pub fn defeat(&mut self, id: u32) -> Option<Vec<Event>> {
        if !self.up(id) {
            return None;
        }
        self.defeated.push(id);
        let f = self.floor.as_ref()?;
        let part = f.part(id)?;
        let mut out = Vec::new();
        if part == Part::Gear && f.gear.is_some_and(|(r, _)| r == GearRule::DoNotDestroy) {
            out.extend(self.penalty());
        }
        let f = self.floor.as_ref()?;
        let counted = f
            .mobs
            .iter()
            .filter(|m| m.part == Part::Counted && self.defeated.contains(&m.id))
            .count();
        let met = match f.objective {
            Objective::Leader | Objective::SpecifiedEnemy => part == Part::Decisive,
            Objective::SpecifiedEnemies | Objective::AllEnemies => {
                part == Part::Counted && counted >= usize::from(f.eliminate)
            }
            Objective::Lamps | Objective::Free => false,
        };
        if met {
            out.extend(self.meet());
        }
        Some(out)
    }
    /// A gear of the floor noticed the character (avoid discovery: one
    /// penalty for each gear).
    pub fn discovered(&mut self, id: u32) -> Vec<Event> {
        let avoid = self.floor.as_ref().is_some_and(|f| {
            f.part(id) == Some(Part::Gear)
                && f.gear.is_some_and(|(r, _)| r == GearRule::AvoidDiscovery)
        });
        if !avoid || !self.up(id) || self.found.contains(&id) {
            return Vec::new();
        }
        self.found.push(id);
        self.penalty()
    }
    /// The floor's lamp `index` (0-4) examined.
    pub fn lamp(&mut self, index: usize) -> Vec<Event> {
        let Some(f) = self.floor.as_ref() else {
            return Vec::new();
        };
        let (Some(rule), Some(_)) = (f.lamp_rule, f.lamps.get(index)) else {
            return Vec::new();
        };
        if self.done {
            return vec![Event::LampActive];
        }
        let count = f.lamps.len();
        let now = self.spent;
        let (lit, wait) = tables().rules.lamp;
        match rule {
            LampRule::Register => {
                let mut out = vec![Event::LampRegistered];
                out.extend(self.meet());
                out
            }
            LampRule::AllAtOnce => {
                let l = &mut self.lamps[index];
                if l.lit_until > now {
                    return vec![Event::LampActive];
                }
                if l.wait_until > now {
                    return vec![Event::LampCannot];
                }
                l.lit_until = now + lit * TICKS_PER_SECOND;
                l.wait_until = l.lit_until + wait * TICKS_PER_SECOND;
                if self.lamps[..count].iter().all(|l| l.lit_until > now) {
                    self.meet()
                } else {
                    vec![Event::LampSameTime]
                }
            }
            LampRule::Order => {
                if self.lamps[index].locked || self.lamps[index].press != 0 {
                    return vec![Event::LampActive];
                }
                let used: Vec<u8> = self.lamps[..count]
                    .iter()
                    .map(|l| l.press)
                    .filter(|p| *p != 0)
                    .collect();
                let press = (1..=count as u8).find(|p| !used.contains(p)).unwrap_or(0);
                self.lamps[index].press = press;
                if self.lamps[..count].iter().any(|l| l.press == 0) {
                    return vec![Event::LampOrder];
                }
                let orders: Vec<u8> = f.lamps.iter().map(|l| l.order).collect();
                let mut right = true;
                for (l, order) in self.lamps[..count].iter_mut().zip(orders) {
                    if l.press == order {
                        l.locked = true;
                    } else {
                        l.press = 0;
                        right = false;
                    }
                }
                if right {
                    let mut out = vec![Event::Confirming];
                    out.extend(self.meet());
                    out
                } else {
                    vec![Event::LampNotAll]
                }
            }
        }
    }
    /// Whether lamp `index` shows lit.
    pub fn lamp_lit(&self, index: usize) -> bool {
        self.lamps
            .get(index)
            .is_some_and(|l| l.locked || l.lit_until > self.spent)
            || (self.done
                && self
                    .floor
                    .as_ref()
                    .is_some_and(|f| f.objective == Objective::Lamps && index < f.lamps.len()))
    }
    /// The ticks left and the time limit (ticks).
    pub fn remaining(&self) -> (u32, u32) {
        (self.limit.saturating_sub(self.spent), self.limit)
    }
    /// The seconds left.
    pub fn seconds(&self) -> u32 {
        self.limit
            .saturating_sub(self.spent)
            .div_ceil(TICKS_PER_SECOND)
    }
    /// The tokens leaving now pays: the cleared floors' less the
    /// penalties, the leader's 110 %.
    pub fn payout(&self) -> u32 {
        if self.cleared == 0 {
            return 0;
        }
        let r = tables().rules;
        let base = self.potential.saturating_sub(r.penalty.1 * self.penalties);
        if self.leader {
            base * r.tokens.3 / 100
        } else {
            base
        }
    }
    /// One 60 Hz tick with the character fallen or not: the events it
    /// brings. A free floor's objective is met after its seconds; the run
    /// fails at its time limit or after three minutes fallen.
    pub fn tick(&mut self, fallen: bool) -> Vec<Event> {
        let mut out = Vec::new();
        if self.failed {
            return out;
        }
        self.spent = self.spent.saturating_add(1);
        if fallen {
            if self.fallen == 0 {
                out.push(Event::Fallen);
            }
            self.fallen += 1;
        } else {
            self.fallen = 0;
        }
        let free = self
            .floor
            .as_ref()
            .is_some_and(|f| f.objective == Objective::Free);
        if free
            && !self.done
            && self.spent - self.arrived >= tables().rules.free.2 * TICKS_PER_SECOND
        {
            out.extend(self.meet());
        }
        let left = self.limit.saturating_sub(self.spent);
        if let Some(w) = WARNINGS
            .iter()
            .copied()
            .find(|w| left < w * TICKS_PER_SECOND && (self.warned == 0 || *w < self.warned))
        {
            self.warned = w;
            out.push(Event::Remaining(w));
        }
        if left == 0 || self.fallen >= FALLEN_SECONDS * TICKS_PER_SECOND {
            self.failed = true;
            out.push(Event::Failed);
        }
        out
    }
}

/// The Nyzul Isle monsters as quest monsters (`crate::quest_spawns`): their
/// spot is the floor's ([`Run`]), so the row's is the entry room's.
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    let t = tables();
    t.mobs.iter().map(move |m| crate::quest_spawns::Spawn {
        zone: crate::landscapes::NYZUL_ISLE,
        id: m.id,
        name: m.name.to_owned(),
        at: t.entry.position,
        levels: m.levels,
        model: m.look,
        caller: crate::quest_spawns::Caller::Nyzul,
        troop: !matches!(
            m.kind,
            Kind::Boss(_) | Kind::Leader | Kind::Nm { .. } | Kind::Dahak
        ),
    })
}

/// The warp links (from, to) the catalog's reach check takes: the seal's
/// way in and the rune's way out.
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    let t = tables();
    [
        (crate::landscapes::ALZADAAL_UNDERSEA_RUINS, t.entry.zone),
        (t.entry.zone, t.exit.zone),
    ]
    .into_iter()
}

/// The way in ([`WAY_IN`]) and out ([`WAY_OUT`]) as warp arrivals.
pub fn arrivals() -> [(u8, Point); 2] {
    let t = tables();
    [(WAY_IN, t.entry), (WAY_OUT, t.exit)]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_table_holds_the_floors_and_the_monsters() {
        validate().unwrap();
        let t = tables();
        assert_eq!(t.layouts.len(), 18);
        assert_eq!(t.points.len(), 17);
        assert_eq!(t.points.iter().map(Vec::len).sum::<usize>(), 792);
        assert_eq!(t.lamp_spots.iter().map(Vec::len).sum::<usize>(), 109);
        assert_eq!(t.mobs.len(), 349);
        assert_eq!(t.costs[0], (1, 0));
        assert_eq!(t.costs[19], (96, 1900));
        assert_eq!(t.rules.minutes, 30);
        assert_eq!(
            (t.sage, t.seal, t.start.0),
            (0x0103_20a3, 0x0104_806a, 0x0104_d335)
        );
        assert_eq!(t.entry.zone, crate::landscapes::NYZUL_ISLE);
        assert_eq!(t.exit.zone, crate::landscapes::ALZADAAL_UNDERSEA_RUINS);
        assert_eq!(weapon(1), Some(18492));
        // Floors 20 and 40: Adamantoise, Behemoth or Fafnir; 60, 80 and 100:
        // Khimaira, Hydra or Cerberus (BG-Wiki).
        let bosses = |b| -> Vec<&str> {
            t.mobs
                .iter()
                .filter(|m| m.kind == Kind::Boss(b))
                .map(|m| m.name)
                .collect()
        };
        assert_eq!(bosses(40), ["Adamantoise", "Behemoth", "Fafnir"]);
        assert_eq!(bosses(100), ["Khimaira", "Hydra", "Cerberus"]);
        assert!(mob(0x0104_d162).is_none(), "the Qiqirn Mine is left out");
        assert_eq!(spawns().count(), 349);
    }

    /// The Sage's events (Whitegate) and the runes' (Nyzul Isle) are in the
    /// game's events cache.
    #[test]
    fn the_menus_play_in_baked_zones() {
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for zone in [50, crate::landscapes::NYZUL_ISLE] {
            assert!(baked.contains(&zone), "events.zones lacks {zone}");
        }
    }

    #[test]
    fn the_tokens_follow_the_floors() {
        assert_eq!(floor_tokens(1), 200);
        assert_eq!(floor_tokens(5), 200);
        assert_eq!(floor_tokens(6), 210);
        assert_eq!(floor_tokens(80), 350);
        // BG-Wiki's example: from 96, leaving after floor 20 of the next
        // hundred (relative 120): 10,250, and 11,275 for the leader.
        let sum: u32 = (96..=120).map(floor_tokens).sum();
        assert_eq!(sum, 10_250);
        assert_eq!(sum * 110 / 100, 11_275);
    }

    #[test]
    fn the_disc_opens_starting_floors_by_fives() {
        assert!(open_floor(0, 1) && !open_floor(0, 6));
        assert!(open_floor(5, 6) && !open_floor(5, 11));
        assert!(open_floor(100, 96));
        assert_eq!(menu_mask(0), 0xffff_fffc);
        assert_eq!(menu_mask(5), 0xffff_fff8);
        assert_eq!(menu_mask(100), 0xffc0_0000);
        let mut r = Record::default();
        assert_eq!(r.record(1, 4), Some(4));
        // A run begun past the disc's reach records nothing.
        assert_eq!(r.record(11, 15), None);
        assert_eq!(r.record(1, 3), None);
        assert_eq!(r.record(5, 130), Some(100));
        assert_eq!(r.progress(), 100);
    }

    #[test]
    fn floors_are_drawn_deterministically_from_the_tables() {
        let t = tables();
        let mut seen = std::collections::HashSet::new();
        let mut gears = 0;
        for seed in 0..400u64 {
            let mut previous = None;
            let mut free = false;
            for n in 1..=100u8 {
                let f = generate(seed, n, u16::from(n), previous, free);
                assert_eq!(f, generate(seed, n, u16::from(n), previous, free));
                seen.insert(f.objective);
                if f.boss() {
                    previous = Some(Objective::Leader);
                    assert_eq!(f.layout, 0);
                    assert_eq!(f.objective, Objective::Leader);
                    let band = if n <= 40 { 40 } else { 100 };
                    assert_eq!(mob(f.mobs[1].id).unwrap().kind, Kind::Boss(band));
                    assert_eq!(f.mobs[1].part, Part::Decisive);
                    continue;
                }
                assert!(f.layout >= 1);
                assert_ne!(Some(f.objective), previous);
                if f.objective == Objective::Free {
                    assert!(!free && f.mobs.is_empty());
                    free = true;
                    previous = None;
                    continue;
                }
                previous = Some(f.objective);
                // Distinct monsters on distinct spots of the layout.
                let ids: std::collections::HashSet<u32> = f.mobs.iter().map(|m| m.id).collect();
                assert_eq!(ids.len(), f.mobs.len());
                for m in &f.mobs {
                    assert!(t.points[usize::from(f.layout - 1)].contains(&m.at));
                    assert!(mob(m.id).is_some());
                }
                let decisive = f.mobs.iter().filter(|m| m.part == Part::Decisive).count();
                match f.objective {
                    Objective::Leader | Objective::SpecifiedEnemy => assert_eq!(decisive, 1),
                    Objective::SpecifiedEnemies | Objective::AllEnemies => {
                        assert!(f.eliminate >= 2, "{f:?}");
                        assert_eq!(decisive, 0);
                    }
                    Objective::Lamps => {
                        assert!((1..=5).contains(&f.lamps.len()));
                        assert_eq!(decisive, 0);
                    }
                    Objective::Free => unreachable!(),
                }
                // The gears never count.
                assert!(f
                    .mobs
                    .iter()
                    .filter(|m| mob(m.id).unwrap().kind == Kind::Gear)
                    .all(|m| m.part == Part::Gear));
                gears += usize::from(f.gear.is_some());
                // A band's notorious monsters of the floor's parity.
                for m in &f.mobs {
                    if let Kind::Nm { band, even } = mob(m.id).unwrap().kind {
                        assert_eq!(band, (n / 20 + 1).min(5));
                        assert_eq!(even, n % 2 == 0);
                    }
                }
            }
        }
        assert_eq!(seen.len(), 6);
        assert!(gears > 1000, "{gears}");
    }

    /// Clears the floor under way by its own rule.
    pub(crate) fn clear(run: &mut Run) -> Vec<Event> {
        let f = run.floor.clone().unwrap();
        let mut out = Vec::new();
        match f.objective {
            Objective::Lamps => {
                // The ordered rule: press each lamp in its order.
                let mut idx: Vec<usize> = (0..f.lamps.len()).collect();
                idx.sort_by_key(|i| f.lamps[*i].order);
                for i in idx {
                    out.extend(run.lamp(i));
                }
            }
            Objective::Free => {
                for _ in 0..tables().rules.free.2 * TICKS_PER_SECOND {
                    out.extend(run.tick(false));
                }
            }
            _ => {
                for m in &f.mobs {
                    if m.part != Part::Gear {
                        out.extend(run.defeat(m.id).unwrap());
                    }
                }
            }
        }
        assert!(run.done, "{f:?}");
        out
    }

    #[test]
    fn a_run_climbs_pays_and_fails_at_its_limit() {
        let mut run = Run::open(7);
        assert!(run.floor.is_none());
        let e = run.begin(1);
        assert_eq!(e[0], Event::Welcome(1));
        assert!(run.moved);
        assert_eq!(run.payout(), 0);
        let mut floors = 0;
        while run.relative() < 10 {
            let events = clear(&mut run);
            assert!(events.contains(&Event::Complete(run.floor.as_ref().unwrap().number)));
            floors += 1;
            run.advance();
        }
        assert_eq!(floors, 9);
        assert_eq!(run.cleared, 9);
        // 5 x 200 + 4 x 210, +10 %.
        assert_eq!(run.payout(), (1000 + 840) * 110 / 100);
        // The objective's defeats do not count twice; a stranger is refused.
        assert!(run.defeat(0x0104_d162).is_none());
        // Time runs out: warnings, then failure.
        let mut t = Run::open(3);
        t.begin(1);
        let mut warnings = Vec::new();
        for _ in 0..30 * 60 * TICKS_PER_SECOND {
            for e in t.tick(false) {
                if let Event::Remaining(s) = e {
                    warnings.push(s);
                }
            }
        }
        assert_eq!(warnings, WARNINGS);
        assert!(t.failed);
        assert!(!t.up(t.floor.as_ref().unwrap().mobs.first().map_or(0, |m| m.id)));
    }

    #[test]
    fn every_objective_is_cleared_by_its_rule() {
        let mut kinds = std::collections::HashSet::new();
        let mut rules = std::collections::HashSet::new();
        for seed in 0..60 {
            let mut run = Run::open(seed);
            run.begin(1);
            for _ in 0..25 {
                let f = run.floor.clone().unwrap();
                kinds.insert(f.objective);
                if let Some(r) = f.lamp_rule {
                    rules.insert(format!("{r:?}"));
                }
                clear(&mut run);
                run.advance();
            }
        }
        assert_eq!(kinds.len(), 6);
        assert_eq!(rules.len(), 3);
    }

    #[test]
    fn lamps_light_at_once_and_in_order() {
        // An all-at-once floor and an ordered floor from the generator.
        let find = |rule: LampRule| -> Run {
            for seed in 0..10_000 {
                let mut run = Run::open(seed);
                run.begin(1);
                if run.floor.as_ref().unwrap().lamp_rule == Some(rule)
                    && (rule != LampRule::Order || run.floor.as_ref().unwrap().lamps.len() >= 3)
                {
                    return run;
                }
            }
            unreachable!()
        };
        let mut run = find(LampRule::AllAtOnce);
        assert_eq!(run.lamp(0), [Event::LampSameTime]);
        assert_eq!(run.lamp(0), [Event::LampActive]);
        // The first goes out before the others are lit.
        for _ in 0..61 * TICKS_PER_SECOND {
            run.tick(false);
        }
        assert!(!run.lamp_lit(0));
        assert_eq!(run.lamp(0), [Event::LampCannot]);
        run.lamp(1);
        run.lamp(2);
        assert!(!run.done);
        for _ in 0..30 * TICKS_PER_SECOND {
            run.tick(false);
        }
        assert_eq!(run.lamp(0), [Event::Complete(1)]);
        assert!(run.done);
        // In order: a wrong round keeps the lamps pressed rightly.
        let mut run = find(LampRule::Order);
        let f = run.floor.clone().unwrap();
        let mut idx: Vec<usize> = (0..f.lamps.len()).collect();
        idx.sort_by_key(|i| std::cmp::Reverse(f.lamps[*i].order));
        let mut last = Vec::new();
        for i in &idx {
            last = run.lamp(*i);
        }
        assert_eq!(last, [Event::LampNotAll]);
        assert!(!run.done);
        idx.reverse();
        for i in &idx {
            last = run.lamp(*i);
        }
        assert!(run.done, "{last:?}");
    }

    #[test]
    fn gears_take_their_penalty() {
        for seed in 0..20_000 {
            let mut run = Run::open(seed);
            run.begin(1);
            let f = run.floor.clone().unwrap();
            let Some((rule, Penalty::Time)) = f.gear else {
                continue;
            };
            let gear = f.mobs.iter().find(|m| m.part == Part::Gear).unwrap().id;
            let before = run.seconds();
            match rule {
                GearRule::AvoidDiscovery => {
                    assert_eq!(run.discovered(gear), [Event::Penalty(Penalty::Time)]);
                    assert!(run.discovered(gear).is_empty());
                    assert_eq!(run.defeat(gear), Some(Vec::new()));
                }
                GearRule::DoNotDestroy => {
                    assert!(run.discovered(gear).is_empty());
                    assert_eq!(run.defeat(gear), Some(vec![Event::Penalty(Penalty::Time)]));
                }
            }
            assert_eq!(run.seconds(), before - 60);
            return;
        }
        unreachable!();
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let mut r = Record::default();
        assert!(r.is_default());
        r.credit(2024);
        assert_eq!(r.record(1, 20), Some(20));
        assert!(r.spend(550) && !r.spend(5000));
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        for i in 0..RECORD_SIZE {
            let mut bad = bytes;
            bad[i] ^= 0x80;
            if !(14..18).contains(&i) {
                assert!(Record::decode(&bad).is_err(), "byte {i}");
            }
        }
        assert!(Record::decode(&bytes[1..]).is_err());
    }

    #[test]
    fn a_malformed_table_is_refused() {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        for (from, to) in [
            ("cost\t2\t6\t500", "cost\t2\t7\t500"),
            ("rule\tminutes\t30", "rule\tminutes\t30\t1"),
            ("npc\tsage\t50\t010320a3", "npc\tsage\t50\t010420a3"),
            (
                "mob\t0104d015\tArchaic Rampart\t75",
                "mob\t0104d015\tArchaic Rampart\t0",
            ),
            ("objective\t6\tfree\t-", "objective\t6\tfree\tNothing."),
        ] {
            assert!(SOURCE.contains(from), "{from}");
            assert!(parse(leak(SOURCE.replacen(from, to, 1))).is_err(), "{to}");
        }
    }
}
