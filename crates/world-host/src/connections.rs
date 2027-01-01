//! Bounded connections calibrated against owned upward-Y terrain fingerprints.
//! Names/adjacency are behavioral references; planes and arrivals are authored
//! within the supported road approaches, not decoded retail zone-line volumes.
//! See docs/research/steam-client-layout.md (connected-world calibration).
use glam::Vec3;
use std::{io::Read, path::Path};
pub mod windurst_charge;
pub mod windurst_experiment;
pub mod zone_lines;

pub const ROLANBERRY: u64 = 0xb9c5_bff5_e354_9c3f;
pub const PASHHOW: u64 = 0x3685_7455_dd9d_9b7f;
pub const SANDORIA_CITY: u64 = 0x6ed9_46f7_9fed_f682;
pub const GHELSBA_OUTPOST: u64 = 0xd729_76f6_a6d4_3419;
pub const NORTHERN_SANDORIA: u64 = 0x572c_254b_7c19_62fe;
pub const WEST_RONFAURE: u64 = 0xcf4b_ef0a_f0fb_23d6;
pub const EAST_RONFAURE: u64 = 0x08ec_3df3_5480_439d;
pub const LA_THEINE: u64 = 0xa091_a972_2cc4_9366;
pub const RANPERRE_TOMB: u64 = 0xa2b9_42d0_6771_1050;
pub const VALKURM: u64 = 0xf6b2_51d1_d185_ee08;

/// Gate N6: engine-authored walking links of the Bastok/Windurst nation
/// missions that touch a Zilart zone (whose passages are otherwise exactly
/// its authored stand-ins): the Sanctuary of Zi'Tah (121's "Training area:
/// The Boyahda Tree", msg 10628) <-> the Boyahda Tree (153), staged at its
/// Mandragora Warden. Expected only when both scenes are in the catalog.
pub const NATION_PASSAGES: [(&str, u64, u64, &str); 2] = [
    (
        "ZitahToBoyahda",
        0x1423_3634_f47c_6dd8,
        0x3661_1e82_730d_b7d4,
        "14233634f47c6dd8\t36611e82730db7d4\tZ\t14\t-1\t47\t55\t-2\t1.5\t86.7\t-8.5\t136.8\t0\t0",
    ),
    (
        "BoyahdaToZitah",
        0x3661_1e82_730d_b7d4,
        0x1423_3634_f47c_6dd8,
        "36611e82730db7d4\t14233634f47c6dd8\tX\t91\t1\t136\t142\t-10\t-6\t54.667\t-0.8666105\t21.333\t0\t0",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exit {
    RolanberryToPashhow,
    PashhowToRolanberry,
    Authored(Boundary),
    /// Physical same-area portal; movement crossing is authoritative.
    LocalPortal(Boundary),
}
/// Validated, privately authored geometry, not a decoded retail zone line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boundary {
    source: u64,
    destination: u64,
    axis: Axis,
    plane: f32,
    outward: f32,
    lateral: [f32; 2],
    height: [f32; 2],
    position: Vec3,
    heading: f32,
    yaw: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    X,
    Z,
    /// A teleporter's pad on the floor: a box of `plane`..`outward` along X,
    /// `lateral` along Z and `height`, entered from any side.
    Pad,
}
/// Immutable session configuration; clients cannot replace it with a packet.
#[derive(Clone, Debug)]
pub struct Graph {
    edges: Vec<Exit>,
    /// Structural service access only. These never produce movement crossings;
    /// live host permits enforce pass, fare, timing and destination clearance.
    services: Vec<world_core::kazham::Route>,
    populations: Vec<world_core::area::Definition>,
    windurst_charge_selected: bool,
    /// Owned zone lines carrying some of `edges` (re701, `zone_lines`).
    lines: Vec<zone_lines::Bound>,
}
impl Default for Graph {
    fn default() -> Self {
        Self {
            edges: vec![Exit::RolanberryToPashhow, Exit::PashhowToRolanberry],
            services: Vec::new(),
            populations: Vec::new(),
            windurst_charge_selected: false,
            lines: Vec::new(),
        }
    }
}
/// The Stellar Fulcrum's entrance stood at Upper Delkfutt's Tower's Elevator
/// in the connections of earlier builds. Those two rows are read as the
/// teleporter pad's, so a build made before the move needs no rebuild.
fn moved(mut b: Boundary) -> Boundary {
    use world_core::zilart_zones::ArenaPassage::{DelkfuttToFulcrum, FulcrumToDelkfutt};
    let is = |p: world_core::zilart_zones::ArenaPassage| {
        (b.source, b.destination) == (p.source_scene(), p.destination_scene())
    };
    if is(DelkfuttToFulcrum) && b.plane == 24. && b.lateral == [-309., -305.] {
        let pad = DelkfuttToFulcrum.exit();
        b.axis = match pad.axis {
            world_core::norg::Axis::X => Axis::X,
            world_core::norg::Axis::Z => Axis::Z,
        };
        (b.plane, b.outward) = (pad.plane, pad.outward);
        (b.lateral, b.height) = (pad.lateral, pad.height);
    } else if is(FulcrumToDelkfutt) && b.position == Vec3::new(-312., 144.027, 12.) {
        let pad = FulcrumToDelkfutt.exit();
        b.position = pad.arrival;
        // The unturned graph (`jungle.connections`) keeps its zeros.
        if b.heading != 0. {
            (b.heading, b.yaw) = (pad.heading, pad.yaw);
        }
    }
    b
}
impl Graph {
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| format!("Open connections {}: {e}", path.display()))?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::parse(&bytes)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 1024 * 1024 {
            return Err("Connections exceed 1 MiB.".into());
        }
        let text = std::str::from_utf8(bytes).map_err(|_| "Connections must be UTF-8.")?;
        let mut lines = text.lines();
        let version = match lines.next() {
            Some("FFXI_CONNECTIONS_V1") => 1,
            Some("FFXI_CONNECTIONS_V2") => 2,
            _ => return Err("Expected supported connections header.".into()),
        };
        let mut edges = Vec::new();
        for (row, line) in lines.enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if edges.len() == 2048 {
                return Err("Connections contain at most 2048 directed exits.".into());
            }
            let fields: Vec<_> = line.split('\t').collect();
            let local = version == 2 && fields.len() == 15 && fields[14] == "local";
            if fields.len() != 14 && !local {
                return Err(format!(
                    "Connection row {} needs 14 tab-separated fields.",
                    row + 2
                ));
            }
            let zone = |i: usize| -> Result<u64, String> {
                if fields[i].len() != 16 || !fields[i].bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("Scenes need 16 hexadecimal digits.".into());
                }
                u64::from_str_radix(fields[i], 16).map_err(|_| "Invalid scene fingerprint.".into())
            };
            let number = |i: usize| -> Result<f32, String> {
                let n: f32 = fields[i]
                    .parse()
                    .map_err(|_| "Invalid connection number.")?;
                if !n.is_finite() || n.abs() > 1_000_000. {
                    return Err("Connection numbers must be finite and bounded.".into());
                }
                Ok(n)
            };
            let b = moved(Boundary {
                source: zone(0)?,
                destination: zone(1)?,
                axis: match fields[2] {
                    "X" => Axis::X,
                    "Z" => Axis::Z,
                    "P" => Axis::Pad,
                    _ => return Err("Connection axis must be X, Z or P.".into()),
                },
                plane: number(3)?,
                outward: number(4)?,
                lateral: [number(5)?, number(6)?],
                height: [number(7)?, number(8)?],
                position: Vec3::new(number(9)?, number(10)?, number(11)?),
                heading: number(12)?,
                yaw: number(13)?,
            });
            if b.source == 0
                || b.destination == 0
                || (b.source == b.destination) != local
                || match b.axis {
                    Axis::X | Axis::Z => ![-1., 1.].contains(&b.outward),
                    Axis::Pad => b.plane >= b.outward || b.outward - b.plane > 32.,
                }
                || b.lateral[0] >= b.lateral[1]
                || b.lateral[1] - b.lateral[0] > 1024.
                || b.height[0] >= b.height[1]
                || b.height[1] - b.height[0] > 256.
                || b.heading.abs() > std::f32::consts::PI
                || b.yaw.abs() > std::f32::consts::PI
            {
                return Err(format!(
                    "Invalid directed connection bounds at row {}.",
                    row + 2
                ));
            }
            if edges.iter().any(|e: &Exit| b.intersects(e.boundary())) {
                return Err(
                    "Connection planes overlap at the same source; crossing must be unambiguous."
                        .into(),
                );
            }
            edges.push(if local {
                Exit::LocalPortal(b)
            } else {
                Exit::Authored(b)
            });
        }
        let graph = Self {
            edges,
            services: Vec::new(),
            populations: Vec::new(),
            windurst_charge_selected: false,
            lines: Vec::new(),
        };
        graph.windurst_experiment_pair()?;
        Ok(graph)
    }
    pub fn edges(&self) -> &[Exit] {
        &self.edges
    }
    pub fn services(&self) -> &[world_core::kazham::Route] {
        &self.services
    }
    /// re798: one package ships one fixed-name walking graph
    /// (`rank-ten.connections`, `jungle.connections`) beside every catalog,
    /// and a later catalog adds areas an earlier one lacks (re797's three
    /// [S] areas beside `world-toau.areas` .. `world-field6.areas`). An edge
    /// with an endpoint outside `scenes` is dropped only when that endpoint
    /// is a verified owned landscape (a known area this catalog lacks); an
    /// edge naming any other scene stays, so `validate_catalog` still refuses
    /// it. A graph whose edges all lie in the catalog is returned unchanged,
    /// so every catalog that loaded before loads exactly as before.
    pub fn within_catalog(mut self, scenes: &[u64]) -> Self {
        let absent_known = |scene: u64| {
            !scenes.contains(&scene)
                && world_core::landscapes::VERIFIED
                    .iter()
                    .any(|landscape| landscape.scene == scene)
        };
        self.edges
            .retain(|e| !absent_known(e.source()) && !absent_known(e.destination()));
        self
    }
    /// Trusted complete-content binding, not parsed walking geometry or a
    /// command. The ocean is not represented as an ordinary zone boundary.
    pub fn with_kazham_services(
        mut self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        // Bounded by the journal's world extent (28A raised the old fixed
        // 128-area bound, which the 129-area catalog exceeds).
        if areas.is_empty() || areas.len() > crate::journal::MAX_WORLDS {
            return Err("Population catalog exceeds the bounded campaign extent".into());
        }
        world_core::kazham::validate_acquisition(areas)?;
        self.services = world_core::kazham::Route::ALL.to_vec();
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        self = self.within_catalog(&scenes);
        self.validate_catalog(&scenes)?;
        let missing = self.inaccessible_from(SANDORIA_CITY, &scenes)?;
        if !missing.is_empty() {
            // Gate N5: name the unreachable scenes.
            return Err(format!(
                "Kazham requires outward and return access to all required camps and services (unreachable: {})",
                missing
                    .iter()
                    .map(|s| format!("{s:016x}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        self.populations = areas.to_vec();
        self.windurst_experiment_capability()?;
        Ok(self)
    }
    pub(crate) fn populations(&self) -> &[world_core::area::Definition] {
        &self.populations
    }
    pub fn validate_catalog(&self, scenes: &[u64]) -> Result<(), String> {
        let unique = scenes
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        if unique.len() != scenes.len() {
            return Err("Connection catalog has repeated scene identities.".into());
        }
        for route in world_core::kazham::Route::ALL {
            if self.edges.iter().any(|e| {
                e.source() == route.source_scene() && e.destination() == route.destination_scene()
            }) {
                return Err(
                    "Kazham's ocean route requires its airship service, not a walking exit".into(),
                );
            }
        }
        if self.services.iter().any(|r| {
            !unique.contains(&r.source_scene()) || !unique.contains(&r.destination_scene())
        }) {
            return Err("Airship service lacks a required stop in the area catalog".into());
        }
        if self
            .edges
            .iter()
            .any(|e| !unique.contains(&e.source()) || !unique.contains(&e.destination()))
        {
            return Err(
                "Every connection source and destination must occur in the area catalog.".into(),
            );
        }
        Ok(())
    }
    /// A Royal pack is usable only with its ordinary two-way walking route.
    /// Endpoint terrain clearance is checked separately when loading the pack.
    pub fn validate_royal_pack(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::nation_mission::royal;
        let route = [
            0xb719ea50f241525e,
            royal::ZERUHN,
            royal::KORROLOKA,
            royal::EAST_ALTEPA,
            royal::WEST_ALTEPA,
        ];
        if !route[1..].iter().any(|s| scenes.contains(s)) {
            return Ok(());
        }
        let required = route.into_iter().chain([
            SANDORIA_CITY,
            RANPERRE_TOMB,
            world_core::nation_mission::journey::CHATEAU,
        ]);
        if required.clone().any(|s| !scenes.contains(&s)) {
            return Err("Royal missions require the complete route and mission areas".into());
        }
        for pair in route.windows(2) {
            for (from, to) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                if !self
                    .edges
                    .iter()
                    .any(|e| !e.local_portal() && e.source() == from && e.destination() == to)
                {
                    return Err(format!(
                        "Royal walking route is missing {from:016x} -> {to:016x}"
                    ));
                }
            }
        }
        for destination in [royal::TOMB_INNER_ENTRY, royal::TOMB_OUTER_ENTRY] {
            if !self.edges.iter().any(|e| {
                e.local_portal()
                    && e.source() == RANPERRE_TOMB
                    && e.destination() == RANPERRE_TOMB
                    && e.arrival_hint().0.distance(destination) < 0.01
            }) {
                return Err(
                    "Royal missions require the tomb door's inner passage and return latch".into(),
                );
            }
        }
        let inaccessible = self.inaccessible_from(SANDORIA_CITY, scenes)?;
        if required.into_iter().any(|s| inaccessible.contains(&s)) {
            return Err(
                "A required royal mission area lacks outward or return access from San d'Oria"
                    .into(),
            );
        }
        Ok(())
    }
    /// Explicit Stars capability requires every calibrated approach, including
    /// the three distinct Fort/Grotto passages. Area-level reachability alone
    /// cannot establish access between a multi-map area's isolated sections.
    pub fn validate_stars_pack(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::limit_break::stars;
        let approach = [0xcfd473ec62061a0d, 0x73c0718eab8b4676, 0x252b522bafc04686];
        let required = approach
            .into_iter()
            .chain([
                SANDORIA_CITY,
                GHELSBA_OUTPOST,
                world_core::limit_break::RULUDE,
                stars::world::for_job(world_core::jobs::Job::RedMage).scene,
                stars::world::for_job(world_core::jobs::Job::Monk).scene,
            ])
            .chain(stars::SOURCES.map(|s| {
                world_core::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == s.ordinal)
                    .expect("verified testimony area")
                    .scene
            }));
        if required.clone().any(|s| !scenes.contains(&s)) {
            return Err("Stars requires every arena, testimony camp and approach area".into());
        }
        let authored = Self::parse(include_bytes!(
            "../../world-core/content/campaign/sandoria-stars.connections"
        ))?;
        for edge in authored
            .edges
            .iter()
            .filter(|e| approach.contains(&e.source()) || approach.contains(&e.destination()))
        {
            if !self.edges.contains(edge) {
                return Err(format!(
                    "Stars is missing a calibrated walking passage {:016x} -> {:016x}",
                    edge.source(),
                    edge.destination()
                ));
            }
        }
        let inaccessible = self.inaccessible_from(SANDORIA_CITY, scenes)?;
        if required.into_iter().any(|s| inaccessible.contains(&s)) {
            return Err(
                "Stars requires outward and return walking access to its camps and arenas".into(),
            );
        }
        Ok(())
    }
    /// Rank7 access retains a one-way Oubliette ledge. Return to the dungeon is
    /// through the city/castle, never a reverse field gate up the cliff.
    pub fn validate_fountain_pack(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::nation_mission::{
            finale::world::QUICKSAND,
            royal::{EAST_ALTEPA, WEST_ALTEPA},
        };
        self.validate_catalog(scenes)?;
        if !scenes.contains(&QUICKSAND) {
            return Err("Fountain requires Quicksand Caves".into());
        }
        for (from, to) in [
            (EAST_ALTEPA, QUICKSAND),
            (QUICKSAND, EAST_ALTEPA),
            (QUICKSAND, WEST_ALTEPA),
        ] {
            if !self
                .edges
                .iter()
                .any(|e| !e.local_portal() && e.source() == from && e.destination() == to)
            {
                return Err("Fountain requires the calibrated Altepa sinkhole/return route".into());
            }
        }
        if self
            .edges
            .iter()
            .any(|e| e.source() == WEST_ALTEPA && e.destination() == QUICKSAND)
        {
            return Err("Fountain outward ledge cannot be used as an entrance".into());
        }
        Ok(())
    }
    /// Structural prerequisites only; clearance checks and earned mission
    /// controllers must also pass before publishing Lightbringer.
    pub fn lightbringer_gaps(&self, scenes: &[u64]) -> Vec<String> {
        use world_core::nation_mission::finale::lightbringer::JOURNEY;
        let mut gaps = Vec::new();
        for (_, scene, name) in JOURNEY {
            if !scenes.contains(&scene) {
                gaps.push(format!("missing journey area {name} ({scene:016x})"));
            }
        }
        for pair in JOURNEY.windows(2) {
            for (from, to) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                if !self
                    .edges
                    .iter()
                    .any(|e| !e.local_portal() && e.source() == from.1 && e.destination() == to.1)
                {
                    gaps.push(format!(
                        "missing ordinary walking exit {} -> {}",
                        from.2, to.2
                    ));
                }
            }
        }
        use world_core::nation_mission::finale::lightbringer::{
            JUNGLE_ARRIVALS, TEMPLE, TEMPLE_ARRIVALS, YHOATOR,
        };
        for (source, destination, arrivals) in [
            (YHOATOR, TEMPLE, TEMPLE_ARRIVALS),
            (TEMPLE, YHOATOR, JUNGLE_ARRIVALS),
        ] {
            for (index, arrival) in arrivals.into_iter().enumerate() {
                if !self.edges.iter().any(|e| {
                    !e.local_portal()
                        && e.source() == source
                        && e.destination() == destination
                        && e.arrival_hint().0.distance(arrival) < 0.2
                }) {
                    gaps.push(format!(
                        "missing Temple walking exit passage{} {source:016x} -> {destination:016x}",
                        index + 1
                    ));
                }
            }
        }
        for route in world_core::kazham::Route::ALL {
            if !self.services.contains(&route) {
                gaps.push(format!("missing earned Kazham service {route:?}"));
            }
        }
        match self.inaccessible_from(SANDORIA_CITY, scenes) {
            Ok(inaccessible) => {
                for (_, scene, name) in JOURNEY {
                    if inaccessible.contains(&scene) {
                        gaps.push(format!(
                            "{name} lacks outward/return access from San d'Oria"
                        ));
                    }
                }
            }
            Err(error) => gaps.push(format!("invalid journey graph: {error}")),
        }
        gaps
    }

    pub fn validate_lightbringer_pack(&self, scenes: &[u64]) -> Result<(), String> {
        self.validate_catalog(scenes)?;
        let gaps = self.lightbringer_gaps(scenes);
        if gaps.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Lightbringer access incomplete: {}",
                gaps.join("; ")
            ))
        }
    }

    /// Pack 2 cannot enable the existing rank-nine rules until the missing
    /// regional maps and their ordinary walking/return routes are in the same
    /// catalog. This is a structural gate; actor placement and encounter
    /// controllers remain separate publication requirements.
    pub fn rank_ten_gaps(&self, scenes: &[u64]) -> Vec<String> {
        use world_core::nation_mission::{finale::lightbringer::TEMPLE, royal::WEST_ALTEPA};
        let area_scene = |ordinal| {
            world_core::landscapes::VERIFIED
                .iter()
                .find(|landscape| landscape.area == ordinal)
                .map(|landscape| landscape.scene)
        };
        let required_ordinals = [
            174, // Kuftal Tunnel
            113, // Cape Teriggan
            128, // Valley of Sorrows
            112, // Xarcabard
            195, // Eldieme Necropolis
            105, // Batallia Downs
            204, // Fei'Yin
            206, // Qu'Bia Arena
            190, // King Ranperre's Tomb
            231, // Northern San d'Oria
            233, // Chateau d'Oraguille
        ];
        let mut gaps = Vec::new();
        let mut required = required_ordinals
            .into_iter()
            .filter_map(|ordinal| {
                let Some(scene) = area_scene(ordinal) else {
                    gaps.push(format!("no verified landscape binding for area {ordinal}"));
                    return None;
                };
                if !scenes.contains(&scene) {
                    gaps.push(format!(
                        "missing rank-ten journey area {ordinal} ({scene:016x})"
                    ));
                }
                Some(scene)
            })
            .collect::<Vec<_>>();
        if !scenes.contains(&TEMPLE) {
            gaps.push(format!(
                "missing rank-ten predecessor Temple ({TEMPLE:016x})"
            ));
        }
        required.push(TEMPLE);
        let kuftal = area_scene(174).unwrap_or_default();
        let teriggan = area_scene(113).unwrap_or_default();
        let sorrows = area_scene(128).unwrap_or_default();
        for (source, destination, label) in [
            (WEST_ALTEPA, kuftal, "West Altepa -> Kuftal"),
            (kuftal, WEST_ALTEPA, "Kuftal -> West Altepa"),
            (kuftal, teriggan, "Kuftal -> Cape Teriggan"),
            (teriggan, kuftal, "Cape Teriggan -> Kuftal"),
            (teriggan, sorrows, "Cape Teriggan -> Valley of Sorrows"),
            (sorrows, teriggan, "Valley of Sorrows -> Cape Teriggan"),
        ] {
            if source != 0
                && destination != 0
                && !self.edges.iter().any(|edge| {
                    !edge.local_portal()
                        && edge.source() == source
                        && edge.destination() == destination
                })
            {
                gaps.push(format!("missing rank-ten walking return route {label}"));
            }
        }
        if let Ok(inaccessible) = self.inaccessible_from(SANDORIA_CITY, scenes) {
            for scene in required {
                if inaccessible.contains(&scene) {
                    gaps.push(format!(
                        "rank-ten area {scene:016x} lacks outward/return access"
                    ));
                }
            }
            if inaccessible.contains(&TEMPLE) {
                gaps.push("rank-ten predecessor Temple is disconnected from San d'Oria".into());
            }
        } else {
            gaps.push("rank-ten catalog or connection graph is invalid".into());
        }
        gaps
    }

    /// Norg's offline stand-in access: when Norg is in the catalog, its only
    /// exits are the exact authored Kazham pier/tunnel pair, in both directions.
    /// Catalogs without Norg are unaffected.
    pub fn validate_norg_passage(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::norg::{Passage, SCENE};
        if !scenes.contains(&SCENE) {
            return Ok(());
        }
        self.validate_catalog(scenes)?;
        let touching = self
            .edges
            .iter()
            .filter(|e| e.source() == SCENE || e.destination() == SCENE)
            .count();
        // Its owned zone line to Sea Serpent Grotto, when the catalog carries
        // the client-line passages.
        let client =
            self.zone_line_passages_at(SCENE, scenes, self.carries_zone_line_passages())?;
        if touching != Passage::ALL.len() + client {
            return Err("Norg needs exactly its authored Kazham passage pair".into());
        }
        for passage in Passage::ALL {
            let expected =
                Self::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", passage.row()).as_bytes())?.edges
                    [0];
            if !self.edges.contains(&expected) {
                return Err(format!(
                    "Norg passage {passage:?} differs from its authored stand-in"
                ));
            }
        }
        if !self.inaccessible_from(SCENE, scenes)?.is_empty() {
            return Err("Norg lacks outward and return access to the catalog".into());
        }
        Ok(())
    }
    /// The six later Zilart areas' offline stand-in access, and that of the
    /// four extended areas (Zi'Tah and the Promyvions), of Behemoth's
    /// Dominion and of the three battlefield arenas: for each one in the
    /// catalog, its exits and entries are exactly the authored typed passages
    /// touching it, in both directions. Catalogs without them are unaffected.
    pub fn validate_zilart_passages(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::zilart_zones::{
            ArenaPassage, ExtendedPassage, LaterPassage, Passage, ARENA_ZONES, EXTENDED_ZONES,
            LATER_ZONES, ZONES,
        };
        let present = ZONES
            .iter()
            .chain(&EXTENDED_ZONES)
            .chain(&LATER_ZONES)
            .chain(&ARENA_ZONES)
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if present.is_empty() {
            return Ok(());
        }
        self.validate_catalog(scenes)?;
        // re706: the client-line passages are all present or all absent.
        let lines = self.carries_zone_line_passages();
        // 27R: the Apocalypse Nigh rows are all present (a zilart-paradox
        // catalog) or all absent (every earlier catalog).
        let nigh = world_core::zilart_paradox::NighPassage::ALL
            .iter()
            .any(|p| self.typed_edge(&p.row()).is_some());
        for zone in present {
            // Passages whose other end is absent are not expected.
            let expected = Passage::touching(zone.scene)
                .map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                })
                .chain(ExtendedPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(LaterPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(ArenaPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // A Promyvion also holds its Spire's passages (27C).
                .chain(
                    world_core::promathia_zones::ArenaPassage::touching(zone.scene).map(|p| {
                        (
                            format!("{p:?}"),
                            p.source_scene(),
                            p.destination_scene(),
                            p.row(),
                        )
                    }),
                )
                // Zilart's Apocalypse Nigh (27R): Ru'Aun Gardens ↔ Empyreal
                // Paradox (host-taken), only in a catalog that carries them.
                .chain(
                    world_core::zilart_paradox::NighPassage::touching(zone.scene)
                        .filter(|_| nigh)
                        .map(|p| {
                            (
                                format!("{p:?}"),
                                p.source_scene(),
                                p.destination_scene(),
                                p.row(),
                            )
                        }),
                )
                // Gate N6: the nation missions' Sanctuary of Zi'Tah <-> Boyahda
                // Tree walking links, only in a catalog that carries the tree.
                .chain(
                    NATION_PASSAGES
                        .iter()
                        .filter(|(_, source, destination, _)| {
                            *source == zone.scene || *destination == zone.scene
                        })
                        .map(|(name, source, destination, row)| {
                            (name.to_string(), *source, *destination, row.to_string())
                        }),
                )
                .filter(|(_, source, destination, _)| {
                    scenes.contains(source) && scenes.contains(destination)
                })
                .collect::<Vec<_>>();
            let touching = self
                .edges
                .iter()
                .filter(|e| e.source() == zone.scene || e.destination() == zone.scene)
                .count();
            let client = self.zone_line_passages_at(zone.scene, scenes, lines)?;
            if expected.is_empty() || touching != expected.len() + client {
                return Err(format!(
                    "{} needs exactly its authored stand-in passages",
                    zone.name
                ));
            }
            for (passage, _, _, row) in expected {
                let expected =
                    Self::parse(format!("FFXI_CONNECTIONS_V1\n{row}\n").as_bytes())?.edges[0];
                if !self.edges.contains(&expected) {
                    return Err(format!(
                        "Zilart passage {passage} differs from its authored stand-in"
                    ));
                }
            }
            if !self.inaccessible_from(zone.scene, scenes)?.is_empty() {
                return Err(format!(
                    "{} lacks outward and return access to the catalog",
                    zone.name
                ));
            }
        }
        Ok(())
    }
    /// The Treasures of Aht Urhgan areas' typed access (28A): for Aht Urhgan
    /// Whitegate and Al Zahbi in the catalog, their exits and entries are
    /// exactly the authored [`world_core::aht_urhgan_zones::Passage`] (on
    /// foot) and [`world_core::aht_urhgan_zones::Ferry`] (host-only) rows, in
    /// both directions, both zones are present together, and each has
    /// outward and return access. Catalogs without them are unaffected.
    ///
    /// 28C: Wajaom Woodlands and Bhaflau Thickets come together or not at
    /// all, only beside Whitegate and Al Zahbi; each zone then also carries
    /// exactly its [`world_core::aht_urhgan_zones::ChapterOnePassage`] (on
    /// foot) and [`world_core::aht_urhgan_zones::RunicPortal`] (host-only)
    /// rows. A catalog without them (`toau-working-r2`) has none of those rows.
    ///
    /// 28D: Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal
    /// Undersea Ruins come together or not at all, only beside the 28C zones;
    /// every zone touched then also carries exactly its
    /// [`world_core::toau_chapter_two::Route`] rows (on foot and host-only).
    /// A catalog without them (`toau-working-r3`) has none of those rows.
    ///
    /// 28E: Arrapago Reef comes only beside the 28D zones; it and Caedarva
    /// Mire then also carry exactly their
    /// [`world_core::toau_chapter_three::Route`] rows (on foot). A catalog
    /// without it (`toau-working-r4`, `r5`) has none of those rows.
    ///
    /// 28F: Mount Zhayolm and the Navukgo Execution Chamber come together and
    /// only beside Arrapago Reef; they and the Alzadaal Undersea Ruins then
    /// also carry exactly their [`world_core::toau_chapter_four::Route`] rows
    /// (on foot). A catalog without them (`toau-working-r6`) has none of
    /// those rows.
    ///
    /// 28G: the Jade Sepulcher, Periqia and Talacca Cove come together and
    /// only beside Mount Zhayolm and Navukgo; they, Bhaflau Thickets,
    /// Arrapago Reef and Caedarva Mire then also carry exactly their
    /// [`world_core::toau_chapter_five::Route`] rows (on foot, and the
    /// host-only Periqia stand-in). A catalog without them
    /// (`toau-working-r7`) has none of those rows.
    ///
    /// 28H: Nyzul Isle comes only beside the Jade Sepulcher, Periqia and
    /// Talacca Cove; it and the Alzadaal Undersea Ruins then also carry
    /// exactly their [`world_core::toau_chapter_six::Route`] rows (the
    /// host-only Nyzul Isle stand-in). A catalog without it
    /// (`toau-working-r8`) has none of those rows.
    pub fn validate_aht_urhgan_passages(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, CHAPTER_ONE_ZONES, MHAURA_SCENE, ZONES,
        };
        let present = ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        let field = CHAPTER_ONE_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if present.is_empty() && field.is_empty() {
            return Ok(());
        }
        if present.len() != ZONES.len() || !scenes.contains(&MHAURA_SCENE) {
            return Err(
                "Aht Urhgan Whitegate and Al Zahbi need each other and Mhaura in the catalog"
                    .into(),
            );
        }
        if !field.is_empty() && field.len() != CHAPTER_ONE_ZONES.len() {
            return Err(
                "Wajaom Woodlands and Bhaflau Thickets need each other in the catalog".into(),
            );
        }
        let chapter_one = !field.is_empty();
        use world_core::toau_chapter_two::{Route, ZONES as CHAPTER_TWO_ZONES};
        let second = CHAPTER_TWO_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if !second.is_empty() && (second.len() != CHAPTER_TWO_ZONES.len() || !chapter_one) {
            return Err(
                "Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins need each other and the 28C zones in the catalog"
                    .into(),
            );
        }
        let chapter_two = !second.is_empty();
        use world_core::toau_chapter_three::{Route as ThirdRoute, ZONES as CHAPTER_THREE_ZONES};
        let third = CHAPTER_THREE_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if !third.is_empty() && !chapter_two {
            return Err("Arrapago Reef needs the 28D zones in the catalog".into());
        }
        let chapter_three = !third.is_empty();
        use world_core::toau_chapter_four::{Route as FourthRoute, ZONES as CHAPTER_FOUR_ZONES};
        let fourth = CHAPTER_FOUR_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if !fourth.is_empty() && (fourth.len() != CHAPTER_FOUR_ZONES.len() || !chapter_three) {
            return Err(
                "Mount Zhayolm and the Navukgo Execution Chamber need each other and Arrapago Reef in the catalog"
                    .into(),
            );
        }
        let chapter_four = !fourth.is_empty();
        use world_core::toau_chapter_five::{Route as FifthRoute, ZONES as CHAPTER_FIVE_ZONES};
        let fifth = CHAPTER_FIVE_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if !fifth.is_empty() && (fifth.len() != CHAPTER_FIVE_ZONES.len() || !chapter_four) {
            return Err(
                "The Jade Sepulcher, Periqia and Talacca Cove need each other and Mount Zhayolm in the catalog"
                    .into(),
            );
        }
        let chapter_five = !fifth.is_empty();
        use world_core::toau_chapter_six::{Route as SixthRoute, ZONES as CHAPTER_SIX_ZONES};
        let sixth = CHAPTER_SIX_ZONES
            .iter()
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        if !sixth.is_empty() && !chapter_five {
            return Err(
                "Nyzul Isle needs the Jade Sepulcher, Periqia and Talacca Cove in the catalog"
                    .into(),
            );
        }
        let chapter_six = !sixth.is_empty();
        self.validate_catalog(scenes)?;
        // re706: the client-line passages are all present or all absent.
        let lines = self.carries_zone_line_passages();
        // 28D2: a `toau-working-r4` catalog keeps the 28D stair-foot rows
        // for Nashmau <-> Caedarva (both of them; a mix is refused below).
        let stair_foot = chapter_two
            && Route::NashmauToCaedarva
                .stair_foot_row()
                .and_then(|row| self.typed_edge(&row))
                .is_some();
        let route_row = |p: Route| {
            p.stair_foot_row()
                .filter(|_| stair_foot)
                .unwrap_or_else(|| p.row())
        };
        for zone in present
            .into_iter()
            .chain(field)
            .chain(second)
            .chain(third)
            .chain(fourth)
            .chain(fifth)
            .chain(sixth)
        {
            let expected = Passage::touching(zone.scene)
                .map(|p| (format!("{p:?}"), p.row()))
                .chain(Ferry::touching(zone.scene).map(|f| (format!("{f:?}"), f.row())))
                .chain(
                    ChapterOnePassage::touching(zone.scene)
                        .filter(|_| chapter_one)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .chain(
                    RunicPortal::touching(zone.scene)
                        .filter(|_| chapter_one)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .chain(
                    Route::touching(zone.scene)
                        .filter(|_| chapter_two)
                        .map(|p| (format!("{p:?}"), route_row(p))),
                )
                .chain(
                    ThirdRoute::touching(zone.scene)
                        .filter(|_| chapter_three)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .chain(
                    FourthRoute::touching(zone.scene)
                        .filter(|_| chapter_four)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .chain(
                    FifthRoute::touching(zone.scene)
                        .filter(|_| chapter_five)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .chain(
                    SixthRoute::touching(zone.scene)
                        .filter(|_| chapter_six)
                        .map(|p| (format!("{p:?}"), p.row())),
                )
                .collect::<Vec<_>>();
            let touching = self
                .edges
                .iter()
                .filter(|e| e.source() == zone.scene || e.destination() == zone.scene)
                .count();
            let client = self.zone_line_passages_at(zone.scene, scenes, lines)?;
            if expected.is_empty() || touching != expected.len() + client {
                return Err(format!(
                    "{} needs exactly its authored Aht Urhgan passages",
                    zone.name
                ));
            }
            for (label, row) in expected {
                let edge =
                    Self::parse(format!("FFXI_CONNECTIONS_V1\n{row}\n").as_bytes())?.edges[0];
                if !self.edges.contains(&edge) {
                    return Err(format!(
                        "Aht Urhgan passage {label} differs from its authored row"
                    ));
                }
            }
            if !self.inaccessible_from(zone.scene, scenes)?.is_empty() {
                return Err(format!(
                    "{} lacks outward and return access to the catalog",
                    zone.name
                ));
            }
        }
        Ok(())
    }
    /// The Chains of Promathia areas' typed access (Tavnazian Safehold and
    /// Lufaise Meadows): for each one in the catalog, its exits and entries
    /// are exactly the authored [`world_core::promathia_zones::Passage`] rows
    /// whose other end is also in the catalog, in both directions, and it
    /// has outward and return access. Catalogs without them are unaffected.
    pub fn validate_promathia_passages(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::promathia_zones::{
            ArenaPassage, BibikiPassage, ChapterEightPassage, CoastPassage, ForkPassage,
            LinnPassage, MawPassage, MovalpolosPassage, ParadoxPassage, Passage, SavagePassage,
            ShaftPassage, UlmiaPassage, VahzlPassage, VahzlSpirePassage, WorshipPassage,
            BIBIKI_ZONES, CHAPTER_EIGHT_ZONES, CHAPTER_FIVE_ZONES, CHAPTER_FOUR_ZONES,
            CHAPTER_THREE_ZONES, CHAPTER_TWO_ZONES, LOUVERANCE_ZONES, PARADOX_ZONES, SPIRE_ZONES,
            ULMIA_ZONES, ZONES,
        };
        let present = ZONES
            .iter()
            .chain(&SPIRE_ZONES)
            .chain(&CHAPTER_TWO_ZONES)
            .chain(&CHAPTER_THREE_ZONES)
            .chain(&CHAPTER_FOUR_ZONES)
            .chain(&CHAPTER_FIVE_ZONES)
            .chain(&LOUVERANCE_ZONES)
            .chain(&ULMIA_ZONES)
            .chain(&CHAPTER_EIGHT_ZONES)
            .chain(&BIBIKI_ZONES)
            .chain(&PARADOX_ZONES)
            .filter(|z| scenes.contains(&z.scene))
            .collect::<Vec<_>>();
        // The Savage's passage joins two chapter 2 zones; it belongs to a
        // catalog only with the chapter 4 zones (27F).
        let chapter_four = CHAPTER_FOUR_ZONES.iter().any(|z| scenes.contains(&z.scene));
        if present.is_empty() {
            return Ok(());
        }
        self.validate_catalog(scenes)?;
        // re706: the client-line passages are all present or all absent.
        let lines = self.carries_zone_line_passages();
        // 27R: the Apocalypse Nigh rows are all present (a zilart-paradox
        // catalog) or all absent (every earlier catalog).
        let nigh = world_core::zilart_paradox::NighPassage::ALL
            .iter()
            .any(|p| self.typed_edge(&p.row()).is_some());
        for zone in present {
            // The walking passages, and (27C) the Spire passages touching it.
            let expected = Passage::touching(zone.scene)
                .map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                })
                .chain(ArenaPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Chapter 2 (27D): the coast passages and Monarch Linn's.
                .chain(CoastPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(LinnPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Chapter 3 (27E): the fork passages and the Maw's.
                .chain(ForkPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(MawPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Chapter 4 (27F): the worship passages and The Savage's.
                .chain(WorshipPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(
                    SavagePassage::touching(zone.scene)
                        .filter(|_| chapter_four)
                        .map(|p| {
                            (
                                format!("{p:?}"),
                                p.source_scene(),
                                p.destination_scene(),
                                p.row(),
                            )
                        }),
                )
                // Chapter 5 (27G): Pso'Xja ↔ Promyvion - Vahzl and the Spire's.
                .chain(VahzlPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(VahzlSpirePassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // 5-3 Louverance's path (27H): Konschtat ↔ Oldton ↔ Newton and
                // the Mine Shaft's.
                .chain(MovalpolosPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                .chain(ShaftPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // 5-3 Ulmia's path (27H2): Xarcabard ↔ Uleguerand ↔ Bearclaw
                // and Attohwa ↔ Boneyard.
                .chain(UlmiaPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Chapter 8 (27J): Sealion's Den ↔ Al'Taieu ↔ Hu'Xzoi ↔
                // Ru'Hmet.
                .chain(ChapterEightPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Bibiki Bay (27L): Buburimu Peninsula ↔ Bibiki Bay.
                .chain(BibikiPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Empyreal Paradox (27Q): Ru'Hmet ↔ Paradox (host-taken).
                .chain(ParadoxPassage::touching(zone.scene).map(|p| {
                    (
                        format!("{p:?}"),
                        p.source_scene(),
                        p.destination_scene(),
                        p.row(),
                    )
                }))
                // Zilart's Apocalypse Nigh (27R): Ru'Aun Gardens ↔ Empyreal
                // Paradox (host-taken), only in a catalog that carries them.
                .chain(
                    world_core::zilart_paradox::NighPassage::touching(zone.scene)
                        .filter(|_| nigh)
                        .map(|p| {
                            (
                                format!("{p:?}"),
                                p.source_scene(),
                                p.destination_scene(),
                                p.row(),
                            )
                        }),
                )
                .filter(|(_, source, destination, _)| {
                    scenes.contains(source) && scenes.contains(destination)
                })
                .collect::<Vec<_>>();
            let touching = self
                .edges
                .iter()
                .filter(|e| e.source() == zone.scene || e.destination() == zone.scene)
                .count();
            let client = self.zone_line_passages_at(zone.scene, scenes, lines)?;
            if expected.is_empty() || touching != expected.len() + client {
                return Err(format!(
                    "{} needs exactly its authored Promathia passages",
                    zone.name
                ));
            }
            for (p, _, _, row) in expected {
                let edge =
                    Self::parse(format!("FFXI_CONNECTIONS_V1\n{row}\n").as_bytes())?.edges[0];
                if !self.edges.contains(&edge) {
                    return Err(format!(
                        "Promathia passage {p} differs from its authored row"
                    ));
                }
            }
            if !self.inaccessible_from(zone.scene, scenes)?.is_empty() {
                return Err(format!(
                    "{} lacks outward and return access to the catalog",
                    zone.name
                ));
            }
        }
        Ok(())
    }
    /// The walking edge of this graph that is exactly the authored typed
    /// passage `row`, if the graph carries it.
    pub fn typed_edge(&self, row: &str) -> Option<Exit> {
        let expected = Self::parse(format!("FFXI_CONNECTIONS_V1\n{row}\n").as_bytes())
            .ok()?
            .edges
            .first()
            .copied()?;
        self.edges.contains(&expected).then_some(expected)
    }
    /// The one walking edge from `source` to `destination`, if the graph
    /// carries exactly one.
    pub fn pair_edge(&self, source: u64, destination: u64) -> Option<Exit> {
        let mut pair = self.edges.iter().filter(|e| {
            matches!(e, Exit::Authored(_)) && e.source() == source && e.destination() == destination
        });
        let first = pair.next().copied()?;
        pair.next().is_none().then_some(first)
    }
    /// Whether this graph carries the re706 client-line passages
    /// ([`world_core::zone_line_passages`]): any one of their pairs.
    pub fn carries_zone_line_passages(&self) -> bool {
        world_core::zone_line_passages::Passage::ALL
            .iter()
            .any(|p| {
                self.edges.iter().any(|e| {
                    e.source() == p.source_scene() && e.destination() == p.destination_scene()
                })
            })
    }
    /// re706: when the graph carries the client-line passages (`lines`), each
    /// one touching `zone` whose ends are both in `scenes` must be exactly one
    /// walking row for its pair, and neither end may hold a local portal (so
    /// an arrival at the client's marker cannot land beyond an in-zone
    /// gate). Returns how many of `zone`'s edges they account for.
    fn zone_line_passages_at(
        &self,
        zone: u64,
        scenes: &[u64],
        lines: bool,
    ) -> Result<usize, String> {
        if !lines {
            return Ok(0);
        }
        let mut count = 0;
        for p in world_core::zone_line_passages::Passage::touching(zone).filter(|p| {
            scenes.contains(&p.source_scene()) && scenes.contains(&p.destination_scene())
        }) {
            if self
                .pair_edge(p.source_scene(), p.destination_scene())
                .is_none()
            {
                return Err(format!(
                    "Client zone-line passage {p:?} needs exactly one walking row"
                ));
            }
            if self.edges.iter().any(|e| {
                e.local_portal()
                    && (e.source() == p.source_scene() || e.source() == p.destination_scene())
            }) {
                return Err(format!(
                    "Client zone-line passage {p:?} touches a zone with a local portal"
                ));
            }
            count += 1;
        }
        Ok(count)
    }
    pub fn validate_rank_ten_pack(&self, scenes: &[u64]) -> Result<(), String> {
        self.validate_catalog(scenes)?;
        let gaps = self.rank_ten_gaps(scenes);
        if gaps.is_empty() {
            Ok(())
        } else {
            Err(format!("Rank-ten access incomplete: {}", gaps.join("; ")))
        }
    }

    pub fn validate_rank_seven_pack(&self, scenes: &[u64]) -> Result<(), String> {
        use world_core::nation_mission::{journey, rank_seven as rank};
        if !scenes.contains(&rank::BOSTAUNIEUX) {
            return Ok(());
        }
        self.validate_catalog(scenes)?;
        for (from, to) in [
            (journey::CHATEAU, rank::BOSTAUNIEUX),
            (rank::BOSTAUNIEUX, journey::CHATEAU),
            (rank::BOSTAUNIEUX, rank::WEST_RONFAURE),
        ] {
            if !self
                .edges
                .iter()
                .any(|e| !e.local_portal() && e.source() == from && e.destination() == to)
            {
                return Err(
                    "Rank7 missions require the castle/oubliette walking route and outward ledge"
                        .into(),
                );
            }
        }
        if self
            .edges
            .iter()
            .any(|e| e.source() == rank::WEST_RONFAURE && e.destination() == rank::BOSTAUNIEUX)
        {
            return Err(
                "The Ronfaure ledge is an outward-only exit; return through the city".into(),
            );
        }
        if !self.inaccessible_from(SANDORIA_CITY, scenes)?.is_empty() {
            return Err("Rank7 catalog contains an area without outward and return access".into());
        }
        Ok(())
    }
    /// Structural access only: every required campaign area must have an outward
    /// and return route from its starting area. Terrain traversal remains a
    /// separate check; connected endpoints do not prove the road is walkable.
    /// re800: a Cavernous Maw pair whose two areas are both in `scenes`
    /// links them both ways (`shadowreign`: the maw's passage, a warp), so an
    /// [S] island such as North Gustaberg [S] and Bastok Markets [S] is
    /// reached through its maw.
    pub fn inaccessible_from(&self, start: u64, scenes: &[u64]) -> Result<Vec<u64>, String> {
        self.validate_catalog(scenes)?;
        if !scenes.contains(&start) {
            return Err("Campaign starting area is absent from its catalog.".into());
        }
        let maws = world_core::shadowreign::maws()
            .iter()
            .map(|m| (m.zone, m.destination.zone))
            // re803: and each Abyssea maw (today's into its Abyssea area and
            // the area's own back out), so the Abyssea islands are reached.
            .chain(
                world_core::abyssea::maws()
                    .iter()
                    .map(|m| (m.zone, m.destination.zone)),
            )
            // re816: Onward to Adoulin's Waypoint into Ceizak Battlegrounds
            // and a Home Point back from Western Adoulin.
            .chain(world_core::soa::passages())
            // re839: the instances' doors, the Enigmatic Devices and Yorcia
            // Weald's Home Point back.
            .chain(world_core::gate_passages::reach())
            // Dynamis: each entry NPC into its area, and each area's way out.
            .chain(world_core::dynamis::reach())
            // Limbus: Al'Taieu's Swirling Vortexes into Apollyon and its
            // Radiant Aureoles back.
            .chain(world_core::limbus::reach())
            // Assault: a staging point's Runic Seal into its instance area,
            // and the Rune of Release back.
            .chain(world_core::assault::reach())
            // Nyzul Isle: the Alzadaal seal in, a Rune of Transfer out.
            .chain(world_core::nyzul::reach())
            // The level-99 areas' Confluences, Veridical Confluxes, telepoints
            // and Ethereal Ingress.
            .chain(world_core::level99_areas::reach())
            // The residents who lead out (the Chateau's Faurie).
            .chain(world_core::event_exits::reach())
            .filter_map(|(zone, destination)| {
                let from = world_core::warp_network::scene(zone)?;
                let to = world_core::warp_network::scene(destination)?;
                (scenes.contains(&from) && scenes.contains(&to)).then_some((from, to))
            })
            .collect::<Vec<_>>();
        let reachable = |reverse: bool| {
            let mut visited = std::collections::HashSet::from([start]);
            let mut pending = vec![start];
            while let Some(scene) = pending.pop() {
                for (from, to) in self
                    .edges
                    .iter()
                    .map(|e| (e.source(), e.destination()))
                    .chain(
                        self.services
                            .iter()
                            .map(|r| (r.source_scene(), r.destination_scene())),
                    )
                    .chain(maws.iter().copied())
                {
                    let (source, destination) = if reverse { (to, from) } else { (from, to) };
                    if source == scene && visited.insert(destination) {
                        pending.push(destination);
                    }
                }
            }
            visited
        };
        let (outward, returning) = (reachable(false), reachable(true));
        let mut missing = scenes
            .iter()
            .copied()
            .filter(|s| !outward.contains(s) || !returning.contains(s))
            .collect::<Vec<_>>();
        missing.sort_unstable();
        Ok(missing)
    }
    /// The first link crossed by `before`→`after` in `source` (owned zone
    /// lines where bound, authored planes otherwise; see `zone_lines`).
    #[cfg(test)]
    pub(crate) fn crossing(&self, source: u64, before: Vec3, after: Vec3) -> Option<Exit> {
        self.crossing_line(source, before, after).map(|(e, _)| e)
    }
}
impl Boundary {
    /// Its extent along X and along Z.
    fn extent(self) -> [[f32; 2]; 2] {
        match self.axis {
            Axis::X => [[self.plane; 2], self.lateral],
            Axis::Z => [self.lateral, [self.plane; 2]],
            Axis::Pad => [[self.plane, self.outward], self.lateral],
        }
    }
    /// Whether `p` stands on this pad.
    fn on_pad(self, p: Vec3) -> bool {
        let [x, z] = self.extent();
        let within = |r: [f32; 2], v: f32| (r[0]..=r[1]).contains(&v);
        within(x, p.x) && within(z, p.z) && within(self.height, p.y)
    }
    fn intersects(self, other: Self) -> bool {
        if self.source != other.source
            || self.height[1] < other.height[0]
            || other.height[1] < self.height[0]
        {
            return false;
        }
        if self.axis == Axis::Pad || other.axis == Axis::Pad {
            let ([ax, az], [bx, bz]) = (self.extent(), other.extent());
            return ax[0] <= bx[1] && bx[0] <= ax[1] && az[0] <= bz[1] && bz[0] <= az[1];
        }
        if self.axis == other.axis {
            self.plane == other.plane
                && self.lateral[0] <= other.lateral[1]
                && other.lateral[0] <= self.lateral[1]
        } else {
            (self.lateral[0]..=self.lateral[1]).contains(&other.plane)
                && (other.lateral[0]..=other.lateral[1]).contains(&self.plane)
        }
    }
}
impl Exit {
    /// Whether the player walks this crossing. A link between an area of
    /// today and a Shadowreign ([S]) one is none: only the Cavernous Maws
    /// lead there and back, as in retail. The built graphs still hold four
    /// such links of an early version; they carry a character saved in the
    /// locked past home (`Host::shadowreign_return_exit`) and are neither
    /// drawn nor crossed.
    pub fn walked(self) -> bool {
        use world_core::shadowreign as sr;
        match (
            sr::zone_of_scene(self.source()),
            sr::zone_of_scene(self.destination()),
        ) {
            (Some(from), Some(to)) => sr::is_past(from) == sr::is_past(to),
            _ => true,
        }
    }
    pub fn local_portal(self) -> bool {
        matches!(self, Self::LocalPortal(_))
    }
    pub fn source(self) -> u64 {
        match self {
            Self::RolanberryToPashhow => ROLANBERRY,
            Self::PashhowToRolanberry => PASHHOW,
            Self::Authored(b) | Self::LocalPortal(b) => b.source,
        }
    }
    pub fn destination(self) -> u64 {
        match self {
            Self::RolanberryToPashhow => PASHHOW,
            Self::PashhowToRolanberry => ROLANBERRY,
            Self::Authored(b) | Self::LocalPortal(b) => b.destination,
        }
    }
    pub fn destination_name(self) -> &'static str {
        name(self.destination()).unwrap_or("Linked area")
    }
    /// Trusted terrain probe supplies the final ground height within this band.
    pub(crate) fn arrival(self) -> (Vec3, f32, f32) {
        match self {
            Self::RolanberryToPashhow => (Vec3::new(548., -20.25, 688.), std::f32::consts::PI, 0.),
            Self::PashhowToRolanberry => (Vec3::new(-90., 0.64, -908.), 0., std::f32::consts::PI),
            Self::Authored(b) | Self::LocalPortal(b) => (b.position, b.heading, b.yaw),
        }
    }
    fn boundary(self) -> Boundary {
        if let Self::Authored(b) | Self::LocalPortal(b) = self {
            return b;
        }
        let (plane, outward, lateral, height) = match self {
            Self::RolanberryToPashhow => (-912., -1., [-100., -84.], [-2., 6.]),
            // Owned collision and visual geometry meet on the lower approach
            // beyond the raised bank. Keep the incoming pose inside this plane.
            Self::PashhowToRolanberry => (697., 1., [540., 556.], [-26., -18.]),
            Self::Authored(_) | Self::LocalPortal(_) => unreachable!(),
        };
        let (position, heading, yaw) = self.arrival();
        Boundary {
            source: self.source(),
            destination: self.destination(),
            axis: Axis::Z,
            plane,
            outward,
            lateral,
            height,
            position,
            heading,
            yaw,
        }
    }
    /// Authored destination hint; final support and standing clearance are
    /// checked against the destination authority before any journal is written.
    pub fn arrival_hint(self) -> (Vec3, f32, f32) {
        self.arrival()
    }
    /// Display geometry only: a bearing to an exit is not a navigable route.
    pub fn map_hint(self) -> (Vec3, Vec3) {
        let b = self.boundary();
        let lateral = (b.lateral[0] + b.lateral[1]) * 0.5;
        let y = (b.height[0] + b.height[1]) * 0.5;
        match b.axis {
            Axis::X => (Vec3::new(b.plane, y, lateral), Vec3::X * b.outward),
            Axis::Z => (Vec3::new(lateral, y, b.plane), Vec3::Z * b.outward),
            Axis::Pad => (Vec3::new((b.plane + b.outward) * 0.5, y, lateral), Vec3::X),
        }
    }
    /// Display geometry only (re730 arrival audit): the plane's two lateral
    /// ends at its mid height, and its height band.
    pub fn plane_ends(self) -> ([Vec3; 2], [f32; 2]) {
        let b = self.boundary();
        let y = (b.height[0] + b.height[1]) * 0.5;
        let end = |l: f32| match b.axis {
            Axis::X => Vec3::new(b.plane, y, l),
            Axis::Z => Vec3::new(l, y, b.plane),
            Axis::Pad => Vec3::new((b.plane + b.outward) * 0.5, y, l),
        };
        ([end(b.lateral[0]), end(b.lateral[1])], b.height)
    }
    /// A supported-position candidate half a metre inside the source side
    /// (for a teleporter, its pad).
    /// The caller still checks terrain support and standing clearance.
    pub fn source_approach_hint(self) -> Vec3 {
        let (plane, outward) = self.map_hint();
        let b = self.boundary();
        match b.axis {
            Axis::X | Axis::Z => plane - outward * 0.5,
            Axis::Pad => plane.with_y(b.height[0] + 1.),
        }
    }
    /// Directed segment crossing; loading inside a volume or walking inward
    /// cannot trigger travel. Height/lateral bounds exclude other floors/roads.
    pub fn crossed(self, before: Vec3, after: Vec3) -> bool {
        self.cross_fraction(before, after).is_some()
    }
    pub(crate) fn cross_fraction(self, before: Vec3, after: Vec3) -> Option<f32> {
        if !before.is_finite() || !after.is_finite() {
            return None;
        }
        let boundary = self.boundary();
        if boundary.axis == Axis::Pad {
            return (!boundary.on_pad(before) && boundary.on_pad(after)).then_some(1.);
        }
        let coordinate = |p: Vec3| match boundary.axis {
            Axis::X => p.x,
            Axis::Z => p.z,
            Axis::Pad => unreachable!("handled above"),
        };
        let a = (coordinate(before) - boundary.plane) * boundary.outward;
        let b = (coordinate(after) - boundary.plane) * boundary.outward;
        if a >= 0. || b < 0. {
            return None;
        }
        let fraction = -a / (b - a);
        let at = before.lerp(after, fraction);
        let lateral = match boundary.axis {
            Axis::X => at.z,
            Axis::Z | Axis::Pad => at.x,
        };
        ((boundary.lateral[0]..=boundary.lateral[1]).contains(&lateral)
            && (boundary.height[0]..=boundary.height[1]).contains(&at.y))
        .then_some(fraction)
    }
}
pub fn name(zone: u64) -> Option<&'static str> {
    match zone {
        ROLANBERRY => Some("Rolanberry Fields"),
        PASHHOW => Some("Pashhow Marshlands"),
        SANDORIA_CITY => Some("Southern San d'Oria"),
        WEST_RONFAURE => Some("West Ronfaure"),
        EAST_RONFAURE => Some("East Ronfaure"),
        LA_THEINE => Some("La Theine Plateau"),
        VALKURM => Some("Valkurm Dunes"),
        RANPERRE_TOMB => Some("King Ranperre's Tomb"),
        NORTHERN_SANDORIA => Some("Northern San d'Oria"),
        GHELSBA_OUTPOST => Some("Ghelsba Outpost"),
        0xb719ea50f241525e => Some("Bastok Mines"),
        world_core::nation_mission::royal::ZERUHN => Some("Zeruhn Mines"),
        world_core::nation_mission::royal::KORROLOKA => Some("Korroloka Tunnel"),
        world_core::nation_mission::royal::EAST_ALTEPA => Some("Eastern Altepa Desert"),
        world_core::nation_mission::royal::WEST_ALTEPA => Some("Western Altepa Desert"),
        world_core::nation_mission::rank_seven::BOSTAUNIEUX => Some("Bostaunieux Oubliette"),
        world_core::norg::SCENE => Some("Norg"),
        scene => world_core::zilart_zones::zone_by_scene(scene)
            .or_else(|| world_core::promathia_zones::zone_by_scene(scene))
            .or_else(|| world_core::aht_urhgan_zones::zone_by_scene(scene))
            .map(|z| z.name),
    }
}
pub fn exits(zone: u64) -> &'static [Exit] {
    match zone {
        ROLANBERRY => &[Exit::RolanberryToPashhow],
        PASHHOW => &[Exit::PashhowToRolanberry],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    /// Delkfutt's Tower: a teleporter takes whoever steps on its pad, from
    /// any side, and nobody who stands or arrives beside it; the pads lie
    /// where the original's do.
    #[test]
    fn a_teleporter_pad_takes_whoever_steps_on_it() {
        use glam::Vec3;
        let text = include_str!("../../../scripts/game-recipe/world/rank-ten.connections");
        let graph = super::Graph::parse(text.as_bytes()).unwrap();
        let pads: Vec<_> = graph
            .edges()
            .iter()
            .filter(|e| e.boundary().axis == super::Axis::Pad)
            .copied()
            .collect();
        assert_eq!(pads.len(), 18);
        let first = pads
            .iter()
            .find(|e| e.crossed(Vec3::new(402., 33.9, 86.), Vec3::new(405., 33.9, 86.)))
            .expect("the third floor's pad of the tester's report");
        for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let middle = first.map_hint().0;
            assert!(first.crossed(middle + side * 5., middle + side * 2.));
            assert!(!first.crossed(middle + side * 2., middle + side * 5.));
            assert!(!first.crossed(middle + side, middle));
        }
        for pad in &pads {
            // Where one is put down is on no pad.
            let at = pad.arrival_hint().0;
            let there = || pads.iter().filter(|p| p.source() == pad.destination());
            assert!(there().all(|p| !p.boundary().on_pad(at)), "{pad:?}");
            assert!(pad.boundary().on_pad(pad.source_approach_hint()), "{pad:?}");
        }
        // From the tenth floor's elevator to the ambassadors: the stairs' three
        // pieces, then the basement's door, and the same way back.
        let upper = world_core::nation_mission::appointment::UPPER;
        let down = |x: f32, y: f32| {
            let on = Vec3::new(x, y, 31.3);
            let pad = pads
                .iter()
                .find(|p| p.source() == upper && p.boundary().on_pad(on));
            pad.expect("a stair line").arrival_hint().0
        };
        assert!(down(-300., 104.).distance(Vec3::new(12., 102., 28.)) < 2.);
        assert!(down(20., 40.).distance(Vec3::new(252., 38., 28.)) < 2.);
        assert!(down(260., 40.).distance(Vec3::new(28., 42., 28.)) < 2.);
        assert!(down(20., 104.).distance(Vec3::new(-292., 106., 28.)) < 2.);
        let lower = world_core::nation_mission::appointment::LOWER;
        let door = |from: u64, a: f32, b: f32| {
            let (a, b) = (Vec3::new(a, -16., 20.), Vec3::new(b, -16., 20.));
            let e = graph
                .edges()
                .iter()
                .find(|e| e.source() == from && e.crossed(a, b));
            e.expect("the basement's door").arrival_hint().0
        };
        // The sealed end of the corridor lies west of 520.
        assert!(door(upper, 319.9, 320.1).x > 522.);
        assert!(door(lower, 522.1, 521.9).x < 320.);
        let bad =
            |row: &str| super::Graph::parse(format!("FFXI_CONNECTIONS_V2\n{row}\n").as_bytes());
        let row =
            "9eb3f377f2980432\tad294b53e22c3eeb\tP\t403\t409\t83\t89\t33\t36\t-28\t48\t80\t0\t0";
        assert!(bad(row).is_ok());
        assert!(bad(&row.replace("\t409\t", "\t403\t")).is_err());
        assert!(bad(&format!("{row}\n{row}")).is_err());
    }
    #[test]
    fn a_shared_graph_keeps_only_known_areas_the_catalog_lacks_out() {
        // re798: Jugner Forest [S]'s and Batallia Downs [S]'s verified scenes,
        // linked both ways; a catalog without Batallia [S] drops that pair and
        // keeps the rest; an unknown scene stays and is refused as before.
        let scene = |area| {
            world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == area)
                .unwrap()
                .scene
        };
        let (jugner, batallia) = (scene(82), scene(84));
        let row = |a: u64, b: u64, plane: i32| {
            format!("{a:016x}\t{b:016x}\tX\t{plane}\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0\n")
        };
        let sandoria = super::SANDORIA_CITY;
        let text = format!(
            "FFXI_CONNECTIONS_V2\n{}{}{}{}",
            row(sandoria, jugner, 5),
            row(jugner, sandoria, -5),
            row(jugner, batallia, 50),
            row(batallia, jugner, -50)
        );
        let full = super::Graph::parse(text.as_bytes()).unwrap();
        let all = [sandoria, jugner, batallia];
        let same = full.clone().within_catalog(&all);
        assert_eq!(same.edges(), full.edges());
        same.validate_catalog(&all).unwrap();
        let older = [sandoria, jugner];
        assert!(full.validate_catalog(&older).is_err());
        let within = full.clone().within_catalog(&older);
        assert_eq!(within.edges().len(), 2);
        within.validate_catalog(&older).unwrap();
        assert!(within
            .inaccessible_from(sandoria, &older)
            .unwrap()
            .is_empty());
        let unknown = format!("{text}{}", row(jugner, 0x0123_4567_89ab_cdef, 70));
        let unknown = super::Graph::parse(unknown.as_bytes())
            .unwrap()
            .within_catalog(&older);
        assert_eq!(unknown.edges().len(), 3);
        assert!(unknown.validate_catalog(&older).is_err());
    }
    #[test]
    fn nation_passages_parse_as_a_two_way_zitah_boyahda_link() {
        // Gate N6: each row parses to its named scenes, and the pair is a
        // round trip (one row each way).
        for (name, source, destination, row) in super::NATION_PASSAGES {
            let g = super::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{row}\n").as_bytes())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(g.edges.len(), 1, "{name}");
            assert_eq!(
                (g.edges[0].source(), g.edges[0].destination()),
                (source, destination)
            );
        }
        let [a, b] = super::NATION_PASSAGES;
        assert_eq!((a.1, a.2), (b.2, b.1));
    }
    #[test]
    fn norg_passage_is_an_exact_two_way_kazham_stand_in() {
        use world_core::norg::{Passage, KAZHAM_SCENE, SCENE};
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{SANDORIA:016x}\t{KAZHAM_SCENE:016x}\tX\t5\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0\n{KAZHAM_SCENE:016x}\t{SANDORIA:016x}\tX\t-500\t-1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0\n",
            SANDORIA = super::SANDORIA_CITY
        );
        let rows = Passage::ALL.map(|p| p.row());
        let scenes = [super::SANDORIA_CITY, KAZHAM_SCENE, SCENE];
        let good =
            super::Graph::parse(format!("{base}{}\n{}\n", rows[0], rows[1]).as_bytes()).unwrap();
        good.validate_norg_passage(&scenes).unwrap();
        assert!(good
            .inaccessible_from(scenes[0], &scenes)
            .unwrap()
            .is_empty());
        for p in Passage::ALL {
            let exit = good
                .edges()
                .iter()
                .find(|e| {
                    e.source() == p.source_scene() && e.destination() == p.destination_scene()
                })
                .copied()
                .unwrap();
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(super::name(SCENE), Some("Norg"));
        // Either direction alone is not access.
        for row in &rows {
            let one = super::Graph::parse(format!("{base}{row}\n").as_bytes()).unwrap();
            assert!(one.validate_norg_passage(&scenes).is_err());
        }
        // A moved arrival is not the authored stand-in.
        let moved = rows[0].replacen("\t108\t", "\t109\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted =
            super::Graph::parse(format!("{base}{moved}\n{}\n", rows[1]).as_bytes()).unwrap();
        assert!(shifted.validate_norg_passage(&scenes).is_err());
        // Catalogs without Norg are unaffected.
        super::Graph::parse(base.as_bytes())
            .unwrap()
            .validate_norg_passage(&scenes[..2])
            .unwrap();
    }
    #[test]
    fn zilart_passages_are_exact_two_way_stand_ins() {
        use world_core::zilart_zones::{
            Passage, CELESTIAL_NEXUS, QUICKSAND_SCENE, RANCOR, RU_AUN_GARDENS, UGGALEPIH_SCENE,
            UPPER_DELKFUTT_SCENE, ZONES,
        };
        let city = super::SANDORIA_CITY;
        // A small catalog: the city reaches each pre-existing neighbour.
        let mut base = String::from("FFXI_CONNECTIONS_V2\n");
        for (i, n) in [UGGALEPIH_SCENE, QUICKSAND_SCENE, UPPER_DELKFUTT_SCENE]
            .into_iter()
            .enumerate()
        {
            let lateral = 10. * i as f32;
            base.push_str(&format!(
                "{city:016x}\t{n:016x}\tX\t5\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n{n:016x}\t{city:016x}\tX\t-500\t-1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0\n",
                lateral + 2.
            ));
        }
        let mut scenes = vec![city, UGGALEPIH_SCENE, QUICKSAND_SCENE, UPPER_DELKFUTT_SCENE];
        let neighbours_only = super::Graph::parse(base.as_bytes()).unwrap();
        neighbours_only.validate_zilart_passages(&scenes).unwrap();
        scenes.extend(ZONES.map(|z| z.scene));
        let rows = Passage::ALL.map(|p| p.row());
        let good = super::Graph::parse(format!("{base}{}\n", rows.join("\n")).as_bytes()).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for p in Passage::ALL {
            let exit = good
                .edges()
                .iter()
                .find(|e| {
                    e.source() == p.source_scene() && e.destination() == p.destination_scene()
                })
                .copied()
                .unwrap();
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        for z in ZONES {
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // Any one direction missing is not access.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_zilart_passages(&scenes).is_err(), "{skip}");
        }
        // A moved arrival is not the authored stand-in.
        let moved = rows[0].replacen("\t123\t", "\t124\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted =
            super::Graph::parse(format!("{base}{moved}\n{}\n", rows[1..].join("\n")).as_bytes())
                .unwrap();
        assert!(shifted.validate_zilart_passages(&scenes).is_err());
        // An extra exit touching a Zilart zone is refused.
        let extra = format!(
            "{:016x}\t{city:016x}\tX\t900\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0",
            RANCOR.scene
        );
        let g = super::Graph::parse(format!("{base}{}\n{extra}\n", rows.join("\n")).as_bytes())
            .unwrap();
        assert!(g.validate_zilart_passages(&scenes).is_err());
        // The chain is one-way reachable only through Ru'Aun: dropping the
        // Nexus pair leaves the rest valid when the Nexus is absent.
        let without_nexus = rows
            .iter()
            .zip(Passage::ALL)
            .filter(|(_, p)| {
                p.source_scene() != CELESTIAL_NEXUS.scene
                    && p.destination_scene() != CELESTIAL_NEXUS.scene
            })
            .map(|(r, _)| r.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let g = super::Graph::parse(format!("{base}{without_nexus}\n").as_bytes()).unwrap();
        let fewer = scenes
            .iter()
            .copied()
            .filter(|s| *s != CELESTIAL_NEXUS.scene)
            .collect::<Vec<_>>();
        g.validate_zilart_passages(&fewer).unwrap();
        assert!(fewer.contains(&RU_AUN_GARDENS.scene));
    }
    #[test]
    fn behemoth_passages_are_exact_two_way_stand_ins_from_qufim() {
        use world_core::zilart_zones::{
            ExtendedPassage, LaterPassage, Passage, BEHEMOTH, EXTENDED_ZONES, KONSCHTAT_SCENE,
            LA_THEINE_SCENE, QUFIM_SCENE, QUICKSAND_SCENE, TAHRONGI_SCENE, UGGALEPIH_SCENE,
            UPPER_DELKFUTT_SCENE, ZONES,
        };
        let city = super::SANDORIA_CITY;
        let neighbours = [
            UGGALEPIH_SCENE,
            QUICKSAND_SCENE,
            UPPER_DELKFUTT_SCENE,
            LA_THEINE_SCENE,
            KONSCHTAT_SCENE,
            TAHRONGI_SCENE,
            QUFIM_SCENE,
        ];
        let mut base = String::from("FFXI_CONNECTIONS_V2\n");
        for (i, n) in neighbours.into_iter().enumerate() {
            let lateral = 10. * i as f32;
            base.push_str(&format!(
                "{city:016x}\t{n:016x}\tX\t5\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n{n:016x}\t{city:016x}\tX\t-5000\t-1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n",
                lateral + 2.,
                lateral + 2.
            ));
        }
        let earlier = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(ExtendedPassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>()
            .join("\n");
        // The 95-area shape (no Behemoth) stays valid, and is refused with a
        // Behemoth row whose zone is absent from the catalog.
        let mut scenes = vec![city];
        scenes.extend(neighbours);
        scenes.extend(ZONES.map(|z| z.scene));
        scenes.extend(EXTENDED_ZONES.map(|z| z.scene));
        let r6 = super::Graph::parse(format!("{base}{earlier}\n").as_bytes()).unwrap();
        r6.validate_zilart_passages(&scenes).unwrap();
        let rows = LaterPassage::ALL.map(|p| p.row());
        let stray =
            super::Graph::parse(format!("{base}{earlier}\n{}\n", rows[0]).as_bytes()).unwrap();
        assert!(stray.validate_zilart_passages(&scenes).is_err());
        // The 96-area shape.
        scenes.push(BEHEMOTH.scene);
        let all = format!("{base}{earlier}\n{}\n", rows.join("\n"));
        let good = super::Graph::parse(all.as_bytes()).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for p in LaterPassage::ALL {
            let exit = good
                .edges()
                .iter()
                .find(|e| {
                    e.source() == p.source_scene() && e.destination() == p.destination_scene()
                })
                .copied()
                .unwrap();
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(super::name(BEHEMOTH.scene), Some(BEHEMOTH.name));
        // Without the Behemoth rows, or with one direction, it is refused.
        assert!(r6.validate_zilart_passages(&scenes).is_err());
        for row in &rows {
            let g = super::Graph::parse(format!("{base}{earlier}\n{row}\n").as_bytes()).unwrap();
            assert!(g.validate_zilart_passages(&scenes).is_err());
        }
        // A moved arrival is not the authored stand-in.
        let moved = rows[0].replacen("\t8\t", "\t9\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted =
            super::Graph::parse(format!("{base}{earlier}\n{moved}\n{}\n", rows[1]).as_bytes())
                .unwrap();
        assert!(shifted.validate_zilart_passages(&scenes).is_err());
        // An extra exit touching Behemoth's Dominion is refused.
        let extra = format!(
            "{:016x}\t{city:016x}\tX\t900\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0",
            BEHEMOTH.scene
        );
        let g = super::Graph::parse(format!("{all}{extra}\n").as_bytes()).unwrap();
        assert!(g.validate_zilart_passages(&scenes).is_err());
    }
    #[test]
    fn arena_passages_are_exact_two_way_links_to_their_entrances() {
        use world_core::zilart_zones::{
            ArenaPassage, ExtendedPassage, LaterPassage, Passage, ARENA_ZONES, BEHEMOTH,
            EXTENDED_ZONES, KONSCHTAT_SCENE, LA_THEINE_SCENE, QUFIM_SCENE, QUICKSAND_SCENE,
            TAHRONGI_SCENE, UGGALEPIH_SCENE, UPPER_DELKFUTT_SCENE, ZONES,
        };
        let city = super::SANDORIA_CITY;
        let neighbours = [
            UGGALEPIH_SCENE,
            QUICKSAND_SCENE,
            UPPER_DELKFUTT_SCENE,
            LA_THEINE_SCENE,
            KONSCHTAT_SCENE,
            TAHRONGI_SCENE,
            QUFIM_SCENE,
        ];
        let mut base = String::from("FFXI_CONNECTIONS_V2\n");
        for (i, n) in neighbours.into_iter().enumerate() {
            let lateral = 10. * i as f32;
            base.push_str(&format!(
                "{city:016x}\t{n:016x}\tX\t5\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n{n:016x}\t{city:016x}\tX\t-5000\t-1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n",
                lateral + 2.,
                lateral + 2.
            ));
        }
        let earlier = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(ExtendedPassage::ALL.map(|p| p.row()))
            .chain(LaterPassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>()
            .join("\n");
        let mut scenes = vec![city];
        scenes.extend(neighbours);
        scenes.extend(ZONES.map(|z| z.scene));
        scenes.extend(EXTENDED_ZONES.map(|z| z.scene));
        scenes.push(BEHEMOTH.scene);
        // The 96-area shape (r7, no arenas) stays valid, and is refused with
        // an arena row whose arena is absent.
        let r7 = super::Graph::parse(format!("{base}{earlier}\n").as_bytes()).unwrap();
        r7.validate_zilart_passages(&scenes).unwrap();
        let rows = ArenaPassage::ALL.map(|p| p.row());
        let stray =
            super::Graph::parse(format!("{base}{earlier}\n{}\n", rows[0]).as_bytes()).unwrap();
        assert!(stray.validate_zilart_passages(&scenes).is_err());
        // The 99-area shape.
        scenes.extend(ARENA_ZONES.map(|z| z.scene));
        let all = format!("{base}{earlier}\n{}\n", rows.join("\n"));
        let good = super::Graph::parse(all.as_bytes()).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for p in ArenaPassage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(
                (exit.source(), exit.destination()),
                (p.source_scene(), p.destination_scene())
            );
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
            // The r7 graph does not carry it, so no host takes it there.
            assert_eq!(r7.typed_edge(&p.row()), None);
        }
        for z in ARENA_ZONES {
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // Without the arena rows, or with any one direction missing, refused.
        assert!(r7.validate_zilart_passages(&scenes).is_err());
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g =
                super::Graph::parse(format!("{base}{earlier}\n{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_zilart_passages(&scenes).is_err());
        }
        // A build from before the Fulcrum's entrance moved to the teleporter
        // pad carries the Elevator's rows: they are read as the pad's.
        let fulcrum = [
            "8e6ea40c46459e62\td5898ee7f4098e13\tZ\t24\t1\t-309\t-305\t143\t145\t0\t-2.5\t30\t0\t3.1415927",
            "d5898ee7f4098e13\t8e6ea40c46459e62\tZ\t12\t-1\t-2\t2\t-1\t1\t-312\t144.027\t12\t-2.8797932\t0.2617994",
        ];
        let earlier_build = super::Graph::parse(
            format!(
                "{base}{earlier}\n{}\n{}\n",
                fulcrum.join("\n"),
                rows[2..].join("\n")
            )
            .as_bytes(),
        )
        .unwrap();
        earlier_build.validate_zilart_passages(&scenes).unwrap();
        for p in &rows[..2] {
            assert_eq!(earlier_build.typed_edge(p), good.typed_edge(p));
            assert!(earlier_build.typed_edge(p).is_some());
        }
        // A moved arrival is not the authored passage, nor its typed edge.
        let moved = rows[0].replacen("\t30\t", "\t31\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted = super::Graph::parse(
            format!("{base}{earlier}\n{moved}\n{}\n", rows[1..].join("\n")).as_bytes(),
        )
        .unwrap();
        assert!(shifted.validate_zilart_passages(&scenes).is_err());
        assert_eq!(shifted.typed_edge(&rows[0]), None);
        // re706: the client's Ru'Aun Gardens <-> La'Loff lines as typed
        // passages, one walking row per pair, both or neither; a second walk
        // into the arena beside them is refused.
        use world_core::zone_line_passages::Passage as Line;
        let line_row = |p: Line, lateral: f32| {
            format!(
                "{:016x}\t{:016x}\tX\t900\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0",
                p.source_scene(),
                p.destination_scene(),
                lateral + 2.
            )
        };
        let lines = [
            line_row(Line::RuAunToLaLoff, 900.),
            line_row(Line::LaLoffToRuAun, 950.),
        ];
        let with = |extra: &[&String]| {
            let extra = extra
                .iter()
                .map(|r| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            super::Graph::parse(format!("{all}{extra}\n").as_bytes()).unwrap()
        };
        with(&[&lines[0], &lines[1]])
            .validate_zilart_passages(&scenes)
            .unwrap();
        for one in &lines {
            assert!(with(&[one]).validate_zilart_passages(&scenes).is_err());
        }
        let twice = line_row(Line::RuAunToLaLoff, 980.);
        assert!(with(&[&lines[0], &lines[1], &twice])
            .validate_zilart_passages(&scenes)
            .is_err());
    }
    #[test]
    fn the_campaign_extent_is_the_journal_world_bound_not_128_areas() {
        let z = world_core::aht_urhgan_zones::AL_ZAHBI;
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: z.scene,
                area_ordinal: z.area,
                entity_slot: z.entity_slot(),
                entity_source: z.entity_source,
                area_source: 1,
            },
            vec![],
            z.spawn,
        )
        .unwrap();
        let graph = || super::Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let bound = "Population catalog exceeds the bounded campaign extent";
        let over = vec![area.clone(); crate::journal::MAX_WORLDS + 1];
        assert!(graph()
            .with_kazham_services(&over)
            .is_err_and(|e| e == bound));
        // 129 areas pass the bound (and fail later, on content).
        let staged = vec![area; 129];
        assert!(graph()
            .with_kazham_services(&staged)
            .is_err_and(|e| e != bound));
        assert!(graph().with_kazham_services(&[]).is_err_and(|e| e == bound));
    }
    #[test]
    fn aht_urhgan_chapter_two_adds_exact_routes_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        use world_core::toau_chapter_two::{blocker, Kind, Route, ZONES};
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r3 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .chain(ChapterOnePassage::ALL.map(|p| p.row()))
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let new = Route::ALL.map(|p| p.row()).to_vec();
        let r3_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
        ];
        let mut scenes = r3_scenes.clone();
        scenes.extend(ZONES.map(|z| z.scene));
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r3 shape is unchanged.
        let earlier = graph(&r3.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r3_scenes).unwrap();
        // The r4 shape: every r3 row and every 28D row.
        let all = r3.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        for z in ZONES {
            assert!(good.inaccessible_from(z.scene, &scenes).unwrap().is_empty());
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // Missing zones or rows are refused.
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for skip in r3.len()..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(
                graph(&partial)
                    .validate_aht_urhgan_passages(&scenes)
                    .is_err(),
                "{skip}"
            );
        }
        let mut lone = r3_scenes.clone();
        lone.push(ZONES[0].scene);
        assert!(good.validate_aht_urhgan_passages(&lone).is_err());
        let headless = scenes
            .iter()
            .copied()
            .filter(|s| *s != WAJAOM_WOODLANDS.scene && *s != BHAFLAU_THICKETS.scene)
            .collect::<Vec<_>>();
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // 28D2: the r4 shape keeps both stair-foot Nashmau <-> Caedarva rows
        // (exactly the bytes `toau-working-r4` carries); r5 has both west
        // bridge rows. A mix of the two is refused.
        let n2c = Route::NashmauToCaedarva.stair_foot_row().unwrap();
        let c2n = Route::CaedarvaToNashmau.stair_foot_row().unwrap();
        assert_eq!(n2c, "248dd14c7dac4035\t352c926bcb7852d9\tX\t-9.5\t-1\t17\t21\t-1.5\t1.5\t-36\t7.5\t-460\t1.5707964\t1.5707964");
        assert_eq!(c2n, "352c926bcb7852d9\t248dd14c7dac4035\tX\t-47\t-1\t-476\t-444\t5.7\t8.7\t-5\t0\t19\t1.5707964\t1.5707964");
        assert!(Route::ALL.iter().all(|r| r.stair_foot_row().is_some()
            == matches!(r, Route::NashmauToCaedarva | Route::CaedarvaToNashmau)));
        let shaped = |legacy: [bool; 2]| {
            let rows = all
                .iter()
                .map(|row| {
                    if **row == Route::NashmauToCaedarva.row() && legacy[0] {
                        n2c.clone()
                    } else if **row == Route::CaedarvaToNashmau.row() && legacy[1] {
                        c2n.clone()
                    } else {
                        (*row).clone()
                    }
                })
                .collect::<Vec<_>>();
            graph(&rows.iter().collect::<Vec<_>>())
        };
        shaped([true, true])
            .validate_aht_urhgan_passages(&scenes)
            .unwrap();
        assert!(shaped([true, false])
            .validate_aht_urhgan_passages(&scenes)
            .is_err());
        assert!(shaped([false, true])
            .validate_aht_urhgan_passages(&scenes)
            .is_err());
        // Arrivals are the authored ones; only host-only rows are blocked.
        for r in Route::ALL {
            let edge = good.typed_edge(&r.row()).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (r.exit().arrival, r.exit().heading));
            assert_eq!(
                blocker(r.source_scene(), r.destination_scene()).is_some(),
                r.kind() != Kind::Walk,
                "{r:?}"
            );
        }
    }
    #[test]
    fn aht_urhgan_chapter_five_adds_exact_jade_periqia_and_talacca_rows_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        use world_core::toau_chapter_five::{
            self as ch5, Route as Fifth, JADE_SEPULCHER, PERIQIA, TALACCA_COVE,
        };
        use world_core::toau_chapter_four::{
            Route as Fourth, MOUNT_ZHAYOLM, NAVUKGO_EXECUTION_CHAMBER,
        };
        use world_core::toau_chapter_three::{Route as Third, ARRAPAGO_REEF};
        use world_core::toau_chapter_two::{Route, ZONES};
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r7 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .chain(ChapterOnePassage::ALL.map(|p| p.row()))
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .chain(Route::ALL.map(|p| p.row()))
            .chain(Third::ALL.map(|p| p.row()))
            .chain(Fourth::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let new = Fifth::ALL.map(|p| p.row()).to_vec();
        // The exact 28G rows (`toau-working-r8`).
        assert_eq!(
            new,
            [
                "17a8b2d4ceb21b62\tfd568a1867bbb1d3\tZ\t-894\t-1\t-186\t-174\t-7.6\t-4.6\t-20\t-8.264357\t46\t3.1415927\t3.1415927",
                "fd568a1867bbb1d3\t17a8b2d4ceb21b62\tZ\t79\t1\t-24\t-16\t-1.6\t1.4\t-180\t-3.375\t-872\t0\t0",
                "6e7b7a05ade7156d\tf096c0eb39cff404\tZ\t36\t1\t94\t106\t5.7\t8.7\t-20\t7.149825\t-62\t3.1415927\t3.1415927",
                "f096c0eb39cff404\t6e7b7a05ade7156d\tZ\t-50\t1\t-24\t-10\t6.9\t9.9\t100\t7.615867\t0\t3.1415927\t3.1415927",
                "352c926bcb7852d9\ta5638ed9d1edc5b8\tZ\t-393.5\t1\t56\t64\t6.4\t9.4\t16\t16.032022\t102\t2.0943952\t-1.0471976",
                "a5638ed9d1edc5b8\t352c926bcb7852d9\tX\t6.5\t-1\t100\t108\t13.9\t16.9\t60\t7.5\t-403\t3.1415927\t0",
            ]
        );
        let mut r7_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
            ARRAPAGO_REEF.scene,
            MOUNT_ZHAYOLM.scene,
            NAVUKGO_EXECUTION_CHAMBER.scene,
        ];
        r7_scenes.extend(ZONES.map(|z| z.scene));
        let mut scenes = r7_scenes.clone();
        scenes.extend(ch5::ZONES.map(|z| z.scene));
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r7 shape is unchanged; the r8 shape adds exactly the new rows.
        let earlier = graph(&r7.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r7_scenes).unwrap();
        let all = r7.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        for z in [JADE_SEPULCHER, PERIQIA, TALACCA_COVE] {
            assert!(good.inaccessible_from(z.scene, &scenes).unwrap().is_empty());
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // The r8 rows without the zones, the zones without their rows, a
        // part of the zones, a missing row, or the zones without Mount
        // Zhayolm and Navukgo are refused.
        assert!(good.validate_aht_urhgan_passages(&r7_scenes).is_err());
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for z in ch5::ZONES {
            let mut lone = r7_scenes.clone();
            lone.push(z.scene);
            assert!(good.validate_aht_urhgan_passages(&lone).is_err());
        }
        for skip in r7.len()..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_aht_urhgan_passages(&scenes)
                .is_err());
        }
        let headless = scenes
            .iter()
            .copied()
            .filter(|s| *s != MOUNT_ZHAYOLM.scene && *s != NAVUKGO_EXECUTION_CHAMBER.scene)
            .collect::<Vec<_>>();
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // Every row has its authored arrival; the walking rows walk, the
        // Periqia stand-in is refused on foot.
        for r in Fifth::ALL {
            let edge = good.typed_edge(&r.row()).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (r.exit().arrival, r.exit().heading));
            assert_eq!(
                ch5::blocker(r.source_scene(), r.destination_scene()).is_some(),
                r.kind() == ch5::Kind::Assault
            );
            assert!(
                world_core::toau_chapter_two::blocker(r.source_scene(), r.destination_scene())
                    .is_none()
            );
        }
        // re706: the client's Caedarva Mire <-> Talacca Cove lines as typed
        // passages, one walking row per pair, both or neither.
        use world_core::zone_line_passages::Passage as Line;
        let lines = [Line::CaedarvaToTalacca, Line::TalaccaToCaedarva].map(|p| {
            format!(
                "{:016x}\t{:016x}\tX\t900\t1\t900\t902\t-1\t1\t0\t0\t0\t0\t0",
                p.source_scene(),
                p.destination_scene()
            )
        });
        let both = all.iter().copied().chain(&lines).collect::<Vec<_>>();
        graph(&both).validate_aht_urhgan_passages(&scenes).unwrap();
        for one in &lines {
            let partial = all.iter().copied().chain([one]).collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_aht_urhgan_passages(&scenes)
                .is_err());
        }
    }
    #[test]
    fn aht_urhgan_chapter_six_adds_exact_nyzul_rows_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        use world_core::toau_chapter_five::Route as Fifth;
        use world_core::toau_chapter_four::{
            Route as Fourth, MOUNT_ZHAYOLM, NAVUKGO_EXECUTION_CHAMBER,
        };
        use world_core::toau_chapter_six::{self as ch6, Route as Sixth, NYZUL_ISLE};
        use world_core::toau_chapter_three::{Route as Third, ARRAPAGO_REEF};
        use world_core::toau_chapter_two::{Route, ZONES};
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r8 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .chain(ChapterOnePassage::ALL.map(|p| p.row()))
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .chain(Route::ALL.map(|p| p.row()))
            .chain(Third::ALL.map(|p| p.row()))
            .chain(Fourth::ALL.map(|p| p.row()))
            .chain(Fifth::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let new = Sixth::ALL.map(|p| p.row()).to_vec();
        // The exact 28H rows (`toau-working-r9`).
        assert_eq!(
            new,
            [
                "ad2a15e7c7923a53\tcc22496701972372\tX\t146\t-1\t-2\t2\t-1.1\t1.9\t-373\t0\t420\t-1.5707964\t1.5707964",
                "cc22496701972372\tad2a15e7c7923a53\tX\t-364\t1\t416\t424\t-1.5\t1.5\t155\t0\t0\t1.5707964\t-1.5707964",
            ]
        );
        let mut r8_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
            ARRAPAGO_REEF.scene,
            MOUNT_ZHAYOLM.scene,
            NAVUKGO_EXECUTION_CHAMBER.scene,
        ];
        r8_scenes.extend(ZONES.map(|z| z.scene));
        r8_scenes.extend(world_core::toau_chapter_five::ZONES.map(|z| z.scene));
        let mut scenes = r8_scenes.clone();
        scenes.push(NYZUL_ISLE.scene);
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r8 shape is unchanged; the r9 shape adds exactly the new rows.
        let earlier = graph(&r8.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r8_scenes).unwrap();
        let all = r8.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(NYZUL_ISLE.scene, &scenes)
            .unwrap()
            .is_empty());
        assert_eq!(super::name(NYZUL_ISLE.scene), Some(NYZUL_ISLE.name));
        // The r9 rows without the zone, the zone without its rows, a missing
        // row, or the zone without the 28G zones are refused.
        assert!(good.validate_aht_urhgan_passages(&r8_scenes).is_err());
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for skip in r8.len()..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_aht_urhgan_passages(&scenes)
                .is_err());
        }
        let headless = scenes
            .iter()
            .copied()
            .filter(|s| {
                !world_core::toau_chapter_five::ZONES
                    .iter()
                    .any(|z| z.scene == *s)
            })
            .collect::<Vec<_>>();
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // Every row has its authored arrival and is refused on foot.
        for r in Sixth::ALL {
            let edge = good.typed_edge(&r.row()).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (r.exit().arrival, r.exit().heading));
            assert!(ch6::blocker(r.source_scene(), r.destination_scene()).is_some());
            assert!(world_core::toau_chapter_five::blocker(
                r.source_scene(),
                r.destination_scene()
            )
            .is_none());
        }
    }
    #[test]
    fn aht_urhgan_chapter_four_adds_exact_zhayolm_and_navukgo_walks_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        use world_core::toau_chapter_four::{
            Route as Fourth, MOUNT_ZHAYOLM, NAVUKGO_EXECUTION_CHAMBER,
        };
        use world_core::toau_chapter_three::{Route as Third, ARRAPAGO_REEF};
        use world_core::toau_chapter_two::{Route, ZONES};
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r6 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .chain(ChapterOnePassage::ALL.map(|p| p.row()))
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .chain(Route::ALL.map(|p| p.row()))
            .chain(Third::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let new = Fourth::ALL.map(|p| p.row()).to_vec();
        // The exact 28F rows (`toau-working-r7`).
        assert_eq!(
            new,
            [
                "ad2a15e7c7923a53\t569e302b847a0476\tX\t86\t-1\t14\t26\t2.5\t5.5\t320\t13.9\t-354\t0\t0",
                "569e302b847a0476\tad2a15e7c7923a53\tZ\t-376\t-1\t310\t334\t12.75\t15.75\t110\t0\t20\t1.5707964\t1.5707964",
                "569e302b847a0476\ta49b45d118502e9e\tZ\t322\t-1\t-105\t-95\t6.5\t9.5\t-214\t-11.95602\t26\t3.1415927\t3.1415927",
                "a49b45d118502e9e\t569e302b847a0476\tZ\t38\t1\t-226\t-216\t-17.5\t-14.5\t-86\t8.300265\t338\t1.5707964\t1.5707964",
            ]
        );
        let mut r6_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
            ARRAPAGO_REEF.scene,
        ];
        r6_scenes.extend(ZONES.map(|z| z.scene));
        let mut scenes = r6_scenes.clone();
        scenes.push(MOUNT_ZHAYOLM.scene);
        scenes.push(NAVUKGO_EXECUTION_CHAMBER.scene);
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r6 shape is unchanged; the r7 shape adds exactly the new rows.
        let earlier = graph(&r6.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r6_scenes).unwrap();
        let all = r6.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        for z in [MOUNT_ZHAYOLM, NAVUKGO_EXECUTION_CHAMBER] {
            assert!(good.inaccessible_from(z.scene, &scenes).unwrap().is_empty());
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // The r7 rows without the zones, the zones without their rows, one
        // zone alone, a missing row, or the zones without Arrapago are
        // refused.
        assert!(good.validate_aht_urhgan_passages(&r6_scenes).is_err());
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        let mut lone = r6_scenes.clone();
        lone.push(MOUNT_ZHAYOLM.scene);
        assert!(good.validate_aht_urhgan_passages(&lone).is_err());
        for skip in r6.len()..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_aht_urhgan_passages(&scenes)
                .is_err());
        }
        let headless = scenes
            .iter()
            .copied()
            .filter(|s| *s != ARRAPAGO_REEF.scene)
            .collect::<Vec<_>>();
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // Every row walks; its arrival is the authored one.
        for r in Fourth::ALL {
            let edge = good.typed_edge(&r.row()).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (r.exit().arrival, r.exit().heading));
            assert!(
                world_core::toau_chapter_two::blocker(r.source_scene(), r.destination_scene())
                    .is_none()
            );
        }
    }
    #[test]
    fn aht_urhgan_chapter_three_adds_exact_arrapago_walks_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        use world_core::toau_chapter_three::{Route as Third, ARRAPAGO_REEF};
        use world_core::toau_chapter_two::{Route, ZONES};
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r5 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .chain(ChapterOnePassage::ALL.map(|p| p.row()))
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .chain(Route::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let new = Third::ALL.map(|p| p.row()).to_vec();
        // The exact 28E rows (`toau-working-r6`).
        assert_eq!(
            new,
            [
                "352c926bcb7852d9\t6e7b7a05ade7156d\tX\t110\t1\t-412\t-396\t6.25\t9.25\t24\t17.459513\t-40\t3.1415927\t3.1415927",
                "6e7b7a05ade7156d\t352c926bcb7852d9\tX\t80\t1\t-26\t-14\t14.1\t17.1\t96\t7.500002\t-404\t-1.5707964\t-1.5707964",
            ]
        );
        let mut r5_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
        ];
        r5_scenes.extend(ZONES.map(|z| z.scene));
        let mut scenes = r5_scenes.clone();
        scenes.push(ARRAPAGO_REEF.scene);
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r5 shape is unchanged; the r6 shape adds exactly the new rows.
        let earlier = graph(&r5.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r5_scenes).unwrap();
        let all = r5.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(ARRAPAGO_REEF.scene, &scenes)
            .unwrap()
            .is_empty());
        assert_eq!(super::name(ARRAPAGO_REEF.scene), Some("Arrapago Reef"));
        // The r6 rows without Arrapago, Arrapago without its rows, a missing
        // row, or Arrapago without the 28D zones are refused.
        assert!(good.validate_aht_urhgan_passages(&r5_scenes).is_err());
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for skip in r5.len()..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_aht_urhgan_passages(&scenes)
                .is_err());
        }
        let headless = scenes
            .iter()
            .copied()
            .filter(|s| !ZONES.iter().any(|z| z.scene == *s))
            .collect::<Vec<_>>();
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // Both rows walk; their arrivals are the authored ones.
        for r in Third::ALL {
            let edge = good.typed_edge(&r.row()).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (r.exit().arrival, r.exit().heading));
            assert!(
                world_core::toau_chapter_two::blocker(r.source_scene(), r.destination_scene())
                    .is_none()
            );
        }
    }
    #[test]
    fn aht_urhgan_chapter_one_adds_exact_walks_and_runic_portals_or_nothing() {
        use world_core::aht_urhgan_zones::{
            ChapterOnePassage, Ferry, Passage, RunicPortal, AHT_URHGAN_WHITEGATE, AL_ZAHBI,
            BHAFLAU_THICKETS, MHAURA_SCENE, WAJAOM_WOODLANDS,
        };
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let r2 = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .collect::<Vec<_>>();
        let new = ChapterOnePassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(RunicPortal::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let r2_scenes = vec![
            city,
            MHAURA_SCENE,
            AHT_URHGAN_WHITEGATE.scene,
            AL_ZAHBI.scene,
        ];
        let mut scenes = r2_scenes.clone();
        scenes.extend([WAJAOM_WOODLANDS.scene, BHAFLAU_THICKETS.scene]);
        let graph = |rows: &[&String]| {
            super::Graph::parse(
                format!(
                    "{base}{}\n",
                    rows.iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        // The r2 shape is unchanged: its rows alone, without the new zones.
        let earlier = graph(&r2.iter().collect::<Vec<_>>());
        earlier.validate_aht_urhgan_passages(&r2_scenes).unwrap();
        // The r3 shape: every r2 row and every new row.
        let all = r2.iter().chain(&new).collect::<Vec<_>>();
        let good = graph(&all);
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        for scene in [WAJAOM_WOODLANDS.scene, BHAFLAU_THICKETS.scene] {
            assert!(good.inaccessible_from(scene, &scenes).unwrap().is_empty());
        }
        assert_eq!(
            super::name(WAJAOM_WOODLANDS.scene),
            Some("Wajaom Woodlands")
        );
        assert_eq!(
            super::name(BHAFLAU_THICKETS.scene),
            Some("Bhaflau Thickets")
        );
        // The new zones without their rows, or any one row missing, refused.
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for skip in 0..all.len() {
            let partial = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| *r)
                .collect::<Vec<_>>();
            assert!(
                graph(&partial)
                    .validate_aht_urhgan_passages(&scenes)
                    .is_err(),
                "{skip}"
            );
        }
        // One field zone without the other, or both without Whitegate.
        let mut lone = r2_scenes.clone();
        lone.push(WAJAOM_WOODLANDS.scene);
        assert!(good.validate_aht_urhgan_passages(&lone).is_err());
        let headless = [
            city,
            MHAURA_SCENE,
            WAJAOM_WOODLANDS.scene,
            BHAFLAU_THICKETS.scene,
        ];
        assert!(good.validate_aht_urhgan_passages(&headless).is_err());
        // Every arrival is the authored one.
        for (row, exit) in ChapterOnePassage::ALL
            .map(|p| (p.row(), p.exit()))
            .into_iter()
            .chain(RunicPortal::ALL.map(|p| (p.row(), p.exit())))
        {
            let edge = good.typed_edge(&row).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (exit.arrival, exit.heading));
        }
    }
    #[test]
    fn aht_urhgan_passages_are_an_exact_walk_and_a_two_way_ferry_from_mhaura() {
        use world_core::aht_urhgan_zones::{
            Ferry, Passage, AHT_URHGAN_WHITEGATE, AL_ZAHBI, MHAURA_SCENE,
        };
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{MHAURA_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{MHAURA_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let mut scenes = vec![city, MHAURA_SCENE];
        // Without the zones (every earlier catalog) the base is unaffected.
        let earlier = super::Graph::parse(base.as_bytes()).unwrap();
        earlier.validate_aht_urhgan_passages(&scenes).unwrap();
        earlier.validate_promathia_passages(&scenes).unwrap();
        let rows = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(Ferry::ALL.map(|f| f.row()))
            .collect::<Vec<_>>();
        // A ferry row whose zone is absent fails the general catalog check.
        let stray =
            super::Graph::parse(format!("{base}{}\n", Ferry::ALL[0].row()).as_bytes()).unwrap();
        assert!(stray.validate_catalog(&scenes).is_err());
        scenes.extend([AHT_URHGAN_WHITEGATE.scene, AL_ZAHBI.scene]);
        let all = format!("{base}{}\n", rows.join("\n"));
        let good = super::Graph::parse(all.as_bytes()).unwrap();
        good.validate_aht_urhgan_passages(&scenes).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for (row, exit) in Passage::ALL
            .map(|p| (p.row(), p.exit()))
            .into_iter()
            .chain(Ferry::ALL.map(|f| (f.row(), f.exit())))
        {
            let edge = good.typed_edge(&row).unwrap();
            let (arrival, heading, _) = edge.arrival_hint();
            assert_eq!((arrival, heading), (exit.arrival, exit.heading));
        }
        assert_eq!(
            super::name(AHT_URHGAN_WHITEGATE.scene),
            Some("Aht Urhgan Whitegate")
        );
        assert_eq!(super::name(AL_ZAHBI.scene), Some("Al Zahbi"));
        // Without the rows, or with any one direction missing, refused.
        assert!(earlier.validate_aht_urhgan_passages(&scenes).is_err());
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_aht_urhgan_passages(&scenes).is_err(), "{skip}");
        }
        // One zone without the other, or both without Mhaura, refused.
        let lone = [city, MHAURA_SCENE, AHT_URHGAN_WHITEGATE.scene];
        assert!(good.validate_aht_urhgan_passages(&lone).is_err());
        let no_mhaura = [city, AHT_URHGAN_WHITEGATE.scene, AL_ZAHBI.scene];
        assert!(good.validate_aht_urhgan_passages(&no_mhaura).is_err());
        // A moved arrival is not the authored passage.
        let moved = rows[0].replacen("\t-128\t", "\t-127\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted =
            super::Graph::parse(format!("{base}{moved}\n{}\n", rows[1..].join("\n")).as_bytes())
                .unwrap();
        assert!(shifted.validate_aht_urhgan_passages(&scenes).is_err());
        // An extra exit touching Al Zahbi is refused.
        let extra = format!(
            "{:016x}\t{city:016x}\tX\t900\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0",
            AL_ZAHBI.scene
        );
        let g = super::Graph::parse(format!("{all}{extra}\n").as_bytes()).unwrap();
        assert!(g.validate_aht_urhgan_passages(&scenes).is_err());
    }
    #[test]
    fn promathia_passages_are_exact_two_way_links_through_lufaise() {
        use world_core::promathia_zones::{
            Passage, LUFAISE_MEADOWS, TAVNAZIAN_SAFEHOLD, VALKURM_SCENE,
        };
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{VALKURM_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{VALKURM_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n"
        );
        let mut scenes = vec![city, VALKURM_SCENE];
        // Without the zones the base graph is unaffected; a passage row whose
        // zone is absent fails the general catalog check.
        let earlier = super::Graph::parse(base.as_bytes()).unwrap();
        earlier.validate_promathia_passages(&scenes).unwrap();
        let rows = Passage::ALL.map(|p| p.row());
        let stray = super::Graph::parse(format!("{base}{}\n", rows[0]).as_bytes()).unwrap();
        assert!(stray.validate_catalog(&scenes).is_err());
        // The full shape: both zones, all four directions.
        scenes.extend([TAVNAZIAN_SAFEHOLD.scene, LUFAISE_MEADOWS.scene]);
        let all = format!("{base}{}\n", rows.join("\n"));
        let good = super::Graph::parse(all.as_bytes()).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        // The Zilart validator ignores these rows (no Zilart zone present).
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for p in Passage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(
            super::name(TAVNAZIAN_SAFEHOLD.scene),
            Some("Tavnazian Safehold")
        );
        assert_eq!(super::name(LUFAISE_MEADOWS.scene), Some("Lufaise Meadows"));
        // Without the rows, or with any one direction missing, refused.
        assert!(earlier.validate_promathia_passages(&scenes).is_err());
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_promathia_passages(&scenes).is_err(), "{skip}");
        }
        // Lufaise alone (no Safehold) needs exactly its Valkurm pair.
        let lufaise_only = [city, VALKURM_SCENE, LUFAISE_MEADOWS.scene];
        let pair = format!("{base}{}\n{}\n", rows[0], rows[1]);
        super::Graph::parse(pair.as_bytes())
            .unwrap()
            .validate_promathia_passages(&lufaise_only)
            .unwrap();
        // The Safehold without Lufaise has no access at all.
        let safehold_only = [city, VALKURM_SCENE, TAVNAZIAN_SAFEHOLD.scene];
        assert!(earlier.validate_promathia_passages(&safehold_only).is_err());
        // A moved arrival is not the authored passage.
        let moved = rows[0].replacen("\t-60\t", "\t-61\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted =
            super::Graph::parse(format!("{base}{moved}\n{}\n", rows[1..].join("\n")).as_bytes())
                .unwrap();
        assert!(shifted.validate_promathia_passages(&scenes).is_err());
        // An extra exit touching the Safehold is refused.
        let extra = format!(
            "{:016x}\t{city:016x}\tX\t900\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0",
            TAVNAZIAN_SAFEHOLD.scene
        );
        let g = super::Graph::parse(format!("{all}{extra}\n").as_bytes()).unwrap();
        assert!(g.validate_promathia_passages(&scenes).is_err());
    }
    #[test]
    fn spire_passages_are_exact_links_to_their_promyvion_and_on_to_lufaise() {
        use world_core::promathia_zones::{
            ArenaPassage, Passage, LUFAISE_MEADOWS, PROMYVIONS, SPIRE_OF_HOLLA, VALKURM_SCENE,
        };
        let city = super::SANDORIA_CITY;
        let holla = PROMYVIONS[0].scene;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{VALKURM_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{VALKURM_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{city:016x}\t{holla:016x}\tX\t6\t1\t10\t12\t-1\t1\t0\t0\t0\t0\t0\n{holla:016x}\t{city:016x}\tX\t-5000\t-1\t10\t12\t-1\t1\t0\t0\t0\t0\t0\n{}\n{}\n",
            Passage::ValkurmToLufaise.row(),
            Passage::LufaiseToValkurm.row()
        );
        let scenes = [
            city,
            VALKURM_SCENE,
            LUFAISE_MEADOWS.scene,
            holla,
            SPIRE_OF_HOLLA.scene,
        ];
        let rows = [
            ArenaPassage::HollaToSpire,
            ArenaPassage::SpireToHolla,
            ArenaPassage::HollaSpireToLufaise,
        ]
        .map(|p| p.row());
        let good = super::Graph::parse(format!("{base}{}\n", rows.join("\n")).as_bytes()).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        assert_eq!(super::name(SPIRE_OF_HOLLA.scene), Some("Spire of Holla"));
        // Without the Spire the r2 shape (Lufaise's Valkurm pair) still holds.
        super::Graph::parse(base.as_bytes())
            .unwrap()
            .validate_promathia_passages(&scenes[..4])
            .unwrap();
        // Any one Spire row missing, moved or doubled is refused.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_promathia_passages(&scenes).is_err(), "{skip}");
        }
        let moved = rows[2].replacen("\t-3\t", "\t-4\t", 1);
        assert_ne!(moved, rows[2]);
        let g =
            super::Graph::parse(format!("{base}{}\n{}\n{moved}\n", rows[0], rows[1]).as_bytes())
                .unwrap();
        assert!(g.validate_promathia_passages(&scenes).is_err());
        for p in [
            ArenaPassage::HollaToSpire,
            ArenaPassage::SpireToHolla,
            ArenaPassage::HollaSpireToLufaise,
        ] {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
        }
    }
    #[test]
    fn bibiki_passages_are_exact_links_from_buburimu() {
        use world_core::promathia_zones::{BibikiPassage, BIBIKI_BAY, BUBURIMU_SCENE};
        let graph = |rows: &[String]| {
            super::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", rows.join("\n")).as_bytes())
                .unwrap()
        };
        let scenes = [BIBIKI_BAY.scene, BUBURIMU_SCENE];
        let rows = BibikiPassage::ALL.map(|p| p.row()).to_vec();
        let good = graph(&rows);
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(BUBURIMU_SCENE, &scenes)
            .unwrap()
            .is_empty());
        // Either row missing, or moved, is refused; without Buburimu Bibiki
        // has no way in.
        for skip in 0..rows.len() {
            assert!(graph(&[rows[1 - skip].clone()])
                .validate_promathia_passages(&scenes)
                .is_err());
        }
        let mut shifted = rows.clone();
        let plane = format!("\t{}\t", BibikiPassage::ALL[1].exit().plane);
        shifted[1] = shifted[1].replacen(&plane, "\t9999\t", 1);
        assert_ne!(shifted[1], rows[1]);
        assert!(graph(&shifted)
            .validate_promathia_passages(&scenes)
            .is_err());
        assert!(good.validate_promathia_passages(&scenes[..1]).is_err());
        // A catalog without Bibiki Bay is unaffected by it.
        assert!(graph(&[]).validate_promathia_passages(&scenes[1..]).is_ok());
        for p in BibikiPassage::ALL {
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let one = graph(&[p.row()]);
            let exit = one.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
    }
    #[test]
    fn chapter_eight_passages_are_exact_links_from_the_den_through_the_palace() {
        use world_core::promathia_zones::{ChapterEightPassage, CHAPTER_EIGHT_ZONES, SEALIONS_DEN};
        let graph = |rows: &[String]| {
            super::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", rows.join("\n")).as_bytes())
                .unwrap()
        };
        // Sealion's Den also keeps its 27F way back to the Safehold; this
        // check carries only the chapter 8 zones and the Den.
        let mut scenes = CHAPTER_EIGHT_ZONES.map(|z| z.scene).to_vec();
        scenes.push(SEALIONS_DEN.scene);
        let rows = ChapterEightPassage::ALL.map(|p| p.row()).to_vec();
        let good = graph(&rows);
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(SEALIONS_DEN.scene, &scenes)
            .unwrap()
            .is_empty());
        // Any one row missing, or one moved, is refused.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.clone())
                .collect::<Vec<_>>();
            assert!(graph(&partial)
                .validate_promathia_passages(&scenes)
                .is_err());
        }
        let mut shifted = rows.clone();
        let plane = format!("\t{}\t", ChapterEightPassage::ALL[0].exit().plane);
        shifted[0] = shifted[0].replacen(&plane, "\t9999\t", 1);
        assert_ne!(shifted[0], rows[0]);
        assert!(graph(&shifted)
            .validate_promathia_passages(&scenes)
            .is_err());
        // Without the Den, Al'Taieu has no way in.
        assert!(good.validate_promathia_passages(&scenes[..3]).is_err());
        for p in ChapterEightPassage::ALL {
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let one = graph(&[p.row()]);
            let exit = one.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
    }
    #[test]
    fn ulmia_passages_are_exact_links_through_xarcabard_and_attohwa() {
        use world_core::promathia_zones::{
            UlmiaPassage, ATTOHWA_CHASM, BEARCLAW_PINNACLE, BONEYARD_GULLY, ULEGUERAND_RANGE,
            XARCABARD_SCENE,
        };
        let graph = |rows: &[String]| {
            super::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", rows.join("\n")).as_bytes())
                .unwrap()
        };
        // The two halves of the path, each with its own way in.
        for scenes in [
            vec![
                XARCABARD_SCENE,
                ULEGUERAND_RANGE.scene,
                BEARCLAW_PINNACLE.scene,
            ],
            vec![ATTOHWA_CHASM.scene, BONEYARD_GULLY.scene],
        ] {
            let rows = UlmiaPassage::ALL
                .into_iter()
                .filter(|p| {
                    scenes.contains(&p.source_scene()) && scenes.contains(&p.destination_scene())
                })
                .map(|p| p.row())
                .collect::<Vec<_>>();
            assert!(rows.len() == 4 || rows.len() == 2);
            let good = graph(&rows);
            good.validate_promathia_passages(&scenes).unwrap();
            assert!(good
                .inaccessible_from(scenes[0], &scenes)
                .unwrap()
                .is_empty());
            // Any one row missing, or one moved, is refused.
            for skip in 0..rows.len() {
                let partial = rows
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != skip)
                    .map(|(_, r)| r.clone())
                    .collect::<Vec<_>>();
                assert!(graph(&partial)
                    .validate_promathia_passages(&scenes)
                    .is_err());
            }
            let mut shifted = rows.clone();
            let plane = format!(
                "\t{}\t",
                UlmiaPassage::ALL
                    .into_iter()
                    .find(|p| p.row() == rows[0])
                    .unwrap()
                    .exit()
                    .plane
            );
            shifted[0] = shifted[0].replacen(&plane, "\t9999\t", 1);
            assert_ne!(shifted[0], rows[0]);
            assert!(graph(&shifted)
                .validate_promathia_passages(&scenes)
                .is_err());
            // Without its way in, the path is unreachable.
            assert!(good.validate_promathia_passages(&scenes[1..]).is_err());
        }
        for p in UlmiaPassage::ALL {
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let good = graph(&[p.row()]);
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
    }
    #[test]
    fn louverance_passages_are_exact_links_through_konschtat() {
        use world_core::promathia_zones::{
            MovalpolosPassage, ShaftPassage, KONSCHTAT_SCENE, LOUVERANCE_ZONES, MINE_SHAFT,
            OLDTON_MOVALPOLOS,
        };
        let r7 = vec![KONSCHTAT_SCENE];
        let mut scenes = r7.clone();
        scenes.extend(LOUVERANCE_ZONES.map(|z| z.scene));
        let rows = MovalpolosPassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(ShaftPassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let graph = |extra: &[String]| {
            super::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", extra.join("\n")).as_bytes())
                .unwrap()
        };
        let good = graph(&rows);
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(KONSCHTAT_SCENE, &scenes)
            .unwrap()
            .is_empty());
        // Without the Louverance zones (the r7 shape) none of the rows is
        // expected; a catalog without Konschtat leaves Movalpolos unreachable.
        graph(&[]).validate_promathia_passages(&r7).unwrap();
        assert!(good.validate_promathia_passages(&scenes[1..]).is_err());
        // Any one row missing, or one moved, is refused.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.clone())
                .collect::<Vec<_>>();
            assert!(
                graph(&partial)
                    .validate_promathia_passages(&scenes)
                    .is_err(),
                "{skip}"
            );
        }
        let mut shifted = rows.clone();
        shifted[0] = shifted[0].replacen("\t516\t", "\t517\t", 1);
        assert_ne!(shifted[0], rows[0]);
        assert!(graph(&shifted)
            .validate_promathia_passages(&scenes)
            .is_err());
        for p in MovalpolosPassage::ALL {
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        let inward = good.typed_edge(&ShaftPassage::OldtonToShaft.row()).unwrap();
        assert_eq!(
            (inward.source(), inward.destination()),
            (OLDTON_MOVALPOLOS.scene, MINE_SHAFT.scene)
        );
    }
    #[test]
    fn chapter_five_passages_are_exact_links_through_psoxja() {
        use world_core::promathia_zones::{
            ForkPassage, VahzlPassage, VahzlSpirePassage, BEAUCEDINE_SCENE, CHAPTER_FIVE_ZONES,
            PSOXJA, SPIRE_OF_VAHZL,
        };
        // Beaucedine ↔ Pso'Xja (27E) reaches the chapter 5 zones.
        let base = [
            ForkPassage::BeaucedineToPsoxja.row(),
            ForkPassage::PsoxjaToBeaucedine.row(),
        ];
        let r6 = vec![BEAUCEDINE_SCENE, PSOXJA.scene];
        let mut scenes = r6.clone();
        scenes.extend(CHAPTER_FIVE_ZONES.map(|z| z.scene));
        let rows = VahzlPassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(VahzlSpirePassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let graph = |extra: &[String]| {
            super::Graph::parse(
                format!(
                    "FFXI_CONNECTIONS_V1\n{}\n",
                    [&base[..], extra].concat().join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        let good = graph(&rows);
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(BEAUCEDINE_SCENE, &scenes)
            .unwrap()
            .is_empty());
        // Without the chapter 5 zones (the r6 shape) none of the rows is
        // expected: a catalog carrying the Pso'Xja one is refused.
        graph(&[]).validate_promathia_passages(&r6).unwrap();
        assert!(graph(&rows[..1]).validate_promathia_passages(&r6).is_err());
        // Any one row missing, or one moved, is refused.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.clone())
                .collect::<Vec<_>>();
            assert!(
                graph(&partial)
                    .validate_promathia_passages(&scenes)
                    .is_err(),
                "{skip}"
            );
        }
        let mut shifted = rows.clone();
        shifted[0] = shifted[0].replacen("\t24\t", "\t25\t", 1);
        assert_ne!(shifted[0], rows[0]);
        assert!(graph(&shifted)
            .validate_promathia_passages(&scenes)
            .is_err());
        for p in VahzlPassage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(
            good.typed_edge(&VahzlSpirePassage::VahzlToSpire.row())
                .unwrap()
                .destination(),
            SPIRE_OF_VAHZL.scene
        );
    }
    #[test]
    fn chapter_four_passages_are_exact_links_through_misareaux_and_the_safehold() {
        use world_core::promathia_zones::{
            CoastPassage, Passage, SavagePassage, WorshipPassage, CHAPTER_FOUR_ZONES,
            LUFAISE_MEADOWS, MISAREAUX_COAST, MONARCH_LINN, TAVNAZIAN_SAFEHOLD, VALKURM_SCENE,
        };
        // The authored links that reach the chapter 4 neighbours: Valkurm ↔
        // Lufaise ↔ the Safehold, and Lufaise ↔ Misareaux.
        let base = Passage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain([
                CoastPassage::LufaiseToMisareaux.row(),
                CoastPassage::MisareauxToLufaise.row(),
            ])
            .collect::<Vec<_>>();
        let r5 = vec![
            VALKURM_SCENE,
            LUFAISE_MEADOWS.scene,
            TAVNAZIAN_SAFEHOLD.scene,
            MISAREAUX_COAST.scene,
            MONARCH_LINN.scene,
        ];
        let mut scenes = r5.clone();
        scenes.extend(CHAPTER_FOUR_ZONES.map(|z| z.scene));
        let savage = SavagePassage::ALL.map(|p| p.row()).to_vec();
        let rows = WorshipPassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(savage.clone())
            .collect::<Vec<_>>();
        let graph = |extra: &[String]| {
            super::Graph::parse(
                format!(
                    "FFXI_CONNECTIONS_V1\n{}\n",
                    [&base[..], extra].concat().join("\n")
                )
                .as_bytes(),
            )
            .unwrap()
        };
        let good = graph(&rows);
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good
            .inaccessible_from(VALKURM_SCENE, &scenes)
            .unwrap()
            .is_empty());
        // Without the chapter 4 zones (the r5 shape) The Savage's rows are
        // not expected: a catalog carrying them is refused.
        let no_linn = &r5[..4];
        graph(&[]).validate_promathia_passages(no_linn).unwrap();
        assert!(graph(&savage).validate_promathia_passages(&r5).is_err());
        // Any one row missing, or one moved, is refused.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.clone())
                .collect::<Vec<_>>();
            assert!(
                graph(&partial)
                    .validate_promathia_passages(&scenes)
                    .is_err(),
                "{skip}"
            );
        }
        let mut shifted = rows.clone();
        shifted[0] = shifted[0].replacen("\t-10\t", "\t-11\t", 1);
        assert_ne!(shifted[0], rows[0]);
        assert!(graph(&shifted)
            .validate_promathia_passages(&scenes)
            .is_err());
        for p in WorshipPassage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(
            good.typed_edge(&SavagePassage::MisareauxToLinn.row())
                .unwrap()
                .destination(),
            MONARCH_LINN.scene
        );
    }
    #[test]
    fn chapter_three_passages_are_exact_links_to_the_84_area_neighbours_and_the_maw() {
        use world_core::promathia_zones::{
            ForkPassage, MawPassage, BEAUCEDINE_SCENE, BUBURIMU_SCENE, CHAPTER_THREE_ZONES,
            JUGNER_SCENE, SHROUDED_MAW, TAHRONGI_SCENE,
        };
        let city = super::SANDORIA_CITY;
        let mut base = String::from("FFXI_CONNECTIONS_V2\n");
        for (i, scene) in [
            JUGNER_SCENE,
            BUBURIMU_SCENE,
            BEAUCEDINE_SCENE,
            TAHRONGI_SCENE,
        ]
        .into_iter()
        .enumerate()
        {
            let l = 10 * i;
            base += &format!(
                "{city:016x}\t{scene:016x}\tX\t{}\t1\t{l}\t{}\t-1\t1\t0\t0\t0\t0\t0\n{scene:016x}\t{city:016x}\tX\t-5000\t-1\t{l}\t{}\t-1\t1\t0\t0\t0\t0\t0\n",
                5 + i,
                l + 2,
                l + 2
            );
        }
        let mut scenes = vec![
            city,
            JUGNER_SCENE,
            BUBURIMU_SCENE,
            BEAUCEDINE_SCENE,
            TAHRONGI_SCENE,
        ];
        scenes.extend(CHAPTER_THREE_ZONES.map(|z| z.scene));
        let rows = ForkPassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(MawPassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let good = super::Graph::parse(format!("{base}{}\n", rows.join("\n")).as_bytes()).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        // Without chapter 3 (the r4 shape) the neighbours are unaffected.
        super::Graph::parse(base.as_bytes())
            .unwrap()
            .validate_promathia_passages(&scenes[..5])
            .unwrap();
        // Any one row missing or moved is refused; the Maw without its
        // passage has no access at all.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_promathia_passages(&scenes).is_err(), "{skip}");
        }
        let moved = rows[1].replacen("\t-126\t", "\t-127\t", 1);
        assert_ne!(moved, rows[1]);
        let mut shifted = rows.clone();
        shifted[1] = moved;
        let g = super::Graph::parse(format!("{base}{}\n", shifted.join("\n")).as_bytes()).unwrap();
        assert!(g.validate_promathia_passages(&scenes).is_err());
        for p in ForkPassage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(
            good.typed_edge(&MawPassage::TahrongiToMaw.row())
                .unwrap()
                .destination(),
            SHROUDED_MAW.scene
        );
        // re706: the client's Pso'Xja <-> Maw lines as typed passages: one
        // walking row per pair (their geometry is baked from the owned
        // lines), both directions or neither.
        use world_core::zone_line_passages::Passage as Line;
        assert!(!good.carries_zone_line_passages());
        let line_row = |p: Line, plane: f32, lateral: f32| {
            format!(
                "{:016x}\t{:016x}\tX\t{plane}\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0",
                p.source_scene(),
                p.destination_scene(),
                lateral + 2.
            )
        };
        let lines = [
            line_row(Line::PsoxjaToMaw, 900., 900.),
            line_row(Line::MawToPsoxja, 900., 950.),
        ];
        let with = |extra: &[&String]| {
            let extra = extra
                .iter()
                .map(|r| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            super::Graph::parse(format!("{base}{}\n{extra}\n", rows.join("\n")).as_bytes()).unwrap()
        };
        let both = with(&[&lines[0], &lines[1]]);
        assert!(both.carries_zone_line_passages());
        both.validate_promathia_passages(&scenes).unwrap();
        assert_eq!(
            both.pair_edge(Line::PsoxjaToMaw.source_scene(), SHROUDED_MAW.scene)
                .unwrap()
                .map_hint()
                .0
                .x,
            900.
        );
        // One direction alone, a second row for one pair, a second way from
        // Tahrongi into the Maw beside its entrance, or a walk from the Maw
        // to an area that is not a passage of it are refused.
        for one in &lines {
            assert!(with(&[one]).validate_promathia_passages(&scenes).is_err());
        }
        let twice = line_row(Line::PsoxjaToMaw, 920., 960.);
        assert!(with(&[&lines[0], &lines[1], &twice])
            .validate_promathia_passages(&scenes)
            .is_err());
        let beside = format!(
            "{TAHRONGI_SCENE:016x}\t{:016x}\tX\t940\t1\t900\t902\t-1\t1\t0\t0\t0\t0\t0",
            SHROUDED_MAW.scene
        );
        assert!(with(&[&lines[0], &lines[1], &beside])
            .validate_promathia_passages(&scenes)
            .is_err());
        let stray = format!(
            "{:016x}\t{BEAUCEDINE_SCENE:016x}\tX\t940\t1\t980\t982\t-1\t1\t0\t0\t0\t0\t0",
            SHROUDED_MAW.scene
        );
        assert!(with(&[&lines[0], &lines[1], &stray])
            .validate_promathia_passages(&scenes)
            .is_err());
    }
    #[test]
    fn chapter_two_passages_are_exact_links_through_misareaux_and_into_the_linn() {
        use world_core::promathia_zones::{
            CoastPassage, LinnPassage, Passage, CHAPTER_TWO_ZONES, LUFAISE_MEADOWS, MONARCH_LINN,
            VALKURM_SCENE,
        };
        let city = super::SANDORIA_CITY;
        let base = format!(
            "FFXI_CONNECTIONS_V2\n{city:016x}\t{VALKURM_SCENE:016x}\tX\t5\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{VALKURM_SCENE:016x}\t{city:016x}\tX\t-5000\t-1\t0\t2\t-1\t1\t0\t0\t0\t0\t0\n{}\n{}\n",
            Passage::ValkurmToLufaise.row(),
            Passage::LufaiseToValkurm.row()
        );
        let mut scenes = vec![city, VALKURM_SCENE, LUFAISE_MEADOWS.scene];
        scenes.extend(CHAPTER_TWO_ZONES.map(|z| z.scene));
        let rows = CoastPassage::ALL
            .map(|p| p.row())
            .into_iter()
            .chain(LinnPassage::ALL.map(|p| p.row()))
            .collect::<Vec<_>>();
        let good = super::Graph::parse(format!("{base}{}\n", rows.join("\n")).as_bytes()).unwrap();
        good.validate_promathia_passages(&scenes).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for z in CHAPTER_TWO_ZONES {
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // Without chapter 2 (the r3 shape) Lufaise keeps exactly its pair.
        super::Graph::parse(base.as_bytes())
            .unwrap()
            .validate_promathia_passages(&scenes[..3])
            .unwrap();
        // Any one row missing or moved is refused; Monarch Linn without its
        // passage has no access at all.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_promathia_passages(&scenes).is_err(), "{skip}");
        }
        let moved = rows[0].replacen("\t36\t", "\t37\t", 1);
        assert_ne!(moved, rows[0]);
        let g =
            super::Graph::parse(format!("{base}{moved}\n{}\n", rows[1..].join("\n")).as_bytes())
                .unwrap();
        assert!(g.validate_promathia_passages(&scenes).is_err());
        for p in CoastPassage::ALL {
            let exit = good.typed_edge(&p.row()).unwrap();
            assert_eq!(exit.arrival_hint().0, p.exit().arrival);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        assert_eq!(
            good.typed_edge(&LinnPassage::RiverneToLinn.row())
                .unwrap()
                .destination(),
            MONARCH_LINN.scene
        );
    }
    #[test]
    fn extended_zilart_passages_are_exact_two_way_stand_ins() {
        use world_core::zilart_zones::{
            ExtendedPassage, Passage, EXTENDED_ZONES, KONSCHTAT_SCENE, LA_THEINE_SCENE,
            QUICKSAND_SCENE, TAHRONGI_SCENE, UGGALEPIH_SCENE, UPPER_DELKFUTT_SCENE, ZITAH, ZONES,
        };
        let city = super::SANDORIA_CITY;
        let neighbours = [
            UGGALEPIH_SCENE,
            QUICKSAND_SCENE,
            UPPER_DELKFUTT_SCENE,
            LA_THEINE_SCENE,
            KONSCHTAT_SCENE,
            TAHRONGI_SCENE,
        ];
        let mut base = String::from("FFXI_CONNECTIONS_V2\n");
        for (i, n) in neighbours.into_iter().enumerate() {
            let lateral = 10. * i as f32;
            base.push_str(&format!(
                "{city:016x}\t{n:016x}\tX\t5\t1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n{n:016x}\t{city:016x}\tX\t-5000\t-1\t{lateral}\t{}\t-1\t1\t0\t0\t0\t0\t0\n",
                lateral + 2.,
                lateral + 2.
            ));
        }
        let zilart = Passage::ALL.map(|p| p.row()).join("\n");
        // The 91-area shape (no extended zones) stays valid with only the
        // Zilart rows, and is refused with an extended row whose zone is
        // absent from the catalog.
        let mut scenes = vec![city];
        scenes.extend(neighbours);
        scenes.extend(ZONES.map(|z| z.scene));
        let r5 = super::Graph::parse(format!("{base}{zilart}\n").as_bytes()).unwrap();
        r5.validate_zilart_passages(&scenes).unwrap();
        let rows = ExtendedPassage::ALL.map(|p| p.row());
        let stray =
            super::Graph::parse(format!("{base}{zilart}\n{}\n", rows[0]).as_bytes()).unwrap();
        assert!(stray.validate_zilart_passages(&scenes).is_err());
        // The 95-area shape.
        scenes.extend(EXTENDED_ZONES.map(|z| z.scene));
        let all = format!("{base}{zilart}\n{}\n", rows.join("\n"));
        let good = super::Graph::parse(all.as_bytes()).unwrap();
        good.validate_zilart_passages(&scenes).unwrap();
        assert!(good.inaccessible_from(city, &scenes).unwrap().is_empty());
        for p in ExtendedPassage::ALL {
            let exit = good
                .edges()
                .iter()
                .find(|e| {
                    e.source() == p.source_scene() && e.destination() == p.destination_scene()
                })
                .copied()
                .unwrap();
            let (arrival, heading, _) = exit.arrival_hint();
            assert_eq!(arrival, p.exit().arrival);
            assert_eq!(heading, p.exit().heading);
            assert!(exit.crossed(
                exit.source_approach_hint(),
                exit.source_approach_hint() + exit.map_hint().1
            ));
        }
        for z in EXTENDED_ZONES {
            assert_eq!(super::name(z.scene), Some(z.name));
        }
        // Without the extended rows the 95-area catalog is refused.
        assert!(r5.validate_zilart_passages(&scenes).is_err());
        // Any one direction missing is not access.
        for skip in 0..rows.len() {
            let partial = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, r)| r.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let g = super::Graph::parse(format!("{base}{zilart}\n{partial}\n").as_bytes()).unwrap();
            assert!(g.validate_zilart_passages(&scenes).is_err(), "{skip}");
        }
        // A moved arrival is not the authored stand-in.
        let moved = rows[0].replacen("\t34\t", "\t35\t", 1);
        assert_ne!(moved, rows[0]);
        let shifted = super::Graph::parse(
            format!("{base}{zilart}\n{moved}\n{}\n", rows[1..].join("\n")).as_bytes(),
        )
        .unwrap();
        assert!(shifted.validate_zilart_passages(&scenes).is_err());
        // An extra exit touching an extended zone is refused.
        let extra = format!(
            "{:016x}\t{city:016x}\tX\t900\t1\t-2\t2\t-1\t1\t0\t0\t0\t0\t0",
            ZITAH.scene
        );
        let g = super::Graph::parse(format!("{all}{extra}\n").as_bytes()).unwrap();
        assert!(g.validate_zilart_passages(&scenes).is_err());
    }
    #[test]
    fn rank7_ledge_is_one_way_but_the_city_route_allows_return() {
        use world_core::nation_mission::{journey, rank_seven as rank};
        let scenes = [
            super::SANDORIA_CITY,
            journey::CHATEAU,
            rank::BOSTAUNIEUX,
            rank::WEST_RONFAURE,
        ];
        let pairs = [
            (scenes[0], scenes[1]),
            (scenes[1], scenes[0]),
            (scenes[1], scenes[2]),
            (scenes[2], scenes[1]),
            (scenes[2], scenes[3]),
            (scenes[3], scenes[0]),
        ];
        let row = |(i, (a, b))| {
            format!(
                "{a:016x}\t{b:016x}\tX\t{}\t1\t0\t2\t-1\t1\t0\t0\t0\t0\t0",
                100 + i * 10
            )
        };
        let data = |skip: Option<usize>| {
            format!(
                "FFXI_CONNECTIONS_V2\n{}\n",
                pairs
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != skip)
                    .map(row)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        };
        let good = data(None);
        let graph = super::Graph::parse(good.as_bytes()).unwrap();
        graph.validate_rank_seven_pack(&scenes).unwrap();
        assert!(graph
            .inaccessible_from(scenes[0], &scenes)
            .unwrap()
            .is_empty());
        for missing in [2, 3, 4] {
            assert!(super::Graph::parse(data(Some(missing)).as_bytes())
                .unwrap()
                .validate_rank_seven_pack(&scenes)
                .is_err());
        }
        let reverse = format!("{good}{}\n", row((9, (scenes[3], scenes[2]))));
        assert!(super::Graph::parse(reverse.as_bytes())
            .unwrap()
            .validate_rank_seven_pack(&scenes)
            .is_err());
        assert_eq!(
            super::name(rank::BOSTAUNIEUX),
            Some("Bostaunieux Oubliette")
        );
    }
    #[test]
    fn royal_pack_requires_each_ordinary_direction_and_access_from_sandoria() {
        use super::*;
        use world_core::nation_mission::royal;
        let scenes = [
            SANDORIA_CITY,
            world_core::nation_mission::journey::CHATEAU,
            RANPERRE_TOMB,
            0xb719ea50f241525e,
            royal::ZERUHN,
            royal::KORROLOKA,
            royal::EAST_ALTEPA,
            royal::WEST_ALTEPA,
        ];
        let mut graph = Graph {
            edges: vec![],
            services: vec![],
            populations: vec![],
            windurst_charge_selected: false,
            lines: vec![],
        };
        for pair in scenes.windows(2) {
            for (source, destination) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                graph.edges.push(Exit::Authored(Boundary {
                    source,
                    destination,
                    axis: Axis::X,
                    plane: 0.,
                    outward: 1.,
                    lateral: [-2., 2.],
                    height: [-1., 1.],
                    position: Vec3::ZERO,
                    heading: 0.,
                    yaw: 0.,
                }));
            }
        }
        for position in [royal::TOMB_INNER_ENTRY, royal::TOMB_OUTER_ENTRY] {
            graph.edges.push(Exit::LocalPortal(Boundary {
                source: RANPERRE_TOMB,
                destination: RANPERRE_TOMB,
                axis: Axis::X,
                plane: 0.,
                outward: 1.,
                lateral: [-2., 2.],
                height: [-1., 1.],
                position,
                heading: 0.,
                yaw: 0.,
            }));
        }
        graph.validate_royal_pack(&scenes).unwrap();
        let mut missing_direction = graph.clone();
        missing_direction.edges.pop();
        assert!(missing_direction.validate_royal_pack(&scenes).is_err());
        let mut disconnected = graph.clone();
        disconnected
            .edges
            .retain(|e| e.source() != SANDORIA_CITY && e.destination() != SANDORIA_CITY);
        assert!(disconnected.validate_royal_pack(&scenes).is_err());
        assert!(graph.validate_royal_pack(&scenes[..7]).is_err());
        assert!(Graph::default()
            .validate_royal_pack(&[SANDORIA_CITY, RANPERRE_TOMB])
            .is_ok());
    }
    use super::*;
    #[test]
    fn stars_pack_requires_each_distinct_grotto_passage_and_round_trip_access() {
        let graph = Graph::parse(include_bytes!(
            "../../world-core/content/campaign/sandoria-stars.connections"
        ))
        .unwrap();
        let scenes = world_core::landscapes::VERIFIED
            .iter()
            .map(|l| l.scene)
            .collect::<Vec<_>>();
        graph.validate_stars_pack(&scenes).unwrap();
        let mut incomplete = graph.clone();
        incomplete.edges.retain(|e| {
            e.source() != 0xcfd473ec62061a0d
                || e.destination() != 0x73c0718eab8b4676
                || e.boundary().plane != 222.
        });
        assert!(incomplete.validate_stars_pack(&scenes).is_err());
        let mut detached = graph.clone();
        detached
            .edges
            .retain(|e| e.destination() != GHELSBA_OUTPOST);
        assert!(detached.validate_stars_pack(&scenes).is_err());
        let missing_horlais = scenes
            .iter()
            .copied()
            .filter(|scene| *scene != world_core::nation_mission::rank_seven::HORLAIS)
            .collect::<Vec<_>>();
        assert!(graph.validate_stars_pack(&missing_horlais).is_err());
    }
    #[test]
    fn level_twenty_campaign_graph_names_and_connects_all_required_scenes() {
        let graph = Graph::parse(include_bytes!(
            "../../world-core/content/campaign/sandoria-level20.connections"
        ))
        .unwrap();
        let scenes = [
            SANDORIA_CITY,
            WEST_RONFAURE,
            EAST_RONFAURE,
            LA_THEINE,
            VALKURM,
        ];
        graph.validate_catalog(&scenes).unwrap();
        assert_eq!(graph.edges().len(), 8);
        for (source, destination) in [(LA_THEINE, VALKURM), (VALKURM, LA_THEINE)] {
            let exit = graph
                .edges()
                .iter()
                .copied()
                .find(|edge| edge.source() == source && edge.destination() == destination)
                .expect("bidirectional authored route");
            assert_eq!(exit.destination_name(), name(destination).unwrap());
            let (arrival, _, _) = exit.arrival_hint();
            assert!(arrival.is_finite());
        }
        assert_eq!(name(VALKURM), Some("Valkurm Dunes"));
    }
    fn row(source: u64, destination: u64, axis: &str, plane: f32) -> String {
        format!("{source:016x}\t{destination:016x}\t{axis}\t{plane}\t1\t-2\t2\t-1\t1\t10\t0\t10\t0\t0\n")
    }
    #[test]
    fn lightbringer_requires_every_walk_return_and_earned_service() {
        use world_core::nation_mission::finale::lightbringer::JOURNEY;
        let port = world_core::kazham::Route::ToKazham.source_scene();
        let mut scenes = vec![SANDORIA_CITY, port];
        scenes.extend(JOURNEY.map(|(_, scene, _)| scene));
        let mut rows = row(SANDORIA_CITY, port, "X", 4.);
        rows.push_str(&row(port, SANDORIA_CITY, "X", 8.));
        for (i, pair) in JOURNEY.windows(2).take(2).enumerate() {
            rows.push_str(&row(pair[0].1, pair[1].1, "X", 20. + i as f32 * 20.));
            rows.push_str(&row(pair[1].1, pair[0].1, "X", 30. + i as f32 * 20.));
        }
        let mut graph = Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}").as_bytes()).unwrap();
        use world_core::nation_mission::finale::lightbringer::{
            JUNGLE_ARRIVALS, TEMPLE, TEMPLE_ARRIVALS, YHOATOR,
        };
        for (source, destination, arrivals) in [
            (YHOATOR, TEMPLE, TEMPLE_ARRIVALS),
            (TEMPLE, YHOATOR, JUNGLE_ARRIVALS),
        ] {
            for (index, position) in arrivals.into_iter().enumerate() {
                graph.edges.push(Exit::Authored(Boundary {
                    source,
                    destination,
                    axis: Axis::Z,
                    plane: index as f32 * 10.,
                    outward: 1.,
                    lateral: [-2., 2.],
                    height: [-1., 1.],
                    position,
                    heading: 0.,
                    yaw: 0.,
                }));
            }
        }
        assert!(graph.validate_lightbringer_pack(&scenes).is_err());
        // Private structural fixture: production binds these only after source checks.
        graph.services = world_core::kazham::Route::ALL.to_vec();
        graph.validate_lightbringer_pack(&scenes).unwrap();
        let temple_index = graph
            .edges
            .iter()
            .position(|e| e.destination() == TEMPLE && e.arrival_hint().0 == TEMPLE_ARRIVALS[0])
            .unwrap();
        let mut duplicate_arrival = graph.clone();
        let mut b = duplicate_arrival.edges[temple_index].boundary();
        b.position.x += 1.;
        duplicate_arrival.edges[temple_index] = Exit::Authored(b);
        assert!(duplicate_arrival
            .validate_lightbringer_pack(&scenes)
            .is_err());
        for i in 2..graph.edges.len() {
            let mut broken = graph.clone();
            broken.edges.remove(i);
            assert!(broken.validate_lightbringer_pack(&scenes).is_err());
            assert!(broken
                .lightbringer_gaps(&scenes)
                .iter()
                .any(|g| g.contains("walking exit")));
        }
        for i in 0..graph.services.len() {
            let mut broken = graph.clone();
            broken.services.remove(i);
            assert!(broken.validate_lightbringer_pack(&scenes).is_err());
        }
        let mut detached = graph.clone();
        detached.edges.retain(|e| e.source() != SANDORIA_CITY);
        assert!(detached
            .lightbringer_gaps(&scenes)
            .iter()
            .any(|g| g.contains("outward/return")));
        for (_, missing, _) in JOURNEY {
            assert!(graph
                .validate_lightbringer_pack(
                    &scenes
                        .iter()
                        .copied()
                        .filter(|s| *s != missing)
                        .collect::<Vec<_>>()
                )
                .is_err());
        }
    }
    #[test]
    fn rank_ten_pack_requires_owned_journey_areas_and_walking_returns() {
        use world_core::nation_mission::finale::lightbringer::TEMPLE;
        let scene = |ordinal| {
            world_core::landscapes::VERIFIED
                .iter()
                .find(|landscape| landscape.area == ordinal)
                .unwrap()
                .scene
        };
        let mut scenes = vec![SANDORIA_CITY, scene(125), TEMPLE];
        scenes.extend([174, 113, 128, 112, 195, 105, 204, 206, 190, 231, 233].map(scene));
        let kuftal = scene(174);
        let teriggan = scene(113);
        let sorrows = scene(128);
        let route = [
            SANDORIA_CITY,
            scene(125),
            kuftal,
            teriggan,
            sorrows,
            scene(112),
            scene(195),
            scene(105),
            scene(204),
            scene(206),
            scene(190),
            scene(231),
            scene(233),
            scene(230),
            TEMPLE,
        ];
        let mut rows = String::new();
        for (index, pair) in route.windows(2).enumerate() {
            rows.push_str(&row(pair[0], pair[1], "X", index as f32 * 100. + 10.));
            rows.push_str(&row(pair[1], pair[0], "Z", index as f32 * 100. + 20.));
        }
        let graph = Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}").as_bytes()).unwrap();
        graph.validate_rank_ten_pack(&scenes).unwrap();

        for (source, destination) in [
            (world_core::nation_mission::royal::WEST_ALTEPA, kuftal),
            (kuftal, teriggan),
            (teriggan, sorrows),
        ] {
            let mut missing_return = graph.clone();
            missing_return
                .edges
                .retain(|edge| !(edge.source() == destination && edge.destination() == source));
            assert!(missing_return.validate_rank_ten_pack(&scenes).is_err());
        }
        let no_sorrows = scenes
            .iter()
            .copied()
            .filter(|scene| *scene != sorrows)
            .collect::<Vec<_>>();
        assert!(graph.validate_rank_ten_pack(&no_sorrows).is_err());
        let mut inaccessible = graph.clone();
        inaccessible
            .edges
            .retain(|edge| edge.source() != kuftal && edge.destination() != kuftal);
        assert!(inaccessible
            .rank_ten_gaps(&scenes)
            .iter()
            .any(|gap| gap.contains("Kuftal")));
    }
    #[test]
    fn campaign_access_reports_islands_and_missing_return_routes() {
        let graph = Graph::parse(
            format!(
                "FFXI_CONNECTIONS_V1\n{}{}{}",
                row(1, 2, "X", 1.),
                row(2, 1, "Z", 1.),
                row(2, 3, "X", 4.)
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(
            graph.inaccessible_from(1, &[1, 2, 3, 4]).unwrap(),
            vec![3, 4]
        );
        assert!(graph.inaccessible_from(9, &[1, 2, 3, 4]).is_err());
        let complete = Graph::parse(
            format!(
                "FFXI_CONNECTIONS_V1\n{}{}{}",
                row(1, 2, "X", 1.),
                row(2, 3, "Z", 1.),
                row(3, 1, "X", 4.)
            )
            .as_bytes(),
        )
        .unwrap();
        assert!(complete
            .inaccessible_from(1, &[1, 2, 3])
            .unwrap()
            .is_empty());
        let isolated = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        assert!(isolated.inaccessible_from(1, &[1]).unwrap().is_empty());
        assert_eq!(isolated.inaccessible_from(1, &[1, 2]).unwrap(), vec![2]);
    }
    #[test]
    fn multiple_roads_choose_first_segment_crossing_independent_of_file_order() {
        let graph = Graph::parse(
            format!(
                "FFXI_CONNECTIONS_V1\n{}{}{}",
                row(1, 3, "X", 4.),
                row(1, 2, "X", 1.),
                row(2, 3, "Z", 2.)
            )
            .as_bytes(),
        )
        .unwrap();
        graph.validate_catalog(&[1, 2, 3]).unwrap();
        let e = graph
            .crossing(1, Vec3::ZERO, Vec3::new(5., 0., 0.))
            .unwrap();
        assert_eq!(e.destination(), 2);
        assert!(!e.crossed(Vec3::new(2., 0., 0.), Vec3::ZERO));
        assert!(graph
            .crossing(1, Vec3::ZERO, Vec3::new(0., 0., 5.))
            .is_none());
        assert_eq!(
            graph
                .crossing(2, Vec3::ZERO, Vec3::new(0., 0., 3.))
                .unwrap()
                .destination(),
            3
        );
        assert!(graph.validate_catalog(&[1, 2]).is_err());
        assert!(graph.validate_catalog(&[1, 2, 3, 3]).is_err());
        assert!(
            Graph::parse(b"FFXI_CONNECTIONS_V1\n# deliberate isolated area\n")
                .unwrap()
                .edges()
                .is_empty()
        );
    }
    #[test]
    fn source_approach_hint_stays_inside_authored_x_and_z_boundaries() {
        for row in [row(1, 2, "X", 4.), {
            "0000000000000001\t0000000000000002\tZ\t4\t-1\t-2\t2\t-1\t1\t10\t0\t10\t0\t0\n"
                .to_owned()
        }] {
            let graph = Graph::parse(format!("FFXI_CONNECTIONS_V1\n{row}").as_bytes()).unwrap();
            let exit = graph.edges()[0];
            let (plane, outward) = exit.map_hint();
            let approach = exit.source_approach_hint();
            assert!((approach.distance(plane) - 0.5).abs() < 1e-6);
            assert!(exit.crossed(approach, plane + outward));
            assert!(!exit.crossed(plane + outward, approach));
        }
    }
    #[test]
    fn overlapping_roads_and_invalid_geometry_reject_before_session_start() {
        let first = row(1, 2, "X", 1.);
        for second in [first.clone(), row(1, 3, "Z", 0.), row(1, 3, "X", 1.)] {
            assert!(
                Graph::parse(format!("FFXI_CONNECTIONS_V1\n{first}{second}").as_bytes()).is_err()
            );
        }
        for bad in [
            row(1, 1, "X", 1.),
            row(0, 2, "X", 1.),
            row(1, 2, "Y", 1.),
            row(1, 2, "X", f32::NAN),
            row(1, 2, "X", 1_000_001.),
        ] {
            assert!(Graph::parse(format!("FFXI_CONNECTIONS_V1\n{bad}").as_bytes()).is_err());
        }
        let valid: Vec<_> = first.trim_end().split('\t').map(String::from).collect();
        for (index, value) in [
            (0, "1"),
            (4, "0"),
            (5, "3"),
            (6, "2000"),
            (8, "500"),
            (9, "inf"),
            (12, "4"),
            (13, "-4"),
        ] {
            let mut fields = valid.clone();
            fields[index] = value.into();
            assert!(Graph::parse(
                format!("FFXI_CONNECTIONS_V1\n{}\n", fields.join("\t")).as_bytes()
            )
            .is_err());
        }
        assert!(Graph::parse(&vec![b'x'; 1024 * 1024 + 1]).is_err());
        assert!(Graph::parse(b"FFXI_CONNECTIONS_V1\n\xff").is_err());
        assert!(Graph::parse(b"FFXI_CONNECTIONS_V3\n").is_err());
        let rows = (0..2049)
            .map(|i| row(1, 2, "X", i as f32))
            .collect::<String>();
        assert!(Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}").as_bytes()).is_err());
    }
    #[test]
    fn crossing_is_directed_and_bounded_not_a_load_or_proximity_trigger() {
        let e = Exit::RolanberryToPashhow;
        let a = Vec3::new(-90., 0., -911.9);
        let b = Vec3::new(-90., 0., -912.1);
        assert!(e.crossed(a, b));
        assert!(!e.crossed(b, a));
        assert!(!e.crossed(b, b));
        assert!(!e.crossed(a + Vec3::Y * 20., b + Vec3::Y * 20.));
        assert!(!e.crossed(a + Vec3::X * 20., b + Vec3::X * 20.));
        assert!(!e.crossed(Vec3::NAN, b));
        let e = Exit::PashhowToRolanberry;
        for y in [-25., -21.] {
            let a = Vec3::new(548., y, 696.9);
            let b = Vec3::new(548., y, 697.1);
            assert!(e.crossed(a, b));
            assert!(!e.crossed(b, a));
            assert!(!e.crossed(b, b));
        }
        for y in [-27., -17.] {
            assert!(!e.crossed(Vec3::new(548., y, 696.9), Vec3::new(548., y, 697.1)));
        }
        assert!(!e.crossed(Vec3::new(548., -25., 689.9), Vec3::new(548., -25., 690.1)));
        assert!(
            exits(126).is_empty(),
            "DAT ordinals are not fingerprints or zone IDs"
        );
        assert_eq!(name(LA_THEINE), Some("La Theine Plateau"));
        assert_eq!(name(WEST_RONFAURE), Some("West Ronfaure"));
        assert!(name(118).is_none());
    }
}

#[cfg(test)]
#[path = "connections/puppetmaster_trial_adoption_tests.rs"]
mod puppetmaster_trial_adoption_tests;

/// Bounded metadata fixture for the real host adoption transaction; no route or
/// production catalog capability is manufactured by this test-only constructor.
#[cfg(test)]
pub(crate) fn puppetmaster_stringing_test_graph(
    populations: Vec<world_core::area::Definition>,
) -> Graph {
    Graph {
        populations,
        ..Default::default()
    }
}

/// Metadata fixture only; it supplies no production route/capability.
#[cfg(test)]
pub(crate) fn puppetmaster_auxiliary_test_graph(
    populations: Vec<world_core::area::Definition>,
) -> Graph {
    Graph {
        populations,
        ..Default::default()
    }
}
