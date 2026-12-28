//! Whether a player's spell lands in full, and what the day, the weather and
//! a skillchain make of it.
//!
//! The rules are BG-Wiki's (Resist, Magic Burst and Magic Damage; facts
//! only, read 2026-12-21) with LandSandBoat's figures where the wiki gives
//! none (the hit rate from accuracy and evasion, the 33 in 100 day and
//! weather chance, a monster's magic evasion):
//!
//! - Magic hit rate is 50 plus magic accuracy less magic evasion (half of a
//!   shortfall), 5 to 95 in 100.
//! - A spell rolls it up to three times: landing the first roll is full
//!   strength, the second a half, the third a quarter, none an eighth. A
//!   status has its own worst state and is resisted past it.
//! - A monster's rank for an element (`content/lsb/monster-resist.tsv`)
//!   multiplies its magic evasion, halves damage from rank 4 on, and sets
//!   how much a magic burst adds.
//!
//! ENGINE: bonuses that were chances in 100 before (songs, rolls, merits,
//! an enspell's mark, the authored affinities) count as that much magic
//! accuracy.

use crate::attributes::Attribute;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const MONSTERS: &str = include_str!("../content/lsb/monster-resist.tsv");
const SPELLS: &str = include_str!("../content/lsb/spell-resist.tsv");

/// The elements in table order, the order of `zone_weather::element`. The
/// weekdays go round in another (`limbus_sectors::DAY_ELEMENTS`).
const ELEMENTS: [&str; 8] = [
    "fire",
    "ice",
    "wind",
    "earth",
    "lightning",
    "water",
    "light",
    "dark",
];
/// The statuses with a rank of their own, in table order after the elements.
const STATUSES: [&str; 8] = [
    "paralyze",
    "bind",
    "silence",
    "slow",
    "poison",
    "light_sleep",
    "dark_sleep",
    "blind",
];
const RANKS: usize = ELEMENTS.len() + STATUSES.len();
/// Magic evasion by rank, -3 to 11, in hundred-thousandths.
const EVASION: [u32; 15] = [
    95_000, 96_019, 98_000, 100_000, 102_300, 104_900, 109_050, 112_600, 120_750, 134_750, 170_065,
    214_100, 220_000, 227_500, 235_000,
];
/// The magic accuracy a magic burst adds.
pub const BURST_ACCURACY: i32 = 100;
/// The chance in 100 that the day and the weather count.
const DAY_WEATHER_CHANCE: u64 = 33;
/// From this rank on, damage is halved once more.
const HALVED: i8 = 4;

/// How one spell is resisted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// Index into the elements: fire, ice, wind, earth, lightning, water,
    /// light, dark.
    pub element: u8,
    pub stat: Attribute,
    /// Added to the caster's magic accuracy.
    pub accuracy: i16,
    /// The rank it is checked against: the element's or a status's.
    rank: usize,
    /// The last resist state that still lands (3: always lands).
    pub worst: u8,
}
struct Table {
    sets: BTreeMap<u16, [i8; RANKS]>,
    pools: BTreeMap<u32, u16>,
    spells: BTreeMap<u16, Row>,
}

fn parse(monsters: &str, spells: &str) -> Result<Table, String> {
    let mut t = Table {
        sets: BTreeMap::new(),
        pools: BTreeMap::new(),
        spells: BTreeMap::new(),
    };
    let lines = |text: &str| -> Vec<Vec<String>> {
        text.lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.split('\t').map(str::to_owned).collect())
            .collect()
    };
    for f in lines(monsters) {
        let bad = || format!("Invalid monster resistance row: {}", f.join(" "));
        let fresh = match (f[0].as_str(), f.len()) {
            ("set", n) if n == 3 + RANKS => {
                let mut ranks = [0i8; RANKS];
                for (rank, v) in ranks.iter_mut().zip(&f[3..]) {
                    *rank = v.parse().map_err(|_| bad())?;
                    if !(-3..=11).contains(rank) {
                        return Err(bad());
                    }
                }
                t.sets
                    .insert(f[1].parse().map_err(|_| bad())?, ranks)
                    .is_none()
            }
            ("pool", 4) => {
                let set = f[3].parse().map_err(|_| bad())?;
                t.sets.contains_key(&set)
                    && t.pools
                        .insert(f[1].parse().map_err(|_| bad())?, set)
                        .is_none()
            }
            _ => false,
        };
        if !fresh {
            return Err(bad());
        }
    }
    for f in lines(spells) {
        let bad = || format!("Invalid spell resistance row: {}", f.join(" "));
        let [id, _, element, stat, accuracy, status, worst] = &f[..] else {
            return Err(bad());
        };
        let element = ELEMENTS.iter().position(|e| e == element).ok_or_else(bad)?;
        let rank = match status.as_str() {
            "-" => element,
            s => ELEMENTS.len() + STATUSES.iter().position(|v| *v == s).ok_or_else(bad)?,
        };
        let row = Row {
            element: element as u8,
            stat: match stat.as_str() {
                "int" => Attribute::Intelligence,
                "mnd" => Attribute::Mind,
                _ => return Err(bad()),
            },
            accuracy: accuracy.parse().map_err(|_| bad())?,
            rank,
            worst: worst.parse().ok().filter(|w| *w <= 3).ok_or_else(bad)?,
        };
        if t.spells
            .insert(id.parse().map_err(|_| bad())?, row)
            .is_some()
        {
            return Err(bad());
        }
    }
    if t.pools.is_empty() || t.spells.is_empty() {
        return Err("Empty resistance table".into());
    }
    Ok(t)
}

fn table() -> Result<&'static Table, String> {
    static TABLE: OnceLock<Result<Table, String>> = OnceLock::new();
    TABLE
        .get_or_init(|| parse(MONSTERS, SPELLS))
        .as_ref()
        .map_err(Clone::clone)
}
/// Checks the tables at start-up.
pub fn validate_definition() -> Result<(), String> {
    table().map(|_| ())
}
/// How the spell with this retail id is resisted.
pub fn spell(id: u16) -> Option<Row> {
    table().ok()?.spells.get(&id).copied()
}

/// The LandSandBoat pool of the monster with owned id `id`: a field spawn's
/// or a Dynamis monster's.
pub(crate) fn pool_of(id: u32) -> Option<u32> {
    let t = crate::lsb_mobs::tables().ok()?;
    if let Some(point) = crate::field_spawns::spawn(id)
        .and_then(|s| s.lsb)
        .and_then(|l| t.spawn(l))
    {
        return t.pool(point).map(|p| p.pool);
    }
    let m = crate::dynamis_spawns::mob(id)?;
    t.groups.get(&(m.zone, m.template.clone())).map(|g| g.pool)
}
fn ranks_of(id: u32) -> Option<&'static [i8; RANKS]> {
    let t = table().ok()?;
    t.sets.get(t.pools.get(&pool_of(id)?)?)
}
/// Whether LandSandBoat's tables rank monster `id`.
pub fn ranked(id: u32) -> bool {
    ranks_of(id).is_some()
}
/// The rank of monster `id` against `element` (an ordinary 0 for one
/// LandSandBoat's tables do not name). ENGINE for those.
pub fn element_rank(id: u32, element: u8) -> i8 {
    ranks_of(id).map_or(0, |r| r[usize::from(element.min(7))])
}
/// The rank monster `id` meets `row`'s spell with.
pub fn rank(id: u32, row: Row) -> i8 {
    ranks_of(id).map_or(0, |r| r[row.rank])
}
/// `rank` while a skillchain's window is open for its element: one lower.
/// A status's own rank stays.
pub fn chained(rank: i8) -> i8 {
    (rank - 1).max(-3)
}
impl Row {
    /// Whether the spell goes by its element's rank, not a status's.
    pub fn elemental(self) -> bool {
        self.rank < ELEMENTS.len()
    }
}

/// The magic accuracy a lead (or deficit) of INT or MND gives.
pub fn stat_accuracy(caster: u16, target: u16) -> i32 {
    let lead = i32::from(caster) - i32::from(target);
    let points = match lead.abs() {
        n @ 0..=10 => n,
        n @ 11..=30 => 10 + (n - 10) / 2,
        n => (20 + (n - 30) / 4).min(30),
    };
    points * lead.signum()
}
/// A monster's magic evasion: a C grade at its level, 4 more for each level
/// it is above the caster, times its rank.
pub fn evasion(caster: u8, target: u8, rank: i8) -> i32 {
    let base = i32::from(crate::melee_skills::grade_cap("C", target))
        + 4 * i32::from(target.saturating_sub(caster));
    let factor = EVASION[(rank.clamp(-3, 11) + 3) as usize];
    (i64::from(base) * i64::from(factor) / 100_000) as i32
}
/// The magic hit rate in 100.
pub fn rate(accuracy: i32, evasion: i32) -> u8 {
    let lead = accuracy - evasion;
    // A shortfall counts half, rounded down as the original does.
    let lead = if lead < 0 { lead.div_euclid(2) } else { lead };
    (50 + lead).clamp(5, 95) as u8
}
/// What a cast is divided by for a roll below a million: 1, 2, 4 or 8, and
/// 0 (resisted) past the spell's worst state.
pub fn divisor(roll: u32, rate: u8, worst: u8) -> u8 {
    let rate = u64::from(rate);
    let mut below = 0;
    // What of a million is left after each roll fails.
    let mut left = 1_000_000;
    for state in 0..=worst.min(3) {
        below += if state == 3 { left } else { left * rate / 100 };
        if u64::from(roll) < below {
            return 1 << state;
        }
        left = 1_000_000 - below;
    }
    0
}

/// What tells a cast landing at `tick` on `target` from every other.
pub fn cast_key(tick: u64, native: u16, target: u32) -> u64 {
    crate::zone_weather::mix(tick) ^ u64::from(native) << 32 ^ u64::from(target)
}
/// An attack spell's roll below a million.
pub fn cast_roll(key: u64) -> u32 {
    (crate::zone_weather::mix(key ^ 0x4e55_4b45) % 1_000_000) as u32
}

/// The element that beats `element`.
fn beaten_by(element: u8) -> u8 {
    [5, 0, 1, 2, 3, 4, 7, 6][usize::from(element.min(7))]
}
/// 1 for a single weather, 2 for its double, of an element.
fn weather(id: u8) -> Option<(u8, i32)> {
    let double = matches!(
        crate::zone_weather::TAGS.get(usize::from(id))?,
        b"heat" | b"bliz" | b"stom" | b"sand" | b"bolt" | b"squl" | b"ligt" | b"dark"
    );
    crate::zone_weather::element(id).map(|e| (e, 1 + i32::from(double)))
}
/// The id of an element's single weather.
pub fn single_weather(element: u8) -> Option<u8> {
    (0..crate::zone_weather::TAGS.len() as u8).find(|id| weather(*id) == Some((element, 1)))
}
/// What the day (0 Firesday .. 7 Darksday) and the weather do to a spell of
/// `element` once they count: its damage in 100, and its magic accuracy.
pub fn day_weather(element: u8, day: u8, weather_id: Option<u8>) -> (u16, i32) {
    let against = beaten_by(element);
    let sign = |e: u8| i32::from(e == element) - i32::from(e == against);
    let mut damage = 100 + 10 * sign(day);
    let mut accuracy = 5 * sign(day);
    if let Some((e, strength)) = weather_id.and_then(weather) {
        damage += sign(e) * if strength == 2 { 25 } else { 10 };
        accuracy += sign(e) * 5 * strength;
    }
    (damage.min(140) as u16, accuracy)
}
/// Whether the day and the weather count for this cast (`key` is its own).
pub fn day_weather_counts(key: u64) -> bool {
    crate::zone_weather::mix(key ^ 0x4441_5957_4541_5448) % 100 < DAY_WEATHER_CHANCE
}

/// A magic burst's damage in 100, for the monster's rank against the spell
/// (as the skillchain lowered it) and the skillchain's length (1 for two
/// weapon skills, up to 5).
pub fn burst_percent(rank: i8, links: u8) -> u16 {
    let by_rank = match rank {
        ..=-3 => 150,
        -2 => 115,
        -1 => 85,
        0 => 60,
        1 => 50,
        2 => 40,
        3 => 15,
        4 => 5,
        _ => 0,
    };
    125 + by_rank + 10 * u16::from(links.clamp(1, 5))
}
/// What is left of a damage spell against this rank, in 100.
pub fn rank_percent(rank: i8) -> u16 {
    if rank >= HALVED {
        50
    } else {
        100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_parse_and_cover_the_engines_pools() {
        validate_definition().unwrap();
        let t = table().unwrap();
        for (pool, _) in crate::lsb_mobs::tables().unwrap().pools.keys() {
            assert!(t.pools.contains_key(pool), "pool {pool} has no ranks");
        }
        for bad in ["set\t1\tx\t0", "pool\t1\tx\t9", "what"] {
            assert!(parse(bad, SPELLS).is_err(), "{bad}");
        }
        for bad in [
            "1\tx\tvoid\tint\t0\t-\t3",
            "1\tx\tfire\tint\t0\tcharm\t3",
            "1\tx\tfire\tint\t0\t-\t4",
        ] {
            assert!(parse(MONSTERS, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn spells_know_their_element_and_worst_state() {
        let fire = spell(144).unwrap();
        assert_eq!((fire.element, fire.worst), (0, 3));
        assert!(fire.elemental());
        let sleep = spell(253).unwrap();
        assert_eq!((sleep.element, sleep.worst), (7, 1));
        assert!(!sleep.elemental());
        assert_eq!(spell(43), None, "Protect is not resisted");
    }

    #[test]
    fn accuracy_against_evasion_gives_the_hit_rate() {
        assert_eq!(rate(100, 100), 50);
        assert_eq!(rate(130, 100), 80);
        assert_eq!(rate(200, 100), 95);
        assert_eq!(rate(79, 100), 39, "half of 21, rounded down");
        assert_eq!(rate(0, 300), 5);
        assert_eq!(stat_accuracy(20, 10), 10);
        assert_eq!(stat_accuracy(40, 10), 20);
        assert_eq!(stat_accuracy(10, 40), -20);
        assert_eq!(stat_accuracy(200, 10), 30);
        assert!(evasion(50, 55, 0) > evasion(55, 55, 0));
        assert!(evasion(50, 50, 6) > evasion(50, 50, 0));
        assert!(evasion(50, 50, -3) < evasion(50, 50, 0));
    }

    #[test]
    fn three_rolls_make_four_states() {
        let share = |rate, worst, state| {
            (0..1_000_000)
                .step_by(100)
                .filter(|r| divisor(*r, rate, worst) == state)
                .count()
        };
        assert_eq!(share(50, 3, 1), 5000);
        assert_eq!(share(50, 3, 2), 2500);
        assert_eq!(share(50, 3, 4), 1250);
        assert_eq!(share(50, 3, 8), 1250);
        assert_eq!(share(50, 3, 0), 0, "damage always lands");
        assert_eq!(share(50, 1, 0), 2500, "a status is resisted past a half");
        assert_eq!(share(95, 3, 1), 9500);
    }

    #[test]
    fn day_and_weather_help_and_hinder() {
        let id = |t: &[u8]| crate::zone_weather::id_of(t);
        assert_eq!(day_weather(0, 0, None), (110, 5));
        assert_eq!(day_weather(1, 0, None), (90, -5), "ice on Firesday");
        assert_eq!(day_weather(0, 2, id(b"dryw")), (110, 5));
        assert_eq!(day_weather(0, 0, id(b"heat")), (135, 15));
        assert_eq!(day_weather(0, 5, id(b"squl")), (65, -15));
        assert_eq!(day_weather(7, 6, None), (90, -5));
        assert_eq!(day_weather(3, 0, id(b"fine")), (100, 0));
        let counted = (0..10_000).filter(|k| day_weather_counts(*k)).count();
        assert!((3000..3600).contains(&counted), "{counted}");
    }

    #[test]
    fn a_burst_goes_by_rank_and_chain_length() {
        assert_eq!(burst_percent(chained(0), 1), 220);
        assert_eq!(burst_percent(0, 1), 195);
        assert_eq!(burst_percent(0, 3), 215);
        assert_eq!(burst_percent(-3, 1), 285);
        assert_eq!(burst_percent(5, 1), 135);
        assert_eq!(chained(-3), -3);
        assert_eq!((rank_percent(3), rank_percent(4)), (100, 50));
    }
}
