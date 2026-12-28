//! Chocobo digging: Gysahl Greens and a ridden chocobo find what lies in
//! the ground of the field.
//!
//! **Behaviour** (LandSandBoat's digging logic read as a behaviour
//! reference; data `content/lsb/digging.tsv`):
//! - A dig needs a ride in a zone with a table and takes one Gysahl Greens.
//!   The first dig waits 60 seconds after arriving, the next 15 after the
//!   last; each rank of the skill takes five seconds off both (10 and 3 at
//!   least).
//! - A dig within five yalms of the last finds nothing.
//! - The treasure list is tried first and ends the dig when it gives;
//!   otherwise the zone's list, the weather's crystal or cluster, from rank
//!   3 the day's coloured rock, and from rank 6 the day's ore in the zones
//!   that have it (elemental weather, a moon of 7 to 21 in 100). Every
//!   entry rolls on its own against its rate, better at a new or full moon
//!   than at a half one, and one of those that came up is found.
//! - A find that does not fit is thrown away.
//! - One dig in 6.7 (15 in 100) raises the skill by 0.1, a rank each ten
//!   points, to 100.
//!
//! **ENGINE-AUTHORED**: the day's limit of finds ([`DAILY`], LandSandBoat's
//! `DIG_FATIGUE`) holds only while the Settings' daily limit is the retail
//! one (`session_rules`, the fishing limit's rule), and its day is
//! [`DAYS`] Vana'diel days of the world clock, one Earth day. A raised
//! chocobo's Burrow and Bore are left out (no chocobo raising).
use super::{num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/digging.tsv");

/// LandSandBoat's `DIG_FATIGUE`: the finds of one day.
pub const DAILY: u16 = 100;
/// The Vana'diel days one Earth day holds: the limit's day.
pub const DAYS: u32 = 25;
/// How near the last dig finds nothing.
pub const NEAR: f32 = 5.;
pub const MAX_SKILL: u16 = 1000;

type Entry = (u16, u16, u8);

#[derive(Clone, Debug)]
pub struct Zone {
    pub zone: u16,
    pub treasure: Vec<Entry>,
    pub regular: Vec<Entry>,
    pub ore: bool,
}

pub fn parse(source: &'static str) -> Result<Vec<Zone>, String> {
    const T: &str = "digging.tsv";
    let mut out: Vec<Zone> = Vec::new();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}");
        let zone: u16 = num(T, n, f.get(1).ok_or_else(bad)?)?;
        let at = match out.iter().position(|z| z.zone == zone) {
            Some(i) => i,
            None => {
                out.push(Zone {
                    zone,
                    treasure: Vec::new(),
                    regular: Vec::new(),
                    ore: false,
                });
                out.len() - 1
            }
        };
        match f[..] {
            ["ore", _] => out[at].ore = true,
            [kind @ ("treasure" | "regular"), _, list] => {
                let list = list
                    .split(',')
                    .map(|e| {
                        let mut p = e.split(':');
                        match (p.next(), p.next(), p.next(), p.next()) {
                            (Some(i), Some(r), Some(k), None) => {
                                Ok((num(T, n, i)?, num(T, n, r)?, num(T, n, k)?))
                            }
                            _ => Err(bad()),
                        }
                    })
                    .collect::<Result<Vec<Entry>, String>>()?;
                if list
                    .iter()
                    .any(|(i, r, _)| *i == 0 || !(1..=1000).contains(r))
                {
                    return Err(bad());
                }
                if kind == "treasure" {
                    out[at].treasure = list;
                } else {
                    out[at].regular = list;
                }
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

pub fn zones() -> &'static [Zone] {
    static TABLE: OnceLock<Vec<Zone>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/digging.tsv"))
}

pub fn zone(zone: u16) -> Option<&'static Zone> {
    zones()
        .iter()
        .find(|z| z.zone == zone && !(z.treasure.is_empty() && z.regular.is_empty()))
}

/// The skill and the day's finds, kept with the character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skill {
    /// In tenths.
    pub tenths: u16,
    /// The day ([`DAYS`] Vana'diel days) the finds below were made on.
    day: u32,
    finds: u16,
}

impl Skill {
    pub fn rank(self) -> u8 {
        (self.tenths / 100).min(10) as u8
    }
    /// A dig's gain, when its roll came up.
    pub fn gain(&mut self, up: bool) -> bool {
        let gains = up && self.tenths < MAX_SKILL;
        self.tenths += u16::from(gains);
        gains
    }
    /// The finds of `day` (a Vana'diel day) so far.
    pub fn dug(self, day: u32) -> u16 {
        if self.day == day / DAYS {
            self.finds
        } else {
            0
        }
    }
    pub fn found(&mut self, day: u32) {
        self.finds = self.dug(day).saturating_add(1);
        self.day = day / DAYS;
    }
    pub fn validate(&self) -> Result<(), String> {
        (self.tenths <= MAX_SKILL)
            .then_some(())
            .ok_or_else(|| "digging skill".into())
    }
    pub fn encode(self) -> Vec<u8> {
        let mut out = self.tenths.to_le_bytes().to_vec();
        out.extend_from_slice(&self.day.to_le_bytes());
        out.extend_from_slice(&self.finds.to_le_bytes());
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; 8] = b.try_into().map_err(|_| "digging section")?;
        Ok(Self {
            tenths: u16::from_le_bytes([b[0], b[1]]),
            day: u32::from_le_bytes([b[2], b[3], b[4], b[5]]),
            finds: u16::from_le_bytes([b[6], b[7]]),
        })
    }
}

/// The waits and the last dig of this stay in the area (transient).
#[derive(Clone, Copy, Debug, Default)]
pub struct Session {
    pub arrived: u64,
    pub last: Option<(u64, glam::Vec3)>,
}

impl Session {
    /// The tick the next dig may start at.
    pub fn ready(self, rank: u8) -> u64 {
        let r = 5 * u64::from(rank);
        let zone = 60u64.saturating_sub(r).clamp(10, 60);
        let dig = 15u64.saturating_sub(r).clamp(3, 16);
        (self.arrived + zone * 60).max(self.last.map_or(0, |(t, _)| t + dig * 60))
    }
}

/// What the sky gives a dig.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// The weather (`zone_weather` id; the paired elements from 4 on).
    pub weather: u8,
    /// The weekday, 0 Firesday to 7 Darksday.
    pub weekday: u8,
    /// The moon, 0 new to 100 full.
    pub moon: u8,
}

/// LandSandBoat's weathers 4 to 19: each element's crystal, then cluster,
/// in the order fire, water, earth, wind, ice, lightning, light, dark.
fn weather_item(weather: u8) -> Option<u16> {
    const CRYSTALS: [u16; 8] = [4096, 4101, 4099, 4098, 4097, 4100, 4102, 4103];
    let w = weather.checked_sub(4).filter(|w| *w < 16)?;
    Some(CRYSTALS[usize::from(w / 2)] + if w % 2 == 1 { 8 } else { 0 })
}

/// The day's ore, Firesday to Darksday (fire, earth, water, wind, ice,
/// lightning, light, dark).
const ORES: [u16; 8] = [1255, 1258, 1260, 1257, 1256, 1259, 1261, 1262];

/// One roll against `rate` in 1000 under `moon`.
fn comes_up(rate: u16, moon: u8, draw: u64) -> bool {
    // 0.5 at a new or full moon, 1.5 at a half one.
    let part = 150 - (i64::from(moon) - 50).abs() * 2;
    let roll = ((draw % 1000 + 1) as i64 * part / 100).clamp(1, 1000);
    roll <= i64::from(rate)
}

/// What one dig in `zone` finds.
pub fn dig(zone: &Zone, rank: u8, sky: Sky, mut draw: impl FnMut() -> u64) -> Option<u16> {
    let mut pick = |list: Vec<(u16, u16)>| {
        let up: Vec<u16> = list
            .into_iter()
            .filter(|(i, _)| crate::helm::known_item(*i))
            .filter(|(_, rate)| comes_up(*rate, sky.moon, draw()))
            .map(|(i, _)| i)
            .collect();
        (!up.is_empty()).then(|| up[(draw() % up.len() as u64) as usize])
    };
    let of = |list: &[Entry]| -> Vec<(u16, u16)> {
        list.iter()
            .filter(|(_, _, r)| rank >= *r)
            .map(|(i, rate, _)| (*i, *rate))
            .collect()
    };
    if let Some(found) = pick(of(&zone.treasure)) {
        return Some(found);
    }
    let mut list = of(&zone.regular);
    let weather = weather_item(sky.weather);
    list.extend(weather.map(|i| (i, 100)));
    let day = usize::from(sky.weekday % 8);
    if rank >= 3 {
        list.push((crate::helm::DAY_ROCKS[day], 50));
    }
    if zone.ore && rank >= 6 && weather.is_some() && (7..=21).contains(&sky.moon) {
        list.push((ORES[day], 100));
    }
    pick(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zones_hold_items_the_engine_carries() {
        assert!(zones().len() >= 26, "{}", zones().len());
        for z in zones() {
            for (i, _, r) in z.treasure.iter().chain(&z.regular) {
                assert!(*r <= 10);
                let _ = i;
            }
            let held = z
                .regular
                .iter()
                .filter(|(i, ..)| crate::helm::known_item(*i))
                .count();
            assert!(
                held * 10 >= z.regular.len() * 8,
                "zone {}: {held} of {}",
                z.zone,
                z.regular.len()
            );
        }
        for i in ORES {
            assert!(crate::helm::known_item(i), "{i}");
        }
        for w in 4..20 {
            assert!(crate::helm::known_item(weather_item(w).unwrap()));
        }
    }

    #[test]
    fn the_waits_shorten_with_the_rank() {
        let s = Session {
            arrived: 1000,
            last: None,
        };
        assert_eq!(s.ready(0), 1000 + 3600);
        assert_eq!(s.ready(10), 1000 + 600);
        let s = Session {
            arrived: 0,
            last: Some((100_000, glam::Vec3::ZERO)),
        };
        assert_eq!(s.ready(0), 100_000 + 900);
        assert_eq!(s.ready(10), 100_000 + 180);
    }

    #[test]
    fn a_full_moon_and_a_rank_find_more() {
        let z = zone(100).unwrap();
        let finds = |rank, moon| {
            (0..4000u64)
                .filter(|n| {
                    let mut k = *n * 977;
                    dig(
                        z,
                        rank,
                        Sky {
                            weather: 0,
                            weekday: 0,
                            moon,
                        },
                        || {
                            k += 1;
                            crate::treasure::mix(k)
                        },
                    )
                    .is_some()
                })
                .count()
        };
        assert!(finds(0, 100) > finds(0, 50));
        assert!(finds(8, 50) > finds(0, 50));
    }

    #[test]
    fn the_skill_rises_and_the_day_turns() {
        let mut s = Skill::default();
        assert!(!s.gain(false));
        for _ in 0..100 {
            assert!(s.gain(true));
        }
        assert_eq!(s.rank(), 1);
        s.found(49);
        s.found(49);
        assert_eq!((s.dug(49), s.dug(50)), (2, 0));
        assert_eq!(Skill::decode(&s.encode()).unwrap(), s);
        s.tenths = MAX_SKILL;
        assert!(!s.gain(true));
    }
}
