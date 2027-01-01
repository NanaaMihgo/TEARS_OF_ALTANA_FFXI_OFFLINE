//! Field monster spawns across the world (re749, LandSandBoat's from re752).
//!
//! The client files carry no monster spawn positions (the server sends
//! them). From re752 the spawns come from LandSandBoat's tables wherever
//! they cover a zone (`lsb_mobs`, `content/lsb/`): the survey matches each
//! LandSandBoat spawn to its zone's owned entity row by name, places a
//! fixed point at its retail spot on owned collision and a roam-region
//! spawn at a point of its region there, and takes its level range,
//! respawn and hour window (its own, its group's or its spawn type's; the
//! day member of a slot whose night member is windowed takes the other
//! hours). Zones LandSandBoat does not cover keep re749's engine-authored
//! spread. The result is `content/npc/field-spawns.tsv`. Identity is
//! owned data: each row's entity id, source row and name are a row of the
//! zone's owned entity-name table (checked by the owned survey,
//! `asset-cache` example `field_spawn_survey`, and its owned test), and only
//! species the engine draws with a real owned rig
//! (`asset_cache::monster_models`) are used.
//!
//! Four kinds of rows:
//! * `lsb`: a LandSandBoat fixed spawn point (or a route's first waypoint)
//!   at its retail spot, (x, -y, z) on owned collision;
//! * `lsb-region`: a LandSandBoat roam-region spawn at a point of its
//!   region (the survey's spread over the region on owned collision);
//! * `camp`: an engine-authored camp of a species where general knowledge
//!   of the original game places that species' camps in the zone (beastmen
//!   by their strongholds and the zone exits toward them, the rarabs, bees
//!   and lizards of the open fields near the city gates, ...), anchored on
//!   owned landmarks (zone exits, the area entry) and placed on ground the
//!   body flood reaches;
//! * `spread`: groups of the zone's own owned roster spread across the
//!   rest of the reachable ground (farthest-point sampling over a body
//!   flood of the owned collision), levels within the zone's authored
//!   level range.
//!
//! For `camp` and `spread` rows, positions, levels, groups and the
//! five-minute respawn are ENGINE-AUTHORED server data; `lsb` rows take
//! LandSandBoat's (GPL-3.0-or-later data). Statistics stay the engine's level
//! profile for every row. Everything is checked on
//! owned collision when baked (`Definition::validate_scene`) and again by
//! the authority on load. A population that gains field spawns keeps every
//! historical actor, entry and binding exactly (`extend`); saves upgrade by
//! the explicit additive migration (`world_host::population_migration`
//! `Expansion::FieldSpawns`).
//!
//! **Revisions (re756).** Each row carries the table revision that added
//! it (1: re749/re752; 2: re756, the species re756 gave owned rigs). A
//! zone's rows are added in revision order, then by id, so a population
//! grown by an earlier revision grows by exactly the later revision's rows
//! (`extend` skips the rows it already holds) to the same definition as a
//! population grown from its field-free predecessor in one step: a save
//! upgraded once stays upgradeable. Rows of a released revision never
//! change.
//!
//! **Conditions (re764, revision 3, format 4).** A row may carry a spawn
//! condition: `nm` (a LandSandBoat notorious monster with its own timed
//! respawn, up to [`MAX_NM_RESPAWN_SECONDS`]), `nm:<placeholder>:<chance>`
//! (a slot's lottery NM: it waits until its placeholder, the slot's
//! ordinary member, respawns, then takes the slot with that chance per
//! respawn; its respawn column is the slot's cooldown after its defeat;
//! `area_combat` holds and draws it, the authority hides the placeholder
//! while it is up; revision 22: `nm:<first>+<count>:<chance>`, a script's
//! lottery over `count` consecutive placeholders, any of whose respawns
//! draws it, all hidden while it is up) or `weather:<element>` (an
//! elemental that is up only
//! while its zone's weather, `zone_weather`, brings its element). Rows of
//! revisions 1 and 2 carry none. A field spawn's roaming follows its
//! LandSandBoat template ([`roam`]).
//!
//! **Quest spawns (re802, revision 9).** `quest:<id>`: a monster a Crystal
//! War quest calls up (LandSandBoat's scripted spawn, its spawn point and
//! levels; The Tigress Strikes' War Lynx in Fort Karugo-Narugo [S]). The
//! table holds it as data only: it is never up by itself ([`dormant_row`]);
//! the authority brings it up for the quest.
use crate::area::{Actor, Definition, Role};
use crate::lsb_mobs::NmSky;
use glam::Vec3;
use std::sync::OnceLock;

/// The authored table (`content/npc/field-spawns.tsv`).
pub const SOURCE: &str = include_str!("../content/npc/field-spawns.tsv");

/// Respawn after a defeat of a `camp` or `spread` row, in seconds (five
/// minutes; engine policy). `lsb` rows carry LandSandBoat's.
pub const RESPAWN_SECONDS: u32 = 5 * 60;

/// The longest respawn a row may carry, in seconds.
pub const MAX_RESPAWN_SECONDS: u32 = 2 * 60 * 60;

/// re764: the longest respawn (or lottery cooldown) a notorious monster's
/// row may carry, in seconds (LandSandBoat's NMs return after up to a day;
/// the session respawn rate shortens it).
pub const MAX_NM_RESPAWN_SECONDS: u32 = 24 * 60 * 60;

/// re764: the respawn a notorious row takes from LandSandBoat's `seconds`
/// (its respawn, or its slot cooldown): as given, at most
/// [`MAX_NM_RESPAWN_SECONDS`]; none (0) is the engine's five minutes.
pub fn nm_respawn(seconds: u32) -> u32 {
    if seconds == 0 {
        RESPAWN_SECONDS
    } else {
        seconds.min(MAX_NM_RESPAWN_SECONDS)
    }
}

/// The respawn an `lsb` row takes from LandSandBoat's `seconds`: as given,
/// at most [`MAX_RESPAWN_SECONDS`]; none (0) is the engine's five minutes.
pub fn lsb_respawn(seconds: u32) -> u32 {
    if seconds == 0 {
        RESPAWN_SECONDS
    } else {
        seconds.min(MAX_RESPAWN_SECONDS)
    }
}

/// First stable enemy definition id of the field level profiles.
const ENEMY_BASE: u32 = 7000;
/// re764: the notorious level profiles follow at 7100 + level.
const NM_ENEMY_OFFSET: u32 = 100;
/// re810: a level's overflow definition follows at 7400 + level (7500 +
/// level for a notorious level), past the quest monsters' 7300 block.
/// re839: a second overflow at 7800 + level (7900 + level). re905: a
/// third at 8200 + level (8300 + level).
const OVERFLOW_OFFSET: u32 = 400;

/// re764: a notorious monster's level profile (engine balance): twice the
/// hit points of [`profile`] and a quarter more damage.
pub fn nm_profile(level: u8) -> (u16, u16) {
    let (hp, damage) = profile(level);
    (hp.saturating_mul(2), damage + damage.div_ceil(4))
}

/// re764: when a field spawn may be up (beside its hour window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    /// An ordinary monster.
    Always,
    /// A notorious monster on its own timed respawn.
    Notorious,
    /// A slot's lottery notorious monster: up only once it has taken the
    /// slot from its `placeholder` (`chance` percent per placeholder
    /// respawn, after its cooldown). Revision 22: a script's lottery
    /// (LandSandBoat's `phList`) draws from `count` placeholders, the
    /// consecutive ids from `placeholder` (`nm:<first>+<count>:<chance>`).
    Lottery {
        placeholder: u32,
        count: u8,
        chance: u8,
    },
    /// Revision 30: a notorious monster on its own respawn, up only in the
    /// weather or under the moon it waits for (`lsb_mobs::NmSky`).
    NotoriousSky(crate::lsb_mobs::NmSky),
    /// Up only while its zone's weather brings this element
    /// (`lsb_mobs::ELEMENTS` index).
    Weather(u8),
    /// re802: called up by Crystal War quest `id` (`crystal_war`); never
    /// up by itself.
    Quest(u8),
}

impl Condition {
    pub fn notorious(self) -> bool {
        matches!(
            self,
            Self::Notorious | Self::Lottery { .. } | Self::NotoriousSky(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lsb,
    LsbRegion,
    Camp,
    Spread,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub zone: u16,
    pub id: u32,
    pub source_row: u32,
    pub name: String,
    pub level: u8,
    pub home: Vec3,
    pub radius: f32,
    pub height: f32,
    pub kind: Kind,
    /// Group number within the zone (members of a camp share one; for
    /// `lsb` rows the LandSandBoat slot + 1, 0 when none).
    pub group: u16,
    /// Respawn after a defeat, in seconds.
    pub respawn: u32,
    /// The Vana'diel hours it is up (start..end, wrapping), `None` always.
    pub window: Option<(u8, u8)>,
    /// The LandSandBoat spawn id it was placed from.
    pub lsb: Option<u32>,
    /// The table revision that added the row (1: re749/re752, 2: re756,
    /// 3: re764, 4: re767, 5: re772, 6: re778, 7: re797, 8: re800, 9: re802,
    /// 10: re803, 11: re806, 12: re810, 13: re814, 14: re816, 15: re839,
    /// 16: re860, 17: re904 and re905, 18 to 32: see [`REVISION`]).
    pub revision: u8,
    /// re764: the spawn condition (`Always` for revisions 1 and 2).
    pub condition: Condition,
}

/// The newest table revision (re767: 4, the spawns of the species re767
/// gave hostile rigs: gigas, shadows, elementals, the later-range models
/// and the notorious monsters' own models; re772: 5, the spawns those
/// species had no room for under the 128-actor area bound and the 96
/// ordinary rows per zone; re778: 6, the gnats, model 2012, given a rig
/// by the death-overlay export; re797: 7, the spawns of the three [S]
/// areas new in the catalog, Batallia Downs [S], Rolanberry Fields [S] and
/// Sauromugue Champaign [S]; re800: 8, the spawns of East Ronfaure [S],
/// North Gustaberg [S] and West Sarutabaruta [S]; re802: 9, the spawns of
/// Fort Karugo-Narugo [S] and Crawlers' Nest [S], with The Tigress Strikes'
/// War Lynx as a quest spawn; re803: 10, the spawns of
/// Abyssea - Konschtat, Abyssea - Tahrongi and Abyssea - La Theine; re806:
/// 11, the spawns of Vunkerl Inlet [S], Grauberg [S], Garlaige Citadel [S]
/// and The Eldieme Necropolis [S]; re810: 12, the spawns of Abyssea -
/// Attohwa, Misareaux, Vunkerl, Altepa, Uleguerand and Grauberg; re814:
/// 13, the spawns of La Vaule [S]; re816: 14, the spawns of Yahse Hunting
/// Grounds and Ceizak Battlegrounds). re839: 15, the spawns of Rala Waterways, Yorcia Weald and Cirdas
/// Caverns. re860: 16, the spawns of Beaucedine Glacier [S] (in the
/// catalog since re855 without monsters; its population grows) and
/// Xarcabard [S]. re905: 17, the spawns of Castle Zvahl Baileys [S] and
/// the Beaucedine Glacier [S] and Xarcabard [S] species re905 rigged
/// (gigas, kindred, taurus, corpselight, ruszor, gargouille, imp,
/// amphiptere and dragon; both populations grow); re904's share of 17,
/// the spawns of Foret de Hennetiel and Sih Gates (in the catalog since
/// re871 without monsters; their populations grow). 18: the spawns of the
/// areas the mission packs had left with their mission actors only (the
/// Promathia and Aht Urhgan fields and dungeons, The Sanctuary of Zi'Tah,
/// Behemoth's Dominion, Ru'Aun Gardens, the Den of Rancor and Castle
/// Zvahl) and of Beadeaux [S]; their populations grow. 19: the spawns of
/// the original and Zilart dungeons new in the catalog (The Boyahda Tree,
/// Dragon's Aery, Toraimarai Canal, Sea Serpent Grotto, Dangruf Wadi, the
/// Horutoto Ruins, Gusgen Mines, the Maze of Shakhrami, Ifrit's Cauldron,
/// Gustav Tunnel and the Labyrinth of Onzozo). 20: the spawns of the
/// species whose looks are assembled on a base model's rig (the Mamool Ja,
/// Lamiae, Merrows, Trolls and Qutrubs of Aht Urhgan and the Ghrah), which
/// revision 18 left out; their zones' populations grow again. 21: the Sky,
/// Ve'Lugannon Palace and The Shrine of Ru'Avitau (new in the catalog
/// without monsters; Ru'Aun Gardens has held its spawns since 18). 22:
/// Ru'Aun Gardens' Despot, the lottery notorious monster of its script
/// (`crate::sky`), and its sixteen placeholder Groundskeepers (LandSandBoat
/// event monsters, which no survey revision took); written by hand at
/// LandSandBoat's points on the owned floor, not by the survey. 23: the
/// Sea's other species (Al'Taieu, until then without field monsters, and
/// the Aern of the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet). 24:
/// the ten original Dynamis areas (`crate::dynamis`; new in the catalog
/// without monsters). 25: the Sea's species whose looks convert since
/// their engine-authored fits (`asset_cache::creature::Fit`): the Phuabo,
/// Hpemde, Euvhi, Zdei and Yovra of Al'Taieu, the Grand Palace of Hu'Xzoi
/// and The Garden of Ru'Hmet (their populations grow). 26: the species of
/// six Abyssea areas whose looks convert now (Abyssea - Konschtat,
/// Tahrongi, La Theine, Attohwa, Altepa and Grauberg; the monsters whose
/// drops call the ???' notorious monsters, `crate::abyssea_nms`; their
/// populations grow). 27: the level-99 areas Escha - Zi'Tah, Escha -
/// Ru'Aun and Reisenjima (`crate::level99_areas`; new in the catalog without
/// monsters); LandSandBoat's levels (50 to 126) are bound at 75 as every
/// field spawn's, and those of 70 and above follow a character past 75
/// (`crate::post75::scaled_level`). 28: the spawns of Al'Taieu, The
/// Garden of Ru'Hmet and The Shrine of Ru'Avitau that the survey's bound of
/// 288 ordinary spawns an area left out (among them Al'Taieu's nine
/// Aw'euvhi, whose falls give Limbus's cards, `crate::limbus`); the area
/// bound is 512 actors now (`crate::area::MAX_ACTORS`) and the survey's
/// ordinary bound 448. Their populations grow. 29: the notorious monsters
/// whose timer or lottery LandSandBoat keeps in a script (Tococo, Bedrock
/// Barry, Numbing Norman, Duke Decapod and others,
/// [`crate::lsb_mobs::ScriptedNm`]); their zones' populations grow.
/// 30: the notorious monsters a weather, a moon or an hour brings out, those
/// whose looks convert since revision 29, and those whose trigger the engine
/// does not serve, on a timer (ENGINE).
/// 31: Ambusher Antlion, and the second Carnero and Leaping Lizzy,
/// each sharing her twin's placeholder.
/// 32: Caedarva Mire's Khimaira.
pub const REVISION: u8 = 32;

impl Spawn {
    /// Respawn after a defeat, in 60 Hz ticks.
    pub fn respawn_ticks(&self) -> u32 {
        self.respawn * 60
    }
}

/// Parse a field spawn table: the current format 4 (re764: a condition
/// column), format 3 (re756's, 16 columns) or format 2 (re752's, 15
/// columns: every row revision 1); the survey reads an older one as the
/// released base it grows.
pub fn parse(source: &str) -> Result<Vec<Spawn>, String> {
    let mut lines = source
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim_end())
        .filter(|l| !l.trim().is_empty());
    let columns = match lines.next().map(str::trim) {
        Some("FFXI_FIELD_SPAWNS 4") => 17,
        Some("FFXI_FIELD_SPAWNS 3") => 16,
        Some("FFXI_FIELD_SPAWNS 2") => 15,
        _ => return Err("Unknown field spawn table".into()),
    };
    let mut out: Vec<Spawn> = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != columns {
            return Err(format!("Field spawn row needs {columns} columns: {line}"));
        }
        let num = |s: &str| -> Result<f32, String> {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("Field spawn number: {s}"))
        };
        let int = |s: &str| -> Result<u32, String> {
            s.strip_prefix("0x")
                .map_or_else(|| s.parse(), |h| u32::from_str_radix(h, 16))
                .map_err(|_| format!("Field spawn integer: {s}"))
        };
        let zone = u16::try_from(int(f[0])?).map_err(|_| "Field spawn zone")?;
        let id = int(f[1])?;
        let level = u8::try_from(int(f[4])?).map_err(|_| "Field spawn level")?;
        let spawn = Spawn {
            zone,
            id,
            source_row: int(f[2])?,
            name: f[3].to_owned(),
            level,
            home: Vec3::new(num(f[5])?, num(f[6])?, num(f[7])?),
            radius: num(f[8])?,
            height: num(f[9])?,
            kind: match f[10] {
                "lsb" => Kind::Lsb,
                "lsb-region" => Kind::LsbRegion,
                "camp" => Kind::Camp,
                "spread" => Kind::Spread,
                _ => return Err("Field spawn kind".into()),
            },
            group: u16::try_from(int(f[11])?).map_err(|_| "Field spawn group")?,
            respawn: int(f[12])?,
            window: match f[13] {
                "-" => None,
                w => {
                    let (a, b) = w.split_once('-').ok_or("Field spawn window")?;
                    let (a, b) = (int(a)?, int(b)?);
                    if a >= 24 || b >= 24 || a == b {
                        return Err("Field spawn window".into());
                    }
                    Some((a as u8, b as u8))
                }
            },
            lsb: match f[14] {
                "-" => None,
                v => Some(int(v)?),
            },
            revision: match f.get(15) {
                None => 1,
                Some(r) => u8::try_from(int(r)?)
                    .ok()
                    .filter(|r| (1..=REVISION).contains(r))
                    .ok_or("Field spawn revision")?,
            },
            condition: match f.get(16).copied() {
                None | Some("-") => Condition::Always,
                Some("nm") => Condition::Notorious,
                Some("nm:moon:full") => Condition::NotoriousSky(NmSky::FullMoon),
                Some("nm:moon:new") => Condition::NotoriousSky(NmSky::NewMoon),
                Some(c) => {
                    if let Some(e) = c.strip_prefix("nm:weather:") {
                        Condition::NotoriousSky(NmSky::Weather(
                            crate::lsb_mobs::element_index(e).ok_or("Field spawn weather")?,
                        ))
                    } else if let Some(e) = c.strip_prefix("weather:") {
                        Condition::Weather(
                            crate::lsb_mobs::element_index(e).ok_or("Field spawn weather")?,
                        )
                    } else if let Some(q) = c.strip_prefix("quest:") {
                        Condition::Quest(
                            q.parse::<u8>()
                                .ok()
                                .filter(|q| *q <= crate::crystal_war::MAX_ID)
                                .ok_or("Field spawn quest")?,
                        )
                    } else {
                        let mut p = c.split(':');
                        match (p.next(), p.next(), p.next(), p.next()) {
                            (Some("nm"), Some(ph), Some(chance), None) => {
                                let (ph, count) = match ph.split_once('+') {
                                    None => (ph, 1),
                                    Some((ph, n)) => (
                                        ph,
                                        u8::try_from(int(n)?)
                                            .ok()
                                            .filter(|n| *n >= 2)
                                            .ok_or("Field spawn lottery placeholders")?,
                                    ),
                                };
                                Condition::Lottery {
                                    placeholder: int(ph)?,
                                    count,
                                    chance: u8::try_from(int(chance)?)
                                        .ok()
                                        .filter(|c| (1..=100).contains(c))
                                        .ok_or("Field spawn lottery chance")?,
                                }
                            }
                            _ => return Err(format!("Field spawn condition: {line}")),
                        }
                    }
                }
            },
        };
        let lsb_kind = matches!(spawn.kind, Kind::Lsb | Kind::LsbRegion);
        let max = if spawn.condition.notorious() {
            MAX_NM_RESPAWN_SECONDS
        } else {
            MAX_RESPAWN_SECONDS
        };
        if spawn.lsb.is_some() != lsb_kind
            || !(1..=max).contains(&spawn.respawn)
            || (!lsb_kind
                && (spawn.respawn != RESPAWN_SECONDS
                    || spawn.window.is_some()
                    || spawn.condition != Condition::Always))
            || (spawn.revision < 3 && spawn.condition != Condition::Always)
            || (spawn.revision < 9 && matches!(spawn.condition, Condition::Quest(_)))
        {
            return Err(format!("Field spawn source, respawn or window: {line}"));
        }
        if id & 0xff00_0000 != 0x0100_0000
            || (id >> 12) & 0xfff != u32::from(zone)
            || !(1..=75).contains(&level)
            || spawn.name.is_empty()
            || out.iter().any(|s| s.id == id)
        {
            return Err(format!("Invalid or duplicate field spawn row: {line}"));
        }
        out.push(spawn);
    }
    // A lottery NM's placeholder is an ordinary row of its zone, holding
    // one lottery: one NM, or (revision 31) two of a name and chance.
    let mut placeholders = std::collections::BTreeMap::new();
    for s in &out {
        for placeholder in placeholders_of(s.condition) {
            if !out.iter().any(|p| {
                p.id == placeholder && p.zone == s.zone && p.condition == Condition::Always
            }) || placeholders
                .insert(placeholder, s)
                .is_some_and(|o: &Spawn| {
                    (o.name != s.name || o.condition != s.condition)
                        || s.revision.max(o.revision) < 31
                })
            {
                return Err(format!(
                    "Field spawn {:#010x}: placeholder {placeholder:#010x}",
                    s.id
                ));
            }
        }
    }
    out.sort_by_key(|s| (s.zone, s.revision, s.id));
    Ok(out)
}

/// Every field spawn, sorted by zone, revision and id.
pub fn table() -> Result<&'static [Spawn], String> {
    static DATA: OnceLock<Result<Vec<Spawn>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

/// The field spawn with this entity id.
pub fn spawn(id: u32) -> Option<&'static Spawn> {
    static INDEX: OnceLock<std::collections::HashMap<u32, usize>> = OnceLock::new();
    let table = table().ok()?;
    let index = INDEX.get_or_init(|| table.iter().enumerate().map(|(i, s)| (s.id, i)).collect());
    index.get(&id).map(|&i| &table[i])
}

/// The field spawn monster `id` of `zone` is, or is one more of: the area
/// plans hold some of a zone's ordinary monsters themselves (the camps the
/// engine had before this table), which are the field spawns of their name
/// there in everything but their row. `None` for a mission's, quest's or
/// battlefield's own opponent, whose name no field spawn of the zone has.
pub fn kin(zone: u16, id: u32, name: &str) -> Option<&'static Spawn> {
    spawn(id)
        .or_else(|| zone_spawns(zone).find(|s| s.condition == Condition::Always && s.name == name))
}

/// Whether field spawn `id` is outside its hour window at `clock` (not
/// up: neither shown nor engaged; re752), or (re764) a weather spawn whose
/// element its zone's weather does not bring now. Spawns without a window
/// or condition, and actors that are not field spawns, are never dormant.
/// (A lottery NM's turn is population state: `area_combat`.)
pub fn dormant(id: u32, clock: crate::clock::WorldClock) -> bool {
    spawn(id).is_some_and(|s| dormant_row(s, clock))
}

/// ENGINE-AUTHORED: the Vana'diel hours the undead of the open country are
/// up. LandSandBoat's table gives most of them 20:00 to 4:00, and some none.
pub const UNDEAD_HOURS: (u8, u8) = (18, 6);

/// The areas of the open country with field spawns: LandSandBoat's outdoor
/// ones (`zone_settings`). Not told by their weather, which mines and caves
/// have too: the Gusgen Mines have dust and mist.
const OPEN_COUNTRY: &[u16] = &[
    2, 4, 5, 7, 24, 25, 33, 51, 52, 54, 61, 79, 81, 82, 83, 84, 85, 88, 89, 90, 91, 95, 97, 98,
    100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118,
    119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 130, 136, 137, 260, 261, 262, 263, 267,
];

/// The hours row `s` is up: its own window, but [`UNDEAD_HOURS`] for an
/// ordinary undead of an area under the open sky. The undead of dungeons,
/// Dynamis and Abyssea, notorious and quest monsters keep the table's.
pub fn hours(s: &Spawn) -> Option<(u8, u8)> {
    let night = s.condition == Condition::Always
        && OPEN_COUNTRY.contains(&s.zone)
        && crate::roe::ecosystem(s.id) == Some("undead");
    if night {
        Some(UNDEAD_HOURS)
    } else {
        s.window
    }
}

/// Whether field spawn row `s` is not up at `clock` ([`dormant`]).
pub fn dormant_row(s: &Spawn, clock: crate::clock::WorldClock) -> bool {
    if hours(s)
        .is_some_and(|w| !crate::lsb_mobs::in_window(w, (clock.calendar().game_minute / 60) as u8))
    {
        return true;
    }
    match s.condition {
        Condition::Weather(element) | Condition::NotoriousSky(NmSky::Weather(element)) => {
            crate::zone_weather::table()
                .id_at(s.zone, clock.ticks())
                .and_then(crate::zone_weather::element)
                != Some(element)
        }
        // `fishing::Sky::phase`: 4 is the full moon, 0 the new one.
        Condition::NotoriousSky(NmSky::FullMoon) => {
            crate::fishing::Sky::from_clock(clock).phase() != 4
        }
        Condition::NotoriousSky(NmSky::NewMoon) => {
            crate::fishing::Sky::from_clock(clock).phase() != 0
        }
        // re802: a quest spawn is up only when the authority calls it up.
        Condition::Quest(_) => true,
        _ => false,
    }
}

/// re764: the lottery of field spawn `id` (a slot's NM): its (first)
/// placeholder and chance.
pub fn lottery(id: u32) -> Option<(u32, u8)> {
    match spawn(id)?.condition {
        Condition::Lottery {
            placeholder,
            chance,
            ..
        } => Some((placeholder, chance)),
        _ => None,
    }
}

/// The placeholders a lottery condition draws from (none for any other).
fn placeholders_of(condition: Condition) -> impl Iterator<Item = u32> {
    let (first, count) = match condition {
        Condition::Lottery {
            placeholder, count, ..
        } => (placeholder, u32::from(count)),
        _ => (0, 0),
    };
    (0..count).map(move |i| first + i)
}

/// Revision 22: every placeholder of lottery NM `id` (one for a slot's
/// lottery; a script's lottery draws from several).
pub fn lottery_placeholders(id: u32) -> impl Iterator<Item = u32> {
    placeholders_of(spawn(id).map_or(Condition::Always, |s| s.condition))
}

/// The lottery NMs whose placeholder is field spawn `id`: one, or two of the
/// same name with a place each.
pub fn lotteries_of_placeholder(id: u32) -> &'static [u32] {
    static INDEX: OnceLock<std::collections::HashMap<u32, Vec<u32>>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::<u32, Vec<u32>>::new();
            for s in table().unwrap_or(&[]) {
                for p in placeholders_of(s.condition) {
                    index.entry(p).or_default().push(s.id);
                }
            }
            index
        })
        .get(&id)
        .map_or(&[], Vec::as_slice)
}

/// re764: the (first) lottery NM whose placeholder is field spawn `id`.
pub fn lottery_of_placeholder(id: u32) -> Option<u32> {
    lotteries_of_placeholder(id).first().copied()
}

/// re764: how a field spawn roams: its legs end at points of a disc
/// (`centre`, an offset from home, and radius `leash`; 0: it does not
/// roam) that lies within [`crate::area_motion::ROAM_LEASH`] of home, with
/// pauses between legs (60 Hz ticks, low..high).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoamSpec {
    pub leash: f32,
    pub centre: glam::Vec2,
    pub pause: (u32, u32),
}

/// re764: a LandSandBoat point spawner's roam distance when its template
/// sets none (the server's default, 6 yalms ~ metres).
pub const LSB_ROAM_DISTANCE: f32 = 6.;
/// re764: the pause between roaming legs when a template sets no
/// `roam_cool` (the server's default, 20 s).
pub const LSB_ROAM_COOL: u16 = 20;

/// The survey's roam discs of the region spawns
/// (`content/npc/field-roam.tsv`).
pub const ROAM_SOURCE: &str = include_str!("../content/npc/field-roam.tsv");

/// re764: the region spawns' roam discs: id -> (radius, centre offset).
pub type Discs = std::collections::HashMap<u32, (f32, glam::Vec2)>;

/// The region spawns' roam discs ([`Discs`]).
pub fn region_discs() -> Result<&'static Discs, String> {
    static DATA: OnceLock<Result<Discs, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = std::collections::HashMap::new();
        for line in ROAM_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let f: Vec<&str> = line.split('\t').collect();
            let n = |s: &str| {
                s.trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("Field roam row: {line}"))
            };
            if f.len() != 4 {
                return Err(format!("Field roam row needs 4 columns: {line}"));
            }
            let id = u32::from_str_radix(f[0], 16).map_err(|_| format!("Field roam id: {line}"))?;
            let (leash, centre) = (n(f[1])?, glam::Vec2::new(n(f[2])?, n(f[3])?));
            if leash < 0. || centre.length() + leash > crate::area_motion::ROAM_LEASH + 0.05 {
                return Err(format!("Field roam disc beyond the roaming leash: {line}"));
            }
            if out.insert(id, (leash, centre)).is_some() {
                return Err(format!("Duplicate field roam row: {line}"));
            }
        }
        Ok(out)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// re764: the roaming of field spawn `id` from its LandSandBoat template
/// (`None` for actors that are not LandSandBoat field spawns: they keep
/// the engine's [`crate::area_motion::ROAM_LEASH`] walk). Worms, ambushers
/// and scripted roamers do not roam; a region spawn's legs end inside the
/// disc the survey fitted inside its roam region (`field-roam.tsv`), a
/// point spawn's within its roam distance of home; the pause runs from a
/// quarter of its `roam_cool` to all of it. Every disc lies within the
/// engine's roaming leash of home, so saved roamed poses stay valid.
pub fn roam(id: u32) -> Option<RoamSpec> {
    let s = spawn(id)?;
    let t = crate::lsb_mobs::tables().ok()?;
    let l = t.spawn(s.lsb?)?;
    let r = t.roam(l).cloned().unwrap_or_default();
    let cool = u32::from(r.cool.unwrap_or(LSB_ROAM_COOL).max(4)) * 60;
    let pause = (cool / 4, cool);
    if r.flags & crate::lsb_mobs::ROAM_STILL != 0 {
        return Some(RoamSpec {
            leash: 0.,
            centre: glam::Vec2::ZERO,
            pause,
        });
    }
    let (leash, centre) = match s.kind {
        Kind::LsbRegion => region_discs()
            .ok()
            .and_then(|d| d.get(&id).copied())
            .unwrap_or((LSB_ROAM_DISTANCE, glam::Vec2::ZERO)),
        _ => (
            r.distance.map_or(LSB_ROAM_DISTANCE, f32::from),
            glam::Vec2::ZERO,
        ),
    };
    let leash = leash.clamp(0., crate::area_motion::ROAM_LEASH - centre.length());
    Some(RoamSpec {
        leash,
        centre,
        pause,
    })
}

/// The field spawns of one zone, in revision order, then by id.
pub fn zone_spawns(zone: u16) -> impl Iterator<Item = &'static Spawn> {
    table()
        .unwrap_or(&[])
        .iter()
        .filter(move |s| s.zone == zone)
}

/// Engine-authored level profile (hit points, damage) of a field monster,
/// interpolated through the existing authored camps' curve.
pub fn profile(level: u8) -> (u16, u16) {
    const ANCHORS: [(f32, f32, f32); 11] = [
        (1., 48., 8.),
        (5., 102., 14.),
        (10., 170., 22.),
        (15., 285., 29.),
        (20., 405., 44.),
        (25., 580., 45.),
        (30., 800., 54.),
        (40., 1300., 70.),
        (50., 1800., 80.),
        (60., 2500., 85.),
        (75., 3000., 95.),
    ];
    let l = f32::from(level.clamp(1, 75));
    let i = ANCHORS
        .windows(2)
        .position(|w| l <= w[1].0)
        .unwrap_or(ANCHORS.len() - 2);
    let (a, b) = (ANCHORS[i], ANCHORS[i + 1]);
    let t = (l - a.0) / (b.0 - a.0);
    (
        (a.1 + (b.1 - a.1) * t).round() as u16,
        (a.2 + (b.2 - a.2) * t).round() as u16,
    )
}

/// The enemy packets for the field spawns (`enemies::builtin` chains them):
/// one definition per level used, each packet under the 32 KiB bound.
pub fn enemy_sources() -> Result<&'static [String], String> {
    static DATA: OnceLock<Result<Vec<String>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let table = table()?;
        let mut levels: Vec<(bool, u8)> = table
            .iter()
            .map(|s| (s.condition.notorious(), s.level))
            .collect();
        levels.sort_unstable();
        levels.dedup();
        let mut out = Vec::new();
        let mut current = String::from("FFXI_ENEMIES 1\n");
        for (notorious, level) in levels {
            let (id, chunk_head) = if notorious {
                // re764: a notorious monster has twice its level's hit
                // points and a quarter more damage (engine balance; at most
                // the enemy bound of 10,000). Its experience is a common
                // monster's (`check::experience`).
                let (hp, damage) = nm_profile(level);
                let id = ENEMY_BASE + NM_ENEMY_OFFSET + u32::from(level);
                (
                    id,
                    format!(
                        "enemy {id} 1 field.nm.{level} {level} {hp} {damage} {}\n",
                        (crate::regional_content::base_exp(level)? * 2).min(10_000)
                    ),
                )
            } else {
                let (hp, damage) = profile(level);
                let id = ENEMY_BASE + u32::from(level);
                (
                    id,
                    format!(
                        "enemy {id} 1 field.level.{level} {level} {hp} {damage} {}\n",
                        crate::regional_content::base_exp(level)?
                    ),
                )
            };
            // re810: a level whose rows overflow one packet continues in
            // an overflow definition of the same profile (`OVERFLOW_OFFSET`
            // more, named `.2`), in table order: every earlier row keeps
            // its definition (rows are appended in revision order).
            // re839: and a second overflow (`OVERFLOW_OFFSET` twice more,
            // `.3`) once the first is full: Rala Waterways, Yorcia Weald and
            // Cirdas Caverns add 392 level-75 rows. Earlier rows keep their
            // definitions (the first chunks fill exactly as before). re905:
            // and a third (`.4`, 8200 + level; 8300 + level notorious) once
            // re904's and re905's revision 17 (1,026 level-75 rows) fill the
            // second.
            let overflow = |k: u32| {
                let overflow_id = id + OVERFLOW_OFFSET * k;
                let head = chunk_head
                    .replacen(&format!("enemy {id} "), &format!("enemy {overflow_id} "), 1)
                    .replacen(
                        &format!(".{level} {level} "),
                        &format!(".{level}.{} {level} ", k + 1),
                        1,
                    );
                (overflow_id, head)
            };
            let mut chunks = vec![(id, chunk_head.clone())];
            for s in table
                .iter()
                .filter(|s| s.level == level && s.condition.notorious() == notorious)
            {
                let line = |id: u32| format!("spawn {} 0x{:08x} {id} 1\n", s.zone, s.id);
                let (last_id, last) = chunks.last().expect("a chunk");
                if last.len() + line(*last_id).len() + 16 <= 32 * 1024 {
                    let l = line(*last_id);
                    chunks.last_mut().expect("a chunk").1 += &l;
                    continue;
                }
                let k = chunks.len() as u32;
                // Revision 18 (3,868 more level-75 rows): up to three more
                // (`.5` to `.7`: 8600, 9000 and 9400 + level; 100 more
                // notorious). Revision 24 (the Dynamis areas' 1,978 rows,
                // all of level 75): up to four more (`.8` to `.11`: 9800,
                // 10200, 10600 and 11000 + level).
                if k > 10 {
                    return Err("One field level exceeds its enemy packets".into());
                }
                let (overflow_id, head) = overflow(k);
                chunks.push((overflow_id, head + line(overflow_id).as_str()));
            }
            let chunks = chunks.into_iter().map(|(_, c)| c).collect::<Vec<_>>();
            for chunk in chunks {
                if chunk.len() + 16 > 32 * 1024 {
                    return Err("One field level exceeds an enemy packet".into());
                }
                if current.len() + chunk.len() > 32 * 1024 {
                    out.push(std::mem::replace(
                        &mut current,
                        String::from("FFXI_ENEMIES 1\n"),
                    ));
                }
                current += &chunk;
            }
        }
        if current.lines().count() > 1 {
            out.push(current);
        }
        Ok(out)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}

fn actor(s: &Spawn) -> Actor {
    Actor {
        id: s.id,
        source_row: s.source_row,
        name: s.name.clone(),
        home: s.home,
        radius: s.radius,
        height: s.height,
        role: Role::Hostile,
    }
}

/// The population with its zone's field spawns added (every historical
/// actor, source, entry and binding exact), or `None` when the zone has
/// none to add. Rows whose id or source row the population already holds
/// are left out (the historical actor wins), as are rows past the actor
/// bound.
pub fn extend(area: &Definition) -> Result<Option<Definition>, String> {
    let zone = area.binding().area_ordinal;
    let mut added = Vec::new();
    let mut rows: std::collections::BTreeSet<u32> =
        area.actors().iter().map(|a| a.source_row).collect();
    for s in zone_spawns(zone) {
        if area.actor(s.id).is_some()
            || !rows.insert(s.source_row)
            || area.actors().len() + added.len() >= crate::area::MAX_ACTORS
        {
            continue;
        }
        added.push(actor(s));
    }
    if added.is_empty() {
        return Ok(None);
    }
    area.extend_actors(added).map(Some)
}

/// Whether `after` is exactly `before` plus its zone's field spawns.
pub fn validate_expansion(before: &Definition, after: &Definition) -> Result<(), String> {
    match extend(before)? {
        Some(expected) if &expected == after => Ok(()),
        _ => Err("Field spawn expansion differs from the authored field spawns".into()),
    }
}

/// The population without its zone's field spawns: the authored rows a
/// mission pack checks (`promathia_zones`, `aht_urhgan_zones`), every other
/// actor, source, entry and binding exact. A population holding none is
/// returned as it is.
pub fn base(area: &Definition) -> Result<Definition, String> {
    upto(area, 0)
}

/// The population as an earlier field spawn revision left it: without its
/// zone's field spawns of a later revision than `revision` (0: without any,
/// [`base`]), every other actor, source, entry and binding exact. A save
/// made at that revision holds this population; [`extend`] grows it back
/// (rows are appended in revision order). A population holding none of
/// those rows is returned as it is.
pub fn upto(area: &Definition, revision: u8) -> Result<Definition, String> {
    let kept: Vec<Actor> = area
        .actors()
        .iter()
        .filter(|a| {
            !is_field_spawn(area, a.id) || spawn(a.id).is_some_and(|s| s.revision <= revision)
        })
        .cloned()
        .collect();
    if kept.len() == area.actors().len() {
        return Ok(area.clone());
    }
    let sources = kept
        .iter()
        .filter(|a| area.actor_binding(a.id) != area.binding())
        .map(|a| (a.id, area.actor_binding(a.id)))
        .collect();
    Definition::with_actor_sources(area.binding(), kept, area.spawn(), sources)
}
/// [`base`] of every population.
pub fn bases(areas: &[Definition]) -> Result<Vec<Definition>, String> {
    areas.iter().map(base).collect()
}

/// Whether this hostile is one of its zone's field spawns.
pub fn is_field_spawn(area: &Definition, id: u32) -> bool {
    spawn(id).is_some_and(|s| {
        s.zone == area.binding().area_ordinal
            && area
                .actor(id)
                .is_some_and(|a| a.role == Role::Hostile && a.name == s.name)
    })
}

#[cfg(test)]
mod quest_spawn_tests {
    use super::*;

    #[test]
    fn the_tigress_strikes_war_lynx_is_a_quest_spawn_never_up_by_itself() {
        // re802: LandSandBoat's TIGRESS_STRIKES_WAR_LYNX (Fort Karugo-Narugo
        // [S]), revision 9, called up by The Tigress Strikes (quest 18).
        let lynx = spawn(0x0106_00d5).unwrap();
        assert_eq!((lynx.zone, lynx.name.as_str()), (96, "War Lynx"));
        assert_eq!(lynx.condition, Condition::Quest(18));
        assert_eq!((lynx.revision, lynx.lsb), (9, Some(0x0106_00d5)));
        assert!((68..=72).contains(&lynx.level));
        assert!(!lynx.condition.notorious());
        for hour in [0u64, 6, 12, 18] {
            let clock = crate::clock::WorldClock::decode(hour * 60 * 144).unwrap();
            assert!(dormant(lynx.id, clock));
        }
        let quests: Vec<_> = table()
            .unwrap()
            .iter()
            .filter(|s| matches!(s.condition, Condition::Quest(_)))
            .collect();
        assert_eq!(quests.len(), 1);
        // A quest condition needs revision 9 and a known quest id.
        let line = |rev: u8, cond: &str| {
            format!(
                "FFXI_FIELD_SPAWNS 4\n96\t0x010600d5\t213\tWar Lynx\t72\t196.055\t36\t78.259\t0.6\t1.8\tlsb\t0\t300\t-\t0x010600d5\t{rev}\t{cond}\n"
            )
        };
        assert!(parse(&line(9, "quest:18")).is_ok());
        assert!(parse(&line(8, "quest:18")).is_err());
        assert!(parse(&line(9, "quest:200")).is_err());
        assert!(parse(&line(9, "quest:x")).is_err());
    }
    #[test]
    fn revision_nine_adds_fort_karugo_narugo_s_and_crawlers_nest_s() {
        let t = table().unwrap();
        let nine: Vec<_> = t.iter().filter(|s| s.revision == 9).collect();
        assert_eq!(nine.len(), 289);
        assert_eq!(nine.iter().filter(|s| s.zone == 96).count(), 206);
        assert_eq!(nine.iter().filter(|s| s.zone == 171).count(), 83);
    }
    /// re905: revision 17 (shared with re904's Sih Gates and Foret de
    /// Hennetiel) is Castle Zvahl Baileys [S] (new in the catalog) and the
    /// Beaucedine Glacier [S] and Xarcabard [S] species re860 left without a
    /// rig; both zones keep their revision-16 rows first and unchanged, and
    /// no other zone grows.
    #[test]
    fn revision_seventeen_adds_castle_zvahl_baileys_s_and_the_glacier_species() {
        let t = table().unwrap();
        let seventeen: Vec<_> = t.iter().filter(|s| s.revision == 17).collect();
        // re905's 488, re904's 538 and re911's 634; re911's owned names add
        // Beaucedine Glacier [S]'s Grand'Goule and Sih Gates' six
        // Unrelenting Dullahan.
        assert_eq!(seventeen.len(), 488 + 538 + 634 + 1 + 6);
        assert!(seventeen
            .iter()
            .all(|s| matches!(s.zone, 136..=138 | 155 | 262 | 267 | 268 | 273) && s.lsb.is_some()));
        assert_eq!(
            seventeen
                .iter()
                .filter(|s| matches!(s.zone, 136..=138))
                .count(),
            488 + 1
        );
        for (zone, kept, added) in [(136u16, 91, 161), (137, 69, 137), (138, 0, 191)] {
            let rows: Vec<_> = zone_spawns(zone).filter(|s| s.revision < 29).collect();
            assert_eq!(rows.iter().filter(|s| s.revision == 16).count(), kept);
            assert_eq!(rows.iter().filter(|s| s.revision == 17).count(), added);
            assert_eq!(rows.len(), kept + added, "{zone}");
            assert!(rows.windows(2).all(|w| w[0].revision <= w[1].revision));
            assert!(rows.len() + 16 <= crate::area::MAX_ACTORS);
        }
        let named = |zone: u16, name: &str| zone_spawns(zone).any(|s| s.name == name);
        // The kindred, gigas, corpselights, ruszors, gargouilles, imps and
        // tauri of the glacier and Xarcabard [S].
        for name in [
            "Gigas Pounder",
            "Cyhiraeth",
            "Ruszor",
            "Gargouille",
            "Glacial Imp",
            "Dryptotaur",
        ] {
            assert!(named(136, name), "{name}");
        }
        for name in [
            "Demon Warrior",
            "Adjudicator Demon",
            "Cointeach",
            "Savage Ruszor",
            "Dire Gargouille",
            "Ruly Imp",
            "Tarbotaur",
            "Gigas Slugger",
        ] {
            assert!(named(137, name), "{name}");
        }
        // Castle Zvahl Baileys [S]: the kindred, the beastmen of the
        // Crystal War and the Doom Lenses.
        for name in [
            "Demon Magus",
            "Deathwreaker Demon",
            "Orcish Warlord",
            "Adaman Quadav",
            "Yagudo Prelate",
            "Doom Lens",
            "Errand Imp",
        ] {
            assert!(named(138, name), "{name}");
        }
    }

    /// Revision 18 populates the areas the mission packs had left with their
    /// mission actors only, and Beadeaux [S]: LandSandBoat's spawns of every
    /// species with an owned rig, each in its own zone; no earlier row
    /// changes. The Sea areas, Riverne - Site #B01 (a Zilart arena) and
    /// the spawn-only towns and battlefields stay as they were.
    #[test]
    fn revision_eighteen_populates_the_mission_areas_and_beadeaux_s() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 18).collect();
        assert_eq!(rows.len(), 5953);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        let zones: std::collections::BTreeSet<u16> = rows.iter().map(|s| s.zone).collect();
        assert_eq!(zones.len(), 30);
        for (zone, count) in [
            (2u16, 287usize),
            (4, 182),
            (5, 312),
            (7, 280),
            (9, 307),
            (11, 165),
            (12, 173),
            (16, 135),
            (18, 124),
            (20, 66),
            (22, 106),
            (24, 190),
            (25, 198),
            (27, 123),
            (28, 62),
            (30, 172),
            (51, 256),
            (52, 155),
            (54, 197),
            (61, 251),
            (68, 293),
            (72, 27),
            (79, 255),
            (92, 284),
            (121, 295),
            (127, 32),
            (130, 239),
            (160, 305),
            (161, 256),
            (162, 226),
        ] {
            assert_eq!(by_zone(zone), count, "{zone}");
            assert!(crate::warp_network::carried(zone), "{zone}");
        }
        for zone in [29u16, 33, 34, 35] {
            assert_eq!(by_zone(zone), 0, "{zone}");
        }
        // Every row is LandSandBoat's (a fixed point or a region spawn).
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        // No zone of an earlier revision gains a row.
        assert!(t
            .iter()
            .filter(|s| s.revision < 18)
            .all(|s| !zones.contains(&s.zone)));
        let named = |zone: u16, name: &str| rows.iter().any(|s| s.zone == zone && s.name == name);
        for (zone, name) in [
            (16u16, "Wanderer"),
            (92, "Ancient Quadav"),
            (130, "Sprinkler"),
            (161, "Demon Pawn"),
            (162, "Demon Pawn"),
        ] {
            assert!(named(zone, name), "{zone} {name}");
        }
    }

    /// Revision 20 places the species whose looks are assembled on a base
    /// model's rig (the Mamool Ja, Lamiae, Merrows, Trolls and Qutrubs, the
    /// Ghrah): LandSandBoat's spawns of those models only, each zone's rows
    /// after its earlier ones; the Grand Palace of Hu'Xzoi and The Garden of
    /// Ru'Hmet gain their first (the Ghrah). The looks that do not convert
    /// (1619, 1712) stay out.
    #[test]
    fn revision_twenty_places_the_assembled_species() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 20).collect();
        assert_eq!(rows.len(), 429);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        let zones: std::collections::BTreeSet<u16> = rows.iter().map(|s| s.zone).collect();
        assert_eq!(zones.len(), 8);
        for (zone, count) in [
            (34u16, 93usize),
            (35, 124),
            (45, 16),
            (51, 13),
            (52, 19),
            (54, 107),
            (61, 27),
            (79, 30),
        ] {
            assert_eq!(by_zone(zone), count, "{zone}");
            let all: Vec<_> = zone_spawns(zone).collect();
            assert!(all.windows(2).all(|w| w[0].revision <= w[1].revision));
            assert!(all.len() + 16 <= crate::area::MAX_ACTORS, "{zone}");
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        assert_eq!(rows.iter().filter(|s| s.condition.notorious()).count(), 1);
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        assert_eq!(named(34, "Eo'ghrah"), 93);
        assert_eq!(named(35, "Aw'ghrah"), 124);
        for (zone, name) in [
            (51u16, "Mamool Ja Savant"),
            (52, "Troll Shieldbearer"),
            (54, "Merrow Chantress"),
            (54, "Qutrub"),
            (61, "Hilltroll Paladin"),
            (79, "Lamia Idolater"),
            (45, "Bog Body"),
        ] {
            assert!(named(zone, name) > 0, "{zone} {name}");
        }
        for name in [
            "Mamool Ja Zenist",
            "Mamool Ja Infiltrator",
            "Hilltroll Monk",
            "Hilltroll Puppetmaster",
        ] {
            assert!(t.iter().all(|s| s.name != name), "{name}");
        }
    }

    /// Revision 21 populates the Sky areas new in the catalog, Ve'Lugannon
    /// Palace (177) and The Shrine of Ru'Avitau (178), with LandSandBoat's
    /// spawns of every species whose look converts (the Ornamental and
    /// Mystic Weapons on their own models 477 and 482); the Detectors,
    /// Defenders and Mother Globe (models 314 and 315) stay out. Ru'Aun
    /// Gardens keeps its revision 18 rows; no other zone gains one.
    #[test]
    fn revision_twenty_four_populates_the_dynamis_areas() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 24).collect();
        assert_eq!(rows.len(), 1978);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        for (zone, count) in [
            (185u16, 132usize),
            (186, 130),
            (187, 230),
            (188, 102),
            (134, 195),
            (135, 283),
            (39, 285),
            (40, 286),
            (41, 275),
            (42, 60),
        ] {
            assert!(crate::dynamis::is_dynamis(zone));
            assert_eq!(by_zone(zone), count, "{zone}");
            assert_eq!(zone_spawns(zone).count(), count, "{zone}");
            assert!(count + 16 <= crate::area::MAX_ACTORS, "{zone}");
            assert!(crate::warp_network::carried(zone), "{zone}");
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        // LandSandBoat's levels (75 and above), bound at 75.
        assert!(rows.iter().all(|s| s.level == 75));
        // No other zone gains a row.
        assert!(rows.iter().all(|s| crate::dynamis::is_dynamis(s.zone)));
        // The timed notorious monsters whose looks convert, among them two of
        // Dynamis - San d'Oria's orc notorious monsters.
        let nm = |zone: u16, name: &str| {
            rows.iter()
                .any(|s| s.zone == zone && s.name == name && s.condition.notorious())
        };
        assert!(nm(185, "Reapertongue Gadgquok"));
        assert!(nm(187, "Haa Pevi the Stentorian"));
        // The statues (LandSandBoat `scripted` spawns) are not placed.
        assert!(rows.iter().all(|s| !s.name.ends_with("Effigy")
            && !s.name.ends_with("Icon")
            && !s.name.ends_with("Statue")
            && !s.name.ends_with("Prototype")));
    }

    /// Revision 27 gives the level-99 areas Escha - Zi'Tah, Escha - Ru'Aun
    /// and Reisenjima their LandSandBoat spawns, at their levels bound at 75;
    /// no other zone gains a row.
    #[test]
    fn revision_twenty_seven_populates_the_level99_areas() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 27).collect();
        let zones = [288u16, 289, 291];
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!(zones.map(by_zone), [288, 156, 297]);
        assert_eq!(zones.map(by_zone).iter().sum::<usize>(), rows.len());
        for zone in zones {
            assert!(crate::level99_areas::is_level99(zone));
            assert_eq!(zone_spawns(zone).count(), by_zone(zone), "{zone}");
            assert!(zone_spawns(zone).count() + 16 <= crate::area::MAX_ACTORS);
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        // LandSandBoat's levels (50 to 126), bound at 75: Escha - Zi'Tah's
        // lower bands keep theirs.
        assert!(rows.iter().all(|s| (50..=75).contains(&s.level)));
        assert_eq!(rows.iter().filter(|s| s.level < 75).count(), 119);
        assert!(rows.iter().all(|s| s.zone != 289 || s.level == 75));
        // Reisenjima's elementals come out in their weather only.
        assert_eq!(
            rows.iter()
                .filter(|s| matches!(s.condition, Condition::Weather(_)))
                .count(),
            13
        );
    }

    #[test]
    fn revision_twenty_one_populates_the_sky() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 21).collect();
        assert_eq!(rows.len(), 491);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!(by_zone(177), 219);
        assert_eq!(by_zone(178), 272);
        assert_eq!(by_zone(177) + by_zone(178), rows.len());
        for zone in [177u16, 178] {
            // (Revision 25 grows them again.)
            let all: Vec<_> = zone_spawns(zone).collect();
            assert_eq!(
                all.iter().filter(|s| s.revision == 21).count(),
                by_zone(zone),
                "{zone}"
            );
            assert!(all.len() + 16 <= crate::area::MAX_ACTORS, "{zone}");
            assert!(crate::warp_network::carried(zone), "{zone}");
        }
        // (Revision 22 adds Despot and its placeholders.)
        assert_eq!(zone_spawns(130).filter(|s| s.revision < 22).count(), 239);
        assert!(zone_spawns(130).all(|s| s.revision == 18 || s.revision == 22));
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        // Levels are LandSandBoat's, bound at 75 as every field spawn's.
        assert!(rows.iter().all(|s| (1..=75).contains(&s.level)));
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        for (zone, name, count) in [
            (177u16, "Dustbuster", 76usize),
            (177, "Enkidu", 38),
            (177, "Ornamental Weapon", 31),
            (177, "Mystic Weapon", 29),
            (178, "Aura Weapon", 68),
            (178, "Decorative Weapon", 53),
            (178, "Aura Butler", 47),
            (178, "Aura Statue", 44),
            (178, "Aura Pot", 31),
        ] {
            assert_eq!(named(zone, name), count, "{zone} {name}");
        }
        // The two timed notorious monsters whose looks convert.
        let nm: Vec<_> = rows
            .iter()
            .filter(|s| s.condition.notorious())
            .map(|s| (s.zone, s.name.as_str()))
            .collect();
        assert_eq!(nm, [(177, "Zipacna"), (178, "Faust")]);
        // (Revision 25 places these.)
        for name in ["Detector", "Defender", "Mother Globe"] {
            assert!(rows.iter().all(|s| s.name != name), "{name}");
        }
    }

    /// Revision 22 gives Ru'Aun Gardens Despot, the lottery notorious
    /// monster of its LandSandBoat script, drawn from its sixteen
    /// placeholder Groundskeepers (consecutive ids before it), and nothing
    /// else to any zone.
    #[test]
    fn revision_twenty_two_places_despot_on_its_sixteen_placeholders() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 22).collect();
        assert_eq!(rows.len(), 17);
        assert!(rows.iter().all(|s| s.zone == crate::sky::RUAUN_GARDENS));
        let despot = spawn(crate::sky::DESPOT).unwrap();
        assert_eq!((despot.name.as_str(), despot.level), ("Despot", 75));
        assert_eq!(
            despot.condition,
            Condition::Lottery {
                placeholder: crate::sky::DESPOT - 16,
                count: 16,
                chance: crate::sky::DESPOT_CHANCE
            }
        );
        assert_eq!(despot.respawn, crate::sky::DESPOT_COOLDOWN);
        let phs: Vec<u32> = lottery_placeholders(despot.id).collect();
        assert_eq!(phs.len(), 16);
        for ph in phs {
            let p = spawn(ph).unwrap();
            assert_eq!((p.name.as_str(), p.revision), ("Groundskeeper", 22));
            assert_eq!(lottery_of_placeholder(ph), Some(despot.id));
        }
        assert_eq!(zone_spawns(130).count(), 256);
        assert!(zone_spawns(130).count() + 16 <= crate::area::MAX_ACTORS);
        // A slot's lottery keeps its one placeholder.
        let jack = spawn(0x0106_4127).unwrap();
        assert_eq!(
            lottery_placeholders(jack.id).collect::<Vec<_>>(),
            [0x0106_4126]
        );
        // The table refuses a lottery over a single counted placeholder, and
        // one whose placeholders are not its zone's ordinary rows.
        let ok = "FFXI_FIELD_SPAWNS 4\n130\t0x010820f2\t242\tGroundskeeper\t75\t20\t41\t-340\t0.4\t1.5\tlsb\t0\t300\t-\t0x010820f2\t22\t-\n\
                  130\t0x010820f3\t243\tGroundskeeper\t75\t20\t42\t-324\t0.4\t1.5\tlsb\t0\t300\t-\t0x010820f3\t22\t-\n";
        let nm = |c: &str| {
            format!("{ok}130\t0x01082102\t258\tDespot\t75\t0\t42\t-291\t0.4\t1.5\tlsb\t0\t7200\t-\t0x01082102\t22\t{c}\n")
        };
        assert!(parse(&nm("nm:0x010820f2+2:5")).is_ok());
        assert!(parse(&nm("nm:0x010820f2+1:5")).is_err());
        assert!(parse(&nm("nm:0x010820f2+3:5")).is_err());
    }

    /// Revision 22's script lottery: any of Despot's placeholders whose
    /// respawn completes draws it (a slot's lottery only its one).
    #[test]
    fn a_script_lottery_draws_on_any_placeholders_respawn() {
        use crate::area_combat::{NmSpawns, Population, LOTTERY_WAIT};
        use crate::practice::{Opponent, Outcome, Round};
        let nm = spawn(crate::sky::DESPOT).unwrap();
        let mut actors: Vec<_> = lottery_placeholders(nm.id)
            .map(|p| actor(spawn(p).unwrap()))
            .collect();
        actors.push(actor(nm));
        let binding = crate::area::Binding {
            scene: 71,
            area_ordinal: nm.zone,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let area = Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap();
        let tick = |p: &mut Population, seed: u64| {
            let before = *p;
            p.tick_with_motion(&mut None, None, Vec3::ZERO, None);
            p.draw_lotteries(&before, seed, NmSpawns::Retail);
        };
        // Defeat the last placeholder; run its respawn to its last tick.
        let last = nm.id - 1;
        let mut p = Population::new(&area);
        assert_eq!(p.remaining(nm.id), Some(LOTTERY_WAIT));
        let mut won = Round::for_opponent(Opponent::Area(last), 100);
        won.finish(Outcome::Won);
        p.resolve(Some(won));
        while p.remaining(last) != Some(1) {
            tick(&mut p, 7);
        }
        let mut ups = 0u32;
        for seed in 0..2000u64 {
            let mut q = p;
            tick(&mut q, seed * 7919);
            ups += u32::from(q.lottery_up(nm.id));
        }
        // About 5 % (100 of 2000).
        assert!(ups.abs_diff(100) <= 43, "{ups}");
    }

    /// Revision 23 gives the Sea its other species: Al'Taieu (33), until
    /// then without field monsters, its Aern and Xzomit, and the Grand
    /// Palace of Hu'Xzoi (34) and The Garden of Ru'Hmet (35) their Aern,
    /// after their revision 20 Ghrah. The Euvhi, Zdei, Yovra, Phuabo and
    /// Hpemde (models 526, 1157, 1148, 1154 and 1151, whose looks did not
    /// convert as hostile rigs then) stay out; no other zone gains a row.
    #[test]
    fn revision_twenty_three_populates_the_sea() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 23).collect();
        assert_eq!(rows.len(), 380);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!((by_zone(33), by_zone(34), by_zone(35)), (225, 92, 63));
        // Revisions 25 and 28 grow them again.
        assert!(zone_spawns(33).all(|s| [23, 25, 28].contains(&s.revision)));
        for (zone, ghrah) in [(34u16, 93usize), (35, 124)] {
            assert_eq!(
                zone_spawns(zone).filter(|s| s.revision == 20).count(),
                ghrah
            );
            assert_eq!(
                zone_spawns(zone).filter(|s| s.revision <= 23).count(),
                ghrah + by_zone(zone)
            );
        }
        for zone in [33u16, 34, 35] {
            assert!(zone_spawns(zone).count() + 16 <= crate::area::MAX_ACTORS);
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        assert!(rows.iter().all(|s| (1..=75).contains(&s.level)));
        assert!(rows.iter().all(|s| s.condition == Condition::Always));
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        for (zone, name, count) in [
            (33u16, "Om'aern", 89usize),
            (33, "Ul'aern", 15),
            (33, "Om'xzomit", 76),
            (33, "Ul'xzomit", 45),
            (34, "Eo'aern", 92),
            (35, "Aw'aern", 63),
        ] {
            assert_eq!(named(zone, name), count, "{zone} {name}");
        }
        for name in [
            "Aw'euvhi",
            "Eo'euvhi",
            "Eo'zdei",
            "Aw'zdei",
            "Qn'zdei",
            "Om'yovra",
            "Ul'yovra",
            "Om'phuabo",
            "Om'hpemde",
        ] {
            assert!(rows.iter().all(|s| s.name != name), "{name}");
        }
    }

    /// Revision 25 places the species whose looks convert since their
    /// engine-authored fits (`asset_cache::creature::Fit`): the Sea's
    /// Phuabo, Hpemde and Yovra (Al'Taieu), Euvhi and Zdei (the Grand Palace
    /// of Hu'Xzoi and The Garden of Ru'Hmet), Ve'Lugannon Palace's Detectors
    /// and The Shrine of Ru'Avitau's Defenders and Mother Globe. Every
    /// earlier row of the five zones stays; no other zone gains one.
    #[test]
    fn revision_twenty_five_places_the_sea_and_sky_species_the_fits_rig() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 25).collect();
        assert_eq!(rows.len(), 377);
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!(
            [33u16, 34, 35, 177, 178].map(by_zone),
            [78, 101, 116, 65, 17]
        );
        assert_eq!(
            by_zone(33) + by_zone(34) + by_zone(35) + by_zone(177) + by_zone(178),
            rows.len()
        );
        for zone in [33u16, 34, 35, 177, 178] {
            assert!(zone_spawns(zone).count() + 16 <= crate::area::MAX_ACTORS);
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        assert!(rows.iter().all(|s| (1..=75).contains(&s.level)));
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        for (zone, name, count) in [
            (33u16, "Om'phuabo", 23usize),
            (33, "Ul'phuabo", 10),
            (33, "Om'hpemde", 19),
            (33, "Ul'hpemde", 11),
            (33, "Om'yovra", 13),
            (33, "Ul'yovra", 2),
            (34, "Eo'euvhi", 53),
            (34, "Eo'zdei", 48),
            (35, "Aw'euvhi", 68),
            (35, "Aw'zdei", 32),
            (35, "Qn'zdei", 16),
            (177, "Detector", 64),
            // An ordinary Enkidu the earlier survey found no floor for.
            (177, "Enkidu", 1),
            (178, "Defender", 16),
            (178, "Mother Globe", 1),
        ] {
            assert_eq!(named(zone, name), count, "{zone} {name}");
        }
        // The Yovra, the Qn'zdei and Mother Globe are LandSandBoat's timed
        // notorious monsters.
        for s in &rows {
            let timed =
                ["Om'yovra", "Ul'yovra", "Qn'zdei", "Mother Globe"].contains(&s.name.as_str());
            assert_eq!(s.condition.notorious(), timed, "{}", s.name);
        }
    }

    /// Revision 28 places the Sea's and the Shrine's spawns the survey's old
    /// bound of 288 ordinary spawns an area left out (the area bound is 512
    /// now, the survey's ordinary bound 448): Al'Taieu's nine Aw'euvhi (the
    /// Limbus cards, `crate::limbus`), Phuabo and Hpemde, The Garden of
    /// Ru'Hmet's Euvhi and Zdei and fourteen more Defenders in The Shrine of
    /// Ru'Avitau. Every earlier row of the three zones stays; no other zone
    /// gains one; the grown populations pass AXT1's 384 rows.
    #[test]
    fn revision_twenty_eight_places_what_the_old_bound_left_out() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 28).collect();
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!([33u16, 35, 178].map(by_zone), [119, 116, 14]);
        assert_eq!(by_zone(33) + by_zone(35) + by_zone(178), rows.len());
        for zone in [33u16, 35, 178] {
            let all = zone_spawns(zone).count();
            assert!(all + 16 <= crate::area::MAX_ACTORS, "{zone}");
            let ordinary = zone_spawns(zone)
                .filter(|s| s.condition == Condition::Always)
                .count();
            assert!(ordinary <= 448, "{zone}");
        }
        assert!(zone_spawns(33).count() > crate::area::EXTENSION_ACTORS);
        assert!(zone_spawns(35).count() > crate::area::EXTENSION_ACTORS);
        assert!(rows.iter().all(|s| s.lsb.is_some()
            && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)
            && (1..=75).contains(&s.level)
            && s.condition == Condition::Always));
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        for (zone, name, count) in [
            (33u16, "Aw'euvhi", 9usize),
            (33, "Om'hpemde", 59),
            (33, "Ul'hpemde", 18),
            (33, "Om'phuabo", 33),
            (35, "Aw'euvhi", 47),
            (35, "Aw'zdei", 69),
            (178, "Defender", 14),
        ] {
            assert_eq!(named(zone, name), count, "{zone} {name}");
        }
        // Al'Taieu's nine Aw'euvhi stand on their LandSandBoat ids, every
        // second one from 0x010211ab.
        for k in 0..9u32 {
            let s = spawn(0x0102_11ab + 2 * k).unwrap();
            assert_eq!((s.zone, s.name.as_str(), s.revision), (33, "Aw'euvhi", 28));
            assert_eq!(s.lsb, Some(s.id));
        }
    }

    /// Revision 29 brings out the notorious monsters LandSandBoat's scripts
    /// time or draw: the starter areas' among them.
    #[test]
    fn revision_twenty_nine_places_the_scripted_notorious_monsters() {
        let rows: Vec<_> = table()
            .unwrap()
            .iter()
            .filter(|s| s.revision == 29)
            .collect();
        assert_eq!(rows.len(), 83);
        assert!(rows.iter().all(|s| s.condition.notorious()));
        let lotteries = rows.iter().filter(|s| s.condition != Condition::Notorious);
        assert_eq!(lotteries.count(), 11);
        for (zone, name, levels, respawn) in [
            (107u16, "Tococo", 4..=5, 3900),
            (106, "Bedrock Barry", 11..=12, 3600),
            (115, "Numbing Norman", 12..=13, 1200),
            (116, "Duke Decapod", 7..=8, 3900),
        ] {
            let s = rows
                .iter()
                .find(|s| s.zone == zone && s.name == name)
                .unwrap_or_else(|| panic!("{name}"));
            assert!(levels.contains(&s.level), "{name}");
            assert_eq!(s.respawn, respawn, "{name}");
            assert!(
                !dormant(s.id, crate::clock::WorldClock::default()),
                "{name}"
            );
            assert!(crate::enemies::builtin().unwrap().actor(s.id).is_ok());
            let drops = crate::field_drops::rolls(zone, &name.replace(' ', "_"));
            assert!(!drops.is_empty(), "{name}");
        }
        // No zone holds two of one name.
        for s in &rows {
            let same = zone_spawns(s.zone).filter(|o| o.name == s.name).count();
            assert!(same == 1 || s.name == "Bugbear Strongman", "{}", s.name);
        }
    }

    /// Revision 30: the notorious monsters a weather, a moon or an hour
    /// brings out, and those on a timer.
    #[test]
    fn revision_thirty_places_the_conditional_notorious_monsters() {
        let rows: Vec<_> = table()
            .unwrap()
            .iter()
            .filter(|s| s.revision == 30)
            .collect();
        assert_eq!(rows.len(), 93);
        for s in &rows {
            assert!(s.condition.notorious(), "{}", s.name);
            assert!(crate::enemies::builtin().unwrap().actor(s.id).is_ok());
            let same = zone_spawns(s.zone).filter(|o| o.name == s.name).count();
            assert!(same == 1 || s.name == "Bugbear Strongman", "{}", s.name);
        }
        let row = |name: &str| {
            *rows
                .iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("{name}"))
        };
        for name in ["Jormungand", "Overlord Bakgodek", "Za'Dha Adamantking"] {
            assert_eq!(row(name).condition, Condition::Notorious);
        }
        // Haty: a full moon, from 17:00 to 5:00.
        let haty = row("Haty");
        assert_eq!(haty.condition, Condition::NotoriousSky(NmSky::FullMoon));
        assert_eq!(haty.window, Some((17, 5)));
        let (mut up, mut hours) = (0, 0);
        for hour in 0..84 * 24u64 {
            let clock =
                crate::clock::WorldClock::decode(hour * 60 * crate::clock::TICKS_PER_MINUTE)
                    .unwrap();
            let sky = crate::fishing::Sky::from_clock(clock);
            let night = sky.hour >= 17 || sky.hour < 5;
            let wanted = night && sky.phase() == 4;
            assert_eq!(!dormant_row(haty, clock), wanted, "{sky:?}");
            up += u32::from(wanted);
            hours += 1;
        }
        assert!(up > 0 && up < hours / 4, "{up}");
        // Bayawak: fire weather only, which its jungle does have.
        let bayawak = row("Bayawak");
        assert_eq!(
            bayawak.condition,
            Condition::NotoriousSky(NmSky::Weather(0))
        );
        for s in rows
            .iter()
            .filter(|s| matches!(s.condition, Condition::NotoriousSky(NmSky::Weather(_))))
        {
            let Condition::NotoriousSky(NmSky::Weather(e)) = s.condition else {
                unreachable!()
            };
            let has = crate::zone_weather::table()
                .weathers(s.zone)
                .is_some_and(|w| {
                    w.iter()
                        .any(|(id, _)| crate::zone_weather::element(*id) == Some(e))
                });
            assert!(has, "{} waits for a weather its area has not", s.name);
        }
    }

    /// Revision 31: Ambusher Antlion, and the second Carnero and Leaping
    /// Lizzy on their twins' placeholders.
    #[test]
    fn revision_thirty_one_places_the_twins_and_ambusher_antlion() {
        let rows: Vec<_> = table()
            .unwrap()
            .iter()
            .filter(|s| s.revision == 31)
            .collect();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Ambusher Antlion");
        assert_eq!(rows[0].condition, Condition::Notorious);
        for (row, name, twin) in [
            (rows[1], "Carnero", 0x0106_b07d),
            (rows[2], "Leaping Lizzy", 0x0106_b17c),
        ] {
            assert_eq!(row.name, name);
            let twin = spawn(twin).unwrap();
            assert_eq!(
                (&row.name, row.condition, row.respawn),
                (&twin.name, twin.condition, twin.respawn)
            );
            assert!(row.home.distance(twin.home) > 50., "{name}");
            let (placeholder, _) = lottery(row.id).unwrap();
            assert_eq!(lotteries_of_placeholder(placeholder), [twin.id, row.id]);
        }
        for s in rows {
            assert!(crate::enemies::builtin().unwrap().actor(s.id).is_ok());
        }
        // The table refuses a placeholder shared by two different lotteries.
        let source = |name: &str, chance: u8, revision: u8| {
            format!(
                "FFXI_FIELD_SPAWNS 4\n\
                 107\t0x0106b07c\t124\tOrnery Sheep\t7\t1\t1\t1\t0.6\t1.8\tlsb\t49\t300\t-\t0x0106b07c\t3\t-\n\
                 107\t0x0106b07d\t125\tCarnero\t11\t1\t1\t9\t0.6\t1.8\tlsb\t49\t300\t-\t0x0106b07d\t3\tnm:0x0106b07c:8\n\
                 107\t0x0106b08a\t138\t{name}\t11\t1\t1\t99\t0.6\t1.8\tlsb\t0\t300\t-\t0x0106b08a\t{revision}\tnm:0x0106b07c:{chance}\n"
            )
        };
        assert!(parse(&source("Carnero", 8, 31)).is_ok());
        assert!(parse(&source("Carnero", 9, 31)).is_err());
        assert!(parse(&source("Another", 8, 31)).is_err());
        assert!(parse(&source("Carnero", 8, 30)).is_err());
    }

    /// Revision 32: Khimaira of Caedarva Mire.
    #[test]
    fn revision_thirty_two_places_khimaira() {
        let rows: Vec<_> = table()
            .unwrap()
            .iter()
            .filter(|s| s.revision == 32)
            .collect();
        assert_eq!(rows.len(), 1);
        let k = rows[0];
        assert_eq!(
            (k.zone, k.id, k.name.as_str()),
            (79, 0x0104_f191, "Khimaira")
        );
        assert_eq!(k.condition, Condition::Notorious);
        assert_eq!(
            k.respawn,
            spawn(0x0103_d182).unwrap().respawn,
            "as Cerberus"
        );
        assert!(crate::enemies::builtin().unwrap().actor(k.id).is_ok());
        assert!(!crate::field_drops::rolls(79, "Khimaira").is_empty());
    }

    /// Revision 26 grows six Abyssea areas by the species whose looks
    /// convert now (the monsters whose drops call the ???' notorious
    /// monsters, `crate::abyssea_nms`). Every earlier row of the six zones
    /// stays; no other zone gains one.
    #[test]
    fn revision_twenty_six_grows_six_abyssea_areas() {
        let t = table().unwrap();
        let rows: Vec<_> = t.iter().filter(|s| s.revision == 26).collect();
        let zones = [15u16, 45, 132, 215, 218, 254];
        let by_zone = |z: u16| rows.iter().filter(|s| s.zone == z).count();
        assert_eq!(zones.map(by_zone), [137, 144, 2, 97, 73, 85]);
        assert_eq!(zones.map(by_zone).iter().sum::<usize>(), rows.len());
        for zone in zones {
            assert!(zone_spawns(zone).count() + 16 <= crate::area::MAX_ACTORS);
        }
        assert!(rows
            .iter()
            .all(|s| s.lsb.is_some() && matches!(s.kind, Kind::Lsb | Kind::LsbRegion)));
        assert!(rows.iter().all(|s| (1..=75).contains(&s.level)));
        let named = |zone: u16, name: &str| {
            rows.iter()
                .filter(|s| s.zone == zone && s.name == name)
                .count()
        };
        // The carriers of the pop items and key items the quests need.
        for (zone, name, count) in [
            (15u16, "Mesa Wivre", 11usize),
            (15, "Deep Eye", 12),
            (45, "Canyon Eft", 12),
            (215, "Gullycampa", 16),
            (215, "Ignis Eruca", 14),
            (215, "Tunga", 1),
            (218, "Ouzelum", 1),
            (254, "Melo Melo", 1),
        ] {
            assert_eq!(named(zone, name), count, "{zone} {name}");
        }
        for name in ["Tunga", "Ouzelum", "Melo Melo"] {
            assert!(rows
                .iter()
                .filter(|s| s.name == name)
                .all(|s| s.condition.notorious()));
        }
    }

    /// A population grown by its field spawns gives its authored rows back
    /// (`base`), which is what the mission packs check; one without field
    /// spawns is returned as it is.
    #[test]
    fn the_base_of_a_grown_population_is_its_authored_rows() {
        use crate::area::Binding;
        for zone in [25u16, 51, 121, 161] {
            let binding = Binding {
                scene: crate::warp_network::scene(zone).unwrap(),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 71,
                area_source: 72,
            };
            let authored = Actor {
                id: 0x0100_0000 | (u32::from(zone) << 12) | 0x3fe,
                source_row: 0x3fe,
                name: "Mission Actor".into(),
                home: glam::Vec3::new(4000., 0., 4000.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            };
            let before =
                Definition::new_with_spawn(binding, vec![authored], glam::Vec3::ZERO).unwrap();
            assert_eq!(base(&before).unwrap(), before);
            let grown = extend(&before).unwrap().unwrap();
            assert!(grown.actors().len() > before.actors().len());
            assert_eq!(base(&grown).unwrap(), before);
            assert_eq!(
                bases(&[grown.clone(), before.clone()]).unwrap(),
                [before.clone(), before]
            );
        }
    }

    /// A population every revision grew, taken back to an earlier revision
    /// (`upto`), is the population that revision made: its authored rows
    /// and the field spawns of that revision and before, which `extend`
    /// grows back to the same population (what a save made at that
    /// revision is upgraded by). Revision 0 is `base`.
    #[test]
    fn an_earlier_revisions_population_grows_back_to_the_current_one() {
        use crate::area::Binding;
        for zone in [51u16, 61, 79, 35] {
            let binding = Binding {
                scene: crate::warp_network::scene(zone).unwrap(),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 71,
                area_source: 72,
            };
            let authored = Actor {
                id: 0x0100_0000 | (u32::from(zone) << 12) | 0x3fe,
                source_row: 0x3fe,
                name: "Mission Actor".into(),
                home: glam::Vec3::new(4000., 0., 4000.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            };
            let empty =
                Definition::new_with_spawn(binding, vec![authored], glam::Vec3::ZERO).unwrap();
            let current = extend(&empty).unwrap().unwrap();
            assert_eq!(upto(&current, REVISION).unwrap(), current);
            assert_eq!(upto(&current, 0).unwrap(), base(&current).unwrap());
            assert_eq!(base(&current).unwrap(), empty);
            for revision in 0..REVISION {
                let earlier = upto(&current, revision).unwrap();
                let rows = zone_spawns(zone).filter(|s| s.revision <= revision).count();
                assert_eq!(earlier.actors().len(), 1 + rows, "{zone} {revision}");
                if earlier == current {
                    assert!(extend(&earlier).unwrap().is_none());
                } else {
                    assert_eq!(extend(&earlier).unwrap(), Some(current.clone()));
                    validate_expansion(&earlier, &current).unwrap();
                }
            }
        }
    }

    /// re911: the same unreleased revision 17 populates the three areas new
    /// in the catalog, Castle Zvahl Keep [S] (155), Kamihr Drifts (267) and
    /// Woh Gates (273), with LandSandBoat's spawns of every species that has
    /// an owned rig; no earlier zone gains a row.
    #[test]
    fn revision_seventeen_populates_castle_zvahl_keep_s_kamihr_drifts_and_woh_gates() {
        let t = table().unwrap();
        let rows: Vec<_> = t
            .iter()
            .filter(|s| s.revision == 17 && matches!(s.zone, 155 | 267 | 273))
            .collect();
        assert_eq!(rows.len(), 634);
        let count = |zone: u16| rows.iter().filter(|s| s.zone == zone).count();
        assert_eq!((count(155), count(267), count(273)), (181, 156, 297));
        for zone in [155u16, 267, 273] {
            assert!(zone_spawns(zone).all(|s| s.revision == 17), "{zone}");
            let ordinary = zone_spawns(zone)
                .filter(|s| s.condition == Condition::Always)
                .count();
            assert!(ordinary <= 288, "{zone}");
            assert!(zone_spawns(zone).count() + 16 <= crate::area::MAX_ACTORS);
        }
        for s in &rows {
            assert!(
                matches!(s.kind, Kind::Lsb | Kind::LsbRegion),
                "{:#010x}",
                s.id
            );
            assert!(s.lsb.is_some() && s.level == 75, "{:#010x}", s.id);
            assert!(crate::aggro::behaviour(s.id).is_some(), "{:#010x}", s.id);
        }
        let named = |zone: u16, name: &str| zone_spawns(zone).any(|s| s.name == name);
        // The species re911 rigged and the ones already rigged.
        for name in [
            "Demon Magus",
            "Gnarled Gargouille",
            "Orcish Wyrmbrander",
            "Meteor Quadav",
            "Yagudo Hierogrammat",
            "Keep Imp",
            "Doom Lens",
        ] {
            assert!(named(155, name), "{name}");
        }
        assert!(named(136, "Grand'Goule"));
        for name in [
            "Cicatricose Raaz",
            "Bedraggled Lucerewe",
            "Shaggy Ovim",
            "Gnarring Yztarg",
            "Snowpelt Rabbit",
            "Ashen Tiger",
        ] {
            assert!(named(267, name), "{name}");
        }
        for name in [
            "Nesting Hippogryph",
            "Apex Toad",
            "Metalcruncher Worm",
            "Velkk Abyssal",
            "Apex Jagil",
        ] {
            assert!(named(273, name), "{name}");
        }
        // Not placed: no owned creature rig for their models.
        assert!(!named(267, "Graupel Formation"));
        assert!(!named(273, "Spinescent Protuberance"));
        // The notorious monsters on their own timers (Varkolak, Schorl
        // Umbril) and the weather elementals of the keep.
        assert_eq!(
            zone_spawns(155)
                .filter(|s| s.name == "Varkolak" && s.condition == Condition::Notorious)
                .count(),
            3
        );
        assert!(zone_spawns(155).any(|s| matches!(s.condition, Condition::Weather(_))));
    }

    /// re904: revision 17 populates Sih Gates (268) and Foret de Hennetiel
    /// (262), in the catalog since re871 without monsters, with
    /// LandSandBoat's spawns of every species that has an owned rig; Rala
    /// Waterways [U] (259) stays without field rows (its LandSandBoat rows
    /// are instance monsters with no position).
    #[test]
    fn revision_seventeen_populates_sih_gates_and_foret_de_hennetiel() {
        use std::collections::BTreeSet;
        let t = table().unwrap();
        // re905 shares revision 17 (136-138): re904's rows are its zones'.
        let rows: Vec<_> = t
            .iter()
            .filter(|s| s.revision == 17 && matches!(s.zone, 262 | 268))
            .collect();
        // re911: and the six Unrelenting Dullahan.
        assert_eq!(rows.len(), 538 + 6);
        let sih: Vec<_> = rows.iter().filter(|s| s.zone == 268).collect();
        let foret: Vec<_> = rows.iter().filter(|s| s.zone == 262).collect();
        assert_eq!((sih.len(), foret.len()), (256, 288));
        // Before revision 17 neither zone had a field row; Rala Waterways
        // [U] has none at all.
        for zone in [262u16, 268] {
            assert!(zone_spawns(zone).all(|s| s.revision == 17), "{zone}");
        }
        assert_eq!(zone_spawns(259).count(), 0);
        // Every row is a LandSandBoat spawn (fixed point or roam region) at
        // the engine's field level cap, the ordinary fill within re772's
        // bound and the zone within the 384-actor area bound.
        for s in &rows {
            assert!(
                matches!(s.kind, Kind::Lsb | Kind::LsbRegion),
                "{:#010x}",
                s.id
            );
            assert!(s.lsb.is_some() && s.level == 75, "{:#010x}", s.id);
            assert!(crate::aggro::behaviour(s.id).is_some(), "{:#010x}", s.id);
        }
        for zone in [&sih, &foret] {
            let ordinary = zone
                .iter()
                .filter(|s| s.condition == Condition::Always)
                .count();
            assert!(ordinary <= 288 && zone.len() < crate::area::MAX_ACTORS);
        }
        let roster = |rows: &[&&Spawn]| -> BTreeSet<String> {
            rows.iter().map(|s| s.name.clone()).collect()
        };
        let names =
            |list: &[&str]| -> BTreeSet<String> { list.iter().map(|s| (*s).to_string()).collect() };
        assert_eq!(
            roster(&sih),
            names(&[
                "Apex Chapuli",
                "Apex Jagil",
                "Apex Leech",
                "Apex Mandragora",
                "Bloated Acuex",
                "Bonaria",
                "Burrowing Chapuli",
                "Choleric Umbril",
                "Craklaw",
                "Echo Bats",
                "Esurient Bat",
                "Ferocious Funguar",
                "Flitting Bee",
                "Fulvous Jagil",
                "Hemorraghic Bats",
                "Javelin Wasp",
                "Loathsome Leech",
                "Loathsome Obdella",
                "Lyngbakr",
                "Macabre Bat",
                "Malodorous Twitherym",
                "Quiescent Leech",
                "Snapping Craklaw",
                "Speleothem Gefyrst",
                "Speleothem Ungeweder",
                "Sprightly Acuex",
                "Tortured Diremite",
                "Unrelenting Dullahan",
            ])
        );
        assert_eq!(
            roster(&foret),
            names(&[
                "Bashful Heartwing",
                "Bellicose Tarichuk",
                "Careening Twitherym",
                "Epigean Leafkin",
                "Glutinous Clot",
                "Hoary Craklaw",
                "Perfidious Crab",
                "Phantasmagoric Umbril",
                "Primordial Orobon",
                "Riverwashed Toad",
                "Scummy Slug",
                "Shrouded Obdella",
                "Skinsipper Chigoe",
                "Treefrost Gefyrst",
                "Vampire Leech",
                "Velkk Destructeur",
                "Velkk Sage",
                "Vorst Gnat",
                "Zoldeff Jagil",
            ])
        );
        // Sih Gates' Craklaw is LandSandBoat's notorious template on its own
        // timed respawn; Foret de Hennetiel's Phantasmagoric Umbril come out
        // only at night (20:00-04:00).
        let nms: Vec<_> = rows
            .iter()
            .filter(|s| s.condition == Condition::Notorious)
            .collect();
        assert_eq!(nms.len(), 11);
        assert!(nms.iter().all(|s| s.zone == 268 && s.name == "Craklaw"));
        let night: Vec<_> = rows.iter().filter(|s| s.window.is_some()).collect();
        assert_eq!(night.len(), 4);
        assert!(night
            .iter()
            .all(|s| s.name == "Phantasmagoric Umbril" && s.window == Some((20, 4))));
        // Their drops are LandSandBoat's lists (13 of Foret de Hennetiel's
        // templates have one; LandSandBoat gives Sih Gates none).
        assert!(!crate::field_drops::rolls(262, "Perfidious_Crab").is_empty());
        let with_drops = |zone| {
            crate::field_drops::templates()
                .filter(|(z, _)| *z == zone)
                .count()
        };
        assert_eq!((with_drops(262), with_drops(268)), (13, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_parses_and_every_row_is_bounded() {
        let table = table().unwrap();
        for s in table {
            assert!(s.radius >= 0.1 && s.radius <= 2.);
            assert!(s.height > 2. * s.radius + 0.11 && s.height <= 8.);
            assert!(s.source_row > 0 && s.source_row < 1024);
            assert_eq!(spawn(s.id), Some(s));
        }
    }

    #[test]
    fn profiles_follow_the_authored_curve() {
        assert_eq!(profile(1), (48, 8));
        assert_eq!(profile(10), (170, 22));
        assert_eq!(profile(20), (405, 44));
        assert_eq!(profile(75), (3000, 95));
        let mut last = (0, 0);
        for level in 1..=75 {
            let p = profile(level);
            assert!(p.0 >= last.0 && p.1 >= last.1);
            last = p;
        }
    }

    #[test]
    fn enemy_packets_bind_every_field_spawn() {
        let catalog = crate::enemies::builtin().unwrap();
        for s in table().unwrap() {
            let def = catalog.actor(s.id).unwrap();
            assert_eq!(def.level, s.level);
            assert_eq!(crate::area_combat::respawn_ticks(s.id), s.respawn * 60);
        }
    }

    /// re752: every `lsb` row is its LandSandBoat spawn: a row of the same
    /// zone, named by its group (or the leading words of its template, as
    /// the owned table names it), its level in the spawn's range, its
    /// respawn the spawn's, its window the spawn's (or, for a slot member
    /// without one, the other hours of a windowed slot partner), and a fixed
    /// point at the retail spot ((x, -y, z), within 1.5 m across and 2.5 m
    /// in height of the owned floor it was placed on).
    #[test]
    fn lsb_rows_are_their_landsandboat_spawns() {
        use crate::lsb_mobs::{self, Place};
        use glam::Vec3Swizzles;
        let t = lsb_mobs::tables().unwrap();
        let (mut fixed, mut region) = (0, 0);
        for s in table().unwrap() {
            let Some(id) = s.lsb else {
                continue;
            };
            let l = t.spawn(id).unwrap_or_else(|| panic!("{id:#010x}"));
            assert_eq!(l.zone, s.zone);
            let name = t.name(l);
            let words: Vec<&str> = l.template.split('_').collect();
            assert!(
                name == s.name
                    || (1..words.len()).any(|k| words[..k].join(" ") == s.name)
                    || lsb_mobs::owned_name(l) == Some(s.name.as_str()),
                "{id:#010x} {name} {}",
                s.name
            );
            // The range within the engine's levels (1-75).
            let lo = l.levels.0.clamp(1, 75);
            assert!(
                (lo..=l.levels.1.clamp(lo, 75)).contains(&s.level),
                "{id:#010x}"
            );
            // Revision 29: its script's timer or lottery, at one of its points.
            if let Some(nm) = t.scripted_nm(l).filter(|_| s.revision >= 29) {
                assert!(t.notorious(l), "{id:#010x}");
                assert_eq!(s.respawn, nm_respawn(nm.respawn));
                match (nm.lottery, s.condition) {
                    (None, Condition::Notorious) => assert_eq!(nm.sky, None),
                    (None, Condition::NotoriousSky(sky)) => assert_eq!(nm.sky, Some(sky)),
                    (
                        Some((ph, percent)),
                        Condition::Lottery {
                            placeholder,
                            count: 1,
                            chance,
                        },
                    ) => {
                        assert_eq!(percent, chance);
                        assert_eq!(spawn(placeholder).unwrap().lsb, Some(ph));
                    }
                    other => panic!("{id:#010x}: {other:?}"),
                }
                assert_eq!((s.kind, s.window), (Kind::Lsb, t.window(l)));
                assert!(
                    nm.points.iter().any(|p| {
                        // Revision 30 looks further for floor.
                        let (far, high) = if s.revision == 29 {
                            (1.5, 2.5)
                        } else {
                            (12., 6.)
                        };
                        let at = lsb_mobs::engine_point(*p);
                        at.xz().distance(s.home.xz()) <= far + 1e-3
                            && (at.y - s.home.y).abs() <= high
                    }),
                    "{id:#010x}"
                );
                continue;
            }
            // re764: a notorious row takes its own (or its slot cooldown's)
            // respawn under the NM bound; its condition is LandSandBoat's.
            match s.condition {
                // Revision 30's stand above, with their scripts' rows.
                Condition::NotoriousSky(_) => panic!("{id:#010x}"),
                Condition::Always => {
                    assert!(
                        !t.notorious(l) && t.weather_element(l).is_none(),
                        "{id:#010x}"
                    );
                    assert_eq!(s.respawn, lsb_respawn(t.respawn(l)));
                }
                Condition::Notorious => {
                    assert!(t.notorious(l) && t.lottery(l).is_none(), "{id:#010x}");
                    assert_eq!(s.respawn, nm_respawn(t.respawn(l)));
                }
                // Revision 22: a script's lottery (Despot's sixteen
                // placeholders, `crate::sky`): its chance and cooldown are
                // the script's.
                Condition::Lottery {
                    placeholder,
                    count,
                    chance,
                } if count > 1 => {
                    assert!(t.notorious(l) && t.lottery(l).is_none(), "{id:#010x}");
                    assert_eq!(s.id, crate::sky::DESPOT);
                    assert_eq!(
                        (placeholder, count, chance),
                        (crate::sky::DESPOT - 16, 16, crate::sky::DESPOT_CHANCE)
                    );
                    assert_eq!(s.respawn, crate::sky::DESPOT_COOLDOWN);
                    for ph in lottery_placeholders(s.id) {
                        let p = spawn(ph).unwrap();
                        assert_eq!((p.condition, p.zone), (Condition::Always, s.zone));
                        assert_eq!(lottery_of_placeholder(ph), Some(s.id));
                    }
                }
                Condition::Lottery {
                    placeholder,
                    chance,
                    ..
                } => {
                    let lot = t.lottery(l).unwrap();
                    assert!(t.notorious(l), "{id:#010x}");
                    assert_eq!(chance, lot.chance);
                    assert_eq!(
                        s.respawn,
                        nm_respawn(lot.cooldown.unwrap_or_else(|| t.respawn(l)))
                    );
                    // The placeholder is an ordinary member of its slot.
                    let ph = spawn(placeholder).unwrap();
                    let pl = t.spawn(ph.lsb.unwrap()).unwrap();
                    assert_eq!(ph.condition, Condition::Always);
                    assert_eq!((pl.slot, ph.zone), (l.slot, s.zone), "{id:#010x}");
                    assert_eq!(lottery_of_placeholder(placeholder), Some(s.id));
                }
                Condition::Weather(e) => {
                    assert_eq!(t.weather_element(l), Some(e), "{id:#010x}");
                    assert_eq!(s.respawn, lsb_respawn(t.respawn(l)));
                }
                // re802: LandSandBoat's scripted quest monster.
                Condition::Quest(_) => {
                    assert_ne!(t.spawn_type(l) & lsb_mobs::SCRIPTED, 0, "{id:#010x}");
                    assert_eq!(s.respawn, lsb_respawn(t.respawn(l)));
                }
            }
            let own = t.window(l);
            let partner = || {
                l.slot.is_some_and(|slot| {
                    t.zone_spawns(l.zone).any(|o| {
                        o.slot == Some(slot)
                            && t.window(o).is_some_and(|(a, b)| s.window == Some((b, a)))
                    })
                })
            };
            assert!(
                s.window == own || (own.is_none() && partner()),
                "{id:#010x}"
            );
            match (&l.place, s.kind) {
                (Place::At(p, _) | Place::Route(p), Kind::Lsb) => {
                    let at = lsb_mobs::engine_point(*p);
                    // The survey tries offsets up to 1.5 m (f32 rounding).
                    assert!(at.xz().distance(s.home.xz()) <= 1.5 + 1e-3, "{id:#010x}");
                    assert!((at.y - s.home.y).abs() <= 2.5, "{id:#010x}");
                    fixed += 1;
                }
                (Place::Region(_), Kind::LsbRegion) => region += 1,
                _ => panic!("{id:#010x}: kind"),
            }
        }
        assert!(fixed + region > 1000, "{fixed} {region}");
    }

    /// re756: re752's 3,168 rows are revision 1 and each zone's revision 2
    /// rows follow them, so a population grown by revision 1 grows by
    /// exactly the revision 2 rows to the definition a field-free
    /// population reaches in one step (a v98 save stays upgradeable).
    #[test]
    fn a_revision_one_population_grows_to_the_one_step_definition() {
        let table = table().unwrap();
        assert_eq!(table.iter().filter(|s| s.revision == 1).count(), 3168);
        assert!(table.iter().filter(|s| s.revision == 2).count() > 1500);
        // re764: revision 3 (notorious monsters, their placeholders and
        // Ro'Maeve, which had none) grows a population of any earlier
        // revision to the one-step definition too.
        assert!(table.iter().filter(|s| s.revision == 3).count() > 200);
        // re767: revision 4 (the species re767 gave hostile rigs: gigas,
        // shadows, elementals, the later-range models, the NMs' own
        // models) carries conditions as revision 3 does.
        assert!(table.iter().filter(|s| s.revision == 4).count() > 200);
        // re772: revision 5 (the rows the 128-actor area bound and the 96
        // ordinary rows per zone left out) grows zones above the old bound.
        assert!(table.iter().filter(|s| s.revision == 5).count() > 8000);
        assert!(
            (100u16..=300)
                .filter(|z| zone_spawns(*z).count() > crate::area::LEGACY_ACTORS)
                .count()
                > 20
        );
        assert!((1u16..=300).all(|z| zone_spawns(z).count() + 16 <= crate::area::MAX_ACTORS));
        // re778: revision 6 is the 16 gnats (model 2012) of Meriphataud
        // Mountains [S], placed beyond the ordinary bound within the room.
        let six: Vec<_> = table.iter().filter(|s| s.revision == 6).collect();
        assert_eq!(six.len(), 16);
        assert!(six.iter().all(|s| s.zone == 97 && s.name == "Gnat"));
        assert_eq!(zone_spawns(97).filter(|s| s.revision < 30).count(), 303);
        // re797: revision 7 is the three [S] areas new in the catalog, from
        // LandSandBoat's spawns only, and nothing else.
        let seven: Vec<_> = table.iter().filter(|s| s.revision == 7).collect();
        assert_eq!(seven.len(), 805);
        assert!(seven.iter().all(|s| matches!(s.zone, 84 | 91 | 98)));
        assert!(seven.iter().all(|s| s.lsb.is_some()));
        for zone in [84u16, 91, 98] {
            assert!(zone_spawns(zone).all(|s| matches!(s.revision, 7 | 29 | 30)));
        }
        // re800: revision 8 is East Ronfaure [S], North Gustaberg [S] and
        // West Sarutabaruta [S], from LandSandBoat's spawns only.
        let eight: Vec<_> = table.iter().filter(|s| s.revision == 8).collect();
        assert_eq!(eight.len(), 874);
        assert!(eight.iter().all(|s| matches!(s.zone, 81 | 88 | 95)));
        assert!(eight.iter().all(|s| s.lsb.is_some()));
        for (zone, n) in [(81u16, 290), (88, 290), (95, 294)] {
            let rows = || zone_spawns(zone).filter(|s| s.revision < 29);
            assert!(rows().all(|s| s.revision == 8));
            assert_eq!(rows().count(), n);
        }
        assert!(table
            .iter()
            .all(|s| s.revision >= 3 || s.condition == Condition::Always));
        for zone in [100u16, 102, 122, 123, 149, 157, 158, 195, 97, 84] {
            let rows: Vec<_> = zone_spawns(zone).collect();
            assert!(rows.windows(2).all(|w| w[0].revision <= w[1].revision));
            let binding = crate::area::Binding {
                scene: 71,
                area_ordinal: zone,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            };
            let empty = Definition::new_with_spawn(binding, Vec::new(), Vec3::ZERO).unwrap();
            let one_step = extend(&empty).unwrap().unwrap();
            for upto in 1..REVISION {
                let first: Vec<_> = rows
                    .iter()
                    .filter(|s| s.revision <= upto)
                    .map(|s| actor(s))
                    .collect();
                let earlier = if first.is_empty() {
                    empty.clone()
                } else {
                    empty.extend_actors(first).unwrap()
                };
                // A zone without rows of a later revision (re767: the
                // Ronfaure zones gain none in revision 4) is already
                // complete at `upto`.
                let Some(grown) = extend(&earlier).unwrap() else {
                    assert!(rows.iter().all(|s| s.revision <= upto), "zone {zone}");
                    assert_eq!(earlier, one_step, "zone {zone} at revision {upto}");
                    continue;
                };
                assert_eq!(grown, one_step, "zone {zone} from revision {upto}");
                validate_expansion(&earlier, &one_step).unwrap();
            }
            assert!(extend(&one_step).unwrap().is_none());
        }
    }

    /// re764: a slot's lottery NM waits at its placeholder (fresh and after
    /// its cooldown), takes the slot only when the placeholder's respawn
    /// completes and then with about its chance, and starts its cooldown
    /// when defeated; the placeholder is the one shown otherwise.
    #[test]
    fn lottery_nms_take_their_slot_from_a_respawned_placeholder() {
        use crate::area_combat::{NmSpawns, Population, LOTTERY_WAIT};
        use crate::practice::{Opponent, Outcome, Round};
        let nm = table()
            .unwrap()
            .iter()
            .find(|s| matches!(s.condition, Condition::Lottery { .. }))
            .expect("a lottery NM");
        let (placeholder, chance) = lottery(nm.id).unwrap();
        let ph = spawn(placeholder).unwrap();
        let binding = crate::area::Binding {
            scene: 71,
            area_ordinal: nm.zone,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let area =
            Definition::new_with_spawn(binding, vec![actor(ph), actor(nm)], Vec3::ZERO).unwrap();
        let mut p = Population::new(&area);
        assert_eq!(p.remaining(nm.id), Some(LOTTERY_WAIT));
        assert_eq!(p.remaining(ph.id), Some(0));
        let tick = |p: &mut Population, seed: u64| {
            let before = *p;
            p.tick_with_motion(&mut None, None, Vec3::ZERO, None);
            p.draw_lotteries(&before, seed, NmSpawns::Retail);
        };
        for seed in 0..600 {
            tick(&mut p, seed);
        }
        assert!(
            !p.lottery_up(nm.id),
            "no draw without a placeholder respawn"
        );
        p.validate_definition(&area, None).unwrap();
        // Defeat the placeholder; run its respawn to its last tick.
        let mut won = Round::for_opponent(Opponent::Area(ph.id), 100);
        won.finish(Outcome::Won);
        p.resolve(Some(won));
        while p.remaining(ph.id) != Some(1) {
            tick(&mut p, 7);
        }
        assert_eq!(p.remaining(nm.id), Some(LOTTERY_WAIT));
        let mut ups = 0u32;
        let mut up = None;
        for seed in 0..2000u64 {
            let mut q = p;
            tick(&mut q, seed * 7919);
            assert_eq!(q.remaining(ph.id), Some(0));
            if q.lottery_up(nm.id) {
                ups += 1;
                up = Some(q);
            }
        }
        let expected = 20 * u32::from(chance);
        assert!(
            ups.abs_diff(expected) <= expected / 3 + 10,
            "{ups} of 2000 for {chance}%"
        );
        // Up: defeat it; its cooldown runs down to the wait and holds there.
        let mut q = up.unwrap();
        q.validate_definition(&area, None).unwrap();
        let mut won = Round::for_opponent(Opponent::Area(nm.id), 100);
        won.finish(Outcome::Won);
        q.resolve(Some(won));
        assert_eq!(q.remaining(nm.id), Some(nm.respawn * 60));
        assert!(!q.lottery_up(nm.id));
        for _ in 0..nm.respawn * 60 + 100 {
            tick(&mut q, 3);
        }
        assert_eq!(q.remaining(nm.id), Some(LOTTERY_WAIT));
        assert_eq!(q.remaining(ph.id), Some(0));
        let bytes = q.encode();
        assert_eq!(Population::decode(&bytes).unwrap(), q);
    }

    /// The two Leaping Lizzies share one placeholder: one draw, one of them,
    /// and neither while the other is up or cooling. Outside Retail every
    /// miss raises the chance until it is certain, and the misses are saved.
    #[test]
    fn twins_share_a_placeholder_and_misses_raise_the_chance() {
        use crate::area_combat::{NmSpawns, Population, LOTTERY_WAIT};
        use crate::practice::{Opponent, Outcome, Round};
        const TWINS: [u32; 2] = [0x0106_b17c, 0x0106_b190];
        let (placeholder, chance) = lottery(TWINS[0]).unwrap();
        assert_eq!(chance, 8);
        let mut actors: Vec<_> = TWINS.iter().map(|i| actor(spawn(*i).unwrap())).collect();
        actors.push(actor(spawn(placeholder).unwrap()));
        let binding = crate::area::Binding {
            scene: 107,
            area_ordinal: 107,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let area = Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap();
        let won = |id: u32| {
            let mut round = Round::for_opponent(Opponent::Area(id), 100);
            round.finish(Outcome::Won);
            Some(round)
        };
        // A defeat of the placeholder and its respawn's last tick.
        let round = |p: &mut Population, seed: u64, spawns: NmSpawns| {
            p.resolve(won(placeholder));
            *p = p.elsewhere(u64::MAX);
            assert_eq!(p.remaining(placeholder), Some(1));
            let before = *p;
            p.tick_with_motion(&mut None, None, Vec3::ZERO, None);
            p.draw_lotteries(&before, seed, spawns);
        };
        for (spawns, most) in [(NmSpawns::Standard, 13), (NmSpawns::Fast, 7)] {
            let (mut ups, mut total, mut longest) = ([0u32; 2], 0, 0);
            for run in 0..400u64 {
                let mut p = Population::new(&area);
                let mut rounds = 0u8;
                while !TWINS.iter().any(|t| p.lottery_up(*t)) {
                    assert_eq!(TWINS.map(|t| p.misses(t)), [rounds; 2]);
                    rounds += 1;
                    round(&mut p, run * 1009 + u64::from(rounds) * 7919, spawns);
                    let saved = p.encode();
                    assert_eq!(Population::decode(&saved).unwrap(), p);
                    assert_eq!(&saved[..4] == b"APC3", p.misses(TWINS[0]) > 0);
                }
                assert!(rounds <= most, "{spawns:?}: {rounds}");
                assert_eq!(TWINS.map(|t| p.misses(t)), [0; 2]);
                let up = TWINS.iter().position(|t| p.lottery_up(*t)).unwrap();
                assert!(!p.lottery_up(TWINS[1 - up]));
                ups[up] += 1;
                total += u32::from(rounds);
                longest = longest.max(rounds);
                // Neither comes while this one is up, or cooling.
                for cooling in [false, true] {
                    if cooling {
                        p.resolve(won(TWINS[up]));
                    }
                    let mut q = p;
                    q.resolve(won(placeholder));
                    for _ in 0..200 {
                        let before = q;
                        q.tick_with_motion(&mut None, None, Vec3::ZERO, None);
                        q.draw_lotteries(&before, run, spawns);
                    }
                    assert!(!q.lottery_up(TWINS[1 - up]));
                    assert_eq!(q.misses(TWINS[1 - up]), 0);
                }
            }
            let mean = f64::from(total) / 400.;
            println!("{spawns:?}: {mean:.1} placeholders a spawn, {longest} at most, {ups:?}");
            assert!(ups.iter().all(|n| *n > 140), "{ups:?}");
            let expected = if spawns == NmSpawns::Standard {
                4.1
            } else {
                2.8
            };
            assert!((mean - expected).abs() < 0.4, "{mean}");
        }
        // Retail counts nothing, and saves as ever.
        let mut p = Population::new(&area);
        for seed in 0..5 {
            round(&mut p, seed, NmSpawns::Retail);
        }
        if TWINS.iter().all(|t| p.remaining(*t) == Some(LOTTERY_WAIT)) {
            assert_eq!(p.misses(TWINS[0]), 0);
            assert_eq!(&p.encode()[..4], b"APC1");
        }
        // A saved miss belongs to a waiting lottery monster only.
        let mut p = Population::new(&area);
        let mut seed = 0;
        while p.misses(TWINS[0]) == 0 {
            p = Population::new(&area);
            round(&mut p, seed, NmSpawns::Standard);
            seed += 1;
        }
        let good = p.encode();
        for (index, id) in p.ids().enumerate() {
            let mut bad = good;
            bad[16 + index * 8 + 7] = if id == placeholder { 1 } else { 100 };
            assert!(Population::decode(&bad).is_err(), "{id:#010x}");
        }
    }

    /// Standard keeps two hours of a day's wait and Fast one, a body falls at
    /// its own pace first, and time in other areas counts.
    #[test]
    fn notorious_waits_are_capped_and_run_on_elsewhere() {
        use crate::area_combat::{NmSpawns, Population};
        use crate::practice::{Opponent, Outcome, Round};
        const HOUR: u32 = 60 * 60 * 60;
        let rows = table().unwrap();
        let day = rows
            .iter()
            .find(|s| s.condition == Condition::Notorious && s.respawn == 24 * 60 * 60)
            .unwrap();
        let other = rows
            .iter()
            .find(|s| s.zone == day.zone && s.condition == Condition::Always)
            .unwrap();
        let binding = crate::area::Binding {
            scene: 71,
            area_ordinal: day.zone,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let area = Definition::new_with_spawn(binding, vec![actor(day), actor(other)], Vec3::ZERO)
            .unwrap();
        let mut fallen = Population::new(&area);
        for id in [day.id, other.id] {
            let mut won = Round::for_opponent(Opponent::Area(id), 100);
            won.finish(Outcome::Won);
            fallen.resolve(Some(won));
        }
        let up_after = |spawns: NmSpawns, mut p: Population| {
            let mut ticks = 0u32;
            while !p.available(day.id) {
                p.tick_with_motion(&mut None, None, Vec3::ZERO, None);
                p.shorten_notorious(spawns);
                ticks += 1;
                if ticks == 600 {
                    // The body's age is what the viewer shows it by.
                    assert_eq!(p.remaining(day.id), Some(24 * HOUR - 600));
                }
            }
            p.validate_definition(&area, None).unwrap();
            ticks
        };
        assert_eq!(up_after(NmSpawns::Standard, fallen), 2 * HOUR);
        assert_eq!(up_after(NmSpawns::Fast, fallen), HOUR);
        let mut p = fallen;
        for _ in 0..4000 {
            p.tick_with_motion(&mut None, None, Vec3::ZERO, None);
            p.shorten_notorious(NmSpawns::Retail);
        }
        assert_eq!(p.remaining(day.id), Some(24 * HOUR - 4000));
        // Elsewhere for three hours: Standard has it up at once, Retail 21
        // hours on; an ordinary monster is back on the first tick.
        let back = fallen.elsewhere(u64::from(3 * HOUR));
        assert_eq!(back.remaining(day.id), Some(21 * HOUR));
        assert_eq!(back.remaining(other.id), Some(1));
        assert!(up_after(NmSpawns::Standard, back) <= 2);
        // Ordinary waits are the respawn setting's alone.
        let mut p = fallen;
        p.shorten_notorious(NmSpawns::Fast);
        assert_eq!(p.remaining(other.id), Some(other.respawn_ticks()));
        // Those up stay up.
        assert_eq!(Population::new(&area).elsewhere(9), Population::new(&area));
    }

    /// re764: a weather spawn is up only while its zone's weather brings its
    /// element (and never in an hour outside its window).
    #[test]
    fn weather_spawns_are_up_only_in_their_elements_weather() {
        let weather = crate::zone_weather::table();
        let zone = 82u16;
        let rain = crate::zone_weather::id_of(b"rain").unwrap();
        let water = crate::lsb_mobs::element_index("water").unwrap();
        let row = Spawn {
            zone,
            id: 0x0105_2fff,
            source_row: 1,
            name: "Water Elemental".into(),
            level: 30,
            home: Vec3::ZERO,
            radius: 0.5,
            height: 2.,
            kind: Kind::Lsb,
            group: 0,
            respawn: 300,
            window: None,
            lsb: Some(0x0105_2fff),
            revision: 3,
            condition: Condition::Weather(water),
        };
        let (mut wet, mut dry) = (0, 0);
        for slot in 0..400u64 {
            let ticks = slot * crate::zone_weather::SLOT_TICKS + 99;
            let clock = crate::clock::WorldClock::decode(ticks).unwrap();
            let id = weather.id_at(zone, ticks).unwrap();
            let brings = crate::zone_weather::element(id) == Some(water);
            assert_eq!(dormant_row(&row, clock), !brings, "slot {slot}");
            if id == rain {
                wet += 1;
            } else if !brings {
                dry += 1;
            }
        }
        assert!(wet > 10 && dry > 100, "{wet} {dry}");
        let windowed = Spawn {
            window: Some((20, 4)),
            ..row.clone()
        };
        let noon = (0..400u64)
            .map(|d| d * 1440 * 144 + 12 * 60 * 144)
            .find(|t| crate::zone_weather::element(weather.id_at(zone, *t).unwrap()) == Some(water))
            .unwrap();
        let clock = crate::clock::WorldClock::decode(noon).unwrap();
        assert!(!dormant_row(&row, clock) && dormant_row(&windowed, clock));
    }

    /// re764: field spawns roam as their LandSandBoat templates do: worms,
    /// ambushers and scripted roamers stay, point spawns walk their roam
    /// distance, region spawns their region's disc, every disc within the
    /// engine's roaming leash; camp and spread rows keep the engine's walk.
    #[test]
    fn landsandboat_spawns_roam_as_their_templates() {
        let t = crate::lsb_mobs::tables().unwrap();
        let discs = region_discs().unwrap();
        let (mut still, mut point, mut region) = (0, 0, 0);
        for s in table().unwrap() {
            let Some(r) = roam(s.id) else {
                assert!(s.lsb.is_none(), "{:#010x}", s.id);
                continue;
            };
            let l = t.spawn(s.lsb.unwrap()).unwrap();
            assert!(r.pause.0 > 0 && r.pause.0 <= r.pause.1, "{:#010x}", s.id);
            assert!(
                r.leash + r.centre.length() <= crate::area_motion::ROAM_LEASH + 0.06,
                "{:#010x}",
                s.id
            );
            if t.roam(l)
                .is_some_and(|x| x.flags & crate::lsb_mobs::ROAM_STILL != 0)
            {
                assert_eq!(r.leash, 0.);
                still += 1;
            } else if s.kind == Kind::LsbRegion {
                let (radius, centre) = discs[&s.id];
                assert_eq!((r.leash, r.centre), (radius, centre));
                assert!(r.leash >= 2.);
                region += 1;
            } else {
                assert_eq!((r.leash, r.centre), (LSB_ROAM_DISTANCE, glam::Vec2::ZERO));
                point += 1;
            }
        }
        assert!(
            still > 10 && point > 10 && region > 4000,
            "{still} {point} {region}"
        );
        assert_eq!(
            discs.len(),
            region
                + table()
                    .unwrap()
                    .iter()
                    .filter(|s| {
                        s.kind == Kind::LsbRegion && roam(s.id).is_some_and(|r| r.leash == 0.)
                    })
                    .count()
        );
    }

    /// rc19 testers' report: ghosts by day. (The Poltergeists of the open
    /// country are Evil Weapons, up at every hour.)
    #[test]
    fn the_undead_of_the_open_country_come_out_at_night_only() {
        let at = |hour: u64| crate::clock::WorldClock::decode(hour * 60 * 144).unwrap();
        let rows = |zone: u16, name: &'static str| {
            let of = move |s: &&Spawn| s.zone == zone && s.name == name;
            table().unwrap().iter().filter(of).collect::<Vec<_>>()
        };
        for (zone, name) in [(108, "Ghost"), (117, "Skeleton Warrior"), (112, "Etemmu")] {
            let rows = rows(zone, name);
            assert!(!rows.is_empty(), "{zone} {name}");
            for s in rows {
                let up: Vec<u64> = (0..24).filter(|h| !dormant_row(s, at(*h))).collect();
                let night: Vec<u64> = (0..24).filter(|h| !(6..18).contains(h)).collect();
                assert_eq!(up, night, "{zone} {name}");
            }
        }
        assert!(rows(108, "Poltergeist")
            .iter()
            .all(|s| !dormant_row(s, at(12))));
        // The Gusgen Mines' are underground, up at every hour.
        assert!(rows(196, "Ghoul").iter().all(|s| !dormant_row(s, at(12))));
        assert!(!rows(196, "Ghoul").is_empty());
    }

    #[test]
    fn windowed_spawns_sleep_outside_their_hours() {
        let s = table()
            .unwrap()
            .iter()
            .find(|s| hours(s).is_some_and(|w| w.0 > w.1))
            .expect("a night spawn");
        let (a, b) = hours(s).unwrap();
        let at = |hour: u64| crate::clock::WorldClock::decode(hour * 60 * 144).unwrap();
        assert!(!dormant(s.id, at(u64::from(a))));
        assert!(!dormant(s.id, at(u64::from(b + 23) % 24)));
        assert!(dormant(s.id, at(u64::from(b))));
        assert!(dormant(s.id, at(12)));
        let always = table()
            .unwrap()
            .iter()
            .find(|s| hours(s).is_none())
            .unwrap();
        assert!(!dormant(always.id, at(12)) && !dormant(always.id, at(0)));
    }

    #[test]
    fn extension_keeps_history_and_skips_held_rows() {
        let binding = crate::area::Binding {
            scene: 71,
            area_ordinal: 4000 % 297,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let base = Definition::new(
            binding,
            vec![Actor {
                id: 0x0100_0000 | (u32::from(binding.area_ordinal) << 12) | 5,
                source_row: 5,
                name: "Fixture".into(),
                home: Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let grown = base
            .extend_actors(vec![Actor {
                id: base.actors()[0].id + 1,
                source_row: 6,
                name: "Fixture".into(),
                home: Vec3::X * 5.,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }])
            .unwrap();
        base.validate_extension(&grown).unwrap();
        assert_ne!(base.identity(), grown.identity());
        assert!(base.extend_actors(vec![base.actors()[0].clone()]).is_err());
    }

    /// re772: the host's per-tick cost with the grown populations (revision
    /// 5, up to 384 actors) against revision 4, roaming on, on an analytical
    /// floor (the homes flattened onto one plane: the cost is the motion
    /// rules over every body, not the zone mesh). Timing only: run in
    /// release with
    /// `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn tick_cost_of_the_grown_populations() {
        use crate::{authority::Authority, collision::CollisionWorld};
        fn pad(c: Vec3, half: f32) -> [[[f32; 3]; 3]; 2] {
            let (a, b) = (c - Vec3::new(half, 0., half), c + Vec3::new(half, 0., half));
            [
                [[a.x, c.y, a.z], [b.x, c.y, b.z], [b.x, c.y, a.z]],
                [[a.x, c.y, a.z], [a.x, c.y, b.z], [b.x, c.y, b.z]],
            ]
        }
        for zone in [120u16, 151, 149, 157] {
            let rows: Vec<_> = zone_spawns(zone).collect();
            let flat = |v: Vec3| Vec3::new(v.x, 0., v.z);
            let entry = flat(rows[0].home) + Vec3::new(0., 0., 1.5);
            let scene = 0x5eed_0000 + u64::from(zone);
            let binding = crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            };
            let empty = Definition::new_with_spawn(binding, Vec::new(), entry).unwrap();
            for upto in [4u8, REVISION] {
                let actors: Vec<_> = rows
                    .iter()
                    .filter(|s| s.revision <= upto)
                    .map(|s| Actor {
                        home: flat(s.home),
                        ..actor(s)
                    })
                    .collect();
                let area = empty.extend_actors(actors).unwrap();
                let mut triangles = Vec::new();
                triangles.extend(pad(entry, 4.));
                for a in area.actors() {
                    triangles.extend(pad(a.home, 12.));
                }
                let mut authority = Authority::new_area(
                    CollisionWorld::new(triangles),
                    glam::Vec2::new(entry.x, entry.z),
                    scene,
                    std::sync::Arc::new(area.clone()),
                )
                .unwrap()
                .with_roaming(Vec::<u32>::new());
                // Settle the first legs, then time a minute of 60 Hz ticks.
                for _ in 0..600 {
                    authority.advance(1. / 60.).unwrap();
                }
                let ticks = 3600;
                let start = std::time::Instant::now();
                for _ in 0..ticks {
                    authority.advance(1. / 60.).unwrap();
                }
                let per = start.elapsed().as_secs_f64() * 1e6 / f64::from(ticks);
                println!(
                    "TICK zone {zone} revision<={upto} actors {} per-tick {per:.1} us",
                    area.actors().len()
                );
            }
        }
    }
}
