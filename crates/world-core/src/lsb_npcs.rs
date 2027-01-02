//! re750: the towns' resident NPCs from LandSandBoat's `npc_list` table.
//!
//! The client files carry no NPC spawn data (the server sends it). Since
//! re750 the engine's NPC roster for the towns is LandSandBoat's table
//! (`content/lsb/npc-list.tsv`, GPL-3.0-or-later, a data copy with its source commit
//! in the header; see docs/research/provenance.md): retail positions,
//! facings, names and looks, captured from the retail server. The engine
//! keeps its own rules:
//!
//! - **Identity is owned.** A row stands for the owned zone entity of its id
//!   when the owned entity-name table names it the same; otherwise for the
//!   owned row the engine-authored map `content/npc/lsb-entities.tsv` names
//!   (the same name at the nearest index), or for nothing (not placed).
//!   `asset_cache::area`'s owned test checks every placed row's name.
//! - **Frames.** LandSandBoat stores the server frame: x and z are the
//!   engine's, y points down (the engine's height is `-y`), and the facing
//!   byte turns from +x toward -z (`0` faces +x, `64` faces -z: the
//!   server's `worldAngle`). [`heading`] converts it to the engine's
//!   `atan2(dx, dz)`. The 53 town shopkeepers' authored spots fix the frame
//!   (re750 entry: Whitegate's three agree within 0.5 m at the same height).
//! - **Placement is checked.** The authority places a row only where the
//!   loaded area's collision has standable ground within 1 m of its height
//!   ([`stand`]), at that ground, or on the drawn dais the engine-authored
//!   `content/npc/lsb-floors.tsv` records (owned drawn mesh). The town
//!   shopkeepers (`town_vendors`) stand at their retail spot first; the
//!   mission NPCs (`nation_events`) keep their engine placement, because
//!   their owned events start from it (the certified scenes would change).
//! - **Events.** The residents are field-only bodies
//!   (`State::town_residents`): an event that names one draws its
//!   own body for it, from the resident's post and visible from the start
//!   (as in the client, where it is the same entity), and presentation sets
//!   that resident's field body aside while the event plays.
//! - **Every row is placed (re763).** The authority places every resident
//!   that stands ([`MAX_AREA_NPCS`] bounds the roster); presentation draws
//!   the nearest within the room the area's 128-actor bound leaves, by
//!   distance with hysteresis, so memory stays that of the bound.
//! - **What is drawn.** A row is placed when its content is the engine's
//!   (no tag, Rise of the Zilart, Chains of Promathia, Treasures of Aht
//!   Urhgan, Wings of the Goddess) and its look is a player-race body
//!   (`equipped`), or a `standard` model whose entity has a row in the
//!   engine's look table (`npc_look`). re756: a `standard` model the
//!   engine's NPC model table (`content/npc/npc-models.tsv`, [`MODELS`])
//!   converts from the owned install (moogles, chocobos, the named NPCs'
//!   own models) is placed too, and presentation draws it with that owned
//!   rig ([`drawn_model`]) rather than a look-table body. Other standard
//!   models (doors, counters, markers, banners) are not placed. The
//!   Cavernous Maws belong to `shadowreign`.
//! - **Talk reach.** The retail server answers an NPC action within 6.0
//!   (LandSandBoat's action handler); the engine applies it to these rows
//!   ([`TALK_REACH`]) while they stand at their retail spots, which are
//!   behind counters the 2.5 m engine reach does not cross.
use crate::appearance::{BodyKey, Hair, Look, Size};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

/// The LandSandBoat table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/npc-list.tsv");
/// The engine-authored owned-id map of its rows.
pub const IDS: &str = include_str!("../content/npc/lsb-entities.tsv");
/// The engine-authored drawn floors of rows standing on a dais or stage the
/// collision lacks (owned drawn mesh, `town_npc_placements`).
pub const FLOORS: &str = include_str!("../content/npc/lsb-floors.tsv");
/// re757: the outpost overseers' and teleporters' looks (LandSandBoat's
/// `npcs.yaml` render looks of the re751 warp sites, data only).
pub const WARP_LOOKS: &str = include_str!("../content/lsb/warp-looks.tsv");
/// re915: event-only cast looks (LandSandBoat's `npcs.yaml` render looks of
/// the `equipped` actors an event names, data only), keyed by owned id.
pub const EVENT_LOOKS: &str = include_str!("../content/lsb/event-looks.tsv");
/// re924: event-only cast models (LandSandBoat's `npcs.yaml` `standard`
/// looks of the actors an event names, data only), keyed by owned id.
pub const EVENT_MODELS: &str = include_str!("../content/lsb/event-models.tsv");

/// The looks (`equipped` or `standard`) of the people the area plans place
/// who have no row in [`SOURCE`] (LandSandBoat's `npc_list`, data only),
/// keyed by owned id.
pub const FIELD_LOOKS: &str = include_str!("../content/lsb/field-looks.tsv");

/// The looks of everyone and everything else the zone events name
/// (LandSandBoat's `npc_list` and `mob_pools`, data only), keyed by owned id.
pub const CAST_LOOKS: &str = include_str!("../content/lsb/cast-looks.tsv");

/// re756: the engine's NPC model table (the monster model table's columns,
/// `asset_cache::npc_models`): the `standard` look models it draws with
/// their own owned rig.
pub const MODELS: &str = include_str!("../content/npc/npc-models.tsv");

/// re756: the model ids of [`MODELS`].
pub fn model_ids() -> &'static std::collections::BTreeSet<u16> {
    static IDS: OnceLock<std::collections::BTreeSet<u16>> = OnceLock::new();
    IDS.get_or_init(|| {
        MODELS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                l.split('\t')
                    .nth(2)
                    .and_then(|m| m.parse().ok())
                    .expect("npc-models model column")
            })
            .collect()
    })
}

/// re819: LandSandBoat's look (`data/zones/*/npcs.yaml`, `render.look`,
/// type `standard`) of every Waypoint and Proto-Waypoint (all 53 rows):
/// owned later model 2420 (`ROM/288/107.DAT`, a 5-bone rig).
pub const WAYPOINT_LOOK: u16 = 2420;
/// re819: LandSandBoat's look of every Geomagnetic Fount (39 rows) and
/// Ergon Locus ??? (5), as of its 1,344 `???` rows: owned model 52
/// (`ROM/3/26.DAT`), a 2-bone `toum` rig whose one part is a 3 mm black
/// triangle: retail draws nothing there.
pub const MARKER_LOOK: u16 = 52;
/// re819: LandSandBoat's look of the Yahse Wildflower: owned model 50
/// (`ROM/3/24.DAT`, the same invisible `toum` body as [`MARKER_LOOK`]).
pub const WILDFLOWER_LOOK: u16 = 50;
/// re828: LandSandBoat's look of every Survival Guide (98 rows): owned
/// later model 2433 (`ROM/308/91.DAT`, a 36-bone rig, the open book).
pub const SURVIVAL_GUIDE_LOOK: u16 = 2433;
/// re828: of every Veridical Conflux #01-#08 (63 rows): owned model 2402
/// (`ROM/240/111.DAT`, 13 bones).
pub const CONFLUX_LOOK: u16 = 2402;
/// re828: Rholont's (Southern San d'Oria [S]): owned model 2260
/// (`ROM5/8/31.DAT`, a 94-bone figure with eye and mouth clips).
pub const RHOLONT_LOOK: u16 = 2260;
/// re828: the Rune of Release (Periqia) and the Rune of Transfer (Nyzul
/// Isle): owned models 1508 and 1509 (`ROM4/1/108.DAT`, `/109`).
pub const RUNE_OF_RELEASE_LOOK: u16 = 1508;
pub const RUNE_OF_TRANSFER_LOOK: u16 = 1509;
/// re828: the Cavernous Maws' looks (`npc-list.tsv`, the maw of each
/// zone): owned models 2323, 2324 and 2325 (`ROM/191/4.DAT`, `/5`,
/// `ROM/250/54.DAT`).
pub const MAW_LOOKS: [u16; 3] = [2323, 2324, 2325];
/// The treasure chests' and coffers' looks (`crate::treasure`).
pub const CHEST_LOOK: u16 = 960;
pub const COFFER_LOOK: u16 = 961;
/// The blue and the brown Treasure Casket (`side_systems::caskets`).
pub const BLUE_CASKET_LOOK: u16 = 965;
pub const BROWN_CASKET_LOOK: u16 = 966;
/// re819: the models of the NPC model table drawn only for the engine's
/// own site actors ([`site_model`]); never a town row's look. re828: also
/// the Survival Guides', the Confluxes', the maws', Rholont's and the
/// runes'.
pub const SITE_MODELS: [u16; 13] = [
    CHEST_LOOK,
    COFFER_LOOK,
    BLUE_CASKET_LOOK,
    BROWN_CASKET_LOOK,
    WAYPOINT_LOOK,
    SURVIVAL_GUIDE_LOOK,
    CONFLUX_LOOK,
    RHOLONT_LOOK,
    RUNE_OF_RELEASE_LOOK,
    RUNE_OF_TRANSFER_LOOK,
    MAW_LOOKS[0],
    MAW_LOOKS[1],
    MAW_LOOKS[2],
];

/// re819: whether `id` is an engine marker whose owned look is the
/// invisible marker body ([`MARKER_LOOK`], [`WILDFLOWER_LOOK`]): no body is
/// drawn, as retail draws none; its name and targeting stay. re828: also
/// the engine objects whose retail look is the zone's own geometry or no
/// body ([`bodiless_object`]).
pub fn invisible_marker(id: u32) -> bool {
    matches!(site_model(id), Some(MARKER_LOOK | WILDFLOWER_LOOK)) || bodiless_object(id)
}

/// re828: engine objects LandSandBoat gives a `door` look (the zone's own
/// door, gate, portal or counter mesh moves; the entity has no body) or the
/// invisible marker body: the Auction House counters (looks 50 and 52;
/// the zone draws the counter), the Lion Springs door and La Vaule [S]'s
/// two Reinforced Gateways, and the object session actors of the mission
/// tables (Memory Flux, the Chains of Promathia doors and gates, the Runic
/// Portals and Seal, Imperial Whitegate, the Leypoint: `door` or 52) but
/// the two runes, which have their own model ([`site_model`]).
pub fn bodiless_object(id: u32) -> bool {
    let zone = ((id >> 12) & 0xfff) as u16;
    if site_model(id).is_some() {
        return false;
    }
    crate::lsb_shops::auction_counters(zone).any(|r| r.id == id)
        || crate::nation_events::object(id)
        || crate::helm::is_point(id)
        || crate::side_systems::clamming::point(id).is_some()
        || crate::side_systems::beastman_treasure::site(id).is_some()
        || crate::story_beats::drawn_by_its_area(id)
        || matches!(
            (zone, id),
            (crate::wotg::SOUTHERN_SAN_DORIA_S, crate::wotg::LION_SPRINGS)
                | (
                    crate::wotg::LA_VAULE_S,
                    crate::wotg::REINFORCED_GATEWAY | crate::wotg::ARENA_GATEWAY
                )
        )
        || crate::session_actors::REGISTRY.iter().any(|t| {
            t.actors
                .iter()
                .zip(t.kinds)
                .any(|(a, k)| a.id == id && *k == crate::session_actors::SessionKind::Object)
        })
}

/// re819: the owned look of an engine site or marker actor (`id` of its
/// own zone): a Waypoint of Adoulin or its frontier (`warp_network`) or
/// Lower Jeuno's, and Seekers of Adoulin's markers (`soa::markers`).
/// re828: the Survival Guides, Confluxes and Cavernous Maws (their
/// LandSandBoat looks), the Crystal War markers (the invisible marker body
/// of their `???`, Sealed Entrance, Barricade and door rows; Rholont's own
/// model; Wyatt's `equipped` look draws no model of the table: re833, its
/// race 0 is dressed as the client's Hume male, [`appearance`]), and the
/// two runes.
pub fn site_model(id: u32) -> Option<u16> {
    use crate::warp_network::Role;
    let zone = ((id >> 12) & 0xfff) as u16;
    if let Some(c) = crate::treasure::container(zone, id) {
        return Some(match c.kind {
            crate::treasure::Kind::Chest => CHEST_LOOK,
            crate::treasure::Kind::Coffer => COFFER_LOOK,
        });
    }
    // An Armoury Crate of the orb battlefields looks as a coffer does.
    if crate::bcnm::crate_zone(id).is_some() {
        return Some(COFFER_LOOK);
    }
    if crate::side_systems::caskets::is_casket(zone, id) {
        return Some(if crate::side_systems::caskets::is_brown(zone, id) {
            BROWN_CASKET_LOOK
        } else {
            BLUE_CASKET_LOOK
        });
    }
    if let Some(site) = crate::warp_network::site_for(zone, id) {
        return match site.role {
            Role::Waypoint(_) => Some(WAYPOINT_LOOK),
            Role::SurvivalGuide(_) => Some(SURVIVAL_GUIDE_LOOK),
            Role::Conflux(_) => Some(CONFLUX_LOOK),
            Role::Maw(_) | Role::AbysseaMaw(_) => maw_look(zone),
            _ => None,
        };
    }
    // re842: a gate passage's door is an undrawn marker even where a
    // Crystal War quest answers at it (In a Haze of Glory's Wooden Crates).
    if crate::gate_passages::passage(zone, id).is_some() {
        return Some(MARKER_LOOK);
    }
    if let Some(actor) = crate::crystal_war::actor(zone, id) {
        return match actor {
            crate::crystal_war::Actor::Rholont => Some(RHOLONT_LOOK),
            crate::crystal_war::Actor::Wyatt => None,
            _ => crate::crystal_war::markers(zone)
                .any(|(r, _)| r.id == id)
                .then_some(MARKER_LOOK),
        };
    }
    let rune = crate::session_actors::REGISTRY
        .iter()
        .flat_map(|t| t.actors.iter())
        .find(|a| a.id == id)
        .and_then(|a| match a.name {
            "Rune of Release" => Some(RUNE_OF_RELEASE_LOOK),
            "Rune of Transfer" => Some(RUNE_OF_TRANSFER_LOOK),
            _ => None,
        });
    if rune.is_some() {
        return rune;
    }
    // re839: the gate passages' doors are undrawn markers.
    if crate::gate_passages::passage(zone, id).is_some() || crate::soa::later_actor(zone, id) {
        return Some(MARKER_LOOK);
    }
    crate::soa::marker(zone, id).map(|m| match m.kind {
        crate::soa::Kind::JeunoWaypoint => WAYPOINT_LOOK,
        crate::soa::Kind::Fount | crate::soa::Kind::Locus => MARKER_LOOK,
        crate::soa::Kind::Wildflower => WILDFLOWER_LOOK,
    })
}

/// re828: the look of `zone`'s Cavernous Maw (its `npc-list.tsv` row).
pub fn maw_look(zone: u16) -> Option<u16> {
    rows()
        .iter()
        .find(|r| r.zone == zone && r.name == "Cavernous Maw")
        .and_then(|r| match r.look {
            LookKind::Standard(m) if MAW_LOOKS.contains(&m) => Some(m),
            _ => None,
        })
}

/// re756: the owned model a row of `id` is drawn with: its `standard` look
/// when the NPC model table converts it. re819: an engine site actor's own
/// look first ([`site_model`]; an invisible marker draws none).
pub fn drawn_model(id: u32) -> Option<u16> {
    if let Some(m) = site_model(id) {
        return model_ids().contains(&m).then_some(m);
    }
    match row(id).map(|r| r.look).or_else(|| field_look(id))? {
        LookKind::Standard(m) if model_ids().contains(&m) && !SITE_MODELS.contains(&m) => Some(m),
        _ => None,
    }
}

/// re763: the bound of an area's NPC roster with its residents (the
/// busiest town, Windurst Woods, places about 180). The residents are not
/// area actors: presentation draws the nearest of them within the room the
/// area's actor bound ([`crate::area::MAX_ACTORS`]) leaves.
/// It is counted over a full set of actors: Al'Taieu and the Garden of
/// Ru'Hmet hold more than 400 monsters, which alone filled the roster when it
/// ended at 384, so their mission points, `???` and coffers were left out.
pub const MAX_AREA_NPCS: usize = crate::area::MAX_ACTORS + 384;

/// The retail server's NPC action distance (LandSandBoat).
pub const TALK_REACH: f32 = 6.0;
/// How far a row's height may be from the collision ground it stands on.
pub const GROUND_TOLERANCE: f32 = 1.0;

/// A row's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookKind {
    /// A player-race body: race (1-8, `BodyKey` order), face byte and the
    /// eight equipment words (head, body, hands, legs, feet, main, sub,
    /// ranged: `slot << 12 | model`).
    Equipped { race: u8, face: u8, gear: [u16; 8] },
    /// A prebuilt model id.
    Standard(u16),
}

/// One placed-candidate row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// LandSandBoat's entity id.
    pub lsb_id: u32,
    /// The owned entity id this row stands for.
    pub id: u32,
    pub zone: u16,
    pub name: &'static str,
    /// Feet, engine frame.
    pub position: Vec3,
    /// Engine heading (radians, `atan2(dx, dz)`).
    pub heading: f32,
    /// LandSandBoat content tag (`None`: always enabled).
    pub content: Option<&'static str>,
    pub look: LookKind,
}

/// The engine heading of a server facing byte.
pub fn heading(rotation: u8) -> f32 {
    let theta = f32::from(rotation) * std::f32::consts::TAU / 256.;
    // The server's facing vector is (cos θ, -sin θ) in (x, z).
    theta.cos().atan2(-theta.sin())
}

fn parse_ids(text: &'static str) -> Result<Vec<(u32, Option<u32>)>, String> {
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [lsb, owned, name, how] = f[..] else {
            return Err(format!("lsb-entities row needs 4 columns: {line}"));
        };
        let lsb = u32::from_str_radix(lsb, 16).map_err(|_| format!("lsb id: {line}"))?;
        let owned = match owned {
            "-" => None,
            o => Some(u32::from_str_radix(o, 16).map_err(|_| format!("owned id: {line}"))?),
        };
        if name.is_empty() || how.is_empty() || owned.is_some_and(|o| o >> 12 != lsb >> 12) {
            return Err(format!("lsb-entities row: {line}"));
        }
        out.push((lsb, owned));
    }
    Ok(out)
}

fn parse(text: &'static str, ids: &[(u32, Option<u32>)]) -> Result<Vec<Row>, String> {
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 21 {
            return Err(format!("npc-list row needs 21 columns: {line}"));
        }
        let num = |i: usize| -> Result<f32, String> {
            f[i].parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("column {i}: {line}"))
        };
        let word = |i: usize| -> Result<u16, String> {
            f[i].parse::<u16>()
                .map_err(|_| format!("column {i}: {line}"))
        };
        let lsb_id = u32::from_str_radix(f[0], 16).map_err(|_| format!("id: {line}"))?;
        let zone: u16 = f[1].parse().map_err(|_| format!("zone: {line}"))?;
        let index = u32::from_str_radix(f[2], 16).map_err(|_| format!("index: {line}"))?;
        if lsb_id != 0x0100_0000 | u32::from(zone) << 12 | index || f[3].is_empty() {
            return Err(format!("npc-list identity: {line}"));
        }
        let id = match ids.iter().find(|(l, _)| *l == lsb_id) {
            Some((_, Some(owned))) => *owned,
            Some((_, None)) => continue,
            None => lsb_id,
        };
        let rotation: u8 = f[7].parse().map_err(|_| format!("rotation: {line}"))?;
        let look = match f[9] {
            "equipped" => {
                let mut gear = [0u16; 8];
                for (k, g) in gear.iter_mut().enumerate() {
                    *g = word(13 + k)?;
                }
                LookKind::Equipped {
                    race: f[11].parse().map_err(|_| format!("race: {line}"))?,
                    face: f[12].parse().map_err(|_| format!("face: {line}"))?,
                    gear,
                }
            }
            "standard" => LookKind::Standard(word(10)?),
            _ => return Err(format!("look: {line}")),
        };
        out.push(Row {
            lsb_id,
            id,
            zone,
            name: f[3],
            position: Vec3::new(num(4)?, -num(5)?, num(6)?),
            heading: heading(rotation),
            content: (f[8] != "-").then_some(f[8]),
            look,
        });
    }
    Ok(out)
}

/// The LandSandBoat names of the field NPCs the area plans place
/// (`content/lsb/field-npc-names.tsv`): `id<TAB>name`.
pub const FIELD_NAMES: &str = include_str!("../content/lsb/field-npc-names.tsv");

/// The name LandSandBoat gives the field NPC an area plan lists as `id`.
pub fn field_name(id: u32) -> Option<&'static str> {
    static INDEX: OnceLock<std::collections::HashMap<u32, &'static str>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            FIELD_NAMES
                .lines()
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| {
                    let (id, name) = l.split_once('\t')?;
                    Some((u32::from_str_radix(id.strip_prefix("0x")?, 16).ok()?, name))
                })
                .collect()
        })
        .get(&id)
        .copied()
}

/// Every row with an owned identity (rows the id map drops are absent).
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let ids = parse_ids(IDS).expect("valid lsb-entities table");
        parse(SOURCE, &ids).expect("valid npc-list table")
    })
}

/// Whether the engine serves this LandSandBoat content tag.
pub fn served(content: Option<&str>) -> bool {
    matches!(content, None | Some("rotz" | "cop" | "toau" | "wotg"))
}

/// The row of an owned entity id, if it has one (any content: the engine's
/// shopkeepers take their retail spot whatever expansion LandSandBoat files
/// them under; only the residents [`area_npcs`] adds are limited to
/// [`served`] content).
pub fn row(id: u32) -> Option<&'static Row> {
    static INDEX: OnceLock<std::collections::HashMap<u32, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut index = std::collections::HashMap::new();
        for (i, r) in rows().iter().enumerate() {
            if r.name != "Cavernous Maw" {
                // A served row wins over an unserved one of the same id.
                let e = index.entry(r.id).or_insert(i);
                if !served(rows()[*e].content) && served(r.content) {
                    *e = i;
                }
            }
        }
        index
    });
    index.get(&id).map(|&i| &rows()[i])
}

/// Whether the engine draws this row (a player-race body, a standard model
/// of the NPC model table, or a standard model with an engine look row).
fn drawable(r: &Row) -> bool {
    match r.look {
        LookKind::Equipped { race, .. } => (1..=8).contains(&race),
        LookKind::Standard(m) => {
            (model_ids().contains(&m) && !SITE_MODELS.contains(&m))
                || crate::npc_look::look(r.id).is_some_and(|e| {
                    matches!(e.appearance, crate::npc_look::Appearance::Body { .. })
                })
        }
    }
}

/// The Records of Eminence and Unity Concord people of the original towns.
/// LandSandBoat files them under Seekers of Adoulin, so they stand though
/// the rest of that content's town rows are not served.
pub const EMINENCE: [&str; 7] = [
    "Rolandienne",
    "Isakoth",
    "Fhelm Jobeizat",
    "Nantoto",
    "Urbiolaine",
    "Igsli",
    "Yonolala",
];

/// People the client's lists hold twice at one spot, `(double, shown)`: the
/// original shows one of the two and keeps the other for its events (Kupipi
/// of Heavens Tower, Kaede of Port Bastok, Klaas and Rokor-Makor, travelling
/// Moogles). Only `shown` stands in the area; an event that names the double
/// plays it at `shown`'s place, who stands aside meanwhile. ENGINE: which of
/// two rows with one look is the shown one is the first of the list.
pub const DOUBLES: [(u32, u32); 8] = [
    (0x010f_2013, 0x010f_2012),
    (0x010e_c027, 0x010e_c026),
    (0x010e_e169, 0x010e_e138),
    (0x010e_b0e8, 0x010e_b08f),
    (0x010e_b12a, 0x010e_b0c6),
    (0x010e_c11a, 0x010e_c0ed),
    (0x010f_1159, 0x010f_1110),
    (0x010f_119e, 0x010f_1174),
];

/// Whom entity `id` is a double of ([`DOUBLES`]).
pub fn double_of(id: u32) -> Option<u32> {
    DOUBLES.iter().find(|(d, _)| *d == id).map(|(_, s)| *s)
}

/// The rows the authority adds to an area of `zone` (each owned id once, and
/// no [`DOUBLES`]).
pub fn area_npcs(zone: u16) -> impl Iterator<Item = &'static Row> {
    rows().iter().filter(move |r| {
        r.zone == zone
            && double_of(r.id).is_none()
            // re803: Joachim (Port Jeuno), Abyssea's quest giver, though
            // the rest of LandSandBoat's Abyssea content is not served.
            && (served(r.content)
                || r.id == crate::abyssea::JOACHIM
                // Ezura-Romazura (Windurst Waters [S]), whose shop is a
                // retail source of the level 76-99 nuke scrolls
                // (LandSandBoat files her as `abyssea`).
                || r.id == crate::lsb_shops::EZURA_ROMAZURA
                // Pacomart (Selbina), Rhapsodies of Vana'diel's The
                // Beginning (LandSandBoat files him as `tvr`).
                || r.id == crate::rov::PACOMART
                // The Porter Moogles (filed as `abyssea`), who keep gear on
                // storage slips (`side_systems::porter`).
                || (r.content == Some("abyssea")
                    && r.name == crate::side_systems::porter::NAME)
                // re823: the nation Trust quest givers (Gondebaud, Clarion
                // Star, Wetata; LandSandBoat files them as trust_quests).
                || r.content == Some("trust_quests")
                // re816: Adoulin's residents (its own areas only) and
                // Darcia (Lower Jeuno), Seekers of Adoulin's first actor.
                || (r.content == Some("soa")
                    && (crate::soa::AREAS.contains(&r.zone)
                        || r.id == crate::soa::DARCIA
                        // re847: The Celennia Memorial Library's residents.
                        || r.zone == crate::soa::CELENNIA_MEMORIAL_LIBRARY
                        || EMINENCE.contains(&r.name)
                        // The three ports' Curio Vendor Moogles.
                        || r.name == crate::side_systems::curio::NAME)))
            && row(r.id).is_some_and(|first| std::ptr::eq(first, *r))
            && drawable(r)
            // The engine's session actors (CoP/ToAU speakers, devices) are
            // added by their own capability in their own scene.
            && !crate::session_actors::registered(r.id)
            && !mog_house(r)
            && !synergy(r)
    })
}

/// ENGINE: Synergy takes several players at one furnace, so its engineers,
/// enthusiasts and furnaces are not placed; its recipes belong to the
/// ordinary crafts (`crafting::synergy_recipes`).
fn synergy(r: &Row) -> bool {
    r.name.starts_with("Synergy ")
}

/// re756: a Mog House row (the moogle at the room's own origin, (0, 0, 1.5)
/// in every town): the Mog House is not a town area, so it is not placed
/// at the town's origin.
fn mog_house(r: &Row) -> bool {
    (r.position - Vec3::new(0., 0., 1.5)).abs().max_element() < 1e-3
}

/// Whether `id` is a town NPC of this table (any content, any look).
pub fn is_town_npc(id: u32) -> bool {
    row(id).is_some()
}

fn floors() -> &'static [(u32, f32)] {
    static FLOORS_PARSED: OnceLock<Vec<(u32, f32)>> = OnceLock::new();
    FLOORS_PARSED.get_or_init(|| {
        FLOORS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert!(
                    f.len() == 4 && !f[2].is_empty() && !f[3].is_empty(),
                    "lsb-floors: {l}"
                );
                (
                    u32::from_str_radix(f[0], 16).expect("lsb-floors id"),
                    f[1].parse::<f32>()
                        .ok()
                        .filter(|h| h.is_finite())
                        .expect("lsb-floors height"),
                )
            })
            .collect()
    })
}

/// Where the row stands on this collision: standable ground (normal up,
/// a body fits) within [`GROUND_TOLERANCE`] of its height, at that ground;
/// or, for a row on a drawn dais (`content/npc/lsb-floors.tsv`), on that
/// drawn floor while the collision ground lies within 1.5 m under it.
pub fn stand(collision: &crate::collision::CollisionWorld, id: u32) -> Option<Vec3> {
    let r = row(id)?;
    let p = r.position;
    if let Some((_, floor)) = floors().iter().find(|(f, _)| *f == id) {
        let g = collision.ground(Vec2::new(p.x, p.z), floor + 0.3)?;
        return (g.height <= floor + 0.3 && g.height >= floor - 1.5)
            .then_some(Vec3::new(p.x, *floor, p.z));
    }
    let g = collision.ground(Vec2::new(p.x, p.z), p.y + GROUND_TOLERANCE)?;
    if (g.height - p.y).abs() > GROUND_TOLERANCE || g.normal.y < 0.7 {
        return None;
    }
    Some(Vec3::new(p.x, g.height, p.z))
}

/// The retail spot of an area plan's mission person, door, point or manual
/// outside the towns, and of the President's Office door
/// (`content/lsb/area-npcs.tsv`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreaPost {
    pub id: u32,
    pub zone: u16,
    pub name: &'static str,
    /// Engine frame.
    pub position: Vec3,
    pub heading: f32,
}

pub fn area_posts() -> &'static [AreaPost] {
    static POSTS: std::sync::LazyLock<Vec<AreaPost>> = std::sync::LazyLock::new(|| {
        parse_posts(include_str!("../content/lsb/area-npcs.tsv")).expect("area-npcs.tsv")
    });
    &POSTS
}

fn parse_posts(text: &'static str) -> Result<Vec<AreaPost>, String> {
    let mut out: Vec<AreaPost> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let bad = || format!("Bad area post: {line}");
        let [id, zone, name, x, y, z, turn] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        let number = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite());
        let post = AreaPost {
            id: u32::from_str_radix(id, 16).map_err(|_| bad())?,
            zone: zone.parse().map_err(|_| bad())?,
            name,
            position: Vec3::new(
                number(x).ok_or_else(bad)?,
                -number(y).ok_or_else(bad)?,
                number(z).ok_or_else(bad)?,
            ),
            heading: heading(turn.parse::<u8>().map_err(|_| bad())?),
        };
        if (post.id >> 12) & 0xfff != u32::from(post.zone)
            || out.last().is_some_and(|last| last.id >= post.id)
        {
            return Err(bad());
        }
        out.push(post);
    }
    Ok(out)
}

pub fn area_post(id: u32) -> Option<&'static AreaPost> {
    let posts = area_posts();
    posts
        .binary_search_by_key(&id, |p| p.id)
        .ok()
        .map(|n| &posts[n])
}

/// How far above the floor an [`area_post`] may hang: a door's or a crystal's
/// row gives its middle, not its foot.
const POST_DROP: f32 = 3.6;

/// Where an [`area_post`] stands on this collision: on the floor under it.
pub fn stand_post(collision: &crate::collision::CollisionWorld, id: u32) -> Option<Vec3> {
    let p = area_post(id)?.position;
    let g = collision.ground(Vec2::new(p.x, p.z), p.y + GROUND_TOLERANCE)?;
    (g.height >= p.y - POST_DROP).then_some(Vec3::new(p.x, g.height, p.z))
}

/// ENGINE: people the area plans keep at their authored places, because on
/// the engine's collision nobody walks to within [`talk_reach`] of their
/// retail spot (walked with `navigation::Reach::by_player`): Graegham
/// (Selbina), Ekokoko (Mhaura) and Gilgamesh (Norg).
pub const OUT_OF_REACH: [u32; 3] = [0x010f_800e, 0x010f_9010, 0x010f_c003];

/// Whether `id`'s row is somebody with a body of their own (not a door, a
/// circle or another marker).
pub fn is_person(id: u32) -> bool {
    row(id).is_some_and(|r| matches!(r.look, LookKind::Equipped { .. }))
        || (drawn_model(id).is_some() && site_model(id).is_none())
        || field_look(id).is_some()
        || crate::npc_look::look(id).is_some()
        || crate::aht_urhgan_zones::WHITEGATE_RESIDENTS
            .iter()
            .any(|r| r.id == id)
}

/// The row's facing when the actor stands at its row position.
pub fn heading_at(id: u32, position: Vec3) -> Option<f32> {
    let there = |at: Vec3| Vec2::new(at.x, at.z).distance(Vec2::new(position.x, position.z)) < 0.05;
    row(id)
        .map(|r| (r.position, r.heading))
        .into_iter()
        .chain(area_post(id).map(|p| (p.position, p.heading)))
        .find(|(at, _)| there(*at))
        .map(|(_, heading)| heading)
}

/// Whether resident `id` is a Nomad Moogle that keeps a Mog House moogle's
/// services: every one but Ru'Lude Gardens', which serves only the limit
/// breaks. (Facts: https://www.bg-wiki.com/ffxi/Nomad_Moogle, read
/// 2026-12-26; LandSandBoat's scripts of the same zones send the menu.)
pub fn is_nomad_moogle(id: u32) -> bool {
    row(id).is_some_and(|r| r.name == "Nomad Moogle" && r.zone != 243)
}

/// How far the player may be to talk to `id` standing at `position`: the
/// retail reach when it stands at its row's spot (a Cavernous Maw too), else
/// the engine's 2.5 m.
pub fn talk_reach(id: u32, position: Vec3) -> f32 {
    let maw = || {
        crate::shadowreign::maw(((id >> 12) & 0xfff) as u16).is_some_and(|m| {
            m.id == id
                && Vec2::new(m.position.x, m.position.z).distance(Vec2::new(position.x, position.z))
                    < 0.05
        })
    };
    // re802: a Crystal War marker at its retail spot.
    let marker = || {
        crate::crystal_war::markers(((id >> 12) & 0xfff) as u16).any(|(r, at)| {
            r.id == id && Vec2::new(at.x, at.z).distance(Vec2::new(position.x, position.z)) < 0.05
        })
    };
    // re811: an Auction House counter on the floor in front of its retail
    // spot (`lsb_shops::counter_stand`).
    let counter = || {
        row(id).is_some_and(|r| {
            r.name == "Auction Counter"
                && Vec2::new(r.position.x, r.position.z).distance(Vec2::new(position.x, position.z))
                    <= crate::lsb_shops::COUNTER_SEARCH + 0.01
        })
    };
    // re842: a story instance's door (`gate_passages`, an undrawn marker at
    // its retail spot; the Garlaige Citadel [S] crates stand on a ledge).
    let passage = || crate::gate_passages::passage(((id >> 12) & 0xfff) as u16, id).is_some();
    // An expansion mission's door, point or circle (`story_beats`).
    let beat = || row(id).is_none() && crate::story_beats::is_actor(id);
    if heading_at(id, position).is_some() || maw() || marker() || counter() || passage() || beat() {
        TALK_REACH
    } else {
        2.5
    }
}

/// re757: the look of a warp site figure (an outpost overseer or
/// teleporter, `warp_network`) from [`WARP_LOOKS`], by its zone and name.
fn warp_look(id: u32) -> Option<LookKind> {
    static LOOKS: OnceLock<Vec<(u16, &'static str, LookKind)>> = OnceLock::new();
    let looks = LOOKS.get_or_init(|| {
        WARP_LOOKS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&'static str> = l.split('\t').collect();
                assert!(f.len() == 14 && !f[1].is_empty(), "warp-looks: {l}");
                let n = |i: usize| f[i].parse::<u16>().expect("warp-looks number");
                let look = match f[2] {
                    "equipped" => {
                        let mut gear = [0u16; 8];
                        for (k, g) in gear.iter_mut().enumerate() {
                            *g = n(6 + k);
                        }
                        LookKind::Equipped {
                            race: n(4) as u8,
                            face: n(5) as u8,
                            gear,
                        }
                    }
                    "standard" => LookKind::Standard(n(3)),
                    other => panic!("warp-looks look {other}"),
                };
                (n(0), f[1], look)
            })
            .collect()
    });
    let zone = ((id >> 12) & 0xfff) as u16;
    let site = crate::warp_network::site_for(zone, id)?;
    if !matches!(
        site.role,
        crate::warp_network::Role::Overseer(..) | crate::warp_network::Role::Teleporter(_)
    ) {
        return None;
    }
    looks
        .iter()
        .find(|(z, name, _)| *z == zone && *name == site.name)
        .map(|(_, _, look)| *look)
}

/// re915: an event-only cast member's look from [`EVENT_LOOKS`] (owned id).
/// Without it such an actor drew as a copy of the player's own body.
fn event_look(id: u32) -> Option<LookKind> {
    static LOOKS: OnceLock<Vec<(u32, LookKind)>> = OnceLock::new();
    LOOKS
        .get_or_init(|| {
            EVENT_LOOKS
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    assert!(f.len() == 13, "event-looks: {l}");
                    let id = u32::from_str_radix(f[0], 16).expect("event-looks id");
                    let n = |i: usize| f[i].parse::<u16>().expect("event-looks number");
                    let mut gear = [0u16; 8];
                    for (k, g) in gear.iter_mut().enumerate() {
                        *g = n(5 + k);
                    }
                    let look = LookKind::Equipped {
                        race: n(3) as u8,
                        face: n(4) as u8,
                        gear,
                    };
                    (id, look)
                })
                .collect()
        })
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, look)| *look)
}

/// The look of a person an area plan places, from [`FIELD_LOOKS`].
pub fn field_look(id: u32) -> Option<LookKind> {
    static LOOKS: OnceLock<Vec<(u32, LookKind)>> = OnceLock::new();
    LOOKS
        .get_or_init(|| {
            FIELD_LOOKS
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    assert!(f.len() == 15, "field-looks: {l}");
                    let id = u32::from_str_radix(f[0], 16).expect("field-looks id");
                    let n = |i: usize| f[i].parse::<u16>().expect("field-looks number");
                    let look = match f[3] {
                        "equipped" => LookKind::Equipped {
                            race: n(5) as u8,
                            face: n(6) as u8,
                            gear: std::array::from_fn(|k| n(7 + k)),
                        },
                        "standard" => LookKind::Standard(n(4)),
                        _ => panic!("field-looks look: {l}"),
                    };
                    (id, look)
                })
                .collect()
        })
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, look)| *look)
}

/// What an entity a zone event names looks like ([`CAST_LOOKS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastLook {
    Body(LookKind),
    /// A door, gate or lift of the zone itself: the entity has no body.
    Door,
}

/// The look of an entity a zone event names, from [`CAST_LOOKS`] (the ids
/// no other look table gives).
pub fn cast_look(id: u32) -> Option<CastLook> {
    cast_looks().get(&id).copied()
}

/// The ids [`CAST_LOOKS`] lists.
pub fn cast_ids() -> impl Iterator<Item = u32> {
    cast_looks().keys().copied()
}

/// The Home Point crystal's model, which an area draws as an object of its own.
const HOME_POINT_LOOK: u16 = 51;

/// Whether event actor `id` needs no body: a door, gate or lift of the zone,
/// an invisible marker, or a Home Point.
pub fn cast_bodiless(id: u32) -> bool {
    cast_look(id) == Some(CastLook::Door)
        || event_model(id) == Some(EVENT_DOOR_LOOK)
        || matches!(
            look(id),
            Some(LookKind::Standard(
                MARKER_LOOK | WILDFLOWER_LOOK | HOME_POINT_LOOK
            ))
        )
}

fn cast_looks() -> &'static std::collections::HashMap<u32, CastLook> {
    static LOOKS: OnceLock<std::collections::HashMap<u32, CastLook>> = OnceLock::new();
    LOOKS.get_or_init(|| {
        CAST_LOOKS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert!(f.len() == 3, "cast-looks: {l}");
                let id = u32::from_str_radix(f[0], 16).expect("cast-looks id");
                let look = if f[2] == "door" {
                    CastLook::Door
                } else if let Some(m) = f[2].strip_prefix('m') {
                    CastLook::Body(LookKind::Standard(m.parse().expect("cast-looks model")))
                } else {
                    let n: Vec<u16> = f[2]
                        .strip_prefix('e')
                        .expect("cast-looks look")
                        .split(',')
                        .map(|n| n.parse().expect("cast-looks number"))
                        .collect();
                    assert!(n.len() == 10, "cast-looks: {l}");
                    CastLook::Body(LookKind::Equipped {
                        race: n[0] as u8,
                        face: n[1] as u8,
                        gear: std::array::from_fn(|k| n[2 + k]),
                    })
                };
                (id, look)
            })
            .collect()
    })
}

/// The client's own model id an entity a zone event names is drawn with:
/// that of its town row, its event or field look or its cast look. `None`
/// for a dressed body, an invisible marker, a door and an unknown entity.
pub fn cast_model(id: u32) -> Option<u16> {
    let model = match row(id).map(|r| r.look).or_else(|| field_look(id)) {
        Some(LookKind::Standard(m)) => Some(m),
        Some(_) => None,
        None => event_model(id)
            .filter(|m| *m != EVENT_DOOR_LOOK)
            .or(match cast_look(id) {
                Some(CastLook::Body(LookKind::Standard(m))) => Some(m),
                _ => None,
            }),
    }?;
    (!matches!(model, MARKER_LOOK | WILDFLOWER_LOOK | HOME_POINT_LOOK)).then_some(model)
}

/// re924: [`EVENT_MODELS`]' model for a LandSandBoat `door` look (the
/// zone's own gate or door mesh moves; the entity has no body).
pub const EVENT_DOOR_LOOK: u16 = 0;

/// re924: the rows of [`EVENT_MODELS`]: (owned id, name, model).
fn event_models() -> &'static [(u32, &'static str, u16)] {
    static MODELS: OnceLock<Vec<(u32, &'static str, u16)>> = OnceLock::new();
    MODELS.get_or_init(|| {
        EVENT_MODELS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert!(f.len() == 4, "event-models: {l}");
                let id = u32::from_str_radix(f[0], 16).expect("event-models id");
                let model = match f[3] {
                    "door" => EVENT_DOOR_LOOK,
                    m => m.parse::<u16>().expect("event-models model"),
                };
                (id, f[2], model)
            })
            .collect()
    })
}

/// re924: an event-only cast member's model from [`EVENT_MODELS`] (owned
/// id): the client's model id its LandSandBoat `standard` look names. The
/// viewer draws it with that model's owned rig (an `entity:` row of the
/// monster model table) or, for the invisible marker looks
/// ([`event_marker`]), without a body; such an actor drew as a copy of the
/// player's own body.
pub fn event_model(id: u32) -> Option<u16> {
    event_models()
        .iter()
        .find(|(i, _, _)| *i == id)
        .map(|(_, _, m)| *m)
}

/// re924: whether an event-only cast member's model is the invisible marker
/// body ([`MARKER_LOOK`], [`WILDFLOWER_LOOK`]) or a door
/// ([`EVENT_DOOR_LOOK`]: the Iron Bar Gates): it takes part without one.
pub fn event_marker(id: u32) -> bool {
    matches!(
        event_model(id),
        Some(MARKER_LOOK | WILDFLOWER_LOOK | EVENT_DOOR_LOOK)
    )
}

/// re924: the event-only cast of `zone` drawn with a model of its own (not
/// a marker): (owned id, name, model), for the bake of the event rigs.
pub fn event_cast(zone: u16) -> impl Iterator<Item = (u32, &'static str, u16)> {
    event_models()
        .iter()
        .copied()
        .filter(move |(id, _, model)| {
            ((id >> 12) & 0xfff) as u16 == zone
                && !matches!(*model, MARKER_LOOK | WILDFLOWER_LOOK | EVENT_DOOR_LOOK)
        })
}

/// The look of `id`: its row's, else (re757) a warp site figure's, else
/// (re803) an Abyssea service NPC's (`abyssea`'s table), else (re915) an
/// event-only cast member's, else its cast look ([`cast_look`]).
fn look(id: u32) -> Option<LookKind> {
    match row(id) {
        Some(r) => Some(r.look),
        None => warp_look(id)
            .or_else(|| {
                crate::abyssea::service(id).map(|s| LookKind::Equipped {
                    race: s.race,
                    face: s.face,
                    gear: s.gear,
                })
            })
            // re871: the sluice battle's foes (Rala Waterways [U]'s mobs,
            // LandSandBoat's `equipped` looks).
            .or_else(|| {
                crate::soa::foe_look(id).map(|(race, face, gear)| LookKind::Equipped {
                    race,
                    face,
                    gear,
                })
            })
            .or_else(|| event_look(id))
            .or_else(|| field_look(id))
            .or_else(|| match cast_look(id) {
                Some(CastLook::Body(look)) => Some(look),
                _ => None,
            }),
    }
}

/// re833: the body an `equipped` look's race byte selects in the owned
/// client. Its per-race tables (movement/skeleton, gear, battle and emote
/// files) carry a slot 0 equal to slot 1 (clean-room reading of the
/// unpacked `FFXiMain.dll`, private notes `SPEC-pc-bodies.md`: "race index
/// 0 = fallback, same as 1"), so race 0 draws the Hume male body.
/// LandSandBoat gives four NPCs race 0 (Wyatt in Southern San d'Oria [S],
/// Hinrich, Salyadh, Yatniel).
pub fn client_race(race: u8) -> u8 {
    if race == 0 {
        BodyKey::HumeMale as u8
    } else {
        race
    }
}

/// A row's player-race look: body, creation look (face byte = 2 × face +
/// hair, as the client's head models are numbered), and the armor model
/// ordinals (head, body, hands, legs, feet; 0 = the body's own). re757: an
/// outpost overseer or teleporter has its LandSandBoat look too.
pub fn appearance(id: u32) -> Option<(BodyKey, Look, [u16; 5])> {
    let LookKind::Equipped { race, face, gear } = look(id)? else {
        return None;
    };
    let race = client_race(race);
    let body = BodyKey::ALL.into_iter().find(|b| *b as u8 == race)?;
    let face = if face < 16 { face } else { (id & 0xf) as u8 };
    let hair = if face & 1 == 1 { Hair::B } else { Hair::A };
    let look = Look::new(face >> 1, hair, Size::Medium).ok()?;
    let mut armor = [0u16; 5];
    for (k, a) in armor.iter_mut().enumerate() {
        let w = gear[k];
        // A word of another slot is not this slot's model.
        *a = if usize::from(w >> 12) == k + 1 {
            w & 0xfff
        } else {
            0
        };
    }
    Some((body, look, armor))
}

/// re756: a row's weapon models (main 6, sub 7, ranged 8; `slot << 12 |
/// model` words of its look; a word of another slot or model 0 is none).
/// re761: a warp site figure's too, from the same look as [`appearance`]
/// (presentation keeps only the models its wardrobe holds).
pub fn weapons(id: u32) -> Vec<(u8, u16)> {
    let Some(LookKind::Equipped { gear, .. }) = look(id) else {
        return Vec::new();
    };
    (5..8)
        .filter_map(|k| {
            let w = gear[k];
            (usize::from(w >> 12) == k + 1 && w & 0xfff != 0).then_some((k as u8 + 1, w & 0xfff))
        })
        .collect()
}

/// re756: every (model slot, model) a served `equipped` row of `body`'s
/// race wears (armor slots 1-5 and weapons 6-8, model 0 left out), sorted
/// and unique: the residents' gear a wardrobe must hold to dress them.
pub fn resident_models(body: BodyKey) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    for r in rows().iter().filter(|r| served(r.content)) {
        let LookKind::Equipped { race, gear, .. } = r.look else {
            continue;
        };
        if race != body as u8 {
            continue;
        }
        for (k, w) in gear.iter().enumerate() {
            if usize::from(w >> 12) == k + 1 && w & 0xfff != 0 {
                out.push((k as u8 + 1, w & 0xfff));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of people in deeper areas reads, and names those the
    /// missions send the player to.
    #[test]
    fn area_posts_are_read_and_found_by_id() {
        let posts = super::area_posts();
        assert_eq!(posts.len(), 129);
        for p in posts {
            assert_eq!(super::area_post(p.id), Some(p));
        }
        let ayame = posts.iter().find(|p| p.name == "Ayame").unwrap();
        assert_eq!(ayame.zone, 147);
        assert_eq!(posts.iter().filter(|p| p.name == "Magicite").count(), 3);
        assert!(super::area_post(0).is_none());
        assert!(super::parse_posts("0100b0de\t12\tX\t0\t0\t0\t0").is_err());
    }

    #[test]
    fn table_parses_with_owned_identities() {
        let rows = rows();
        assert!(rows.len() > 3000, "{}", rows.len());
        for r in rows {
            assert_eq!(r.id >> 12, 0x1000 | u32::from(r.zone), "{}", r.name);
            assert!(r.position.is_finite() && r.heading.is_finite());
        }
        // Southern San d'Oria: Helbort keeps his id and stands at his
        // LandSandBoat spot (y negated).
        let helbort = row(0x010e_6039).unwrap();
        assert_eq!(helbort.name, "Helbort");
        assert!((helbort.position - Vec3::new(66.984, 0., 65.579)).length() < 1e-3);
        // A row the id map moves stands for the owned id.
        assert!(rows.iter().any(|r| r.lsb_id != r.id));
    }

    /// re924: the Peculiar Glint cast's LandSandBoat models, by owned id
    /// (one below LandSandBoat's); the marker looks are bodiless and left
    /// out of the cast the event rigs are baked for.
    #[test]
    fn event_models_name_the_glint_cast() {
        assert_eq!(event_model(0x0108_a2ae), Some(2279)); // Lilisette
        assert_eq!(event_model(0x0108_a2bf), Some(741)); // Count Bifrons
        assert_eq!(event_model(0x0108_a2c0), Some(2172)); // the Shadow Lord
        assert_eq!(event_model(0x0108_a2af), None); // Ragelise is equipped
        assert!(event_marker(0x0108_a2f5) && event_marker(0x0108_a2f6));
        assert!(!event_marker(0x0108_a2ae));
        // The Iron Bar Gates are doors: no body (they drew as two Hume men).
        assert!(event_marker(0x0108_a298) && event_marker(0x0108_a29a));
        let cast: Vec<_> = event_cast(138).collect();
        assert_eq!(cast.len(), 9, "{cast:?}");
        assert!(cast
            .iter()
            .all(|(id, _, m)| id >> 12 == 0x1000 | 138 && *m != 50 && *m != 52));
        assert!(cast.contains(&(0x0108_a2ae, "Lilisette", 2279)));
        assert_eq!(event_cast(139).count(), 0);
        // No owned id is in both event tables, and every row parses.
        for (id, _, _) in event_models() {
            assert!(event_look(*id).is_none(), "{id:08x}");
        }
    }

    /// Every person of an area plan has a look of their own: the table's
    /// rows parse, none repeats a town row, and each draws.
    #[test]
    fn the_area_plans_people_have_their_own_looks() {
        let ids: Vec<u32> = FIELD_LOOKS
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| u32::from_str_radix(l.split('\t').next().unwrap(), 16).unwrap())
            .collect();
        // (Seven of them are quest monsters of `quest-spawns.tsv`.)
        assert_eq!(ids.len(), 37);
        for id in ids {
            assert!(row(id).is_none(), "{id:08x}");
            // A quest monster is named by `quest-spawns.tsv`.
            assert!(
                field_name(id).is_some() || crate::quest_spawns::spawn(id).is_some(),
                "{id:08x}"
            );
            assert!(is_person(id), "{id:08x}");
            assert!(
                appearance(id).is_some() != drawn_model(id).is_some(),
                "{id:08x}"
            );
        }
        // Norg's two people the plan marked with a book.
        assert_eq!(
            appearance(0x010f_c010).map(|a| a.0),
            Some(BodyKey::ElvaanMale)
        );
        assert_eq!(
            appearance(0x010f_c011).map(|a| a.0),
            Some(BodyKey::HumeMale)
        );
        assert_eq!(drawn_model(0x0103_5044), Some(1736)); // Pyopyoroon
        assert_eq!(drawn_model(0x0103_208c), Some(1534)); // Naja Salaheem
    }

    #[test]
    fn facing_bytes_turn_from_plus_x_toward_minus_z() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(close(heading(0), std::f32::consts::FRAC_PI_2));
        assert!(
            close(heading(64), std::f32::consts::PI) || close(heading(64), -std::f32::consts::PI)
        );
        assert!(close(heading(128), -std::f32::consts::FRAC_PI_2));
        assert!(close(heading(192), 0.));
    }

    #[test]
    fn towns_have_residents_and_no_maws() {
        let southern: Vec<_> = area_npcs(230).collect();
        assert!(southern.len() > 80, "{}", southern.len());
        assert!(southern.iter().all(|r| r.name != "Cavernous Maw"));
        let mut ids: Vec<_> = southern.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), southern.len());
        // Not served: Seekers of Adoulin content.
        assert!(!served(Some("soa")) && served(None) && served(Some("wotg")));
        // The Records of Eminence people stand in their towns all the same.
        for (zone, name) in [
            (230, "Rolandienne"),
            (235, "Isakoth"),
            (241, "Fhelm Jobeizat"),
            (245, "Nantoto"),
        ] {
            assert!(area_npcs(zone).any(|r| r.name == name), "{name}");
        }
        assert!(!area_npcs(235).any(|r| r.name == "Repairer Moogle"));
        // No town keeps its Synergy staff.
        assert!(rows().iter().any(|r| r.name == "Synergy Engineer"));
        assert!(!(1..300).any(|zone| area_npcs(zone).any(|r| r.name.starts_with("Synergy"))));
    }

    /// re756: moogles, chocobos and the named NPCs' own models are drawn
    /// with their owned model (Rosel, Taumila: shopkeepers whose look rows
    /// were Elvaan stand-ins), and the town gains its moogle-model rows.
    #[test]
    fn standard_models_of_the_model_table_are_drawn() {
        assert!(model_ids().len() > 150, "{}", model_ids().len());
        for m in [82, 86, 141, 142] {
            assert!(model_ids().contains(&m), "{m}");
        }
        // re828: the Survival Guide's model (2433) is drawn for the engine's
        // Survival Guides only (`SITE_MODELS`); the Home Point keeps its
        // crystal.
        assert!(!model_ids().contains(&51) && SITE_MODELS.contains(&2433));
        assert_eq!(drawn_model(0x010e_605a), Some(141)); // Rosel
        assert_eq!(drawn_model(0x010e_6035), Some(142)); // Taumila
        let equipped = area_npcs(230)
            .find(|r| matches!(r.look, LookKind::Equipped { .. }))
            .unwrap();
        assert_eq!(drawn_model(equipped.id), None);
        let chocobos = area_npcs(230).filter(|r| drawn_model(r.id) == Some(86));
        assert!(chocobos.count() >= 3);
        // The Mog House moogle is not placed at the town's origin.
        let mog = rows()
            .iter()
            .find(|r| r.zone == 231 && r.name == "Moogle" && r.position.z == 1.5)
            .unwrap();
        assert!(mog_house(mog) && !area_npcs(231).any(|r| r.id == mog.id));
        assert!(area_npcs(235).any(|r| r.name == "Moogle"));
    }

    /// re819: every Waypoint (Adoulin, its frontier, Lower Jeuno's) is drawn
    /// with LandSandBoat's Waypoint look and Seekers of Adoulin's markers
    /// with their invisible marker bodies; no town row is placed for those
    /// models (LandSandBoat's `???` rows stay unplaced).
    #[test]
    fn sites_and_markers_draw_their_own_looks() {
        for m in SITE_MODELS {
            assert!(model_ids().contains(&m), "{m}");
        }
        let waypoints: Vec<_> = rows()
            .iter()
            .filter(|r| r.name == "Waypoint" || r.name == "Proto-Waypoint")
            .collect();
        assert!(waypoints.len() >= 20);
        assert!(waypoints
            .iter()
            .all(|r| r.look == LookKind::Standard(WAYPOINT_LOOK)));
        let mut sites = 0;
        for s in crate::warp_network::sites() {
            if matches!(s.role, crate::warp_network::Role::Waypoint(_)) {
                assert_eq!(drawn_model(s.id), Some(WAYPOINT_LOOK), "{:#x}", s.id);
                sites += 1;
            }
        }
        // Western Adoulin 9, Eastern Adoulin 9, the frontier's.
        assert!(sites >= 22, "{sites}");
        // Eastern Adoulin's Statue of the Goddess.
        assert_eq!(site_model(0x0110_1080), Some(WAYPOINT_LOOK));
        let mut kinds = std::collections::BTreeSet::new();
        for m in crate::soa::markers() {
            let look = site_model(m.id).unwrap();
            kinds.insert(look);
            match m.kind {
                crate::soa::Kind::Fount | crate::soa::Kind::Locus => assert_eq!(look, MARKER_LOOK),
                crate::soa::Kind::Wildflower => assert_eq!(look, WILDFLOWER_LOOK),
                crate::soa::Kind::JeunoWaypoint => assert_eq!(look, WAYPOINT_LOOK),
            }
            // The invisible marker body draws nothing; the Waypoint its rig.
            assert_eq!(invisible_marker(m.id), look != WAYPOINT_LOOK);
            assert_eq!(drawn_model(m.id), (look == WAYPOINT_LOOK).then_some(look));
        }
        assert_eq!(kinds.len(), 3);
        // West Ronfaure's Geomagnetic Fount.
        assert!(invisible_marker(0x0106_42e7));
        assert!(!model_ids().contains(&MARKER_LOOK) && !model_ids().contains(&WILDFLOWER_LOOK));
        for zone in 0..1000u16 {
            assert!(area_npcs(zone).all(|r| !matches!(
                r.look,
                LookKind::Standard(m) if SITE_MODELS.contains(&m)
            )));
        }
        // A town `???` row is neither drawn nor an engine marker.
        assert!(rows()
            .iter()
            .any(|r| r.look == LookKind::Standard(MARKER_LOOK)
                && drawn_model(r.id).is_none()
                && !invisible_marker(r.id)));
    }

    /// re828: no engine object keeps the authored marker block: each has
    /// its LandSandBoat look's owned model or no body.
    #[test]
    fn engine_objects_draw_their_retail_look_or_no_body() {
        use crate::warp_network::Role;
        let mut counts = std::collections::BTreeMap::new();
        for s in crate::warp_network::sites() {
            let look = site_model(s.id);
            match s.role {
                Role::SurvivalGuide(_) => assert_eq!(look, Some(SURVIVAL_GUIDE_LOOK)),
                Role::Conflux(_) => assert_eq!(look, Some(CONFLUX_LOOK)),
                Role::Maw(_) | Role::AbysseaMaw(_) => {
                    assert!(look.is_some_and(|m| MAW_LOOKS.contains(&m)), "{:#x}", s.id)
                }
                Role::Waypoint(_) => assert_eq!(look, Some(WAYPOINT_LOOK)),
                _ => continue,
            }
            assert_eq!(drawn_model(s.id), look, "{:#x}", s.id);
            assert!(!invisible_marker(s.id));
            *counts
                .entry(
                    format!("{:?}", s.role)
                        .split('(')
                        .next()
                        .unwrap()
                        .to_string(),
                )
                .or_insert(0) += 1;
        }
        assert_eq!(counts.get("SurvivalGuide"), Some(&98), "{counts:?}");
        assert_eq!(counts.get("Conflux"), Some(&75), "{counts:?}");
        assert_eq!(
            counts.get("Maw").zip(counts.get("AbysseaMaw")),
            Some((&18, &18))
        );
        // The Crystal War markers: Rholont's model, Wyatt none, the rest no
        // body.
        let mut bodiless = 0;
        for zone in 80..=96 {
            for (r, _) in crate::crystal_war::markers(zone) {
                match r.actor {
                    crate::crystal_war::Actor::Rholont => {
                        assert_eq!(drawn_model(r.id), Some(RHOLONT_LOOK));
                    }
                    crate::crystal_war::Actor::Wyatt => {
                        assert!(drawn_model(r.id).is_none() && !invisible_marker(r.id));
                        // re833: race 0 is the client's Hume male (face
                        // 13: face 6, hair B; head, body, hands, legs 17).
                        let (body, look, armor) = appearance(r.id).unwrap();
                        assert_eq!(body, BodyKey::HumeMale);
                        assert_eq!((look.face(), look.hair()), (6, Hair::B));
                        assert_eq!(armor, [17, 17, 17, 17, 0]);
                    }
                    _ => {
                        assert!(invisible_marker(r.id), "{} {:#x}", r.name, r.id);
                        bodiless += 1;
                    }
                }
            }
        }
        // re847: and the eleven Price of Valor / Bonds That Never Die
        // markers; re906: and the Bastok route's five in these zones.
        assert_eq!(bodiless, 33);
        // Auction counters, the WotG doors, the mission tables' objects
        // (doors, portals; the runes have their models).
        for zone in 0..1000u16 {
            for r in crate::lsb_shops::auction_counters(zone) {
                assert!(invisible_marker(r.id));
            }
        }
        assert!(invisible_marker(crate::wotg::LION_SPRINGS));
        assert!(invisible_marker(crate::wotg::REINFORCED_GATEWAY));
        assert!(invisible_marker(crate::wotg::ARENA_GATEWAY));
        for t in crate::session_actors::REGISTRY {
            for (a, k) in t.actors.iter().zip(t.kinds) {
                if *k != crate::session_actors::SessionKind::Object {
                    continue;
                }
                match a.name {
                    "Rune of Release" => assert_eq!(drawn_model(a.id), Some(RUNE_OF_RELEASE_LOOK)),
                    "Rune of Transfer" => {
                        assert_eq!(drawn_model(a.id), Some(RUNE_OF_TRANSFER_LOOK))
                    }
                    _ => assert!(invisible_marker(a.id), "{} {:#x}", a.name, a.id),
                }
            }
        }
        for m in SITE_MODELS {
            assert!(model_ids().contains(&m), "{m}");
        }
    }

    #[test]
    fn warp_site_figures_wear_their_looks() {
        // re757: every overseer and teleporter has its LandSandBoat look.
        let figures: Vec<_> = crate::warp_network::sites()
            .iter()
            .filter(|s| {
                matches!(
                    s.role,
                    crate::warp_network::Role::Overseer(..)
                        | crate::warp_network::Role::Teleporter(_)
                )
            })
            .collect();
        assert!(figures.len() >= 50, "{}", figures.len());
        let mut armed = 0;
        for s in &figures {
            let (_, _, armor) = appearance(s.id).unwrap_or_else(|| panic!("{}", s.name));
            assert!(armor.iter().any(|a| *a != 0), "{}", s.name);
            // re761: their weapons come from the same look (re756's
            // `weapons` read only the npc-list rows).
            let w = weapons(s.id);
            assert!(w.iter().all(|(slot, m)| (6..=8).contains(slot) && *m != 0));
            armed += usize::from(!w.is_empty());
        }
        assert!(armed * 2 > figures.len(), "{armed} of {}", figures.len());
        // Jemmoquel, R.K. (Ronfaure's overseer): main model 250, no sub.
        let jemmoquel = figures
            .iter()
            .find(|s| s.name == "Jemmoquel, R.K.")
            .expect("Jemmoquel");
        assert_eq!(weapons(jemmoquel.id), vec![(6, 250)]);
        // Not a Home Point or a Survival Guide.
        let hp = crate::warp_network::sites()
            .iter()
            .find(|s| matches!(s.role, crate::warp_network::Role::HomePoint(_)))
            .unwrap();
        assert!(warp_look(hp.id).is_none());
    }

    #[test]
    fn equipped_looks_split_face_and_hair() {
        let r = area_npcs(230)
            .find(|r| matches!(r.look, LookKind::Equipped { face: 8, .. }))
            .unwrap();
        let (_, look, armor) = appearance(r.id).unwrap();
        assert_eq!((look.face(), look.hair()), (4, Hair::A));
        assert!(armor.iter().all(|m| *m < 0x1000));
        assert_eq!(talk_reach(r.id, r.position), TALK_REACH);
        assert_eq!(talk_reach(r.id, r.position + Vec3::X), 2.5);
        assert_eq!(talk_reach(0x7f00_0001, Vec3::ZERO), 2.5);
    }

    /// Nobody of a town stands twice at one spot, but the two Kupipis, Kaedes
    /// and Moogles are known doubles.
    #[test]
    fn nobody_stands_inside_their_own_double() {
        let near = |a: &Row, b: &Row| {
            a.name == b.name
                && a.zone == b.zone
                && a.position.distance(b.position) < 0.3
                && a.id != b.id
        };
        let mut wrong = Vec::new();
        for row in rows().iter().filter(|r| double_of(r.id).is_none()) {
            if row.name == "???"
                || invisible_marker(row.id)
                || row.look == LookKind::Standard(MARKER_LOOK)
            {
                continue;
            }
            for other in area_npcs(row.zone).filter(|o| near(row, o)) {
                if other.look != LookKind::Standard(MARKER_LOOK) {
                    wrong.push(format!("{} {:#x} {:#x}", row.name, row.id, other.id));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        for (double, shown) in DOUBLES {
            assert!(row(double).is_some(), "{double:#x}");
            assert!(area_npcs(((double >> 12) & 0xfff) as u16).all(|r| r.id != double));
            assert_ne!(double, shown);
        }
    }

    /// An entity only an event names has its own look: the model, the
    /// dressed body or the door LandSandBoat gives it.
    #[test]
    fn the_event_cast_has_its_own_looks() {
        // Iroha of the Rhapsodies opening and the Cardians of Port Windurst.
        assert_eq!(cast_model(0x0112_0236), Some(2449));
        assert_eq!(cast_model(0x010f_000f), Some(252));
        assert_eq!(cast_look(0x010f_c032), Some(CastLook::Door));
        assert!(cast_bodiless(0x010f_c032));
        assert_eq!(cast_model(0x010f_c032), None);
        // No row repeats what another table already says of the id.
        assert!(cast_ids().count() > 11_000);
        for id in cast_ids().filter(|id| row(*id).is_none()) {
            if let Some(CastLook::Body(look @ LookKind::Equipped { .. })) = cast_look(id) {
                assert!(
                    super::look(id).is_some_and(|l| l == look || event_look(id).is_some()),
                    "{id:#x}"
                );
            }
        }
    }
}
