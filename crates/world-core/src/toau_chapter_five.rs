//! Treasures of Aht Urhgan chapter five (checkpoint 28G): the Jade
//! Sepulcher, Periqia and Talacca Cove, admitted after the Navukgo Execution
//! Chamber as landscapes with authored populations; their links (Bhaflau
//! Thickets ↔ the Jade Sepulcher and Arrapago Reef ↔ Talacca Cove on foot,
//! Caedarva Mire ↔ Periqia host-only); missions 29 Puppet in Peril, 31
//! Shades of Vengeance and 35 Legacy of the Lost as real fights; and the
//! content of missions 30 to 37 (`toau_missions`). The line stops at 38
//! Stirrings of War.
//!
//! Every zone, name and rig here comes from the owned installation
//! (`target/owned-zone-discovery/toau-ch5-candidate-r1/IDENTIFICATION.md`).
//! Structure comes only from BG-Wiki (structure only, fetched 2026-11-05):
//! "Jade Sepulcher", "Periqia", "Talacca Cove" and "Aht Urhgan Mission 29"
//! to "Aht Urhgan Mission 37".
//!
//! **The fights:**
//! - Puppet in Peril: the Ornamental Door (Jade Sepulcher row 164) opens
//!   `battlefield::AHT_URHGAN[3]` in the clearing beside it; Lancelord Gaheel
//!   Ja (row 46) stands on the owned Mamool Ja rig (`ROM4/7/124.DAT`
//!   [liza], 28C's export).
//! - Shades of Vengeance: an Iron Gate (Periqia row 269) opens
//!   `battlefield::AHT_URHGAN[4]`; three K23H1-LAMIA (rows 162-164) stand on
//!   the owned Lamia rig (`ROM4/8/36.DAT`, 28D's export). BG-Wiki gives "up
//!   to 10", the fight ending after a random number; three are staged.
//! - Legacy of the Lost: the Rock Slab (Talacca Cove row 174) opens
//!   `battlefield::AHT_URHGAN[5]`; Gessho (row 37) and three of his clones
//!   (rows 38-40, owned rows also named Gessho) stand on the Hume stand-in
//!   (the owned humanoid blocks do not convert). BG-Wiki's 3-6 clones that
//!   spawn over time, the warps and Mijin Gakure are not modelled.
//!
//! Each opponent is hidden until its battlefield opens; the cutscenes and
//! allies are not modelled.
//!
//! [`Route`]: BG-Wiki "Jade Sepulcher" lists Bhaflau Thickets (H-9) as its
//! only connection, so the Jade Sepulcher is reached on foot from Bhaflau's
//! Mamool Ja Staging Point hollow (the root tunnel south of it); Mount
//! Zhayolm and Halvung are not its neighbours on BG-Wiki. "Talacca Cove"
//! lists Arrapago Reef and Caedarva Mire; the Arrapago link is staged on
//! foot. "Periqia" is an instanced Assault area entered at the Runic Seal of
//! the Dvucca Isle Staging Point in Caedarva Mire: here a host-only
//! STAND-IN passage (the 27N teleport mechanism) between a Caedarva Runic
//! Seal row and Periqia's Rune of Release, both session actors, refused on
//! foot ([`blocker`]). Every plane, arrival and placement is an authored
//! stand-in on sampled collision floor, not a decoded retail zone line.
//!
//! Without the 28G capability (`toau_chapter_five`, see
//! [`validate_chapter_five`]) nothing here is consulted, so the 28F catalog
//! (`toau-working-r7`) stays valid with its stop at Puppet in Peril.
use crate::aht_urhgan_zones::{self as az, Zone};
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit, Resident};
use crate::toau_chapter_four as ch4;
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::zilart_zones::{Hostile, HUME_STANDIN};
use glam::Vec3;
use std::f32::consts::PI;

/// The Jade Sepulcher (ordinal 67), owned `ROM4/0/20.DAT` [d_ri].
pub const JADE_SEPULCHER: Zone = Zone {
    area: l::JADE_SEPULCHER,
    scene: l::JADE_SEPULCHER_SCENE,
    name: "Jade Sepulcher",
    stem: "jade",
    // FNV-1a of the owned entity-name table (slot 6787).
    entity_source: 0xfa79556bdbd58d5b,
    // The bake's exploration spawn, in the central clearing.
    spawn: Vec3::new(9.333333, -9.266666, -0.6665993),
};
/// Periqia (ordinal 56), owned `ROM4/0/9.DAT` [d_pa].
pub const PERIQIA: Zone = Zone {
    area: l::PERIQIA,
    scene: l::PERIQIA_SCENE,
    name: "Periqia",
    stem: "periqia",
    // FNV-1a of the owned entity-name table (slot 6776).
    entity_source: 0x9ee4a91cf854f1e7,
    // Authored: the bake's prototype check finds no scout route round the
    // bounds centre (a void between the cave corridors), so the spawn is the
    // rock chamber beside the Rune of Release.
    spawn: Vec3::new(24., 15.324484, 100.),
};
/// Talacca Cove (ordinal 57), owned `ROM4/0/10.DAT` [d_pa].
pub const TALACCA_COVE: Zone = Zone {
    area: l::TALACCA_COVE,
    scene: l::TALACCA_COVE_SCENE,
    name: "Talacca Cove",
    stem: "talacca",
    // FNV-1a of the owned entity-name table (slot 6777).
    entity_source: 0xe6b9f38f15aaad77,
    // The bake's exploration spawn, in the chamber north of the cave.
    spawn: Vec3::new(-17.333334, 7.6990485, -54.679367),
};
/// Registry order (`landscapes::VERIFIED` after the Navukgo Execution
/// Chamber).
pub const ZONES: [Zone; 3] = [JADE_SEPULCHER, PERIQIA, TALACCA_COVE];

// ---------------------------------------------------------------------------
// Population.
// ---------------------------------------------------------------------------

/// The Jade Sepulcher's resident: the Ornamental Door (BG-Wiki "Aht Urhgan
/// Mission 29": "examine the Ornamental Door"), on the north path where it
/// opens into the clearing.
pub const ORNAMENTAL_DOOR: Resident = Resident {
    id: 0x010430af,
    row: 164,
    name: "Ornamental Door",
    home: Vec3::new(-20., -8.970451, 28.),
};
/// Periqia's resident: an Iron Gate (row 269) in the corridor south of the
/// arrival chamber, standing in for the Assault start (BG-Wiki: the Lamiae
/// wait together near H-9).
pub const IRON_GATE: Resident = Resident {
    id: 0x01038118,
    row: 269,
    name: "Iron Gate",
    home: Vec3::new(20., 15.61587, 78.),
};
/// Talacca Cove's residents: the Rock Slab (BG-Wiki "Aht Urhgan Mission
/// 35": "the rock slab directly in front of you") on the cave's north
/// ledge, and the blank target `???` (row 203), standing in for Gaze of the
/// Saboteur's Entry Gate in the Hazhalm Testing Grounds (not in this world).
pub const ROCK_SLAB: Resident = Resident {
    id: 0x010390b9,
    row: 174,
    name: "Rock Slab",
    home: Vec3::new(-8., 6.102459, -99.5),
};
pub const COVE_MARK: Resident = Resident {
    id: 0x010390d6,
    row: 203,
    name: "???",
    home: Vec3::new(-23.5, 5.465171, -112.),
};
pub const JADE_RESIDENTS: [Resident; 1] = [ORNAMENTAL_DOOR];
pub const PERIQIA_RESIDENTS: [Resident; 1] = [IRON_GATE];
pub const TALACCA_RESIDENTS: [Resident; 2] = [ROCK_SLAB, COVE_MARK];
/// The residents of a [`ZONES`] zone.
pub fn residents(area: u16) -> &'static [Resident] {
    match area {
        l::JADE_SEPULCHER => &JADE_RESIDENTS,
        l::PERIQIA => &PERIQIA_RESIDENTS,
        l::TALACCA_COVE => &TALACCA_RESIDENTS,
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
/// Puppet in Peril's opponent: Lancelord Gaheel Ja (Jade Sepulcher row 46,
/// `0x0104302e`) on the owned Mamool Ja rig (28C's `liza` export), in the
/// clearing south of the door. Authored level; no EXP or gil.
pub const PUPPET_FOES: [Hostile; 1] = [foe(
    0x0104302e,
    46,
    "Lancelord Gaheel Ja",
    3650,
    Vec3::new(-8., -9.5, -8.),
    az::MAMOOL_JA_MODEL,
)];
/// Shades of Vengeance's opponents: three K23H1-LAMIA (Periqia rows
/// 162-164) on the owned Lamia rig (28D's export), round the pillar ring
/// south of the Iron Gate. Authored levels; no EXP or gil.
pub const LAMIA_FOES: [Hostile; 3] = [
    foe(
        0x010380a2,
        162,
        "K23H1-LAMIA",
        3651,
        Vec3::new(11., 15.937233, 61.),
        ch2::LAMIA_MODEL,
    ),
    foe(
        0x010380a3,
        163,
        "K23H1-LAMIA",
        3652,
        Vec3::new(30., 15.696103, 62.),
        ch2::LAMIA_MODEL,
    ),
    foe(
        0x010380a4,
        164,
        "K23H1-LAMIA",
        3653,
        Vec3::new(24., 15.645216, 52.),
        ch2::LAMIA_MODEL,
    ),
];
/// Legacy of the Lost's opponents: Gessho (Talacca Cove row 37) and three of
/// the clone rows also named Gessho (38-40), on the Hume stand-in, on the
/// ledge east of the Rock Slab. Authored levels; no EXP or gil.
pub const GESSHO_FOES: [Hostile; 4] = [
    foe(
        0x01039025,
        37,
        "Gessho",
        3654,
        Vec3::new(8., 3.849078, -104.),
        HUME_STANDIN,
    ),
    foe(
        0x01039026,
        38,
        "Gessho",
        3655,
        Vec3::new(14., 3.790702, -108.),
        HUME_STANDIN,
    ),
    foe(
        0x01039027,
        39,
        "Gessho",
        3656,
        Vec3::new(5., 4.679605, -99.5),
        HUME_STANDIN,
    ),
    foe(
        0x01039028,
        40,
        "Gessho",
        3657,
        Vec3::new(12., 4.759646, -100.),
        HUME_STANDIN,
    ),
];
/// Periqia's field hostiles: a Qutrub (row 147, the owned armed-skeleton rig
/// 28E uses for the Draugar) and a Lamia Toxophilite (row 73, the Lamia
/// rig), on corridor floor east of the arrival chamber.
pub const PERIQIA_HOSTILES: [Hostile; 2] = [
    foe(
        0x01038093,
        147,
        "Qutrub",
        3658,
        Vec3::new(100., 15.525378, 100.),
        ch3::DRAUGAR_MODEL,
    ),
    foe(
        0x01038049,
        73,
        "Lamia Toxophilite",
        3659,
        Vec3::new(60., 14.830354, 64.),
        ch2::LAMIA_MODEL,
    ),
];
/// Talacca Cove's Imp Bandsmen belong to a battlefield (Call to Arms) this
/// engine does not carry: they stay in the area's records but never stand in
/// the open cave.
pub const BATTLEFIELD_ONLY: [u32; 2] = [0x01039007, 0x01039008];
/// Talacca Cove's field hostiles: two Imp Bandsmen (rows 7 and 8) on the
/// owned Imp rig, on the cave ledges west and east of the fight.
pub const TALACCA_HOSTILES: [Hostile; 2] = [
    foe(
        0x01039007,
        7,
        "Imp Bandsman",
        3660,
        Vec3::new(-40., 7.87501, -132.5),
        ch2::IMP_MODEL,
    ),
    foe(
        0x01039008,
        8,
        "Imp Bandsman",
        3661,
        Vec3::new(29.5, 7.820779, -130.),
        ch2::IMP_MODEL,
    ),
];
/// The field hostiles of a [`ZONES`] zone (the Jade Sepulcher, a battlefield
/// location, has none).
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::PERIQIA => &PERIQIA_HOSTILES,
        l::TALACCA_COVE => &TALACCA_HOSTILES,
        _ => &[],
    }
}
/// The battlefield foes staged in a [`ZONES`] zone.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    match area {
        l::JADE_SEPULCHER => &PUPPET_FOES,
        l::PERIQIA => &LAMIA_FOES,
        l::TALACCA_COVE => &GESSHO_FOES,
        _ => &[],
    }
}

/// An admitted 28G zone's population: exactly its residents (interactable),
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
    for (id, _row, name, home, role) in expected {
        let a = area
            .actor(id)
            .ok_or_else(|| format!("{} lacks {name}", zone.name))?;
        if a.name != name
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

/// Whether a catalog carries the 28G zones: `Ok(false)` without them
/// (`toau-working-r7` and earlier), `Ok(true)` with all three, each exactly
/// once in its exact population, beside the 28F shape
/// (`validate_chapter_four`), an error for anything in between.
pub fn validate_chapter_five(populations: &[crate::area::Definition]) -> Result<bool, String> {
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
            "The Jade Sepulcher, Periqia and Talacca Cove are admitted together, or none; preserve saves"
                .into(),
        ),
        _ if ch4::validate_chapter_four(populations)? => Ok(true),
        _ => Err(
            "The Jade Sepulcher, Periqia and Talacca Cove need Mount Zhayolm and the Navukgo Execution Chamber"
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
    /// The Periqia stand-in: host-only, at its device, for a campaign career
    /// (into Periqia once Shades of Vengeance is due).
    Assault,
}

/// Every 28G connection row, both directions of each link (see the module
/// documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    BhaflauToJade,
    JadeToBhaflau,
    ArrapagoToTalacca,
    TalaccaToArrapago,
    CaedarvaToPeriqia,
    PeriqiaToCaedarva,
}
impl Route {
    pub const ALL: [Self; 6] = [
        Self::BhaflauToJade,
        Self::JadeToBhaflau,
        Self::ArrapagoToTalacca,
        Self::TalaccaToArrapago,
        Self::CaedarvaToPeriqia,
        Self::PeriqiaToCaedarva,
    ];
    pub fn kind(self) -> Kind {
        match self {
            Self::CaedarvaToPeriqia | Self::PeriqiaToCaedarva => Kind::Assault,
            _ => Kind::Walk,
        }
    }
    fn source(self) -> Zone {
        match self {
            Self::BhaflauToJade => az::BHAFLAU_THICKETS,
            Self::JadeToBhaflau => JADE_SEPULCHER,
            Self::ArrapagoToTalacca => ch3::ARRAPAGO_REEF,
            Self::TalaccaToArrapago => TALACCA_COVE,
            Self::CaedarvaToPeriqia => ch2::CAEDARVA_MIRE,
            Self::PeriqiaToCaedarva => PERIQIA,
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
            Self::BhaflauToJade => Self::JadeToBhaflau,
            Self::JadeToBhaflau => Self::BhaflauToJade,
            Self::ArrapagoToTalacca => Self::TalaccaToArrapago,
            Self::TalaccaToArrapago => Self::ArrapagoToTalacca,
            Self::CaedarvaToPeriqia => Self::PeriqiaToCaedarva,
            Self::PeriqiaToCaedarva => Self::CaedarvaToPeriqia,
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
            // The root tunnel running south out of the Mamool Ja Staging
            // Point's hollow (y -6), walking -Z. Arrival on the Jade
            // Sepulcher's north path (y -8.3), facing south into the
            // clearing.
            Self::BhaflauToJade => e(
                Axis::Z,
                -894.,
                -1.,
                [-186., -174.],
                [-7.6, -4.6],
                Vec3::new(-20., -8.264357, 46.),
                PI,
            ),
            // The bannered north end of the Jade Sepulcher's path (y -0.1),
            // walking +Z. Arrival in Bhaflau's root tunnel, facing north
            // toward the staging point.
            Self::JadeToBhaflau => e(
                Axis::Z,
                79.,
                1.,
                [-24., -16.],
                [-1.6, 1.4],
                Vec3::new(-180., -3.375, -872.),
                0.,
            ),
            // The rock tunnel north of Arrapago's spawn chamber (y 7.2),
            // walking +Z. Arrival in Talacca Cove's north chamber (y 7.1),
            // facing south toward the cave.
            Self::ArrapagoToTalacca => e(
                Axis::Z,
                36.,
                1.,
                [94., 106.],
                [5.7, 8.7],
                Vec3::new(-20., 7.149825, -62.),
                PI,
            ),
            // The north face of Talacca Cove's north chamber (y 8.4), walking
            // +Z. Arrival in Arrapago's north tunnel, facing south.
            Self::TalaccaToArrapago => e(
                Axis::Z,
                -50.,
                1.,
                [-24., -10.],
                [6.9, 9.9],
                Vec3::new(100., 7.615867, 0.),
                PI,
            ),
            // Behind the Runic Seal on the north rim of Caedarva's western
            // plateau (y 7.9), walking +Z. Arrival in Periqia's rock chamber,
            // facing east-south-east (re730: clear of the chamber wall).
            Self::CaedarvaToPeriqia => e(
                Axis::Z,
                -393.5,
                1.,
                [56., 64.],
                [6.4, 9.4],
                Vec3::new(16., 16.032022, 102.),
                2.0943952,
            )
            .camera_yaw(-std::f32::consts::FRAC_PI_3),
            // Behind the Rune of Release at the west wall of Periqia's rock
            // chamber (y 15.4), walking -X. Arrival on Caedarva's plateau,
            // facing south.
            Self::PeriqiaToCaedarva => e(
                Axis::X,
                6.5,
                -1.,
                [100., 108.],
                [13.9, 16.9],
                Vec3::new(60., 7.5, -403.),
                PI,
            )
            .camera_yaw(0.),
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

/// The host-only Periqia stand-in's devices, session actors the authority
/// adds with the 28G capability, in this order: the Dvucca Isle Staging
/// Point's Runic Seal of Caedarva Mire (LandSandBoat's `_273`, whose script
/// leads to Periqia) and Periqia's Rune of Release (row 217; BG-Wiki
/// "Periqia": the Rune of Release ends an Assault), authored on sampled
/// collision floor beside the passage's arrivals. The seal is also
/// Assault's Periqia staging seal (`crate::assault`), whose marker stands
/// first, at LandSandBoat's row: the device then stands there (this home
/// stays the passage's authored one). Assault answers both while a
/// Periqia mission is taken or under way, and moves the rune to the
/// mission's place.
pub const DEVICES: [SessionActor; 2] = [
    SessionActor {
        scene: ch2::CAEDARVA_MIRE.scene,
        area: ch2::CAEDARVA_MIRE.area,
        id: 0x0104f1d9,
        row: 464,
        name: "Runic Seal",
        home: Vec3::new(60., 7.5, -397.),
    },
    SessionActor {
        scene: PERIQIA.scene,
        area: PERIQIA.area,
        id: 0x010380da,
        row: 217,
        name: "Rune of Release",
        home: Vec3::new(10., 15.945621, 104.),
    },
];
/// The device of host-only route `r`.
pub fn device(r: Route) -> Option<SessionActor> {
    match r {
        Route::CaedarvaToPeriqia => Some(DEVICES[0]),
        Route::PeriqiaToCaedarva => Some(DEVICES[1]),
        _ => None,
    }
}
/// The host-only route whose device `actor` of `scene` is.
pub fn device_route(scene: u64, actor: u32) -> Option<Route> {
    Route::ALL
        .into_iter()
        .find(|r| device(*r).is_some_and(|d| d.scene == scene && d.id == actor))
}
/// Whether route `r`'s device answers (`completed` steps): into Periqia once
/// Shades of Vengeance is due; out of it always.
pub fn open(r: Route, completed: u8) -> bool {
    match r {
        Route::CaedarvaToPeriqia => completed >= crate::mission_line::SHADES_OF_VENGEANCE,
        _ => true,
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
        (_, false, _) => "The rune does not answer. Only a sworn adventurer with a nation's campaign may use it.",
        (Route::CaedarvaToPeriqia, true, true) => {
            "The Runic Seal glows under your hand. It will carry you to the Assault area of Periqia."
        }
        (Route::PeriqiaToCaedarva, true, _) => {
            "The Rune of Release glows. It will carry you back to Caedarva Mire."
        }
        _ => "The Runic Seal is dark. Salaheem's Sentinels have no orders for Periqia yet.",
    };
    vec![line.to_owned()]
}
/// Walking a host-only row is always refused; walking rows are never refused
/// here.
pub fn blocker(source: u64, destination: u64) -> Option<&'static str> {
    let r = Route::ALL
        .into_iter()
        .find(|r| r.source_scene() == source && r.destination_scene() == destination)?;
    match r.kind() {
        Kind::Walk => None,
        Kind::Assault => Some("The rune is examined, not walked through."),
    }
}

/// Every walking plane of `scene` from the 28A to 28G rows.
fn planes(scene: u64) -> impl Iterator<Item = Exit> {
    Route::ALL
        .into_iter()
        .filter(move |r| r.source_scene() == scene)
        .map(Route::exit)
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
/// Every arrival into `scene` from the 28A to 28G rows.
fn arrivals(scene: u64) -> impl Iterator<Item = Vec3> {
    Route::ALL
        .into_iter()
        .filter(move |q| q.destination_scene() == scene)
        .map(|q| q.exit().arrival)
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

/// The authored rows, checked whenever the capability is on:
/// - each route reverses to itself, its arrival clear of the return plane
///   and of every walking plane of its zone, and the earlier arrivals of
///   Bhaflau Thickets, Arrapago Reef and Caedarva Mire stay clear of the new
///   planes;
/// - each fight's device and opponents stand clear of every walking plane
///   and arrival of their zone;
/// - each device is in its departure zone's owned identity range, 3-8 m from
///   the arrival of the route back and 2.5-4 m in front of its own plane
///   (inside its lateral window), clear of every other walking plane and
///   arrival of its zone and at least 3 m from every other registered
///   session actor of its scene.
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
            .chain(battlefield_foes(z.area).iter().map(|h| h.home))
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
    // The earlier session devices stay clear of the new planes of their
    // zones.
    for d in az::FERRY_DEVICES
        .iter()
        .chain(&az::RUNIC_PORTALS)
        .chain(&ch2::DEVICES)
    {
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

/// What a 28G battlefield device says: before its mission, while it is due
/// (with or without a required key item), while its fight is open and after
/// the win. `None` for any other actor.
pub fn device_pages(
    actor: u32,
    completed: u8,
    has_permit: bool,
    open: bool,
) -> Option<Vec<String>> {
    use crate::mission_line::{LEGACY_OF_THE_LOST, PUPPET_IN_PERIL, SHADES_OF_VENGEANCE};
    let line = if actor == ORNAMENTAL_DOOR.id {
        if completed > PUPPET_IN_PERIL {
            "The Ornamental Door stands open on an empty clearing. Gaheel Ja's lance is gone."
        } else if open {
            "The door swings open and a Mamool Ja lancelord bars the way. Defeat Lancelord Gaheel Ja."
        } else if completed == PUPPET_IN_PERIL {
            "Jade carvings ring the door, and something heavy shifts beyond it. Examine the door again to force it."
        } else {
            "An Ornamental Door, carved with jade, shut fast."
        }
    } else if actor == IRON_GATE.id {
        if completed > SHADES_OF_VENGEANCE {
            "The Iron Gate hangs open. The Lamiae are gone from Periqia."
        } else if open {
            "The gate grinds open and the Lamiae turn on you. Defeat the K23H1-LAMIA."
        } else if completed == SHADES_OF_VENGEANCE && has_permit {
            "Serpentine voices hiss beyond the Iron Gate. Your Assault permit is in order. Examine the gate again to go through."
        } else if completed == SHADES_OF_VENGEANCE {
            "An Iron Gate, barred. Without an Assault permit you have no orders here."
        } else {
            "An Iron Gate, barred."
        }
    } else if actor == ROCK_SLAB.id {
        if completed > LEGACY_OF_THE_LOST {
            "The Rock Slab lies quiet. Gessho's challenge is answered."
        } else if open {
            "Gessho steps out of the shadows, and his double steps out beside him. Defeat Gessho."
        } else if completed == LEGACY_OF_THE_LOST {
            "Someone has scratched a challenge into the Rock Slab. Examine it again to answer."
        } else {
            "A weathered Rock Slab at the water's edge."
        }
    } else {
        return None;
    };
    Some(vec![line.to_owned()])
}
