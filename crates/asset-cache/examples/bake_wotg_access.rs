//! re797: additive Wings of the Goddess stage. Reads a catalog and its
//! connections, never changes them, and writes a NEW stage directory with
//! every predecessor area row unchanged (paths made absolute) plus the three
//! [S] areas the Batallia, Rolanberry and Sauromugue maws lead to (WotG
//! mission 1): Batallia Downs [S] (84), Rolanberry Fields [S] (91) and
//! Sauromugue Champaign [S] (98). Each is its verified landscape
//! (`world_core::landscapes`, the bundle's scene equal to the owned DAT's
//! identity), an owned name-table binding and a spawn on supported ground
//! at the maw's own arrival (`shadowreign`: where the maw's twin carries a
//! character), no actors yet (the field spawns are `bake_field_spawns`'s).
//!
//! `bake_wotg_access <catalog.areas> <connections> <links.connections | -> <NEW stage dir>
//! <stem=RAW>...` with FFXI_DATA_DIR (re797: `batallia-past`, `rolanberry-past`,
//! `sauromugue-past`).
//!
//! re800: the same stage for WotG's second slice over the field7 catalog:
//! East Ronfaure [S] (81), North Gustaberg [S] (88) and West Sarutabaruta [S]
//! (95), the [S] twins of the remaining maws (spawn at the maw's arrival as
//! above), and Bastok Markets [S] (87) and Windurst Waters [S] (94), the [S]
//! cities (no maw: spawn at the arrival of the city's own Home Point, on
//! owned floor). Each new area is named by its stem; any subset may be
//! staged.
//!
//! re802: Fort Karugo-Narugo [S] (96, `fort-karugo-past`) and Crawlers'
//! Nest [S] (171, `crawlers-nest-past`), the areas of the Windurst Crystal
//! War quests; neither has a maw or a Home Point, so each spawns at its
//! Survival Guide's arrival.
//! re803: the same stage for Abyssea's first slice over re802's field9
//! catalog: Abyssea - La Theine (132), Abyssea - Konschtat (15) and
//! Abyssea - Tahrongi (45), each spawning at the arrival of today's maw that
//! leads in (`abyssea`), inside its searing ward, on owned floor. They have
//! no walking links: the maws are their only way in and out (warp sites).
//! re806: Vunkerl Inlet [S] (83, `vunkerl-past`), Grauberg [S] (89,
//! `grauberg-past`), Garlaige Citadel [S] (164, `garlaige-past`) and The
//! Eldieme Necropolis [S] (175, `eldieme-past`), the areas of the San
//! d'Oria and Bastok Crystal War quests, over re803's field10 catalog; each
//! spawns at its Survival Guide's arrival and is linked by its owned zone
//! lines (Jugner Forest [S] and Rolanberry Fields [S]; North Gustaberg [S]
//! and Pashhow Marshlands [S]; Sauromugue Champaign [S]; Batallia Downs
//! [S]).
//! re810: Abyssea - Attohwa (215), Misareaux (216), Vunkerl (217), Altepa
//! (218), Uleguerand (253) and Grauberg (254) over re806's field11
//! catalog, as re803's three (`abyssea-attohwa` ... `abyssea-grauberg`).
//! re814: La Vaule [S] (85, `la-vaule-past`), WotG missions 6 and 7, over
//! re810's field12 catalog. It has no maw, Home Point or Survival Guide:
//! it spawns at the arrival of Jugner Forest [S]'s zone line `z2aa`, its
//! only way in (LandSandBoat's `zone.yaml`: `(236.5, -2.25, 20.0)`, the
//! point its `Zone.lua` also gives a character without a position), and is
//! linked by that owned zone line.
//! re816: Western Adoulin (256, `western-adoulin`), Eastern Adoulin (257,
//! `eastern-adoulin`), Yahse Hunting Grounds (260, `yahse`) and Ceizak
//! Battlegrounds (261, `ceizak`), Seekers of Adoulin's first slice, over
//! re814's field13 catalog; linked among themselves by their owned zone
//! lines, and to the rest by Onward to Adoulin's Waypoint (Lower Jeuno to
//! Ceizak) and a Home Point back (`world_core::soa::passages`). Their name
//! tables are the Adoulin block's (`formats::entity_names::zone_slot`).
//!
//! The walking links are the owned zone lines between each new area and its
//! [S] neighbour in the catalog (Jugner Forest [S], Pashhow Marshlands [S],
//! Meriphataud Mountains [S]): `links.connections` holds the rows
//! `bake_zone_lines` proposes for them (`candidates.connections`). They are
//! appended to the predecessor's rows, and the stage's connections must
//! reach every area from San d'Oria and back. With `-` the links are left
//! out and the reach check is skipped (the stage only serves
//! `bake_zone_lines`). The maws themselves are warp sites, not links.
//!
//! Writes `world-wotg.areas`, `world-wotg.connections` (also as
//! `rank-ten.connections`, the route catalog the launcher passes), each new
//! area's `.area`, `.presentation` and `.bin` (a hard link of the raw
//! bundle), and `WOTG-STAGING.txt`. Never opens a profile or a save.
use asset_cache::{
    area::{self, SourceBinding},
    area_presentation,
    bundle::ExplorationBundle,
};
use glam::Vec2;
use std::{
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{collision::CollisionWorld, landscapes as land, shadowreign as sr};

const CATALOG: &str = "world-wotg.areas";
const CONNECTIONS: &str = "world-wotg.connections";

/// Where a staged area's spawn is.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    /// The arrival of the present maw of this WotG bit (its [S] twin).
    Maw(u8),
    /// A city without a maw: its own Home Point's arrival (re802: else
    /// its Survival Guide's).
    HomePoint,
    /// re803: an Abyssea area: the arrival of today's maw that leads in.
    Abyssea,
    /// re814: an area with no warp site: the arrival of the zone line that
    /// leads in (server frame x, y, z and rotation).
    ZoneLine([f32; 3], u8),
    /// A Dynamis area: where its entry NPC places a character
    /// (`world_core::dynamis`, LandSandBoat's `enterPos`), lowered onto the
    /// floor below as a zone line's arrival.
    Dynamis,
}
use Entry::{Abyssea, Dynamis, HomePoint, Maw, ZoneLine};

/// The areas this stage can add: ordinal, catalog name, file stem, where it
/// spawns.
const ZONES: [(u16, &str, &str, Entry); 92] = [
    (
        land::BATALLIA_DOWNS_S,
        "Batallia Downs [S]",
        "batallia-past",
        Maw(0),
    ),
    (
        land::ROLANBERRY_FIELDS_S,
        "Rolanberry Fields [S]",
        "rolanberry-past",
        Maw(1),
    ),
    (
        land::SAUROMUGUE_CHAMPAIGN_S,
        "Sauromugue Champaign [S]",
        "sauromugue-past",
        Maw(2),
    ),
    // re800.
    (
        land::EAST_RONFAURE_S,
        "East Ronfaure [S]",
        "east-ronfaure-past",
        Maw(6),
    ),
    (
        land::BASTOK_MARKETS_S,
        "Bastok Markets [S]",
        "bastok-markets-past",
        HomePoint,
    ),
    (
        land::NORTH_GUSTABERG_S,
        "North Gustaberg [S]",
        "north-gustaberg-past",
        Maw(7),
    ),
    (
        land::WINDURST_WATERS_S,
        "Windurst Waters [S]",
        "windurst-waters-past",
        HomePoint,
    ),
    (
        land::WEST_SARUTABARUTA_S,
        "West Sarutabaruta [S]",
        "west-sarutabaruta-past",
        Maw(8),
    ),
    // re803.
    (
        land::ABYSSEA_LA_THEINE,
        "Abyssea - La Theine",
        "abyssea-la-theine",
        Abyssea,
    ),
    (
        land::ABYSSEA_KONSCHTAT,
        "Abyssea - Konschtat",
        "abyssea-konschtat",
        Abyssea,
    ),
    (
        land::ABYSSEA_TAHRONGI,
        "Abyssea - Tahrongi",
        "abyssea-tahrongi",
        Abyssea,
    ),
    // re802: the Windurst Crystal War quests' areas (no maw, no Home Point:
    // spawn at the arrival of the area's Survival Guide).
    (
        land::FORT_KARUGO_NARUGO_S,
        "Fort Karugo-Narugo [S]",
        "fort-karugo-past",
        HomePoint,
    ),
    (
        land::CRAWLERS_NEST_S,
        "Crawlers' Nest [S]",
        "crawlers-nest-past",
        HomePoint,
    ),
    // re806: the San d'Oria and Bastok Crystal War quests' areas (no maw,
    // no Home Point: spawn at the arrival of the area's Survival Guide).
    (
        land::VUNKERL_INLET_S,
        "Vunkerl Inlet [S]",
        "vunkerl-past",
        HomePoint,
    ),
    (land::GRAUBERG_S, "Grauberg [S]", "grauberg-past", HomePoint),
    (
        land::GARLAIGE_CITADEL_S,
        "Garlaige Citadel [S]",
        "garlaige-past",
        HomePoint,
    ),
    (
        land::ELDIEME_NECROPOLIS_S,
        "The Eldieme Necropolis [S]",
        "eldieme-past",
        HomePoint,
    ),
    // re810: Abyssea's next six areas (spawn at the arrival of today's maw
    // that leads in, inside the searing ward).
    (
        land::ABYSSEA_ATTOHWA,
        "Abyssea - Attohwa",
        "abyssea-attohwa",
        Abyssea,
    ),
    (
        land::ABYSSEA_MISAREAUX,
        "Abyssea - Misareaux",
        "abyssea-misareaux",
        Abyssea,
    ),
    (
        land::ABYSSEA_VUNKERL,
        "Abyssea - Vunkerl",
        "abyssea-vunkerl",
        Abyssea,
    ),
    (
        land::ABYSSEA_ALTEPA,
        "Abyssea - Altepa",
        "abyssea-altepa",
        Abyssea,
    ),
    (
        land::ABYSSEA_ULEGUERAND,
        "Abyssea - Uleguerand",
        "abyssea-uleguerand",
        Abyssea,
    ),
    (
        land::ABYSSEA_GRAUBERG,
        "Abyssea - Grauberg",
        "abyssea-grauberg",
        Abyssea,
    ),
    // re814: WotG missions 6 and 7 (spawn at the arrival of Jugner Forest
    // [S]'s zone line `z2aa`: LandSandBoat's `at`, heading pi = rot 128).
    (
        land::LA_VAULE_S,
        "La Vaule [S]",
        "la-vaule-past",
        ZoneLine([236.5, -2.25, 20.0], 128),
    ),
    // re816: Seekers of Adoulin's first areas. Western and Eastern Adoulin
    // and Ceizak Battlegrounds spawn at their first Home Point's arrival;
    // Yahse Hunting Grounds (no Home Point) at the arrival of Ceizak's zone
    // line `z790` (LandSandBoat's `at`, heading 3pi/2 = rot 192).
    (
        land::WESTERN_ADOULIN,
        "Western Adoulin",
        "western-adoulin",
        HomePoint,
    ),
    (
        land::EASTERN_ADOULIN,
        "Eastern Adoulin",
        "eastern-adoulin",
        HomePoint,
    ),
    (
        land::YAHSE_HUNTING_GROUNDS,
        "Yahse Hunting Grounds",
        "yahse",
        ZoneLine([-379.759, -1.808, -441.0], 192),
    ),
    (
        land::CEIZAK_BATTLEGROUNDS,
        "Ceizak Battlegrounds",
        "ceizak",
        HomePoint,
    ),
    // re839: the areas the blocked story gates wait for. Each spawns at a
    // LandSandBoat arrival (server x, y, z, rotation), on the owned floor
    // below it: Ruhotz Silvermines at Light in the Darkness's instance
    // start (`instance_list` 9300); Rala Waterways at the arrival of
    // Western Adoulin's zone line toward it; Cirdas Caverns and Yorcia
    // Weald at their Enigmatic Devices' (the Waypoint table's 301, 302;
    // Cirdas Caverns' has no floor: its zone default, `gate_passages`).
    // Everbloom Hollow and Ghoyu's Reverie: ENGINE-AUTHORED points on the
    // owned floor (LandSandBoat's instance rows for both hold the same
    // placeholder start, which is not on their floors).
    (
        land::EVERBLOOM_HOLLOW,
        "Everbloom Hollow",
        "everbloom",
        ZoneLine(EVERBLOOM_ENTRY, 0),
    ),
    (
        land::RUHOTZ_SILVERMINES,
        "Ruhotz Silvermines",
        "ruhotz",
        ZoneLine([-22.5, 1.6, 40.0], 192),
    ),
    (
        land::GHOYUS_REVERIE,
        "Ghoyu's Reverie",
        "ghoyu",
        ZoneLine(GHOYU_ENTRY, 0),
    ),
    (
        land::RALA_WATERWAYS,
        "Rala Waterways",
        "rala",
        ZoneLine([-268.0, -7.85, -380.0], 128),
    ),
    (
        land::YORCIA_WEALD,
        "Yorcia Weald",
        "yorcia",
        ZoneLine([171.0, 4.47, -259.0], 128),
    ),
    (
        land::CIRDAS_CAVERNS,
        "Cirdas Caverns",
        "cirdas",
        ZoneLine(
            world_core::gate_passages::CIRDAS_DEVICE.0,
            world_core::gate_passages::CIRDAS_DEVICE.1,
        ),
    ), // re847: The Celennia Memorial Library (SoA 2-5-1) at LandSandBoat's
    // `Zone.lua` default arrival (`setPos(-96, -2, -87, 94)`); linked to
    // Eastern Adoulin by its owned door lines.
    (
        land::CELENNIA_MEMORIAL_LIBRARY,
        "Celennia Memorial Library",
        "celennia",
        ZoneLine([-96.0, -2.0, -87.0], 94),
    ),
    // re855: Beaucedine Glacier [S] (WotG mission 17) at the arrival of
    // Batallia Downs [S]'s zone line `z2c4` (LandSandBoat's `zone.yaml`:
    // `(17.331, -2.813, -654.230)`, 4.712389 rad); linked to Batallia Downs
    // [S] by its owned zone lines.
    (
        land::BEAUCEDINE_GLACIER_S,
        "Beaucedine Glacier [S]",
        "beaucedine-past",
        ZoneLine([17.331, -2.813, -654.230], 192),
    ),
    // re860: Xarcabard [S] at the arrival of Beaucedine Glacier [S]'s zone
    // line `z3s2` (LandSandBoat's `zone.yaml`: `(680.000, -2.495,
    // -300.000)`, 3.141593 rad); linked to Beaucedine Glacier [S] by its
    // owned zone lines.
    (
        land::XARCABARD_S,
        "Xarcabard [S]",
        "xarcabard-past",
        ZoneLine([680.000, -2.495, -300.000], 128),
    ),
    // re871: Rala Waterways [U] (SoA 2-7-1's instance) at LandSandBoat's
    // `instance_list` entry for 25900 (`(-153.000, -5.700, -380.000)`, rot
    // 0), reached only through the Antiquated Sluice Gate's instance menu
    // (`world_core::gate_passages`); Sih Gates at the arrival of Ceizak
    // Battlegrounds' zone line `z798` (`(-41.000, -31.602, -20.166)`,
    // 3.141593 rad) and Foret de Hennetiel at its Home Point #1's arrival,
    // linked by their owned zone lines (Ceizak <-> Sih Gates <-> Foret).
    (
        land::RALA_WATERWAYS_U,
        "Rala Waterways [U]",
        "rala-u",
        ZoneLine([-153.000, -5.700, -380.000], 0),
    ),
    (
        land::SIH_GATES,
        "Sih Gates",
        "sih-gates",
        ZoneLine([-41.000, -31.602, -20.166], 128),
    ),
    (
        land::FORET_DE_HENNETIEL,
        "Foret de Hennetiel",
        "foret",
        HomePoint,
    ),
    // re905: Castle Zvahl Baileys [S] at the arrival of Xarcabard [S]'s
    // zone line `z3t2` (LandSandBoat's `zone.yaml`: `(412.020, -13.611,
    // -19.964)`, 3.141593 rad); linked to Xarcabard [S] by its owned zone
    // lines.
    (
        land::CASTLE_ZVAHL_BAILEYS_S,
        "Castle Zvahl Baileys [S]",
        "baileys-past",
        ZoneLine([412.020, -13.611, -19.964], 128),
    ),
    // re911: Woh Gates at the arrival of Yorcia Weald's zone line `z7b2`
    // (LandSandBoat's `zone.yaml`: `(480.500, -2.147, 140.000)`, 3.141593
    // rad), Kamihr Drifts at the arrival of Woh Gates' `z7l8` (`(500.500,
    // 70.922, -479.500)`, 4.712389 rad) and Castle Zvahl Keep [S] at the
    // arrival of Castle Zvahl Baileys [S]'s `z3u2` (`(62.014, -1.907,
    // -19.989)`, 3.141593 rad); each linked by its owned zone lines.
    (
        land::WOH_GATES,
        "Woh Gates",
        "woh-gates",
        ZoneLine([480.500, -2.147, 140.000], 128),
    ),
    (
        land::KAMIHR_DRIFTS,
        "Kamihr Drifts",
        "kamihr",
        ZoneLine([500.500, 70.922, -479.500], 192),
    ),
    (
        land::CASTLE_ZVAHL_KEEP_S,
        "Castle Zvahl Keep [S]",
        "keep-past",
        ZoneLine([62.014, -1.907, -19.989], 128),
    ),
    // The story's stalled gates: Throne Room [S] at the arrival of Castle
    // Zvahl Keep [S]'s zone line `z4b2` (LandSandBoat's `zonelines.sql`:
    // `(114.308, -7.639, 0.022)`, 3.141593 rad) and Beadeaux [S] at the
    // arrival of Pashhow Marshlands [S]'s `z2i4` (`(-297.109, 0.008,
    // 96.002)`, 0 rad); each linked by its owned zone lines. Cirdas Caverns
    // [U] is an instance without a LandSandBoat start: ENGINE-AUTHORED, on
    // the owned floor (`world_core::gate_passages::CIRDAS_U_ENTRY`).
    (
        land::THRONE_ROOM_S,
        "Throne Room [S]",
        "throne-past",
        ZoneLine([114.308, -7.639, 0.022], 128),
    ),
    (
        land::BEADEAUX_S,
        "Beadeaux [S]",
        "beadeaux-past",
        ZoneLine([-297.109, 0.008, 96.002], 0),
    ),
    (
        land::CIRDAS_CAVERNS_U,
        "Cirdas Caverns [U]",
        "cirdas-u",
        ZoneLine(CIRDAS_U_ENTRY, 0),
    ),
    // The original and Zilart dungeons the catalog lacked, Full Moon
    // Fountain and Rabao: each at the arrival of a neighbour's zone line
    // (LandSandBoat's `zonelines.sql`), linked by its owned zone lines.
    (
        land::BOYAHDA_TREE,
        "The Boyahda Tree",
        "boyahda",
        ZoneLine([397.158, 3.590, -59.985], 0),
    ),
    (
        land::DRAGONS_AERY,
        "Dragon's Aery",
        "dragons-aery",
        ZoneLine([-60.006, -2.915, -39.501], 192),
    ),
    (
        land::TORAIMARAI_CANAL,
        "Toraimarai Canal",
        "toraimarai",
        ZoneLine([139.992, -2.169, 130.492], 64),
    ),
    (
        land::FULL_MOON_FOUNTAIN,
        "Full Moon Fountain",
        "full-moon",
        ZoneLine([-260.136, 2.090, -325.702], 192),
    ),
    (
        land::SEA_SERPENT_GROTTO,
        "Sea Serpent Grotto",
        "sea-serpent",
        ZoneLine([228.391, -28.160, 335.129], 102),
    ),
    (
        land::DANGRUF_WADI,
        "Dangruf Wadi",
        "dangruf",
        // North Gustaberg's `z2ya` (South Gustaberg's arrival stands 4.3 m
        // above the owned floor, beyond the arrival's reach).
        ZoneLine([2.871, -2.986, 619.342], 128),
    ),
    (
        land::INNER_HORUTOTO_RUINS,
        "Inner Horutoto Ruins",
        "inner-horutoto",
        ZoneLine([437.101, -9.602, 180.014], 0),
    ),
    (
        land::OUTER_HORUTOTO_RUINS,
        "Outer Horutoto Ruins",
        "outer-horutoto",
        ZoneLine([419.991, -9.637, 716.991], 192),
    ),
    (
        land::GUSGEN_MINES,
        "Gusgen Mines",
        "gusgen",
        ZoneLine([45.982, -69.651, -340.094], 0),
    ),
    (
        land::MAZE_OF_SHAKHRAMI,
        "Maze of Shakhrami",
        "shakhrami",
        ZoneLine([-362.446, -12.747, -179.992], 0),
    ),
    (
        land::IFRITS_CAULDRON,
        "Ifrit's Cauldron",
        "ifrits-cauldron",
        ZoneLine([100.285, -1.768, -320.749], 192),
    ),
    (
        land::GUSTAV_TUNNEL,
        "Gustav Tunnel",
        "gustav",
        ZoneLine([280.502, -51.820, 100.019], 0),
    ),
    (
        land::LABYRINTH_OF_ONZOZO,
        "Labyrinth of Onzozo",
        "onzozo",
        ZoneLine([-58.808, -21.364, -286.654], 192),
    ),
    (
        land::RABAO,
        "Rabao",
        "rabao",
        ZoneLine([-20.052, 6.074, -122.408], 192),
    ),
    // The four Cloisters of Summoner's artifact quests: each at the
    // arrival of a neighbour's zone line (LandSandBoat's `zonelines.sql`),
    // linked by its owned zone lines.
    (
        land::CLOISTER_OF_TREMORS,
        "Cloister of Tremors",
        "tremors",
        ZoneLine([-580.383, -0.820, -563.956], 192),
    ),
    (
        land::CLOISTER_OF_GALES,
        "Cloister of Gales",
        "gales",
        ZoneLine([-399.541, -1.697, -420.000], 0),
    ),
    (
        land::CLOISTER_OF_STORMS,
        "Cloister of Storms",
        "storms",
        ZoneLine([517.957, -18.013, 540.045], 0),
    ),
    (
        land::CLOISTER_OF_FROST,
        "Cloister of Frost",
        "frost",
        ZoneLine([499.993, -1.696, 523.343], 192),
    ),
    // The Cloisters of Flames and Tides, as the four above: Ifrit's
    // Cauldron's and the Den of Rancor's lines lead in.
    (
        land::CLOISTER_OF_FLAMES,
        "Cloister of Flames",
        "flames",
        ZoneLine([-698.729, -1.045, -646.659], 192),
    ),
    (
        land::CLOISTER_OF_TIDES,
        "Cloister of Tides",
        "tides",
        ZoneLine([564.776, 34.297, 500.819], 0),
    ),
    // Halvung and Mamook at the arrival of Wajaom Woodlands' lines, and
    // Castle Oztroja [S] at Meriphataud Mountains [S]'s; linked by their
    // owned zone lines.
    (
        land::HALVUNG,
        "Halvung",
        "halvung",
        ZoneLine([119.515, -32.000, -379.987], 128),
    ),
    (
        land::MAMOOK,
        "Mamook",
        "mamook",
        ZoneLine([397.473, -32.284, -219.999], 128),
    ),
    (
        land::CASTLE_OZTROJA_S,
        "Castle Oztroja [S]",
        "oztroja-past",
        ZoneLine([-239.447, -1.813, -19.980], 0),
    ),
    // Ve'Lugannon Palace and the Shrine of Ru'Avitau at the arrival of Ru'Aun
    // Gardens' lines (z3ma, z3mc); linked by their owned zone lines.
    (
        land::VELUGANNON_PALACE,
        "Ve'Lugannon Palace",
        "velugannon",
        ZoneLine([359.501, -25.752, -260.017], 0),
    ),
    (
        land::SHRINE_OF_RUAVITAU,
        "The Shrine of Ru'Avitau",
        "ruavitau",
        ZoneLine([351.996, -3.398, -160.002], 128),
    ),
    // The ten original Dynamis areas at their entry NPCs' arrivals; no
    // walking links (warp sites only).
    (
        land::DYNAMIS_SAN_DORIA,
        "Dynamis - San d'Oria",
        "dynamis-sandoria",
        Dynamis,
    ),
    (
        land::DYNAMIS_BASTOK,
        "Dynamis - Bastok",
        "dynamis-bastok",
        Dynamis,
    ),
    (
        land::DYNAMIS_WINDURST,
        "Dynamis - Windurst",
        "dynamis-windurst",
        Dynamis,
    ),
    (
        land::DYNAMIS_JEUNO,
        "Dynamis - Jeuno",
        "dynamis-jeuno",
        Dynamis,
    ),
    (
        land::DYNAMIS_BEAUCEDINE,
        "Dynamis - Beaucedine",
        "dynamis-beaucedine",
        Dynamis,
    ),
    (
        land::DYNAMIS_XARCABARD,
        "Dynamis - Xarcabard",
        "dynamis-xarcabard",
        Dynamis,
    ),
    (
        land::DYNAMIS_VALKURM,
        "Dynamis - Valkurm",
        "dynamis-valkurm",
        Dynamis,
    ),
    (
        land::DYNAMIS_BUBURIMU,
        "Dynamis - Buburimu",
        "dynamis-buburimu",
        Dynamis,
    ),
    (
        land::DYNAMIS_QUFIM,
        "Dynamis - Qufim",
        "dynamis-qufim",
        Dynamis,
    ),
    (
        land::DYNAMIS_TAVNAZIA,
        "Dynamis - Tavnazia",
        "dynamis-tavnazia",
        Dynamis,
    ),
    // Limbus: Temenos at the arrival of Al'Taieu's zone line (LandSandBoat's
    // zonelines.sql, z0x2), linked by its owned zone lines; Apollyon at the
    // arrival of Al'Taieu's east Swirling Vortex (LandSandBoat's
    // `xi.limbus.enter`, entrance 1), warp sites only.
    (
        land::TEMENOS,
        "Temenos",
        "temenos",
        ZoneLine([580.0, -1.5, 4.452], 192),
    ),
    (
        land::APOLLYON,
        "Apollyon",
        "apollyon",
        ZoneLine([643.0, 0.1, -600.0], 124),
    ),
    // The level-99 areas (`world_core::level99_areas`): each at the arrival
    // of its way in (LandSandBoat's teleport and `setPos` points; for
    // Reisenjima its `Zone.lua` point), warp ways only.
    (
        land::ESCHA_ZITAH,
        "Escha - Zi'Tah",
        "escha-zitah",
        ZoneLine([-338.0, 6.0, -225.0], 172),
    ),
    (
        land::ESCHA_RUAUN,
        "Escha - Ru'Aun",
        "escha-ruaun",
        ZoneLine([-0.371, -34.279, -466.98], 192),
    ),
    (
        land::REISENJIMA,
        "Reisenjima",
        "reisenjima",
        ZoneLine([-500.023, -19.074, -487.686], 190),
    ),
    (
        land::WALK_OF_ECHOES,
        "Walk of Echoes",
        "walk-of-echoes",
        ZoneLine([-700.042, 0.4, -441.301], 192),
    ), // Assault (`world_core::assault`): Leujaoam Sanctum at the start of its
    // one carried mission (LandSandBoat's `instance_list.sql`, instance
    // 6900), reached through the Azouph Isle Runic Seal (warp ways only).
    (
        land::LEUJAOAM_SANCTUM,
        "Leujaoam Sanctum",
        "leujaoam-sanctum",
        ZoneLine([280.0, -7.5, 35.0], 195),
    ),
    // Assault: Lebros Cavern at the start of Excavation Duty
    // (LandSandBoat's `instance_list.sql`, instance 6300), reached through
    // the Halvung Staging Point's Runic Seal (warp ways only).
    (
        land::LEBROS_CAVERN,
        "Lebros Cavern",
        "lebros-cavern",
        ZoneLine([124.999, -39.309, 19.999], 0),
    ),
    // Assault: the Mamool Ja Training Grounds at the start of Preemptive
    // Strike (LandSandBoat's `instance_list.sql`, instance 6601), reached
    // through the Mamool Ja Staging Point's Runic Seal (warp ways only).
    (
        land::MAMOOL_JA_TRAINING_GROUNDS,
        "Mamool Ja Training Grounds",
        "mamool-ja-training-grounds",
        ZoneLine([-60.35, -5.0, 27.67], 46),
    ),
    // Assault: Ilrusi Atoll at the start of Lamia No.13 (LandSandBoat's
    // `instance_list.sql`, instance 5501), reached through the Ilrusi Atoll
    // Staging Point's Runic Seal (warp ways only).
    (
        land::ILRUSI_ATOLL,
        "Ilrusi Atoll",
        "ilrusi-atoll",
        ZoneLine([155.0, -7.0, -175.0], 47),
    ),
];
/// re839: ENGINE-AUTHORED entries (server frame) of the two instances
/// whose LandSandBoat start is a placeholder (`world_core::soa`'s
/// passages arrive at the same points).
const EVERBLOOM_ENTRY: [f32; 3] = world_core::gate_passages::EVERBLOOM_ENTRY;
const GHOYU_ENTRY: [f32; 3] = world_core::gate_passages::GHOYU_ENTRY;
const CIRDAS_U_ENTRY: [f32; 3] = world_core::gate_passages::CIRDAS_U_ENTRY;

fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
    .for_scene(b.zone)
}

fn absolute(base: &Path, s: &str) -> Result<String, String> {
    if s == "-" {
        return Ok("-".into());
    }
    base.join(s)
        .canonicalize()
        .map_err(|e| format!("{s}: {e}"))?
        .to_str()
        .map(str::to_owned)
        .ok_or("UTF8 asset path".into())
}

fn canonical(s: &str) -> Result<PathBuf, String> {
    Path::new(s).canonicalize().map_err(|e| format!("{s}: {e}"))
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 5 {
        return Err("bake_wotg_access <catalog.areas> <connections> <links.connections|-> NEW_STAGE_DIR <stem=RAW>...; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let catalog = canonical(&args[0])?;
    let base = catalog.parent().ok_or("Catalog parent")?.to_owned();
    let connections_path = canonical(&args[1])?;
    let links = (args[2] != "-").then(|| canonical(&args[2])).transpose()?;
    let mut selected = Vec::new();
    for a in &args[4..] {
        let (stem, raw) = a.split_once('=').ok_or("Name each bundle as stem=RAW")?;
        let zone = ZONES
            .iter()
            .find(|z| z.2 == stem)
            .ok_or(format!("Unknown WotG stem {stem}"))?;
        if selected
            .iter()
            .any(|(z, _): &(&(u16, &str, &str, Entry), _)| z.2 == stem)
        {
            return Err(format!("{stem} named twice"));
        }
        selected.push((zone, canonical(raw)?));
    }
    let out = Path::new(&args[3]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) || parent.starts_with(&root) || out.exists() || base == out {
        return Err(
            "Use a NEW private stage directory outside the repository and the owned install".into(),
        );
    }
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned metadata slot")?;
        let p = formats::ftable::FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        let mut b = Vec::new();
        std::fs::File::open(p)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned metadata exceeds bound".into());
        }
        Ok(b)
    };

    // 1. The predecessor catalog, resolved to absolute paths.
    let mut rows = Vec::new();
    let mut scenes = Vec::new();
    for line in std::fs::read_to_string(&catalog)
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        for s in &mut f[1..] {
            *s = absolute(&base, s)?;
        }
        let a = area::read(Path::new(&f[2]))?;
        if selected
            .iter()
            .any(|(z, _)| z.0 == a.binding().area_ordinal)
        {
            return Err(format!(
                "Predecessor already holds area {}",
                a.binding().area_ordinal
            ));
        }
        scenes.push(a.binding().scene);
        rows.push(f.join("\t"));
    }
    let predecessor_connections =
        std::fs::read_to_string(&connections_path).map_err(|e| e.to_string())?;
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;

    // 2. Each new area: baked scene == verified == owned DAT identity;
    // spawn at the maw's arrival on supported ground; no actors.
    let mut staged = Vec::new();
    for ((ordinal, name, stem, entry), raw) in &selected {
        let bit = *entry;
        let b = ExplorationBundle::read(raw)?;
        let expected = land::VERIFIED
            .iter()
            .find(|v| v.area == *ordinal)
            .ok_or("Missing verified landscape")?;
        let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
        if b.zone != expected.scene || b.zone != world_host::save::zone_identity(&owned) {
            return Err(format!("{name} landscape/source differs"));
        }
        let w = collision(&b);
        let (spawn, standing) = match bit {
            Maw(bit) => {
                // The present maw of this bit carries a character here.
                let arrival = sr::maws()
                    .iter()
                    .find(|m| m.bit == bit && m.side == sr::Side::Present)
                    .map(|m| m.destination)
                    .filter(|d| d.zone == *ordinal)
                    .ok_or("Missing maw arrival")?;
                let spawn = world_core::warp_network::arrival(&w, arrival)
                    .ok_or(format!("{name}: the maw arrival does not stand"))?;
                let twin = sr::maw(*ordinal).ok_or("Missing [S] maw")?;
                let g = w
                    .ground(
                        Vec2::new(twin.position.x, twin.position.z),
                        twin.position.y + 1.5,
                    )
                    .filter(|g| (g.height - twin.position.y).abs() <= 1.5)
                    .ok_or(format!("{name}: the maw has no floor"))?;
                (
                    spawn,
                    format!(
                        "maw {:08x} at {:?} (floor {:.2})",
                        twin.id,
                        twin.position.to_array(),
                        g.height
                    ),
                )
            }
            Abyssea => {
                // re803: today's maw carries a character here, into the
                // searing ward.
                let m = world_core::abyssea::maws()
                    .iter()
                    .find(|m| {
                        m.side == world_core::abyssea::Side::Entrance
                            && m.destination.zone == *ordinal
                    })
                    .ok_or("Missing Abyssea maw arrival")?;
                let spawn = world_core::warp_network::arrival(&w, m.destination)
                    .ok_or(format!("{name}: the maw arrival does not stand"))?;
                let ward = world_core::abyssea::ward(*ordinal).ok_or("Missing searing ward")?;
                if !ward.holds(spawn) {
                    return Err(format!(
                        "{name}: the maw arrival is outside the searing ward"
                    ));
                }
                let exit = world_core::abyssea::maws()
                    .iter()
                    .find(|x| x.zone == *ordinal)
                    .ok_or("Missing Abyssea exit maw")?;
                let g = w
                    .ground(
                        Vec2::new(exit.position.x, exit.position.z),
                        exit.position.y + 1.5,
                    )
                    .filter(|g| (g.height - exit.position.y).abs() <= 1.5)
                    .ok_or(format!("{name}: the maw has no floor"))?;
                (
                    spawn,
                    format!(
                        "maw {:08x} at {:?} (floor {:.2}), inside the searing ward",
                        exit.id,
                        exit.position.to_array(),
                        g.height
                    ),
                )
            }
            HomePoint => {
                // re800: a city's own Home Point (its first) carries a
                // character here; re802: else the area's Survival Guide.
                use world_core::warp_network::{destinations, Network};
                let site = [Network::HomePoint, Network::SurvivalGuide]
                    .into_iter()
                    .find_map(|n| {
                        destinations()
                            .iter()
                            .find(|d| d.arrival.zone == *ordinal && d.key.network == n)
                    })
                    .ok_or(format!("{name}: no Home Point or Survival Guide"))?;
                let spawn = world_core::warp_network::arrival(&w, site.arrival)
                    .ok_or(format!("{name}: the warp arrival does not stand"))?;
                (spawn, format!("warp arrival {}", site.label))
            }
            ZoneLine(..) | Dynamis => {
                let (at, rot) = match bit {
                    ZoneLine(at, rot) => (at, rot),
                    _ => {
                        let e = world_core::dynamis::entry_into(*ordinal)
                            .ok_or("Missing Dynamis entry")?;
                        let p = e.arrival.position;
                        ([p.x, -p.y, p.z], dynamis_rot(e))
                    }
                };
                // re814: the zone line's own arrival, on owned floor.
                // ENGINE-AUTHORED: LandSandBoat's point stands 2.25 m above
                // the owned floor of La Vaule [S] (0.0 there), beyond the
                // arrival's 1.5 m step, so the point is lowered onto the
                // floor straight below it (within 3 m).
                // A Dynamis entry's point may stand up to the warp arrival's
                // 1.5 m step below its floor (Dynamis - Tavnazia's, 0.79 m),
                // as `warp_network::arrival` takes it at run time.
                let mut point =
                    world_core::warp_network::server_point(*ordinal, at[0], at[1], at[2], rot);
                let step = if bit == Dynamis { 1.5 } else { 0.5 };
                let below = w
                    .ground(
                        Vec2::new(point.position.x, point.position.z),
                        point.position.y + step,
                    )
                    .filter(|g| point.position.y - g.height <= 3. && g.normal.y > 0.7)
                    .ok_or(format!("{name}: the zone line arrival has no floor"))?;
                let lifted = point.position.y - below.height;
                point.position.y = below.height;
                let spawn = world_core::warp_network::arrival(&w, point)
                    .ok_or(format!("{name}: the zone line arrival does not stand"))?;
                (
                    spawn,
                    format!("zone line arrival {at:?} (on the floor {lifted:.2} m below)"),
                )
            }
        };
        let slot = formats::entity_names::zone_slot(u32::from(*ordinal));
        let entities = read(slot as usize, formats::entity_names::MAX_BYTES)?;
        let a = area::convert_with_spawn(
            SourceBinding {
                scene: b.zone,
                area_ordinal: *ordinal,
                entity_slot: slot,
            },
            &entities,
            &names,
            &[],
            &w,
            Some(spawn),
        )?;
        area::verify_sources(&a, &entities, &names)?;
        a.validate_scene(b.zone, &w)?;
        land::validate(&a)?;
        world_core::enemies::builtin()?.validate_area(&a)?;
        let visual = area_presentation::Definition::new(&a, 0, Vec::new())?;
        visual.validate_models(&a, b.creature.as_ref(), Some(&b.character))?;
        println!(
            "PASS {name} ({ordinal}) scene {:016x} spawn {:?} {standing} entity source {:016x}; no actors",
            b.zone,
            spawn.to_array(),
            a.binding().entity_source
        );
        if predecessor_connections.contains(&format!("{:016x}", b.zone)) {
            return Err(format!("Predecessor connections already mention {name}"));
        }
        scenes.push(b.zone);
        staged.push((*name, *stem, raw.clone(), a, visual));
    }

    // 3. The stage.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    for (name, stem, raw, a, visual) in &staged {
        let area_path = out.join(format!("{stem}.area"));
        let presentation = out.join(format!("{stem}.presentation"));
        let bin = out.join(format!("{stem}.bin"));
        area::write(&area_path, a)?;
        if area::read(&area_path)? != *a {
            return Err(format!("Published {name} area differs"));
        }
        area_presentation::write(&presentation, visual)?;
        std::fs::hard_link(raw, &bin).map_err(|e| e.to_string())?;
        rows.push(format!(
            "{name}\t{}\t{}\t-\t{}\t-\t-\t-",
            bin.display(),
            area_path.display(),
            presentation.display()
        ));
    }

    // 4. Connections: predecessor rows unchanged, plus the owned-line links.
    let mut connections = predecessor_connections.clone();
    let mut appended = String::new();
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    if let Some(links) = &links {
        let text = std::fs::read_to_string(links).map_err(|e| e.to_string())?;
        let connections = &mut appended;
        connections.push_str(&format!("# re797/re800: the owned zone lines of {} to their [S] neighbours\n# (bake_zone_lines' candidate rows: an authored plane through each owned\n# trigger, its owned arrival marker).\n", staged.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")));
        let mut n = 0;
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("FFXI_"))
        {
            connections.push_str(line);
            connections.push('\n');
            n += 1;
        }
        println!("links: {n} rows from {}", links.display());
    }
    connections.push_str(&appended);
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?;
    graph.validate_catalog(&scenes)?;
    if links.is_some() {
        // Walking access only (the services, such as Kazham's airship, are
        // the predecessor's): the new areas must be reachable and return,
        // and nothing the predecessor reached may be lost.
        let before = world_host::connections::Graph::parse(predecessor_connections.as_bytes())?
            .inaccessible_from(
                world_host::connections::SANDORIA_CITY,
                &scenes[..scenes.len() - staged.len()],
            )?;
        // re800: `inaccessible_from` links each Cavernous Maw pair whose two
        // areas the catalog holds, so an [S] island (North Gustaberg [S] and
        // Bastok Markets [S]; West Sarutabaruta [S] and Windurst Waters [S])
        // is reached through its maw.
        let missing = graph.inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?;
        // A new area whose only walking links lead to an area reached only
        // by service (the Cloisters of Flames and Tides, beside Ifrit's
        // Cauldron and the Den of Rancor) joins that area's island: it must
        // walk there and back.
        let mut joined = Vec::new();
        for scene in missing.iter().filter(|s| !before.contains(s)) {
            let mut island = false;
            for &area in &before {
                if !graph.inaccessible_from(area, &scenes)?.contains(scene) {
                    island = true;
                    break;
                }
            }
            if !island {
                joined.clear();
                break;
            }
            joined.push(*scene);
        }
        let expected = before.iter().chain(&joined).copied().collect::<Vec<_>>();
        if missing.len() != expected.len() || !missing.iter().all(|s| expected.contains(s)) {
            return Err(format!(
                "Catalog areas lack outward/return access: {missing:x?} (predecessor: {before:x?})"
            ));
        }
        println!(
            "PASS walking access: the new areas reach San d'Oria and back (on foot or through a maw; {} predecessor areas reached only by service, and {} new areas walk to and from them)",
            before.len(),
            joined.len()
        );
    } else {
        println!("WARN no links: the reach check is skipped (zone-line candidate stage)");
    }
    std::fs::write(out.join(CONNECTIONS), &connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join("rank-ten.connections"), &connections).map_err(|e| e.to_string())?;
    // The viewer re-validates the Lightbringer pack against the catalog
    // directory's `jungle.connections`: the same links are appended there.
    let jungle = base.join("jungle.connections");
    if jungle.is_file() {
        let mut text = std::fs::read_to_string(&jungle).map_err(|e| e.to_string())?;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&appended);
        let g = world_host::connections::Graph::parse(text.as_bytes())?;
        g.validate_catalog(&scenes)?;
        std::fs::write(out.join("jungle.connections"), &text).map_err(|e| e.to_string())?;
        println!("PASS jungle.connections: {} walking edges", g.edges().len());
    }
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("WOTG-STAGING.txt"),
        format!(
            "Private Wings of the Goddess access stage (re797, re800), not a published release.\nPredecessor catalog: {}\nPredecessor connections: {}\nLinks: {}\nEvery predecessor row is unchanged (absolute paths). Added: {}. Each has its verified landscape, its owned name-table binding and a spawn at its maw's (or, for a city, its Home Point's) arrival; no actors (field spawns are bake_field_spawns').\nNo profiles were opened.\n",
            catalog.display(),
            connections_path.display(),
            links.as_ref().map_or("-".into(), |l| l.display().to_string()),
            staged.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")
        ),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "PASS WotG stage {}: {} areas / {} walking edges / {} services. No profile changes.",
        out.display(),
        scenes.len(),
        graph.edges().len(),
        graph.services().len()
    );
    Ok(())
}

/// The server facing of a Dynamis entry's arrival (its table row).
fn dynamis_rot(e: &world_core::dynamis::Entry) -> u8 {
    (0..=255u8)
        .find(|r| {
            let h = world_core::warp_network::server_heading(*r);
            (h - e.arrival.heading).abs() < 1e-4
        })
        .unwrap_or(0)
}
