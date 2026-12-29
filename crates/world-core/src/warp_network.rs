//! re751: the teleport networks. Home Point crystals, Survival Guides and the
//! nations' outpost warps.
//!
//! Data. The sites (each Home Point, Survival Guide, outpost overseer and
//! outpost teleporter: its owned zone entity and where it stands) and the
//! arrivals of each network are LandSandBoat data tables
//! (`content/lsb/*.tsv`, GPL-3.0-or-later, header per file), in that project's server
//! frame: x and z as the engine's, height = -y, facing `rot` 0-255. The
//! engine-authored corrections (`content/npc/warp-network.tsv`) move a spot
//! that does not stand on the owned collision, re-point an entity whose
//! owned index differs in this client, or drop a row. Every site and arrival
//! of an area the engine carries (`landscapes::VERIFIED`) is checked against
//! the owned collision and drawn mesh (`asset_cache::area`'s owned test), and
//! the authority still checks each point on the loaded area's collision.
//!
//! Behaviour (the owned client's menus, the owned event text, and
//! LandSandBoat's scripts as a behaviour reference; no code copied):
//! - Touching a Home Point registers it (its owned line, [`lines`]); its
//!   menu sets the home point and warps to any registered Home
//!   Point. A warp between Home Points of one nonzero group (a nation's
//!   cities, Jeuno, Aht Urhgan...) is free; any other costs 500 gil times the
//!   destination's fee multiplier (1 in towns, 2 in the field).
//! - Touching a Survival Guide registers it; its menu warps to any other
//!   registered guide for 100 gil (engine policy: retail also takes 50 tabs,
//!   which the engine does not model).
//! - Talking to an outpost's Conquest Overseer registers the outpost. A
//!   nation's outpost teleporter (Jeanvirgaud, Conrad, Rottata) warps to any
//!   registered outpost for the region's fee, at or above its minimum level.
//!   ENGINE POLICY: the engine has no conquest war, so every region counts as
//!   allied (owned by the character's nation): the fee is never tripled and
//!   no outpost is refused for its owner. The teleporter also warps to a
//!   registered outpost for conquest points (`conquest`,
//!   [`Choice::Conquest`]: a tenth of the fee, spent with the arrival).
//! - The nations' gate and embassy guards are sites too ([`Role::Guard`]):
//!   Signet and their conquest stock (`conquest`).
//! - Defeat return ("Return to home point") and an Item Warp carry the
//!   character to the set home point; with none set (or one the engine
//!   cannot reach) the campaign home keeps its rule (`world_host::home_point`).
//! - Every destination asks [`crate::zone_access::entry_blocker`] first (the
//!   [S] lock).
//!
//! - re797: a Cavernous Maw (`shadowreign`) is a site of its own network,
//!   [`Network::Maw`]: its one row carries the character to the maw's twin
//!   (today's zone <-> its [S] twin) once the passage is open
//!   (`shadowreign::passage_open`: the maw pair registered in the WTG1
//!   record, or a past maw's first use). No fee.
//!
//! - re803: Abyssea (`abyssea`) has a network of its own,
//!   [`Network::Abyssea`]: each Cavernous Maw of La Theine Plateau,
//!   Konschtat Highlands and Tahrongi Canyon and its Abyssea twin carries
//!   the character across (main level 30, no fee); the Veridical Confluxes
//!   warp within their area for cruor (`abyssea`'s record, not gil); the
//!   eject and searing-ward returns are rows of it too (taken by the
//!   authority, never offered on a menu).
//!
//! Registrations and the set home point are character progress (the TEL1
//! record, [`Book`]); a pending warp is session state ([`Request`]). The maw
//! registrations are the WTG1 record's (`crate::wotg`), not TEL1's.
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

pub const HOME_POINTS_SOURCE: &str = include_str!("../content/lsb/homepoints.tsv");
pub const GUIDES_SOURCE: &str = include_str!("../content/lsb/survival-guides.tsv");
pub const OUTPOSTS_SOURCE: &str = include_str!("../content/lsb/outposts.tsv");
pub const OVERSEERS_SOURCE: &str = include_str!("../content/lsb/outpost-overseers.tsv");
pub const TELEPORTERS_SOURCE: &str = include_str!("../content/lsb/outpost-teleporters.tsv");
/// Engine-authored corrections (re751).
pub const CORRECTIONS_SOURCE: &str = include_str!("../content/npc/warp-network.tsv");

/// Gil for a Home Point warp, per fee multiplier.
pub const HOME_POINT_FEE: u32 = 500;
/// Gil for a Survival Guide warp (engine policy; tabs are not modelled).
pub const GUIDE_FEE: u32 = 100;
/// How far from the site a warp request still holds (the 2.5 m talk range
/// with half a metre of slack, as `teleport::REACH`).
pub const REACH: f32 = 3.;

/// The owned lines the menus show, by number (`crate::owned_text`): the
/// install gives their text at run time. Every zone with a Home Point,
/// Survival Guide or outpost teleporter holds the same lines under its own
/// numbers, so one zone's message file gives each network's: Southern San
/// d'Oria's (zone 230) the Home Point's, Northern San d'Oria's (231) the
/// Survival Guide's and the outpost teleporter's, Batallia Downs' (105) the
/// Cavernous Maws'. A line the install does not give is left out.
pub mod lines {
    use crate::owned_text::Line;
    pub const HOME_POINTS: u16 = 230;
    pub const GUIDES: u16 = 231;
    pub const OUTPOSTS: u16 = 231;
    pub const MAWS: u16 = 105;
    /// A Home Point line, counted from LandSandBoat's `HOMEPOINT_SET`
    /// (Southern San d'Oria's `IDs.lua`, number 24 there and here) so a
    /// client that numbers the zone's messages differently still finds it.
    const fn hp(message: u32) -> Line {
        Line::new(HOME_POINTS, message, 0).anchored(24, "Home point set!")
    }
    /// A Survival Guide line, counted from LandSandBoat's
    /// `COMMON_SENSE_SURVIVAL` (Northern San d'Oria's `IDs.lua`, which
    /// numbers it 18526; 18415 here).
    const fn guide(message: u32) -> Line {
        Line::new(GUIDES, message, 0).anchored(18415, COMMON_SENSE_SURVIVAL)
    }
    /// LandSandBoat's quote (`scripts/zones/Northern_San_dOria/IDs.lua`,
    /// GPL-3.0-or-later).
    const COMMON_SENSE_SURVIVAL: &str = "It appears that you have arrived at a new survival guide provided by the Adventurers' Mutual Aid Network. Common sense dictates that you should now be able to teleport here from similar tomes throughout the world.";
    /// Setting a home point (its two lines).
    pub const SET_INFO: Line = hp(22);
    pub const SET_DONE: Line = hp(24);
    /// The Home Point's question's rows: travel, set.
    pub const HP_TRAVEL: Line = hp(26).option(0);
    pub const HP_SET: Line = hp(26).option(1);
    pub const HP_REGISTERED: Line = hp(27);
    pub const HP_INFO: Line = hp(28);
    pub const HP_NONE: Line = hp(31);
    pub const GUIDE_REGISTERED: Line = guide(18415);
    pub const GUIDE_INFO: Line = guide(18416);
    pub const GUIDE_NONE: Line = guide(18421);
    /// The guide's question (its list of places left out).
    pub const GUIDE_WHERE: Line = guide(18422);
    pub const OUTPOST_WELCOME: Line = Line::new(OUTPOSTS, 12999, 0);
    pub const OUTPOST_INFO: Line = Line::new(OUTPOSTS, 13002, 0);
    pub const OUTPOST_LEVEL: Line = Line::new(OUTPOSTS, 13004, 0);
    pub const OUTPOST_JOURNEY: Line = Line::new(OUTPOSTS, 13008, 0);
    pub const OUTPOST_NONE: Line = Line::new(OUTPOSTS, 13009, 0);
    /// re797: the maws' lines (the first messages of the maw's events).
    pub const MAW_BREATH: Line = Line::new(MAWS, 7331, 0);
    pub const MAW_DRAW: Line = Line::new(MAWS, 7332, 0);
    /// Every line above (the reference test's list).
    pub const ALL: [Line; 18] = [
        SET_INFO,
        SET_DONE,
        HP_TRAVEL,
        HP_SET,
        HP_REGISTERED,
        HP_INFO,
        HP_NONE,
        GUIDE_REGISTERED,
        GUIDE_INFO,
        GUIDE_NONE,
        GUIDE_WHERE,
        OUTPOST_WELCOME,
        OUTPOST_INFO,
        OUTPOST_LEVEL,
        OUTPOST_JOURNEY,
        OUTPOST_NONE,
        MAW_BREATH,
        MAW_DRAW,
    ];
}

/// An owned line of the networks as shown ("" when hidden).
pub fn say(line: crate::owned_text::Line) -> String {
    crate::owned_text::text(line, &crate::owned_text::Fill::default())
}

/// The three networks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Network {
    HomePoint,
    SurvivalGuide,
    Outpost,
    /// re797: a Cavernous Maw's passage to its twin (index: the maw's row
    /// of `shadowreign::maws`).
    Maw,
    /// re803: Abyssea's passages (index: [`ABYSSEA_MAWS`] + the maw's row of
    /// `abyssea::maws`, [`ABYSSEA_CONFLUXES`] + the conflux's row,
    /// [`ABYSSEA_EJECTS`] + the area's row of `abyssea::areas`,
    /// [`ABYSSEA_WARDS`] + the same).
    Abyssea,
    /// re816: the Waypoints of Adoulin and its frontier (index: the
    /// Waypoint's unlock slot, `soa::Waypoint::unlock`; [`ONWARD`]: Onward
    /// to Adoulin's passage from Lower Jeuno).
    Waypoint,
    /// Dynamis's passages (`crate::dynamis`; index: `dynamis::ENTRIES` +
    /// the entry NPC's row, `dynamis::EJECTS` + the area's way-out row).
    Dynamis,
    /// Limbus's passages between Al'Taieu and Apollyon (`crate::limbus`;
    /// index: the passage's row of `limbus::passages`).
    Limbus,
    /// The ways into and out of the level-99 areas (`crate::level99_areas`;
    /// index: the way's row of `level99_areas::ways`, then the mission
    /// points of `level99_areas::points`). Their sites are markers, not
    /// warp sites: each plays its own event or goes at once.
    Level99,
    /// Assault's ways into and out of its instance areas (`crate::assault`;
    /// index: `assault::way`). Their sites are markers: the Runic Seal and
    /// the Rune of Release go at once, and the clock sends a failed mission
    /// out.
    Assault,
    /// Where a worn ring or a scroll carries its user (`crate::item_uses`;
    /// index: the item's place in `item_uses::places`). No site.
    Item,
}

/// re816: Onward to Adoulin's passage key index (Lower Jeuno's Waypoint to
/// Ceizak Battlegrounds; taken by the mission, never offered on a menu).
pub const ONWARD: u8 = 200;

/// re803: the index blocks of [`Network::Abyssea`].
pub const ABYSSEA_MAWS: u8 = 0;
pub const ABYSSEA_CONFLUXES: u8 = 32;
pub const ABYSSEA_EJECTS: u8 = 112;
pub const ABYSSEA_WARDS: u8 = 128;

/// One destination: a network and its index (Home Point menu index 0-121,
/// Survival Guide menu index 0-97, conquest region 0-18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub network: Network,
    pub index: u8,
}

/// A point in an area (engine world frame) and a facing (radians,
/// `atan2(dx, dz)` as the viewer's NPC transform reads it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub zone: u16,
    pub position: Vec3,
    pub heading: f32,
}

/// The nation of an outpost overseer or teleporter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nation {
    SanDoria,
    Bastok,
    Windurst,
}
impl Nation {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "SANDORIA" => Self::SanDoria,
            "BASTOK" => Self::Bastok,
            "WINDURST" => Self::Windurst,
            _ => return None,
        })
    }
    pub fn of(campaign: Option<crate::campaign::Campaign>) -> Self {
        match campaign {
            Some(crate::campaign::Campaign::Bastok) => Self::Bastok,
            Some(crate::campaign::Campaign::Windurst) => Self::Windurst,
            _ => Self::SanDoria,
        }
    }
}

/// What a site is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A Home Point crystal (its menu index).
    HomePoint(u8),
    /// A Survival Guide (its menu index).
    SurvivalGuide(u8),
    /// An outpost's Conquest Overseer (its region).
    Overseer(u8, Nation),
    /// A nation's outpost teleporter.
    Teleporter(Nation),
    /// re797: a Cavernous Maw (its row of `shadowreign::maws`).
    Maw(u8),
    /// re803: an Abyssea Cavernous Maw (its row of `abyssea::maws`).
    AbysseaMaw(u8),
    /// re803: a Veridical Conflux (its row of `abyssea::confluxes`).
    Conflux(u8),
    /// re803: an Abyssea service NPC (its row of `abyssea::services`).
    AbysseaService(u8),
    /// re816: a Waypoint of Adoulin or its frontier (its unlock slot).
    Waypoint(u8),
    /// re839: a coalition's Task Delegator, its assignment desk
    /// (`coalition::Coalition` as u8; ENGINE-AUTHORED assignments).
    Coalition(u8),
    /// A Field Manual or Grounds Tome: its zone's training regimes
    /// (`regimes`).
    Regime,
    /// A nation's gate or embassy guard (`field_drops::guards`; 0 San
    /// d'Oria, 1 Bastok, 2 Windurst): Signet and the conquest stock
    /// (`conquest`).
    Guard(u8),
    /// A Records of Eminence person who sells for sparks (`roe::SELLERS`).
    Eminence,
    /// A Dynamis entry NPC, Trail Markings or Hieroglyphics (its row of
    /// `dynamis::entries`).
    DynamisEntry(u8),
    /// A Dynamis area's Somnial Threshold (its row of `dynamis::ejects`).
    DynamisThreshold(u8),
    /// A goblin that sells the Prismatic Hourglass (its row of
    /// `dynamis::vendors`).
    DynamisVendor(u8),
    /// A Limbus passage: Al'Taieu's Swirling Vortexes into Apollyon and
    /// Apollyon's Radiant Aureoles back (its row of `limbus::passages`).
    LimbusPassage(u8),
    /// Sagheera (Port Jeuno), who sells the Cosmo-Cleanse (`limbus`).
    LimbusVendor,
    /// A Limbus sector's entry vortex (its row of
    /// `limbus_sectors::entries`): its menu offers the sectors.
    LimbusEntry(u8),
}

/// One site: an owned zone entity the authority adds to its zone's areas.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub role: Role,
    /// Owned entity id `0x01000000 | zone << 12 | index`.
    pub id: u32,
    pub name: &'static str,
    pub at: Point,
}

/// One destination of a network.
#[derive(Clone, Debug, PartialEq)]
pub struct Destination {
    pub key: Key,
    /// The menu label ("Southern San d'Oria #1", "West Ronfaure").
    pub label: String,
    pub arrival: Point,
    /// Home Point group (nonzero: free among its members).
    pub group: u8,
    /// Gil (Home Point: the fee multiplier; outposts: the allied fee).
    pub fee: u32,
    /// Minimum main level (outposts).
    pub level: u8,
}

struct Tables {
    sites: Vec<Site>,
    destinations: Vec<Destination>,
}

/// LandSandBoat server frame to engine world frame.
pub fn server_point(zone: u16, x: f32, y: f32, z: f32, rot: u8) -> Point {
    Point {
        zone,
        position: Vec3::new(x, -y, z),
        heading: server_heading(rot),
    }
}

/// The engine heading of a server facing: `rot` 0 faces +x and the angle
/// turns toward -z (`theta = -rot * pi / 128`).
pub fn server_heading(rot: u8) -> f32 {
    let theta = -(f32::from(rot)) * std::f32::consts::PI / 128.;
    theta.cos().atan2(theta.sin())
}

fn rows(source: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    source
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
}

fn num<T: std::str::FromStr>(s: &str, what: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("warp network {what}: {s:?}"))
}

fn float(s: &str, what: &str) -> Result<f32, String> {
    num::<f32>(s, what).and_then(|v| {
        v.is_finite()
            .then_some(v)
            .ok_or(format!("warp network {what}"))
    })
}

fn entity(zone: u16, index: &str) -> Result<u32, String> {
    let index = u32::from_str_radix(index, 16).map_err(|_| format!("entity index {index}"))?;
    if index == 0 || index > 0xfff {
        return Err(format!("entity index {index}"));
    }
    Ok(0x0100_0000 | u32::from(zone) << 12 | index)
}

fn point(zone: u16, f: &[&str]) -> Result<Point, String> {
    Ok(server_point(
        zone,
        float(f[0], "x")?,
        float(f[1], "y")?,
        float(f[2], "z")?,
        num(f[3], "rot")?,
    ))
}

/// One engine-authored correction row.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    /// `hp`, `guide`, `outpost`, `overseer` or `teleporter`.
    pub kind: &'static str,
    /// Menu index, region, or (overseer, teleporter) the owned entity index.
    pub key: &'static str,
    /// `site` (stand the site here), `arrival` (arrive here), `entity` (the
    /// owned entity index in this client) or `skip` (leave the row out).
    pub what: &'static str,
    pub values: Vec<&'static str>,
    pub note: &'static str,
}

pub fn corrections() -> Result<Vec<Correction>, String> {
    rows(CORRECTIONS_SOURCE)
        .map(|f| {
            let [kind, key, what, rest @ ..] = &f[..] else {
                return Err(format!("warp-network row: {f:?}"));
            };
            let (values, note) = match what {
                &"site" | &"arrival" if rest.len() == 5 => (rest[..4].to_vec(), rest[4]),
                &"entity" if rest.len() == 2 => (rest[..1].to_vec(), rest[1]),
                &"skip" if rest.len() == 1 => (Vec::new(), rest[0]),
                _ => return Err(format!("warp-network row: {f:?}")),
            };
            if note.is_empty() {
                return Err(format!("warp-network row without a note: {f:?}"));
            }
            Ok(Correction {
                kind,
                key,
                what,
                values,
                note,
            })
        })
        .collect()
}

fn corrected(
    corrections: &[Correction],
    kind: &str,
    key: &str,
    what: &str,
) -> Option<&'static [&'static str]> {
    corrections
        .iter()
        .find(|c| c.kind == kind && c.key == key && c.what == what)
        .map(|c| -> &'static [&'static str] { Box::leak(c.values.clone().into_boxed_slice()) })
}

/// An engine-frame point from a correction (x, y, z engine frame; heading
/// in degrees).
fn engine_point(zone: u16, v: &[&str]) -> Result<Point, String> {
    Ok(Point {
        zone,
        position: Vec3::new(float(v[0], "x")?, float(v[1], "y")?, float(v[2], "z")?),
        heading: float(v[3], "heading")?.to_radians(),
    })
}

/// Owned area names (`content/npc/area-names.tsv`).
pub const AREA_NAMES_SOURCE: &str = include_str!("../content/npc/area-names.tsv");

/// The owned name of an area ordinal, when the table carries it.
pub fn area_name(zone: u16) -> Option<&'static str> {
    rows(AREA_NAMES_SOURCE).find_map(|f| match f[..] {
        [z, name] if z.parse() == Ok(zone) => Some(name),
        _ => None,
    })
}

pub fn zone_label(zone: u16) -> String {
    area_name(zone)
        .or_else(|| crate::campaign::town_name(zone))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Area {zone}"))
}

fn build() -> Result<Tables, String> {
    let fix = corrections()?;
    let mut sites = Vec::new();
    let mut destinations = Vec::new();
    for f in rows(HOME_POINTS_SOURCE) {
        let [hp, zone, index, name, x, y, z, rot, dx, dy, dz, drot, group, fee, _event, _model, _content] =
            f[..]
        else {
            return Err(format!("homepoints row: {f:?}"));
        };
        // A nameless row is a hidden helper entity sharing the crystal's
        // index (Bhaflau Thickets' 0x1c0), not a Home Point.
        if name.is_empty()
            || fix
                .iter()
                .any(|c| c.kind == "hp" && c.key == hp && c.what == "skip")
        {
            continue;
        }
        let i: u8 = num(hp, "hp")?;
        let zone: u16 = num(zone, "zone")?;
        let index = corrected(&fix, "hp", hp, "entity").map_or(index, |v| v[0]);
        let at = match corrected(&fix, "hp", hp, "site") {
            Some(v) => engine_point(zone, v)?,
            None => point(zone, &[x, y, z, rot])?,
        };
        let arrival = match corrected(&fix, "hp", hp, "arrival") {
            Some(v) => engine_point(zone, v)?,
            None => point(zone, &[dx, dy, dz, drot])?,
        };
        sites.push(Site {
            role: Role::HomePoint(i),
            id: entity(zone, index)?,
            name,
            at,
        });
        destinations.push(Destination {
            key: Key {
                network: Network::HomePoint,
                index: i,
            },
            label: format!(
                "{} {}",
                zone_label(zone),
                name.trim_start_matches("Home Point ")
            ),
            arrival,
            group: num(group, "group")?,
            fee: num(fee, "fee")?,
            level: 0,
        });
    }
    for f in rows(GUIDES_SOURCE) {
        let [guide, zone, index, name, x, y, z, rot, dx, dy, dz, drot, _group, _gi, _model] = f[..]
        else {
            return Err(format!("survival-guides row: {f:?}"));
        };
        if fix
            .iter()
            .any(|c| c.kind == "guide" && c.key == guide && c.what == "skip")
        {
            continue;
        }
        let i: u8 = num(guide, "guide")?;
        let zone: u16 = num(zone, "zone")?;
        let index = corrected(&fix, "guide", guide, "entity").map_or(index, |v| v[0]);
        let at = match corrected(&fix, "guide", guide, "site") {
            Some(v) => engine_point(zone, v)?,
            None => point(zone, &[x, y, z, rot])?,
        };
        let arrival = match corrected(&fix, "guide", guide, "arrival") {
            Some(v) => engine_point(zone, v)?,
            None => point(zone, &[dx, dy, dz, drot])?,
        };
        sites.push(Site {
            role: Role::SurvivalGuide(i),
            id: entity(zone, index)?,
            name,
            at,
        });
        destinations.push(Destination {
            key: Key {
                network: Network::SurvivalGuide,
                index: i,
            },
            label: zone_label(zone),
            arrival,
            group: 0,
            fee: GUIDE_FEE,
            level: 0,
        });
    }
    for f in rows(OUTPOSTS_SOURCE) {
        let [region, _name, zone, level, fee, dx, dy, dz, drot, dzone] = f[..] else {
            return Err(format!("outposts row: {f:?}"));
        };
        if fix
            .iter()
            .any(|c| c.kind == "outpost" && c.key == region && c.what == "skip")
        {
            continue;
        }
        let zone: u16 = num(zone, "zone")?;
        if num::<u16>(dzone, "dest zone")? != zone {
            return Err(format!("outpost {region} arrives outside its zone"));
        }
        let arrival = match corrected(&fix, "outpost", region, "arrival") {
            Some(v) => engine_point(zone, v)?,
            None => point(zone, &[dx, dy, dz, drot])?,
        };
        destinations.push(Destination {
            key: Key {
                network: Network::Outpost,
                index: num(region, "region")?,
            },
            label: zone_label(zone),
            arrival,
            group: 0,
            fee: num(fee, "fee")?,
            level: num(level, "level")?,
        });
    }
    for f in rows(OVERSEERS_SOURCE) {
        let [region, zone, index, name, nation, x, y, z, rot] = f[..] else {
            return Err(format!("outpost-overseers row: {f:?}"));
        };
        let zone_n: u16 = num(zone, "zone")?;
        let key = format!("{zone}:{index}");
        if fix
            .iter()
            .any(|c| c.kind == "overseer" && c.key == key && c.what == "skip")
        {
            continue;
        }
        let owned = corrected(&fix, "overseer", &key, "entity").map_or(index, |v| v[0]);
        let nation = Nation::parse(nation).ok_or("overseer nation")?;
        let at = match corrected(&fix, "overseer", &key, "site") {
            Some(v) => engine_point(zone_n, v)?,
            None => overseer_offset(point(zone_n, &[x, y, z, rot])?, nation),
        };
        sites.push(Site {
            role: Role::Overseer(num(region, "region")?, nation),
            id: entity(zone_n, owned)?,
            name,
            at,
        });
    }
    for f in rows(TELEPORTERS_SOURCE) {
        let [zone, index, name, nation, _event, x, y, z, rot] = f[..] else {
            return Err(format!("outpost-teleporters row: {f:?}"));
        };
        let zone_n: u16 = num(zone, "zone")?;
        let key = format!("{zone}:{index}");
        let owned = corrected(&fix, "teleporter", &key, "entity").map_or(index, |v| v[0]);
        let at = match corrected(&fix, "teleporter", &key, "site") {
            Some(v) => engine_point(zone_n, v)?,
            None => point(zone_n, &[x, y, z, rot])?,
        };
        sites.push(Site {
            role: Role::Teleporter(Nation::parse(nation).ok_or("teleporter nation")?),
            id: entity(zone_n, owned)?,
            name,
            at,
        });
    }
    // re797: the Cavernous Maws, each with the passage to its twin.
    for (i, m) in crate::shadowreign::maws().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "maw table")?;
        sites.push(Site {
            role: Role::Maw(i),
            id: m.id,
            name: crate::shadowreign::NAME,
            at: Point {
                zone: m.zone,
                position: m.position,
                heading: m.heading,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Maw,
                index: i,
            },
            label: zone_label(m.destination.zone),
            arrival: m.destination,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // re803: Abyssea's maws, confluxes and service NPCs, and its passages.
    for (i, m) in crate::abyssea::maws().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "abyssea maw table")?;
        sites.push(Site {
            role: Role::AbysseaMaw(i),
            id: m.id,
            name: crate::shadowreign::NAME,
            at: Point {
                zone: m.zone,
                position: m.position,
                heading: m.heading,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Abyssea,
                index: ABYSSEA_MAWS + i,
            },
            label: zone_label(m.destination.zone),
            arrival: m.destination,
            group: 0,
            fee: 0,
            level: if m.side == crate::abyssea::Side::Entrance {
                crate::abyssea::LEVEL
            } else {
                0
            },
        });
    }
    for (i, c) in crate::abyssea::confluxes().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "abyssea conflux table")?;
        sites.push(Site {
            role: Role::Conflux(i),
            id: c.id,
            name: c.name(),
            at: c.at,
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Abyssea,
                index: ABYSSEA_CONFLUXES + i,
            },
            label: format!("Conflux #{:02}", c.n),
            arrival: c.at,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    for (i, s) in crate::abyssea::services().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "abyssea service table")?;
        sites.push(Site {
            role: Role::AbysseaService(i),
            id: s.id,
            name: s.name,
            at: Point {
                zone: s.zone,
                position: s.position,
                heading: s.heading,
            },
        });
    }
    for (i, zone) in crate::abyssea::areas().into_iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "abyssea area table")?;
        if let Some(p) = crate::abyssea::eject(zone) {
            destinations.push(Destination {
                key: Key {
                    network: Network::Abyssea,
                    index: ABYSSEA_EJECTS + i,
                },
                label: zone_label(p.zone),
                arrival: p,
                group: 0,
                fee: 0,
                level: 0,
            });
        }
        if let Some(w) = crate::abyssea::ward(zone) {
            destinations.push(Destination {
                key: Key {
                    network: Network::Abyssea,
                    index: ABYSSEA_WARDS + i,
                },
                label: "Searing Ward".into(),
                arrival: w.tether,
                group: 0,
                fee: 0,
                level: 0,
            });
        }
    }
    // re816: the Waypoints of Adoulin and its frontier, and Onward to
    // Adoulin's passage.
    for w in crate::soa::waypoints() {
        // re817: an engine-authored arrival where LandSandBoat's does not
        // stand on the owned collision (its position; the facing kept).
        let mut arrival = w.arrival;
        if let Some(v) = corrected(&fix, "waypoint", &w.unlock.to_string(), "arrival") {
            arrival.position = Vec3::new(float(v[0], "x")?, float(v[1], "y")?, float(v[2], "z")?);
        }
        sites.push(Site {
            role: Role::Waypoint(w.unlock),
            id: w.id,
            name: "Waypoint",
            at: Point {
                zone: w.zone,
                position: w.at,
                heading: w.arrival.heading,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Waypoint,
                index: w.unlock,
            },
            label: format!("{}: {}", zone_label(w.zone), w.label),
            arrival,
            group: w.group,
            fee: 0,
            level: 0,
        });
    }
    // re839: the gate passages (instance doors) and the Enigmatic Devices.
    for p in crate::gate_passages::passages() {
        destinations.push(Destination {
            key: Key {
                network: Network::Waypoint,
                index: p.index,
            },
            label: zone_label(p.arrival.zone),
            arrival: p.arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    for (slot, zone, (at, rot)) in [
        (
            crate::gate_passages::CIRDAS_SLOT,
            crate::gate_passages::CIRDAS_CAVERNS,
            crate::gate_passages::CIRDAS_DEVICE,
        ),
        (
            crate::gate_passages::YORCIA_SLOT,
            crate::gate_passages::YORCIA_WEALD,
            crate::gate_passages::YORCIA_DEVICE,
        ),
    ] {
        destinations.push(Destination {
            key: Key {
                network: Network::Waypoint,
                index: slot,
            },
            label: format!("Enigmatic Device: {}", zone_label(zone)),
            arrival: server_point(zone, at[0], at[1], at[2], rot),
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // re839: the coalitions' Task Delegators (their LandSandBoat rows).
    for c in crate::coalition::Coalition::ALL {
        let r = crate::lsb_npcs::row(c.delegator()).ok_or("coalition delegator row")?;
        sites.push(Site {
            role: Role::Coalition(c as u8),
            id: r.id,
            name: r.name,
            at: Point {
                zone: r.zone,
                position: r.position,
                heading: r.heading,
            },
        });
    }
    // The nations' gate and embassy guards (`field_drops::guards`, their
    // LandSandBoat rows): Signet and the conquest stock.
    for g in crate::field_drops::guards() {
        let r = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.lsb_id == g.id)
            .ok_or("conquest guard row")?;
        sites.push(Site {
            role: Role::Guard(g.nation),
            id: r.id,
            name: r.name,
            at: Point {
                zone: r.zone,
                position: r.position,
                heading: r.heading,
            },
        });
    }
    // The people who sell for sparks (`roe`, their LandSandBoat rows).
    for (zone, name) in crate::roe::SELLERS {
        let r = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == zone && r.name == name)
            .ok_or("sparks seller row")?;
        sites.push(Site {
            role: Role::Eminence,
            id: r.id,
            name: r.name,
            at: Point {
                zone: r.zone,
                position: r.position,
                heading: r.heading,
            },
        });
    }
    // The Field Manuals and Grounds Tomes (`regimes`, LandSandBoat's rows).
    for b in crate::regimes::books() {
        sites.push(Site {
            role: Role::Regime,
            id: b.id,
            name: b.kind.book(),
            at: server_point(b.zone, b.at[0], b.at[1], b.at[2], b.rot),
        });
    }
    // The chocobo stables' exits: a city renter sends the rider out to the
    // field beside the city (`crate::chocobo`, LandSandBoat's positions).
    for (index, arrival) in crate::chocobo::exits() {
        destinations.push(Destination {
            key: Key {
                network: Network::Waypoint,
                index,
            },
            label: zone_label(arrival.zone),
            arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // Dynamis: the entry NPCs and their passages, the Somnial Thresholds
    // and the ways out, the goblins of the hourglass (`crate::dynamis`).
    for (i, e) in crate::dynamis::entries().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "dynamis entry table")?;
        sites.push(Site {
            role: Role::DynamisEntry(i),
            id: e.id,
            name: e.name(),
            at: Point {
                zone: e.zone,
                position: e.position,
                heading: e.heading,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Dynamis,
                index: crate::dynamis::ENTRIES + i,
            },
            label: zone_label(e.dynamis),
            arrival: e.arrival,
            group: 0,
            fee: 0,
            level: crate::dynamis::LEVEL,
        });
    }
    for (i, e) in crate::dynamis::ejects().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "dynamis eject table")?;
        sites.push(Site {
            role: Role::DynamisThreshold(i),
            id: e.id,
            name: "Somnial Threshold",
            at: Point {
                zone: e.dynamis,
                position: e.position,
                heading: 0.,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Dynamis,
                index: crate::dynamis::EJECTS + i,
            },
            label: zone_label(e.arrival.zone),
            arrival: e.arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    for (i, v) in crate::dynamis::vendors().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "dynamis vendor table")?;
        sites.push(Site {
            role: Role::DynamisVendor(i),
            id: v.id,
            name: v.name,
            at: Point {
                zone: v.zone,
                position: v.position,
                heading: v.heading,
            },
        });
    }
    // Limbus: Al'Taieu's Swirling Vortexes and Apollyon's Radiant Aureoles
    // (`crate::limbus`).
    for (i, p) in crate::limbus::passages().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "limbus passage table")?;
        sites.push(Site {
            role: Role::LimbusPassage(i),
            id: p.id,
            name: p.name,
            at: Point {
                zone: p.zone,
                position: p.position,
                heading: p.heading,
            },
        });
        destinations.push(Destination {
            key: Key {
                network: Network::Limbus,
                index: i,
            },
            label: zone_label(p.arrival.zone),
            arrival: p.arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // Sagheera, who sells the Cosmo-Cleanse (`crate::limbus`).
    if let Some((id, name, at)) = crate::limbus::vendor() {
        sites.push(Site {
            role: Role::LimbusVendor,
            id,
            name,
            at,
        });
    }
    // Limbus's sectors' entry vortexes (`crate::limbus_sectors`).
    for (i, e) in crate::limbus_sectors::entries().iter().enumerate() {
        let i = u8::try_from(i).map_err(|_| "limbus entry table")?;
        sites.push(Site {
            role: Role::LimbusEntry(i),
            id: e.id,
            name: e.name.as_str(),
            at: server_point(e.zone, e.at[0], e.at[1], e.at[2], e.rot),
        });
    }
    // The level-99 areas' ways and mission points (`crate::level99_areas`).
    let level99 = crate::level99_areas::ways()
        .iter()
        .map(|w| w.arrival)
        .chain(crate::level99_areas::points().iter().map(|(_, p)| *p))
        // Then the residents' own ways out (`crate::event_exits`).
        .chain(crate::event_exits::table().iter().map(|e| e.arrival));
    for (i, arrival) in level99.enumerate() {
        let i = u8::try_from(i).map_err(|_| "level99 table")?;
        destinations.push(Destination {
            key: Key {
                network: Network::Level99,
                index: i,
            },
            label: zone_label(arrival.zone),
            arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // Assault's ways in and out (`crate::assault`).
    for (i, arrival) in crate::assault::arrivals().enumerate() {
        let i = u8::try_from(i).map_err(|_| "assault table")?;
        destinations.push(Destination {
            key: Key {
                network: Network::Assault,
                index: i,
            },
            label: zone_label(arrival.zone),
            arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // Nyzul Isle Investigation's way in and out (`crate::nyzul`).
    for (index, arrival) in crate::nyzul::arrivals() {
        destinations.push(Destination {
            key: Key {
                network: Network::Assault,
                index,
            },
            label: zone_label(arrival.zone),
            arrival,
            group: 0,
            fee: 0,
            level: 0,
        });
    }
    // Where the teleport rings and scrolls go (`crate::item_uses`).
    for (index, _, arrival) in crate::item_uses::places() {
        if carried(arrival.zone) {
            destinations.push(Destination {
                key: Key {
                    network: Network::Item,
                    index,
                },
                label: zone_label(arrival.zone),
                arrival,
                group: 0,
                fee: 0,
                level: 0,
            });
        }
    }
    destinations.push(Destination {
        key: Key {
            network: Network::Waypoint,
            index: ONWARD,
        },
        label: zone_label(crate::soa::CEIZAK_BATTLEGROUNDS),
        arrival: crate::soa::onward_arrival(),
        group: 0,
        fee: 0,
        level: 0,
    });
    for (i, s) in sites.iter().enumerate() {
        if sites[..i].iter().any(|t| t.id == s.id && t.role == s.role) {
            return Err(format!("duplicate warp site {}", s.name));
        }
    }
    for (i, d) in destinations.iter().enumerate() {
        if let Some(e) = destinations[..i].iter().find(|e| e.key == d.key) {
            return Err(format!(
                "duplicate warp destination {:?}: {} and {}",
                d.key, e.label, d.label
            ));
        }
    }
    Ok(Tables {
        sites,
        destinations,
    })
}

/// re803: the Veridical Confluxes' names (owned entity names), by number
/// (re810: #00 first).
pub const CONFLUX_NAMES: [&str; 9] = [
    "Veridical Conflux #00",
    "Veridical Conflux #01",
    "Veridical Conflux #02",
    "Veridical Conflux #03",
    "Veridical Conflux #04",
    "Veridical Conflux #05",
    "Veridical Conflux #06",
    "Veridical Conflux #07",
    "Veridical Conflux #08",
];

/// re803: the Abyssea passage key of row `index` of block `base`, when the
/// tables hold it.
pub fn abyssea_key(base: u8, index: usize) -> Option<Key> {
    let index = base.checked_add(u8::try_from(index).ok()?)?;
    let key = Key {
        network: Network::Abyssea,
        index,
    };
    destination(key).map(|_| key)
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("re751 warp network tables"))
}

/// Every site, in table order.
pub fn sites() -> &'static [Site] {
    &tables().sites
}

/// Every destination, in table order.
pub fn destinations() -> &'static [Destination] {
    &tables().destinations
}

pub fn destination(key: Key) -> Option<&'static Destination> {
    destinations().iter().find(|d| d.key == key)
}

/// Whether the engine carries this area (a verified landscape).
pub fn carried(zone: u16) -> bool {
    crate::landscapes::VERIFIED.iter().any(|l| l.area == zone)
}

/// The scene the engine loads for an area.
pub fn scene(zone: u16) -> Option<u64> {
    crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .map(|l| l.scene)
}

/// The sites the authority adds to an area of `zone`: every Home Point,
/// Survival Guide, outpost overseer and teleporter there.
pub fn area_sites(zone: u16) -> impl Iterator<Item = &'static Site> {
    sites().iter().filter(move |s| s.at.zone == zone)
}

/// ENGINE-AUTHORED: an outpost's three overseers share one server spot
/// (retail shows only the owning nation's). With every region allied the
/// engine shows all three, the Bastok and Windurst overseers 1.2 m to either
/// side of the San d'Oria one (across its facing).
fn overseer_offset(at: Point, nation: Nation) -> Point {
    let side = match nation {
        Nation::SanDoria => 0.,
        Nation::Bastok => 1.2,
        Nation::Windurst => -1.2,
    };
    let across = Vec3::new(at.heading.cos(), 0., -at.heading.sin());
    Point {
        position: at.position + across * side,
        ..at
    }
}

/// The site with this entity id in `zone`.
pub fn site_for(zone: u16, id: u32) -> Option<&'static Site> {
    sites().iter().find(|s| s.at.zone == zone && s.id == id)
}

/// Whether actor `id` of area `zone` is a site any nation's character may
/// meet (the session-actor registry's question).
pub fn is_site(zone: u16, id: u32) -> bool {
    site_for(zone, id).is_some()
}

/// Ground under a point, within `rise` of it, on walkable floor.
fn floor(collision: &crate::collision::CollisionWorld, p: Vec3, rise: f32) -> Option<Vec3> {
    let g = collision.ground(Vec2::new(p.x, p.z), p.y + rise)?;
    ((g.height - p.y).abs() <= rise && g.normal.y > 0.7).then(|| Vec3::new(p.x, g.height, p.z))
}

/// Where a site actor stands on this collision: its point, on the floor
/// within 1.5 m of its height.
pub fn site_floor(collision: &crate::collision::CollisionWorld, at: Point) -> Option<Vec3> {
    floor(collision, at.position, 1.5)
}

/// Whether a body stands at these feet: floor within 0.3 m, room for the
/// body (0.3 m) and head room to 1.6 m.
pub fn stands(collision: &crate::collision::CollisionWorld, p: Vec3) -> bool {
    floor(collision, p, 0.3).is_some()
        && collision.can_stand(p, 0.3)
        && collision
            .segment_hit(p + Vec3::Y * 0.4, p + Vec3::Y * 1.6)
            .is_none()
}

/// Where a warp to `at` puts the character on this collision: the point on
/// its floor (within 1.5 m of its height) when a body stands there, else the
/// first standable point on a ring of 0.5-2 m around it in sight of it.
/// `None` when nothing near it stands: the warp is refused, never made to an
/// unchecked spot.
pub fn arrival(collision: &crate::collision::CollisionWorld, at: Point) -> Option<Vec3> {
    arrival_clear_of(collision, at, None)
}

/// ENGINE-AUTHORED: the server's Home Point and Survival Guide arrivals sit
/// on (or within a step of) the crystal or book itself. The engine puts the
/// character beside it instead: no closer than this to the site's spot.
pub const SITE_CLEARANCE: f32 = 1.4;

fn arrival_clear_of(
    collision: &crate::collision::CollisionWorld,
    at: Point,
    site: Option<Vec3>,
) -> Option<Vec3> {
    let clear =
        |q: Vec3| site.is_none_or(|s| Vec2::new(q.x - s.x, q.z - s.z).length() >= SITE_CLEARANCE);
    let centre = floor(collision, at.position, 1.5)?;
    if stands(collision, centre) && clear(centre) {
        return Some(centre);
    }
    // Rings around the point, starting in front of it (its facing).
    let front = std::f32::consts::FRAC_PI_2 - at.heading;
    for radius in [0.5f32, 1., 1.5, 2., 2.5] {
        for k in 0..8 {
            let a = front + std::f32::consts::TAU * k as f32 / 8.;
            let q = centre + Vec3::new(a.cos(), 0., a.sin()) * radius;
            let Some(q) = floor(collision, q, 0.5) else {
                continue;
            };
            if stands(collision, q)
                && clear(q)
                && collision
                    .segment_hit(centre + Vec3::Y, q + Vec3::Y)
                    .is_none()
            {
                return Some(q);
            }
        }
    }
    None
}

/// The site a Home Point or Survival Guide destination belongs to.
pub fn destination_site(key: Key) -> Option<&'static Site> {
    sites().iter().find(|s| {
        matches!(
            (s.role, key.network),
            (Role::HomePoint(i), Network::HomePoint) | (Role::SurvivalGuide(i), Network::SurvivalGuide)
                if i == key.index
        ) || matches!(
            // re803: a conflux warp arrives beside the conflux.
            (s.role, key.network),
            (Role::Conflux(i), Network::Abyssea) if ABYSSEA_CONFLUXES.checked_add(i) == Some(key.index)
        ) || matches!(
            // re816: a Waypoint warp arrives beside the Waypoint.
            (s.role, key.network),
            (Role::Waypoint(i), Network::Waypoint) if i == key.index
        )
    })
}

/// Where a warp to `d` puts the character on its area's collision: its
/// arrival (`arrival`), kept `SITE_CLEARANCE` clear of its own crystal or
/// book.
pub fn warp_arrival(collision: &crate::collision::CollisionWorld, d: &Destination) -> Option<Vec3> {
    let site = destination_site(d.key)
        .filter(|s| s.at.zone == d.arrival.zone)
        .map(|s| s.at.position);
    arrival_clear_of(collision, d.arrival, site)
}

/// TEL1: the character's registrations and set home point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    home_points: u128,
    guides: u128,
    outposts: u32,
    home: Option<u8>,
}

pub const RECORD_SIZE: usize = 48;
const MAGIC: &[u8; 4] = b"TEL1";
const NO_HOME: u16 = u16::MAX;

impl Book {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn registered(self, key: Key) -> bool {
        let bit = |v: u128| key.index < 128 && v & (1u128 << key.index) != 0;
        match key.network {
            Network::HomePoint => bit(self.home_points),
            Network::SurvivalGuide => bit(self.guides),
            Network::Outpost => key.index < 32 && self.outposts & (1 << key.index) != 0,
            // The maws register in WTG1 (`crate::wotg`), never here; re803:
            // Abyssea's confluxes in AYS1 (`crate::abyssea`).
            Network::Maw
            | Network::Abyssea
            | Network::Waypoint
            | Network::Dynamis
            | Network::Limbus
            | Network::Level99
            | Network::Assault
            | Network::Item => false,
        }
    }
    /// Register a destination; `true` when it was new. Only a destination of
    /// the tables registers.
    pub fn register(&mut self, key: Key) -> bool {
        if destination(key).is_none() || self.registered(key) {
            return false;
        }
        match key.network {
            Network::HomePoint => self.home_points |= 1u128 << key.index,
            Network::SurvivalGuide => self.guides |= 1u128 << key.index,
            Network::Outpost => self.outposts |= 1 << key.index,
            Network::Maw
            | Network::Abyssea
            | Network::Waypoint
            | Network::Dynamis
            | Network::Limbus
            | Network::Level99
            | Network::Assault
            | Network::Item => return false,
        }
        true
    }
    /// The set home point (a registered Home Point's menu index).
    pub fn home(self) -> Option<u8> {
        self.home
    }
    /// Set the home point at a registered Home Point.
    pub fn set_home(&mut self, hp: u8) -> bool {
        let key = Key {
            network: Network::HomePoint,
            index: hp,
        };
        if !self.registered(key) {
            return false;
        }
        self.home = Some(hp);
        true
    }
    pub fn count(self, network: Network) -> u32 {
        match network {
            Network::HomePoint => self.home_points.count_ones(),
            Network::SurvivalGuide => self.guides.count_ones(),
            Network::Outpost => self.outposts.count_ones(),
            Network::Maw
            | Network::Abyssea
            | Network::Waypoint
            | Network::Dynamis
            | Network::Limbus
            | Network::Level99
            | Network::Assault
            | Network::Item => 0,
        }
    }
    /// Registrations only grow: a later record holds every earlier one.
    pub fn retains_history(self, previous: Self) -> bool {
        self.home_points & previous.home_points == previous.home_points
            && self.guides & previous.guides == previous.guides
            && self.outposts & previous.outposts == previous.outposts
    }
    pub fn validate(self) -> Result<(), String> {
        let keys = |network, bits: u128| {
            (0..128u8)
                .filter(move |i| bits & (1u128 << i) != 0)
                .map(move |index| Key { network, index })
        };
        let unknown = keys(Network::HomePoint, self.home_points)
            .chain(keys(Network::SurvivalGuide, self.guides))
            .chain(keys(Network::Outpost, u128::from(self.outposts)))
            .any(|k| destination(k).is_none());
        if unknown {
            return Err("Teleport record registers an unknown destination".into());
        }
        if let Some(hp) = self.home {
            if !self.registered(Key {
                network: Network::HomePoint,
                index: hp,
            }) {
                return Err("Teleport record sets an unregistered home point".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8..24].copy_from_slice(&self.home_points.to_le_bytes());
            out[24..40].copy_from_slice(&self.guides.to_le_bytes());
            out[40..44].copy_from_slice(&self.outposts.to_le_bytes());
            out[44..46].copy_from_slice(&self.home.map_or(NO_HOME, u16::from).to_le_bytes());
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong teleport record extent".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &bytes[..4] != MAGIC || bytes[4..8] != 1u32.to_le_bytes() || bytes[46..48] != [0, 0] {
            return Err("Invalid teleport record".into());
        }
        let home = match u16::from_le_bytes([bytes[44], bytes[45]]) {
            NO_HOME => None,
            hp if hp < 128 => Some(hp as u8),
            _ => return Err("Invalid teleport record home point".into()),
        };
        let book = Self {
            home_points: u128::from_le_bytes(bytes[8..24].try_into().unwrap()),
            guides: u128::from_le_bytes(bytes[24..40].try_into().unwrap()),
            outposts: u32::from_le_bytes(bytes[40..44].try_into().unwrap()),
            home,
        };
        book.validate()?;
        if !book.used() {
            return Err("Noncanonical empty teleport record".into());
        }
        Ok(book)
    }
}

/// What a menu row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Set the home point at this Home Point.
    SetHome,
    /// Warp to a registered destination.
    Go(Key),
    /// re803: an Abyssea service row (`abyssea_actions`): 0 takes the
    /// stored visitant time, 1-3 spend that many Traverser Stones, 0x10
    /// activates the conflux whose dialogue is open.
    Abyssea(u8),
    /// re817: trade every crystal and cluster carried to a Waypoint for
    /// kinetic units (`soa`).
    Kinetic,
    /// re839: a coalition desk row (`coalition`: an assignment id
    /// undertakes it, `coalition::REPORT` reports, `coalition::CANCEL`
    /// cancels).
    Coalition(u8),
    /// A Field Manual or Grounds Tome row (`regimes`): a page number takes
    /// that page's regime, `regimes::CANCEL` ends the active one.
    Regime(u8),
    /// A conquest row (`conquest`): below `conquest::WARP`, a conquest
    /// guard's stock row; `conquest::WARP` + region, an outpost teleporter's
    /// warp paid in conquest points.
    Conquest(u8),
    /// A Sparks shop row (`roe::is_row`).
    Eminence(u8),
    /// A Dynamis row (`dynamis_actions`): `dynamis::BUY_HOURGLASS` buys the
    /// Prismatic Hourglass from a goblin.
    Dynamis(u8),
    /// A Limbus row (`limbus_actions`): `limbus::BUY_COSMO_CLEANSE` buys the
    /// Cosmo-Cleanse from Sagheera.
    Limbus(u8),
    /// A side system's row by its place in the open dialogue's list
    /// (`side_systems`, `authority::side_actions`).
    Side(u8),
}

/// One menu row.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub choice: Choice,
    pub label: String,
    pub fee: u32,
    /// Why the row cannot be taken, if it cannot.
    pub blocker: Option<String>,
}

/// The menu of the site the character is talking to.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub site: u32,
    pub title: String,
    pub lines: Vec<String>,
    pub entries: Vec<Entry>,
}

/// A pending warp: session only, never saved, and lapses once the
/// character leaves the site's reach or its scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    pub key: Key,
    pub scene: u64,
    pub site: u32,
    pub home: Vec3,
    pub fee: u32,
}
impl Request {
    pub fn holds(&self, scene: u64, position: Vec3) -> bool {
        self.scene == scene && position.distance(self.home) <= REACH
    }
}

/// What the menu needs from the character.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub book: Book,
    pub gil: u32,
    /// Whether the character holds the Rhapsody in White.
    pub white: bool,
    /// Main level (outpost minimums).
    pub level: u8,
    /// The [S] gate and any other area gate, per destination area.
    pub gate: &'a dyn Fn(u16) -> Option<&'static str>,
    /// re797: whether the passage of maw row `n` is open to the character
    /// (`shadowreign::passage_open`).
    pub maw_open: &'a dyn Fn(u8) -> bool,
}

/// The fee of a warp from `site` to `key`; `white`: with the Rhapsody in
/// White ([`crate::rhapsodies::warp_fee`]).
pub fn fee(site: &Site, key: Key, white: bool) -> Option<u32> {
    let whole = whole_fee(site, key)?;
    Some(match key.network {
        Network::HomePoint | Network::SurvivalGuide if white => crate::rhapsodies::warp_fee(whole),
        _ => whole,
    })
}
fn whole_fee(site: &Site, key: Key) -> Option<u32> {
    let d = destination(key)?;
    Some(match (site.role, key.network) {
        (Role::HomePoint(origin), Network::HomePoint) => {
            let from = destination(Key {
                network: Network::HomePoint,
                index: origin,
            })?;
            if from.group != 0 && from.group == d.group {
                0
            } else {
                HOME_POINT_FEE * d.fee
            }
        }
        (Role::SurvivalGuide(_), Network::SurvivalGuide) => GUIDE_FEE,
        // Engine policy: every region is allied, so the fee is never tripled.
        (Role::Teleporter(_), Network::Outpost) => d.fee,
        // re797: a maw's passage is free.
        (Role::Maw(i), Network::Maw) if i == key.index => 0,
        // re803: so is an Abyssea maw's; a conflux warp costs cruor, not gil.
        (Role::AbysseaMaw(i), Network::Abyssea) if ABYSSEA_MAWS + i == key.index => 0,
        (Role::Conflux(_), Network::Abyssea) => 0,
        // re816: a Waypoint warp costs kinetic units, not gil.
        (Role::Waypoint(_), Network::Waypoint) => 0,
        // Dynamis's passages are free (the hourglass is the key).
        (Role::DynamisEntry(i), Network::Dynamis)
            if crate::dynamis::ENTRIES.checked_add(i) == Some(key.index) =>
        {
            0
        }
        (Role::DynamisThreshold(i), Network::Dynamis)
            if crate::dynamis::EJECTS.checked_add(i) == Some(key.index) =>
        {
            0
        }
        // Limbus's passages are free.
        (Role::LimbusPassage(i), Network::Limbus) if i == key.index => 0,
        _ => return None,
    })
}

fn network_of(role: Role) -> Option<Network> {
    match role {
        Role::HomePoint(_) => Some(Network::HomePoint),
        Role::SurvivalGuide(_) => Some(Network::SurvivalGuide),
        Role::Teleporter(_) => Some(Network::Outpost),
        Role::Maw(_) => Some(Network::Maw),
        Role::AbysseaMaw(_) | Role::Conflux(_) => Some(Network::Abyssea),
        Role::Waypoint(_) => Some(Network::Waypoint),
        Role::DynamisEntry(_) | Role::DynamisThreshold(_) => Some(Network::Dynamis),
        Role::LimbusPassage(_) => Some(Network::Limbus),
        Role::Overseer(..)
        | Role::AbysseaService(_)
        | Role::Coalition(_)
        | Role::Regime
        | Role::Guard(_)
        | Role::Eminence
        | Role::DynamisVendor(_)
        | Role::LimbusVendor
        | Role::LimbusEntry(_) => None,
    }
}

/// Whether destination `key` is open to the character at `site`: registered
/// in TEL1, or (a maw) the site's own passage while it is open.
fn open_at(site: &Site, key: Key, ctx: &Context) -> bool {
    match (site.role, key.network) {
        (Role::Maw(i), Network::Maw) => i == key.index && (ctx.maw_open)(i),
        // A Limbus passage offers its own way, always (`crate::limbus`).
        (Role::LimbusPassage(i), Network::Limbus) => i == key.index,
        _ => ctx.book.registered(key),
    }
}

/// Why `choice` cannot be taken at `site`, or `None`.
pub fn blocker(site: &Site, choice: Choice, ctx: &Context) -> Option<String> {
    match choice {
        Choice::SetHome => match site.role {
            Role::HomePoint(hp) if ctx.book.home() == Some(hp) => {
                Some("This is already your home point".into())
            }
            Role::HomePoint(_) => None,
            _ => Some("Only a Home Point sets the home point".into()),
        },
        Choice::Abyssea(_) => Some("Speak with a Conflux Surveyor or Veridical Conflux".into()),
        Choice::Kinetic => Some("Trade crystals to a Waypoint".into()),
        Choice::Coalition(_) => Some("Speak with a Task Delegator".into()),
        Choice::Regime(_) => Some("Examine a Field Manual or Grounds Tome".into()),
        Choice::Conquest(_) => Some("Speak with a conquest guard or an outpost teleporter".into()),
        Choice::Eminence(_) => Some("Speak with a Records of Eminence person".into()),
        Choice::Dynamis(_) => Some("Speak with a goblin of the hourglass".into()),
        Choice::Limbus(_) => Some("Speak with Sagheera".into()),
        Choice::Side(_) => Some("That is not offered here".into()),
        Choice::Go(key) => {
            if network_of(site.role) != Some(key.network) {
                return Some("This site does not offer that warp".into());
            }
            let d = destination(key)?;
            if !open_at(site, key, ctx) {
                return Some("Not yet registered".into());
            }
            if !carried(d.arrival.zone) {
                return Some("This build does not carry that area".into());
            }
            if key.network == Network::SurvivalGuide && d.arrival.zone == site.at.zone {
                return Some("You are already here".into());
            }
            if matches!(site.role, Role::HomePoint(hp) if hp == key.index) {
                return Some("You are already here".into());
            }
            if let Some(reason) = (ctx.gate)(d.arrival.zone) {
                return Some(reason.into());
            }
            if ctx.level < d.level {
                return Some(format!("Requires level {}", d.level));
            }
            let fee = fee(site, key, ctx.white)?;
            if ctx.gil < fee {
                return Some(format!("Requires {fee} gil"));
            }
            None
        }
    }
}

/// The menu of `site` for this character.
pub fn menu(site: &Site, ctx: &Context) -> Menu {
    let mut entries = Vec::new();
    let mut lines = Vec::new();
    let title;
    if let Role::HomePoint(_) = site.role {
        title = format!("{} | {}", zone_label(site.at.zone), site.name);
        lines.push(say(lines::SET_INFO));
        entries.push(Entry {
            choice: Choice::SetHome,
            label: Some(say(lines::HP_SET))
                .filter(|l| !l.is_empty())
                // ENGINE: the row's label when the install gives none.
                .unwrap_or_else(|| "Set home point".into()),
            fee: 0,
            blocker: blocker(site, Choice::SetHome, ctx),
        });
    } else {
        title = format!("{} | {}", zone_label(site.at.zone), site.name);
    }
    let Some(network) = network_of(site.role) else {
        lines.push(
            "This outpost is registered: your nation's outpost teleporter can now send you here."
                .into(),
        );
        return Menu {
            site: site.id,
            title,
            lines,
            entries,
        };
    };
    for d in destinations().iter().filter(|d| d.key.network == network) {
        if !open_at(site, d.key, ctx) || !carried(d.arrival.zone) {
            continue;
        }
        let fee = fee(site, d.key, ctx.white).unwrap_or(0);
        let blocker = blocker(site, Choice::Go(d.key), ctx);
        if blocker.as_deref() == Some("You are already here") {
            continue;
        }
        entries.push(Entry {
            choice: Choice::Go(d.key),
            label: if fee == 0 {
                format!("{} | no fee", d.label)
            } else {
                format!("{} | {fee} gil", d.label)
            },
            fee,
            blocker,
        });
    }
    let warps = entries
        .iter()
        .filter(|e| matches!(e.choice, Choice::Go(_)))
        .count();
    lines.push(match (network, warps) {
        (Network::HomePoint, 0) => say(lines::HP_NONE),
        (Network::HomePoint, _) => say(lines::HP_INFO),
        (Network::SurvivalGuide, 0) => say(lines::GUIDE_NONE),
        (Network::SurvivalGuide, _) => say(lines::GUIDE_INFO),
        (Network::Outpost, 0) => say(lines::OUTPOST_NONE),
        (Network::Outpost, _) => say(lines::OUTPOST_INFO),
        (Network::Maw, 0) => say(lines::MAW_BREATH),
        (Network::Maw, _) => say(lines::MAW_DRAW),
        (Network::Abyssea, _) => crate::abyssea::maw_draw(site.at.zone),
        (Network::Waypoint, _) => crate::soa::say(crate::soa::lines::WAYPOINT),
        (Network::Dynamis, _) => crate::dynamis::text::THRESHOLD.replace('\n', " "),
        (Network::Limbus, _) => crate::limbus::passages()
            .iter()
            .find(|p| p.id == site.id)
            .map_or("", |p| p.page())
            .replace('\n', " "),
        (Network::Level99, _) | (Network::Assault, _) | (Network::Item, _) => String::new(),
    });
    if !matches!(
        network,
        Network::Maw
            | Network::Abyssea
            | Network::Waypoint
            | Network::Dynamis
            | Network::Limbus
            | Network::Level99
            | Network::Assault
    ) {
        let ask = say(match network {
            Network::HomePoint => lines::HP_TRAVEL,
            Network::SurvivalGuide => lines::GUIDE_WHERE,
            _ => lines::OUTPOST_LEVEL,
        });
        lines.push(if ask.is_empty() {
            format!("{} gil on hand", ctx.gil)
        } else {
            format!("{ask} | {} gil on hand", ctx.gil)
        });
    }
    if network == Network::Outpost {
        lines.insert(0, say(lines::OUTPOST_WELCOME));
    }
    // A line the install does not give is left out.
    lines.retain(|l| !l.is_empty());
    Menu {
        site: site.id,
        title,
        lines,
        entries,
    }
}

/// The key a site registers when it is touched.
pub fn registers(site: &Site) -> Option<Key> {
    match site.role {
        Role::HomePoint(index) => Some(Key {
            network: Network::HomePoint,
            index,
        }),
        Role::SurvivalGuide(index) => Some(Key {
            network: Network::SurvivalGuide,
            index,
        }),
        Role::Overseer(region, _) => Some(Key {
            network: Network::Outpost,
            index: region,
        }),
        Role::Teleporter(_)
        | Role::Maw(_)
        | Role::AbysseaMaw(_)
        | Role::Conflux(_)
        | Role::AbysseaService(_)
        | Role::Waypoint(_)
        | Role::Coalition(_)
        | Role::Regime
        | Role::Guard(_)
        | Role::Eminence
        | Role::DynamisEntry(_)
        | Role::DynamisThreshold(_)
        | Role::DynamisVendor(_)
        | Role::LimbusPassage(_)
        | Role::LimbusVendor
        | Role::LimbusEntry(_) => None,
    }
    .filter(|k| destination(*k).is_some())
}

/// The conversation page of a site, after touching it (`new`: it was just
/// registered).
pub fn pages(site: &Site, new: bool) -> Vec<String> {
    vec![match site.role {
        Role::HomePoint(_) if new => say(lines::HP_REGISTERED),
        Role::HomePoint(_) => say(lines::SET_INFO),
        Role::SurvivalGuide(_) if new => say(lines::GUIDE_REGISTERED),
        Role::SurvivalGuide(_) => say(lines::GUIDE_INFO),
        Role::Overseer(..) if new => {
            "Outpost registered. Your nation's outpost teleporter can now send you here.".into()
        }
        Role::Overseer(..) => {
            "This outpost is registered with your nation's outpost teleporter.".into()
        }
        Role::Teleporter(_) => say(lines::OUTPOST_INFO),
        Role::Maw(_) => say(lines::MAW_BREATH),
        // re803: the authority sets these pages when they are examined.
        Role::AbysseaMaw(_) => crate::abyssea::maw_draw(site.at.zone),
        Role::Conflux(_) => crate::abyssea::say(
            crate::abyssea::lines::CONFLUX_ASK,
            &crate::owned_text::Fill::default(),
        ),
        Role::AbysseaService(_) => crate::abyssea::say(
            crate::abyssea::lines::NO_VISITANT,
            &crate::owned_text::Fill::default(),
        ),
        // re816: the authority sets a Waypoint's page when it is examined.
        Role::Waypoint(_) => crate::soa::say(crate::soa::lines::WAYPOINT),
        // re839: the authority sets a desk's pages when it is spoken to.
        Role::Coalition(c) => crate::coalition::Coalition::ALL
            .get(usize::from(c))
            .map_or_else(String::new, |c| crate::coalition::greeting(*c)),
        // ENGINE-AUTHORED: a book's page (`regimes`).
        Role::Regime => crate::regimes::BOOK_PAGE.into(),
        // ENGINE-AUTHORED: a conquest guard's page (the authority sets it
        // when the guard is spoken to, `conquest`).
        // ENGINE-AUTHORED: a sparks seller's page.
        Role::Eminence => "Sparks of Eminence for the deeds of the day.".into(),
        Role::Guard(_) => crate::conquest::text::OVERSEER.into(),
        // The authority sets the Dynamis sites' pages when they are
        // examined (`dynamis_actions`).
        Role::DynamisEntry(i) => crate::dynamis::entries()
            .get(usize::from(i))
            .map_or("", |e| e.page)
            .into(),
        Role::DynamisThreshold(_) => crate::dynamis::text::THRESHOLD.into(),
        Role::DynamisVendor(_) => crate::dynamis::text::VENDOR.into(),
        Role::LimbusPassage(i) => crate::limbus::passages()
            .get(usize::from(i))
            .map_or("", |p| p.page())
            .into(),
        // The authority sets Sagheera's page when she is spoken to.
        Role::LimbusVendor => crate::limbus::text::SAGHEERA.into(),
        // And an entry vortex's (`limbus_actions`).
        Role::LimbusEntry(_) => crate::limbus::text::entry(site.name).into(),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_parse_with_unique_sites_and_destinations() {
        let hp = destinations()
            .iter()
            .filter(|d| d.key.network == Network::HomePoint)
            .count();
        let sg = destinations()
            .iter()
            .filter(|d| d.key.network == Network::SurvivalGuide)
            .count();
        let op = destinations()
            .iter()
            .filter(|d| d.key.network == Network::Outpost)
            .count();
        assert!(hp >= 100 && sg >= 90 && op >= 15, "{hp} {sg} {op}");
        // Southern San d'Oria's Home Point #1 is the owned entity 0x087.
        let s = site_for(230, 0x010e_6087).unwrap();
        assert_eq!(s.name, "Home Point #1");
        assert_eq!(s.role, Role::HomePoint(0));
        // Server frame: height is -y.
        assert!((s.at.position - Vec3::new(-85.468, -1.0, -66.454)).length() < 0.01);
        for site in sites() {
            assert_eq!(
                site.id >> 12,
                0x1000 | u32::from(site.at.zone),
                "{}",
                site.name
            );
        }
    }

    #[test]
    fn server_facing_converts_to_engine_heading() {
        // rot 0 faces +x; 64 faces -z; 128 faces -x; 192 faces +z.
        let dir = |h: f32| Vec2::new(h.sin(), h.cos());
        assert!((dir(server_heading(0)) - Vec2::X).length() < 1e-5);
        assert!((dir(server_heading(64)) - Vec2::NEG_Y).length() < 1e-5);
        assert!((dir(server_heading(128)) - Vec2::NEG_X).length() < 1e-5);
        assert!((dir(server_heading(192)) - Vec2::Y).length() < 1e-5);
    }

    #[test]
    fn book_registers_sets_home_and_roundtrips() {
        let mut b = Book::default();
        assert!(!b.used());
        assert_eq!(b.encode().unwrap(), [0; RECORD_SIZE]);
        let hp = Key {
            network: Network::HomePoint,
            index: 0,
        };
        assert!(!b.set_home(0));
        assert!(b.register(hp));
        assert!(!b.register(hp));
        assert!(b.set_home(0));
        let sg = Key {
            network: Network::SurvivalGuide,
            index: 0,
        };
        let op = Key {
            network: Network::Outpost,
            index: 0,
        };
        assert!(b.register(sg) && b.register(op));
        assert!(!b.register(Key {
            network: Network::HomePoint,
            index: 127
        }));
        let bytes = b.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), b);
        assert!(b.retains_history(Book::default()));
        assert!(!Book::default().retains_history(b));
        let mut bad = bytes;
        bad[44] = 5; // an unregistered home point
        assert!(Book::decode(&bad).is_err());
        let mut bad = bytes;
        bad[46] = 1;
        assert!(Book::decode(&bad).is_err());
        assert!(Book::decode(&bytes[1..]).is_err());
    }

    #[test]
    fn fees_follow_groups_and_allied_outposts() {
        let sandy1 = site_for(230, 0x010e_6087).unwrap();
        let key = |network, index| Key { network, index };
        // San d'Oria to San d'Oria: one group, free.
        assert_eq!(fee(sandy1, key(Network::HomePoint, 3), false), Some(0));
        // San d'Oria to Bastok Mines: 500 gil.
        assert_eq!(fee(sandy1, key(Network::HomePoint, 9), false), Some(500));
        // To a field Home Point (fee 2): 1,000 gil.
        assert_eq!(fee(sandy1, key(Network::HomePoint, 54), false), Some(1000));
        // The Rhapsody in White: a fifth, Survival Guides too.
        assert_eq!(fee(sandy1, key(Network::HomePoint, 9), true), Some(100));
        let guide = sites()
            .iter()
            .find(|s| matches!(s.role, Role::SurvivalGuide(_)))
            .unwrap();
        let there = destinations()
            .iter()
            .find(|d| d.key.network == Network::SurvivalGuide)
            .unwrap()
            .key;
        assert_eq!(fee(guide, there, false), Some(GUIDE_FEE));
        assert_eq!(fee(guide, there, true), Some(GUIDE_FEE / 5));
        // A Home Point offers no outpost warp.
        assert_eq!(fee(sandy1, key(Network::Outpost, 0), false), None);
        let teleporter = sites()
            .iter()
            .find(|s| matches!(s.role, Role::Teleporter(Nation::SanDoria)))
            .unwrap();
        assert_eq!(teleporter.name, "Jeanvirgaud");
        // Allied Ronfaure: the base fee, never tripled.
        assert_eq!(fee(teleporter, key(Network::Outpost, 0), false), Some(100));
    }

    #[test]
    fn menu_lists_registered_warps_with_blockers() {
        crate::owned_text::numbered();
        let site = site_for(230, 0x010e_6087).unwrap();
        let mut book = Book::default();
        let open = |_: u16| None;
        let closed = |_: u8| false;
        let ctx = |book, gil| Context {
            book,
            gil,
            white: false,
            level: 1,
            gate: &open,
            maw_open: &closed,
        };
        let m = menu(site, &ctx(book, 0));
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.entries[0].choice, Choice::SetHome);
        assert!(m.lines.iter().any(|l| *l == say(lines::HP_NONE)));
        for index in [0, 3, 9] {
            book.register(Key {
                network: Network::HomePoint,
                index,
            });
        }
        let m = menu(site, &ctx(book, 100));
        // Set home, Northern San d'Oria #1 (free) and Bastok Mines #1 (500
        // gil, too dear); never the Home Point itself.
        assert_eq!(m.entries.len(), 3, "{:?}", m.entries);
        assert!(m.entries[1].blocker.is_none());
        assert_eq!(m.entries[2].blocker.as_deref(), Some("Requires 500 gil"));
        let shut = |zone: u16| (zone == 234).then_some("shut");
        let gated = Context {
            book,
            gil: 1000,
            white: false,
            level: 1,
            gate: &shut,
            maw_open: &closed,
        };
        assert_eq!(
            blocker(site, m.entries[2].choice, &gated).as_deref(),
            Some("shut")
        );
    }

    #[test]
    fn a_request_holds_only_by_its_site_in_its_scene() {
        let r = Request {
            key: Key {
                network: Network::HomePoint,
                index: 0,
            },
            scene: 7,
            site: 1,
            home: Vec3::ZERO,
            fee: 0,
        };
        assert!(r.holds(7, Vec3::X * 2.9));
        assert!(!r.holds(7, Vec3::X * 3.1));
        assert!(!r.holds(8, Vec3::ZERO));
    }

    #[test]
    fn arrival_snaps_to_floor_and_refuses_the_void() {
        let floor = crate::collision::CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
        ]);
        let at = |y| Point {
            zone: 1,
            position: Vec3::new(1., y, 1.),
            heading: 0.,
        };
        assert_eq!(arrival(&floor, at(0.8)), Some(Vec3::new(1., 0., 1.)));
        assert_eq!(arrival(&floor, at(-5.)), None);
        let far = Point {
            zone: 1,
            position: Vec3::new(50., 0., 50.),
            heading: 0.,
        };
        assert_eq!(arrival(&floor, far), None);
    }
}
