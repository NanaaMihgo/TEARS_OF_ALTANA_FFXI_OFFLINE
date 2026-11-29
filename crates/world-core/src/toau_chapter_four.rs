//! Treasures of Aht Urhgan chapter four (checkpoint 28F): Mount Zhayolm and
//! the Navukgo Execution Chamber, admitted after Arrapago Reef as landscapes
//! with authored populations, their walking links (the Alzadaal Undersea
//! Ruins ↔ Mount Zhayolm ↔ the Navukgo Execution Chamber), mission 22 Shield
//! of Diplomacy as a real fight against Khimaira 13, and the content of
//! missions 23 to 28 (`toau_missions`). The line stops at 29 Puppet in Peril.
//!
//! Every zone, name and rig here comes from the owned installation
//! (`target/owned-zone-discovery/toau-ch4-candidate-r1/IDENTIFICATION.md`).
//! Structure comes only from BG-Wiki (structure only, fetched 2026-11-05):
//! "Mount Zhayolm", "Navukgo Execution Chamber", "Shield of Diplomacy" and
//! "Aht Urhgan Mission 23" to "Aht Urhgan Mission 28".
//!
//! **Shield of Diplomacy is fought in the Navukgo Execution Chamber.** The
//! Decorative Bronze Gate (Navukgo row 56) opens `battlefield::AHT_URHGAN[2]`
//! in the chamber beside it; Khimaira 13 (Navukgo row 40) stands on the owned
//! Khimaira rig (`ROM/250/64.DAT` [chim], exported with the narrow
//! `creature_cache owned-layered-death`: its `ded1` is an overlay of the
//! same eight-bone layer its idle and run carry, not a complementary track),
//! hidden until opened. Lady Karababa, who fights beside the player in
//! retail, is not modelled; nor are the cutscenes.
//!
//! [`Route`]: on foot, per BG-Wiki's zone pages (Mount Zhayolm lists the
//! Alzadaal Undersea Ruins and the Navukgo Execution Chamber among its
//! neighbours; Navukgo lists only Mount Zhayolm). Halvung, the Halvung
//! Staging Point and its Runic Portal are not in this world. Every plane and
//! arrival is an authored stand-in on sampled collision floor, not a decoded
//! retail zone line.
//!
//! Without the 28F capability (`toau_chapter_four`, see
//! [`validate_chapter_four`]) nothing here is consulted, so the 28E catalog
//! (`toau-working-r6`) stays valid with its stop at Shield of Diplomacy.
use crate::aht_urhgan_zones::{self as az, Zone};
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit, Resident};
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::zilart_zones::Hostile;
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Mount Zhayolm (ordinal 61), owned `ROM4/0/14.DAT` [f_ma].
pub const MOUNT_ZHAYOLM: Zone = Zone {
    area: l::MOUNT_ZHAYOLM,
    scene: l::MOUNT_ZHAYOLM_SCENE,
    name: "Mount Zhayolm",
    stem: "zhayolm",
    // FNV-1a of the owned entity-name table (slot 6781).
    entity_source: ZHAYOLM_ENTITY_SOURCE,
    spawn: ZHAYOLM_SPAWN,
};
/// The Navukgo Execution Chamber (ordinal 64), owned `ROM4/0/17.DAT` [d_ma].
pub const NAVUKGO_EXECUTION_CHAMBER: Zone = Zone {
    area: l::NAVUKGO_EXECUTION_CHAMBER,
    scene: l::NAVUKGO_EXECUTION_CHAMBER_SCENE,
    name: "Navukgo Execution Chamber",
    stem: "navukgo",
    // FNV-1a of the owned entity-name table (slot 6784).
    entity_source: NAVUKGO_ENTITY_SOURCE,
    spawn: NAVUKGO_SPAWN,
};
/// Registry order (`landscapes::VERIFIED` after Arrapago Reef).
pub const ZONES: [Zone; 2] = [MOUNT_ZHAYOLM, NAVUKGO_EXECUTION_CHAMBER];

// FNV-1a of the owned name tables: slot 6781 (`ROM4/1/60.DAT`, 551 rows)
// and slot 6784 (`ROM4/1/63.DAT`, 83 rows).
const ZHAYOLM_ENTITY_SOURCE: u64 = 0xff67ea630e7dbeed;
const NAVUKGO_ENTITY_SOURCE: u64 = 0xff65bb6ce6f15619;
/// The bakes' exploration spawns: a paved plateau among lava-rock spires
/// (Zhayolm, y 22), and the chamber floor east of the bronze gate (Navukgo).
const ZHAYOLM_SPAWN: Vec3 = Vec3::new(97.333336, 22., 53.333313);
const NAVUKGO_SPAWN: Vec3 = Vec3::new(-101.333336, 24.19366, -20.66667);
/// On the west face of the gate model (it carries no collision), 22.7 m
/// from the spawn; Khimaira 9.2 m east of it.
const GATE_HOME: Vec3 = Vec3::new(-123., 23.810001, -20.);
const KHIMAIRA_HOME: Vec3 = Vec3::new(-114., 23.999994, -22.);
/// Paved floor beside a stair, 7.2 m from Raillefal and 12 m from the
/// Imperial Whitegate session actor.
const WALAHRA_DOOR_HOME: Vec3 = Vec3::new(22., 0., -10.);

// ---------------------------------------------------------------------------
// Population.
// ---------------------------------------------------------------------------

/// The Navukgo Execution Chamber's resident: the Decorative Bronze Gate
/// (BG-Wiki "Shield of Diplomacy": "examine the Decorative Bronze Gate"),
/// examined to open the fight. Authored placement on the chamber floor.
pub const BRONZE_GATE: Resident = Resident {
    id: 0x01040042,
    row: 56,
    name: "Decorative Bronze Gate",
    home: GATE_HOME,
};
pub const NAVUKGO_RESIDENTS: [Resident; 1] = [BRONZE_GATE];
/// The residents of a [`ZONES`] zone (Mount Zhayolm has none).
pub fn residents(area: u16) -> &'static [Resident] {
    if area == l::NAVUKGO_EXECUTION_CHAMBER {
        &NAVUKGO_RESIDENTS
    } else {
        &[]
    }
}

/// Owned creature rigs of the second monster block, converted with
/// `creature_cache` and confirmed by preview
/// (`toau-ch4-candidate-r1/rig-previews.png`): (identity, stage file,
/// candidate file, owned DAT, conversion mode). The Apkallu rig is 28E's
/// ([`ch3::RIGS`]), already in the stage.
pub const KHIMAIRA_MODEL: u64 = 0x478bf8bb1b7c7650;
pub const WAMOURA_MODEL: u64 = 0x79998ad8637569ad;
pub const TROLL_MODEL: u64 = 0xc1af766d0534f0d1;
pub const CERBERUS_MODEL: u64 = 0xc6725ec96bd409de;
pub const RIGS: [(u64, &str, &str, &str, &str); 4] = [
    // Slot 52100 [chim], images `chima_01-03`: a winged, lion-headed
    // quadruped with a serpent tail (BG-Wiki "Khimaira"). The ordinary
    // export refuses it; see the module notes.
    (
        KHIMAIRA_MODEL,
        "models/khimaira.creature",
        "khimaira-52100.creature",
        "ROM/250/64.DAT",
        "owned-layered-death",
    ),
    // Slot 52103 [magm], images `mag_mot1/2`: a moth with four broad wings
    // (BG-Wiki "Wamoura").
    (
        WAMOURA_MODEL,
        "models/wamoura.creature",
        "wamoura-52103.creature",
        "ROM/258/98.DAT",
        "owned",
    ),
    // Slot 51999 [trol], images `t_h2`, `club_9`, `l_sd_a`: a hulking troll
    // in bronze plate with a club and a round shield (BG-Wiki "Troll").
    (
        TROLL_MODEL,
        "models/troll.creature",
        "troll-51999.creature",
        "ROM4/12/41.DAT",
        "owned",
    ),
    // Slot 52088 [cerb], images `cerber1-3`: a dark red, long-tailed hound
    // (BG-Wiki "Cerberus").
    (
        CERBERUS_MODEL,
        "models/cerberus.creature",
        "cerberus-52088.creature",
        "ROM/250/62.DAT",
        "owned",
    ),
];

const fn foe(id: u32, row: u32, name: &'static str, enemy: u32, home: Vec3, model: u64) -> Hostile {
    Hostile {
        id,
        row,
        name,
        enemy,
        home,
        model,
    }
}
/// Shield of Diplomacy's opponent: Khimaira 13 (Navukgo row 40,
/// `0x01040028`) on the owned Khimaira rig, about 10 m from the Decorative
/// Bronze Gate and hidden until it opens the battlefield. Authored level; no
/// EXP or gil.
pub const SHIELD_FOES: [Hostile; 1] = [foe(
    0x01040028,
    40,
    "Khimaira 13",
    3640,
    KHIMAIRA_HOME,
    KHIMAIRA_MODEL,
)];
/// Mount Zhayolm's field hostiles, on owned rows bound to
/// `toau-enemies.txt` (authored stats) and confirmed owned rigs, on the
/// crust east of the Alzadaal arrival, at least 42 m apart and 70 m from the
/// route ends. Sarama is a field row of the Cerberus family (BG-Wiki "Mount
/// Zhayolm"); the "Cerberus" row (386) is a notorious monster and is not
/// used.
pub const ZHAYOLM_HOSTILES: [Hostile; 4] = [
    foe(
        0x0103d07e,
        126,
        "Wamoura",
        3641,
        Vec3::new(360., 13.200001, -264.),
        WAMOURA_MODEL,
    ),
    foe(
        0x0103d059,
        89,
        "Hilltroll Warrior",
        3642,
        Vec3::new(380., 13.999987, -318.),
        TROLL_MODEL,
    ),
    foe(
        0x0103d1b0,
        432,
        "Sarama",
        3643,
        Vec3::new(402., 13.75, -262.),
        CERBERUS_MODEL,
    ),
    foe(
        0x0103d094,
        148,
        "Zhayolm Apkallu",
        3644,
        Vec3::new(288., 22.000004, -200.),
        ch3::APKALLU_MODEL,
    ),
];
/// The field hostiles of a [`ZONES`] zone (Khimaira is a battlefield foe,
/// see [`battlefield_foes`]).
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    if area == l::MOUNT_ZHAYOLM {
        &ZHAYOLM_HOSTILES
    } else {
        &[]
    }
}
/// The battlefield foes staged in a [`ZONES`] zone.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    if area == l::NAVUKGO_EXECUTION_CHAMBER {
        &SHIELD_FOES
    } else {
        &[]
    }
}

/// An admitted 28F zone's population: exactly its residents (interactable),
/// field hostiles and battlefield foes (hostile), each with its owned
/// identity, row, name and authored placement, bound to the zone's own
/// table.
pub fn validate_population(area: &crate::area::Definition, zone: Zone) -> Result<(), String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let area = &crate::field_spawns::base(area)?;
    let expected = residents(zone.area)
        .iter()
        .map(|r| (r.id, r.row, r.name, r.home, crate::area::Role::Interactable))
        .chain(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(|h| (h.id, h.row, h.name, h.home, crate::area::Role::Hostile)),
        )
        .collect::<Vec<_>>();
    if area.actors().len() != expected.len() {
        return Err(format!(
            "{} population must hold exactly its residents and hostiles",
            zone.name
        ));
    }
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

/// Whether a catalog carries the 28F zones: `Ok(false)` without them
/// (`toau-working-r6` and earlier), `Ok(true)` with both, each exactly once
/// in its exact population, beside the 28E shape
/// (`validate_chapter_three`), an error for anything in between.
pub fn validate_chapter_four(populations: &[crate::area::Definition]) -> Result<bool, String> {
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
                az::validate_population(one)?;
                found += 1;
            }
            _ => return Err(format!("{} must be in the catalog once", z.name)),
        }
    }
    match found {
        0 => Ok(false),
        n if n != ZONES.len() => Err(
            "Mount Zhayolm and the Navukgo Execution Chamber are admitted together, or neither; preserve saves"
                .into(),
        ),
        _ if ch3::validate_chapter_three(populations)? => Ok(true),
        _ => Err(
            "Mount Zhayolm and the Navukgo Execution Chamber need Arrapago Reef and the 28D zones"
                .into(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Routes.
// ---------------------------------------------------------------------------

/// Every 28F connection row (on foot, both directions always open).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    AlzadaalToZhayolm,
    ZhayolmToAlzadaal,
    ZhayolmToNavukgo,
    NavukgoToZhayolm,
}
impl Route {
    pub const ALL: [Self; 4] = [
        Self::AlzadaalToZhayolm,
        Self::ZhayolmToAlzadaal,
        Self::ZhayolmToNavukgo,
        Self::NavukgoToZhayolm,
    ];
    fn source(self) -> Zone {
        match self {
            Self::AlzadaalToZhayolm => ch2::ALZADAAL_UNDERSEA_RUINS,
            Self::ZhayolmToAlzadaal | Self::ZhayolmToNavukgo => MOUNT_ZHAYOLM,
            Self::NavukgoToZhayolm => NAVUKGO_EXECUTION_CHAMBER,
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
            Self::AlzadaalToZhayolm => Self::ZhayolmToAlzadaal,
            Self::ZhayolmToAlzadaal => Self::AlzadaalToZhayolm,
            Self::ZhayolmToNavukgo => Self::NavukgoToZhayolm,
            Self::NavukgoToZhayolm => Self::ZhayolmToNavukgo,
        }
    }
    /// Rows touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        let e = |axis, plane, outward, lateral, height, arrival, heading: f32| Exit {
            axis,
            plane,
            outward,
            lateral,
            height,
            arrival,
            heading,
            yaw: heading,
        };
        match self {
            // The gilded double door at the top of the steps that end the
            // corridor west of Alzadaal's east hall (y 4), walking -X.
            // Arrival on Zhayolm's crust plain east of the cape, facing
            // north.
            Self::AlzadaalToZhayolm => e(
                Axis::X,
                86.,
                -1.,
                [14., 26.],
                [2.5, 5.5],
                Vec3::new(320., 13.9, -354.),
                0.,
            ),
            // A cliff cape over the sea at Zhayolm's south-east (y 14.5),
            // walking -Z. Arrival in Alzadaal's columned corridor (y 0),
            // facing east.
            Self::ZhayolmToAlzadaal => e(
                Axis::Z,
                -376.,
                -1.,
                [310., 334.],
                [12.75, 15.75],
                Vec3::new(110., 0., 20.),
                FRAC_PI_2,
            ),
            // The west-most cave the Zhayolm spawn reaches on foot (y 7.9),
            // walking -Z (retail's D-8 entrance lies in the western half,
            // which is not reachable from the spawn). Arrival on Navukgo's
            // tunnel floor (y -12), facing south.
            Self::ZhayolmToNavukgo => e(
                Axis::Z,
                322.,
                -1.,
                [-105., -95.],
                [6.5, 9.5],
                Vec3::new(-214., -11.95602, 26.),
                PI,
            ),
            // The Navukgo tunnel end opening onto the slope (y -15.9),
            // walking +Z. Arrival on Zhayolm's cave floor, facing east.
            Self::NavukgoToZhayolm => e(
                Axis::Z,
                38.,
                1.,
                [-226., -216.],
                [-17.5, -14.5],
                Vec3::new(-86., 8.300265, 338.),
                FRAC_PI_2,
            ),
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

/// Every walking plane of `scene` from the 28A to 28F rows.
fn planes(scene: u64) -> impl Iterator<Item = Exit> {
    Route::ALL
        .into_iter()
        .filter(move |r| r.source_scene() == scene)
        .map(Route::exit)
        .chain(
            ch3::Route::ALL
                .into_iter()
                .filter(move |r| r.source_scene() == scene)
                .map(ch3::Route::exit),
        )
        .chain(
            ch2::Route::ALL
                .into_iter()
                .filter(move |r| r.source_scene() == scene)
                .map(ch2::Route::exit),
        )
        .chain(
            az::Passage::ALL
                .into_iter()
                .filter(move |p| p.source_scene() == scene)
                .map(az::Passage::exit),
        )
        .chain(
            az::Ferry::ALL
                .into_iter()
                .filter(move |p| p.source_scene() == scene)
                .map(az::Ferry::exit),
        )
        .chain(
            az::ChapterOnePassage::ALL
                .into_iter()
                .filter(move |p| p.source_scene() == scene)
                .map(az::ChapterOnePassage::exit),
        )
        .chain(
            az::RunicPortal::ALL
                .into_iter()
                .filter(move |p| p.source_scene() == scene)
                .map(az::RunicPortal::exit),
        )
}
/// Every arrival into `scene` from the 28A to 28F rows.
fn arrivals(scene: u64) -> impl Iterator<Item = Vec3> {
    Route::ALL
        .into_iter()
        .filter(move |q| q.destination_scene() == scene)
        .map(|q| q.exit().arrival)
        .chain(
            ch3::Route::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            ch2::Route::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            az::ChapterOnePassage::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            az::Passage::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            az::Ferry::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            az::RunicPortal::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
}
fn on_plane(home: Vec3, e: Exit, margin: f32, reach: f32) -> bool {
    let (along, across) = match e.axis {
        Axis::X => (home.x, home.z),
        Axis::Z => (home.z, home.x),
    };
    across >= e.lateral[0] - margin
        && across <= e.lateral[1] + margin
        && (along - e.plane).abs() < reach
}

/// The 28F session speaker, added with the `toau_chapter_four` capability:
/// Bastion of Knowledge's **Door: Walahra Temple** (Whitegate row 228,
/// `0x010320ef`; BG-Wiki: "Enter Walahra Temple"), an object, authored on the
/// paved court floor east of the spawn, not at the retail door.
pub const WALAHRA_DOOR: SessionActor = SessionActor {
    scene: az::AHT_URHGAN_WHITEGATE.scene,
    area: az::AHT_URHGAN_WHITEGATE.area,
    id: 0x010320ef,
    row: 228,
    name: "Door: Walahra Temple",
    home: WALAHRA_DOOR_HOME,
};
pub const SESSION_SPEAKERS: [SessionActor; 1] = [WALAHRA_DOOR];

/// The authored rows, checked whenever the capability is on:
/// - each route reverses to itself, its arrival clear of the return plane
///   and of every walking plane of its zone, and the earlier arrivals of the
///   Alzadaal Undersea Ruins stay clear of the new plane;
/// - the Decorative Bronze Gate and Khimaira stand clear of every walking
///   plane and arrival of Navukgo;
/// - the session speaker is in its zone's owned identity range, clear of
///   every walking plane and arrival of its zone (3 m) and of every other
///   registered session actor of its scene (3 m).
pub fn validate_routes() -> Result<(), String> {
    for r in Route::ALL {
        if r.reverse().reverse() != r
            || r.source_scene() == r.destination_scene()
            || !r.arrival_clear_of_return()
        {
            return Err(format!("Route {r:?} drifted"));
        }
        let arrival = r.exit().arrival;
        for e in planes(r.destination_scene()) {
            if on_plane(arrival, e, 0., 1.5) {
                return Err(format!("Route {r:?} arrives on a walking plane"));
            }
        }
    }
    for a in arrivals(ch2::ALZADAAL_UNDERSEA_RUINS.scene) {
        if on_plane(a, Route::AlzadaalToZhayolm.exit(), 1., 4.) {
            return Err("An Alzadaal arrival stands on the 28F walking plane".into());
        }
    }
    for home in [BRONZE_GATE.home, SHIELD_FOES[0].home] {
        if planes(NAVUKGO_EXECUTION_CHAMBER.scene).any(|e| on_plane(home, e, 1., 4.))
            || arrivals(NAVUKGO_EXECUTION_CHAMBER.scene).any(|a| a.distance(home) < 4.)
        {
            return Err("The Shield of Diplomacy arena crowds a Navukgo passage".into());
        }
    }
    for d in SESSION_SPEAKERS {
        if d.name.is_empty() || (d.id >> 12) != (0x01000 | u32::from(d.area)) {
            return Err(format!("{} drifted from its owned row", d.name));
        }
        if planes(d.scene).any(|e| on_plane(d.home, e, 1., 4.)) {
            return Err(format!("{} stands on a walking plane", d.name));
        }
        if arrivals(d.scene).any(|a| a.distance(d.home) < 3.) {
            return Err(format!("{} crowds an arrival", d.name));
        }
        let others = crate::session_actors::REGISTRY
            .iter()
            .flat_map(|t| t.actors.iter())
            .filter(|o| o.scene == d.scene && o.id != d.id)
            .map(|o| o.home.distance(d.home))
            .fold(f32::INFINITY, f32::min);
        if others < 3. {
            return Err(format!("{} crowds another session actor", d.name));
        }
    }
    Ok(())
}

/// What the Decorative Bronze Gate says (Shield of Diplomacy): before the
/// mission, while it is due, while the fight is open and after the win.
pub fn gate_pages(completed: u8, open: bool) -> Vec<String> {
    use crate::mission_line::SHIELD_OF_DIPLOMACY;
    let line = if completed > SHIELD_OF_DIPLOMACY {
        "The bronze gate stands open on an empty chamber. Khimaira 13 will kill no more condemned."
    } else if open {
        "The gate grinds open and a beast of the Imperial executioners bounds out. Defeat Khimaira 13."
    } else if completed == SHIELD_OF_DIPLOMACY {
        "Something heavy paces behind the bronze. The delegation's envoy waits on your word. Examine the gate again to face what is kept here."
    } else {
        "An ornate bronze gate, shut fast."
    };
    vec![line.to_owned()]
}
