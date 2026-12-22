//! re752: LandSandBoat's monster tables for the engine's field zones.
//!
//! `content/lsb/` holds four derived copies (GPL-3.0-or-later, LandSandBoat commit
//! `f07e73a8`, data only; see docs/research/provenance.md): the spawn
//! points (`mob-spawn-points.tsv`: entity id, template, a fixed point or a
//! roam region, level range, hour window, respawn and spawn-type overrides,
//! slot), the groups (`mob-groups.tsv`: per zone template its pool, respawn,
//! spawn type, mob type, window and the name the client shows), the pools
//! (`mob-pools.tsv`: species and look model) and the family system
//! (`mob-family-system.tsv`: species > family > ecosystem). Values are
//! LandSandBoat's, in its server frame: y is down and the facing byte runs
//! 0-255 from +x toward -z; [`engine_point`] converts (x, -y, z), the frame
//! re750 and re751 confirmed on owned collision.
//!
//! The engine does not run these rows directly: the offline survey
//! (`asset-cache` example `field_spawn_survey`) matches each row to its
//! zone's owned entity row by name and places it on owned collision, and
//! writes `content/npc/field-spawns.tsv` (`field_spawns`), whose LSB rows
//! the tests check against these tables.
use glam::Vec3;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SPAWN_POINTS: &str = include_str!("../content/lsb/mob-spawn-points.tsv");
pub const GROUPS: &str = include_str!("../content/lsb/mob-groups.tsv");
pub const POOLS: &str = include_str!("../content/lsb/mob-pools.tsv");
pub const FAMILIES: &str = include_str!("../content/lsb/mob-family-system.tsv");
/// re764: the lottery members of the slots (the slots' notorious monsters).
pub const LOTTERY: &str = include_str!("../content/lsb/mob-slot-lottery.tsv");
/// Field spawn revision 29: the notorious monsters whose timer or lottery is
/// in LandSandBoat's scripts, not in its tables.
pub const SCRIPTED_NMS: &str = include_str!("../content/lsb/mob-scripted-nms.tsv");
/// re764: each template's roam flags and roam mods, and its element.
pub const ROAM: &str = include_str!("../content/lsb/mob-roam.tsv");

/// Spawn-type flags (LandSandBoat `xi.spawnType`).
pub const AT_NIGHT: u8 = 0x01;
pub const AT_EVENING: u8 = 0x02;
pub const WEATHER: u8 = 0x04;
pub const FOG: u8 = 0x08;
/// re802: a monster a script calls up (a quest's), never up by itself.
pub const SCRIPTED: u8 = 0x80;

/// Mob-type flag (LandSandBoat `xi.mobType`): a notorious monster.
pub const NOTORIOUS: u8 = 0x02;

/// Roam flags (LandSandBoat `xi.roamFlag`) that keep a monster from the
/// ordinary roaming walk: worms (they burrow instead), ambushers (hidden
/// until someone comes close) and scripted roamers.
pub const ROAM_STILL: u16 = 0x040 | 0x080 | 0x100;

/// The elements, in the order [`element_index`] numbers them.
pub const ELEMENTS: [&str; 8] = [
    "fire", "ice", "wind", "earth", "thunder", "water", "light", "dark",
];

/// The index of a LandSandBoat element name in [`ELEMENTS`].
pub fn element_index(name: &str) -> Option<u8> {
    ELEMENTS.iter().position(|e| *e == name).map(|i| i as u8)
}

/// Where a spawn stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// A fixed point (server frame) and facing byte.
    At([f32; 3], Option<u8>),
    /// A point of one of the named roam regions.
    Region(Vec<String>),
    /// A patrol route; the first waypoint (server frame).
    Route([f32; 3]),
}

/// re911: LandSandBoat templates whose rows the owned entity-name table of
/// this client names otherwise, at the same ids (zone, LandSandBoat
/// template, owned name): Sih Gates' and Woh Gates' `Dullahan_generic`
/// ("Unrelenting Dullahan" at 0b5-0c0, "Wayward Dullahan" at 100-11f) and
/// Beaucedine Glacier [S]'s `GrandGoule` ("Grand'Goule" at 0d2). Field
/// spawn revision 20: the Ghrah of the Grand Palace of Hu'Xzoi (`Eoghrah`,
/// "Eo'ghrah") and The Garden of Ru'Hmet (`Awghrah`, "Aw'ghrah"). Field
/// spawn revision 23: the other species of the Sea (Al'Taieu, the Grand
/// Palace of Hu'Xzoi and The Garden of Ru'Hmet), whose templates drop the
/// owned name's apostrophe. A template ending in `*` names every template
/// it begins (the Aern's one template per job, `Omaern_blm` and the rest;
/// the variants `Omhpemde_nodive`, `Awzdei_Left`). The field spawn survey
/// tries the owned name after LandSandBoat's.
pub const OWNED_NAMES: &[(u16, &str, &str)] = &[
    (268, "Dullahan_generic", "Unrelenting Dullahan"),
    (273, "Dullahan_generic", "Wayward Dullahan"),
    (136, "GrandGoule", "Grand'Goule"),
    (34, "Eoghrah", "Eo'ghrah"),
    (35, "Awghrah", "Aw'ghrah"),
    (33, "Omaern_*", "Om'aern"),
    (33, "Ulaern_*", "Ul'aern"),
    (33, "Omhpemde*", "Om'hpemde"),
    (33, "Ulhpemde*", "Ul'hpemde"),
    (33, "Omphuabo*", "Om'phuabo"),
    (33, "Ulphuabo*", "Ul'phuabo"),
    (33, "Omxzomit_*", "Om'xzomit"),
    (33, "Ulxzomit_*", "Ul'xzomit"),
    (33, "Omyovra*", "Om'yovra"),
    (33, "Ulyovra*", "Ul'yovra"),
    (33, "Aweuvhi*", "Aw'euvhi"),
    (34, "Indoor_aern_*", "Eo'aern"),
    (34, "Eoeuvhi*", "Eo'euvhi"),
    (34, "Eozdei*", "Eo'zdei"),
    (35, "Indoor_aern_*", "Aw'aern"),
    (35, "Aweuvhi*", "Aw'euvhi"),
    (35, "Awzdei*", "Aw'zdei"),
    (35, "Qnzdei*", "Qn'zdei"),
    // Field spawn revision 29.
    (109, "NiZho_Bladebender", "Ni'Zho Bladebender"),
    (109, "BoWho_Warmonger", "Bo'Who Warmonger"),
    (143, "QuVho_Deathhurler", "Qu'Vho Deathhurler"),
    (143, "BuGhi_Howlblade", "Bu'Ghi Howlblade"),
    (143, "ZiGhi_Boneeater", "Zi'Ghi Boneeater"),
    (143, "BeHya_Hundredwall", "Be'Hya Hundredwall"),
    (143, "NoMho_Crimsonarmor", "No'Mho Crimsonarmor"),
    (147, "BiGho_Headtaker_B", "Bi'Gho Headtaker"),
    (147, "DaDha_Hundredmask", "Da'Dha Hundredmask"),
    (147, "GeDha_Evileye", "Ge'Dha Evileye"),
    (147, "ZoKhu_Blackcloud", "Zo'Khu Blackcloud"),
    (147, "GaBhu_Unvanquished", "Ga'Bhu Unvanquished"),
    (148, "ZaDha_Adamantking", "Za'Dha Adamantking"),
    (51, "Zoraal_Jas_Pkuucha", "Zoraal Ja's Pkuucha"),
    (54, "Lamie_No9", "Lamie No.9"),
    (54, "Lamia_No19", "Lamia No.19"),
    (85, "All-Seeing_Onyx_Eye", "All-seeing Onyx Eye"),
    // Field spawn revision 30.
    (147, "GoBhu_Gascon", "Go'Bhu Gascon"),
    (147, "DeVyu_Headhunter", "De'Vyu Headhunter"),
    (92, "EaTho_Cruelheart*", "Ea'Tho Cruelheart"),
    (92, "BaTho_Mercifulheart", "Ba'Tho Mercifulheart"),
    (92, "DaDha_Hundredmask", "Da'Dha Hundredmask"),
    (92, "GaLhu_Nevermolt", "Ga'Lhu Nevermolt"),
    (92, "DiZho_Spongeshell", "Di'Zho Spongeshell"),
    (92, "MuNhi_Thimbletail", "Mu'Nhi Thimbletail"),
    (92, "VaGho_Bloodbasked", "Va'Gho Bloodbasked"),
    (92, "RaDha_Scarscute", "Ra'Dha Scarscute"),
];

/// re911: the owned name of spawn `l` when [`OWNED_NAMES`] has one (the
/// first row whose template is the spawn's, or, ending in `*`, begins it).
pub fn owned_name(l: &SpawnPoint) -> Option<&'static str> {
    OWNED_NAMES
        .iter()
        .find(|(z, t, _)| {
            *z == l.zone
                && match t.strip_suffix('*') {
                    Some(prefix) => l.template.starts_with(prefix),
                    None => *t == l.template,
                }
        })
        .map(|(_, _, n)| *n)
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpawnPoint {
    pub id: u32,
    pub zone: u16,
    pub template: String,
    pub place: Place,
    pub levels: (u8, u8),
    pub window: Option<(u8, u8)>,
    pub respawn: Option<u32>,
    pub spawn_type: Option<u8>,
    pub slot: Option<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub zone: u16,
    pub template: String,
    pub pool: u32,
    /// Seconds.
    pub respawn: u32,
    pub spawn_type: u8,
    pub mob_type: u8,
    pub window: Option<(u8, u8)>,
    pub content: Option<String>,
    pub hp: u32,
    /// The name the client shows (underscores as LandSandBoat writes them).
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub pool: u32,
    pub template: String,
    pub species: String,
    pub species_id: u16,
    pub family: String,
    pub look: String,
    pub model: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    pub id: u16,
    pub name: String,
    pub family_id: u16,
    pub family: String,
    pub ecosystem_id: u8,
    pub ecosystem: String,
}

/// re764: a slot's lottery member (its notorious monster).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lottery {
    /// Percent chance to take the slot when the slot respawns.
    pub chance: u8,
    /// Seconds after its defeat before it can take the slot again.
    pub cooldown: Option<u32>,
}

/// re764: a template's roam behaviour (flags and mods; `None` = the
/// server's default) and its species' element.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Roam {
    pub flags: u16,
    pub distance: Option<u16>,
    /// Seconds between roaming legs.
    pub cool: Option<u16>,
    pub turns: Option<u16>,
    pub dont_roam_home: bool,
    pub element: Option<u8>,
}

pub struct Tables {
    pub spawns: Vec<SpawnPoint>,
    pub groups: BTreeMap<(u16, String), Group>,
    pub pools: BTreeMap<(u32, String), Pool>,
    pub species: BTreeMap<String, Species>,
    pub lottery: BTreeMap<u32, Lottery>,
    pub roam: BTreeMap<(u16, String), Roam>,
    pub scripted: BTreeMap<u32, ScriptedNm>,
}

/// Field spawn revision 30: what a notorious monster waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NmSky {
    /// An element's weather ([`ELEMENTS`] index).
    Weather(u8),
    FullMoon,
    NewMoon,
}

/// Field spawn revision 29: a notorious monster its LandSandBoat script
/// brings up.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptedNm {
    /// Seconds after its defeat, or its lottery's cooldown.
    pub respawn: u32,
    /// The LandSandBoat spawn whose return draws it, and its chance in
    /// percent. `None`: timed.
    pub lottery: Option<(u32, u8)>,
    /// Revision 30: the weather or moon it needs.
    pub sky: Option<NmSky>,
    /// Revision 30: the Vana'diel hours it is up.
    pub hours: Option<(u8, u8)>,
    /// Where it may stand (server frame); the engine takes the first with
    /// owned ground.
    pub points: Vec<[f32; 3]>,
}

fn lines(source: &str) -> impl Iterator<Item = Vec<&str>> {
    source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').collect())
}

fn opt<T: std::str::FromStr>(s: &str) -> Result<Option<T>, String> {
    if s == "-" {
        return Ok(None);
    }
    s.parse()
        .map(Some)
        .map_err(|_| format!("LandSandBoat table value: {s}"))
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse()
        .map_err(|_| format!("LandSandBoat table value: {s}"))
}

fn window(start: &str, end: &str) -> Result<Option<(u8, u8)>, String> {
    Ok(match (opt::<u8>(start)?, opt::<u8>(end)?) {
        (Some(a), Some(b)) if a < 24 && b < 24 => Some((a, b)),
        (None, None) => None,
        _ => return Err(format!("LandSandBoat window {start}..{end}")),
    })
}

fn parse() -> Result<Tables, String> {
    let mut spawns = Vec::new();
    for f in lines(SPAWN_POINTS) {
        if f.len() != 17 {
            return Err(format!("mob_spawn_points row needs 17 columns: {f:?}"));
        }
        let id = u32::from_str_radix(f[0], 16).map_err(|_| "mob_spawn_points id")?;
        let zone: u16 = num(f[1])?;
        if id & 0xff00_0000 != 0x0100_0000 || (id >> 12) & 0xfff != u32::from(zone) {
            return Err(format!(
                "mob_spawn_points id {id:#010x} outside zone {zone}"
            ));
        }
        let point = || -> Result<[f32; 3], String> { Ok([num(f[5])?, num(f[6])?, num(f[7])?]) };
        let place = match f[4] {
            "at" => Place::At(point()?, opt(f[8])?),
            "path" | "circuit" => Place::Route(point()?),
            "region" => Place::Region(f[9].split(',').map(str::to_owned).collect()),
            k => return Err(format!("mob_spawn_points kind {k}")),
        };
        spawns.push(SpawnPoint {
            id,
            zone,
            template: f[3].to_owned(),
            place,
            levels: (num(f[10])?, num(f[11])?),
            window: window(f[12], f[13])?,
            respawn: opt(f[14])?,
            spawn_type: opt(f[15])?,
            slot: opt(f[16])?,
        });
    }
    spawns.sort_by_key(|s| s.id);
    if spawns.windows(2).any(|w| w[0].id == w[1].id) {
        return Err("Duplicate mob_spawn_points id".into());
    }
    let mut groups = BTreeMap::new();
    for f in lines(GROUPS) {
        if f.len() != 11 {
            return Err(format!("mob_groups row needs 11 columns: {f:?}"));
        }
        let g = Group {
            zone: num(f[0])?,
            template: f[1].to_owned(),
            pool: num(f[2])?,
            respawn: num(f[3])?,
            spawn_type: num(f[4])?,
            mob_type: num(f[5])?,
            window: window(f[6], f[7])?,
            content: (f[8] != "-").then(|| f[8].to_owned()),
            hp: num(f[9])?,
            name: f[10].to_owned(),
        };
        groups.insert((g.zone, g.template.clone()), g);
    }
    let mut pools = BTreeMap::new();
    for f in lines(POOLS) {
        if f.len() != 7 {
            return Err(format!("mob_pools row needs 7 columns: {f:?}"));
        }
        let p = Pool {
            pool: num(f[0])?,
            template: f[1].to_owned(),
            species: f[2].to_owned(),
            species_id: num(f[3])?,
            family: f[4].to_owned(),
            look: f[5].to_owned(),
            model: num(f[6])?,
        };
        pools.insert((p.pool, p.template.clone()), p);
    }
    let mut species = BTreeMap::new();
    for f in lines(FAMILIES) {
        if f.len() != 6 {
            return Err(format!("mob_family_system row needs 6 columns: {f:?}"));
        }
        let s = Species {
            id: num(f[0])?,
            name: f[1].to_owned(),
            family_id: num(f[2])?,
            family: f[3].to_owned(),
            ecosystem_id: num(f[4])?,
            ecosystem: f[5].to_owned(),
        };
        species.insert(s.name.clone(), s);
    }
    let mut lottery = BTreeMap::new();
    for f in lines(LOTTERY) {
        if f.len() != 4 {
            return Err(format!("slot lottery row needs 4 columns: {f:?}"));
        }
        let id = u32::from_str_radix(f[0], 16).map_err(|_| "slot lottery id")?;
        let chance: u8 = num(f[2])?;
        if chance == 0 || chance > 100 || lottery.contains_key(&id) {
            return Err(format!("slot lottery row {f:?}"));
        }
        lottery.insert(
            id,
            Lottery {
                chance,
                cooldown: opt(f[3])?,
            },
        );
    }
    let mut roam = BTreeMap::new();
    for f in lines(ROAM) {
        if f.len() != 8 {
            return Err(format!("roam row needs 8 columns: {f:?}"));
        }
        let r = Roam {
            flags: num(f[2])?,
            distance: opt(f[3])?,
            cool: opt(f[4])?,
            turns: opt(f[5])?,
            dont_roam_home: opt::<u8>(f[6])?.is_some_and(|v| v != 0),
            element: match f[7] {
                "-" => None,
                e => Some(element_index(e).ok_or_else(|| format!("roam element {e}"))?),
            },
        };
        roam.insert((num(f[0])?, f[1].to_owned()), r);
    }
    for s in &spawns {
        if !groups.contains_key(&(s.zone, s.template.clone())) {
            return Err(format!(
                "mob_spawn_points {:#010x}: no group {}",
                s.id, s.template
            ));
        }
    }
    for id in lottery.keys() {
        if spawns.binary_search_by_key(id, |s| s.id).is_err() {
            return Err(format!("slot lottery {id:#010x}: no spawn"));
        }
    }
    let mut scripted = BTreeMap::new();
    for f in lines(SCRIPTED_NMS) {
        if f.len() != 6 {
            return Err(format!("scripted NM row needs 6 columns: {f:?}"));
        }
        let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| "scripted NM id".to_string());
        let id = hex(f[0])?;
        let bad = || format!("scripted NM kind: {f:?}");
        let mut sky = None;
        let lottery = match (f[1], f[3]) {
            ("lottery", ph) => Some((hex(ph)?, num::<u8>(f[4])?)),
            ("timed", "-") => None,
            ("cooldown", "-") if f[4] == "-" => None,
            ("weather", e) => {
                sky = Some(NmSky::Weather(element_index(e).ok_or_else(bad)?));
                None
            }
            ("moon", "full") => {
                sky = Some(NmSky::FullMoon);
                None
            }
            ("moon", "new") => {
                sky = Some(NmSky::NewMoon);
                None
            }
            _ => return Err(bad()),
        };
        let hours = match f[4].split_once('-') {
            _ if lottery.is_some() || f[4] == "-" => None,
            Some((a, b)) => window(a, b)?,
            None => return Err(bad()),
        };
        let points = f[5]
            .split(';')
            .map(|p| {
                let v: Vec<f32> = p.split(',').map(num).collect::<Result<_, _>>()?;
                <[f32; 3]>::try_from(v).map_err(|_| format!("scripted NM point {p}"))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let nm = ScriptedNm {
            respawn: num(f[2])?,
            lottery,
            sky,
            hours,
            points,
        };
        let known = |id: &u32| spawns.binary_search_by_key(id, |s| s.id).is_ok();
        if nm.respawn == 0
            || !known(&id)
            || nm
                .lottery
                .is_some_and(|(ph, c)| !known(&ph) || !(1..=100).contains(&c))
            || scripted.insert(id, nm).is_some()
        {
            return Err(format!("scripted NM row {f:?}"));
        }
    }
    Ok(Tables {
        scripted,
        spawns,
        groups,
        pools,
        species,
        lottery,
        roam,
    })
}

/// The parsed tables.
pub fn tables() -> Result<&'static Tables, String> {
    static DATA: OnceLock<Result<Tables, String>> = OnceLock::new();
    DATA.get_or_init(parse).as_ref().map_err(Clone::clone)
}

impl Tables {
    pub fn spawn(&self, id: u32) -> Option<&SpawnPoint> {
        self.spawns
            .binary_search_by_key(&id, |s| s.id)
            .ok()
            .map(|i| &self.spawns[i])
    }
    pub fn zone_spawns(&self, zone: u16) -> impl Iterator<Item = &SpawnPoint> {
        self.spawns.iter().filter(move |s| s.zone == zone)
    }
    pub fn group(&self, s: &SpawnPoint) -> &Group {
        &self.groups[&(s.zone, s.template.clone())]
    }
    pub fn pool(&self, s: &SpawnPoint) -> Option<&Pool> {
        let g = self.group(s);
        self.pools.get(&(g.pool, g.template.clone()))
    }
    /// The name the client shows for this spawn (LandSandBoat's underscores
    /// as spaces).
    pub fn name(&self, s: &SpawnPoint) -> String {
        self.group(s).name.replace('_', " ")
    }
    /// Respawn seconds: the spawn's override, else its group's.
    pub fn respawn(&self, s: &SpawnPoint) -> u32 {
        s.respawn.unwrap_or(self.group(s).respawn)
    }
    /// re764: the spawn's spawn-type flags (its override, else its group's).
    pub fn spawn_type(&self, s: &SpawnPoint) -> u8 {
        s.spawn_type.unwrap_or(self.group(s).spawn_type)
    }
    /// re764: whether the spawn is a notorious monster.
    pub fn notorious(&self, s: &SpawnPoint) -> bool {
        self.group(s).mob_type & NOTORIOUS != 0
    }
    /// re764: the slot lottery of a notorious slot member.
    pub fn lottery(&self, s: &SpawnPoint) -> Option<Lottery> {
        self.lottery.get(&s.id).copied()
    }
    /// Field spawn revision 29: its script's timer or lottery.
    pub fn scripted_nm(&self, s: &SpawnPoint) -> Option<&ScriptedNm> {
        self.scripted.get(&s.id)
    }
    /// re764: the spawn's roam behaviour (its template's).
    pub fn roam(&self, s: &SpawnPoint) -> Option<&Roam> {
        self.roam.get(&(s.zone, s.template.clone()))
    }
    /// re764: the element whose weather brings a weather spawn out (the
    /// elementals of spawn type 4), `None` for every other spawn.
    pub fn weather_element(&self, s: &SpawnPoint) -> Option<u8> {
        if self.spawn_type(s) & WEATHER == 0 {
            return None;
        }
        self.roam(s).and_then(|r| r.element)
    }
    /// The Vana'diel hours the spawn is up (start..end, wrapping past
    /// midnight): its own window, else its group's, else the spawn type's
    /// (at night 20-4, at evening 18-6, fog 2-7). `None`: always.
    pub fn window(&self, s: &SpawnPoint) -> Option<(u8, u8)> {
        if let Some(hours) = self.scripted_nm(s).and_then(|n| n.hours) {
            return Some(hours);
        }
        let g = self.group(s);
        let kind = s.spawn_type.unwrap_or(g.spawn_type);
        s.window.or(g.window).or(if kind & AT_NIGHT != 0 {
            Some((20, 4))
        } else if kind & AT_EVENING != 0 {
            Some((18, 6))
        } else if kind & FOG != 0 {
            Some((2, 7))
        } else {
            None
        })
    }
}

/// A server-frame point in the engine frame (y up): (x, -y, z).
pub fn engine_point(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], p[2])
}

/// Whether Vana'diel `hour` lies in window `(start, end)` (start inclusive,
/// end exclusive, wrapping past midnight).
pub fn in_window(window: (u8, u8), hour: u8) -> bool {
    let (a, b) = window;
    if a <= b {
        (a..b).contains(&hour)
    } else {
        hour >= a || hour < b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_parse_and_join() {
        let t = tables().unwrap();
        assert!(t.spawns.len() > 15_000);
        // West Ronfaure's first Wild Rabbit (region n_6, level 1) and its
        // night slot partner, Ding Bats 20-6.
        let rabbit = t.spawn(0x0106_4006).unwrap();
        assert_eq!(t.name(rabbit), "Wild Rabbit");
        assert_eq!(rabbit.place, Place::Region(vec!["n_6".into()]));
        assert_eq!(rabbit.levels, (1, 1));
        assert_eq!(t.window(rabbit), None);
        let bats = t.spawn(0x0106_4015).unwrap();
        assert_eq!(t.name(bats), "Ding Bats");
        assert_eq!(t.window(bats), Some((20, 6)));
        assert_eq!(bats.slot, rabbit.slot);
        let pool = t.pool(rabbit).unwrap();
        assert_eq!((pool.species.as_str(), pool.model), ("rabbit", 268));
        assert_eq!(t.species["rabbit"].family, "rabbit");
        for s in &t.spawns {
            let p = t.pool(s);
            assert!(p.is_some(), "{:#010x}", s.id);
            assert!(s.levels.0 <= s.levels.1, "{:#010x}", s.id);
        }
    }

    #[test]
    fn windows_wrap_past_midnight() {
        assert!(in_window((20, 6), 23) && in_window((20, 6), 0) && in_window((20, 6), 5));
        assert!(!in_window((20, 6), 6) && !in_window((20, 6), 12));
        assert!(in_window((6, 20), 6) && !in_window((6, 20), 20));
        assert_eq!(engine_point([1., -2., 3.]), Vec3::new(1., 2., 3.));
    }
}
