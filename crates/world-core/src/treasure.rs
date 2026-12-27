//! Treasure chests and coffers.
//!
//! **Data.** `content/lsb/treasure-chests.tsv` (LandSandBoat, GPL-3.0-or-later,
//! a data copy with its source commit in the header): for each zone the
//! engine builds whose key the engine carries, its chest or coffer (the
//! owned entity row), the key that opens it, LandSandBoat's treasure level,
//! the map a first opening gives, the places LandSandBoat puts it and its
//! loot by weight.
//!
//! **Behaviour** (LandSandBoat's treasure script read as a behaviour
//! reference; no code copied):
//! - Opening with the zone's key always succeeds and uses the key up.
//! - A main job Thief opens one with Thief's Tools, a Living Key or a
//!   Skeleton Key instead ([`Pick`]). It may fail, meet a trap (Weakness for
//!   five minutes or more) or, at a coffer, a mimic. Each treasure level over
//!   the Thief's takes five points from the chance and adds them to the
//!   failures. The pick is used up either way. Nobody weakened can open one.
//! - A map the chest holds comes first, while it is not held; otherwise one
//!   roll in 1000 picks the loot by weight.
//! - Gil is `m·L² + m·L·r`, `L` the treasure level, `r` from 0 to `L`, `m`
//!   the count LandSandBoat makes for a character alone (two: its count
//!   starts at one and the character adds itself).
//! - An opened container is gone for 180 seconds, then stands closed at
//!   another of its places. For half an hour to an hour after its loot was
//!   taken it is an illusion: opening it gives nothing (the key is kept) and
//!   it moves on.
//! - A mimic stands where the coffer stood and drops the zone's coffer key.
//!
//! **ENGINE-AUTHORED.**
//! - There is no trade window: examining the container while holding its
//!   key opens it, as a quest's items are handed over by talking. The key
//!   goes before the picks, and those in the order above.
//! - On arrival the container stands at the first of LandSandBoat's places
//!   that has floor on the zone's collision.
//! - The empty and illusion times are kept for the area only: they are not
//!   saved, and a new arrival finds the container closed again.
//! - A trap's Weakness is at most five minutes, the longest the engine's
//!   save record holds (LandSandBoat's grows past that only for a character
//!   far above the treasure's level).
//! - Loot the engine does not carry (an item without an engine definition)
//!   is gil instead. A reward that does not fit leaves the key and the
//!   container as they were.
//!
//! **Left out**: the lid's opening motion and the artifact or quest rewards
//! LandSandBoat gives from some chests.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/treasure-chests.tsv");

/// How long an opened container stays empty, in 60 Hz ticks
/// (LandSandBoat's 180-second hide time).
pub const EMPTY_TICKS: u64 = 180 * 60;
/// How long an opened container still shows before it is gone
/// (LandSandBoat's seven seconds).
pub const FADE_TICKS: u64 = 7 * 60;
/// LandSandBoat's member count for a character alone (see the module).
pub const ALONE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chest,
    Coffer,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "chest" => Some(Self::Chest),
            "coffer" => Some(Self::Coffer),
            _ => None,
        }
    }
    /// The owned entity name of the container.
    pub fn name(self) -> &'static str {
        match self {
            Self::Chest => "Treasure Chest",
            Self::Coffer => "Treasure Coffer",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Chest => "chest",
            Self::Coffer => "coffer",
        }
    }
}

/// What opens a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Key,
    ThiefsTools,
    LivingKey,
    SkeletonKey,
}

/// How an attempt ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Opens,
    Fails,
    Trapped,
    Mimic,
}

impl Pick {
    /// The Thief's picks, in the order they are used.
    pub const THIEF: [Self; 3] = [Self::ThiefsTools, Self::LivingKey, Self::SkeletonKey];
    /// The pick's item; the key is the container's own.
    pub fn item(self) -> Option<u16> {
        match self {
            Self::Key => None,
            Self::ThiefsTools => Some(1022),
            Self::LivingKey => Some(1023),
            Self::SkeletonKey => Some(1115),
        }
    }
    /// LandSandBoat's percentages: opens, fails, trap, mimic.
    pub fn odds(self, kind: Kind) -> [u32; 4] {
        match (self, kind) {
            (Self::Key, _) => [100, 0, 0, 0],
            (Self::ThiefsTools, Kind::Chest) => [75, 10, 15, 0],
            (Self::ThiefsTools, Kind::Coffer) => [65, 15, 10, 10],
            (Self::LivingKey, Kind::Chest) => [75, 20, 5, 0],
            (Self::LivingKey, Kind::Coffer) => [70, 15, 5, 10],
            (Self::SkeletonKey, Kind::Chest) => [75, 15, 10, 0],
            (Self::SkeletonKey, Kind::Coffer) => [75, 20, 0, 5],
        }
    }
    /// The end of an attempt at a level-`treasure` container by a
    /// level-`player` character, `roll` from 0 to 99.
    pub fn outcome(self, kind: Kind, treasure: u8, player: u8, roll: u32) -> Outcome {
        let [opens, fails, trap, _] = self.odds(kind);
        let penalty = match self {
            Self::Key => 0,
            _ => (5 * u32::from(treasure.saturating_sub(player))).min(opens),
        };
        // The penalty moves from the openings to the failures, so the sum of
        // both stays.
        if roll < opens - penalty {
            Outcome::Opens
        } else if roll < opens + fails {
            Outcome::Fails
        } else if roll < opens + fails + trap {
            Outcome::Trapped
        } else {
            Outcome::Mimic
        }
    }
}

/// How long a trap weakens, in ticks: LandSandBoat's five minutes and more,
/// held at the five the save record can keep (see the module).
pub const TRAP_TICKS: u16 = 5 * 60 * 60;

/// How long a container is an illusion after its loot was taken: half an
/// hour to an hour, by `r`.
pub fn illusion_ticks(r: u64) -> u64 {
    (1800 + r % 1801) * 60
}

/// The mimic of `zone`'s coffer: its called monster.
pub fn mimic(zone: u16) -> Option<u32> {
    crate::quest_spawns::zone_spawns(zone)
        .find(|s| s.name == "Mimic" && s.caller == crate::quest_spawns::Caller::Field)
        .map(|s| s.id)
}

/// One chest or coffer.
#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    pub zone: u16,
    pub kind: Kind,
    /// The owned entity row.
    pub id: u32,
    /// The item that opens it.
    pub key: u16,
    /// LandSandBoat's treasure level.
    pub level: u8,
    /// The key item a first opening gives.
    pub map: Option<u16>,
    /// LandSandBoat's places (server frame: y is down).
    pub spots: Vec<[f32; 3]>,
    /// (item, weight per mille); item 0 is gil.
    pub loot: Vec<(u16, u16)>,
}

/// What an opening gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reward {
    Gil(u32),
    Item(u16),
    Map(u16),
}

pub fn parse(source: &str) -> Result<Vec<Container>, String> {
    let mut out: Vec<Container> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("treasure-chests.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 3 {
            return Err(bad("columns"));
        }
        let zone: u16 = f[1].parse().map_err(|_| bad("zone"))?;
        let kind = Kind::parse(f[2]).ok_or_else(|| bad("kind"))?;
        if f[0] == "container" {
            if f.len() != 7 {
                return Err(bad("columns"));
            }
            let id = u32::from_str_radix(f[3], 16).map_err(|_| bad("id"))?;
            if (id >> 12) & 0xfff != u32::from(zone) || id >> 24 != 1 {
                return Err(bad("id not of the zone"));
            }
            let key: u16 = f[4].parse().map_err(|_| bad("key"))?;
            if !(1024..=1064).contains(&key) {
                return Err(bad("key is not a chest or coffer key"));
            }
            let level: u8 = f[5].parse().map_err(|_| bad("level"))?;
            if !(1..=99).contains(&level) {
                return Err(bad("level"));
            }
            let map = match f[6] {
                "-" => None,
                s => Some(
                    s.parse::<u16>()
                        .ok()
                        .filter(|k| *k <= crate::quest_log::MAX_KEY_ITEM)
                        .ok_or_else(|| bad("map"))?,
                ),
            };
            if out.iter().any(|c| c.zone == zone && c.kind == kind) {
                return Err(bad("a second container of this kind in the zone"));
            }
            out.push(Container {
                zone,
                kind,
                id,
                key,
                level,
                map,
                spots: Vec::new(),
                loot: Vec::new(),
            });
            continue;
        }
        let c = out
            .last_mut()
            .filter(|c| c.zone == zone && c.kind == kind)
            .ok_or_else(|| bad("a row outside its container"))?;
        match (f[0], f.len()) {
            ("spot", 6) => {
                let mut at = [0f32; 3];
                for (v, s) in at.iter_mut().zip(&f[3..6]) {
                    *v = s
                        .parse()
                        .ok()
                        .filter(|v: &f32| v.is_finite())
                        .ok_or_else(|| bad("spot"))?;
                }
                c.spots.push(at);
            }
            ("loot", 5) => {
                let item: u16 = f[3].parse().map_err(|_| bad("item"))?;
                let weight: u16 = f[4].parse().map_err(|_| bad("weight"))?;
                if weight == 0 || c.loot.iter().any(|(i, _)| *i == item) {
                    return Err(bad("loot"));
                }
                c.loot.push((item, weight));
            }
            _ => return Err(bad("row")),
        }
    }
    for c in &out {
        let total: u32 = c.loot.iter().map(|(_, w)| u32::from(*w)).sum();
        if c.spots.is_empty() || total != 1000 {
            return Err(format!(
                "treasure-chests.tsv: the {} of zone {} needs places and loot weights summing to 1000",
                c.kind.word(),
                c.zone
            ));
        }
    }
    Ok(out)
}

/// Every container, in table order.
pub fn table() -> &'static [Container] {
    static TABLE: OnceLock<Vec<Container>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/treasure-chests.tsv"))
}

/// The container of `zone` at entity `id`.
pub fn container(zone: u16, id: u32) -> Option<&'static Container> {
    table().iter().find(|c| c.zone == zone && c.id == id)
}

/// The containers of `zone`.
pub fn zone(zone: u16) -> impl Iterator<Item = &'static Container> {
    table().iter().filter(move |c| c.zone == zone)
}

pub(crate) fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The gil of a level-`level` container for a character alone, `r` its
/// roll from 0 to `level`.
pub fn gil(level: u8, r: u32) -> u32 {
    let l = u32::from(level);
    ALONE * l * l + ALONE * l * r.min(l)
}

/// Whether the engine carries `item`: a bag item it defines or a crafting
/// item of its satchel.
pub fn carried(item: u16) -> bool {
    crate::inventory::Item::decode(u32::from(item)).is_ok() || crate::crafting::item(item).is_some()
}

impl Container {
    /// What opening it gives: its map while `has_map` is false, else one
    /// loot roll from `seed`. Loot the engine does not carry is gil.
    pub fn reward(&self, has_map: bool, seed: u64) -> Reward {
        if let Some(map) = self.map.filter(|_| !has_map) {
            return Reward::Map(map);
        }
        let roll = (mix(seed) % 1000) as u16 + 1;
        let mut sum = 0;
        let item = self
            .loot
            .iter()
            .find(|(_, w)| {
                sum += *w;
                roll <= sum
            })
            .map_or(0, |(i, _)| *i);
        if item != 0 && carried(item) {
            return Reward::Item(item);
        }
        let r = (mix(seed ^ 0x5eed) % (u64::from(self.level) + 1)) as u32;
        Reward::Gil(gil(self.level, r))
    }
    /// Its places with floor within two yalms of the place on `collision`
    /// (engine frame), in table order.
    pub fn stands<'a>(
        &'a self,
        collision: &'a crate::collision::CollisionWorld,
    ) -> impl Iterator<Item = glam::Vec3> + 'a {
        self.spots.iter().filter_map(|p| {
            let at = glam::Vec3::new(p[0], -p[1], p[2]);
            collision
                .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
                .filter(|g| (g.height - at.y).abs() <= 2.)
                .map(|g| glam::Vec3::new(at.x, g.height, at.z))
        })
    }
    /// Where it stands on arrival: the first of them.
    pub fn stand(&self, collision: &crate::collision::CollisionWorld) -> Option<glam::Vec3> {
        self.stands(collision).next()
    }
    /// The line shown when it is examined closed, without its key.
    pub fn locked_page(&self) -> String {
        let key =
            crate::inventory::Item::decode(u32::from(self.key)).map_or("its key", |i| i.label());
        format!("The {} is locked. A {key} would open it.", self.kind.word())
    }
    pub fn empty_page(&self) -> String {
        format!("The {} is empty.", self.kind.word())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_holds_the_built_zones_only() {
        let t = table();
        assert_eq!(t.len(), 45);
        assert_eq!(
            t.iter()
                .map(|c| c.zone)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            38
        );
        for c in t {
            assert!(
                crate::landscapes::VERIFIED.iter().any(|l| l.area == c.zone),
                "{}",
                c.zone
            );
            // The key is an item the engine carries, and a monster of the
            // engine's drops it.
            assert!(crate::inventory::Item::decode(u32::from(c.key)).is_ok());
            assert!(
                crate::field_drops::SOURCE
                    .lines()
                    .any(|l| !l.starts_with('#')
                        && l.split('\t').nth(4).is_some_and(|items| items
                            .split(',')
                            .any(|i| i.split(':').next() == Some(&c.key.to_string())))),
                "{}",
                c.key
            );
            assert!(c.loot.iter().any(|(i, _)| *i == 0));
        }
        let ghelsba = container(141, 0x0108_d104).unwrap();
        assert_eq!(
            (ghelsba.kind, ghelsba.key, ghelsba.level),
            (Kind::Chest, 1024, 20)
        );
        assert_eq!(ghelsba.spots.len(), 5);
        assert_eq!(ghelsba.loot[0], (0, 725));
        assert_eq!(container(174, 0x010a_e180).unwrap().map, Some(421));
    }

    #[test]
    fn picks_fail_trap_and_meet_mimics_by_the_originals_odds() {
        for pick in [
            Pick::Key,
            Pick::ThiefsTools,
            Pick::LivingKey,
            Pick::SkeletonKey,
        ] {
            for kind in [Kind::Chest, Kind::Coffer] {
                let odds = pick.odds(kind);
                assert_eq!(odds.iter().sum::<u32>(), 100);
                let count = |player, o| {
                    (0..100)
                        .filter(|r| pick.outcome(kind, 60, player, *r) == o)
                        .count() as u32
                };
                assert_eq!(count(60, Outcome::Opens), odds[0]);
                assert_eq!(count(60, Outcome::Fails), odds[1]);
                assert_eq!(count(60, Outcome::Trapped), odds[2]);
                assert_eq!(count(60, Outcome::Mimic), odds[3]);
                // Two levels short: ten points; far short: never.
                let short = if pick == Pick::Key { 0 } else { 10 };
                assert_eq!(count(58, Outcome::Opens), odds[0] - short);
                assert_eq!(count(58, Outcome::Trapped), odds[2]);
                if pick != Pick::Key {
                    assert_eq!(count(1, Outcome::Opens), 0);
                    assert!(carried(pick.item().unwrap()));
                }
            }
        }
        assert_eq!(illusion_ticks(0), 30 * 60 * 60);
        assert_eq!(illusion_ticks(1800), 60 * 60 * 60);
    }

    #[test]
    fn every_coffer_has_its_mimic_which_drops_its_key() {
        for c in table() {
            let id = mimic(c.zone);
            assert_eq!(
                id.is_some(),
                table()
                    .iter()
                    .any(|o| o.zone == c.zone && o.kind == Kind::Coffer),
                "{}",
                c.zone
            );
            if c.kind == Kind::Coffer {
                let row = format!("{}\tMimic\t0\t1000\t{}:1000", c.zone, c.key);
                assert!(
                    crate::field_drops::SOURCE.lines().any(|l| l == row),
                    "{row}"
                );
            }
        }
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let good = "container\t141\tchest\t0108d104\t1024\t20\t-\n\
                    spot\t141\tchest\t1\t2\t3\n\
                    loot\t141\tchest\t0\t1000\n";
        assert_eq!(parse(good).unwrap().len(), 1);
        for bad in [
            // An id of another zone.
            good.replace("0108d104", "0108e104"),
            // Not a key.
            good.replace("\t1024\t", "\t4096\t"),
            // Weights that do not sum to 1000.
            good.replace("\t1000\n", "\t999\n"),
            // No places.
            good.replace("spot\t141\tchest\t1\t2\t3\n", ""),
            // A row of another container.
            good.replace("spot\t141\tchest\t1\t2\t3", "spot\t142\tchest\t1\t2\t3"),
            // An unknown kind or row.
            good.replace("container\t141\tchest", "container\t141\tcasket"),
            good.replace("loot\t", "prize\t"),
            // A second chest in the zone.
            format!("{good}{good}"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rewards_follow_the_weights_and_the_level() {
        let c = container(141, 0x0108_d104).unwrap();
        // Gil for one character alone: 2·20² to 2·20² + 2·20·20.
        assert_eq!(gil(20, 0), 800);
        assert_eq!(gil(20, 20), 1600);
        let (mut gil_n, mut items) = (0, 0);
        for seed in 0..4000u64 {
            match c.reward(false, seed) {
                Reward::Gil(g) => {
                    assert!((800..=1600).contains(&g));
                    gil_n += 1;
                }
                Reward::Item(i) => {
                    assert!(c.loot.iter().any(|(l, _)| *l == i));
                    items += 1;
                }
                Reward::Map(_) => unreachable!(),
            }
        }
        // 72.5 % gil when every item is carried; more when some are not.
        assert!(gil_n > 2600 && items > 0, "{gil_n} {items}");
        // A coffer with a map gives it first, then loot.
        let kuftal = container(174, 0x010a_e180).unwrap();
        assert_eq!(kuftal.reward(false, 7), Reward::Map(421));
        assert_ne!(kuftal.reward(true, 7), Reward::Map(421));
    }
}
