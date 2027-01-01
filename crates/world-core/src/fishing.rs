//! re878: fishing (LandSandBoat's rules and data; the fight is ENGINE).
//!
//! Data (GPL, `content/lsb/`, derived copies of LandSandBoat data only;
//! `<work-dir>/re878/tools/write_fishing.py`):
//! - `fishing-fish.tsv`: `fishing_fish` (fish and fished-up items, not
//!   disabled) with `item_basic`'s stack, BaseSell and flags.
//! - `fishing-rods.tsv`, `fishing-baits.tsv`, `fishing-affinity.tsv`,
//!   `fishing-broken-rods.tsv`: `fishing_rod`, `fishing_bait`,
//!   `fishing_bait_affinity` and the broken rods a rod break leaves.
//! - `fishing-zones.tsv`, `fishing-areas.tsv`, `fishing-catch.tsv`,
//!   `fishing-groups.tsv`: the zones with a catch list (difficulty, city
//!   type, the dialog table's first fishing line), their areas (whole zone,
//!   cylinder or polygon), each area's group and each group's catches.
//! - `fishing-shops.tsv`: the shops and fishing guilds selling rods and
//!   bait (literal shop stock; guild stock at its buy curve).
//!
//! Rules (LandSandBoat `fishingutils.cpp`, used as a reference only; its
//! settings at their defaults, `FISHING_SKILL_MULTIPLIER` 1.0):
//! - Casting needs a rod (range) and bait or a lure (ammo) and an area of
//!   the zone that holds the player ([`area_at`]); the wait before the
//!   check is [`hook_wait`] seconds (13, -4 at a new or full moon, -1 at
//!   05:00 and 17:00, at least 7).
//! - The check ([`check`]): the fish of the area's group the bait has an
//!   affinity for, each at [`hook_chance`] (moon, hour and month patterns,
//!   bait power, level and rod-size penalties, rarity; 20-120), the area's
//!   items at their rarity, against the moon-weighted fish / item / no-catch
//!   pools (city zones weigh fewer fish, more items and more misses). The
//!   hooked catch carries LandSandBoat's stamina, regen, movement, attack,
//!   heal, arrow delay, time limit and gold-arrow chance, and the outcome
//!   rolled at the bite ([`Outcome`]: lands, lost (too small, too big, lack
//!   of skill), line snaps, rod breaks) with its warning ([`Sense`]).
//! - A landed fish (not an item) may raise Fishing ([`skill_up`]): only
//!   from a fish above the angler's level and at most 50 over; the chance
//!   is a normal curve peaking 11 levels above, plus a low-level bonus,
//!   less a high-level penalty (at least 4), against a roll of 90 (-10
//!   outside cities, -(20 - level / 3) under level 50); 0.1, or 1/8 of the
//!   time up to 0.1-0.3 by the level gap; capped by the rank
//!   (`crafting::rank_cap`). ENGINE: the Settings > Gameplay skill-up rate
//!   multiplies the chance (as for crafts).
//! - Bait is spent on a catch, a loss or giving up a hooked fish (a lure,
//!   stack 1, is kept unless the line snaps); an item catch keeps it. A rod
//!   break turns a breakable rod into its broken rod.
//!
//! ENGINE (no retail counterpart in this single-player engine):
//! - The **fight** ([`Fight`]) is the retail client's mini-game, authored:
//!   the fish's stamina gauge, arrows (left / right, gold at the hook's
//!   gold-arrow chance) to answer within the arrow window (its delay), the
//!   fish's regen draining or restoring stamina over time and its heal on a
//!   wrong or missed arrow, a time limit (the hook's).
//! - The **fishing creel** ([`Creel`]) holds the fishing items outside the
//!   engine catalog and the crafting satchel (by LandSandBoat id), so no
//!   save field changes; it rides in the `.fishing` sidecar with the
//!   equipped rod and bait ([`Record`]). Catalog items go to the bag and
//!   the crafting items to the crafting satchel (so Cooking takes them and
//!   the fishing rank tests take fish).
//! - The rod and bait are the fishing gear of [`Record`] (the range and
//!   ammo of the fishing set), chosen in the Fishing menu: a rod or bait
//!   outside the catalog cannot sit in the saved loadout.
//! - **Fishing supplies**: the rods and bait the zone's shops and guild sell
//!   (`fishing-shops.tsv`, guild hours kept, not the guild holiday), bought
//!   from the Fishing menu; creel items sell for BaseSell.
//! - re916 ([`extras`]): monsters on the line, the fishing attire and the
//!   daily catch limit (Settings > Gameplay, off by default).
//! - Not kept: chests on the line (LandSandBoat fishes one up only in a
//!   quest), fish and items that need a key item or a quest, weather (no
//!   rain bonus), fishing contests, legendary-fish quests. The moon cycle
//!   counts from the engine's own calendar epoch (LandSandBoat's 84-day
//!   cycle and phase formula).

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

#[path = "fishing_extras.rs"]
pub mod extras;
pub use extras::{
    all_gear, all_mobs, gear, jst_day, mob, zone_mobs, Angling, Attire, FatigueLimit, FishMob,
    Gear, Slot,
};

pub const FISH_SOURCE: &str = include_str!("../content/lsb/fishing-fish.tsv");
pub const RODS_SOURCE: &str = include_str!("../content/lsb/fishing-rods.tsv");
pub const BAITS_SOURCE: &str = include_str!("../content/lsb/fishing-baits.tsv");
pub const AFFINITY_SOURCE: &str = include_str!("../content/lsb/fishing-affinity.tsv");
pub const BROKEN_SOURCE: &str = include_str!("../content/lsb/fishing-broken-rods.tsv");
pub const ZONES_SOURCE: &str = include_str!("../content/lsb/fishing-zones.tsv");
pub const AREAS_SOURCE: &str = include_str!("../content/lsb/fishing-areas.tsv");
pub const CATCH_SOURCE: &str = include_str!("../content/lsb/fishing-catch.tsv");
pub const GROUPS_SOURCE: &str = include_str!("../content/lsb/fishing-groups.tsv");
pub const SHOPS_SOURCE: &str = include_str!("../content/lsb/fishing-shops.tsv");

/// ENGINE: kinds the creel holds and the most of one kind.
pub const CREEL_KINDS: usize = 240;
pub const CREEL_STACK: u16 = 9999;
/// Engine ticks per real second.
pub const TICKS_PER_SECOND: u64 = 60;

const RARE: u32 = 0x8000;
const NOSALE: u32 = 0x1000;

/// Where the engine keeps a fishing item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    /// An engine catalog item (`inventory::Item`).
    Bag,
    /// A crafting item outside the catalog (`crafting::Satchel`).
    Craft,
    /// ENGINE: the fishing creel ([`Creel`]).
    Creel,
}

/// A fishing item's name and value (`item_basic`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: u16,
    pub name: String,
    pub stack: u16,
    pub sell: u32,
    pub flags: u32,
    pub store: Store,
}

impl ItemInfo {
    pub fn rare(&self) -> bool {
        self.flags & RARE != 0
    }
    /// ENGINE: what the fishing supplies pay for one creel item.
    pub fn sell_price(&self) -> Option<u32> {
        (self.store == Store::Creel && self.sell > 0 && self.flags & NOSALE == 0)
            .then_some(self.sell)
    }
}

/// One `fishing_fish` row: a fish, or an item (`item`) fished up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fish {
    pub id: u16,
    /// The fish's level.
    pub skill: u8,
    pub difficulty: u8,
    pub delay: u8,
    pub movement: u8,
    pub min_length: u16,
    pub max_length: u16,
    pub ranking: u8,
    /// 0 small, 1 large.
    pub size: u8,
    pub water: u8,
    pub flags: u32,
    pub hour: u8,
    pub moon: u8,
    pub month: u8,
    pub legendary: bool,
    pub legendary_flags: u32,
    pub item: bool,
    pub max_hook: u8,
    pub rarity: u16,
    pub key_item: u16,
    pub quest_only: bool,
    pub info: ItemInfo,
}

impl Fish {
    /// Whether the engine can hook it (no key item or quest kept).
    pub fn kept(&self) -> bool {
        self.key_item == 0 && !self.quest_only
    }
}

/// One `fishing_rod` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rod {
    pub id: u16,
    pub material: u8,
    pub size: u8,
    pub flags: u32,
    pub min_rank: u16,
    pub max_rank: u16,
    pub attack: u8,
    pub lgd_attack: u8,
    pub recovery: u8,
    pub time: u8,
    pub lgd_time: u8,
    pub sm_delay: u8,
    pub sm_move: u8,
    pub lg_delay: u8,
    pub lg_move: u8,
    pub multiplier: u8,
    pub breakable: bool,
    pub broken: u16,
    pub mmm: bool,
    pub legendary: bool,
    pub info: ItemInfo,
}

/// One `fishing_bait` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bait {
    pub id: u16,
    /// 0 bait (spent), 1 lure (kept), 2 special.
    pub kind: u8,
    pub max_hook: u8,
    pub losable: bool,
    pub flags: u32,
    pub mmm: bool,
    pub rank_mod: u8,
    pub info: ItemInfo,
}

impl Bait {
    pub fn lure(&self) -> bool {
        self.kind == 1
    }
}

/// A fishing area's bounds (LandSandBoat's server frame: y grows down).
#[derive(Clone, Debug, PartialEq)]
pub enum Bound {
    Zone,
    Cylinder {
        center: [f32; 3],
        radius: f32,
        height: f32,
    },
    Polygon {
        /// (x, z) vertices.
        points: Vec<[f32; 2]>,
        center_y: f32,
        height: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub zone: u16,
    pub id: u8,
    pub bound: Bound,
    pub name: String,
}

impl Area {
    /// LandSandBoat `isInsideCylinder` / `isInsidePoly` (the polygon by an
    /// ordinary even-odd ray test).
    pub fn holds(&self, p: [f32; 3]) -> bool {
        match &self.bound {
            Bound::Zone => true,
            Bound::Cylinder {
                center,
                radius,
                height,
            } => {
                let half = (height / 2.).floor();
                if p[1] < center[1] - half || p[1] > center[1] + half {
                    return false;
                }
                let dx = (p[0] - center[0]).abs();
                let dz = (p[2] - center[2]).abs();
                if dx > *radius || dz > *radius {
                    return false;
                }
                dx + dz <= *radius || dx * dx + dz * dz <= radius * radius
            }
            Bound::Polygon {
                points,
                center_y,
                height,
            } => {
                let half = (height / 2.).floor();
                if p[1] < center_y - half || p[1] > center_y + half || points.len() < 3 {
                    return false;
                }
                let mut inside = false;
                let mut j = points.len() - 1;
                for i in 0..points.len() {
                    let (a, b) = (points[i], points[j]);
                    if (a[1] > p[2]) != (b[1] > p[2])
                        && p[0] < (b[0] - a[0]) * (p[2] - a[1]) / (b[1] - a[1]) + a[0]
                    {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            }
        }
    }
    /// Whether the area spans the whole zone (no bound of its own).
    pub fn whole_zone(&self) -> bool {
        self.bound == Bound::Zone
    }
}

/// A zone with a catch list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneInfo {
    pub zone: u16,
    pub difficulty: u8,
    pub city: bool,
    /// The zone dialog table's first fishing line (0 unknown).
    pub message_offset: u16,
    pub name: String,
}

/// A shop or guild row selling a rod or bait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopRow {
    pub zone: u16,
    pub npc: String,
    pub guild: bool,
    /// Guild hours (Vana'diel hours, open <= hour < close).
    pub hours: Option<(u8, u8)>,
    pub item: u16,
    pub price: u32,
}

impl ShopRow {
    pub fn open_at(&self, hour: u8) -> bool {
        self.hours.is_none_or(|(o, c)| hour >= o && hour < c)
    }
}

fn rows(src: &str) -> impl Iterator<Item = Vec<&str>> {
    src.lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| l.split('\t').collect())
}

fn num<T: std::str::FromStr>(c: &[&str], i: usize) -> T {
    c[i].parse()
        .unwrap_or_else(|_| panic!("fishing table column {i}: {c:?}"))
}

fn info(c: &[&str], at: usize) -> ItemInfo {
    ItemInfo {
        id: num(c, 0),
        name: c[at].to_string(),
        stack: num::<u16>(c, at + 1).max(1),
        sell: num(c, at + 2),
        flags: num(c, at + 3),
        store: match c[at + 4] {
            "bag" => Store::Bag,
            "craft" => Store::Craft,
            "creel" => Store::Creel,
            s => panic!("fishing store {s}"),
        },
    }
}

struct Tables {
    fish: BTreeMap<u16, Fish>,
    rods: BTreeMap<u16, Rod>,
    baits: BTreeMap<u16, Bait>,
    broken: BTreeMap<u16, ItemInfo>,
    affinity: HashMap<(u16, u16), u8>,
    zones: BTreeMap<u16, ZoneInfo>,
    areas: BTreeMap<u16, Vec<Area>>,
    catch: HashMap<(u16, u8), u16>,
    groups: BTreeMap<u16, Vec<(u16, u16)>>,
    shops: Vec<ShopRow>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let fish = rows(FISH_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 26, "fishing-fish.tsv row {c:?}");
                let f = Fish {
                    id: num(&c, 0),
                    skill: num(&c, 1),
                    difficulty: num(&c, 2),
                    delay: num(&c, 3),
                    movement: num(&c, 4),
                    min_length: num(&c, 5),
                    max_length: num(&c, 6),
                    ranking: num(&c, 7),
                    size: num(&c, 8),
                    water: num(&c, 9),
                    flags: num(&c, 10),
                    hour: num(&c, 11),
                    moon: num(&c, 12),
                    month: num(&c, 13),
                    legendary: c[14] == "1",
                    legendary_flags: num(&c, 15),
                    item: c[16] == "1",
                    max_hook: num(&c, 17),
                    rarity: num(&c, 18),
                    key_item: num(&c, 19),
                    quest_only: c[20] == "1",
                    info: info(&c, 21),
                };
                (f.id, f)
            })
            .collect();
        let rods = rows(RODS_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 25, "fishing-rods.tsv row {c:?}");
                let r = Rod {
                    id: num(&c, 0),
                    material: num(&c, 1),
                    size: num(&c, 2),
                    flags: num(&c, 3),
                    min_rank: num(&c, 4),
                    max_rank: num(&c, 5),
                    attack: num(&c, 6),
                    lgd_attack: num(&c, 7),
                    recovery: num(&c, 8),
                    time: num(&c, 9),
                    lgd_time: num(&c, 10),
                    sm_delay: num(&c, 11),
                    sm_move: num(&c, 12),
                    lg_delay: num(&c, 13),
                    lg_move: num(&c, 14),
                    multiplier: num(&c, 15),
                    breakable: c[16] == "1",
                    broken: num(&c, 17),
                    mmm: c[18] == "1",
                    legendary: c[19] == "1",
                    info: info(&c, 20),
                };
                (r.id, r)
            })
            .collect();
        let baits = rows(BAITS_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 12, "fishing-baits.tsv row {c:?}");
                let b = Bait {
                    id: num(&c, 0),
                    kind: num(&c, 1),
                    max_hook: num(&c, 2),
                    losable: c[3] == "1",
                    flags: num(&c, 4),
                    mmm: c[5] == "1",
                    rank_mod: num(&c, 6),
                    info: info(&c, 7),
                };
                (b.id, b)
            })
            .collect();
        let broken = rows(BROKEN_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 6, "fishing-broken-rods.tsv row {c:?}");
                (num(&c, 0), info(&c, 1))
            })
            .collect();
        let affinity = rows(AFFINITY_SOURCE)
            .map(|c| ((num(&c, 0), num(&c, 1)), num(&c, 2)))
            .collect();
        let zones = rows(ZONES_SOURCE)
            .map(|c| {
                let z = ZoneInfo {
                    zone: num(&c, 0),
                    difficulty: num(&c, 1),
                    city: c[2] == "1",
                    message_offset: num(&c, 3),
                    name: c[4].replace('_', " "),
                };
                (z.zone, z)
            })
            .collect();
        let mut areas: BTreeMap<u16, Vec<Area>> = BTreeMap::new();
        for c in rows(AREAS_SOURCE) {
            assert_eq!(c.len(), 10, "fishing-areas.tsv row {c:?}");
            let zone: u16 = num(&c, 0);
            let height: f32 = num(&c, 3);
            // LandSandBoat loads the radius into a byte.
            let radius = f32::from(num::<u16>(&c, 4) as u8);
            let center = [num(&c, 5), num(&c, 6), num(&c, 7)];
            let bound = match num::<u8>(&c, 2) {
                1 => Bound::Cylinder {
                    center,
                    radius,
                    height,
                },
                2 => Bound::Polygon {
                    points: c[8]
                        .split(';')
                        .map(|p| {
                            let v: Vec<f32> = p.split(':').map(|v| v.parse().unwrap()).collect();
                            [v[0], v[2]]
                        })
                        .collect(),
                    center_y: center[1],
                    height,
                },
                _ => Bound::Zone,
            };
            areas.entry(zone).or_default().push(Area {
                zone,
                id: num(&c, 1),
                bound,
                name: c[9].to_string(),
            });
        }
        let catch = rows(CATCH_SOURCE)
            .map(|c| ((num(&c, 0), num(&c, 1)), num(&c, 2)))
            .collect();
        let mut groups: BTreeMap<u16, Vec<(u16, u16)>> = BTreeMap::new();
        for c in rows(GROUPS_SOURCE) {
            groups
                .entry(num(&c, 0))
                .or_default()
                .push((num(&c, 1), num(&c, 2)));
        }
        let shops = rows(SHOPS_SOURCE)
            .map(|c| ShopRow {
                zone: num(&c, 0),
                npc: c[1].to_string(),
                guild: c[2] == "guild",
                hours: (c[3] != "-").then(|| (num(&c, 3), num(&c, 4))),
                item: num(&c, 5),
                price: num(&c, 6),
            })
            .collect();
        Tables {
            fish,
            rods,
            baits,
            broken,
            affinity,
            zones,
            areas,
            catch,
            groups,
            shops,
        }
    })
}

pub fn fish(id: u16) -> Option<&'static Fish> {
    tables().fish.get(&id)
}
pub fn all_fish() -> impl Iterator<Item = &'static Fish> {
    tables().fish.values()
}
pub fn rod(id: u16) -> Option<&'static Rod> {
    tables().rods.get(&id)
}
pub fn rods() -> impl Iterator<Item = &'static Rod> {
    tables().rods.values()
}
/// re882: `fishing-rod-models.tsv` (LandSandBoat `item_equipment.MId`).
pub const ROD_MODELS_SOURCE: &str = include_str!("../content/lsb/fishing-rod-models.tsv");
fn rod_model_table() -> &'static BTreeMap<u16, u16> {
    static T: OnceLock<BTreeMap<u16, u16>> = OnceLock::new();
    T.get_or_init(|| {
        rows(ROD_MODELS_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 3, "fishing-rod-models.tsv row {c:?}");
                (num(&c, 0), num(&c, 1))
            })
            .collect()
    })
}
/// re882: a rod's model: the offset into the body's fishing model table
/// of the owned client (asset-cache `fishing_motions`).
pub fn rod_model(id: u16) -> Option<u16> {
    rod_model_table().get(&id).copied()
}
/// re882: every rod model of the rod table (sorted, once each).
pub fn rod_models() -> Vec<u16> {
    let mut v: Vec<u16> = rod_model_table().values().copied().collect();
    v.sort_unstable();
    v.dedup();
    v
}
pub fn bait(id: u16) -> Option<&'static Bait> {
    tables().baits.get(&id)
}
pub fn baits() -> impl Iterator<Item = &'static Bait> {
    tables().baits.values()
}
/// Any fishing item: a fish or fished-up item, a rod, bait or a broken rod.
pub fn item(id: u16) -> Option<&'static ItemInfo> {
    let t = tables();
    t.fish
        .get(&id)
        .map(|f| &f.info)
        .or_else(|| t.rods.get(&id).map(|r| &r.info))
        .or_else(|| t.baits.get(&id).map(|b| &b.info))
        .or_else(|| t.broken.get(&id))
}
/// A fishing item's name; another item's crafting name or its id.
pub fn item_name(id: u16) -> String {
    item(id)
        .or_else(|| gear(id).filter(|g| !g.craft).map(|g| &g.info))
        .map_or_else(|| crate::crafting::item_name(id), |i| i.name.clone())
}
/// Whether `id` is kept in the creel.
pub fn creel_item(id: u16) -> bool {
    item(id).is_some_and(|i| i.store == Store::Creel)
}
/// The bait's affinity power for the fish (0 none, 1 rare .. 3 common).
pub fn affinity(bait: u16, fish: u16) -> u8 {
    tables().affinity.get(&(bait, fish)).copied().unwrap_or(0)
}
pub fn zone(zone: u16) -> Option<&'static ZoneInfo> {
    tables().zones.get(&zone)
}
pub fn areas(zone: u16) -> &'static [Area] {
    tables().areas.get(&zone).map_or(&[], |v| v.as_slice())
}
/// LandSandBoat `GetFishingArea`: the first area (in area order) of the
/// zone holding `p` (server frame), among the areas with a catch list.
pub fn area_at(zone: u16, p: [f32; 3]) -> Option<&'static Area> {
    let t = tables();
    t.zones.get(&zone)?;
    areas(zone)
        .iter()
        .find(|a| t.catch.contains_key(&(zone, a.id)) && a.holds(p))
}
/// The engine world position as LandSandBoat's server frame.
pub fn server_frame(world: glam::Vec3) -> [f32; 3] {
    [world.x, -world.y, world.z]
}
/// The catches of an area's group: (fish id, group rarity).
pub fn catches(zone: u16, area: u8) -> &'static [(u16, u16)] {
    let t = tables();
    t.catch
        .get(&(zone, area))
        .and_then(|g| t.groups.get(g))
        .map_or(&[], |v| v.as_slice())
}
/// The rods and bait the zone's shops and guild sell (cheapest first per
/// item).
pub fn shops(zone: u16) -> Vec<&'static ShopRow> {
    let mut v: Vec<&ShopRow> = tables().shops.iter().filter(|s| s.zone == zone).collect();
    v.sort_by_key(|s| (s.item, s.price));
    v.dedup_by_key(|s| s.item);
    v
}

/// The deterministic random state (xorshift64*), kept in [`Record`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rng(pub u64);

impl Rng {
    pub fn unit(&mut self) -> f64 {
        if self.0 == 0 {
            self.0 = 0x2545_f491_4f6c_dd1d;
        }
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// `xirand::GetRandomNumber(n)`: `0..n` (0 when n is 0).
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        ((self.unit() * f64::from(n)) as u32).min(n - 1)
    }
    /// `xirand::GetRandomNumber(lo, hi)`: `lo..hi` (lo when hi <= lo).
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + self.below((hi - lo) as u32) as i32
    }
    pub fn float(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit() as f32
    }
}

/// The calendar a cast sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sky {
    pub hour: u8,
    /// 1..=12.
    pub month: u8,
    /// The moon's phase percent (0 new .. 100 full).
    pub moon: u8,
    /// 0 neither, 1 waning, 2 waxing (LandSandBoat `get_direction`).
    pub direction: u8,
}

impl Sky {
    /// ENGINE epoch: the engine calendar's day count stands for
    /// LandSandBoat's (`(days + 26) % 84`).
    pub fn from_clock(clock: crate::clock::WorldClock) -> Self {
        let minutes = clock.ticks() / crate::clock::TICKS_PER_MINUTE;
        let days = minutes / 1440;
        let t = clock.calendar();
        let m = ((days + 26) % 84) as f64;
        let moon = if m >= 42. {
            (100. * ((m - 42.) / 42.)).round()
        } else {
            (100. * (1. - m / 42.)).round()
        } as u8;
        let direction = if m == 42. || m == 0. {
            0
        } else if m < 42. {
            1
        } else {
            2
        };
        Self {
            hour: (t.game_minute / 60) as u8,
            month: t.month,
            moon,
            direction,
        }
    }
    /// LandSandBoat `GetMoonPhase`: 0 new .. 4 full .. 7 waning crescent.
    pub fn phase(&self) -> u8 {
        let (p, d) = (self.moon, self.direction);
        if p <= 5 || (p <= 10 && d == 1) {
            0
        } else if (7..=38).contains(&p) && d == 2 {
            1
        } else if (40..=55).contains(&p) && d == 2 {
            2
        } else if (57..=88).contains(&p) && d == 2 {
            3
        } else if p >= 95 || (p >= 90 && d == 2) {
            4
        } else if (62..=93).contains(&p) && d == 1 {
            5
        } else if (45..=60).contains(&p) && d == 1 {
            6
        } else if (12..43).contains(&p) && d == 1 {
            7
        } else {
            0
        }
    }
    /// The phase's name (retail wording).
    pub fn phase_name(&self) -> &'static str {
        [
            "New Moon",
            "Waxing Crescent",
            "First Quarter",
            "Waxing Gibbous",
            "Full Moon",
            "Waning Gibbous",
            "Last Quarter",
            "Waning Crescent",
        ][usize::from(self.phase())]
    }
}

fn cos_pattern(a: f32, b: f32, x: f32) -> f32 {
    (0.5 * (a * x + b).cos() + 0.5).clamp(0., 1.)
}
fn hour_pattern(p: u8, x: f32) -> f32 {
    match p {
        1 => cos_pattern(0.82, 0.16, x),
        2 => cos_pattern(0.60, 3.50, x),
        3 => cos_pattern(0.53, 0.00, x),
        _ => cos_pattern(0.23, 3.53, x),
    }
}
/// `MOONPATTERN_1..5` (pattern 4 keeps LandSandBoat's literal 3.14).
#[allow(clippy::approx_constant)]
fn moon_pattern(p: u8, x: f32) -> f32 {
    match p {
        1 => cos_pattern(1.75, 0.10, x),
        2 => cos_pattern(1.75, 3.30, x),
        3 => (1. - x / 7.).clamp(0., 1.),
        4 => cos_pattern(0.90, 3.14, x),
        _ => cos_pattern(0.90, 0.00, x),
    }
}
fn month_pattern(p: u8, x: f32) -> f32 {
    let (a, b) = match p {
        1 => (0.40, -1.60),
        2 => (0.60, -1.00),
        3 => (0.50, 3.05),
        4 => (1.04, 0.00),
        5 => (0.40, 3.50),
        6 => (0.90, -2.00),
        7 => (0.49, 1.63),
        8 => (1.04, -2.60),
        9 => (0.49, -1.25),
        _ => (0.50, 0.53),
    };
    cos_pattern(a, b, x)
}

/// `GetMonthlyTidalInfluence` (0.25 - 1.25).
pub fn month_modifier(fish: &Fish, sky: Sky) -> f32 {
    let m = f32::from(sky.month.saturating_sub(1));
    let v = if (1..=10).contains(&fish.month) {
        month_pattern(fish.month, m)
    } else {
        0.5
    };
    v + 0.25
}
/// `GetHourlyModifier` (0.25 - 1.25).
pub fn hour_modifier(fish: &Fish, sky: Sky) -> f32 {
    let h = sky.hour;
    let x = f32::from(h);
    let v = match fish.hour {
        1 => hour_pattern(1, x),
        2 if h != 5 && h != 17 => 1.0,
        3 if h == 5 || h == 17 => 1.0,
        4 if !(4..=19).contains(&h) => 1.0,
        5 => hour_pattern(2, x),
        6 => hour_pattern(3, x),
        7 => hour_pattern(4, x),
        _ => 0.5,
    };
    v + 0.25
}
/// `GetMoonModifier` (0.25 - 1.25).
pub fn moon_modifier(fish: &Fish, sky: Sky) -> f32 {
    let v = if (1..=5).contains(&fish.moon) {
        moon_pattern(fish.moon, f32::from(sky.phase()))
    } else {
        1.0
    };
    v + 0.25
}

/// `GetHookTime`: the seconds before the check.
pub fn hook_wait(sky: Sky) -> u8 {
    hook_wait_in(sky, Attire::default())
}
/// re916: [`hook_wait`] in `attire` (the Fisher's Rope takes a second).
pub fn hook_wait_in(sky: Sky, attire: Attire) -> u8 {
    let mut wait = 13u8;
    if attire.quick_wait() {
        wait -= 1;
    }
    if matches!(sky.phase(), 0 | 4) {
        wait -= 4;
    }
    if sky.hour == 5 || sky.hour == 17 {
        wait -= 1;
    }
    wait.max(7)
}

/// `CalculateHookChance` (20 - 120).
pub fn hook_chance(skill: u8, fish: &Fish, bait: &Bait, rod: &Rod, sky: Sky) -> u16 {
    let modifier = ((moon_modifier(fish, sky) * 3.)
        + (hour_modifier(fish, sky) * 2.)
        + month_modifier(fish, sky))
        / 3.;
    let mut chance = (25. * modifier.max(0.)).floor() as i32;
    let lure = bait.lure();
    chance += match affinity(bait.id, fish.id) {
        1 => {
            if lure {
                30
            } else {
                35
            }
        }
        2 => {
            if lure {
                60
            } else {
                65
            }
        }
        3 => {
            if lure {
                75
            } else {
                80
            }
        }
        _ => 0,
    };
    if fish.skill > skill {
        chance -= ((f32::from(fish.skill - skill) * 0.25).floor() as i32).clamp(0, chance);
    }
    if i32::from(skill) - 10 > i32::from(fish.skill) {
        let d = i32::from(skill) - 10 - i32::from(fish.skill);
        chance -= ((d as f32 * 0.15).floor() as i32).clamp(0, chance);
    }
    if !rod.legendary {
        if fish.size < rod.size {
            chance -= 3.min(chance);
        } else if rod.size < fish.size {
            chance -= 5.min(chance);
        }
    }
    if bait.flags & 0x40 != 0 && fish.flags & 0x01 != 0 {
        chance += 50;
    }
    if fish.rarity < 1000 {
        chance = (chance as f32 * (f32::from(fish.rarity) / 1000.)).floor() as i32;
    }
    chance.clamp(20, 120) as u16
}

/// `CalculateStamina`.
pub fn stamina(skill: i32, count: u8, rng: &mut Rng) -> u16 {
    let multiplier = 1.0 + 0.1 * f32::from(count.saturating_sub(1));
    let modified = (multiplier * skill as f32).floor() as i32;
    let r = rng.range(95, 105);
    (r * ((modified + 36) / 2)).max(1) as u16
}
/// `CalculateAttack`.
pub fn attack(legendary: bool, difficulty: u8, rod: &Rod) -> u16 {
    let bonus = if legendary { rod.lgd_attack } else { 0 };
    (f32::from(difficulty) * ((f32::from(rod.attack) + f32::from(bonus)) / 100.) * 20.).floor()
        as u16
}
/// `CalculateHeal`.
pub fn heal(legendary: bool, difficulty: u8, rod: &Rod) -> u16 {
    let a = attack(legendary, difficulty, rod);
    ((f32::from(a) / 20.) * (f32::from(rod.recovery) / 100.)).floor() as u16 * 10
}

pub(crate) const EBISU: u16 = 17011;
pub(crate) const EBISU_1: u16 = 19321;
pub(crate) const LU_SHANG: u16 = 17386;
pub(crate) const LU_SHANG_1: u16 = 19320;

/// `CalculateRegen` (fish and items; 128 neutral, 0 - 182).
pub fn regen(skill: u8, rod: &Rod, item: bool, size: u8, catch_skill: u8, legendary: bool) -> u8 {
    let mut regen: i32 = 128;
    let (drain, rise) = (12, 24);
    let ebisu = rod.id == EBISU || rod.id == EBISU_1;
    let lu = rod.id == LU_SHANG || rod.id == LU_SHANG_1;
    let regen_mod = if rod.id == EBISU { 11 } else { 0 };
    if size > 0 && rod.id != EBISU {
        regen += 1;
    }
    if (lu || ebisu) && legendary {
        regen -= if lu { 1 } else { 2 };
    }
    let (s, c) = (i32::from(skill), i32::from(catch_skill));
    if c <= s + regen_mod - drain {
        let div = if lu {
            1.4
        } else if ebisu {
            1.3
        } else {
            1.5
        };
        regen -= (1 + (((s + regen_mod) - drain - c) as f32 / div).floor() as i32).min(regen);
    }
    if !item && c - regen_mod >= s + rise {
        let mult = if lu {
            0.45
        } else if ebisu {
            0.4
        } else {
            0.5
        };
        regen += 1 + ((c - regen_mod - (s + rise)) as f32 * mult).floor() as i32;
    }
    regen.clamp(0, 182) as u8
}
/// `CalculateHookTime`: the fight's time limit in seconds.
pub fn time_limit(legendary: bool, legendary_flags: u32, size: u8, rod: &Rod) -> u8 {
    let mut t = i32::from(rod.time);
    if (size == 1 && rod.flags & 0x02 != 0) || (size == 0 && rod.flags & 0x01 != 0) {
        t -= 10;
    }
    if legendary && rod.flags & 0x04 != 0 {
        t += 10;
    }
    if legendary {
        if legendary_flags & 0x02 != 0 || (legendary_flags & 0x04 != 0 && rod.id == EBISU) {
            t += i32::from(rod.lgd_time);
        }
        if legendary_flags & 0x01 != 0 {
            t -= i32::from(rod.time / 2);
        }
        if legendary_flags & 0x08 != 0 {
            t += i32::from(rod.multiplier & 10);
        }
    }
    t.clamp(1, 255) as u8
}
/// `CalculateDelay` (at most 15).
pub fn arrow_delay(base: u8, size: u8, rod: &Rod, count: u8) -> u8 {
    let m = 1.0 + 0.1 * (f32::from(count) - 1.0);
    let d = (f32::from(base) * m).floor() as u16
        + u16::from(if size == 0 {
            rod.sm_delay
        } else {
            rod.lg_delay
        });
    d.min(15) as u8
}
/// `CalculateMovement` (at most 15).
pub fn movement(base: u8, size: u8, rod: &Rod, count: u8) -> u8 {
    let m = 1.0 + 0.1 * (f32::from(count) - 1.0);
    let d = (f32::from(base) * m).floor() as u16
        + u16::from(if size == 0 { rod.sm_move } else { rod.lg_move });
    d.min(15) as u8
}

/// Why a hooked catch gets away (LandSandBoat `FISHINGFAILTYPE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// "You lost your catch."
    Plain,
    TooSmall,
    LowSkill,
    TooBig,
}

/// What a landed fight turns into (rolled at the bite).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Lands,
    Lost(Lost),
    LineSnaps,
    RodBreaks,
}

/// `CalculateLoseChance`: the reason and percent.
pub fn lose_chance(
    item: bool,
    skill: u8,
    level: u8,
    size: u8,
    ranking: u8,
    rod: &Rod,
) -> Option<(Lost, u8)> {
    let (mut too_big, mut too_small, mut low) = (0i32, 0i32, 0i32);
    if !rod.legendary {
        if size > rod.size && u16::from(ranking) > rod.max_rank {
            too_big = (50 - (i32::from(skill) - i32::from(level))).clamp(0, 50);
        } else if size < rod.size {
            too_small = ((f32::from(level) * 1.8).floor() as i32).min(90);
        }
    }
    if !item && i32::from(skill) + 7 < i32::from(level) {
        let diff = i32::from(level) - (i32::from(skill) + 7);
        low = (diff as f32 * 0.8).floor() as i32;
        if i32::from(skill) + 50 <= i32::from(level) {
            low = 100;
        }
    }
    if too_big > 0 && too_big > low {
        Some((Lost::TooBig, too_big as u8))
    } else if too_small > 0 && too_small > low {
        Some((Lost::TooSmall, too_small.min(100) as u8))
    } else if !item && low > 0 {
        Some((Lost::LowSkill, low.min(100) as u8))
    } else {
        None
    }
}
/// `CalculateSnapChance`: percent.
pub fn snap_chance(size: u8, legendary: bool, ranking: u8, rod: &Rod) -> u8 {
    let mut penalty = 0i32;
    let mut bonus = 0i32;
    if !rod.legendary && size > rod.size {
        penalty = 2;
    }
    if legendary {
        if !rod.legendary {
            penalty += 3;
        } else {
            bonus = 1;
        }
    }
    let durability = i32::from(rod.max_rank) + bonus - penalty;
    if i32::from(ranking) > durability {
        ((i32::from(ranking) - durability) * 19).min(55) as u8
    } else {
        0
    }
}
/// `CalculateBreakChance`: percent.
pub fn break_chance(size: u8, legendary: bool, ranking: u8, rod: &Rod) -> u8 {
    if !rod.breakable {
        return 0;
    }
    let mut bonus = 0i32;
    let mut penalty = 0i32;
    if !rod.legendary && size > rod.size {
        penalty = 2;
    } else if rod.legendary && size == 1 {
        bonus = 1;
    }
    if !rod.legendary && legendary {
        penalty = 5;
    }
    let max = i32::from(rod.max_rank) + bonus;
    if i32::from(ranking) > max {
        (((i32::from(ranking) - max) + penalty) * 10).min(20) as u8
    } else {
        0
    }
}

/// The feeling after the bite (LandSandBoat `FISHINGSENSETYPE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sense {
    Good,
    Bad,
    Terrible,
    NoSkill,
    NoSkillSure,
    NoSkillPositive,
    /// The pull of this fish.
    Keen(u16),
    Epic,
}

/// What took the hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catch {
    Fish {
        id: u16,
        count: u8,
    },
    Item {
        id: u16,
    },
    /// re916: a monster ([`FishMob`], its entity id).
    Monster {
        id: u32,
    },
}

impl Catch {
    /// The fish or item (0 for a monster).
    pub fn id(self) -> u16 {
        match self {
            Catch::Fish { id, .. } | Catch::Item { id } => id,
            Catch::Monster { .. } => 0,
        }
    }
    pub fn count(self) -> u8 {
        match self {
            Catch::Fish { count, .. } => count,
            Catch::Item { .. } | Catch::Monster { .. } => 1,
        }
    }
    /// re916: the monster on the line.
    pub fn monster(self) -> Option<u32> {
        match self {
            Catch::Monster { id } => Some(id),
            _ => None,
        }
    }
    /// The hook line's kind ([`Event::Hooked`]): 0 a small fish, 1 a large
    /// one, 2 an item, 3 (re916) a monster.
    pub fn hooked_kind(self, size: u8) -> u8 {
        match self {
            Catch::Fish { .. } => size.min(1),
            Catch::Item { .. } => 2,
            Catch::Monster { .. } => 3,
        }
    }
}

/// A hooked catch: LandSandBoat's `fishresponse_t` without the chest
/// fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hook {
    pub catch: Catch,
    pub level: u8,
    pub size: u8,
    pub legendary: bool,
    pub stamina: u16,
    pub regen: u8,
    pub movement: u8,
    pub attack: u16,
    pub heal: u16,
    pub delay: u8,
    /// Seconds.
    pub time_limit: u8,
    pub sense: Sense,
    /// Gold-arrow chance (percent).
    pub special: u16,
    pub outcome: Outcome,
    /// Large fish: length (ilms) and weight (ponzes).
    pub length: u16,
    pub weight: u16,
}

impl Hook {
    pub fn large(&self) -> bool {
        self.size == 1
    }
}

/// `CalculateBigFishStats`: length, weight, epic.
pub fn big_fish(min: u16, max: u16, rng: &mut Rng) -> (u16, u16, bool) {
    if max <= 1 {
        return (0, 0, false);
    }
    let w = rng.float(4.65, 5.15);
    let a = rng.range(i32::from(min), i32::from(max));
    let b = rng.range(i32::from(min), i32::from(max));
    let length = ((a + b) / 2) as u16;
    let weight = (f32::from(length) * w).floor() as u16;
    let epic = u32::from(length) > (u32::from(min) + u32::from(max)) / 2 && w >= 5.;
    (length, weight, epic)
}

/// `CalculateCriticalBite` (percent, at most 70).
pub fn critical_bite(skill: u8, fish_skill: u8, rod: &Rod, sky: Sky) -> u16 {
    let ebisu = if rod.id == EBISU { 40 } else { 0 };
    if i32::from(fish_skill) - 4 > i32::from(skill) + ebisu {
        return 0;
    }
    let check = (i32::from(fish_skill) - 4).max(0);
    let mut chance = 5 + (i32::from(skill) + ebisu - check).max(0) * 2;
    let moon = 2. * moon_pattern(3, f32::from(sky.phase()));
    chance += (10. * (2. - moon)) as i32;
    chance.clamp(0, 70) as u16
}

/// `CalculateLuckyTiming` (gold-arrow percent) without fishing gear.
#[allow(clippy::too_many_arguments)]
pub fn lucky_timing(
    skill: u8,
    catch_skill: u8,
    size: u8,
    rod: &Rod,
    bait: &Bait,
    legendary: bool,
    sky: Sky,
    rng: &mut Rng,
) -> u16 {
    lucky_timing_in(
        skill,
        catch_skill,
        size,
        rod,
        bait,
        legendary,
        sky,
        Attire::default(),
        rng,
    )
}
/// re916: `CalculateLuckyTiming` with the fishing attire's gear modifier.
#[allow(clippy::too_many_arguments)]
pub fn lucky_timing_in(
    skill: u8,
    catch_skill: u8,
    size: u8,
    rod: &Rod,
    bait: &Bait,
    legendary: bool,
    sky: Sky,
    attire: Attire,
    rng: &mut Rng,
) -> u16 {
    let mut lucky: i32 = 10;
    let mut penalty = 0f32;
    let mut bonus = 0f32;
    let moon = 1 + (moon_pattern(1, f32::from(sky.phase())) * 3.).floor() as i32;
    let (s, c) = (i32::from(skill), i32::from(catch_skill));
    if c > s + 7 {
        penalty += (c - (s + 7)) as f32;
    } else if s + 10 > c {
        bonus += (((s + 10) - c) / 20) as f32;
    }
    bonus += (moon * 5 + moon * rng.range(1, 5)) as f32;
    bonus += match sky.hour {
        6 | 7 | 16..=18 => 9.,
        8..=15 => 3.,
        _ => 6.,
    };
    if legendary && rod.legendary {
        bonus += if rod.id == LU_SHANG {
            6.
        } else if rod.id == EBISU {
            8.
        } else if rod.size == size {
            4.
        } else if rod.size > size {
            2.
        } else {
            0.
        };
    }
    bonus += attire.lucky_bonus();
    if bait.flags & 0x10 != 0 {
        bonus *= 1.25;
    }
    lucky += bonus.floor() as i32;
    lucky -= (penalty.min(lucky as f32)).floor() as i32;
    lucky.max(5) as u16
}

/// What the check needs.
#[derive(Clone, Copy, Debug)]
pub struct Cast<'a> {
    /// The angler's level (skill / 10).
    pub skill: u8,
    pub rod: &'a Rod,
    pub bait: &'a Bait,
    pub zone: &'a ZoneInfo,
    pub area: u8,
    pub sky: Sky,
    /// re916: the fishing attire worn.
    pub attire: Attire,
    /// re916: the zone's fishing monsters that may come up now (not up, a
    /// notorious one past its respawn window), by id.
    pub mobs: &'a [&'static FishMob],
}

/// LandSandBoat `CalculateFishSense`: the outcome rolled at the bite and
/// its warning.
#[allow(clippy::too_many_arguments)]
fn sense_and_outcome(
    item: bool,
    skill: u8,
    level: u8,
    size: u8,
    legendary: bool,
    ranking: u8,
    rod: &Rod,
    rng: &mut Rng,
) -> (Sense, Outcome) {
    let lose = lose_chance(item, skill, level, size, ranking, rod);
    let snap = snap_chance(size, legendary, ranking, rod);
    let brk = break_chance(size, legendary, ranking, rod);
    let lost = lose.is_some_and(|(_, c)| rng.below(100) < u32::from(c));
    let snapped = !lost && rng.below(100) < u32::from(snap);
    let broken = !lost && !snapped && rng.below(100) < u32::from(brk);
    let lands = !lost && !snapped && !broken;
    let sense = if broken || (lands && rng.below(100) < u32::from(brk / 2)) {
        Sense::Terrible
    } else if snapped || (lands && rng.below(100) < u32::from(snap / 2)) {
        Sense::Bad
    } else if let Some((Lost::LowSkill | Lost::TooBig, c)) = lose {
        if c < 20 {
            if rng.below(2) == 0 {
                Sense::NoSkill
            } else {
                Sense::NoSkillSure
            }
        } else if c < 45 {
            Sense::NoSkillSure
        } else {
            Sense::NoSkillPositive
        }
    } else {
        Sense::Good
    };
    let outcome = if lost {
        Outcome::Lost(lose.map_or(Lost::Plain, |(l, _)| l))
    } else if snapped {
        Outcome::LineSnaps
    } else if broken {
        Outcome::RodBreaks
    } else {
        Outcome::Lands
    };
    (sense, outcome)
}

/// LandSandBoat `FishingCheck` without chests: what took the hook, or
/// `None`.
pub fn check(cast: Cast, rng: &mut Rng) -> Option<Hook> {
    let Cast {
        skill,
        rod,
        bait,
        zone,
        area,
        sky,
        attire,
        mobs,
    } = cast;
    // re916: `GetFishingSkill` adds the attire's FISH modifier.
    let skill = skill.saturating_add(attire.fish_bonus());
    let phase = f32::from(sky.phase());
    let (mut fish_w, mut item_w, mut mob_w, mut none_w): (i32, i32, i32, i32) = if zone.city {
        (
            (15. * moon_pattern(4, phase)).floor() as i32,
            25 + (20. * moon_pattern(2, phase)).floor() as i32,
            0,
            30 + (15. * moon_pattern(5, phase)).floor() as i32,
        )
    } else {
        (
            (25. * moon_pattern(4, phase)).floor() as i32,
            10 + (15. * moon_pattern(2, phase)).floor() as i32,
            15 + (15. * moon_pattern(3, phase)).floor() as i32,
            15 + (20. * moon_pattern(5, phase)).floor() as i32,
        )
    };
    let pool = catches(zone.zone, area);
    // Fish the bait attracts (by id, LandSandBoat's map order aside).
    let mut fish_pool: Vec<(&Fish, i32)> = Vec::new();
    let mut item_pool: Vec<(&Fish, i32)> = Vec::new();
    let mut ids: Vec<u16> = pool.iter().map(|(id, _)| *id).collect();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let Some(f) = fish(id).filter(|f| f.kept()) else {
            continue;
        };
        if f.item {
            item_pool.push((f, (100. * f32::from(f.rarity) / 1000.).floor() as i32));
        } else if affinity(bait.id, f.id) > 0 {
            fish_pool.push((f, i32::from(hook_chance(skill, f, bait, rod, sky))));
        }
    }
    if let Some(max) = fish_pool.iter().map(|(_, c)| *c).max() {
        fish_w = (max + fish_w).clamp(10, 120);
    }
    // re916: the monster pool (the area's ordinary monsters; a notorious
    // one on its bait, by its rarity draw or past its respawn window).
    let mut mob_pool: Vec<&FishMob> = Vec::new();
    for m in mobs.iter().copied() {
        if m.quest_only || !m.takes(area, bait.id) {
            continue;
        }
        if !m.nm {
            mob_pool.push(m);
        } else if m.rarity < 1000 {
            let mut roll = rng.range(1, 1000);
            roll -= (((1. - moon_pattern(2, phase)) * 100.).floor() as i32).clamp(0, roll);
            if roll <= i32::from(m.rarity) {
                mob_pool.push(m);
                mob_w += 50;
            }
        } else {
            if m.max_respawn > 0 {
                mob_w += 50;
            }
            mob_pool.push(m);
        }
    }
    if zone.difficulty > 0 {
        none_w += i32::from(zone.difficulty) * rng.range(20, 30);
    }
    if attire.item_cut() && item_w > 0 {
        let sub = (item_w as f32 * 0.25).floor() as i32;
        item_w -= sub;
        none_w += sub;
    }
    if bait.flags & 0x08 != 0 && fish_w > 0 {
        fish_w -= (fish_w as f32 * 0.25).floor() as i32;
        item_w = fish_w + (fish_w as f32 * 0.10).floor() as i32;
        none_w += (none_w as f32 * 0.25).floor() as i32;
    }
    let mut fish_pick = None;
    if fish_pool.is_empty() {
        none_w += fish_w / 2;
        fish_w = 0;
    } else {
        let total: i32 = fish_pool.iter().map(|(_, c)| c).sum();
        let select = rng.below(total as u32) as i32;
        let mut sum = 0;
        for (f, c) in &fish_pool {
            sum += c;
            if select < sum {
                fish_pick = Some(*f);
                if (rod.id == LU_SHANG || rod.id == EBISU) && skill > f.skill.saturating_add(7) {
                    let diff = i32::from(skill - f.skill);
                    let (initial, divisor) = if rod.id == LU_SHANG {
                        (10, 15)
                    } else {
                        (15, 13)
                    };
                    let mult = 1 + diff / divisor;
                    fish_w += initial + (diff * mult) / (i32::from(f.size) + 1);
                }
                break;
            }
        }
    }
    let mut item_pick = None;
    let item_total: i32 = item_pool.iter().map(|(_, c)| c).sum();
    if item_pool.is_empty() {
        none_w += item_w / 2;
        item_w = 0;
    } else {
        let select = rng.below(item_total as u32) as i32;
        let mut sum = 0;
        for (f, c) in &item_pool {
            sum += c;
            if select < sum {
                item_pick = Some(*f);
                break;
            }
        }
    }
    let mob_pick = if mob_pool.is_empty() {
        none_w += mob_w / 2;
        mob_w = 0;
        None
    } else {
        Some(mob_pool[rng.below(mob_pool.len() as u32) as usize])
    };
    if fish_w == 0 && item_w == 0 && mob_w == 0 {
        none_w = 1000;
    }
    let total = fish_w + item_w + mob_w + none_w;
    let selector = rng.below(total as u32) as i32;
    if let (Some(f), true) = (fish_pick, selector < fish_w) {
        let count = if f.max_hook > 1 && bait.max_hook > 1 {
            rng.range(1, i32::from(bait.max_hook) + 1) as u8
        } else {
            1
        };
        let (mut sense, outcome) = sense_and_outcome(
            false,
            skill,
            f.skill,
            f.size,
            f.legendary,
            f.ranking,
            rod,
            rng,
        );
        let mut length = 0;
        let mut weight = 0;
        if f.size == 1 {
            let (l, w, epic) = big_fish(f.min_length, f.max_length, rng);
            (length, weight) = (l, w);
            if epic {
                sense = Sense::Epic;
            }
        }
        let mut heal = heal(f.legendary, f.difficulty, rod);
        let keen = sense == Sense::Good
            && rng.below(100) < u32::from(critical_bite(skill, f.skill, rod, sky));
        let mut special = lucky_timing_in(
            skill,
            f.skill,
            f.size,
            rod,
            bait,
            f.legendary,
            sky,
            attire,
            rng,
        );
        if keen {
            sense = Sense::Keen(f.id);
            special += 50;
            heal = (f32::from(heal) * 0.7).floor() as u16;
        }
        return Some(Hook {
            catch: Catch::Fish { id: f.id, count },
            level: f.skill,
            size: f.size,
            legendary: f.legendary,
            stamina: stamina(i32::from(f.skill), count, rng),
            regen: regen(skill, rod, false, f.size, f.skill, f.legendary),
            movement: ring_bonus(movement(f.movement, f.size, rod, count), attire),
            attack: attack(f.legendary, f.difficulty, rod),
            heal,
            delay: ring_bonus(arrow_delay(f.delay, f.size, rod, count), attire),
            time_limit: time_limit(f.legendary, f.legendary_flags, f.size, rod),
            sense,
            special,
            outcome,
            length,
            weight,
        });
    }
    if let (Some(f), true) = (item_pick, selector < item_w + fish_w) {
        let (sense, outcome) =
            sense_and_outcome(true, skill, f.skill, f.size, false, f.ranking, rod, rng);
        return Some(Hook {
            catch: Catch::Item { id: f.id },
            level: f.skill,
            size: f.size,
            legendary: false,
            stamina: stamina(i32::from(f.skill), 1, rng),
            regen: regen(skill, rod, true, f.size, f.skill, false),
            movement: ring_bonus(movement(f.movement, f.size, rod, 1), attire),
            attack: attack(false, f.difficulty, rod),
            heal: heal(false, f.difficulty, rod),
            delay: ring_bonus(arrow_delay(f.delay, f.size, rod, 1), attire),
            time_limit: time_limit(false, f.legendary_flags, f.size, rod),
            sense,
            special: lucky_timing_in(skill, f.skill, f.size, rod, bait, false, sky, attire, rng),
            outcome,
            length: 0,
            weight: 0,
        });
    }
    if let (Some(m), true) = (mob_pick, selector < item_w + fish_w + mob_w) {
        return Some(mob_hook(skill, m, rod, bait, sky, attire, rng));
    }
    None
}

/// re916: `CalculateDelay` / `CalculateMovement`'s Penguin Ring (+2, at
/// most 15).
fn ring_bonus(v: u8, attire: Attire) -> u8 {
    if attire.penguin() {
        v.saturating_add(2).min(15)
    } else {
        v
    }
}

/// re916: a hooked monster (`FishingCheck`'s monster branch): a large catch
/// of its level with its notorious flags' random modifiers.
fn mob_hook(
    skill: u8,
    m: &FishMob,
    rod: &Rod,
    bait: &Bait,
    sky: Sky,
    attire: Attire,
    rng: &mut Rng,
) -> Hook {
    let stamina = stamina(i32::from(m.level), 1, rng);
    let (sense, outcome) = sense_and_outcome(true, skill, m.level, 1, false, m.ranking, rod, rng);
    let special = lucky_timing_in(skill, m.level, 1, rod, bait, false, sky, attire, rng);
    let (regen_bonus, heal_bonus, attack_cut) = extras::mob_modifiers(m.nm_flags, rng);
    Hook {
        catch: Catch::Monster { id: m.id },
        level: m.level,
        size: 1,
        legendary: false,
        stamina,
        regen: extras::mob_regen(skill, rod, m.level, m.nm).saturating_add(regen_bonus),
        movement: ring_bonus(movement(m.movement, 1, rod, 1), attire),
        attack: attack(false, m.difficulty, rod).saturating_sub(attack_cut),
        heal: heal(false, m.difficulty, rod).saturating_add(heal_bonus),
        delay: ring_bonus(arrow_delay(m.delay, 1, rod, 1), attire),
        time_limit: time_limit(false, 0, 1, rod),
        sense,
        special,
        outcome,
        length: 0,
        weight: 0,
    }
}

/// LandSandBoat `FishingSkillup` at `percent` (the Settings skill-up rate;
/// 100 = 1x): the tenths gained (0: none), capped by the rank's cap.
pub fn skill_up(
    skill: u16,
    cap: u16,
    catch_level: u8,
    city: bool,
    rod: u16,
    percent: u16,
    rng: &mut Rng,
) -> u16 {
    let level = i32::from(skill / 10);
    let catch = i32::from(catch_level);
    if catch <= level || catch - level > 50 || skill >= cap {
        return 0;
    }
    let diff = catch - level;
    let mut roll = 90i32;
    if rod == LU_SHANG && level < 50 {
        roll += 20;
    }
    let normal = (-0.5 * (2. * std::f64::consts::PI).ln()
        - 5f64.ln()
        - (f64::from(diff) - 11.).powi(2) / 50.)
        .exp();
    let dist = (normal * 200.).floor() as i32;
    let low_bonus = (100 - level) / 10;
    let high_penalty = level / 10;
    let mut max_chance = (dist + low_bonus - high_penalty).max(4) as f64;
    // FISHING_SKILL_MULTIPLIER 1.0; ENGINE: the Settings skill-up rate.
    max_chance *= f64::from(percent) / 100.;
    let max_chance = max_chance as i32;
    if !city {
        roll -= 10;
    }
    if level < 50 {
        roll -= 20 - level / 3;
    }
    let max_amount = (1 + diff / 5).min(3);
    if (rng.below(roll.max(1) as u32) as i32) < max_chance {
        let mut amount = 1;
        if rng.below(8) == 1 {
            amount = rng.range(1, max_amount);
        }
        return (amount as u16).min(cap - skill);
    }
    0
}

/// An arrow of the fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
}

/// How a fight ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightEnd {
    /// The fish's stamina ran out: reel it in.
    Landed,
    /// The time limit passed.
    TimeUp,
    /// The angler gave up.
    GaveUp,
}

/// ENGINE: the fight with a hooked catch (the retail client's mini-game).
///
/// - The fish's stamina starts at the hook's stamina; regen (128 neutral)
///   drains (`< 128`) or restores (`> 128`) 0.1 % of it per point per
///   second.
/// - An arrow (left or right) shows every `2.6 - 0.12 x movement`
///   seconds (at least 0.6 s) for `0.5 + 0.08 x delay` seconds; the
///   matching direction takes the hook's attack (twice on a gold arrow, at
///   its gold-arrow chance); the other direction, or no answer, restores
///   the hook's heal.
/// - The time limit is the hook's; at 10 s left the warning shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fight {
    pub stamina: f32,
    pub max: f32,
    pub elapsed: u64,
    pub limit: u64,
    pub arrow: Option<(Dir, bool)>,
    /// Ticks the shown arrow stays.
    arrow_left: u64,
    /// Ticks until the next arrow.
    next_arrow: u64,
    hook: Hook,
    rng: Rng,
    pub hits: u16,
    pub misses: u16,
    pub warned: bool,
}

impl Fight {
    pub fn new(hook: Hook, seed: u64) -> Self {
        let mut f = Self {
            stamina: f32::from(hook.stamina),
            max: f32::from(hook.stamina),
            elapsed: 0,
            limit: u64::from(hook.time_limit) * TICKS_PER_SECOND,
            arrow: None,
            arrow_left: 0,
            next_arrow: 0,
            hook,
            rng: Rng(seed | 1),
            hits: 0,
            misses: 0,
            warned: false,
        };
        f.next_arrow = f.interval();
        f
    }
    fn interval(&self) -> u64 {
        let s = (2.6 - 0.12 * f32::from(self.hook.movement)).max(0.6);
        (s * TICKS_PER_SECOND as f32) as u64
    }
    fn window(&self) -> u64 {
        ((0.5 + 0.08 * f32::from(self.hook.delay)) * TICKS_PER_SECOND as f32) as u64
    }
    pub fn seconds_left(&self) -> u64 {
        self.limit
            .saturating_sub(self.elapsed)
            .div_ceil(TICKS_PER_SECOND)
    }
    /// Whether the warning should show now (10 s left, once).
    pub fn take_warning(&mut self) -> bool {
        if !self.warned && self.seconds_left() <= 10 {
            self.warned = true;
            return true;
        }
        false
    }
    fn restore(&mut self) {
        self.stamina = (self.stamina + f32::from(self.hook.heal)).min(self.max);
        self.misses += 1;
    }
    /// One engine tick with the direction pressed this tick, if any.
    pub fn tick(&mut self, input: Option<Dir>) -> Option<FightEnd> {
        self.elapsed += 1;
        let per_tick =
            (f32::from(self.hook.regen) - 128.) * 0.001 * self.max / TICKS_PER_SECOND as f32;
        self.stamina = (self.stamina + per_tick).clamp(0., self.max);
        match (self.arrow, input) {
            (Some((dir, gold)), Some(pressed)) => {
                if dir == pressed {
                    let hit = f32::from(self.hook.attack) * if gold { 2. } else { 1. };
                    self.stamina = (self.stamina - hit).max(0.);
                    self.hits += 1;
                } else {
                    self.restore();
                }
                self.arrow = None;
            }
            (Some(_), None) => {
                self.arrow_left = self.arrow_left.saturating_sub(1);
                if self.arrow_left == 0 {
                    self.arrow = None;
                    self.restore();
                }
            }
            (None, _) => {
                self.next_arrow = self.next_arrow.saturating_sub(1);
                if self.next_arrow == 0 {
                    let dir = if self.rng.below(2) == 0 {
                        Dir::Left
                    } else {
                        Dir::Right
                    };
                    let gold = self.rng.below(100) < u32::from(self.hook.special);
                    self.arrow = Some((dir, gold));
                    self.arrow_left = self.window();
                    self.next_arrow = self.interval();
                }
            }
        }
        if self.stamina <= 0. {
            return Some(FightEnd::Landed);
        }
        if self.elapsed >= self.limit {
            return Some(FightEnd::TimeUp);
        }
        None
    }
}

/// ENGINE: the fishing items outside the catalog and the crafting satchel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creel {
    rows: [(u16, u16); CREEL_KINDS],
}

impl Default for Creel {
    fn default() -> Self {
        Self {
            rows: [(0, 0); CREEL_KINDS],
        }
    }
}

impl Creel {
    pub fn count(&self, id: u16) -> u16 {
        self.rows
            .iter()
            .find(|r| r.0 == id && r.1 > 0)
            .map_or(0, |r| r.1)
    }
    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|r| r.1 == 0)
    }
    /// The held items in ascending id order.
    pub fn held(&self) -> Vec<(u16, u16)> {
        let mut v: Vec<(u16, u16)> = self.rows.iter().copied().filter(|r| r.1 > 0).collect();
        v.sort_unstable();
        v
    }
    pub fn add(&mut self, id: u16, count: u16) -> bool {
        if count == 0 || !creel_item(id) {
            return false;
        }
        if let Some(r) = self.rows.iter_mut().find(|r| r.0 == id && r.1 > 0) {
            let Some(n) = r.1.checked_add(count).filter(|n| *n <= CREEL_STACK) else {
                return false;
            };
            r.1 = n;
            return true;
        }
        if count > CREEL_STACK {
            return false;
        }
        match self.rows.iter_mut().find(|r| r.1 == 0) {
            Some(r) => {
                *r = (id, count);
                true
            }
            None => false,
        }
    }
    pub fn remove(&mut self, id: u16, count: u16) -> bool {
        let Some(r) = self.rows.iter_mut().find(|r| r.0 == id && r.1 > 0) else {
            return false;
        };
        if count == 0 || r.1 < count {
            return false;
        }
        r.1 -= count;
        if r.1 == 0 {
            *r = (0, 0);
        }
        true
    }
}

/// The fishing gear, the creel and the random state (`.fishing` sidecar).
/// The Fishing skill and rank stay in `crafting::Record` (`.crafts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Record {
    /// The equipped rod (range; 0 none).
    pub rod: u16,
    /// The equipped bait or lure (ammo; 0 none).
    pub bait: u16,
    pub rng: Rng,
    /// Fish and items landed (all time).
    pub caught: u32,
    pub creel: Creel,
}

/// The bytes before the creel rows.
pub const FIXED_SIZE: usize = 1 + 2 + 2 + 8 + 4 + 2;

impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        if (self.rod != 0 && rod(self.rod).is_none())
            || (self.bait != 0 && bait(self.bait).is_none())
        {
            return Err("Invalid fishing gear".into());
        }
        // Any fishing item: an older build kept some here that are in the bag
        // now (`crafting_actions::settle_dropped_gear` moves them).
        let held = self.creel.held();
        if held.windows(2).any(|w| w[0].0 == w[1].0)
            || held
                .iter()
                .any(|(id, n)| item(*id).is_none() || *n > CREEL_STACK)
        {
            return Err("Invalid fishing creel".into());
        }
        Ok(())
    }
    /// Version 1: rod, bait (u16), the random state (u64), the catch count
    /// (u32), the creel row count (u16) and rows (id u16, count u16).
    pub fn encode(&self) -> Vec<u8> {
        let held = self.creel.held();
        let mut b = Vec::with_capacity(FIXED_SIZE + 4 * held.len());
        b.push(1);
        b.extend_from_slice(&self.rod.to_le_bytes());
        b.extend_from_slice(&self.bait.to_le_bytes());
        b.extend_from_slice(&self.rng.0.to_le_bytes());
        b.extend_from_slice(&self.caught.to_le_bytes());
        b.extend_from_slice(&(held.len() as u16).to_le_bytes());
        for (id, n) in held {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b
    }
    /// The record and the bytes it used.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let bad = || "Invalid fishing record".to_string();
        if b.len() < FIXED_SIZE || b[0] != 1 {
            return Err(bad());
        }
        let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        let mut r = Self {
            rod: u16_at(1),
            bait: u16_at(3),
            rng: Rng(u64::from_le_bytes(b[5..13].try_into().unwrap())),
            caught: u32::from_le_bytes(b[13..17].try_into().unwrap()),
            creel: Creel::default(),
        };
        let n = usize::from(u16_at(17));
        if n > CREEL_KINDS {
            return Err(bad());
        }
        let rows = b.get(FIXED_SIZE..FIXED_SIZE + 4 * n).ok_or_else(bad)?;
        for (k, row) in rows.chunks(4).enumerate() {
            let id = u16::from_le_bytes([row[0], row[1]]);
            let count = u16::from_le_bytes([row[2], row[3]]);
            if count == 0 {
                return Err(bad());
            }
            r.creel.rows[k] = (id, count);
        }
        r.validate()?;
        Ok((r, FIXED_SIZE + 4 * n))
    }
}

fn article(name: &str) -> &'static str {
    match name.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    }
}

/// A fishing log line (`battle::Kind::Fishing`). The retail wording
/// (LandSandBoat's `FISHMESSAGEOFFSET` comments); [`Event::dialog`] is the
/// owned zone dialog line when one is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    CannotHere,
    NoRod,
    NoBait,
    CannotNow,
    /// ENGINE: the cast (where and when).
    Cast {
        zone: u16,
        area: u8,
    },
    Nothing,
    /// Small fish, large fish, item.
    Hooked(u8),
    Sense(Sense),
    Warning,
    Caught {
        item: u16,
        count: u8,
    },
    /// Caught, but no room: released.
    Released {
        item: u16,
    },
    /// A RARE item already held.
    RareHeld {
        item: u16,
    },
    Lost(Lost),
    LineBreaks,
    RodBreaks,
    GiveUp {
        bait_lost: bool,
    },
    /// ENGINE: the fishing gear changed.
    Gear {
        rod: u16,
        bait: u16,
    },
    /// ENGINE: supplies bought or sold.
    Supply {
        item: u16,
        count: u16,
        gil: u32,
        bought: bool,
    },
    /// re916: a monster came up on the line.
    Monster,
    /// re916 (ENGINE): a piece of fishing attire put on (`on`) or taken
    /// off.
    Wear {
        item: u16,
        on: bool,
    },
}

impl Event {
    /// The `FISHMESSAGEOFFSET` of the owned zone dialog line.
    pub fn dialog(self) -> Option<u16> {
        Some(match self {
            Event::CannotHere => 0x00,
            Event::NoRod => 0x01,
            Event::NoBait => 0x02,
            Event::CannotNow => 0x03,
            Event::Nothing => 0x04,
            Event::LineBreaks => 0x06,
            Event::RodBreaks => 0x07,
            Event::Hooked(0) => 0x08,
            Event::Hooked(1) => 0x32,
            Event::Hooked(3) => 0x34,
            Event::Hooked(_) => 0x33,
            Event::Monster => 0x05,
            Event::Lost(Lost::Plain) => 0x09,
            Event::Lost(Lost::TooSmall) => 0x13,
            Event::Lost(Lost::LowSkill) => 0x14,
            Event::Lost(Lost::TooBig) => 0x3c,
            Event::Released { .. } => 0x0a,
            Event::GiveUp { bait_lost: true } => 0x24,
            Event::GiveUp { bait_lost: false } => 0x25,
            Event::Caught { count: 1, .. } => 0x27,
            Event::Caught { .. } => 0x0e,
            Event::Warning => 0x28,
            Event::Sense(s) => match s {
                Sense::Good => 0x29,
                Sense::Bad => 0x2a,
                Sense::Terrible => 0x2b,
                Sense::NoSkill => 0x2c,
                Sense::NoSkillSure => 0x2d,
                Sense::NoSkillPositive => 0x2e,
                Sense::Keen(_) => 0x35,
                Sense::Epic => 0x36,
            },
            _ => return None,
        })
    }
    /// The item a dialog line names (its parameter).
    pub fn item(self) -> Option<u16> {
        match self {
            Event::Caught { item, .. }
            | Event::Released { item }
            | Event::RareHeld { item }
            | Event::Sense(Sense::Keen(item)) => Some(item),
            _ => None,
        }
    }
    pub fn line(self) -> String {
        match self {
            Event::CannotHere => "You can't fish here.".into(),
            Event::NoRod => "You can't fish without a rod in your hands.".into(),
            Event::NoBait => "You can't fish without bait on the hook.".into(),
            Event::CannotNow => "You can't fish at the moment.".into(),
            Event::Cast { zone, area } => {
                let name = areas(zone)
                    .iter()
                    .find(|a| a.id == area)
                    .map_or("", |a| a.name.as_str());
                if name.is_empty() || name == "Whole Zone" {
                    "You cast your line.".into()
                } else {
                    format!("You cast your line ({name}).")
                }
            }
            Event::Nothing => "You didn't catch anything.".into(),
            Event::Hooked(0) => "Something caught the hook!".into(),
            Event::Hooked(1) => "Something caught the hook!!!".into(),
            Event::Hooked(3) => "Something clamps onto your line ferociously!".into(),
            Event::Hooked(_) => "You feel something pulling at your line.".into(),
            Event::Monster => "You caught a monster!".into(),
            Event::Wear { item, on } => format!(
                "Fishing attire: {} {}.",
                item_name(item),
                if on { "on" } else { "off" }
            ),
            Event::Sense(s) => match s {
                Sense::Good => "You have a good feeling about this one!".into(),
                Sense::Bad => "You have a bad feeling about this one.".into(),
                Sense::Terrible => "You have a terrible feeling about this one...".into(),
                Sense::NoSkill => {
                    "You don't know if you have enough skill to reel this one in.".into()
                }
                Sense::NoSkillSure => {
                    "You're fairly sure you don't have enough skill to reel this one in.".into()
                }
                Sense::NoSkillPositive => {
                    "You're positive you don't have enough skill to reel this one in!".into()
                }
                Sense::Keen(id) => format!(
                    "Your keen angler's senses tell you that this is the pull of {} {}!",
                    article(&item_name(id)),
                    item_name(id)
                ),
                Sense::Epic => {
                    "This strength... You get the sense that you are on the verge of an epic catch!"
                        .into()
                }
            },
            Event::Warning => {
                "You don't know how much longer you can keep this one on the line...".into()
            }
            Event::Caught { item, count } => {
                let name = item_name(item);
                if count > 1 {
                    format!("You caught {count} {name}!")
                } else {
                    format!("You caught {} {name}!", article(&name))
                }
            }
            Event::Released { item } => {
                let name = item_name(item);
                format!(
                    "You caught {} {name}, but cannot carry any more items. You regretfully release the {name}.",
                    article(&name)
                )
            }
            Event::RareHeld { item } => {
                format!("You cannot carry any more {}.", item_name(item))
            }
            Event::Lost(l) => match l {
                Lost::Plain => "You lost your catch.".into(),
                Lost::TooSmall => "You lost your catch. Whatever caught the hook was too small to catch with this rod.".into(),
                Lost::LowSkill => "You lost your catch due to your lack of skill.".into(),
                Lost::TooBig => "You lost your catch. Whatever caught the hook was too large to catch with this rod.".into(),
            },
            Event::LineBreaks => "Your line breaks.".into(),
            Event::RodBreaks => "Your rod breaks.".into(),
            Event::GiveUp { bait_lost: true } => "You give up and reel in your line.".into(),
            Event::GiveUp { bait_lost: false } => "You give up.".into(),
            Event::Gear { rod, bait } => {
                let n = |id: u16| {
                    if id == 0 {
                        "(none)".to_string()
                    } else {
                        item_name(id)
                    }
                };
                format!("Fishing gear: range {}, ammo {}.", n(rod), n(bait))
            }
            Event::Supply {
                item,
                count,
                gil,
                bought,
            } => format!(
                "You {} {count} {} for {gil} gil.",
                if bought { "buy" } else { "sell" },
                item_name(item)
            ),
        }
    }
}

#[cfg(test)]
#[path = "fishing_tests.rs"]
mod tests;
