//! The first Treasures of Aht Urhgan areas (checkpoint 28A): Aht Urhgan
//! Whitegate and Al Zahbi, admitted after Empyreal Paradox as landscapes with
//! a supported spawn, a typed walking link between them and a host-only ferry
//! from Mhaura (`toau-working-r1`).
//!
//! Al Zahbi is spawn-only. Aht Urhgan Whitegate is spawn-only in
//! `toau-working-r1` (28A) and, from `toau-working-r2` (28B), holds exactly
//! its mission residents [`WHITEGATE_RESIDENTS`] (Naja Salaheem and
//! Raillefal), Norg-style: owned identities and rows of the Whitegate name
//! table at authored placements on collision-supported ground. Both shapes
//! stay valid so the r1 stage keeps passing; only the resident shape carries
//! the missions (`toau_missions`). Adding the residents changes Whitegate's
//! population identity, so a journal that saved a visit to the r1 spawn-only
//! Whitegate does not continue on the r2 shape. No package has carried
//! Whitegate, so no published save holds such a visit. The bindings and
//! spawns follow the rules of [`crate::zilart_zones`]: each population is
//! bound to the zone's owned landscape and its own entity-name table (slot
//! 6720 + ordinal), with the authored spawn; any other actor is refused.
//!
//! Everything here is behind the exact `toau.rules` policy
//! (`content_policies::TOAU`). A catalog carrying either zone needs it, and
//! without it (every earlier catalog) nothing in this module is consulted:
//! no session actor is added, no page changes and no save field exists.
//!
//! Travel, all authored stand-ins on sampled collision floor (not decoded
//! retail zone lines or placements):
//! - [`Passage`]: Aht Urhgan Whitegate ↔ Al Zahbi on foot, both directions.
//!   BG-Wiki ("Al Zahbi", "Aht Urhgan Whitegate", structure only, fetched
//!   2026-11-04) lists them as neighbours, Whitegate on Al Zahbi's west side.
//!   The Whitegate end is the east edge of its eastern plaza; the Al Zahbi end
//!   is the dead end of the western moat bridge.
//! - [`Ferry`]: Mhaura ↔ Aht Urhgan Whitegate, host-only. BG-Wiki ("Mhaura":
//!   "Ship Bound for Port Al Zhabi in Whitegate"; "Aht Urhgan Whitegate":
//!   Ferry-Mhaura ticket and timer NPCs) puts the ferry pier in Whitegate, and
//!   the Whitegate capture shows the port with its anchor gates; Al Zahbi has
//!   no harbour. The ship zones themselves do not parse (`toau-scoping-r1`),
//!   so the crossing is a talk-triggered teleport (`crate::teleport`, the 27N
//!   mechanism): examining a session actor on an owned name-table row of the
//!   departure zone carries the player one way to the other pier, and walking
//!   either row is refused ([`ferry_blocker`]). The devices are session
//!   actors, so Mhaura's 84-area population and journals are unchanged.
//!
//! Checkpoint 28C adds Wajaom Woodlands and Bhaflau Thickets
//! ([`CHAPTER_ONE_ZONES`], each with exactly its field hostiles and, in
//! Bhaflau, Daswil), their walking links through Al Zahbi
//! ([`ChapterOnePassage`]) and the Runic Portal between Whitegate and the
//! Mamool Ja Staging Point ([`RunicPortal`], host-only like the ferry). A
//! catalog without them (`toau-working-r2`) stays valid
//! ([`validate_chapter_one`]).
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit};
use crate::zilart_zones::Hostile;
pub use crate::zilart_zones::Zone;
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

/// Aht Urhgan Whitegate, the Treasures of Aht Urhgan hub and ferry port.
pub const AHT_URHGAN_WHITEGATE: Zone = Zone {
    area: l::AHT_URHGAN_WHITEGATE,
    scene: l::AHT_URHGAN_WHITEGATE_SCENE,
    name: "Aht Urhgan Whitegate",
    stem: "whitegate",
    // FNV-1a of the owned entity-name table (slot 6770, ROM4/1/49.DAT).
    entity_source: 0x07d695fa0172bc5b,
    // The bake's exploration spawn, in the paved court beside the central
    // fountain plinth.
    spawn: Vec3::new(11.333336, 0., 1.3333579),
};
/// Al Zahbi, the walled district east of Whitegate.
pub const AL_ZAHBI: Zone = Zone {
    area: l::AL_ZAHBI,
    scene: l::AL_ZAHBI_SCENE,
    name: "Al Zahbi",
    stem: "alzahbi",
    // FNV-1a of the owned entity-name table (slot 6768, ROM4/1/47.DAT).
    entity_source: 0x1713696a577a45c2,
    // The bake's exploration spawn, at the foot of a stair in a paved court.
    spawn: Vec3::new(-38.984276, 0., -21.333464),
};
/// Registry order (`landscapes::VERIFIED` after Empyreal Paradox).
pub const ZONES: [Zone; 2] = [AHT_URHGAN_WHITEGATE, AL_ZAHBI];

/// Aht Urhgan Whitegate's Treasures of Aht Urhgan mission residents (28B).
/// Owned identities and rows of the Whitegate name table (slot 6770,
/// `ROM4/1/49.DAT`: Naja Salaheem is row 129, the first of her four rows;
/// Raillefal row 194). Placements are authored in the paved court east of the
/// spawn, on collision floor sampled from `toau-working-r1/whitegate.bin`;
/// BG-Wiki puts Naja upstairs at Salaheem's Sentinels (I-10), which is not
/// staged, so these are not retail positions.
pub const WHITEGATE_RESIDENTS: [crate::norg::Resident; 2] = [
    crate::norg::Resident {
        id: 0x0103208c,
        row: 129,
        name: "Naja Salaheem",
        home: Vec3::new(16., 0., 12.),
    },
    crate::norg::Resident {
        id: 0x010320cd,
        row: 194,
        name: "Raillefal",
        home: Vec3::new(16., 0., -6.),
    },
];

/// Mhaura (84-area working catalog), the ferry's far end.
pub const MHAURA_AREA: u16 = 249;
pub const MHAURA_SCENE: u64 = crate::support_magic::MHAURA;

/// Any admitted Aht Urhgan zone: [`ZONES`] (28A), [`CHAPTER_ONE_ZONES`]
/// (28C), `toau_chapter_two::ZONES` (28D), `toau_chapter_three::ZONES`
/// (28E), `toau_chapter_four::ZONES` (28F), `toau_chapter_five::ZONES`
/// (28G) or `toau_chapter_six::ZONES` (28H).
pub fn zone(area: u16) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(CHAPTER_ONE_ZONES)
        .chain(crate::toau_chapter_two::ZONES)
        .chain(crate::toau_chapter_three::ZONES)
        .chain(crate::toau_chapter_four::ZONES)
        .chain(crate::toau_chapter_five::ZONES)
        .chain(crate::toau_chapter_six::ZONES)
        .find(|z| z.area == area)
}
pub fn zone_by_scene(scene: u64) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(CHAPTER_ONE_ZONES)
        .chain(crate::toau_chapter_two::ZONES)
        .chain(crate::toau_chapter_three::ZONES)
        .chain(crate::toau_chapter_four::ZONES)
        .chain(crate::toau_chapter_five::ZONES)
        .chain(crate::toau_chapter_six::ZONES)
        .find(|z| z.scene == scene)
}

/// An Aht Urhgan area is admitted bound to its verified landscape and its own
/// owned name table, with the authored spawn: spawn-only, or (Aht Urhgan
/// Whitegate only) exactly its mission residents.
pub fn validate_population(area: &crate::area::Definition) -> Result<(), String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let area = &crate::field_spawns::base(area)?;
    let binding = area.binding();
    let zone = zone(binding.area_ordinal).ok_or("Area is not an admitted Aht Urhgan zone")?;
    if binding.scene != zone.scene
        || binding.entity_slot != zone.entity_slot()
        || binding.entity_source != zone.entity_source
    {
        return Err(format!(
            "{} population is bound to another landscape or name table",
            zone.name
        ));
    }
    crate::landscapes::validate(area)?;
    if CHAPTER_ONE_ZONES.contains(&zone) {
        validate_chapter_one_population(area, zone)?;
    } else if crate::toau_chapter_two::ZONES.contains(&zone) {
        crate::toau_chapter_two::validate_population(area, zone)?;
    } else if crate::toau_chapter_three::ZONES.contains(&zone) {
        crate::toau_chapter_three::validate_population(area, zone)?;
    } else if crate::toau_chapter_four::ZONES.contains(&zone) {
        crate::toau_chapter_four::validate_population(area, zone)?;
    } else if crate::toau_chapter_five::ZONES.contains(&zone) {
        crate::toau_chapter_five::validate_population(area, zone)?;
    } else if crate::toau_chapter_six::ZONES.contains(&zone) {
        crate::toau_chapter_six::validate_population(area, zone)?;
    } else if !area.actors().is_empty() {
        if zone.area != AHT_URHGAN_WHITEGATE.area {
            return Err(format!("{} population must be spawn-only", zone.name));
        }
        validate_residents(area, zone)?;
    }
    match area.spawn() {
        Some(s) if s.x == zone.spawn.x && s.z == zone.spawn.z => Ok(()),
        _ => Err(format!(
            "{} spawn differs from its authored entry",
            zone.name
        )),
    }
}

fn validate_residents(area: &crate::area::Definition, zone: Zone) -> Result<(), String> {
    if area.actors().len() != WHITEGATE_RESIDENTS.len() {
        return Err(format!(
            "{} population must be spawn-only or exactly its mission residents",
            zone.name
        ));
    }
    for r in WHITEGATE_RESIDENTS {
        let a = area
            .actor(r.id)
            .ok_or("Aht Urhgan Whitegate resident is absent")?;
        if a.source_row != r.row
            || a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || area.actor_binding(r.id) != area.binding()
        {
            return Err(format!(
                "Aht Urhgan Whitegate resident {:#010x} has an unknown owned identity/source/role/placement",
                r.id
            ));
        }
    }
    Ok(())
}

/// Whether `area` is Aht Urhgan Whitegate with its mission residents placed
/// (the shape the Treasures of Aht Urhgan missions require, 28B).
pub fn whitegate_residents_placed(area: &crate::area::Definition) -> bool {
    // Beside the pack's own rows a zone may hold its field spawns.
    let stripped = crate::field_spawns::base(area);
    let area = stripped.as_ref().unwrap_or(area);
    area.binding().area_ordinal == AHT_URHGAN_WHITEGATE.area
        && !area.actors().is_empty()
        && validate_population(area).is_ok()
}

/// Whether a catalog of the 28A shape ([`validate_catalog`]) also carries the
/// 28B mission residents in its one Whitegate. `Ok(false)` for the
/// spawn-only Whitegate or a catalog without the zones.
pub fn missions_in(populations: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let populations = &crate::field_spawns::bases(populations)?;
    if !validate_catalog(populations)? {
        return Ok(false);
    }
    Ok(populations
        .iter()
        .any(|p| p.binding().scene == AHT_URHGAN_WHITEGATE.scene && whitegate_residents_placed(p)))
}

/// Whether a catalog carries the 28A shape: both zones exactly once (each
/// admitted by [`validate_population`]: spawn-only, or Whitegate with its
/// 28B residents) and Mhaura exactly once. `Ok(false)`
/// when it carries neither zone; a partial shape is refused.
pub fn validate_catalog(populations: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let populations = &crate::field_spawns::bases(populations)?;
    let mut found = 0;
    for z in ZONES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == z.area || p.binding().scene == z.scene)
            .collect::<Vec<_>>();
        match hosts.as_slice() {
            [] => {}
            [one] => {
                validate_population(one)?;
                found += 1;
            }
            _ => return Err(format!("{} must be in the catalog once", z.name)),
        }
    }
    if found == 0 {
        return Ok(false);
    }
    if found != ZONES.len() {
        return Err("Aht Urhgan Whitegate and Al Zahbi are admitted together".into());
    }
    let mhaura = populations
        .iter()
        .filter(|p| p.binding().area_ordinal == MHAURA_AREA && p.binding().scene == MHAURA_SCENE)
        .count();
    if mhaura != 1 {
        return Err("The Aht Urhgan ferry needs one Mhaura area".into());
    }
    Ok(true)
}

/// Offline typed walking passages, both directions of the Whitegate ↔ Al
/// Zahbi link (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    WhitegateToAlZahbi,
    AlZahbiToWhitegate,
}
impl Passage {
    pub const ALL: [Self; 2] = [Self::WhitegateToAlZahbi, Self::AlZahbiToWhitegate];
    fn source(self) -> Zone {
        match self {
            Self::WhitegateToAlZahbi => AHT_URHGAN_WHITEGATE,
            Self::AlZahbiToWhitegate => AL_ZAHBI,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::WhitegateToAlZahbi => Self::AlZahbiToWhitegate,
            Self::AlZahbiToWhitegate => Self::WhitegateToAlZahbi,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // East edge of Whitegate's eastern plaza (floor y=2), walking +X.
            // Arrival a step inside Al Zahbi's western moat bridge, facing
            // north along it, back toward the district.
            Self::WhitegateToAlZahbi => Exit {
                axis: Axis::X,
                plane: 146.,
                outward: 1.,
                lateral: [-6., 6.],
                height: [1., 3.],
                arrival: Vec3::new(-128., -2., 56.),
                heading: 0.,
                yaw: 0.,
            },
            // The dead end of Al Zahbi's western moat bridge (floor y=-2),
            // walking -X. Arrival on Whitegate's eastern plaza, facing west.
            Self::AlZahbiToWhitegate => Exit {
                axis: Axis::X,
                plane: -142.,
                outward: -1.,
                lateral: [46., 50.],
                height: [-3., -1.],
                arrival: Vec3::new(136., 2., 0.),
                heading: -FRAC_PI_2,
                yaw: -FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The Mhaura ↔ Aht Urhgan Whitegate ferry, both directions: host-only typed
/// passages taken by examining their device ([`FERRY_DEVICES`]), never on
/// foot (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ferry {
    MhauraToWhitegate,
    WhitegateToMhaura,
}
impl Ferry {
    pub const ALL: [Self; 2] = [Self::MhauraToWhitegate, Self::WhitegateToMhaura];
    pub fn source_area(self) -> u16 {
        match self {
            Self::MhauraToWhitegate => MHAURA_AREA,
            Self::WhitegateToMhaura => AHT_URHGAN_WHITEGATE.area,
        }
    }
    pub fn source_scene(self) -> u64 {
        match self {
            Self::MhauraToWhitegate => MHAURA_SCENE,
            Self::WhitegateToMhaura => AHT_URHGAN_WHITEGATE.scene,
        }
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::MhauraToWhitegate => Self::WhitegateToMhaura,
            Self::WhitegateToMhaura => Self::MhauraToWhitegate,
        }
    }
    /// Ferry rows touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // The foot of Mhaura's dock gangway (floor y≈2.75), walking -Z
            // toward the water. Arrival on Whitegate's south pier inside the
            // anchor gate (floor y=0), facing north into the port.
            Self::MhauraToWhitegate => Exit {
                axis: Axis::Z,
                plane: 11.5,
                outward: -1.,
                lateral: [7., 9.],
                height: [1.75, 3.75],
                arrival: Vec3::new(-13., 0., -112.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // The seaward end of Whitegate's south pier (floor y=0), walking
            // -Z. Arrival on Mhaura's dock platform (floor y=4), facing north
            // into the town.
            Self::WhitegateToMhaura => Exit {
                axis: Axis::Z,
                plane: -122.,
                outward: -1.,
                lateral: [-20., -4.],
                height: [-1., 1.],
                arrival: Vec3::new(14., 4., 26.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The ferry devices, session actors the authority adds with `toau.rules`,
/// in [`Ferry::ALL`] order. Owned identities and rows of each zone's own
/// entity-name table:
/// - Dieh Yamilsiah (Mhaura row 57, `0x010f903a`). BG-Wiki ("Mhaura",
///   "Dieh Yamilsiah") places her alone at H-10, by the docks, as the ferry
///   timer NPC (its page names the Selbina route). No owned Mhaura row names
///   an Aht Urhgan ferry attendant, so she is an authored STAND-IN for the
///   Aht Urhgan boarding.
/// - Tazhaal (Whitegate row 10, `0x01032010`), listed by BG-Wiki ("Aht
///   Urhgan Whitegate") as a Ferry-Mhaura ticket NPC.
///
/// Each stands beside the arrival of the ferry that brings travellers back,
/// on collision floor sampled from the bundles (Mhaura's
/// `sandoria-rankten-candidate-v64-wave-e-puppetmaster-r4/mhaura-raw.bin`,
/// Whitegate's `whitegate-candidate-r1/whitegate-raw.bin`). Not decoded
/// retail placements.
pub const FERRY_DEVICES: [SessionActor; 2] = [
    SessionActor {
        scene: MHAURA_SCENE,
        area: MHAURA_AREA,
        id: 0x010f903a,
        row: 57,
        name: "Dieh Yamilsiah",
        home: Vec3::new(14., 4., 30.),
    },
    SessionActor {
        scene: AHT_URHGAN_WHITEGATE.scene,
        area: AHT_URHGAN_WHITEGATE.area,
        id: 0x01032010,
        row: 10,
        name: "Tazhaal",
        home: Vec3::new(-8., 0., -110.),
    },
];
/// The device that takes ferry `f`.
pub fn ferry_device(f: Ferry) -> SessionActor {
    match f {
        Ferry::MhauraToWhitegate => FERRY_DEVICES[0],
        Ferry::WhitegateToMhaura => FERRY_DEVICES[1],
    }
}
/// The ferry whose device `actor` of `scene` is.
pub fn ferry_passage(scene: u64, actor: u32) -> Option<Ferry> {
    Ferry::ALL
        .into_iter()
        .find(|f| ferry_device(*f).scene == scene && ferry_device(*f).id == actor)
}
/// The teleport request for examining device `device` (`home`) of ferry `f`:
/// one way to the row's arrival on the other pier.
pub fn ferry_request(f: Ferry, device: u32, home: Vec3) -> crate::teleport::Request {
    crate::teleport::Request {
        scene: f.source_scene(),
        device,
        home,
        destination: f.destination_scene(),
        row: f.row(),
    }
}
/// What a ferry device says: it boards an eligible traveller (a career with a
/// nation campaign) and turns anyone else away.
pub fn ferry_pages(f: Ferry, eligible: bool) -> Vec<String> {
    let line = match (f, eligible) {
        (Ferry::MhauraToWhitegate, true) => {
            "Dieh Yamilsiah: \"The ship for Aht Urhgan is boarding. I'll see you aboard for Port Al Zahbi in Whitegate.\""
        }
        (Ferry::WhitegateToMhaura, true) => {
            "Tazhaal: \"The ship for Mhaura is boarding. Your passage is in order; step aboard.\""
        }
        (Ferry::MhauraToWhitegate, false) => {
            "Dieh Yamilsiah: \"Passage to Aht Urhgan is for adventurers sworn to a nation's campaign.\""
        }
        (Ferry::WhitegateToMhaura, false) => {
            "Tazhaal: \"Passage to Mhaura is for adventurers sworn to a nation's campaign.\""
        }
    };
    vec![line.to_owned()]
}
/// Walking either ferry row is always refused: the ferry is taken only at
/// its device. Rows of every other passage are never refused here.
pub fn ferry_blocker(source: u64, destination: u64) -> Option<&'static str> {
    let f = Ferry::ALL
        .into_iter()
        .find(|f| f.source_scene() == source && f.destination_scene() == destination)?;
    Some(match f {
        Ferry::MhauraToWhitegate => {
            "The gangway ends at open water. Speak to Dieh Yamilsiah to board the ship for Aht Urhgan."
        }
        Ferry::WhitegateToMhaura => {
            "The pier ends at open water. Speak to Tazhaal to board the ship for Mhaura."
        }
    })
}
/// The ferry devices' authored rows, checked whenever the policy is on: one
/// per ferry, in its departure zone, in that zone's owned identity range,
/// apart from each other, from both piers' arrivals (3 m) and clear of every
/// walking plane of its zone, so a traveller reaching for one is never
/// turned back first.
pub fn validate_ferries() -> Result<(), String> {
    for (f, name) in Ferry::ALL.into_iter().zip(["Dieh Yamilsiah", "Tazhaal"]) {
        let d = ferry_device(f);
        if d.scene != f.source_scene()
            || d.area != f.source_area()
            || d.name != name
            || (d.id >> 12) != (0x01000 | u32::from(d.area))
            || ferry_passage(d.scene, d.id) != Some(f)
        {
            return Err(format!("Ferry device {} drifted from its ferry", d.name));
        }
        for e in Ferry::ALL
            .into_iter()
            .filter(|g| g.destination_scene() == d.scene)
        {
            if e.exit().arrival.distance(d.home) < 3. {
                return Err(format!("Ferry device {} crowds an arrival", d.name));
            }
        }
        let planes = Ferry::ALL
            .into_iter()
            .filter(|g| g.source_scene() == d.scene)
            .map(Ferry::exit)
            .chain(
                Passage::ALL
                    .into_iter()
                    .filter(|p| p.source_scene() == d.scene)
                    .map(Passage::exit),
            );
        for e in planes {
            let (along, across) = match e.axis {
                Axis::X => (d.home.x, d.home.z),
                Axis::Z => (d.home.z, d.home.x),
            };
            let window = across >= e.lateral[0] - 1. && across <= e.lateral[1] + 1.;
            if window && (along - e.plane).abs() < 4. {
                return Err(format!("Ferry device {} stands on a walking plane", d.name));
            }
        }
    }
    if FERRY_DEVICES[0].home.distance(FERRY_DEVICES[1].home) < 3.
        && FERRY_DEVICES[0].scene == FERRY_DEVICES[1].scene
    {
        return Err("Ferry devices overlap".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Checkpoint 28C: Wajaom Woodlands, Bhaflau Thickets and the Runic Portal.
// ---------------------------------------------------------------------------

/// Wajaom Woodlands (ordinal 51), owned `ROM4/1/99.DAT`, a later patch file
/// (today's client geometry).
pub const WAJAOM_WOODLANDS: Zone = Zone {
    area: l::WAJAOM_WOODLANDS,
    scene: l::WAJAOM_WOODLANDS_SCENE,
    name: "Wajaom Woodlands",
    stem: "wajaom",
    // FNV-1a of the owned entity-name table (slot 6771, ROM4/1/50.DAT).
    entity_source: 0x234469aed39c9792,
    // The bake's exploration spawn, in a sunken forest trail.
    spawn: Vec3::new(1.3333308, 15.5, -61.333298),
};
/// Bhaflau Thickets (ordinal 52), owned `ROM4/7/55.DAT`, a later patch file.
pub const BHAFLAU_THICKETS: Zone = Zone {
    area: l::BHAFLAU_THICKETS,
    scene: l::BHAFLAU_THICKETS_SCENE,
    name: "Bhaflau Thickets",
    stem: "bhaflau",
    // FNV-1a of the owned entity-name table (slot 6772, ROM4/1/51.DAT).
    entity_source: 0x9d7b42ddc6b72758,
    // The bake's exploration spawn, on the northern plateau.
    spawn: Vec3::new(14.333304, 26.166666, 44.75001),
};
/// Registry order (`landscapes::VERIFIED` after Al Zahbi); kept apart from
/// [`ZONES`] so the 28A/28B catalogs (`toau-working-r1`/`r2`) stay valid.
pub const CHAPTER_ONE_ZONES: [Zone; 2] = [WAJAOM_WOODLANDS, BHAFLAU_THICKETS];

/// Owned creature rigs of the second monster block (slots 51795-52290,
/// `toau-scoping-r1`), converted with `creature_cache` and confirmed by
/// preview (`toau-ch1-candidate-r1/rig-previews.png`): (identity, stage file,
/// candidate file, owned DAT, conversion mode).
pub const MAMOOL_JA_MODEL: u64 = 0x465ca41447835120;
pub const MARID_MODEL: u64 = 0x8f5148b608dd730a;
pub const COLIBRI_MODEL: u64 = 0x02551814af6c2757;
pub const RIGS: [(u64, &str, &str, &str, &str); 3] = [
    // Slot 51895 [liza], image `lizardma`: a tailed lizard-man warrior.
    (
        MAMOOL_JA_MODEL,
        "models/mamool-ja.creature",
        "mamool-ja-51895.creature",
        "ROM4/7/124.DAT",
        "owned-hidden-defeat",
    ),
    // Slot 52033 [elep], images `ele1`/`ele2`: a tusked, shaggy elephant.
    (
        MARID_MODEL,
        "models/marid.creature",
        "marid-52033.creature",
        "ROM/258/93.DAT",
        "owned",
    ),
    // Slot 52015 [coli], image `coriburi`: a long-tailed hummingbird.
    (
        COLIBRI_MODEL,
        "models/colibri.creature",
        "colibri-52015.creature",
        "ROM/301/113.DAT",
        "owned-hidden-defeat",
    ),
];
const fn field(id: u32, name: &'static str, enemy: u32, home: Vec3, model: u64) -> Hostile {
    Hostile {
        id,
        row: id & 0xfff,
        name,
        enemy,
        home,
        model,
    }
}
/// Wajaom Woodlands field hostiles (28C): exact owned identities and names
/// from its own name table, bound to `toau-enemies.txt` (authored levels,
/// EXP and gil, not retail), on the owned rigs above. Placements are authored
/// along the sunken trails on collision-supported ground, clear of the spawn
/// and every passage end; not retail spawn points.
pub const WAJAOM_HOSTILES: [Hostile; 3] = [
    field(
        0x010330fb,
        "Mamool Ja Bounder",
        3600,
        Vec3::new(-30., 15.9, -88.),
        MAMOOL_JA_MODEL,
    ),
    field(
        0x01033020,
        "Marid",
        3601,
        Vec3::new(30., 15.75, 40.),
        MARID_MODEL,
    ),
    field(
        0x0103300b,
        "Lesser Colibri",
        3602,
        Vec3::new(-8., 15.75, -80.),
        COLIBRI_MODEL,
    ),
];
/// Bhaflau Thickets field hostiles (28C), in the southern reaches around the
/// Mamool Ja Staging Point, on the owned rigs; authored placements.
pub const BHAFLAU_HOSTILES: [Hostile; 4] = [
    field(
        0x010340b2,
        "Mamool Ja Stabler",
        3603,
        Vec3::new(-160., 16., -600.),
        MAMOOL_JA_MODEL,
    ),
    field(
        0x010340bc,
        "Mamool Ja Pikeman",
        3604,
        Vec3::new(-136., 15.5, -724.),
        MAMOOL_JA_MODEL,
    ),
    field(
        0x01034058,
        "Marid",
        3605,
        Vec3::new(-130., 15.75, -600.),
        MARID_MODEL,
    ),
    field(
        0x0103405c,
        "Colibri",
        3606,
        Vec3::new(-170., 17.25, -740.),
        COLIBRI_MODEL,
    ),
];
/// The field hostiles of a [`CHAPTER_ONE_ZONES`] zone.
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::WAJAOM_WOODLANDS => &WAJAOM_HOSTILES,
        l::BHAFLAU_THICKETS => &BHAFLAU_HOSTILES,
        _ => &[],
    }
}
/// Bhaflau Thickets' resident (28C), Norg-style: Daswil (row 385,
/// `0x0103418b`), listed by BG-Wiki ("Bhaflau Thickets") as the Assault
/// Personnel of the Mamool Ja Staging Point, takes the Immortal Sentries
/// delivery. Authored placement on the level ground between the staging
/// point's two tents, above its hollow, on collision floor sampled from the
/// candidate bake.
pub const BHAFLAU_RESIDENTS: [crate::norg::Resident; 1] = [crate::norg::Resident {
    id: 0x0103418b,
    row: 385,
    name: "Daswil",
    home: Vec3::new(-214., 11.5, -788.),
}];
/// The residents of a [`CHAPTER_ONE_ZONES`] zone.
pub fn chapter_one_residents(area: u16) -> &'static [crate::norg::Resident] {
    if area == l::BHAFLAU_THICKETS {
        &BHAFLAU_RESIDENTS
    } else {
        &[]
    }
}
const ENEMY_SOURCE: &str = include_str!("../content/campaign/toau-enemies.txt");
/// Authored enemy rows for the field hostiles, appended to `enemies::builtin`.
pub fn enemy_source() -> &'static str {
    ENEMY_SOURCE
}

/// A Wajaom Woodlands or Bhaflau Thickets population: exactly its residents
/// (interactable) and field hostiles, each with its owned identity, row,
/// name and authored placement, bound to the zone's own table.
fn validate_chapter_one_population(
    area: &crate::area::Definition,
    zone: Zone,
) -> Result<(), String> {
    let residents = chapter_one_residents(zone.area);
    let hostiles = field_hostiles(zone.area);
    if area.actors().len() != residents.len() + hostiles.len() {
        return Err(format!(
            "{} population must hold exactly its residents and field hostiles",
            zone.name
        ));
    }
    let expected = residents
        .iter()
        .map(|r| (r.id, r.row, r.name, r.home, crate::area::Role::Interactable))
        .chain(
            hostiles
                .iter()
                .map(|h| (h.id, h.row, h.name, h.home, crate::area::Role::Hostile)),
        );
    for (id, row, name, home, role) in expected {
        let a = area
            .actor(id)
            .ok_or_else(|| format!("{} lacks {name}", zone.name))?;
        if a.source_row != row
            || a.name != name
            || a.role != role
            || a.home.x != home.x
            || a.home.z != home.z
            || area.actor_binding(id) != area.binding()
        {
            return Err(format!(
                "{} actor {id:#010x} has an unknown owned identity/source/role/placement",
                zone.name
            ));
        }
    }
    Ok(())
}

/// Whether a catalog carries the 28C zones: `Ok(false)` without either
/// (`toau-working-r2` and earlier, where the line stops at Immortal
/// Sentries), `Ok(true)` with both exactly once in their exact populations
/// beside the 28A/28B shape, an error for anything in between.
pub fn validate_chapter_one(populations: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let populations = &crate::field_spawns::bases(populations)?;
    let mut found = 0;
    for z in CHAPTER_ONE_ZONES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == z.area || p.binding().scene == z.scene)
            .collect::<Vec<_>>();
        match hosts.as_slice() {
            [] => {}
            [one] => {
                validate_population(one)?;
                found += 1;
            }
            _ => return Err(format!("{} must be in the catalog once", z.name)),
        }
    }
    match found {
        0 => Ok(false),
        2 if validate_catalog(populations)? => Ok(true),
        2 => Err("Wajaom Woodlands and Bhaflau Thickets need Aht Urhgan Whitegate and Al Zahbi".into()),
        _ => Err(
            "Wajaom Woodlands and Bhaflau Thickets are admitted together, or neither; preserve saves"
                .into(),
        ),
    }
}

/// Offline typed walking passages of the 28C zones, both directions of each
/// link. BG-Wiki ("Al Zahbi", "Wajaom Woodlands", "Bhaflau Thickets",
/// structure only, fetched 2026-11-04) lists Al Zahbi beside both, and
/// Wajaom beside Bhaflau; Whitegate's only on-foot neighbour is Al Zahbi.
/// Every end is an authored stand-in on sampled collision floor (not a
/// decoded retail zone line):
/// - Al Zahbi's north rampart walk (y 6) ↔ the dead-end tunnel at the north
///   tip of Bhaflau's southern reaches (y 4), which holds the Mamool Ja
///   Staging Point.
/// - Al Zahbi's south rampart walk (y 6) ↔ Wajaom's sunken trail south of
///   its spawn (y 16).
/// - Wajaom's trail north of the spawn (y 16) ↔ the southern rim of
///   Bhaflau's northern plateau (y 24).
///
/// Bhaflau's northern plateau and southern reaches are separate collision
/// areas in the owned geometry; each is reached by its own passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChapterOnePassage {
    AlZahbiToBhaflau,
    BhaflauToAlZahbi,
    AlZahbiToWajaom,
    WajaomToAlZahbi,
    WajaomToBhaflau,
    BhaflauToWajaom,
}
impl ChapterOnePassage {
    pub const ALL: [Self; 6] = [
        Self::AlZahbiToBhaflau,
        Self::BhaflauToAlZahbi,
        Self::AlZahbiToWajaom,
        Self::WajaomToAlZahbi,
        Self::WajaomToBhaflau,
        Self::BhaflauToWajaom,
    ];
    fn source(self) -> Zone {
        match self {
            Self::AlZahbiToBhaflau | Self::AlZahbiToWajaom => AL_ZAHBI,
            Self::BhaflauToAlZahbi | Self::BhaflauToWajaom => BHAFLAU_THICKETS,
            Self::WajaomToAlZahbi | Self::WajaomToBhaflau => WAJAOM_WOODLANDS,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::AlZahbiToBhaflau => Self::BhaflauToAlZahbi,
            Self::BhaflauToAlZahbi => Self::AlZahbiToBhaflau,
            Self::AlZahbiToWajaom => Self::WajaomToAlZahbi,
            Self::WajaomToAlZahbi => Self::AlZahbiToWajaom,
            Self::WajaomToBhaflau => Self::BhaflauToWajaom,
            Self::BhaflauToWajaom => Self::WajaomToBhaflau,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        use std::f32::consts::PI;
        match self {
            // Al Zahbi's north rampart walk (floor y=6), walking +Z. Arrival
            // in Bhaflau's tunnel (floor y=4), facing south into the reaches.
            Self::AlZahbiToBhaflau => Exit {
                axis: Axis::Z,
                plane: 148.,
                outward: 1.,
                lateral: [30., 64.],
                height: [5., 7.],
                arrival: Vec3::new(-100., 4., -436.),
                heading: PI,
                yaw: PI,
            },
            // The dead end of Bhaflau's tunnel (floor y=4), walking +X.
            // Arrival on Al Zahbi's north rampart walk, facing south.
            Self::BhaflauToAlZahbi => Exit {
                axis: Axis::X,
                plane: -83.,
                outward: 1.,
                lateral: [-423., -415.],
                height: [2.5, 5.5],
                arrival: Vec3::new(64., 6., 139.),
                heading: PI,
                yaw: PI,
            },
            // Al Zahbi's south rampart walk (floor y=6), walking -Z. Arrival
            // on Wajaom's trail, facing north toward the spawn.
            Self::AlZahbiToWajaom => Exit {
                axis: Axis::Z,
                plane: -148.,
                outward: -1.,
                lateral: [-56., -40.],
                height: [5., 7.],
                arrival: Vec3::new(-36., 15.5, -100.),
                heading: 0.,
                yaw: 0.,
            },
            // Wajaom's trail south of the spawn (floor y≈16), walking -Z.
            // Arrival on Al Zahbi's south rampart walk, facing north.
            Self::WajaomToAlZahbi => Exit {
                axis: Axis::Z,
                plane: -110.,
                outward: -1.,
                lateral: [-42., -31.],
                height: [14.5, 17.5],
                arrival: Vec3::new(-56., 6., -137.),
                heading: 0.,
                yaw: 0.,
            },
            // Wajaom's trail north of the spawn (floor y≈16), walking +Z.
            // Arrival on Bhaflau's northern plateau, facing north.
            Self::WajaomToBhaflau => Exit {
                axis: Axis::Z,
                plane: -12.,
                outward: 1.,
                lateral: [-7., 13.],
                height: [14.5, 17.],
                arrival: Vec3::new(-26., 26., 52.),
                heading: 0.,
                yaw: 0.,
            },
            // The southern rim of Bhaflau's northern plateau (floor y≈24),
            // walking -Z. Arrival on Wajaom's trail, facing south.
            Self::BhaflauToWajaom => Exit {
                axis: Axis::Z,
                plane: 41.5,
                outward: -1.,
                lateral: [-40., -10.],
                height: [22., 26.],
                arrival: Vec3::new(2., 15.75, -28.),
                heading: PI,
                yaw: PI,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The Runic Portal teleports (28C), both directions: Aht Urhgan
/// Whitegate's Runic Portal ↔ the Runic Portal of the Mamool Ja Staging
/// Point in Bhaflau Thickets. Host-only typed passages taken by examining
/// their device ([`RUNIC_PORTALS`], the 27N mechanism), never on foot
/// ([`portal_blocker`]). BG-Wiki ("Immortal Sentries", structure only,
/// fetched 2026-11-04): the delivery is made on foot, the staging point's
/// portal carries the mercenary back to Whitegate, and the mission unlocks
/// the Runic Portal; so both answer once Immortal Sentries is complete
/// ([`portal_open`]). Only the Mamool Ja Staging Point exists in this world,
/// so Whitegate's portal leads there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunicPortal {
    WhitegateToBhaflau,
    BhaflauToWhitegate,
}
impl RunicPortal {
    pub const ALL: [Self; 2] = [Self::WhitegateToBhaflau, Self::BhaflauToWhitegate];
    fn source(self) -> Zone {
        match self {
            Self::WhitegateToBhaflau => AHT_URHGAN_WHITEGATE,
            Self::BhaflauToWhitegate => BHAFLAU_THICKETS,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::WhitegateToBhaflau => Self::BhaflauToWhitegate,
            Self::BhaflauToWhitegate => Self::WhitegateToBhaflau,
        }
    }
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    /// Each row's plane is a short segment 3 m behind its device (walking
    /// into the portal is refused); the arrival is beside the other device.
    pub fn exit(self) -> Exit {
        match self {
            // Behind Whitegate's portal (floor y=0), walking +Z. Arrival in
            // the staging point's hollow, facing east (re730: away from the
            // portal).
            Self::WhitegateToBhaflau => Exit {
                axis: Axis::Z,
                plane: 17.,
                outward: 1.,
                lateral: [110.5, 113.5],
                height: [-1., 1.5],
                arrival: Vec3::new(-198., 8., -802.),
                heading: std::f32::consts::FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // Behind the staging point's portal (floor y≈8.5), walking -X.
            // Arrival on Whitegate's eastern square, facing west.
            Self::BhaflauToWhitegate => Exit {
                axis: Axis::X,
                plane: -207.,
                outward: -1.,
                lateral: [-799.5, -796.5],
                height: [7., 10.],
                arrival: Vec3::new(106., 0., 10.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
        }
    }
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}
/// The Runic Portal devices, session actors the authority adds with the
/// 28C capability, in [`RunicPortal::ALL`] order. Owned identities and rows
/// of each zone's own name table: Whitegate's Runic Portal (row 49,
/// `0x0103203c`) and the staging point's Runic Portal (Bhaflau row 373,
/// `0x0103417e`). Each stands beside the arrival of the portal back, on
/// collision floor sampled from the bundles; not decoded retail placements
/// (BG-Wiki puts Whitegate's portal at L-8).
pub const RUNIC_PORTALS: [SessionActor; 2] = [
    SessionActor {
        scene: AHT_URHGAN_WHITEGATE.scene,
        area: AHT_URHGAN_WHITEGATE.area,
        id: 0x0103203c,
        row: 49,
        name: "Runic Portal",
        home: Vec3::new(112., 0., 14.),
    },
    SessionActor {
        scene: BHAFLAU_THICKETS.scene,
        area: BHAFLAU_THICKETS.area,
        id: 0x0103417e,
        row: 373,
        name: "Runic Portal",
        home: Vec3::new(-204., 8., -798.),
    },
];
pub fn portal_device(p: RunicPortal) -> SessionActor {
    match p {
        RunicPortal::WhitegateToBhaflau => RUNIC_PORTALS[0],
        RunicPortal::BhaflauToWhitegate => RUNIC_PORTALS[1],
    }
}
/// The portal whose device `actor` of `scene` is.
pub fn portal_passage(scene: u64, actor: u32) -> Option<RunicPortal> {
    RunicPortal::ALL
        .into_iter()
        .find(|p| portal_device(*p).scene == scene && portal_device(*p).id == actor)
}
pub fn portal_request(p: RunicPortal, device: u32, home: Vec3) -> crate::teleport::Request {
    crate::teleport::Request {
        scene: p.source_scene(),
        device,
        home,
        destination: p.destination_scene(),
        row: p.row(),
    }
}
/// Whether the Runic Portals answer: once Immortal Sentries is complete.
pub fn portal_open(completed: u8) -> bool {
    completed > crate::mission_line::IMMORTAL_SENTRIES
}
/// What a Runic Portal says: it carries an eligible mercenary once the
/// delivery is made, and otherwise says why not.
pub fn portal_pages(p: RunicPortal, open: bool, eligible: bool) -> Vec<String> {
    let line = match (p, eligible, open) {
        (_, false, _) => "The Runic Portal does not respond. Only a sworn adventurer with a nation's campaign may use it.",
        (RunicPortal::WhitegateToBhaflau, true, true) => {
            "The Runic Portal glows. It will carry you to the Mamool Ja Staging Point."
        }
        (RunicPortal::BhaflauToWhitegate, true, true) => {
            "The Runic Portal glows. It will carry you back to Aht Urhgan Whitegate."
        }
        (RunicPortal::WhitegateToBhaflau, true, false) => {
            "The Runic Portal is sealed to you. Deliver Salaheem's supplies to the Immortals at a Staging Point on foot first."
        }
        (RunicPortal::BhaflauToWhitegate, true, false) => {
            "The Runic Portal is sealed to you. Make your delivery to Daswil first."
        }
    };
    vec![line.to_owned()]
}
/// Walking either portal row is always refused: the portal is taken only by
/// examining it. Rows of every other passage are never refused here.
pub fn portal_blocker(source: u64, destination: u64) -> Option<&'static str> {
    RunicPortal::ALL
        .into_iter()
        .any(|p| p.source_scene() == source && p.destination_scene() == destination)
        .then_some("The Runic Portal is examined, not walked through.")
}
/// The portal devices' authored rows: one per portal, in its departure
/// zone, in that zone's owned identity range, within 8 m of the arrival of
/// the portal back and at least 3 m from every arrival, 2.5-4 m in front of
/// its own plane (inside its lateral window) and at least 4 m from every
/// other walking plane of its zone.
pub fn validate_portals() -> Result<(), String> {
    for p in RunicPortal::ALL {
        let d = portal_device(p);
        if d.scene != p.source_scene()
            || d.area != p.source_area()
            || d.name != "Runic Portal"
            || (d.id >> 12) != (0x01000 | u32::from(d.area))
            || portal_passage(d.scene, d.id) != Some(p)
            || !p.arrival_clear_of_return()
        {
            return Err(format!("Runic Portal of area {} drifted", d.area));
        }
        let back = p.reverse().exit().arrival;
        if !(3. ..8.).contains(&back.distance(d.home)) {
            return Err(format!(
                "Runic Portal of area {} is not beside its arrival",
                d.area
            ));
        }
        let own = p.exit();
        let (along, across) = match own.axis {
            Axis::X => (d.home.x, d.home.z),
            Axis::Z => (d.home.z, d.home.x),
        };
        let behind = (own.plane - along) * own.outward;
        if !(2.5..=4.).contains(&behind) || across < own.lateral[0] || across > own.lateral[1] {
            return Err(format!(
                "Runic Portal of area {} is not before its plane",
                d.area
            ));
        }
        let others = ChapterOnePassage::ALL
            .into_iter()
            .filter(|q| q.source_scene() == d.scene)
            .map(ChapterOnePassage::exit)
            .chain(
                Passage::ALL
                    .into_iter()
                    .filter(|q| q.source_scene() == d.scene)
                    .map(Passage::exit),
            )
            .chain(
                Ferry::ALL
                    .into_iter()
                    .filter(|q| q.source_scene() == d.scene)
                    .map(Ferry::exit),
            );
        for e in others {
            let (along, across) = match e.axis {
                Axis::X => (d.home.x, d.home.z),
                Axis::Z => (d.home.z, d.home.x),
            };
            if across >= e.lateral[0] - 1.
                && across <= e.lateral[1] + 1.
                && (along - e.plane).abs() < 4.
            {
                return Err(format!(
                    "Runic Portal of area {} stands on a walking plane",
                    d.area
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use std::f32::consts::PI;

    fn population(zone: Zone) -> Definition {
        let binding = Binding {
            scene: zone.scene,
            area_ordinal: zone.area,
            entity_slot: zone.entity_slot(),
            entity_source: zone.entity_source,
            area_source: 1,
        };
        Definition::new_with_spawn(binding, vec![], zone.spawn).unwrap()
    }
    fn mhaura() -> Definition {
        let binding = Binding {
            scene: MHAURA_SCENE,
            area_ordinal: MHAURA_AREA,
            entity_slot: 6720 + u32::from(MHAURA_AREA),
            entity_source: 7,
            area_source: 1,
        };
        Definition::new_with_spawn(binding, vec![], Vec3::new(0., 4., 102.)).unwrap()
    }

    #[test]
    fn zones_follow_empyreal_paradox_in_the_verified_registry() {
        let start = crate::landscapes::PROMATHIA_END;
        assert_eq!(
            crate::landscapes::VERIFIED.len(),
            start
                + ZONES.len()
                + CHAPTER_ONE_ZONES.len()
                + crate::toau_chapter_two::ZONES.len()
                + crate::toau_chapter_three::ZONES.len()
                + crate::toau_chapter_four::ZONES.len()
                + crate::toau_chapter_five::ZONES.len()
                + crate::toau_chapter_six::ZONES.len()
                + crate::landscapes::NATION_MISSION_AREAS
                + crate::landscapes::WINGS_AREAS
                + crate::landscapes::ABYSSEA_AREAS
                + crate::landscapes::CRYSTAL_WAR_AREAS
                + crate::landscapes::ABYSSEA_MORE_AREAS
                + crate::landscapes::WINGS_MISSION_AREAS
                + crate::landscapes::ADOULIN_AREAS
                + crate::landscapes::GATE_AREAS
                + crate::landscapes::LIBRARY_AREAS
                + crate::landscapes::GLACIER_AREAS
                + crate::landscapes::SEEKERS_AREAS
                + crate::landscapes::ZVAHL_AREAS
                + crate::landscapes::FRONTIER_AREAS
                + crate::landscapes::GATE_STORY_AREAS
                + crate::landscapes::DUNGEON_AREAS
                + crate::landscapes::CLOISTER_AREAS
                + crate::landscapes::PLAIN_AREAS
                + crate::landscapes::DYNAMIS_AREAS
                + crate::landscapes::LIMBUS_AREAS
                + crate::landscapes::SUMMIT_AREAS
                + crate::landscapes::LEVEL_99_AREAS
                + crate::landscapes::ASSAULT_AREAS
        );
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            crate::landscapes::EMPYREAL_PARADOX
        );
        for (i, z) in ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert_eq!(crate::zilart_zones::zone(z.area), None);
            assert_eq!(crate::promathia_zones::zone(z.area), None);
            assert!(crate::landscapes::working_catalog()
                .iter()
                .all(|w| w.area != z.area));
            assert!(z.spawn.is_finite());
        }
        assert_eq!(
            ZONES.map(|z| (z.area, z.name, z.stem, z.entity_slot())),
            [
                (50, "Aht Urhgan Whitegate", "whitegate", 6770),
                (48, "Al Zahbi", "alzahbi", 6768),
            ]
        );
        assert_ne!(ZONES[0].entity_source, ZONES[1].entity_source);
        // Mhaura is a town of the 84-area catalog.
        assert!(crate::landscapes::working_catalog()
            .iter()
            .any(|v| v.area == MHAURA_AREA && v.scene == MHAURA_SCENE));
        assert_eq!(zone(MHAURA_AREA), None);
    }

    #[test]
    fn population_is_spawn_only_on_its_own_landscape_and_table() {
        for z in ZONES {
            validate_population(&population(z)).unwrap();
            let b = population(z).binding();
            let actor = Actor {
                id: 0x01000000 | (u32::from(z.area) << 12) | 0x8c,
                source_row: 129,
                name: "Naja Salaheem".into(),
                home: z.spawn + Vec3::X * 3.,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            };
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![actor.clone()], z.spawn).unwrap()
            )
            .is_err());
            let mut hostile = actor;
            hostile.role = Role::Hostile;
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![hostile], z.spawn).unwrap()
            )
            .is_err());
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![], z.spawn + Vec3::Z).unwrap()
            )
            .is_err());
            let mut foreign = b;
            foreign.entity_source ^= 1;
            assert!(validate_population(
                &Definition::new_with_spawn(foreign, vec![], z.spawn).unwrap()
            )
            .is_err());
            let mut slot = b;
            slot.entity_slot += 1;
            assert!(validate_population(
                &Definition::new_with_spawn(slot, vec![], z.spawn).unwrap()
            )
            .is_err());
        }
        // The two zones' bindings are not interchangeable.
        let mut swapped = population(AL_ZAHBI).binding();
        swapped.scene = AHT_URHGAN_WHITEGATE.scene;
        assert!(validate_population(
            &Definition::new_with_spawn(swapped, vec![], AL_ZAHBI.spawn).unwrap()
        )
        .is_err());
        // A Promathia area is not an Aht Urhgan one.
        let lufaise = crate::promathia_zones::LUFAISE_MEADOWS;
        let b = Binding {
            scene: lufaise.scene,
            area_ordinal: lufaise.area,
            entity_slot: lufaise.entity_slot(),
            entity_source: lufaise.entity_source,
            area_source: 1,
        };
        assert!(validate_population(
            &Definition::new_with_spawn(b, vec![], lufaise.spawn).unwrap()
        )
        .is_err());
    }

    #[test]
    fn a_catalog_carries_both_zones_with_mhaura_or_neither() {
        let (wg, az) = (population(AHT_URHGAN_WHITEGATE), population(AL_ZAHBI));
        assert!(!validate_catalog(&[]).unwrap());
        assert!(!validate_catalog(&[mhaura()]).unwrap());
        assert!(validate_catalog(&[mhaura(), wg.clone(), az.clone()]).unwrap());
        assert!(validate_catalog(&[mhaura(), wg.clone()]).is_err());
        assert!(validate_catalog(&[mhaura(), az.clone()]).is_err());
        assert!(validate_catalog(&[wg.clone(), az.clone()]).is_err());
        assert!(validate_catalog(&[mhaura(), mhaura(), wg.clone(), az.clone()]).is_err());
        assert!(validate_catalog(&[mhaura(), wg.clone(), wg.clone(), az.clone()]).is_err());
        let b = wg.binding();
        let crowded = Definition::new_with_spawn(
            b,
            vec![Actor {
                id: 0x0103208c,
                source_row: 129,
                name: "Naja Salaheem".into(),
                home: AHT_URHGAN_WHITEGATE.spawn + Vec3::X * 3.,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            AHT_URHGAN_WHITEGATE.spawn,
        )
        .unwrap();
        assert!(validate_catalog(&[mhaura(), crowded, az]).is_err());
    }

    #[test]
    fn passages_link_whitegate_and_al_zahbi_both_ways() {
        for p in Passage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
            // The walk is never a ferry.
            assert_eq!(ferry_blocker(p.source_scene(), p.destination_scene()), None);
            let z = zone_by_scene(p.destination_scene()).unwrap();
            assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
        }
        assert_eq!(
            Passage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(50, 48), (48, 50)]
        );
        assert_eq!(Passage::touching(AL_ZAHBI.scene).count(), 2);
        assert_eq!(Passage::touching(AHT_URHGAN_WHITEGATE.scene).count(), 2);
        assert_eq!(Passage::touching(MHAURA_SCENE).count(), 0);
    }

    #[test]
    fn the_ferry_joins_mhaura_and_whitegate_and_is_refused_on_foot() {
        for f in Ferry::ALL {
            assert_eq!(f.reverse().reverse(), f);
            assert_eq!(f.source_scene(), f.reverse().destination_scene());
            assert!(f.arrival_clear_of_return(), "{f:?}");
            let e = f.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            let row = f.row();
            let fields = row.split('\t').collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", f.source_scene()));
            assert!(ferry_blocker(f.source_scene(), f.destination_scene()).is_some());
            // The reverse direction's scenes never match a forward row.
            let d = ferry_device(f);
            assert_eq!(ferry_passage(d.scene, d.id), Some(f));
            assert_eq!(ferry_passage(d.scene, d.id + 1), None);
            assert_eq!(ferry_passage(f.destination_scene(), d.id), None);
            let r = ferry_request(f, d.id, d.home);
            assert_eq!(
                (r.scene, r.destination, r.row.as_str()),
                (f.source_scene(), f.destination_scene(), f.row().as_str())
            );
            assert!(r.holds(d.scene, d.home));
            assert_ne!(ferry_pages(f, true), ferry_pages(f, false));
            // Each device stands beside the arrival of the ferry back.
            let back = f.reverse().exit().arrival;
            assert!(d.home.distance(back) < 8., "{f:?}");
        }
        assert_eq!(
            Ferry::ALL.map(|f| (f.source_area(), f.destination_area())),
            [(249, 50), (50, 249)]
        );
        // No ferry touches Al Zahbi, and no row is shared with the walk.
        assert_eq!(Ferry::touching(AL_ZAHBI.scene).count(), 0);
        for f in Ferry::ALL {
            for p in Passage::ALL {
                assert_ne!(f.row(), p.row());
            }
        }
        assert_eq!(ferry_blocker(MHAURA_SCENE, AL_ZAHBI.scene), None);
        assert_eq!(
            ferry_blocker(
                crate::promathia_zones::VALKURM_SCENE,
                crate::promathia_zones::LUFAISE_MEADOWS.scene
            ),
            None
        );
        validate_ferries().unwrap();
        assert_eq!(
            FERRY_DEVICES.map(|d| (d.area, d.id, d.row, d.name)),
            [
                (249, 0x010f903a, 57, "Dieh Yamilsiah"),
                (50, 0x01032010, 10, "Tazhaal")
            ]
        );
    }

    fn resident(r: crate::norg::Resident) -> Actor {
        Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }
    }

    #[test]
    fn whitegate_admits_exactly_its_mission_residents_and_al_zahbi_none() {
        let z = AHT_URHGAN_WHITEGATE;
        let b = population(z).binding();
        let with = |actors: Vec<Actor>| Definition::new_with_spawn(b, actors, z.spawn).unwrap();
        let both = || WHITEGATE_RESIDENTS.map(resident).to_vec();
        validate_population(&with(both())).unwrap();
        assert!(whitegate_residents_placed(&with(both())));
        assert!(
            !whitegate_residents_placed(&population(z)),
            "28A spawn-only"
        );
        // Owned rows of the Whitegate table (slot 6770), in its id range.
        assert_eq!(
            WHITEGATE_RESIDENTS.map(|r| (r.id, r.row, r.name)),
            [
                (0x0103208c, 129, "Naja Salaheem"),
                (0x010320cd, 194, "Raillefal")
            ]
        );
        for r in WHITEGATE_RESIDENTS {
            assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area));
            assert!(r.home.distance(z.spawn) >= 3.);
            // Clear of every arrival and walking plane in Whitegate, and of
            // the ferry device Tazhaal (a session actor).
            for p in Passage::touching(z.scene) {
                if p.destination_scene() == z.scene {
                    assert!(r.home.distance(p.exit().arrival) >= 12.);
                } else {
                    assert!((r.home.x - p.exit().plane).abs() >= 12.);
                }
            }
            for f in Ferry::touching(z.scene) {
                assert!(r.home.distance(f.exit().arrival) >= 12.);
            }
            assert!(r.home.distance(FERRY_DEVICES[1].home) >= 12.);
        }
        assert!(
            WHITEGATE_RESIDENTS[0]
                .home
                .distance(WHITEGATE_RESIDENTS[1].home)
                >= 3.
        );
        // One missing, an extra, a moved, renamed, re-rowed or hostile
        // resident refuses.
        assert!(validate_population(&with(both()[..1].to_vec())).is_err());
        let mut extra = both();
        extra.push(Actor {
            id: 0x010320c8,
            source_row: 189,
            name: "Aphmau".into(),
            home: z.spawn + Vec3::new(0., 0., 3.),
            ..extra[0].clone()
        });
        assert!(validate_population(&with(extra)).is_err());
        for edit in [
            |a: &mut Actor| a.home.x += 1.,
            |a: &mut Actor| a.name = "Nashmeira".into(),
            |a: &mut Actor| a.role = Role::Hostile,
            |a: &mut Actor| a.source_row += 1,
        ] {
            let mut v = both();
            edit(&mut v[0]);
            assert!(validate_population(&with(v)).is_err());
        }
        // Al Zahbi stays spawn-only even with Whitegate's residents.
        let a = population(AL_ZAHBI).binding();
        assert!(validate_population(
            &Definition::new_with_spawn(a, both(), AL_ZAHBI.spawn).unwrap()
        )
        .is_err());
        // The catalog shape: residents carry the missions; spawn-only does not.
        let az = population(AL_ZAHBI);
        assert!(!missions_in(&[mhaura(), population(z), az.clone()]).unwrap());
        assert!(missions_in(&[mhaura(), with(both()), az.clone()]).unwrap());
        assert!(!missions_in(&[]).unwrap());
        assert!(missions_in(&[mhaura(), with(both())]).is_err());
    }

    fn chapter_one(zone: Zone) -> Definition {
        let b = population(zone).binding();
        let actors = chapter_one_residents(zone.area)
            .iter()
            .map(|r| resident(*r))
            .chain(field_hostiles(zone.area).iter().map(|h| Actor {
                id: h.id,
                source_row: h.row,
                name: h.name.into(),
                home: h.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }))
            .collect();
        Definition::new_with_spawn(b, actors, zone.spawn).unwrap()
    }
    fn whitegate_with_residents() -> Definition {
        let z = AHT_URHGAN_WHITEGATE;
        Definition::new_with_spawn(
            population(z).binding(),
            WHITEGATE_RESIDENTS.map(resident).to_vec(),
            z.spawn,
        )
        .unwrap()
    }

    #[test]
    fn chapter_one_zones_follow_al_zahbi_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END + ZONES.len();
        for (i, z) in CHAPTER_ONE_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            validate_population(&chapter_one(z)).unwrap();
            // Spawn-only is not the 28C shape.
            assert!(validate_population(&population(z)).is_err());
        }
        assert_eq!(
            CHAPTER_ONE_ZONES.map(|z| (z.area, z.name, z.stem, z.entity_slot())),
            [
                (51, "Wajaom Woodlands", "wajaom", 6771),
                (52, "Bhaflau Thickets", "bhaflau", 6772),
            ]
        );
        // Owned identities in each zone's own range, rigs from the owned block.
        for z in CHAPTER_ONE_ZONES {
            for h in field_hostiles(z.area) {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert!(RIGS.iter().any(|r| r.0 == h.model));
                assert!(h.home.distance(z.spawn) >= 12.);
            }
        }
        assert_eq!(BHAFLAU_RESIDENTS[0].id >> 12, 0x01034);
        // Moved, renamed, re-roled or missing actors are refused.
        let z = BHAFLAU_THICKETS;
        let b = population(z).binding();
        let base = chapter_one(z).actors().to_vec();
        for edit in [
            |a: &mut Actor| a.home.x += 1.,
            |a: &mut Actor| a.name = "Mamool Ja Mimer".into(),
            |a: &mut Actor| a.role = Role::Interactable,
            |a: &mut Actor| a.source_row += 1,
        ] {
            let mut v = base.clone();
            edit(&mut v[1]);
            assert!(
                validate_population(&Definition::new_with_spawn(b, v, z.spawn).unwrap()).is_err()
            );
        }
        assert!(validate_population(
            &Definition::new_with_spawn(b, base[1..].to_vec(), z.spawn).unwrap()
        )
        .is_err());
    }

    #[test]
    fn a_catalog_carries_both_chapter_one_zones_beside_whitegate_or_neither() {
        let (wg, az) = (whitegate_with_residents(), population(AL_ZAHBI));
        let (wj, bh) = (chapter_one(WAJAOM_WOODLANDS), chapter_one(BHAFLAU_THICKETS));
        let r2 = vec![mhaura(), wg.clone(), az.clone()];
        assert!(!validate_chapter_one(&r2).unwrap(), "the r2 shape");
        let mut r3 = r2.clone();
        r3.extend([wj.clone(), bh.clone()]);
        assert!(validate_chapter_one(&r3).unwrap());
        assert!(missions_in(&r3).unwrap(), "the r3 shape keeps the missions");
        let mut lone = r2.clone();
        lone.push(wj.clone());
        assert!(validate_chapter_one(&lone).is_err());
        assert!(validate_chapter_one(&[wj.clone(), bh.clone()]).is_err());
        let mut twice = r3.clone();
        twice.push(bh.clone());
        assert!(validate_chapter_one(&twice).is_err());
    }

    #[test]
    fn chapter_one_walks_and_runic_portals_are_exact_and_distinct() {
        for p in ChapterOnePassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(ferry_blocker(p.source_scene(), p.destination_scene()), None);
            assert_eq!(
                portal_blocker(p.source_scene(), p.destination_scene()),
                None
            );
            let z = zone_by_scene(p.destination_scene()).unwrap();
            assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
            // Never a Whitegate end: Whitegate walks only to Al Zahbi.
            assert_ne!(p.source_scene(), AHT_URHGAN_WHITEGATE.scene);
            assert_ne!(p.destination_scene(), AHT_URHGAN_WHITEGATE.scene);
        }
        assert_eq!(
            ChapterOnePassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(48, 52), (52, 48), (48, 51), (51, 48), (51, 52), (52, 51)]
        );
        validate_portals().unwrap();
        for p in RunicPortal::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert!(portal_blocker(p.source_scene(), p.destination_scene()).is_some());
            assert_eq!(ferry_blocker(p.source_scene(), p.destination_scene()), None);
            let d = portal_device(p);
            assert_eq!(portal_passage(d.scene, d.id), Some(p));
            assert_eq!(portal_passage(p.destination_scene(), d.id), None);
            let r = portal_request(p, d.id, d.home);
            assert_eq!(
                (r.destination, r.row.as_str()),
                (p.destination_scene(), p.row().as_str())
            );
            assert!(r.holds(d.scene, d.home));
            assert_ne!(portal_pages(p, true, true), portal_pages(p, false, true));
            assert_ne!(portal_pages(p, true, true), portal_pages(p, true, false));
            // No row is shared with any other passage.
            for q in ChapterOnePassage::ALL {
                assert_ne!(p.row(), q.row());
            }
            for f in Ferry::ALL {
                assert_ne!(p.row(), f.row());
            }
        }
        assert_eq!(
            RunicPortal::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(50, 52), (52, 50)]
        );
        assert_eq!(
            RUNIC_PORTALS.map(|d| (d.area, d.id, d.row, d.name)),
            [
                (50, 0x0103203c, 49, "Runic Portal"),
                (52, 0x0103417e, 373, "Runic Portal")
            ]
        );
        // Open once Immortal Sentries is complete.
        assert!(!portal_open(0) && !portal_open(1) && portal_open(2) && portal_open(8));
        // The Whitegate portal and its arrival keep clear of the residents.
        for r in WHITEGATE_RESIDENTS {
            assert!(r.home.distance(RUNIC_PORTALS[0].home) >= 12.);
            assert!(
                r.home
                    .distance(RunicPortal::BhaflauToWhitegate.exit().arrival)
                    >= 12.
            );
        }
        assert!(BHAFLAU_RESIDENTS[0].home.distance(RUNIC_PORTALS[1].home) >= 3.);
    }
}
