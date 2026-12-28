//! Chocobo rental and riding: the city stables' renters, the ride and the
//! zones that allow it (LandSandBoat's stables read as a behaviour
//! reference; data `content/lsb/chocobo.tsv`, no code copied).
//!
//! **Rental**: a renter rents to a character who holds the Chocobo License
//! (quest key item 138, from Chocobo's Wounds) and whose main job level is
//! at least the stable's (15 in the three starting cities, 20 elsewhere).
//! The price is the stable's base (50 gil, 100 at a premium stable: the
//! Jeuno stables) plus the level (twice the level at a premium stable),
//! then 5 % of that per recent sale at that stable; each sale adds one, and
//! every minute each stable's count falls by one. The ride lasts 15 minutes
//! below level 20 and 30 minutes from 20. A city renter then sends the
//! rider out to the field beside the city (LandSandBoat's position).
//!
//! **Riding**: the rider runs at LandSandBoat's mount speed (80 against the
//! base 50: 1.6 times), monsters neither notice nor keep fighting a rider,
//! and a rider cannot talk to anyone, cast, use abilities, weapon skills,
//! ranged attacks or fishing. Attacking ends the ride first (LandSandBoat
//! dismounts on an attack). A ride ends when its time runs out, on a
//! dismount, on defeat, and on arriving in an area whose LandSandBoat zone
//! settings do not allow mounts (it carries into one that does).
//!
//! **The engine's reading** (ENGINE-AUTHORED):
//! - The ride is transient: never saved, so a saved game continues on foot.
//! - The rider cannot use items, rest, craft or call companions either
//!   (LandSandBoat's packet checks do not refuse items or resting).
//! - The Settings movement speed scales the mount speed as it scales the
//!   run.
//! - The sales count is kept for the session only; there is no riding-time
//!   gear, no Chocopass or Chocobo Ticket trade, no chocobo race (the San
//!   d'Oria renters' riding game); companions are not sent away on renting.
//! - Al Zahbi's, the [S] cities' and the field's renters rent by an engine
//!   menu (`authority::side_actions`), the [S] ones for gil instead of
//!   allied notes. A field renter's ride starts in place.
use crate::warp_network::{server_point, Point};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/chocobo.tsv");

/// The Chocobo License: quest key item 138 (`quest_log`, Chocobo's Wounds).
pub const LICENCE: u16 = 138;
/// The first Waypoint network destination index of the stables' exits
/// (`warp_network`): the first [`FIRST_EXITS`] rows count from here, the
/// later ones from [`LATER_EXIT_INDEX`] (0xda and up are the gate
/// passages').
pub const EXIT_INDEX: u8 = 0xd0;
const FIRST_EXITS: usize = 9;
/// Between Onward to Adoulin's (200) and the first exits: seven indices.
pub const LATER_EXIT_INDEX: u8 = 0xc9;
const MOST_EXITS: usize = FIRST_EXITS + (EXIT_INDEX - LATER_EXIT_INDEX) as usize;
/// The level from which a ride lasts the longer time.
pub const LONG_RIDE_LEVEL: u8 = 20;
/// The ride's length in 60 Hz ticks: 15 minutes, 30 from level 20.
pub const SHORT_RIDE: u64 = 900 * 60;
pub const LONG_RIDE: u64 = 1800 * 60;
/// How often each stable's sales count falls by one (one minute).
pub const SALES_DECAY: u64 = 60 * 60;
/// Retail status icon of a mounted character.
pub const MOUNTED_STATUS: u16 = 252;

/// A city stable.
#[derive(Clone, Debug, PartialEq)]
pub struct Stable {
    pub zone: u16,
    /// The main job level the renter asks for.
    pub level: u8,
    /// The higher price (base 100 and twice the level).
    pub premium: bool,
    /// Where the renter sends the rider (none: the ride starts in place).
    pub exit: Option<Point>,
}

/// A renter of a stable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renter {
    pub id: u32,
    pub zone: u16,
    pub name: &'static str,
    /// The rental menu (price, gil held, low-level flag); 0: an engine menu.
    pub succeed: u16,
    /// The refusal (no licence or too low a level).
    pub fail: u16,
}

#[derive(Debug)]
pub struct Table {
    stables: Vec<Stable>,
    renters: Vec<Renter>,
    ride: Vec<u16>,
    speed: (u16, u16),
}

fn parse(source: &'static str) -> Result<Table, String> {
    let mut stables = Vec::new();
    let mut renters = Vec::new();
    let mut ride = Vec::new();
    let mut speed = None;
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("chocobo.tsv line {}: {what}", n + 1);
        let f: Vec<&'static str> = line.split('\t').collect();
        let num = |i: usize| -> Result<i64, String> {
            f.get(i)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| bad(&format!("field {i}")))
        };
        match f[0] {
            "stable" if f.len() == 9 => {
                let zone = u16::try_from(num(1)?).map_err(|_| bad("zone"))?;
                let level = u8::try_from(num(2)?).map_err(|_| bad("level"))?;
                let premium = match f[3] {
                    "0" => false,
                    "1" => true,
                    _ => return Err(bad("premium")),
                };
                let exit = if f[4] == "-" {
                    None
                } else {
                    let to = u16::try_from(num(4)?).map_err(|_| bad("exit zone"))?;
                    let rot = u8::try_from(num(8)?).map_err(|_| bad("rotation"))?;
                    Some(server_point(
                        to,
                        num(5)? as f32,
                        num(6)? as f32,
                        num(7)? as f32,
                        rot,
                    ))
                };
                if level == 0 || level > 99 {
                    return Err(bad("level"));
                }
                stables.push(Stable {
                    zone,
                    level,
                    premium,
                    exit,
                });
            }
            "renter" if f.len() == 6 => {
                let id = u32::from_str_radix(f[1], 16).map_err(|_| bad("id"))?;
                let zone = u16::try_from(num(2)?).map_err(|_| bad("zone"))?;
                if id >> 24 != 1 || (id >> 12) & 0xfff != u32::from(zone) {
                    return Err(bad("id is not the zone's entity"));
                }
                renters.push(Renter {
                    id,
                    zone,
                    name: f[3],
                    succeed: u16::try_from(num(4)?).map_err(|_| bad("event"))?,
                    fail: u16::try_from(num(5)?).map_err(|_| bad("event"))?,
                });
            }
            "ride" if f.len() == 2 => {
                for z in f[1].split(',') {
                    ride.push(z.parse::<u16>().map_err(|_| bad("ride zone"))?);
                }
            }
            "speed" if f.len() == 3 => {
                let s = |i| u16::try_from(num(i)?).map_err(|_| bad("speed"));
                speed = Some((s(1)?, s(2)?));
            }
            _ => return Err(bad("unknown row")),
        }
    }
    let speed = speed
        .filter(|(b, m)| *b > 0 && *m > 0)
        .ok_or("chocobo.tsv: no speed row")?;
    for (i, s) in stables.iter().enumerate() {
        if stables[..i].iter().any(|t| t.zone == s.zone) {
            return Err(format!("chocobo.tsv: stable {} twice", s.zone));
        }
        if s.exit.is_some_and(|p| !ride.contains(&p.zone)) {
            return Err(format!(
                "chocobo.tsv: stable {} exits where no ride goes",
                s.zone
            ));
        }
    }
    for (i, r) in renters.iter().enumerate() {
        if renters[..i].iter().any(|t| t.id == r.id) {
            return Err(format!("chocobo.tsv: renter {} twice", r.name));
        }
        if !stables.iter().any(|s| s.zone == r.zone) {
            return Err(format!("chocobo.tsv: renter {} without a stable", r.name));
        }
    }
    if stables.iter().skip(MOST_EXITS).any(|s| s.exit.is_some()) {
        return Err("chocobo.tsv: more stables than exit indices".into());
    }
    Ok(Table {
        stables,
        renters,
        ride,
        speed,
    })
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/chocobo.tsv"))
}

pub fn stables() -> &'static [Stable] {
    &table().stables
}

/// The stable of `zone`.
pub fn stable(zone: u16) -> Option<&'static Stable> {
    stables().iter().find(|s| s.zone == zone)
}

/// The renter with this entity id.
pub fn renter(id: u32) -> Option<&'static Renter> {
    table().renters.iter().find(|r| r.id == id)
}

/// The renters, in table order.
pub fn renters() -> &'static [Renter] {
    &table().renters
}

/// The exit index of row `i` of the stables.
fn row_index(i: usize) -> u8 {
    match i.checked_sub(FIRST_EXITS) {
        None => EXIT_INDEX + i as u8,
        Some(later) => LATER_EXIT_INDEX + later as u8,
    }
}

/// The stables' exits: (Waypoint destination index, arrival).
pub fn exits() -> impl Iterator<Item = (u8, Point)> {
    stables()
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((row_index(i), s.exit?)))
}

/// The exit destination index of `zone`'s stable.
pub fn exit_index(zone: u16) -> Option<u8> {
    let i = stables().iter().position(|s| s.zone == zone)?;
    stables()[i].exit.map(|_| row_index(i))
}

/// Whether `index` is a stable exit's Waypoint destination index.
pub fn is_exit(index: u8) -> bool {
    exits().any(|(i, _)| i == index)
}

/// Whether LandSandBoat's zone settings allow mounts in `zone`.
pub fn rideable(zone: u16) -> bool {
    table().ride.contains(&zone)
}

/// The rider's speed against the run: the mount speed over the base.
pub fn speed_scale() -> f32 {
    let (base, mount) = table().speed;
    f32::from(mount) / f32::from(base)
}

/// The rental price at `stable` for main level `level` after `sales`
/// recent sales there.
pub fn price(stable: &Stable, level: u8, sales: u32) -> u32 {
    let (base, per_level) = if stable.premium { (100, 2) } else { (50, 1) };
    let base = base + u32::from(level) * per_level;
    base + base * 5 * sales / 100
}

/// The ride's length for main level `level`, in ticks.
pub fn duration(level: u8) -> u64 {
    if level >= LONG_RIDE_LEVEL {
        LONG_RIDE
    } else {
        SHORT_RIDE
    }
}

/// A rented chocobo under the character: transient, never saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ride {
    /// The host tick the ride ends at.
    pub until: u64,
}

impl Ride {
    /// Ticks left at tick `now`.
    pub fn remaining(self, now: u64) -> u64 {
        self.until.saturating_sub(now)
    }
}

/// The stables' recent sales (the price rises 5 % per sale); kept for the
/// session only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sales {
    counts: Vec<(u16, u32)>,
    next_decay: u64,
}

impl Sales {
    pub fn count(&self, zone: u16) -> u32 {
        self.counts
            .iter()
            .find(|(z, _)| *z == zone)
            .map_or(0, |(_, n)| *n)
    }
    pub fn sold(&mut self, zone: u16) {
        match self.counts.iter_mut().find(|(z, _)| *z == zone) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => self.counts.push((zone, 1)),
        }
    }
    /// One host tick at `now`: every minute each count falls by one.
    pub fn tick(&mut self, now: u64) {
        if self.counts.is_empty() {
            self.next_decay = now + SALES_DECAY;
            return;
        }
        if now < self.next_decay {
            return;
        }
        self.next_decay = now + SALES_DECAY;
        for (_, n) in &mut self.counts {
            *n = n.saturating_sub(1);
        }
        self.counts.retain(|(_, n)| *n > 0);
    }
}

/// The rental menu's parameters: the price, the gil held and the low-level
/// flag (below 20), as LandSandBoat sends them.
pub fn menu_params(price: u32, gil: u32, level: u8) -> [i32; 8] {
    let clamp = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    [
        clamp(price),
        clamp(gil),
        i32::from(level < LONG_RIDE_LEVEL),
        0,
        0,
        0,
        0,
        0,
    ]
}

/// The battle log lines of the ride.
pub mod text {
    pub const MOUNTED: &str = "You mount the chocobo.";
    pub const ENDED: &str = "Your chocobo ride has ended.";
    pub const DISMOUNTED: &str = "You dismount the chocobo.";
    pub const LEFT: &str = "You leave your chocobo behind: mounts are not allowed here.";
    pub const NO_GIL: &str = "You do not have enough gil.";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_with_its_stables_and_renters() {
        let t = table();
        assert_eq!(t.stables.len(), 22);
        assert_eq!(t.renters.len(), 31);
        assert_eq!(t.ride.len(), 62);
        // Every renter is a row of the city NPC table under its name.
        for r in renters() {
            let row = crate::lsb_npcs::row(r.id).expect(r.name);
            assert_eq!((row.zone, row.name), (r.zone, r.name));
        }
        // Each exit is a ride zone; no city allows mounts.
        for s in stables() {
            assert_eq!(rideable(s.zone), s.exit.is_none(), "{}", s.zone);
            assert!(s.exit.is_none_or(|e| rideable(e.zone)));
        }
        let sandoria = stable(230).unwrap();
        assert_eq!((sandoria.level, sandoria.premium), (15, false));
        let exit = sandoria.exit.unwrap();
        assert_eq!(exit.zone, 100);
        assert_eq!(exit.position, glam::Vec3::new(-126., 62., 274.));
        assert!(stable(244).unwrap().premium);
        assert_eq!(exit_index(230), Some(EXIT_INDEX));
        assert_eq!(exit_index(252), Some(EXIT_INDEX + 8));
        assert_eq!(exit_index(48), Some(LATER_EXIT_INDEX));
        assert!(!is_exit(EXIT_INDEX + 9) && exits().count() == 13);
    }

    #[test]
    fn no_exit_shares_its_index_with_another_waypoint_passage() {
        let mut all: Vec<u8> = exits().map(|(i, _)| i).collect();
        for i in &all {
            assert!(crate::gate_passages::by_index(*i).is_none(), "{i:#x}");
            assert!(crate::soa::waypoint(*i).is_none(), "{i:#x}");
            assert_ne!(*i, crate::warp_network::ONWARD);
            assert!(![
                crate::gate_passages::CIRDAS_SLOT,
                crate::gate_passages::YORCIA_SLOT
            ]
            .contains(i));
        }
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), exits().count());
    }

    #[test]
    fn a_rider_is_faster() {
        assert!((speed_scale() - 1.6).abs() < 1e-6);
    }

    #[test]
    fn the_table_refuses_what_it_does_not_understand() {
        assert!(parse("stable\t230\t15\t0\t-\t0\t0\t0\t0\n").is_err()); // no speed
        assert!(parse("speed\t50\t80\nbogus\t1\n").is_err());
        assert!(parse("speed\t50\t80\nstable\t230\t0\t0\t-\t0\t0\t0\t0\n").is_err());
        assert!(parse("speed\t50\t80\nrenter\t010e602f\t230\tX\t1\t2\n").is_err());
        assert!(parse("speed\t50\t80\nstable\t230\t15\t0\t100\t0\t0\t0\t0\n").is_err());
    }

    /// LandSandBoat's prices: a level 20 character pays 140 gil at a
    /// premium stable, 147 after one sale; 65 at level 15 elsewhere.
    #[test]
    fn prices_follow_the_level_the_premium_and_the_sales() {
        let jeuno = stable(244).unwrap();
        let sandoria = stable(230).unwrap();
        assert_eq!(price(jeuno, 20, 0), 140);
        assert_eq!(price(jeuno, 20, 1), 147);
        assert_eq!(price(jeuno, 20, 1000), 140 + 140 * 50);
        assert_eq!(price(sandoria, 15, 0), 65);
        assert_eq!(price(sandoria, 75, 2), 125 + 12);
        assert_eq!(duration(19), SHORT_RIDE);
        assert_eq!(duration(20), LONG_RIDE);
        assert_eq!(menu_params(140, 999, 15)[..3], [140, 999, 1]);
        assert_eq!(menu_params(140, 999, 20)[2], 0);
    }

    #[test]
    fn sales_fall_by_one_a_minute() {
        let mut s = Sales::default();
        s.tick(0);
        s.sold(230);
        s.sold(230);
        s.sold(244);
        assert_eq!((s.count(230), s.count(244), s.count(241)), (2, 1, 0));
        s.tick(SALES_DECAY - 1);
        assert_eq!(s.count(230), 2);
        s.tick(SALES_DECAY);
        assert_eq!((s.count(230), s.count(244)), (1, 0));
        s.tick(2 * SALES_DECAY);
        assert_eq!(s.count(230), 0);
        assert_eq!(
            s,
            Sales {
                counts: Vec::new(),
                next_decay: 3 * SALES_DECAY
            }
        );
    }
}
