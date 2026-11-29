//! Treasures of Aht Urhgan chapter three (checkpoint 28E): Arrapago Reef,
//! admitted after the Alzadaal Undersea Ruins as a landscape with an authored
//! population, its walking link to Caedarva Mire, mission 15 The Black
//! Coffin as a real fight at the Cutter, and the content of missions 16 to 21
//! (`toau_missions`). The line stops at 22 Shield of Diplomacy.
//!
//! Every zone, name and rig here comes from the owned installation
//! (`target/owned-zone-discovery/toau-ch3-candidate-r1/IDENTIFICATION.md`).
//! Structure comes only from BG-Wiki (structure only, fetched 2026-11-05):
//! "Arrapago Reef", "Caedarva Mire", "Nashmau", "The Black Coffin" and
//! "Aht Urhgan Mission 16" to "Aht Urhgan Mission 21".
//!
//! **The Black Coffin is fought in Arrapago Reef, not on the ship.** Retail
//! examines the Cutter in Arrapago Reef and fights on the Ashu Talif, whose
//! zone (`ROM4/0/13.DAT`) does not parse (`BadChunkRegion { offset: 8,
//! declared: 0 }`). Here the Cutter (Arrapago row 632) opens
//! `battlefield::AHT_URHGAN[1]` on the rocky reef shore beside it. The
//! Ashu Talif's crew and captain rows live in the ship's own name table, which
//! an Arrapago population cannot use; Arrapago's own table holds exactly one
//! crew row, `crew3` (row 586), so the fight is that one owned row on the Hume
//! stand-in. BG-Wiki's crew of five, the four reinforcements, the captain,
//! Gessho's help and the trip to Nashmau after the win are not modelled.
//!
//! [`Route`]: Arrapago Reef ↔ Caedarva Mire on foot (BG-Wiki's Caedarva and
//! Arrapago pages list several links between the two; neither lists one to
//! Nashmau). Both ends are authored stand-ins on sampled collision floor (not
//! decoded retail zone lines): Arrapago's east tunnel from its spawn cave,
//! and the east end of Caedarva's western plateau (Caedarva's terraces walk
//! only downhill, so its arrival stays on the plateau).
//!
//! Without the 28E capability (`toau_chapter_three`, see
//! [`validate_chapter_three`]) nothing here is consulted, so the 28D catalogs
//! (`toau-working-r4` and `r5`) stay valid with their stop at The Black
//! Coffin.
use crate::aht_urhgan_zones::{self as az, Zone};
use crate::cop_missions::SessionActor;
use crate::landscapes as l;
use crate::norg::{Axis, Exit, Resident};
use crate::toau_chapter_two as ch2;
use crate::zilart_zones::{Hostile, HUME_STANDIN};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Arrapago Reef (ordinal 54), owned `ROM4/0/7.DAT` [d_pa].
pub const ARRAPAGO_REEF: Zone = Zone {
    area: l::ARRAPAGO_REEF,
    scene: l::ARRAPAGO_REEF_SCENE,
    name: "Arrapago Reef",
    stem: "arrapago",
    // FNV-1a of the owned entity-name table (slot 6774, ROM4/1/53.DAT).
    entity_source: 0xe891c12522d2bb61,
    // The bake's exploration spawn, in a flat cave chamber (y 17.7).
    spawn: Vec3::new(34.9274, 17.662561, -22.666666),
};
/// Registry order (`landscapes::VERIFIED` after the Alzadaal Undersea Ruins).
pub const ZONES: [Zone; 1] = [ARRAPAGO_REEF];

// ---------------------------------------------------------------------------
// Population.
// ---------------------------------------------------------------------------

/// Arrapago Reef's resident: the Cutter (owned row 632, `0x01036285`),
/// examined to open The Black Coffin (BG-Wiki "The Black Coffin": "examine
/// the Cutter"). Authored on the rocky reef shore south of the spawn tunnels
/// (y 3.9), among the wreck timbers; not the retail (H-8) position.
pub const CUTTER: Resident = Resident {
    id: 0x01036285,
    row: 632,
    name: "Cutter",
    home: Vec3::new(-30., 3.915457, -192.),
};
pub const ARRAPAGO_RESIDENTS: [Resident; 1] = [CUTTER];
/// The residents of a [`ZONES`] zone.
pub fn residents(area: u16) -> &'static [Resident] {
    if area == l::ARRAPAGO_REEF {
        &ARRAPAGO_RESIDENTS
    } else {
        &[]
    }
}

/// Owned creature rigs of the second monster block, converted with
/// `creature_cache` and confirmed by preview
/// (`toau-ch3-candidate-r1/rig-previews.png`): (identity, stage file,
/// candidate file, owned DAT, conversion mode). The Imp, Lamia and
/// Soulflayer rigs are 28D's ([`ch2::RIGS`]), already in the stage.
pub const APKALLU_MODEL: u64 = 0x0e3fb7c661ac80f4;
pub const DRAUGAR_MODEL: u64 = 0xeae62f66d68e8d56;
pub const RIGS: [(u64, &str, &str, &str, &str); 2] = [
    // Slot 52018 [peng], image `penguin`: a green, penguin-like bird
    // (BG-Wiki "Apkallu").
    (
        APKALLU_MODEL,
        "models/apkallu.creature",
        "apkallu-52018.creature",
        "ROM/258/87.DAT",
        "owned",
    ),
    // Slot 52045 [skl2], images `skeleton`, `hf_knf1_`: a skeleton in gold
    // bracers with a knife (BG-Wiki "Draugar Servant": Skeleton family).
    (
        DRAUGAR_MODEL,
        "models/draugar.creature",
        "skeleton-52045.creature",
        "ROM4/12/70.DAT",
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
/// The Black Coffin's opponent: the one Ashu Talif crew row of Arrapago's
/// own name table (`crew3`, row 586, `0x01036257`), on the Hume stand-in (the
/// owned [cors] humanoid block does not convert), 10 m from the Cutter and
/// hidden until it opens the battlefield. Authored level; no EXP or gil.
pub const BLACK_COFFIN_FOES: [Hostile; 1] = [foe(
    0x01036257,
    586,
    "crew3",
    3630,
    Vec3::new(-22., 4.761843, -186.),
    HUME_STANDIN,
)];
/// Arrapago Reef's field hostiles, on owned rows bound to `toau-enemies.txt`
/// (authored stats) and confirmed owned rigs, placed off the walk from the
/// Caedarva arrival to the Cutter and at least 25 m from the fight.
pub const ARRAPAGO_HOSTILES: [Hostile; 5] = [
    foe(
        0x01036066,
        102,
        "Heraldic Imp",
        3631,
        Vec3::new(60., 15.615867, -82.),
        ch2::IMP_MODEL,
    ),
    foe(
        0x01036121,
        289,
        "Lamia Idolater",
        3632,
        Vec3::new(-94., 7.500017, -120.),
        ch2::LAMIA_MODEL,
    ),
    foe(
        0x0103600a,
        10,
        "Arrapago Apkallu",
        3633,
        Vec3::new(-68., 2.974496, -168.),
        APKALLU_MODEL,
    ),
    foe(
        0x010360ef,
        239,
        "Soulflayer",
        3634,
        Vec3::new(-34., 2.73295, -292.),
        ch2::SOULFLAYER_MODEL,
    ),
    foe(
        0x010360ee,
        238,
        "Draugar Servant",
        3635,
        Vec3::new(-26., 7.380695, -308.),
        DRAUGAR_MODEL,
    ),
];
/// The field hostiles of a [`ZONES`] zone (the crew is a battlefield foe,
/// see [`battlefield_foes`]).
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    if area == l::ARRAPAGO_REEF {
        &ARRAPAGO_HOSTILES
    } else {
        &[]
    }
}
/// The battlefield foes staged in a [`ZONES`] zone.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    if area == l::ARRAPAGO_REEF {
        &BLACK_COFFIN_FOES
    } else {
        &[]
    }
}

/// An admitted 28E zone's population: exactly its residents (interactable),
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

/// Whether a catalog carries the 28E zone: `Ok(false)` without it
/// (`toau-working-r5` and earlier), `Ok(true)` with it exactly once in its
/// exact population beside the 28D shape (`validate_chapter_two`), an error
/// for anything in between.
pub fn validate_chapter_three(populations: &[crate::area::Definition]) -> Result<bool, String> {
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
        _ if ch2::validate_chapter_two(populations)? => Ok(true),
        _ => Err(
            "Arrapago Reef needs Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins"
                .into(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Routes.
// ---------------------------------------------------------------------------

/// Every 28E connection row (on foot, both directions always open).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    CaedarvaToArrapago,
    ArrapagoToCaedarva,
}
impl Route {
    pub const ALL: [Self; 2] = [Self::CaedarvaToArrapago, Self::ArrapagoToCaedarva];
    fn source(self) -> Zone {
        match self {
            Self::CaedarvaToArrapago => ch2::CAEDARVA_MIRE,
            Self::ArrapagoToCaedarva => ARRAPAGO_REEF,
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
            Self::CaedarvaToArrapago => Self::ArrapagoToCaedarva,
            Self::ArrapagoToCaedarva => Self::CaedarvaToArrapago,
        }
    }
    /// Rows touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        let e = |plane, lateral, height, arrival, heading: f32| Exit {
            axis: Axis::X,
            plane,
            outward: 1.,
            lateral,
            height,
            arrival,
            heading,
            yaw: heading,
        };
        match self {
            // The east end of Caedarva's western plateau (y 7.5-7.75),
            // walking +X. Arrival in Arrapago's spawn cave chamber (y 17.5),
            // facing south.
            Self::CaedarvaToArrapago => e(
                110.,
                [-412., -396.],
                [6.25, 9.25],
                Vec3::new(24., 17.459513, -40.),
                PI,
            ),
            // The tunnel east of Arrapago's spawn chamber (y 15.6), walking
            // +X. Arrival on Caedarva's plateau, facing west.
            Self::ArrapagoToCaedarva => e(
                80.,
                [-26., -14.],
                [14.1, 17.1],
                Vec3::new(96., 7.500002, -404.),
                -FRAC_PI_2,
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

/// Every walking plane of `scene` from the 28A to 28E rows.
fn planes(scene: u64) -> impl Iterator<Item = Exit> {
    Route::ALL
        .into_iter()
        .filter(move |r| r.source_scene() == scene)
        .map(Route::exit)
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
fn on_plane(home: Vec3, e: Exit, margin: f32, reach: f32) -> bool {
    let (along, across) = match e.axis {
        Axis::X => (home.x, home.z),
        Axis::Z => (home.z, home.x),
    };
    across >= e.lateral[0] - margin
        && across <= e.lateral[1] + margin
        && (along - e.plane).abs() < reach
}

/// The 28E session speakers, added with the `toau_chapter_three`
/// capability (objects; owned identities and rows of each zone's own name
/// table, authored placements on sampled collision floor):
/// - Guests of the Empire's **Imperial Whitegate** (Whitegate row 54,
///   `0x01032041`; BG-Wiki: "Imperial Whitegate door (L-8)"), in the paved
///   court east of the spawn, not at L-8;
/// - Teahouse Tumult's **???** (Aydeewa row 621, `0x0104426e`; BG-Wiki:
///   "check the blank target" in the western part of the map reached south
///   from the Wajaom entrance), on the lower cavern floor (y -39.6) south of
///   the Wajaom arrival.
pub const IMPERIAL_WHITEGATE: SessionActor = SessionActor {
    scene: az::AHT_URHGAN_WHITEGATE.scene,
    area: az::AHT_URHGAN_WHITEGATE.area,
    id: 0x01032041,
    row: 54,
    name: "Imperial Whitegate",
    home: Vec3::new(22., 0., 2.),
};
pub const BLANK_TARGET: SessionActor = SessionActor {
    scene: ch2::AYDEEWA_SUBTERRANE.scene,
    area: ch2::AYDEEWA_SUBTERRANE.area,
    id: 0x0104426e,
    row: 621,
    name: "???",
    home: Vec3::new(84., -39.597065, 102.),
};
pub const SESSION_SPEAKERS: [SessionActor; 2] = [IMPERIAL_WHITEGATE, BLANK_TARGET];

/// The authored rows, checked whenever the capability is on:
/// - each route reverses to itself, its arrival clear of the return plane
///   and of every walking plane of its zone;
/// - each session speaker is in its zone's owned identity range, clear of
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
    // The earlier arrivals of Caedarva stay clear of the new plane.
    for r in ch2::Route::ALL
        .into_iter()
        .filter(|r| r.destination_scene() == ch2::CAEDARVA_MIRE.scene)
    {
        if on_plane(r.exit().arrival, Route::CaedarvaToArrapago.exit(), 1., 4.) {
            return Err(format!("Route {r:?} arrives on a 28E walking plane"));
        }
    }
    for d in SESSION_SPEAKERS {
        if d.name.is_empty() || (d.id >> 12) != (0x01000 | u32::from(d.area)) {
            return Err(format!("{} drifted from its owned row", d.name));
        }
        if planes(d.scene).any(|e| on_plane(d.home, e, 1., 4.)) {
            return Err(format!("{} stands on a walking plane", d.name));
        }
        let arrivals = Route::ALL
            .into_iter()
            .filter(|q| q.destination_scene() == d.scene)
            .map(|q| q.exit().arrival)
            .chain(
                ch2::Route::ALL
                    .into_iter()
                    .filter(|q| q.destination_scene() == d.scene)
                    .map(|q| q.exit().arrival),
            )
            .chain(
                az::ChapterOnePassage::ALL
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
            );
        for a in arrivals {
            if a.distance(d.home) < 3. {
                return Err(format!("{} crowds an arrival", d.name));
            }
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

/// What the Cutter says (The Black Coffin): before the mission, while it is
/// due (with or without the coin), while the fight is open and after the win.
pub fn cutter_pages(completed: u8, has_coin: bool, open: bool) -> Vec<String> {
    use crate::mission_line::THE_BLACK_COFFIN;
    let line = if completed > THE_BLACK_COFFIN {
        "The Cutter rocks at its mooring. The Ashu Talif's crew will not trouble this shore again."
    } else if open {
        "A sailor of the Ashu Talif leaps from the Cutter onto the reef. Defeat the crew."
    } else if completed == THE_BLACK_COFFIN && has_coin {
        "The dolphin crest on your gold coin catches the eye of the Cutter's crew. Examine the Cutter again to show it and face them."
    } else if completed == THE_BLACK_COFFIN {
        "A small boat of the Ashu Talif. Its crew will not deal with anyone who lacks the Ephramadian gold coin."
    } else {
        "A small boat is moored among the wreck timbers."
    };
    vec![line.to_owned()]
}
