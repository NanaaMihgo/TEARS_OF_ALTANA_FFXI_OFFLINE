//! Treasures of Aht Urhgan chapter two (checkpoint 28D): Nashmau, Caedarva
//! Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins, admitted after
//! Bhaflau Thickets as landscapes with authored populations, their routes,
//! and the content of missions 9 to 14 (`toau_missions`).
//!
//! Every zone, name and rig here comes from the owned installation
//! (`target/owned-zone-discovery/toau-ch2-candidate-r1/IDENTIFICATION.md`).
//! Structure comes only from BG-Wiki (structure only, fetched 2026-11-04):
//! "Nashmau", "Caedarva Mire", "Aydeewa Subterrane", "Alzadaal Undersea
//! Ruins", "Wajaom Woodlands", "Ameretat", "Undersea Scouting", "Royal
//! Puppeteer", "Lost Kingdom" and "Aht Urhgan Mission 14".
//!
//! Routes ([`Route`]), all authored stand-ins on sampled collision floor (not
//! decoded retail zone lines or placements):
//! - on foot, per BG-Wiki's zone pages: Nashmau ↔ Caedarva Mire (Nashmau's
//!   west exit, the way Lost Kingdom goes), Aydeewa Subterrane ↔ Wajaom
//!   Woodlands and ↔ Bhaflau Thickets, the Alzadaal Undersea Ruins ↔ Bhaflau
//!   Thickets and ↔ Caedarva Mire. BG-Wiki's Wajaom page lists no Caedarva
//!   line and its Nashmau page puts Nashmau's land exits into Caedarva, so
//!   those are the links staged;
//! - host-only, taken by examining a device (a session actor, the 27N
//!   teleport mechanism) and refused on foot ([`blocker`]):
//!   - the Silver Sea ferry Aht Urhgan Whitegate ↔ Nashmau (its ship zones do
//!     not parse, `toau-scoping-r1`), answering a nation campaign career, in
//!     the 28A ferry's style;
//!   - the Undersea Scouting route Whitegate ↔ the Alzadaal Undersea Ruins:
//!     retail goes through the Runic Portal to the Nyzul Isle Staging Point
//!     and through the Bhaflau Remnants (a Salvage zone not in this world);
//!     here one Runic Portal leg stands in for the whole route. It answers
//!     once Undersea Scouting is due.
//!
//! Without the 28D capability (`toau_chapter_two`, see
//! [`validate_chapter_two`]) nothing here is consulted, so the 28C catalog
//! (`toau-working-r3`) stays valid with its stop at Undersea Scouting.
use crate::aht_urhgan_zones::{self as az, Zone};
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit, Resident};
use crate::zilart_zones::{Hostile, HUME_STANDIN};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Nashmau (ordinal 53), owned `ROM4/0/6.DAT` [t_gu], the Silver Sea port.
pub const NASHMAU: Zone = Zone {
    area: l::NASHMAU,
    scene: l::NASHMAU_SCENE,
    name: "Nashmau",
    stem: "nashmau",
    // FNV-1a of the owned entity-name table (slot 6773, ROM4/1/52.DAT).
    entity_source: 0xa16d90d33bccfc95,
    // The bake's exploration spawn, in the town court above the piers.
    spawn: Vec3::new(-1.3333334, 0., -21.333334),
};
/// Caedarva Mire (ordinal 79), owned `ROM4/0/32.DAT` [f_go].
pub const CAEDARVA_MIRE: Zone = Zone {
    area: l::CAEDARVA_MIRE,
    scene: l::CAEDARVA_MIRE_SCENE,
    name: "Caedarva Mire",
    stem: "caedarva",
    // FNV-1a of the owned entity-name table (slot 6799, ROM4/1/78.DAT).
    entity_source: 0xa6bb01f0f8fb32cb,
    // The bake's exploration spawn, on an eastern perch; the staged routes
    // arrive on the western plateau instead (see `Route`).
    spawn: Vec3::new(85.333336, 23.833332, -85.333336),
};
/// Aydeewa Subterrane (ordinal 68), owned `ROM4/0/21.DAT` [d_ri].
pub const AYDEEWA_SUBTERRANE: Zone = Zone {
    area: l::AYDEEWA_SUBTERRANE,
    scene: l::AYDEEWA_SUBTERRANE_SCENE,
    name: "Aydeewa Subterrane",
    stem: "aydeewa",
    // FNV-1a of the owned entity-name table (slot 6788, ROM4/1/67.DAT).
    entity_source: 0x32e16b37d0948e3f,
    // The bake's exploration spawn, in a cavern floor.
    spawn: Vec3::new(-17.382307, -39.37004, -12.691677),
};
/// Alzadaal Undersea Ruins (ordinal 72), owned `ROM4/0/25.DAT` [d_at].
pub const ALZADAAL_UNDERSEA_RUINS: Zone = Zone {
    area: l::ALZADAAL_UNDERSEA_RUINS,
    scene: l::ALZADAAL_UNDERSEA_RUINS_SCENE,
    name: "Alzadaal Undersea Ruins",
    stem: "alzadaal",
    // FNV-1a of the owned entity-name table (slot 6792, ROM4/1/71.DAT).
    entity_source: 0xbca264fcd5b949c5,
    // The bake's exploration spawn, on a tiled terrace.
    spawn: Vec3::new(7.2301, 4., 71.13781),
};
/// Registry order (`landscapes::VERIFIED` after Bhaflau Thickets); kept
/// apart from the 28A/28C zones so `toau-working-r1` to `r3` stay valid.
pub const ZONES: [Zone; 4] = [
    NASHMAU,
    CAEDARVA_MIRE,
    AYDEEWA_SUBTERRANE,
    ALZADAAL_UNDERSEA_RUINS,
];

// ---------------------------------------------------------------------------
// Populations.
// ---------------------------------------------------------------------------

/// Nashmau's resident: Pyopyoroon, Royal Puppeteer's speaker (BG-Wiki
/// "Royal Puppeteer": Nashmau H-7). Owned row 60; authored placement on the
/// town floor (y 0), sampled from the candidate bake.
pub const PYOPYOROON: Resident = Resident {
    id: 0x01035044,
    row: 60,
    name: "Pyopyoroon",
    home: Vec3::new(10., 0., 40.),
};
/// Caedarva Mire's resident: Jazaraat's Headstone (BG-Wiki "Lost Kingdom":
/// examined to call Jazaraat). Owned row 485 (`0x0104f1ef`). Retail's E-10 is
/// in a western area the staged routes do not reach (Caedarva's terraces walk
/// only downhill), so the placement is authored on the western plateau where
/// both routes arrive (y 7.5).
pub const HEADSTONE: Resident = Resident {
    id: 0x0104f1ef,
    row: 485,
    name: "Jazaraat's Headstone",
    home: Vec3::new(-20., 7.5, -440.),
};
/// The Alzadaal Undersea Ruins' resident: the object examined at the end of
/// the Undersea Scouting route, standing in for the retail zone-in cutscene.
/// The owned Runic Seal (row 99, `0x0104806a`), authored on the tiled hall
/// floor east of the route's arrival (y 0).
pub const UNDERSEA_SPEAKER: Resident = Resident {
    id: 0x0104806a,
    row: 99,
    name: "Runic Seal",
    home: Vec3::new(212., 0., 14.),
};
pub const NASHMAU_RESIDENTS: [Resident; 1] = [PYOPYOROON];
pub const CAEDARVA_RESIDENTS: [Resident; 1] = [HEADSTONE];
pub const ALZADAAL_RESIDENTS: [Resident; 1] = [UNDERSEA_SPEAKER];
/// The residents of a [`ZONES`] zone.
pub fn residents(area: u16) -> &'static [Resident] {
    match area {
        l::NASHMAU => &NASHMAU_RESIDENTS,
        l::CAEDARVA_MIRE => &CAEDARVA_RESIDENTS,
        l::ALZADAAL_UNDERSEA_RUINS => &ALZADAAL_RESIDENTS,
        _ => &[],
    }
}

/// Owned creature rigs of the second monster block (or the base block),
/// converted with `creature_cache` and confirmed by preview
/// (`toau-ch2-candidate-r1/rig-previews.png`): (identity, stage file,
/// candidate file, owned DAT, conversion mode).
pub const MORBOL_MODEL: u64 = 0xb26df6a9d6ac2095;
pub const IMP_MODEL: u64 = 0x735159ae350522d4;
pub const LAMIA_MODEL: u64 = 0x624ed3a827e1002c;
pub const SOULFLAYER_MODEL: u64 = 0x051677b3dd1182a2;
pub const RIGS: [(u64, &str, &str, &str, &str); 4] = [
    // Slot 1678 [moru] (the base monster block): a green morbol. BG-Wiki
    // ("Ameretat") gives the Morbol family; which colour variant is the
    // Great Ameretat's is not established.
    (
        MORBOL_MODEL,
        "models/morbol.creature",
        "morbol-1678.creature",
        "ROM/333/29.DAT",
        "owned",
    ),
    // Slot 52021, image `imp`: a winged imp.
    (
        IMP_MODEL,
        "models/imp.creature",
        "imp-52021.creature",
        "ROM4/12/60.DAT",
        "owned",
    ),
    // Slot 51935, image `lamia01`: a serpent-tailed woman.
    (
        LAMIA_MODEL,
        "models/lamia.creature",
        "lamia-51935.creature",
        "ROM4/8/36.DAT",
        "owned-hidden-defeat",
    ),
    // Slot 52070 [mind], image `mind_f01`: a robed, tentacle-faced caster.
    (
        SOULFLAYER_MODEL,
        "models/soulflayer.creature",
        "soulflayer-52070.creature",
        "ROM/249/65.DAT",
        "owned",
    ),
];

const fn on(id: u32, name: &'static str, enemy: u32, home: Vec3, model: u64) -> Hostile {
    Hostile {
        id,
        row: id & 0xfff,
        name,
        enemy,
        home,
        model,
    }
}
/// Lost Kingdom's opponent: Jazaraat (Caedarva row `0x15a`), a Fomor NM in
/// retail, on the Hume stand-in (no owned Fomor rig is confirmed), hidden
/// until the Headstone opens the battlefield. Authored level; no EXP or gil.
pub const JAZARAAT_FOES: [Hostile; 1] = [on(
    0x0104f15a,
    "Jazaraat",
    3620,
    Vec3::new(-13., 7.37501, -446.),
    HUME_STANDIN,
)];
/// Aydeewa Subterrane's field hostiles: the Great Ameretats (Morbol family,
/// BG-Wiki "Ameretat"/"Royal Puppeteer": they drop Jody's acid) on the owned
/// Morbol rig. Authored levels, EXP and gil and placements.
pub const AYDEEWA_HOSTILES: [Hostile; 3] = [
    on(
        0x01044061,
        "Great Ameretat",
        3621,
        Vec3::new(100., -11.476798, 144.),
        MORBOL_MODEL,
    ),
    on(
        0x0104406d,
        "Great Ameretat",
        3622,
        Vec3::new(94., -11.319881, 136.),
        MORBOL_MODEL,
    ),
    on(
        0x0104406e,
        "Great Ameretat",
        3623,
        Vec3::new(-154., -20.801802, 90.),
        MORBOL_MODEL,
    ),
];
/// Caedarva Mire's field hostiles, in the lowland below the plateau, on the
/// owned Imp, Soulflayer and Lamia rigs. Authored stats and placements.
pub const CAEDARVA_HOSTILES: [Hostile; 3] = [
    on(
        0x0104f07f,
        "Heraldic Imp",
        3624,
        Vec3::new(0., 0., -480.),
        IMP_MODEL,
    ),
    on(
        0x0104f161,
        "Soulflayer",
        3625,
        Vec3::new(-4., -0.25, -490.),
        SOULFLAYER_MODEL,
    ),
    on(
        0x0104f104,
        "Lamia Idolater",
        3626,
        Vec3::new(20., -0.5, -520.),
        LAMIA_MODEL,
    ),
];
/// The Alzadaal Undersea Ruins' field hostile, on its north terrace: its one
/// field row with a confirmed rig (the Soulflayer).
pub const ALZADAAL_HOSTILES: [Hostile; 1] = [on(
    0x01048001,
    "Nepionic Soulflayer",
    3627,
    Vec3::new(-20., 3.95, 205.),
    SOULFLAYER_MODEL,
)];
/// The field hostiles of a [`ZONES`] zone (Jazaraat is a battlefield foe,
/// see [`battlefield_foes`]).
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::AYDEEWA_SUBTERRANE => &AYDEEWA_HOSTILES,
        l::CAEDARVA_MIRE => &CAEDARVA_HOSTILES,
        l::ALZADAAL_UNDERSEA_RUINS => &ALZADAAL_HOSTILES,
        _ => &[],
    }
}
/// The battlefield foes staged in a [`ZONES`] zone.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    if area == l::CAEDARVA_MIRE {
        &JAZARAAT_FOES
    } else {
        &[]
    }
}
/// Whether defeating `actor` while Royal Puppeteer is due yields Jody's
/// acid: a Great Ameretat of Aydeewa (BG-Wiki "Royal Puppeteer").
pub fn acid_source(area: u16, actor: u32) -> bool {
    area == l::AYDEEWA_SUBTERRANE
        && AYDEEWA_HOSTILES
            .iter()
            .any(|h| h.id == actor && h.model == MORBOL_MODEL)
}

/// An admitted 28D zone's population: exactly its residents (interactable),
/// field hostiles and battlefield foes (hostile), each with its owned
/// identity, row, name and authored placement, bound to the zone's own
/// table.
pub fn validate_population(area: &crate::area::Definition, zone: Zone) -> Result<(), String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let area = &crate::field_spawns::base(area)?;
    let residents = residents(zone.area);
    let hostiles = field_hostiles(zone.area)
        .iter()
        .chain(battlefield_foes(zone.area));
    let expected = residents
        .iter()
        .map(|r| (r.id, r.row, r.name, r.home, crate::area::Role::Interactable))
        .chain(hostiles.map(|h| (h.id, h.row, h.name, h.home, crate::area::Role::Hostile)))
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

/// Whether a catalog carries the 28D zones: `Ok(false)` without any of them
/// (`toau-working-r3` and earlier), `Ok(true)` with every one exactly once in
/// its exact population beside the 28C shape (`validate_chapter_one`), an
/// error for anything in between.
pub fn validate_chapter_two(populations: &[crate::area::Definition]) -> Result<bool, String> {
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
        n if n == ZONES.len() && az::validate_chapter_one(populations)? => Ok(true),
        n if n == ZONES.len() => Err(
            "Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins need Wajaom Woodlands and Bhaflau Thickets"
                .into(),
        ),
        _ => Err(
            "Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins are admitted together, or none; preserve saves"
                .into(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Routes.
// ---------------------------------------------------------------------------

/// How a [`Route`] is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// On foot, both directions always open.
    Walk,
    /// The Silver Sea ferry: host-only, at its device, for a campaign career.
    Ferry,
    /// The Undersea Scouting route: host-only, at its device, once Undersea
    /// Scouting is due.
    Undersea,
}

/// Every 28D connection row, both directions of each link (see the module
/// documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    NashmauToCaedarva,
    CaedarvaToNashmau,
    WajaomToAydeewa,
    AydeewaToWajaom,
    BhaflauToAydeewa,
    AydeewaToBhaflau,
    BhaflauToAlzadaal,
    AlzadaalToBhaflau,
    CaedarvaToAlzadaal,
    AlzadaalToCaedarva,
    WhitegateToNashmau,
    NashmauToWhitegate,
    WhitegateToAlzadaal,
    AlzadaalToWhitegate,
}
impl Route {
    pub const ALL: [Self; 14] = [
        Self::NashmauToCaedarva,
        Self::CaedarvaToNashmau,
        Self::WajaomToAydeewa,
        Self::AydeewaToWajaom,
        Self::BhaflauToAydeewa,
        Self::AydeewaToBhaflau,
        Self::BhaflauToAlzadaal,
        Self::AlzadaalToBhaflau,
        Self::CaedarvaToAlzadaal,
        Self::AlzadaalToCaedarva,
        Self::WhitegateToNashmau,
        Self::NashmauToWhitegate,
        Self::WhitegateToAlzadaal,
        Self::AlzadaalToWhitegate,
    ];
    pub fn kind(self) -> Kind {
        match self {
            Self::WhitegateToNashmau | Self::NashmauToWhitegate => Kind::Ferry,
            Self::WhitegateToAlzadaal | Self::AlzadaalToWhitegate => Kind::Undersea,
            _ => Kind::Walk,
        }
    }
    fn source(self) -> Zone {
        match self {
            Self::NashmauToCaedarva | Self::NashmauToWhitegate => NASHMAU,
            Self::CaedarvaToNashmau | Self::CaedarvaToAlzadaal => CAEDARVA_MIRE,
            Self::WajaomToAydeewa => az::WAJAOM_WOODLANDS,
            Self::AydeewaToWajaom | Self::AydeewaToBhaflau => AYDEEWA_SUBTERRANE,
            Self::BhaflauToAydeewa | Self::BhaflauToAlzadaal => az::BHAFLAU_THICKETS,
            Self::AlzadaalToBhaflau | Self::AlzadaalToCaedarva | Self::AlzadaalToWhitegate => {
                ALZADAAL_UNDERSEA_RUINS
            }
            Self::WhitegateToNashmau | Self::WhitegateToAlzadaal => az::AHT_URHGAN_WHITEGATE,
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
            Self::NashmauToCaedarva => Self::CaedarvaToNashmau,
            Self::CaedarvaToNashmau => Self::NashmauToCaedarva,
            Self::WajaomToAydeewa => Self::AydeewaToWajaom,
            Self::AydeewaToWajaom => Self::WajaomToAydeewa,
            Self::BhaflauToAydeewa => Self::AydeewaToBhaflau,
            Self::AydeewaToBhaflau => Self::BhaflauToAydeewa,
            Self::BhaflauToAlzadaal => Self::AlzadaalToBhaflau,
            Self::AlzadaalToBhaflau => Self::BhaflauToAlzadaal,
            Self::CaedarvaToAlzadaal => Self::AlzadaalToCaedarva,
            Self::AlzadaalToCaedarva => Self::CaedarvaToAlzadaal,
            Self::WhitegateToNashmau => Self::NashmauToWhitegate,
            Self::NashmauToWhitegate => Self::WhitegateToNashmau,
            Self::WhitegateToAlzadaal => Self::AlzadaalToWhitegate,
            Self::AlzadaalToWhitegate => Self::WhitegateToAlzadaal,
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
        let (x, z) = (Axis::X, Axis::Z);
        match self {
            // 28D2: Nashmau's west bridge on the rampart ring (y 6, x -67 to
            // -50), walking -X; the town floor reaches it up the stairs under
            // riser landing rule 2 (`collision::SLOPED_LANDING_SCENES`).
            // Arrival on Caedarva's western plateau, facing east.
            Self::NashmauToCaedarva => e(
                x,
                -64.,
                -1.,
                [1., 7.],
                [4.5, 7.5],
                Vec3::new(-36., 7.5, -460.),
                FRAC_PI_2,
            ),
            // The west lip of Caedarva's plateau (y≈7), walking -X. Arrival
            // (28D2) on Nashmau's west bridge, facing east into the town.
            Self::CaedarvaToNashmau => e(
                x,
                -47.,
                -1.,
                [-476., -444.],
                [5.7, 8.7],
                Vec3::new(-55., 6., 4.),
                FRAC_PI_2,
            ),
            // A cave mouth in Wajaom's sunken channel (y≈18), walking -X.
            // Arrival at the matching cave in Aydeewa, facing -Z.
            Self::WajaomToAydeewa => e(
                x,
                -115.,
                -1.,
                [14., 26.],
                [16.6, 19.6],
                Vec3::new(100., -12., 160.),
                PI,
            ),
            // Aydeewa's eastern cave mouth (y≈-12), walking +X. Arrival in
            // Wajaom's spawn area, facing east.
            Self::AydeewaToWajaom => e(
                x,
                118.,
                1.,
                [176., 184.],
                [-13.4, -10.4],
                Vec3::new(-96., 18.125, 30.),
                FRAC_PI_2,
            ),
            // The tip of Bhaflau's northern plateau's west arm (y≈28),
            // walking +Z. Arrival in Aydeewa's western cave, facing -Z.
            Self::BhaflauToAydeewa => e(
                z,
                106.,
                1.,
                [-120., -100.],
                [26.75, 29.75],
                Vec3::new(-140., -9.114991, 118.),
                PI,
            ),
            // Aydeewa's western cave mouth (y≈-9), walking +X. Arrival on
            // Bhaflau's northern plateau, facing -Z.
            Self::AydeewaToBhaflau => e(
                x,
                -122.,
                1.,
                [136., 144.],
                [-10.4, -7.4],
                Vec3::new(-112., 24.625, 85.),
                PI,
            ),
            // The west end of Bhaflau's northern plateau (y≈23.75), walking
            // -X. Arrival on the Alzadaal north terrace rim, facing -Z.
            Self::BhaflauToAlzadaal => e(
                x,
                -118.,
                -1.,
                [40., 64.],
                [22.25, 25.25],
                Vec3::new(-9., 4., 212.),
                PI,
            ),
            // The raised west rim of Alzadaal's north terrace (y 4), walking
            // +Z. Arrival on Bhaflau's northern plateau, facing east.
            Self::AlzadaalToBhaflau => e(
                z,
                228.,
                1.,
                [-24., -9.],
                [2.5, 5.5],
                Vec3::new(-100., 25.25, 52.),
                FRAC_PI_2,
            ),
            // A trench end in Caedarva's lowland (y≈-5.3), walking -Z.
            // Arrival on Alzadaal's south terrace rim, facing north.
            Self::CaedarvaToAlzadaal => e(
                z,
                -757.,
                -1.,
                [-25., -15.],
                [-6.8, -3.8],
                Vec3::new(0., 4., -160.),
                0.,
            ),
            // The south rim of Alzadaal's south terrace (y 4), walking -Z.
            // Arrival on Caedarva's western plateau (its trench is one way),
            // facing east.
            Self::AlzadaalToCaedarva => e(
                z,
                -188.,
                -1.,
                [-24., -9.],
                [2.5, 5.5],
                Vec3::new(-40., 8., -444.),
                FRAC_PI_2,
            ),
            // The seaward end of Whitegate's north pier walkway (y -2),
            // walking +Z, 3 m past its attendant. Arrival on Nashmau's pier
            // walkway, facing north into the town.
            Self::WhitegateToNashmau => e(
                z,
                143.,
                1.,
                [10., 14.],
                [-3.5, -0.5],
                Vec3::new(12., -2., -94.),
                0.,
            )
            .camera_yaw(std::f32::consts::PI),
            // The seaward end of Nashmau's pier walkway (y -2), walking -Z.
            // Arrival on Whitegate's north pier walkway, facing south.
            Self::NashmauToWhitegate => e(
                z,
                -103.,
                -1.,
                [10., 14.],
                [-3.5, -0.5],
                Vec3::new(12., -2., 134.),
                PI,
            )
            .camera_yaw(0.),
            // Behind the Door: Chamber of Passage on Whitegate's raised
            // eastern platform (y 0.315), walking +Z. Arrival in the
            // Alzadaal hall, facing east (re730: away from the portal).
            Self::WhitegateToAlzadaal => e(
                z,
                29.,
                1.,
                [110., 114.],
                [-1.2, 1.8],
                Vec3::new(200., 0., 30.),
                std::f32::consts::FRAC_PI_2,
            )
            .camera_yaw(-std::f32::consts::FRAC_PI_2),
            // Behind the Alzadaal Runic Portal (y 0), walking -X. Arrival on
            // Whitegate's raised eastern platform, facing south-south-east
            // (re730: away from the door and the Bhaflau plane).
            Self::AlzadaalToWhitegate => e(
                x,
                193.,
                -1.,
                [24., 28.],
                [-1.5, 1.5],
                Vec3::new(116., 0.315, 22.),
                2.8797932,
            )
            .camera_yaw(-0.2617994),
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The 28D (`toau-working-r4`) Nashmau ↔ Caedarva rows, from before
    /// Nashmau's stairs could be climbed: the plane at the foot of the
    /// north-west stair (y 0) and the arrival beside it. A catalog carries
    /// both of these rows or both [`Route::row`]s, never a mix; every other
    /// route has only its current row.
    pub fn stair_foot_row(self) -> Option<String> {
        let mut e = self.exit();
        match self {
            Self::NashmauToCaedarva => {
                (e.plane, e.lateral, e.height) = (-9.5, [17., 21.], [-1.5, 1.5]);
            }
            Self::CaedarvaToNashmau => e.arrival = Vec3::new(-5., 0., 19.),
            _ => return None,
        }
        Some(e.row(self.source_scene(), self.destination_scene()))
    }
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The host-only routes' devices, session actors the authority adds with the
/// 28D capability, in this order: the Silver Sea ferry's Whitegate and
/// Nashmau attendants (people), then the Undersea Scouting route's Whitegate
/// and Alzadaal Runic Portals (objects). Owned identities and rows of each
/// zone's own name table; authored placements on sampled collision floor.
///
/// No owned row of either town names a Silver Sea ferry attendant, so both
/// attendants are authored STAND-INS, as Dieh Yamilsiah is for the 28A
/// ferry: Zarfhid (Whitegate row 11, beside the Ferry-Mhaura ticket NPC
/// Tazhaal at row 10) and Abihaal (Nashmau row 10, the first person row of
/// its table). Whitegate holds one Runic Portal row (49, the 28C portal), so
/// its Undersea Scouting device is the Door: Chamber of Passage (row 41;
/// BG-Wiki "Undersea Scouting": "Enter the Chamber of Passage"). The
/// Alzadaal device is its Runic Portal row 102.
pub const DEVICES: [SessionActor; 4] = [
    SessionActor {
        scene: az::AHT_URHGAN_WHITEGATE.scene,
        area: az::AHT_URHGAN_WHITEGATE.area,
        id: 0x01032011,
        row: 11,
        name: "Zarfhid",
        home: Vec3::new(12., -2., 140.),
    },
    SessionActor {
        scene: NASHMAU.scene,
        area: NASHMAU.area,
        id: 0x01035010,
        row: 10,
        name: "Abihaal",
        home: Vec3::new(12., -2., -100.),
    },
    SessionActor {
        scene: az::AHT_URHGAN_WHITEGATE.scene,
        area: az::AHT_URHGAN_WHITEGATE.area,
        id: 0x01032034,
        row: 41,
        name: "Door: Chamber of Passage",
        home: Vec3::new(112., 0.315, 26.),
    },
    SessionActor {
        scene: ALZADAAL_UNDERSEA_RUINS.scene,
        area: ALZADAAL_UNDERSEA_RUINS.area,
        id: 0x0104806d,
        row: 102,
        name: "Runic Portal",
        home: Vec3::new(196., 0., 26.),
    },
];
/// The device of host-only route `r`.
pub fn device(r: Route) -> Option<SessionActor> {
    match r {
        Route::WhitegateToNashmau => Some(DEVICES[0]),
        Route::NashmauToWhitegate => Some(DEVICES[1]),
        Route::WhitegateToAlzadaal => Some(DEVICES[2]),
        Route::AlzadaalToWhitegate => Some(DEVICES[3]),
        _ => None,
    }
}
/// The host-only route whose device `actor` of `scene` is.
pub fn device_route(scene: u64, actor: u32) -> Option<Route> {
    Route::ALL
        .into_iter()
        .find(|r| device(*r).is_some_and(|d| d.scene == scene && d.id == actor))
}
/// Whether route `r`'s device answers: the ferry for any campaign career, the
/// Undersea Scouting route once that mission is due (`completed` steps).
pub fn open(r: Route, completed: u8) -> bool {
    match r.kind() {
        Kind::Walk | Kind::Ferry => true,
        Kind::Undersea => completed >= crate::mission_line::UNDERSEA_SCOUTING,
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
        (Route::WhitegateToNashmau | Route::NashmauToWhitegate, false, _) => {
            "\"Passage on the Silver Sea is for adventurers sworn to a nation's campaign.\""
        }
        (Route::WhitegateToNashmau, true, _) => {
            "\"The ship for Nashmau sails on the Silver Sea. Step aboard.\""
        }
        (Route::NashmauToWhitegate, true, _) => {
            "\"The ship for Aht Urhgan Whitegate is boarding. Step aboard.\""
        }
        (_, false, _) => "The Runic Portal does not respond. Only a sworn adventurer with a nation's campaign may use it.",
        (Route::WhitegateToAlzadaal, true, true) => {
            "The Runic Portal hums. It will carry you by way of the Nyzul Isle Staging Point and the Remnants into the Alzadaal Undersea Ruins."
        }
        (Route::AlzadaalToWhitegate, true, true) => {
            "The Runic Portal glows. It will carry you back to Aht Urhgan Whitegate."
        }
        (_, true, _) => {
            "The Runic Portal is sealed to you. Salaheem's Sentinels have no undersea patrol for you yet."
        }
    };
    let mut out = String::new();
    if let Some(d) = device(r).filter(|_| r.kind() == Kind::Ferry) {
        out = format!("{}: ", d.name);
    }
    vec![out + line]
}
/// Walking a host-only row is always refused; walking rows are never refused
/// here.
pub fn blocker(source: u64, destination: u64) -> Option<&'static str> {
    let r = Route::ALL
        .into_iter()
        .find(|r| r.source_scene() == source && r.destination_scene() == destination)?;
    match r.kind() {
        Kind::Walk => None,
        Kind::Ferry => Some("The pier ends at open water. Speak to the ferry attendant to board the Silver Sea ship."),
        Kind::Undersea => Some("The Runic Portal is examined, not walked through."),
    }
}

/// Every walking plane of `scene` from the 28A/28C/28D routes, for clearance
/// checks.
fn planes(scene: u64) -> impl Iterator<Item = Exit> {
    Route::ALL
        .into_iter()
        .filter(move |r| r.source_scene() == scene)
        .map(Route::exit)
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
fn on_plane(home: Vec3, e: Exit, margin: f32, reach: f32) -> bool {
    let (along, across) = match e.axis {
        Axis::X => (home.x, home.z),
        Axis::Z => (home.z, home.x),
    };
    across >= e.lateral[0] - margin
        && across <= e.lateral[1] + margin
        && (along - e.plane).abs() < reach
}

/// The authored rows, checked whenever the capability is on:
/// - each route reverses to itself, its arrival clear of the return plane;
/// - each device is in its departure zone's owned identity range, within 8 m
///   of the arrival of the route back and at least 3 m from every arrival,
///   2.5-4 m in front of its own plane (inside its lateral window), at least
///   4 m from every other walking plane of its zone and at least 3 m from
///   every other session actor of its scene;
/// - every arrival stands clear of every plane of its zone, so a traveller is
///   never carried straight back.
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
        let Some(d) = device(r) else {
            continue;
        };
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
        let arrivals = Route::ALL
            .into_iter()
            .filter(|q| q.destination_scene() == d.scene)
            .map(|q| q.exit().arrival)
            .chain(
                az::Ferry::ALL
                    .into_iter()
                    .filter(|q| q.destination_scene() == d.scene)
                    .map(|q| q.exit().arrival),
            )
            .chain(
                az::RunicPortal::ALL
                    .into_iter()
                    .filter(|q| q.destination_scene() == d.scene)
                    .map(|q| q.exit().arrival),
            )
            .chain(
                az::Passage::ALL
                    .into_iter()
                    .filter(|q| q.destination_scene() == d.scene)
                    .map(|q| q.exit().arrival),
            )
            .chain(
                az::ChapterOnePassage::ALL
                    .into_iter()
                    .filter(|q| q.destination_scene() == d.scene)
                    .map(|q| q.exit().arrival),
            );
        for a in arrivals {
            if a.distance(d.home) < 3. {
                return Err(format!("Device {} crowds an arrival", d.name));
            }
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
        let others = crate::session_actors::REGISTRY
            .iter()
            .flat_map(|t| t.actors.iter())
            .filter(|o| o.scene == d.scene && o.id != d.id)
            .map(|o| o.home.distance(d.home))
            .fold(f32::INFINITY, f32::min);
        if others < 3. {
            return Err(format!("Device {} crowds another session actor", d.name));
        }
    }
    // The 28A/28C devices stay clear of the new planes of their zones.
    for d in az::FERRY_DEVICES.iter().chain(&az::RUNIC_PORTALS) {
        for r in Route::ALL
            .into_iter()
            .filter(|r| r.source_scene() == d.scene)
        {
            if on_plane(d.home, r.exit(), 1., 4.) {
                return Err(format!("{} stands on a new walking plane", d.name));
            }
        }
    }
    Ok(())
}

/// What Jazaraat's Headstone says (Lost Kingdom): before the mission, while
/// it is due (with or without the vial), while the fight is open and after
/// the win.
pub fn headstone_pages(completed: u8, has_vial: bool, open: bool) -> Vec<String> {
    use crate::mission_line::LOST_KINGDOM;
    let line = if completed > LOST_KINGDOM {
        "Jazaraat's Headstone stands silent. The coin it guarded is yours."
    } else if open {
        "Jazaraat has risen from his grave. Defeat him."
    } else if completed == LOST_KINGDOM && has_vial {
        "The spectral scent clings to the headstone. Something stirs beneath it. Examine it again to call out Jazaraat."
    } else if completed == LOST_KINGDOM {
        "A weathered headstone. Without the spectral scent, nothing here answers you."
    } else {
        "A weathered headstone, half sunk in the mire."
    };
    vec![line.to_owned()]
}
