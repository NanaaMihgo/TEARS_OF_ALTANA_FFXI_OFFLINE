//! Treasures of Aht Urhgan chapter six (checkpoint 28H): Nyzul Isle,
//! admitted after Talacca Cove as a landscape with an authored population;
//! its host-only link from the Alzadaal Undersea Ruins; missions 42 Path of
//! Darkness and 44 Nashmeira's Plea as real fights; and the content of
//! missions 38 to 44 (`toau_missions`). The line stops at 45 Ragnarok.
//!
//! Every zone, name and rig here comes from the owned installation
//! (`target/owned-zone-discovery/toau-ch6-candidate-r1/IDENTIFICATION.md`).
//! Structure comes only from BG-Wiki (structure only, fetched 2026-11-05):
//! "Nyzul Isle", "Aht Urhgan Mission 38" to "Aht Urhgan Mission 45", "Path of
//! Darkness" and "Nashmeira's Plea".
//!
//! **The fights** (both opened at the blank target `???`, Nyzul Isle row
//! 855, standing in for the blank target and Runic Seal of the Nyzul Isle
//! Staging Point):
//! - Path of Darkness (`battlefield::AHT_URHGAN[6]`), fought in waves
//!   ([`DARKNESS_WAVES`], `battlefield::Ledger::in_wave`): four Imperial Gear
//!   (rows 526-529), then three Imperial Gears (rows 530-532; the table's
//!   fourth, row 533, is not staged: a battlefield holds at most eight
//!   opponents), then Amnaf (row 525, her second row) on the owned Soulflayer
//!   rig (`ROM/249/65.DAT` [mind], 28D's export). BG-Wiki: Amnaf with four
//!   Imperial Gears twice, then Amnaf as a Soulflayer; her warps between
//!   rooms, her first form (row 524) and Naja Salaheem's help are not
//!   modelled. The Gears stand on the Hume stand-in: the only candidate rig
//!   (slot 52113 [arch], images `a_gate`, `gate_att*`) previews as a gate
//!   flanked by two towers (an Archaic Rampart, not a Gear), so no owned
//!   Gears rig is confirmed.
//! - Nashmeira's Plea (`battlefield::AHT_URHGAN[7]`), fought one opponent at
//!   a time ([`PLEA_FOES`] in order, `battlefield::Ledger::in_turn`): Raubahn
//!   (row 537), Raubahn again (row 862, his re-raise), Razfahd (row 535), all
//!   on the Hume stand-in, then Alexander (row 536) on the owned Alexander
//!   rig (`ROM4/12/122.DAT` [alex], the `owned-hidden-defeat` export).
//!   BG-Wiki gives Raubahn re-raising twice (three stands); Nyzul Isle's table
//!   holds two Raubahn rows, so two stands are staged. 45 minutes (BG-Wiki).
//!
//! Each opponent is hidden until its battlefield opens and its wave or turn
//! comes; the cutscenes, Nashmeira's escort and the allies are not modelled.
//!
//! [`Route`]: BG-Wiki "Nyzul Isle" gives it as an instance reached from the
//! Alzadaal Undersea Ruins (the Nyzul Isle Staging Point). Here it is a
//! host-only STAND-IN passage (the 27N teleport mechanism) between an
//! Alzadaal Runic Portal row (101; which portal row serves the staging point
//! is not established) on the hall floor west of the Undersea Scouting
//! arrival and Nyzul Isle's Rune of Transfer (row 721), both session actors,
//! refused on foot ([`blocker`]). Every plane, arrival and placement is an
//! authored stand-in on sampled collision floor, not a decoded retail zone
//! line. Nyzul Isle's map holds several disjoint floor complexes over void;
//! only the north-west one (a great hall with a throne apse, four side rooms
//! and their corridors) is staged.
//!
//! Without the 28H capability (`toau_chapter_six`, see
//! [`validate_chapter_six`]) nothing here is consulted, so the 28G catalog
//! (`toau-working-r8`) stays valid with its stop at Stirrings of War.
use crate::aht_urhgan_zones::{self as az, Zone};
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit, Resident};
use crate::toau_chapter_five as ch5;
use crate::toau_chapter_four as ch4;
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::zilart_zones::{Hostile, HUME_STANDIN};
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

/// Nyzul Isle (ordinal 77), owned `ROM4/0/30.DAT` [d_at].
pub const NYZUL_ISLE: Zone = Zone {
    area: l::NYZUL_ISLE,
    scene: l::NYZUL_ISLE_SCENE,
    name: "Nyzul Isle",
    stem: "nyzul",
    // FNV-1a of the owned entity-name table (slot 6797, ROM4/1/76.DAT).
    entity_source: 0x86e42c897eb3e5b2,
    // Authored: the bake's spawn lies in the central floor complex, which
    // does not connect to the staged north-west complex, so the spawn is
    // the east room beside the Rune of Transfer.
    spawn: Vec3::new(-392., 0., 410.),
};
/// Registry order (`landscapes::VERIFIED` after Talacca Cove).
pub const ZONES: [Zone; 1] = [NYZUL_ISLE];

/// The owned Alexander rig (slot 52129 [alex], images `alxe00-05`,
/// `alex_atk*`): an armoured, fortress-like giant (BG-Wiki "Alexander").
pub const ALEXANDER_MODEL: u64 = 0x9e0771d74960db9e;
/// The 28H rigs new to the stage: (identity, stage file, candidate file,
/// owned DAT, `creature_cache` mode).
pub const RIGS: [(u64, &str, &str, &str, &str); 1] = [(
    ALEXANDER_MODEL,
    "models/alexander.creature",
    "alexander-52129.creature",
    "ROM4/12/122.DAT",
    "owned-hidden-defeat",
)];

// ---------------------------------------------------------------------------
// Population.
// ---------------------------------------------------------------------------

/// Nyzul Isle's resident: the blank target `???` (row 855), standing in for
/// the Nyzul Isle Staging Point's blank target and Runic Seal (BG-Wiki "Path
/// of Darkness" and "Nashmeira's Plea": examine the blank target, enter at
/// the Runic Seal), in the corridor east of the great hall.
pub const NYZUL_MARK: Resident = Resident {
    id: 0x0104d360,
    row: 855,
    name: "???",
    home: Vec3::new(-450., 4., 420.),
};
pub const NYZUL_RESIDENTS: [Resident; 1] = [NYZUL_MARK];
/// The residents of a [`ZONES`] zone.
pub fn residents(area: u16) -> &'static [Resident] {
    match area {
        l::NYZUL_ISLE => &NYZUL_RESIDENTS,
        _ => &[],
    }
}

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
/// Path of Darkness' wave sizes, in [`DARKNESS_FOES`] order.
pub const DARKNESS_WAVES: [usize; 3] = [4, 3, 1];
/// Path of Darkness' opponents, in wave order: four Imperial Gear at the
/// corners of the north room, three Imperial Gears in the south room, then
/// Amnaf at the north room's centre. Authored levels; no EXP or gil.
pub const DARKNESS_FOES: [Hostile; 8] = [
    foe(
        0x0104d20e,
        526,
        "Imperial Gear",
        3670,
        Vec3::new(-429., 0., 452.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d20f,
        527,
        "Imperial Gear",
        3671,
        Vec3::new(-413., 0., 452.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d210,
        528,
        "Imperial Gear",
        3672,
        Vec3::new(-429., 0., 468.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d211,
        529,
        "Imperial Gear",
        3673,
        Vec3::new(-413., 0., 468.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d212,
        530,
        "Imperial Gears",
        3674,
        Vec3::new(-428., 0., 382.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d213,
        531,
        "Imperial Gears",
        3675,
        Vec3::new(-413., -0.05, 394.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d214,
        532,
        "Imperial Gears",
        3676,
        Vec3::new(-421., 0., 392.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d20d,
        525,
        "Amnaf",
        3677,
        Vec3::new(-421., 1., 460.),
        ch2::SOULFLAYER_MODEL,
    ),
];
/// Nashmeira's Plea's opponents, in turn order: Raubahn and his re-raise on
/// either side of the great hall, Razfahd at its centre, Alexander before
/// the throne apse. Authored levels; no EXP or gil.
pub const PLEA_FOES: [Hostile; 4] = [
    foe(
        0x0104d219,
        537,
        "Raubahn",
        3678,
        Vec3::new(-485., 4., 405.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d367,
        862,
        "Raubahn",
        3679,
        Vec3::new(-485., 4., 435.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d217,
        535,
        "Razfahd",
        3680,
        Vec3::new(-473., 3.95, 420.),
        HUME_STANDIN,
    ),
    foe(
        0x0104d218,
        536,
        "Alexander",
        3681,
        Vec3::new(-492., 4., 420.),
        ALEXANDER_MODEL,
    ),
];
/// Nyzul Isle's field hostiles: a Psycheflayer (row 93, the owned Soulflayer
/// rig) and a Draugar (row 65, the armed-skeleton rig 28E uses for the
/// Draugar), in the small rooms north and south of the east room.
pub const NYZUL_HOSTILES: [Hostile; 2] = [
    foe(
        0x0104d05d,
        93,
        "Psycheflayer",
        3682,
        Vec3::new(-380., 0., 455.),
        ch2::SOULFLAYER_MODEL,
    ),
    foe(
        0x0104d041,
        65,
        "Draugar",
        3683,
        Vec3::new(-380., 0., 385.),
        ch3::DRAUGAR_MODEL,
    ),
];
/// The field hostiles of a [`ZONES`] zone.
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::NYZUL_ISLE => &NYZUL_HOSTILES,
        _ => &[],
    }
}
/// The battlefield foes staged in a [`ZONES`] zone: both fights' opponents.
pub fn battlefield_foes(area: u16) -> impl Iterator<Item = &'static Hostile> {
    let here = area == l::NYZUL_ISLE;
    DARKNESS_FOES
        .iter()
        .chain(PLEA_FOES.iter())
        .filter(move |_| here)
}

/// An admitted 28H zone's population: exactly its resident (interactable),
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

/// Whether a catalog carries the 28H zone: `Ok(false)` without it
/// (`toau-working-r8` and earlier), `Ok(true)` with Nyzul Isle exactly once
/// in its exact population beside the 28G shape (`validate_chapter_five`),
/// an error for anything else.
pub fn validate_chapter_six(populations: &[crate::area::Definition]) -> Result<bool, String> {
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
        _ if ch5::validate_chapter_five(populations)? => Ok(true),
        _ => Err(
            "Nyzul Isle needs the Jade Sepulcher, Periqia and Talacca Cove; preserve saves".into(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Routes.
// ---------------------------------------------------------------------------

/// Every 28H connection row, both directions of the one host-only link (see
/// the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    AlzadaalToNyzul,
    NyzulToAlzadaal,
}
impl Route {
    pub const ALL: [Self; 2] = [Self::AlzadaalToNyzul, Self::NyzulToAlzadaal];
    fn source(self) -> Zone {
        match self {
            Self::AlzadaalToNyzul => ch2::ALZADAAL_UNDERSEA_RUINS,
            Self::NyzulToAlzadaal => NYZUL_ISLE,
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
            Self::AlzadaalToNyzul => Self::NyzulToAlzadaal,
            Self::NyzulToAlzadaal => Self::AlzadaalToNyzul,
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
            // Behind the Runic Portal at the west wall of the Alzadaal hall
            // (y 0, a 0.4 m skirting at the wall), walking -X. Arrival in
            // Nyzul Isle's east room, facing west toward the great hall.
            Self::AlzadaalToNyzul => e(
                Axis::X,
                146.,
                -1.,
                [-2., 2.],
                [-1.1, 1.9],
                Vec3::new(-373., 0., 420.),
                -FRAC_PI_2,
            )
            .camera_yaw(std::f32::consts::FRAC_PI_2),
            // Behind the Rune of Transfer at the east wall of Nyzul Isle's
            // east room (y 0), walking +X. Arrival in the Alzadaal hall,
            // facing east.
            Self::NyzulToAlzadaal => e(
                Axis::X,
                -364.,
                1.,
                [416., 424.],
                [-1.5, 1.5],
                Vec3::new(155., 0., 0.),
                FRAC_PI_2,
            )
            .camera_yaw(-std::f32::consts::FRAC_PI_2),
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

/// The host-only Nyzul Isle stand-in's devices, session actors the authority
/// adds with the 28H capability, in this order: an Alzadaal Runic Portal
/// (row 101; the table holds two portal rows, and which one serves the Nyzul
/// Isle Staging Point is not established; row 102 is 28D's) and Nyzul Isle's
/// Rune of Transfer (row 721). Both objects, authored on sampled collision
/// floor.
pub const DEVICES: [SessionActor; 2] = [
    SessionActor {
        scene: ch2::ALZADAAL_UNDERSEA_RUINS.scene,
        area: ch2::ALZADAAL_UNDERSEA_RUINS.area,
        id: 0x0104806c,
        row: 101,
        name: "Runic Portal",
        home: Vec3::new(149.5, 0., 0.),
    },
    SessionActor {
        scene: NYZUL_ISLE.scene,
        area: NYZUL_ISLE.area,
        id: 0x0104d2d2,
        row: 721,
        name: "Rune of Transfer",
        home: Vec3::new(-367.5, 0., 420.),
    },
];
/// Light of Judgment's speaker (BG-Wiki "Aht Urhgan Mission 41": Rodin-Comidin
/// outside the Automaton Workshop, I-7): Whitegate row 110, authored on the
/// paved court north-west of Naja Salaheem (not a retail position).
pub const RODIN_COMIDIN: SessionActor = SessionActor {
    scene: az::AHT_URHGAN_WHITEGATE.scene,
    area: az::AHT_URHGAN_WHITEGATE.area,
    id: 0x01032079,
    row: 110,
    name: "Rodin-Comidin",
    home: Vec3::new(8., 0., 22.),
};
/// Unraveling Reason's speaker (BG-Wiki "Aht Urhgan Mission 40": the
/// cutscene ends at the Leypoint in Wajaom Woodlands): Wajaom row 531,
/// authored on the sunken trail south-west of the spawn (retail J-8 is not
/// staged).
pub const WAJAOM_LEYPOINT: SessionActor = SessionActor {
    scene: az::WAJAOM_WOODLANDS.scene,
    area: az::WAJAOM_WOODLANDS.area,
    id: 0x0103321e,
    row: 531,
    name: "Leypoint",
    home: Vec3::new(-11., 15.977736, -72.),
};
/// The 28H session speakers, in this order: Pherimociel (the Chains of
/// Promathia session speaker of Ru'Lude Gardens, one actor shared by both
/// lines; for this line he only points to the Leypoint while Unraveling
/// Reason is due, see [`pherimociel_pages`]), Rodin-Comidin and the Wajaom
/// Leypoint.
pub const SESSION_SPEAKERS: [SessionActor; 3] = [
    crate::cop_missions::PHERIMOCIEL,
    RODIN_COMIDIN,
    WAJAOM_LEYPOINT,
];

/// The device of host-only route `r`.
pub fn device(r: Route) -> SessionActor {
    match r {
        Route::AlzadaalToNyzul => DEVICES[0],
        Route::NyzulToAlzadaal => DEVICES[1],
    }
}
/// The host-only route whose device `actor` of `scene` is.
pub fn device_route(scene: u64, actor: u32) -> Option<Route> {
    Route::ALL.into_iter().find(|r| {
        let d = device(*r);
        d.scene == scene && d.id == actor
    })
}
/// Whether route `r`'s device answers (`completed` steps): into Nyzul Isle
/// once Path of Darkness is due; out of it always.
pub fn open(r: Route, completed: u8) -> bool {
    match r {
        Route::AlzadaalToNyzul => completed >= crate::mission_line::PATH_OF_DARKNESS,
        Route::NyzulToAlzadaal => true,
    }
}
/// The teleport request for examining device `device` (`home`) of route `r`.
pub fn request(r: Route, device: u32, home: Vec3) -> crate::teleport::Request {
    crate::teleport::Request {
        scene: r.source_scene(),
        device,
        home,
        destination: r.destination_scene(),
        row: r.row(),
    }
}
/// What a device says, for an `eligible` character (a nation campaign
/// career) whose route is `open`.
pub fn pages(r: Route, open: bool, eligible: bool) -> Vec<String> {
    let line = match (r, eligible, open) {
        (_, false, _) => {
            "The rune does not answer. Only a sworn adventurer with a nation's campaign may use it."
        }
        (Route::AlzadaalToNyzul, true, true) => {
            "The Runic Portal hums. It will carry you to Nyzul Isle."
        }
        (Route::NyzulToAlzadaal, true, _) => {
            "The Rune of Transfer glows. It will carry you back to the Alzadaal Undersea Ruins."
        }
        _ => "The Runic Portal is dark. You have no route to Nyzul Isle yet.",
    };
    vec![line.to_owned()]
}
/// Walking a host-only row is always refused; no other row is refused here.
pub fn blocker(source: u64, destination: u64) -> Option<&'static str> {
    Route::ALL
        .into_iter()
        .any(|r| r.source_scene() == source && r.destination_scene() == destination)
        .then_some("The rune is examined, not walked through.")
}

/// Every walking plane of `scene` from the 28A to 28H rows.
fn planes(scene: u64) -> impl Iterator<Item = Exit> {
    Route::ALL
        .into_iter()
        .filter(move |r| r.source_scene() == scene)
        .map(Route::exit)
        .chain(
            ch5::Route::ALL
                .into_iter()
                .filter(move |r| r.source_scene() == scene)
                .map(ch5::Route::exit),
        )
        .chain(
            ch4::Route::ALL
                .into_iter()
                .filter(move |r| r.source_scene() == scene)
                .map(ch4::Route::exit),
        )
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
/// Every arrival into `scene` from the 28A to 28H rows.
fn arrivals(scene: u64) -> impl Iterator<Item = Vec3> {
    Route::ALL
        .into_iter()
        .filter(move |q| q.destination_scene() == scene)
        .map(|q| q.exit().arrival)
        .chain(
            ch5::Route::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
        .chain(
            ch4::Route::ALL
                .into_iter()
                .filter(move |q| q.destination_scene() == scene)
                .map(|q| q.exit().arrival),
        )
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
fn nearest_other_session_actor(d: &SessionActor) -> f32 {
    crate::session_actors::REGISTRY
        .iter()
        .flat_map(|t| t.actors.iter())
        .filter(|o| o.scene == d.scene && o.id != d.id)
        .map(|o| o.home.distance(d.home))
        .fold(f32::INFINITY, f32::min)
}

/// The authored rows, checked whenever the capability is on:
/// - each route reverses to itself, its arrival clear of the return plane
///   and of every walking plane of its zone, and the earlier arrivals of the
///   Alzadaal Undersea Ruins stay clear of the new plane;
/// - the blank target and every opponent and field hostile stand clear of
///   every walking plane and arrival of Nyzul Isle;
/// - each device is in its departure zone's owned identity range, 3-8 m from
///   the arrival of the route back and 2.5-4 m in front of its own plane
///   (inside its lateral window), clear of every other walking plane and
///   arrival of its zone and at least 3 m from every other registered
///   session actor of its scene;
/// - each new session speaker is in its zone's owned identity range, clear
///   of every walking plane and arrival of its zone and at least 3 m from
///   every other registered session actor of its scene (Pherimociel is
///   checked as Chains of Promathia registered him).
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
    for r in Route::ALL {
        if ZONES.iter().any(|z| z.scene == r.source_scene()) {
            continue;
        }
        let new = r.exit();
        for a in arrivals(r.source_scene()) {
            if a != r.reverse().exit().arrival && on_plane(a, new, 1., 4.) {
                return Err(format!("An earlier arrival stands on the {r:?} plane"));
            }
        }
    }
    for z in ZONES {
        for home in residents(z.area)
            .iter()
            .map(|r| r.home)
            .chain(battlefield_foes(z.area).map(|h| h.home))
            .chain(field_hostiles(z.area).iter().map(|h| h.home))
        {
            if planes(z.scene).any(|e| on_plane(home, e, 1., 4.))
                || arrivals(z.scene).any(|a| a.distance(home) < 4.)
            {
                return Err(format!("A {} actor crowds a passage", z.name));
            }
        }
    }
    for r in Route::ALL {
        let d = device(r);
        if d.scene != r.source_scene()
            || d.area != r.source_area()
            || d.name.is_empty()
            || (d.id >> 12) != (0x01000 | u32::from(d.area))
            || device_route(d.scene, d.id) != Some(r)
        {
            return Err(format!("Device {} drifted from its route", d.name));
        }
        let back = r.reverse().exit().arrival;
        if !(3. ..8.).contains(&back.distance(d.home)) {
            return Err(format!("Device {} is not beside its arrival", d.name));
        }
        if arrivals(d.scene).any(|a| a.distance(d.home) < 3.) {
            return Err(format!("Device {} crowds an arrival", d.name));
        }
        let own = r.exit();
        let (along, across) = match own.axis {
            Axis::X => (d.home.x, d.home.z),
            Axis::Z => (d.home.z, d.home.x),
        };
        let behind = (own.plane - along) * own.outward;
        if !(2.5..=4.).contains(&behind) || across < own.lateral[0] || across > own.lateral[1] {
            return Err(format!("Device {} is not before its plane", d.name));
        }
        for e in planes(d.scene).filter(|e| *e != own) {
            if on_plane(d.home, e, 1., 4.) {
                return Err(format!("Device {} stands on a walking plane", d.name));
            }
        }
        if nearest_other_session_actor(&d) < 3. {
            return Err(format!("Device {} crowds another session actor", d.name));
        }
    }
    for d in [RODIN_COMIDIN, WAJAOM_LEYPOINT] {
        if d.name.is_empty() || (d.id >> 12) != (0x01000 | u32::from(d.area)) {
            return Err(format!("{} drifted from its owned row", d.name));
        }
        if planes(d.scene).any(|e| on_plane(d.home, e, 1., 4.)) {
            return Err(format!("{} stands on a walking plane", d.name));
        }
        if arrivals(d.scene).any(|a| a.distance(d.home) < 3.) {
            return Err(format!("{} crowds an arrival", d.name));
        }
        if nearest_other_session_actor(&d) < 3. {
            return Err(format!("{} crowds another session actor", d.name));
        }
    }
    if SESSION_SPEAKERS[0] != crate::cop_missions::PHERIMOCIEL {
        return Err("Pherimociel drifted from the Chains of Promathia speaker".into());
    }
    // The earlier session devices of Alzadaal stay clear of the new plane.
    for d in ch2::DEVICES.iter() {
        for r in Route::ALL
            .into_iter()
            .filter(|r| r.source_scene() == d.scene)
        {
            if on_plane(d.home, r.exit(), 1., 4.) {
                return Err(format!("{} stands on a new walking plane", d.name));
            }
        }
    }
    let darkness = DARKNESS_WAVES.iter().sum::<usize>();
    if darkness != DARKNESS_FOES.len()
        || DARKNESS_FOES.len() > 8
        || PLEA_FOES.last().map(|h| h.model) != Some(ALEXANDER_MODEL)
        || DARKNESS_FOES.last().map(|h| h.model) != Some(ch2::SOULFLAYER_MODEL)
    {
        return Err("Nyzul Isle fights drifted from their waves".into());
    }
    Ok(())
}

/// Said by Pherimociel for this line while Unraveling Reason is due.
pub const PHERIMOCIEL_POINTER: &str = "Pherimociel lowers his voice. \"Your Empress's envoy left word for you. Go to the Leypoint in Wajaom Woodlands, south-west of the trail where you first entered the woods. What waits there is not for these gardens.\"";
/// What Pherimociel says for this line, if anything: only while Unraveling
/// Reason is due (he points to the Wajaom Leypoint; the step completes
/// there). Never a completion, so one talk never advances both lines.
pub fn pherimociel_pages(completed: u8) -> Option<Vec<String>> {
    (completed == crate::mission_line::UNRAVELING_REASON)
        .then(|| vec![PHERIMOCIEL_POINTER.to_owned()])
}

/// What the blank target says: before Path of Darkness, while either fight
/// is due (with or without the route), while one is open, between them and
/// after Nashmeira's Plea. `None` for any other actor.
pub fn device_pages(actor: u32, completed: u8, has_route: bool, open: bool) -> Option<Vec<String>> {
    use crate::mission_line::{NASHMEIRAS_PLEA, PATH_OF_DARKNESS};
    if actor != NYZUL_MARK.id {
        return None;
    }
    let line = if open && completed == PATH_OF_DARKNESS {
        "Gears grind awake in the north room, and Amnaf's laughter echoes behind them. Destroy the Imperial Gears, then face Amnaf."
    } else if open {
        "Raubahn steps into the great hall, his blade drawn, and Razfahd waits behind him at the throne. Defeat them, and whatever answers their call."
    } else if completed > NASHMEIRAS_PLEA {
        return Some(vec![
            "The great hall is silent. Alexander's light has gone out of Nyzul Isle.".to_owned(),
            crate::toau_missions::RAGNAROK_NOTE.to_owned(),
        ]);
    } else if completed == NASHMEIRAS_PLEA {
        "Footsteps sound in the great hall: Raubahn, and Razfahd behind him. Examine the mark again to face them."
    } else if completed > PATH_OF_DARKNESS {
        "The mark is quiet. Amnaf is gone from Nyzul Isle."
    } else if completed == PATH_OF_DARKNESS && has_route {
        "Rodin-Comidin's route leads here. Something stirs in the rooms beyond. Examine the mark again to go on."
    } else if completed == PATH_OF_DARKNESS {
        "A faint mark on the floor. Without Rodin-Comidin's route you cannot read it."
    } else {
        "A faint mark on the floor, worn by many feet."
    };
    Some(vec![line.to_owned()])
}
