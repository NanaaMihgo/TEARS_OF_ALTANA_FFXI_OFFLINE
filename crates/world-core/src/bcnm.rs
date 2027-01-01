//! Orb battlefields (BCNMs): fights entered by spending an orb at an
//! arena's Burning Circle, and the fights entered with a key item (ENMs and
//! the Imperial orders' fights, `crate::enm`).
//!
//! **Data.** `content/lsb/bcnm.tsv` (LandSandBoat, GPL-3.0-or-later, a data
//! copy with its source commit in the header): what a fight costs to enter,
//! LandSandBoat's level cap (0: none) and time limit, the monsters of its
//! first battlefield area (owned entity rows, positions, levels, looks),
//! when each comes ([`When`]) and the loot groups. The table header lists
//! what is left out and why.
//!
//! **Behaviour** (LandSandBoat's battlefield scripts read as a behaviour
//! reference; no code copied):
//! - The fight is won when every monster it needs is defeated, and lost
//!   when the time limit runs out or the character falls.
//! - Some monsters come later ([`When`]): as another falls, at a share of
//!   another's HP, at a time, in waves; or stand as a choice of which one is
//!   fought. A monster marked `add` need not fall.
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
//!   Companions and alter egos follow the character's capped level.
//! - The fight starts at the arena's own start, away from the monsters, and
//!   the circle beside it leads out (`crate::arenas`).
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
//! **Key items.** A fight with a pass costs a key item instead
//! (`crate::enm`); the arenas of Promathia are entered through the story's
//! own gate, and [`ENTRANCES`] stand beside the arrival.
//!
//! **Source.** Shami in Port Jeuno sells the five orbs for Beastmen's Seals
//! and the four of the KSNMs for Kindred's Seals, which field monsters drop
//! (`crate::seals`).
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/bcnm.tsv");

/// The loot item id of gil (LandSandBoat's `xi.item.GIL`).
pub const GIL: u16 = 65535;

/// The nine orbs: Cloudy, Sky, Star, Comet and Moon (Beastmen's Seals), and
/// Clotho, Lachesis, Atropos and Themis (Kindred's Seals).
pub const ORBS: [u16; 9] = [1551, 1552, 1131, 1177, 1130, 1175, 1178, 1180, 1553];

/// The arenas (area ordinals): Horlais Peak, Ghelsba Outpost, Waughroon
/// Shrine, Balga's Dais, Qu'Bia Arena, the Throne Room and the Chamber of
/// Oracles.
pub const ARENAS: [u16; 17] = [
    139, 140, 144, 146, 206, 165, 168, 57, 64, 67, 6, 8, 10, 13, 17, 21, 31,
];

/// The Armoury Crate of an arena (LandSandBoat's npc_list row of its first
/// battlefield area): the area, the owned entity id and the place (server
/// frame: y is down). It is not there until a fight is won.
pub const CRATES: [(u16, u32, [f32; 3]); 17] = [
    (139, 0x0108_b025, [-396.159, 94.211, -64.397]),
    (140, 0x0108_c114, [-188.704, -10.547, 45.326]),
    (144, 0x0109_0031, [-177.0, 60.0, -142.0]),
    (146, 0x0109_2028, [-139.016, 56.044, -224.25]),
    (206, 0x010c_e04c, [-400.0, -202.125, 400.0]),
    (165, 0x010a_5017, [-456.5, -167.2, -240.0]),
    (168, 0x010a_801a, [0.0, 100.0, -240.0]),
    (57, 0x0103_900c, [-180.0, 39.08, 180.0]),
    (64, 0x0104_0002, [380.0, -116.0, 380.0]),
    (67, 0x0104_3002, [240.0, -31.5, 240.0]),
    (6, 0x0100_600a, [-460.035, -0.097, 901.971]),
    (8, 0x0100_8015, [-563.149, 2.989, -429.273]),
    (10, 0x0100_a017, [-239.95, -16.5, 284.099]),
    (13, 0x0100_d026, [-460.004, 121.532, 19.475]),
    (17, 0x0101_1008, [-239.999, -59.75, 0.0]),
    (21, 0x0101_5008, [-240.058, 60.25, 0.0]),
    (31, 0x0101_f00e, [-598.0, 82.0, 0.0]),
];

/// The entrances of the arenas whose area plan has none, with LandSandBoat's
/// ids and names. ENGINE-AUTHORED places (engine frame): beside the spot the
/// story's gate leads to, since that gate, not the arena's own hall, is the
/// way in here.
pub const ENTRANCES: [(u16, u32, &str, [f32; 3]); 5] = [
    (10, 0x0100_a048, "Memento Circle", [1.5, -40.0, 25.0]),
    (13, 0x0100_d07d, "Shaft Entrance", [18.0, 0.0, -28.0]),
    (17, 0x0101_105c, "Web of Regret", [0.0, 0.0, -20.0]),
    (21, 0x0101_5050, "Web of Regret", [0.0, 0.0, 20.0]),
    (31, 0x0101_f092, "Spatial Displacement", [-12.0, -2.0, 0.5]),
];

/// Whether `id` is a Burning Circle at the way into `zone`, whatever fight
/// it opens.
pub fn is_circle(zone: u16, id: u32) -> bool {
    BURNING_CIRCLES.contains(&(zone, id))
}

/// The Burning Circles at the ways into Horlais Peak, Waughroon Shrine,
/// Balga's Dais and Qu'Bia Arena (`content/lsb/area-npcs.tsv` has their
/// places).
pub const BURNING_CIRCLES: [(u16, u32); 4] = [
    (139, 0x0108_b223),
    (144, 0x0109_02db),
    (146, 0x0109_2241),
    (206, 0x010c_e252),
];

/// Whether `id` is one of [`ENTRANCES`] in `zone`.
pub fn is_entrance(zone: u16, id: u32) -> bool {
    ENTRANCES.iter().any(|e| (e.0, e.1) == (zone, id))
}

/// The arena of crate `id`.
pub fn crate_zone(id: u32) -> Option<u16> {
    CRATES.iter().find(|c| c.1 == id).map(|c| c.0)
}

/// When a monster of a fight comes. Mobs are numbered from 1, in table
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// It stands from the start.
    Start,
    /// It stands from the start as a choice: once one of the fight's choices
    /// is fought, the others leave, and only that one need fall.
    Pick,
    /// It comes as a choice is fought.
    Picked,
    /// It comes as mob `n` falls.
    After(u8),
    /// It comes when mob `n` (fighting) has at most this share of its HP
    /// left, percent; it need fall only if it has come.
    Hp(u8, u8),
    /// It comes this many seconds into the fight while mob 1 stands; it need
    /// fall only if it has come.
    Time(u16),
    /// It comes this many seconds after mob `n` fell, if the fight is still
    /// open: the same monster on its feet again.
    Rise(u8, u16),
    /// The `n`th monster of wave `k`. A wave comes five seconds after the
    /// one before it fell and has one to three monsters, drawn as the fight
    /// opens.
    Wave(u8, u8),
    /// It stands from the start unless the character is of race kind `n`
    /// (0 Hume, 1 Elvaan, 2 Tarutaru, 3 Mithra, 4 Galka).
    NotRace(u8),
}

impl When {
    fn parse(s: &str) -> Option<Self> {
        let mut f = s.split(':');
        let head = f.next()?;
        let n: Vec<u16> = f.map(|v| v.parse().ok()).collect::<Option<_>>()?;
        let small = |v: u16| u8::try_from(v).ok().filter(|v| (1..=32).contains(v));
        Some(match (head, n.as_slice()) {
            ("start", []) => Self::Start,
            ("pick", []) => Self::Pick,
            ("picked", []) => Self::Picked,
            ("after", [m]) => Self::After(small(*m)?),
            ("hp", [m, p]) if (1..=99).contains(p) => Self::Hp(small(*m)?, *p as u8),
            ("time", [s]) if *s > 0 => Self::Time(*s),
            ("rise", [m, s]) => Self::Rise(small(*m)?, *s),
            ("wave", [k, n]) if (1..=3).contains(n) => Self::Wave(small(*k)?, *n as u8),
            ("notrace", [r]) if *r < 5 => Self::NotRace(*r as u8),
            _ => return None,
        })
    }
    /// The mob it waits for.
    fn waits_for(self) -> Option<u8> {
        match self {
            Self::After(n) | Self::Hp(n, _) | Self::Rise(n, _) => Some(n),
            _ => None,
        }
    }
}

/// Who a loot group is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum For {
    #[default]
    Anyone,
    /// A character of race kind `n` ([`When::NotRace`]'s numbers).
    Race(u8),
    /// A main job, by its LandSandBoat number.
    Job(u8),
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
    pub when: When,
    /// The fight does not need it defeated.
    pub add: bool,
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
    pub whose: For,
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
    /// The orb spent to enter; 0: a mission battlefield, or a [`Self::pass`].
    pub orb: u16,
    /// The key item spent to enter (`crate::enm::PASSES`' index).
    pub pass: Option<u8>,
    /// The experience a win grants (LandSandBoat's `grantXP`).
    pub experience: u16,
    /// The seconds after its first monster is fought at which that monster
    /// blows itself up and loses the fight (0: it does not).
    pub fuse: u16,
    /// LandSandBoat's level cap (0: none).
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
        self.orb == 0 && self.pass.is_none()
    }
    /// What it costs to enter, by name.
    pub fn cost_name(&self) -> &'static str {
        match self.pass {
            Some(p) => crate::enm::PASSES[usize::from(p)].name,
            None => self.orb_name(),
        }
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
        self.roll_for(seed, u8::MAX, 0)
    }
    /// [`Self::roll`] for a character of race kind `race` and main job
    /// `job` (LandSandBoat's number).
    pub fn roll_for(&self, seed: u64, race: u8, job: u8) -> Vec<Prize> {
        let mine: Vec<Group> = self
            .loot
            .iter()
            .filter(|g| match g.whose {
                For::Anyone => true,
                For::Race(r) => r == race,
                For::Job(j) => j == job,
            })
            .cloned()
            .collect();
        roll_groups(&mine, seed)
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
            if f.len() != 8 && f.len() != 9 {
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
            let (mut pass, mut experience, mut fuse) = (None, 0, 0);
            for o in f.get(8).into_iter().flat_map(|o| o.split(';')) {
                match o.split_once(':') {
                    Some(("pass", key)) => {
                        pass = Some(crate::enm::pass(key).ok_or_else(|| bad("pass"))?);
                    }
                    Some(("xp", n)) => experience = n.parse().map_err(|_| bad("xp"))?,
                    Some(("fuse", n)) => fuse = n.parse().map_err(|_| bad("fuse"))?,
                    _ => return Err(bad("option")),
                }
            }
            if orb != 0 && pass.is_some() {
                return Err(bad("an orb and a key item"));
            }
            let level_cap: u8 = f[5].parse().map_err(|_| bad("level cap"))?;
            let minutes: u16 = f[6].parse().map_err(|_| bad("minutes"))?;
            if level_cap > 99 || !(1..=60).contains(&minutes) || f[7].is_empty() {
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
                pass,
                experience,
                fuse,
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
            ("mob", 11 | 12) => {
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
                let how = f.get(11).copied().unwrap_or("start");
                let (how, add) = how.strip_suffix("+add").map_or((how, false), |h| (h, true));
                let when = When::parse(how).ok_or_else(|| bad("when"))?;
                if when
                    .waits_for()
                    .is_some_and(|m| usize::from(m) > fight.mobs.len())
                {
                    return Err(bad("waits for a later monster"));
                }
                fight.mobs.push(Mob {
                    when,
                    add,
                    id,
                    name: f[3].to_owned(),
                    at,
                    levels,
                    model: f[9].parse().map_err(|_| bad("model"))?,
                    notorious,
                });
            }
            ("loot", 7 | 8) => {
                let whose = match f.get(7).map(|w| w.split_once(':')) {
                    None => For::Anyone,
                    Some(Some(("race", n))) => For::Race(
                        n.parse()
                            .ok()
                            .filter(|n| *n < 5)
                            .ok_or_else(|| bad("race"))?,
                    ),
                    Some(Some(("job", n))) => For::Job(
                        n.parse()
                            .ok()
                            .filter(|n| (1..=22).contains(n))
                            .ok_or_else(|| bad("job"))?,
                    ),
                    Some(_) => return Err(bad("whose")),
                };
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
                        whose,
                        rolls,
                        rows: Vec::new(),
                    });
                }
                if group != fight.loot.len() {
                    return Err(bad("group out of order"));
                }
                let g = fight.loot.last_mut().ok_or_else(|| bad("group"))?;
                if g.rolls != rolls || g.whose != whose {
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
        // Somebody has to be there at the start, and to fall.
        let stands = |w: When| {
            matches!(
                w,
                When::Start | When::Pick | When::Wave(1, 1) | When::NotRace(_)
            )
        };
        if !f.mobs.iter().any(|m| !m.add && stands(m.when)) {
            return Err(format!("bcnm.tsv: {} has nothing to defeat", f.key));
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
    /// More of the fight's monsters have come.
    MoreCome(u8),
    /// Pass `index` (`crate::enm`) handed out.
    KeyItem(u8),
    /// The bomb went off (the fight's `fuse`).
    BlewUp(u8),
    /// A win's experience.
    Experience(u16),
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
                let Some(f) = f else {
                    return Self::name(i).to_owned();
                };
                let mut line = if f.mission() {
                    String::new()
                } else {
                    format!("The {} is spent. ", f.cost_name())
                };
                line += &format!("{}: defeat every foe within {} minutes.", f.name, f.minutes);
                if f.level_cap > 0 {
                    line += &format!(" Your level is held at {}.", f.level_cap);
                }
                line
            }
            Self::KeyItem(p) => format!(
                "You obtain the key item: {}.",
                crate::enm::PASSES[usize::from(p)].name
            ),
            Self::MoreCome(i) => format!("{}: more foes join the battle!", Self::name(i)),
            Self::BlewUp(i) => format!(
                "{}: the bomb goes off! The battlefield is lost.",
                Self::name(i)
            ),
            Self::Experience(n) => format!("You gain {n} experience points for the victory."),
            Self::Won(i) => format!("{}: victory!", Self::name(i)),
            Self::Crate => "An Armoury Crate appears. Open it to claim the spoils.".into(),
            Self::TimedOut(i) => format!("{}: time is up. The battlefield is lost.", Self::name(i)),
            Self::Fell(i) => format!(
                "{}: you have fallen. The battlefield is lost.",
                Self::name(i)
            ),
            Self::LeftOut(n) => format!("{n} reward(s) the engine does not carry are left out."),
            Self::NoFloor => "The battlefield cannot be fought here; nothing is spent.".into(),
            Self::Busy => "The battlefield cannot be entered now; nothing is spent.".into(),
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
    /// Monsters that have come (likewise).
    come: u32,
    /// When each fell, in ticks spent.
    fell: [u32; 32],
    /// The choice fought ([`When::Pick`]), from 1; 0 none yet.
    picked: u8,
    /// When the first monster was first fought, in ticks spent, from 1.
    lit: u32,
    /// The character's race kind ([`When::NotRace`]'s numbers).
    race: u8,
    /// The draws' seed.
    seed: u64,
    /// Ticks spent.
    spent: u32,
    won: bool,
    lost: bool,
    /// Won, its Armoury Crate standing unopened.
    waits: bool,
}

/// What one of the fight's monsters is doing, for [`Battle::advance`]: the
/// share of its HP left while it fights, percent.
pub type Fighting = Option<u8>;

/// The seconds between a wave's fall and the next (LandSandBoat's).
const WAVE_DELAY: u32 = 5;

impl Battle {
    pub fn open(fight: usize) -> Self {
        Self::open_for(fight, u8::MAX, 0)
    }
    /// Fight `fight` opened by a character of race kind `race`, its draws
    /// from `seed`.
    pub fn open_for(fight: usize, race: u8, seed: u64) -> Self {
        let mut b = Self {
            fight: fight as u8,
            defeated: 0,
            come: 0,
            fell: [0; 32],
            picked: 0,
            lit: 0,
            race,
            seed,
            spent: 0,
            won: false,
            lost: false,
            waits: false,
        };
        b.advance(|_| None);
        b
    }
    pub fn definition(self) -> &'static Fight {
        &table()[usize::from(self.fight)]
    }
    fn index(self, id: u32) -> Option<usize> {
        self.definition().mobs.iter().position(|m| m.id == id)
    }
    fn down(self, i: usize) -> bool {
        self.defeated & (1 << i) != 0
    }
    /// How many monsters wave `k` has (1 to 3).
    fn wave_size(self, k: u8) -> u8 {
        (mix(self.seed ^ u64::from(k).rotate_left(40)) % 3) as u8 + 1
    }
    /// Whether the `i`th monster belongs to this fight as it was drawn: not
    /// one of the character's own race, nor past its wave's size.
    fn taking_part(self, i: usize) -> bool {
        match self.definition().mobs[i].when {
            When::NotRace(r) => r != self.race,
            When::Wave(k, n) => n <= self.wave_size(k),
            _ => true,
        }
    }
    /// Seconds spent since tick `at`.
    fn since(self, at: u32) -> u32 {
        self.spent.saturating_sub(at) / 60
    }
    /// The fight's monsters that come now, `fighting` telling each one's HP
    /// share while it is fought. Returns the ids that joined.
    pub fn advance(&mut self, fighting: impl Fn(u32) -> Fighting) -> Vec<u32> {
        let mut joined = Vec::new();
        if self.won || self.lost {
            return joined;
        }
        let mobs = &self.definition().mobs;
        if self.lit == 0 && fighting(mobs[0].id).is_some() {
            self.lit = self.spent + 1;
        }
        if self.picked == 0 {
            if let Some(i) = mobs.iter().enumerate().position(|(i, m)| {
                m.when == When::Pick && (self.down(i) || fighting(m.id).is_some())
            }) {
                self.picked = i as u8 + 1;
            }
        }
        for (i, m) in mobs.iter().enumerate() {
            if self.come & (1 << i) != 0 || !self.taking_part(i) {
                continue;
            }
            let of = |n: u8| usize::from(n) - 1;
            let comes = match m.when {
                When::Start | When::Pick | When::NotRace(_) => true,
                When::Picked => self.picked > 0,
                When::After(n) => self.down(of(n)),
                When::Hp(n, p) => {
                    !self.down(of(n)) && fighting(mobs[of(n)].id).is_some_and(|hp| hp <= p)
                }
                When::Time(s) => !self.down(0) && self.since(0) >= u32::from(s),
                When::Rise(n, s) => {
                    self.down(of(n)) && self.since(self.fell[of(n)]) >= u32::from(s)
                }
                When::Wave(1, _) => true,
                When::Wave(k, _) => mobs
                    .iter()
                    .enumerate()
                    .filter(|(j, o)| {
                        matches!(o.when, When::Wave(w, _) if w + 1 == k) && self.taking_part(*j)
                    })
                    .all(|(j, _)| self.down(j) && self.since(self.fell[j]) >= WAVE_DELAY),
            };
            if comes {
                self.come |= 1 << i;
                joined.push(m.id);
            }
        }
        joined
    }
    /// Whether monster `id` is up: one of this fight's that has come, not
    /// yet defeated nor sent away by the choice of another, while the fight
    /// is neither won nor lost.
    pub fn calls(self, id: u32) -> bool {
        !self.won
            && !self.lost
            && self
                .index(id)
                .is_some_and(|i| self.come & (1 << i) != 0 && !self.down(i) && !self.sent_away(i))
    }
    /// Whether the `i`th monster was a choice and another was fought.
    fn sent_away(self, i: usize) -> bool {
        self.definition().mobs[i].when == When::Pick
            && self.picked != 0
            && usize::from(self.picked) != i + 1
    }
    /// The choices another choice sent away.
    pub fn away(self) -> impl Iterator<Item = u32> {
        let mobs = &self.definition().mobs;
        (0..mobs.len())
            .filter(move |i| self.sent_away(*i))
            .map(|i| mobs[i].id)
    }
    /// Whether monster `id` is still to come: it joins the area unseen as
    /// the fight opens, for nothing joins while the character fights.
    pub fn reserve(self, id: u32) -> bool {
        self.open_fight()
            && self
                .index(id)
                .is_some_and(|i| self.come & (1 << i) == 0 && self.taking_part(i))
    }
    /// `id` defeated: `true` when it counted.
    pub fn defeat(&mut self, id: u32) -> bool {
        if !self.calls(id) {
            return false;
        }
        let i = self.index(id).unwrap();
        self.defeated |= 1 << i;
        self.fell[i] = self.spent;
        if self.definition().mobs[i].when == When::Pick {
            self.picked = i as u8 + 1;
        }
        true
    }
    pub fn defeats(self) -> usize {
        self.defeated.count_ones() as usize
    }
    /// Every monster the fight needs defeated, not yet credited.
    pub fn winning(self) -> bool {
        !self.won
            && !self.lost
            && self.definition().mobs.iter().enumerate().all(|(i, m)| {
                let come = self.come & (1 << i) != 0;
                self.down(i)
                    || m.add
                    || !self.taking_part(i)
                    || match m.when {
                        When::Pick => self.sent_away(i),
                        When::Hp(..) | When::Time(_) | When::Rise(..) => !come,
                        _ => false,
                    }
            })
    }
    /// Whether the first monster's fuse has burnt down (the fight's
    /// `fuse`).
    pub fn blown(self) -> bool {
        let fuse = self.definition().fuse;
        self.open_fight()
            && fuse > 0
            && self.lit > 0
            && !self.down(0)
            && self.since(self.lit) >= u32::from(fuse)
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
        assert_eq!(t.len(), 81);
        assert_eq!(t.iter().map(|f| f.mobs.len()).sum::<usize>(), 303);
        for f in t {
            assert!(crate::landscapes::VERIFIED.iter().any(|l| l.area == f.zone));
            // The orb is an item the engine carries.
            assert!(f.orb == 0 || crate::inventory::Item::decode(u32::from(f.orb)).is_ok());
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
        // Waughroon Shrine's circle opens its thirteen, and Bastok 7-2's.
        assert_eq!(at_circle(144, 0x0109_02db).count(), 14);
        // Every orb Shami sells opens a fight, the KSNMs' without a cap.
        for orb in ORBS {
            assert!(t.iter().any(|f| f.orb == orb), "{orb}");
        }
        assert_eq!(t.iter().filter(|f| f.level_cap == 0).count(), 21);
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
        // Only the scroll of Absorb-STR, which the engine keeps under a
        // number of its own.
        assert_eq!((rows.len(), carried), (3507, 3498));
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
            format!("fight\tk\t144\t010902db\t1181\t20\t15\tK\n{mob}\n{loot}"),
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

    fn battle_of(key: &str, race: u8) -> (Battle, Vec<u32>) {
        let i = table().iter().position(|f| f.key == key).unwrap();
        let b = Battle::open_for(i, race, 11);
        (b, b.definition().mobs.iter().map(|m| m.id).collect())
    }

    fn pass_seconds(b: &mut Battle, seconds: u32) {
        for _ in 0..seconds * 60 {
            assert!(!b.tick());
        }
        b.advance(|_| None);
    }

    /// Chahnameed's organs come by the clock while his stomach stands; those
    /// that came must fall, those that did not need not.
    #[test]
    fn the_organs_come_by_the_clock() {
        let (mut b, ids) = battle_of("an-awful-autopsy", 0);
        let mut early = b;
        assert!(early.defeat(ids[0]) && early.winning());
        pass_seconds(&mut b, 419);
        assert!(!b.calls(ids[1]) && b.reserve(ids[1]));
        pass_seconds(&mut b, 1);
        assert!(b.calls(ids[1]) && !b.calls(ids[2]));
        assert!(b.defeat(ids[0]) && !b.winning());
        pass_seconds(&mut b, 300);
        assert!(!b.calls(ids[2]));
        assert!(b.defeat(ids[1]) && b.winning());
    }

    /// A hound gets up again half a minute after its fall unless all four
    /// lie down together.
    #[test]
    fn the_hounds_rise_unless_all_are_down() {
        let (mut b, ids) = battle_of("let-sleeping-dogs-die", 0);
        let mut quick = b;
        for id in &ids[..4] {
            assert!(!quick.winning() && quick.defeat(*id));
        }
        assert!(quick.winning());
        assert!(b.defeat(ids[0]));
        pass_seconds(&mut b, 31);
        assert!(b.calls(ids[4]));
        for id in &ids[1..4] {
            assert!(b.defeat(*id));
        }
        assert!(!b.winning());
        assert!(b.defeat(ids[4]) && b.winning());
    }

    /// The time bomb's fuse burns from its first round; the minute over, it
    /// goes off.
    #[test]
    fn the_time_bomb_goes_off_a_minute_into_its_fight() {
        let (mut b, ids) = battle_of("3-2-1", 0);
        pass_seconds(&mut b, 120);
        assert!(!b.blown());
        b.advance(|id| (id == ids[0]).then_some(100));
        for _ in 0..59 * 60 {
            b.tick();
        }
        assert!(!b.blown());
        for _ in 0..61 {
            b.tick();
        }
        assert!(b.blown());
        assert!(b.defeat(ids[0]) && !b.blown() && b.winning());
    }
}
