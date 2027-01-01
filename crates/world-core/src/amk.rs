//! A Moogle Kupo d'Etat: the add-on scenario's fourteen missions.
//!
//! Behaviour reference: LandSandBoat's `scripts/missions/amk/*.lua` and
//! `helpers.lua`, its helm, chocobo digging and Outer Horutoto Ruins Cardian
//! scripts (GPL-3.0-or-later; read as a reference, never copied). The data
//! taken from them, re-expressed here: the mission order, each step's zone,
//! speaker and owned event id with its parameters, the key item ids, the
//! digging zones and their spots, the marker sets, the Cardian
//! confrontation's spawn rows and the drop chances (`sql/npc_list.sql` and
//! `sql/mob_spawn_points.sql` for positions; see NOTICE and
//! docs/research/provenance.md).
//!
//! The steps (mission index = LandSandBoat's `xi.mission.id.amk`):
//! - **0 A Moogle Kupo d'Etat:** the Mog House moogle in a Mog House of the
//!   character's own nation, at main job level 10 or more. ENGINE: the
//!   Mog House exposition LandSandBoat also asks for is not kept by the
//!   engine, so it is not asked.
//! - **1 Drenched! It Began with a Raindrop:** the same moogle takes the
//!   Orcish Armor Plate, the Quadav Backscale and the Yagudo Caulk (beastmen
//!   field drops; talking while holding all three hands them over, as the
//!   engine's quests do).
//!   The two Mog House steps are engine text: the room is presentation
//!   (`crate::mog_house`), not the zone the original events 30023 and 30024
//!   are staged in, so they are not played.
//! - **2 Hasten! In a Jam in Jeuno?:** Upper Jeuno's Inconspicuous Door,
//!   10178.
//! - **3 Welcome! To My Decrepit Domicile:** the door takes the Sturdy Metal
//!   Strip (10179), the Piece of Rugged Tree Bark (10180) and the Savory
//!   Lamb Roast (10181) in turn; a talk without the one it waits for plays
//!   its reminder (10186-10188). The three come from mining, logging and
//!   harvesting points (5 % per use in the regions LandSandBoat lists) while
//!   this mission is under way.
//! - **4 Curses! A Horrifically Harrowing Hex:** Shantotto, 506.
//! - **5 An Errand! The Professor's Price:** Shantotto's 508; the Cardians of
//!   Outer Horutoto Ruins drop their suit's orb (LandSandBoat's chance:
//!   three per mille per level, plus 30 for the character, less 10); the
//!   ??? (its 100) spends the orbs held and calls five Cardians for four
//!   orbs, ten for three, fifteen otherwise; defeating them all gives the
//!   Ripe Starfruit and the Peach Coral Key. Shantotto's 507 takes the
//!   starfruit and 5,000 gil on its "pay" answer, then 509; the door's 10182
//!   (its digging zone) completes it.
//! - **6 Shock! Arrant Abuse of Authority:** the door's 10189 names a
//!   digging zone; digging on a rented chocobo within 5 yalms of the day's
//!   spot there finds the Moldy Worm-eaten Chest; the door's 10183 takes it.
//! - **7 Lender Beware! Read the Fine Print:** Sea Serpent Grotto's Shady
//!   Sconce (19, then 22) and Waterfall Basin (20), then the door's 10184.
//! - **8 Rescue! A Moogle's Labor of Love:** Quicksand Caves' Goblin
//!   Geologist (100) names a set of nine of the cave's ???; each gives its
//!   stone; the Geologist then makes them the Navaratna Talisman, and the
//!   Shimmering Circle of the Chamber of Oracles (5) completes the mission.
//! - **9 Roar! A Cat Burglar Bares Her Fangs:** the Shimmering Circle
//!   again, whose owned scene after the battle (6) completes it. ENGINE: the
//!   battle with Nanaa Mihgo is not fought (LandSandBoat's is marked
//!   experimental and not tied to the mission, whose script repeats Lender
//!   Beware!'s steps).
//! - **10 Relief! A Triumphant Return:** the door, 10185.
//! - **11 Joy! Summoned to a Fabulous Fete:** entering Castle Zvahl Baileys
//!   plays 88.
//! - **12 A Challenge! You Could Be a Winner:** the festival's four booths,
//!   each of which gives the kupon the next one asks for. Beaucedine
//!   Glacier's Lonely Evergreen (504, 503, 502, 501) and Goblin Grenadier
//!   (508, 507); one of Xarcabard's three Options (200); Castle Zvahl
//!   Baileys' Shadowy Pillar (100) and Flame of Fate (101); Castle Zvahl
//!   Keep's Ominous Pillar (100), which names one of four moogles, and the
//!   Craggy Pillar he hides at (101-104); then the Throne Room's gate (4).
//!   ENGINE: the treasure game's number is always 0, which is what the
//!   engine answers where the event asks for a digit, so its six map marks
//!   are not placed; the trivia questions are not asked, as they need the
//!   server's reply while the event runs; the Gauntlet of Fortitude has no
//!   clock and no level limit.
//! - **13 Smash! A Malevolent Menace:** the gate again, whose owned scene
//!   after the battle (5) completes the line. ENGINE: the battle with Riko
//!   Kupenreich is not fought (LandSandBoat's is experimental, its mission
//!   script repeats the door's 10185).
//!
//! ENGINE readings, besides the Mog House steps above:
//! - Key items are the retail key items, kept in the quest log's key-item
//!   set (`crate::quest_log`) like the quests' own; the line's place is the
//!   [`Record`].
//! - A step's event answer is read back where it decides something:
//!   Shantotto's 507 (option 1 pays), the ???'s 100 and the Shady Sconce's
//!   19 (any answer but 1 accepts: the owned events leave option 0 for their
//!   "Yes."; LandSandBoat reads 1 there). Another answer restores the
//!   record, the key items and the gil the talk took.
//! - Declining Shantotto's price does not ask for a zone change before the
//!   next talk; the orbs' damage immunities on the called Cardians are not
//!   modelled (only their number follows the orbs); the Cardians are level
//!   40 (LandSandBoat's spawn rows give 1); the orbs and the helm key items
//!   come only while their mission is under way.
//! - The digging spot of mission 7 is drawn on each arrival in the digging
//!   zone, as LandSandBoat draws it on zoning in; the hints are engine text.
//!   A dig needs a ride and Gysahl Greens (one is used per dig, as
//!   LandSandBoat's dig action does) and waits 15 seconds between digs.
//! - LandSandBoat's Quicksand Caves file does not define the ??? list its
//!   mission 9 script reads (`QM_AMK`); the engine reads it as every
//!   `qm_amk` row of `npc_list` in id order (the first at index 1).
//! - The text of the engine's pages is engine text, not the original's.
use crate::quest_log::Ledger;
use glam::Vec3;

/// The zones of the line.
pub const UPPER_JEUNO: u16 = 244;
pub const WINDURST_WALLS: u16 = 239;
pub const OUTER_HORUTOTO_RUINS: u16 = 194;
pub const SEA_SERPENT_GROTTO: u16 = 176;
pub const QUICKSAND_CAVES: u16 = 208;
pub const CHAMBER_OF_ORACLES: u16 = 168;
pub const BEAUCEDINE_GLACIER: u16 = 111;
pub const XARCABARD: u16 = 112;
pub const ZVAHL_BAILEYS: u16 = 161;
pub const ZVAHL_KEEP: u16 = 162;
pub const THRONE_ROOM: u16 = 165;

/// The owned rows the line speaks through (the zones' own name tables;
/// LandSandBoat's ids differ by a row or more in some zones).
pub const INCONSPICUOUS_DOOR: u32 = 0x010f_40ed;
pub const SHANTOTTO: u32 = 0x010e_f01a;
/// Outer Horutoto Ruins' ??? (LandSandBoat's `qm1`, 0x010c21cf).
pub const PLANAR_QM: u32 = 0x010c_21ce;
/// Sea Serpent Grotto's Shady Sconce and Waterfall Basin.
pub const SHADY_SCONCE: u32 = 0x010b_021f;
pub const WATERFALL_BASIN: u32 = 0x010b_0220;
/// Quicksand Caves' Goblin Geologist (LandSandBoat's 0x010d0238).
pub const GOBLIN_GEOLOGIST: u32 = 0x010d_022f;
/// The Chamber of Oracles' Shimmering Circles: the one the engine's Zilart
/// layer places (`zilart_zones::ORACLES_INTERACTABLES`) and the one at
/// LandSandBoat's spot.
pub const SHIMMERING_CIRCLES: [u32; 2] = [0x010a_80b3, 0x010a_80b4];

/// Where the markers stand (engine frame: LandSandBoat's x, -y, z).
pub const PLANAR_QM_AT: Vec3 = Vec3::new(420.0, 11.5, 746.5);
pub const SHADY_SCONCE_AT: Vec3 = Vec3::new(-179.563, -24.093, 274.055);
pub const WATERFALL_BASIN_AT: Vec3 = Vec3::new(104.888, -0.477, -114.185);
pub const GOBLIN_GEOLOGIST_AT: Vec3 = Vec3::new(-737.0, 10.125, -550.0);
pub const SHIMMERING_CIRCLE_AT: Vec3 = Vec3::new(-0.039, -97.124, -306.483);

/// The festival's people and booths (mission 13), undrawn talk targets.
pub const LONELY_EVERGREEN: u32 = 0x0106_f1a6;
pub const GOBLIN_GRENADIER: u32 = 0x0106_f1a8;
pub const OPTIONS: [u32; 3] = [0x0107_0186, 0x0107_0187, 0x0107_0188];
pub const SHADOWY_PILLAR: u32 = 0x010a_1157;
pub const FLAME_OF_FATE: u32 = 0x010a_1158;
pub const OMINOUS_PILLAR: u32 = 0x010a_2143;
pub const CRAGGY_PILLARS: [u32; 4] = [0x010a_2144, 0x010a_2145, 0x010a_2146, 0x010a_2147];
/// The Throne Room's gate (`_4l1`).
pub const THRONE_ROOM_GATE: u32 = 0x010a_50d9;
/// Zone, actor, name and place of each of them (the gate stands already).
/// ENGINE: three of Castle Zvahl Keep's Craggy Pillars (the first, third and
/// fourth) stand in rooms that only the keep's teleporters lead to, which the
/// engine does not run; they stand at the nearest floor that can be walked to.
pub const FESTIVAL: [(u16, u32, &str, Vec3); 12] = [
    (
        BEAUCEDINE_GLACIER,
        LONELY_EVERGREEN,
        "Lonely Evergreen",
        Vec3::new(-161.824, 80.075, 177.869),
    ),
    (
        BEAUCEDINE_GLACIER,
        GOBLIN_GRENADIER,
        "Goblin Grenadier",
        Vec3::new(-26.283, 59.49, -76.64),
    ),
    (
        XARCABARD,
        OPTIONS[0],
        "Option One",
        Vec3::new(126.091, 23.622, -118.026),
    ),
    (
        XARCABARD,
        OPTIONS[1],
        "Option Two",
        Vec3::new(65.95, 23.626, -191.463),
    ),
    (
        XARCABARD,
        OPTIONS[2],
        "Option Three",
        Vec3::new(1.13, 23.18, -103.599),
    ),
    (
        ZVAHL_BAILEYS,
        SHADOWY_PILLAR,
        "Shadowy Pillar",
        Vec3::new(374.128, 12.098, -15.01),
    ),
    (
        ZVAHL_BAILEYS,
        FLAME_OF_FATE,
        "Flame of Fate",
        Vec3::new(-154.893, 23.999, 16.908),
    ),
    (
        ZVAHL_KEEP,
        OMINOUS_PILLAR,
        "Ominous Pillar",
        Vec3::new(-7.0, 1.5, -23.6),
    ),
    (
        ZVAHL_KEEP,
        CRAGGY_PILLARS[0],
        "Craggy Pillar",
        Vec3::new(-208.0, 48.0, -23.5),
    ),
    (
        ZVAHL_KEEP,
        CRAGGY_PILLARS[1],
        "Craggy Pillar",
        Vec3::new(-448.0, 68.0, -11.5),
    ),
    (
        ZVAHL_KEEP,
        CRAGGY_PILLARS[2],
        "Craggy Pillar",
        Vec3::new(-307.5, 48.0, -65.5),
    ),
    (
        ZVAHL_KEEP,
        CRAGGY_PILLARS[3],
        "Craggy Pillar",
        Vec3::new(-292.5, 48.0, 25.5),
    ),
];
/// The moogle behind each Craggy Pillar, by the number the Ominous Pillar's
/// event gives him.
const COHORTS: [i32; 4] = [1, 3, 2, 0];

/// The retail key items of the line (LandSandBoat's `xi.ki`), kept in the
/// quest log's key-item set.
pub const PEACH_CORAL_KEY: u16 = 1131;
pub const STURDY_METAL_STRIP: u16 = 1136;
pub const PIECE_OF_RUGGED_TREE_BARK: u16 = 1137;
pub const SAVORY_LAMB_ROAST: u16 = 1138;
pub const ORB_OF_SWORDS: u16 = 1139;
pub const ORB_OF_CUPS: u16 = 1140;
pub const ORB_OF_BATONS: u16 = 1141;
pub const ORB_OF_COINS: u16 = 1142;
pub const RIPE_STARFRUIT: u16 = 1143;
pub const MOLDY_WORM_EATEN_CHEST: u16 = 1144;
/// The nine stones, Surya to Ketu (1145-1153).
pub const STONE_OF_SURYA: u16 = 1145;
pub const STONES: u16 = 9;
pub const NAVARATNA_TALISMAN: u16 = 1158;
/// The festival's kupons, in the order they are earned, and the treasure
/// game's prize.
pub const TRIVIA_CHALLENGE_KUPON: u16 = 1154;
pub const GAUNTLET_CHALLENGE_KUPON: u16 = 1155;
pub const FESTIVAL_SOUVENIR_KUPON: u16 = 1156;
pub const POCKET_MOGBOMB: u16 = 1157;
pub const MEGA_BONANZA_KUPON: u16 = 1159;
/// The Map of the Northlands Area, which the treasure game's events name.
const NORTHLANDS_MAP: i32 = 390;
pub const ORBS: [u16; 4] = [ORB_OF_SWORDS, ORB_OF_CUPS, ORB_OF_BATONS, ORB_OF_COINS];
/// Every key item the line gives (the census and the journal).
pub const KEY_ITEMS: [u16; 25] = [
    PEACH_CORAL_KEY,
    STURDY_METAL_STRIP,
    PIECE_OF_RUGGED_TREE_BARK,
    SAVORY_LAMB_ROAST,
    ORB_OF_SWORDS,
    ORB_OF_CUPS,
    ORB_OF_BATONS,
    ORB_OF_COINS,
    RIPE_STARFRUIT,
    MOLDY_WORM_EATEN_CHEST,
    STONE_OF_SURYA,
    STONE_OF_SURYA + 1,
    STONE_OF_SURYA + 2,
    STONE_OF_SURYA + 3,
    STONE_OF_SURYA + 4,
    STONE_OF_SURYA + 5,
    STONE_OF_SURYA + 6,
    STONE_OF_SURYA + 7,
    STONE_OF_SURYA + 8,
    NAVARATNA_TALISMAN,
    TRIVIA_CHALLENGE_KUPON,
    GAUNTLET_CHALLENGE_KUPON,
    FESTIVAL_SOUVENIR_KUPON,
    POCKET_MOGBOMB,
    MEGA_BONANZA_KUPON,
];

/// The missions (LandSandBoat's mission script titles).
pub const MISSIONS: [&str; 14] = [
    "A Moogle Kupo d'Etat",
    "Drenched! It Began with a Raindrop",
    "Hasten! In a Jam in Jeuno?",
    "Welcome! To My Decrepit Domicile",
    "Curses! A Horrifically Harrowing Hex",
    "An Errand! The Professor's Price",
    "Shock! Arrant Abuse of Authority",
    "Lender Beware! Read the Fine Print",
    "Rescue! A Moogle's Labor of Love",
    "Roar! A Cat Burglar Bares Her Fangs",
    "Relief! A Triumphant Return",
    "Joy! Summoned to a Fabulous Fete",
    "A Challenge! You Could Be a Winner",
    "Smash! A Malevolent Menace",
];
pub const LINE: &str = "A Moogle Kupo d'Etat";
/// The line is complete: every mission is done.
pub const STOP: u8 = MISSIONS.len() as u8;
/// Where the line stopped in builds before the last five missions.
const OLD_STOP: u8 = 9;

/// Mission indices.
pub const KUPO_DETAT: u8 = 0;
pub const DRENCHED: u8 = 1;
pub const HASTEN: u8 = 2;
pub const WELCOME: u8 = 3;
pub const CURSES: u8 = 4;
pub const ERRAND: u8 = 5;
pub const SHOCK: u8 = 6;
pub const LENDER: u8 = 7;
pub const RESCUE: u8 = 8;
pub const ROAR: u8 = 9;
pub const RELIEF: u8 = 10;
pub const JOY: u8 = 11;
pub const CHALLENGE: u8 = 12;
pub const SMASH: u8 = 13;

/// The level the first mission asks for (main job).
pub const LEVEL: u8 = 10;
/// Shantotto's fee.
pub const FEE: u32 = 5000;
/// The beastmen drops mission 2 takes.
pub const DRENCHED_ITEMS: [crate::inventory::Item; 3] = [
    crate::inventory::Item::OrcArmorPlate,
    crate::inventory::Item::QuadavBackscale,
    crate::inventory::Item::YagudoCaulk,
];
/// The chance in percent a helm use finds its key item (LandSandBoat's
/// `amkChance`).
pub const HELM_CHANCE: u64 = 5;
/// The conquest regions whose helm points give the key items
/// (LandSandBoat's `validRegions`: Ronfaure to Elshimo Uplands, the four
/// cities' regions and Dynamis; `field_drops::region`).
pub fn helm_region(region: u8) -> bool {
    matches!(region, 0..=15 | 19..=23)
}

/// The Cardian confrontation: how far the character may stray from the
/// ??? (LandSandBoat's `distanceLimit`, yalms = engine metres).
pub const FIGHT_REACH: f32 = 35.0;
/// The digging radius (LandSandBoat: within 5 yalms of the spot).
pub const DIG_REACH: f32 = 5.0;
/// Ticks between two digs (LandSandBoat's 15 s at digging rank 0).
pub const DIG_WAIT: u64 = 15 * 60;
/// Gysahl Greens (the crafting satchel's item 4545).
pub const GYSAHL_GREENS: u16 = 4545;

/// Mission 7's digging zones: (zone, the door event's zone parameter,
/// LandSandBoat's spots as x, z).
pub type DigSite = (u16, i32, &'static [(f32, f32)]);
pub const DIG_SITES: [DigSite; 13] = [
    (
        102,
        0,
        &[
            (614.670, -427.080),
            (-310.800, 47.260),
            (-351.320, -167.000),
            (-208.850, -43.290),
            (-698.450, 209.590),
            (-197.040, 275.560),
            (489.060, 472.610),
            (528.760, -433.580),
            (-191.890, -472.910),
            (107.780, -575.280),
        ],
    ),
    (
        103,
        1,
        &[
            (-718.320, 131.920),
            (201.800, -70.300),
            (-261.660, 154.590),
            (-514.010, 125.600),
            (-386.190, 317.570),
            (615.06, 124.010),
            (662.250, -68.980),
            (-80.900, 181.840),
        ],
    ),
    (
        104,
        2,
        &[
            (514.850, 320.160),
            (-273.420, 207.460),
            (-242.710, -68.550),
            (-275.370, -157.800),
            (114.150, 476.240),
            (117.450, -207.740),
            (258.960, 504.140),
            (591.460, 230.220),
        ],
    ),
    (
        108,
        3,
        &[
            (-424.130, 300.000),
            (-463.780, -112.270),
            (-250.490, 569.500),
            (-190.000, -190.000),
            (-115.810, -640.600),
            (473.570, 565.430),
            (469.660, 170.000),
            (36.570, 477.320),
            (62.150, -549.440),
            (246.900, 634.040),
        ],
    ),
    (
        109,
        4,
        &[
            (620.090, 228.850),
            (488.390, 400.000),
            (219.090, 144.480),
            (185.250, 67.920),
            (-22.820, 341.160),
            (-169.300, 123.150),
            (-362.290, 512.750),
            (-394.710, -230.800),
            (422.530, -301.460),
        ],
    ),
    (
        117,
        5,
        &[
            (0.000, 565.630),
            (0.000, -163.160),
            (-42.080, -398.800),
            (-423.860, -185.390),
            (-205.620, 542.280),
            (80.820, 121.230),
            (267.400, 78.200),
            (115.480, -206.400),
            (290.840, -344.020),
            (-369.270, 390.010),
            (-197.830, -153.650),
            (-306.550, 265.430),
        ],
    ),
    (
        118,
        6,
        &[
            (-241.800, -271.150),
            (-444.840, -263.150),
            (-332.890, 246.850),
            (-313.480, -107.170),
            (392.490, 314.650),
            (392.970, 157.610),
            (-32.940, 251.870),
            (-275.140, -258.90),
            (426.50, -231.660),
        ],
    ),
    (
        119,
        7,
        &[
            (528.210, 632.550),
            (189.600, -490.170),
            (650.320, -349.700),
            (631.820, 133.470),
            (-470.700, -29.390),
            (-516.070, 306.270),
            (112.600, 555.390),
            (-465.640, -296.50),
            (164.510, 165.470),
        ],
    ),
    (
        121,
        8,
        &[
            (-439.047, 122.349),
            (-343.491, 133.725),
            (-177.383, -279.362),
            (13.719, 88.664),
            (20.483, -146.541),
            (236.046, -273.312),
            (275.428, 159.460),
        ],
    ),
    (
        123,
        9,
        &[
            (-555.544, -80.067),
            (-438.777, -388.825),
            (-402.770, -259.826),
            (-201.421, -438.868),
            (294.342, 211.039),
            (122.505, 432.139),
            (-122.441, 444.200),
            (-130.948, 203.126),
        ],
    ),
    (
        124,
        10,
        &[
            (-2.428, -359.037),
            (-397.683, -260.857),
            (-255.970, -123.890),
            (-385.761, -383.388),
            (186.28, -187.310),
            (-83.513, 224.256),
            (-231.969, -144.198),
        ],
    ),
    (
        125,
        11,
        &[
            (-811.000, -396.380),
            (-637.710, -676.310),
            (-429.9, -33.000),
            (-165.390, -172.490),
            (90.920, 50.630),
            (567.740, 230.710),
            (571.580, -10.900),
            (674.245, 46.084),
            (-3.805, 348.229),
            (334.699, 105.761),
        ],
    ),
    (
        114,
        12,
        &[
            (-309.358, 49.217),
            (419.165, 38.675),
            (368.639, -208.379),
            (37.012, -393.275),
            (-197.142, 285.642),
            (20.214, 73.494),
            (-189.196, 32.195),
            (85.507, 313.316),
            (469.810, 222.405),
            (-215.823, -181.996),
        ],
    ),
];

/// Mission 9's ten marker sets: the indices (1-based) into [`MARKERS`] of
/// the nine ??? that hold the stones, in stone order (Surya first).
pub const MARKER_SETS: [[u8; 9]; 10] = [
    [1, 2, 5, 7, 8, 11, 14, 19, 20],
    [3, 4, 6, 9, 11, 13, 16, 17, 18],
    [2, 6, 7, 8, 10, 12, 15, 19, 20],
    [1, 3, 4, 5, 8, 9, 10, 17, 18],
    [2, 4, 7, 11, 12, 13, 15, 16, 20],
    [1, 3, 5, 6, 8, 9, 14, 18, 19],
    [2, 5, 7, 10, 11, 12, 15, 16, 17],
    [1, 3, 4, 6, 8, 13, 14, 17, 20],
    [2, 4, 7, 9, 10, 11, 16, 18, 19],
    [3, 5, 6, 12, 13, 14, 15, 18, 20],
];

/// Mission 9's twenty ??? of Quicksand Caves (the `qm_amk` rows of
/// LandSandBoat's `npc_list` in id order; engine frame). Their owned rows:
/// LandSandBoat's 0x010d0239 onward sit nine rows lower in this client's
/// name table (as the Goblin Geologist does: 0x010d0238 there, 0x010d022f
/// here), each a "???"; the first, LandSandBoat's 0x010d01e4, takes the
/// "???" row 0x010d01dc (ENGINE: the nearest "???" row below it).
pub const MARKERS: [(u32, Vec3); 20] = [
    (0x010d_01dc, Vec3::new(813.777, 11.013, -732.788)),
    (0x010d_0230, Vec3::new(-345.0, -0.5, 826.0)),
    (0x010d_0231, Vec3::new(76.0, -0.02, -27.0)),
    (0x010d_0232, Vec3::new(-60.0, -1.278, -169.0)),
    (0x010d_0233, Vec3::new(-181.0, -7.625, -107.0)),
    (0x010d_0234, Vec3::new(816.0, -1.502, -568.0)),
    (0x010d_0235, Vec3::new(548.0, -17.314, -946.0)),
    (0x010d_0236, Vec3::new(272.0, -1.962, 24.0)),
    (0x010d_0237, Vec3::new(101.0, 0.0, -100.0)),
    (0x010d_0238, Vec3::new(-21.0, 0.0, -18.0)),
    (0x010d_0239, Vec3::new(-211.0, -10.341, -129.0)),
    (0x010d_023a, Vec3::new(-108.0, -1.053, -170.0)),
    (0x010d_023b, Vec3::new(-142.0, -1.252, -271.0)),
    (0x010d_023c, Vec3::new(-65.0, -1.413, -270.0)),
    (0x010d_023d, Vec3::new(631.0, -0.187, -419.0)),
    (0x010d_023e, Vec3::new(862.0, 8.5, -415.0)),
    (0x010d_023f, Vec3::new(613.0, -8.981, -537.0)),
    (0x010d_0240, Vec3::new(770.0, -0.46, -668.0)),
    (0x010d_0242, Vec3::new(495.0, -1.729, -834.0)),
    (0x010d_0243, Vec3::new(780.0, 15.326, -750.0)),
];

/// Whether `id` of `zone` is one of the line's undrawn markers (the ???,
/// sconce, basin, geologist and circle the authority places). They are
/// session actors: the area's presentation sidecar does not bind them.
pub fn placed_marker(zone: u16, id: u32) -> bool {
    match zone {
        OUTER_HORUTOTO_RUINS => id == PLANAR_QM,
        SEA_SERPENT_GROTTO => id == SHADY_SCONCE || id == WATERFALL_BASIN,
        QUICKSAND_CAVES => id == GOBLIN_GEOLOGIST || marker_index(id).is_some(),
        CHAMBER_OF_ORACLES => id == SHIMMERING_CIRCLES[1],
        _ => FESTIVAL.iter().any(|(z, i, ..)| (*z, *i) == (zone, id)),
    }
}

/// The 1-based index of `actor` among the ??? of mission 9.
pub fn marker_index(actor: u32) -> Option<u8> {
    MARKERS
        .iter()
        .position(|(id, _)| *id == actor)
        .map(|i| i as u8 + 1)
}

/// The Cardian confrontation's monsters (LandSandBoat's `Custom_Cardian`
/// spawn rows 17572204-17572218 of Outer Horutoto Ruins,
/// `content/lsb/quest-spawns.tsv`, caller `amk:5`). They are not rows of
/// this client's name table; the viewer draws them with the area's own
/// Cardian rig (their look, 431, is the field Cardians').
pub const CARDIAN_FIRST: u32 = 17_572_204;
pub const CARDIANS: u32 = 15;

/// The position of `id` among the confrontation's Cardians.
pub fn cardian(id: u32) -> Option<u32> {
    (CARDIAN_FIRST..CARDIAN_FIRST + CARDIANS)
        .contains(&id)
        .then(|| id - CARDIAN_FIRST)
}

/// The suit's orb a field Cardian of Outer Horutoto Ruins drops ("Five of
/// Swords" the Orb of Swords, ...).
pub fn suit_orb(name: &str) -> Option<u16> {
    match name.rsplit_once(" of ")?.1 {
        "Swords" => Some(ORB_OF_SWORDS),
        "Cups" => Some(ORB_OF_CUPS),
        "Batons" => Some(ORB_OF_BATONS),
        "Coins" => Some(ORB_OF_COINS),
        _ => None,
    }
}

/// How many Cardians the ??? calls for `orbs` orbs spent (LandSandBoat:
/// five for four, ten for three, fifteen otherwise).
pub fn cardians_for(orbs: usize) -> u8 {
    match orbs {
        4 => 5,
        3 => 10,
        _ => 15,
    }
}

/// The open Cardian confrontation (session only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fight {
    /// How many Cardians it calls (the first of [`CARDIAN_FIRST`] onward).
    pub count: u8,
    /// One bit per Cardian defeated.
    pub defeated: u16,
    /// Won or lost: the Cardians leave once nothing fights.
    pub ended: bool,
}
impl Fight {
    pub fn new(count: u8) -> Self {
        Self {
            count,
            ..Self::default()
        }
    }
    /// Whether Cardian `index` stands.
    pub fn up(&self, index: u32) -> bool {
        !self.ended && index < u32::from(self.count) && self.defeated >> index & 1 == 0
    }
    /// Cardian `index` defeated: `true` when it was the last.
    pub fn defeat(&mut self, index: u32) -> bool {
        if !self.up(index) {
            return false;
        }
        self.defeated |= 1 << index;
        self.defeated.count_ones() >= u32::from(self.count)
    }
}

/// A line of the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// A mission completed (its index).
    Completed(u8),
    /// A key item obtained.
    Obtained(u16),
    /// A key item handed over.
    Handed(u16),
    /// Engine text.
    Text(&'static str),
}
impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Completed(m) => format!(
                "{LINE}: {} complete.",
                MISSIONS.get(usize::from(m)).copied().unwrap_or(LINE)
            ),
            Self::Obtained(k) => {
                format!("Obtained key item: {}.", crate::quest_log::key_item_name(k))
            }
            Self::Handed(k) => format!("You hand over the {}.", crate::quest_log::key_item_name(k)),
            Self::Text(t) => t.to_owned(),
        }
    }
}

/// Engine text (ENGINE-AUTHORED).
pub mod text {
    pub const MOOGLE_KUPO: &str = "Your moogle wrings its paws: something is very wrong at home in Jeuno, kupo. It begs you to help.";
    pub const MOOGLE_DRENCHED: &str = "Your moogle takes the Orcish armor plate, the Quadav backscale and the Yagudo caulk to patch the leaking roof, kupo.";
    pub const MOOGLE_WAITS: &str = "Your moogle needs an Orcish armor plate, a Quadav backscale and a block of Yagudo caulk to stop the leak, kupo.";
    pub const NO_ORBS: &str = "Nothing stirs. Perhaps one of the Cardians' orbs would wake it.";
    pub const STARFRUIT_HELD: &str = "Nothing stirs while you carry the ripe starfruit.";
    pub const FIGHT_WON: &str = "The last Cardian falls.";
    pub const FIGHT_LOST: &str = "The Cardians vanish. The orbs are spent.";
    pub const FEE_SHORT: &str = "Shantotto wants her 5,000 gil in advance.";
    pub const NOTHING: &str = "You find nothing out of the ordinary.";
    pub const TALISMAN_HELD: &str = "The Goblin Geologist reminds you that the Navaratna Talisman opens the way in the Chamber of Oracles.";
    pub const PRIZE_HELD: &str =
        "The Goblin Grenadier waves you off to the Lonely Evergreen with your prize.";
    pub const DIG_NOTHING: &str = "You dig, but find nothing.";
    pub const DIG_FOUND: &str = "Your chocobo digs up something your moogle hid here.";
    pub const DIG_NO_RIDE: &str = "Only a chocobo can dig.";
    pub const DIG_NO_GREENS: &str = "You have no Gysahl Greens.";
    pub const DIG_WAIT: &str = "You must wait longer to dig again.";
}

/// What a talk, a dig or a fight's end does: the owned event (in `zone`;
/// `event` 0 plays none), the battle-log lines and what it takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beat {
    pub zone: u16,
    pub event: u16,
    pub params: Option<[i32; 8]>,
    pub log: Vec<Log>,
    /// The talk took the three beastmen drops.
    pub items: bool,
    /// Gil the talk took.
    pub gil: u32,
    /// The event's answer settles the talk: these answers keep it.
    pub keeps: Option<crate::event_answer::Keeps>,
    /// A Cardian confrontation opens with this many Cardians.
    pub fight: Option<u8>,
}
impl Beat {
    fn event(zone: u16, event: u16, params: Option<[i32; 8]>) -> Self {
        Self {
            zone,
            event,
            params,
            ..Self::default()
        }
    }
    fn text(zone: u16, line: &'static str) -> Self {
        Self {
            zone,
            log: vec![Log::Text(line)],
            ..Self::default()
        }
    }
    fn with(mut self, log: Log) -> Self {
        self.log.push(log);
        self
    }
}

/// Up to eight parameters.
fn params(p: &[i32]) -> Option<[i32; 8]> {
    let mut out = [0; 8];
    out[..p.len()].copy_from_slice(p);
    Some(out)
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"AMK1";

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"amk-v2:missions-0-14:stop-14:status:dig-zone-1-13:marker-set-1-10:keys-in-quest-log",
    )
}
/// The rules of the builds whose line stopped at mission 10: the same bytes.
fn old_identity() -> u64 {
    crate::area::fingerprint(
        b"amk-v1:missions-0-14:stop-9:status:dig-zone-1-13:marker-set-1-10:keys-in-quest-log",
    )
}

/// The character's place on the line (kept beside the save,
/// `world_host::amk`). A default record has not begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// Missions completed: the current mission's index.
    mission: u8,
    /// The current mission's status (LandSandBoat's mission status; for
    /// mission 9 its `progress` variable).
    status: u8,
    /// Mission 7's digging zone: 1 + its index in [`DIG_SITES`] (0: none
    /// drawn yet).
    dig_zone: u8,
    /// Mission 9's marker set: 1 + its index in [`MARKER_SETS`] (0: none).
    /// In mission 13, 1 + the number of the moogle the Ominous Pillar names.
    marker_set: u8,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The current mission's index (missions completed).
    pub fn mission(self) -> u8 {
        self.mission
    }
    pub fn status(self) -> u8 {
        self.status
    }
    /// Whether mission `m` is complete.
    pub fn completed(self, m: u8) -> bool {
        self.mission > m
    }
    /// Mission 7's digging zone, once drawn.
    pub fn dig_site(self) -> Option<&'static DigSite> {
        DIG_SITES.get(usize::from(self.dig_zone.checked_sub(1)?))
    }
    /// Mission 9's marker set, once drawn.
    pub fn marker_set(self) -> Option<&'static [u8; 9]> {
        MARKER_SETS.get(usize::from(self.marker_set.checked_sub(1)?))
    }
    fn complete(&mut self) -> Log {
        let done = self.mission;
        self.mission += 1;
        self.status = 0;
        Log::Completed(done)
    }
    fn max_status(mission: u8) -> u8 {
        match mission {
            WELCOME | LENDER => 2,
            ERRAND | RESCUE => 1,
            CHALLENGE => 8,
            _ => 0,
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.mission > STOP
            || self.status > Self::max_status(self.mission)
            || usize::from(self.dig_zone) > DIG_SITES.len()
            || usize::from(self.marker_set) > MARKER_SETS.len()
        {
            return Err("Invalid A Moogle Kupo d'Etat record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.mission;
        b[13] = self.status;
        b[14] = self.dig_zone;
        b[15] = self.marker_set;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid A Moogle Kupo d'Etat record extent")?;
        let rules = u64::from_le_bytes(b[4..12].try_into().unwrap());
        let old = rules == old_identity() && b[12] <= OLD_STOP;
        if &b[..4] != MAGIC || rules != identity() && !old {
            return Err("Invalid A Moogle Kupo d'Etat record rules/header".into());
        }
        let out = Self {
            mission: b[12],
            status: b[13],
            dig_zone: b[14],
            marker_set: b[15],
        };
        out.validate()?;
        Ok(out)
    }

    /// The Mog House moogle (missions 1 and 2): `home` the character is in
    /// a Mog House of its own nation, `level` its main job level, `items`
    /// it holds the three beastmen drops.
    pub fn moogle(&mut self, home: bool, level: u8, items: bool) -> Option<Beat> {
        if !home {
            return None;
        }
        match self.mission {
            KUPO_DETAT if level >= LEVEL => {
                let done = self.complete();
                Some(Beat::text(0, text::MOOGLE_KUPO).with(done))
            }
            DRENCHED if items => {
                let done = self.complete();
                Some(Beat {
                    items: true,
                    ..Beat::text(0, text::MOOGLE_DRENCHED).with(done)
                })
            }
            DRENCHED => Some(Beat::text(0, text::MOOGLE_WAITS)),
            _ => None,
        }
    }

    /// Upper Jeuno's Inconspicuous Door. `roll` draws mission 7's digging
    /// zone the first time it is needed.
    pub fn door(&mut self, keys: &mut Ledger, roll: u64) -> Option<Beat> {
        let ev = |e: u16, p: Option<[i32; 8]>| Beat::event(UPPER_JEUNO, e, p);
        match (self.mission, self.status) {
            (HASTEN, _) => {
                let done = self.complete();
                Some(ev(10178, None).with(done))
            }
            (WELCOME, s) => {
                let (key, event, reminder) = [
                    (STURDY_METAL_STRIP, 10179, 10186),
                    (PIECE_OF_RUGGED_TREE_BARK, 10180, 10187),
                    (SAVORY_LAMB_ROAST, 10181, 10188),
                ][usize::from(s)];
                if !keys.spend_key(key) {
                    return Some(ev(reminder, None));
                }
                let mut beat = ev(event, None).with(Log::Handed(key));
                if s == 2 {
                    beat = beat.with(self.complete());
                } else {
                    self.status += 1;
                }
                Some(beat)
            }
            (ERRAND, 1) => {
                let zone = self.draw_dig_zone(roll);
                let done = self.complete();
                Some(ev(10182, params(&[zone])).with(done))
            }
            (SHOCK, _) if keys.spend_key(MOLDY_WORM_EATEN_CHEST) => {
                let done = self.complete();
                Some(
                    ev(10183, None)
                        .with(Log::Handed(MOLDY_WORM_EATEN_CHEST))
                        .with(done),
                )
            }
            (SHOCK, _) => {
                let zone = self.draw_dig_zone(roll);
                Some(ev(10189, params(&[zone])))
            }
            (LENDER, 2) => {
                let done = self.complete();
                Some(ev(10184, None).with(done))
            }
            (RELIEF, _) => {
                let done = self.complete();
                Some(ev(10185, None).with(done))
            }
            _ => None,
        }
    }

    /// The digging zone's door parameter, drawn once.
    fn draw_dig_zone(&mut self, roll: u64) -> i32 {
        if self.dig_site().is_none() {
            self.dig_zone = 1 + (roll % DIG_SITES.len() as u64) as u8;
        }
        self.dig_site().map_or(0, |s| s.1)
    }

    /// Shantotto in Windurst Walls (missions 5 and 6). `gil` the gil held.
    pub fn shantotto(&mut self, keys: &mut Ledger, gil: u32) -> Option<Beat> {
        let ev = |e: u16, p: Option<[i32; 8]>| Beat::event(WINDURST_WALLS, e, p);
        match (self.mission, self.status) {
            (CURSES, _) => {
                let done = self.complete();
                Some(ev(506, None).with(done))
            }
            (ERRAND, 0) if !keys.has_key(RIPE_STARFRUIT) => Some(ev(508, None)),
            (ERRAND, 0) => {
                let short = i32::from(gil < FEE);
                let mut beat = ev(507, params(&[0, gil as i32, short]));
                if gil < FEE {
                    return Some(beat.with(Log::Text(text::FEE_SHORT)));
                }
                keys.spend_key(RIPE_STARFRUIT);
                self.status = 1;
                beat.gil = FEE;
                beat.keeps = Some(crate::event_answer::Keeps::Is(1));
                Some(beat.with(Log::Handed(RIPE_STARFRUIT)))
            }
            (ERRAND, 1) => Some(ev(509, None)),
            _ => None,
        }
    }

    /// Outer Horutoto Ruins' ??? (mission 6): the orbs held are spent and
    /// the confrontation opens.
    pub fn planar_qm(&mut self, keys: &mut Ledger) -> Option<Beat> {
        if (self.mission, self.status) != (ERRAND, 0) {
            return None;
        }
        if keys.has_key(RIPE_STARFRUIT) {
            return Some(Beat::text(OUTER_HORUTOTO_RUINS, text::STARFRUIT_HELD));
        }
        let held: Vec<u16> = ORBS.into_iter().filter(|o| keys.has_key(*o)).collect();
        if held.is_empty() {
            return Some(Beat::text(OUTER_HORUTOTO_RUINS, text::NO_ORBS));
        }
        let mut beat = Beat::event(OUTER_HORUTOTO_RUINS, 100, None);
        for o in &held {
            keys.spend_key(*o);
            beat.log.push(Log::Handed(*o));
        }
        beat.fight = Some(cardians_for(held.len()));
        beat.keeps = Some(crate::event_answer::Keeps::IsNot(1));
        Some(beat)
    }

    /// The confrontation won: the Ripe Starfruit and the Peach Coral Key.
    pub fn fight_won(&mut self, keys: &mut Ledger) -> Option<Beat> {
        if (self.mission, self.status) != (ERRAND, 0) {
            return None;
        }
        let mut beat = Beat::text(OUTER_HORUTOTO_RUINS, text::FIGHT_WON);
        for k in [RIPE_STARFRUIT, PEACH_CORAL_KEY] {
            if keys.give_key(k) {
                beat.log.push(Log::Obtained(k));
            }
        }
        Some(beat)
    }

    /// A field Cardian of Outer Horutoto Ruins defeated (mission 6): its
    /// suit's orb, at LandSandBoat's chance (`roll` 1-1000 against three per
    /// level plus 20, the character alone).
    pub fn cardian_drop(&self, keys: &mut Ledger, orb: u16, level: u8, roll: u64) -> Option<Log> {
        if (self.mission, self.status) != (ERRAND, 0) || keys.has_key(RIPE_STARFRUIT) {
            return None;
        }
        let chance = 3 * u64::from(level) + 30 - 10;
        (roll < chance && keys.give_key(orb)).then_some(Log::Obtained(orb))
    }

    /// A helm point used (mission 4): its kind's key item, 5 % of the time
    /// (`roll` 0-99) in the listed regions.
    pub fn helm(
        &self,
        keys: &mut Ledger,
        kind: crate::helm::Kind,
        region: u8,
        roll: u64,
    ) -> Option<Log> {
        use crate::helm::Kind;
        if self.mission != WELCOME || !helm_region(region) || roll >= HELM_CHANCE {
            return None;
        }
        let key = match kind {
            Kind::Mining => STURDY_METAL_STRIP,
            Kind::Logging => PIECE_OF_RUGGED_TREE_BARK,
            Kind::Harvesting => SAVORY_LAMB_ROAST,
            Kind::Excavation => return None,
        };
        keys.give_key(key).then_some(Log::Obtained(key))
    }

    /// Mission 7's dig: `zone` and the character's `at` (engine frame);
    /// `spot` the arrival's drawn spot of the digging zone.
    pub fn dig(&self, keys: &mut Ledger, zone: u16, at: Vec3, spot: usize) -> Vec<Log> {
        let Some((site, _, spots)) = self.dig_site().copied() else {
            return vec![Log::Text(text::DIG_NOTHING)];
        };
        if self.mission != SHOCK || keys.has_key(MOLDY_WORM_EATEN_CHEST) || zone != site {
            return vec![Log::Text(text::DIG_NOTHING)];
        }
        let (x, z) = spots[spot % spots.len()];
        let (dx, dz) = (x - at.x, z - at.z);
        let distance = (dx * dx + dz * dz).sqrt();
        if distance < DIG_REACH {
            keys.give_key(MOLDY_WORM_EATEN_CHEST);
            return vec![
                Log::Text(text::DIG_FOUND),
                Log::Obtained(MOLDY_WORM_EATEN_CHEST),
            ];
        }
        let mut out = vec![Log::Text(lead(dx, dz))];
        if let Some(hint) = hint(distance) {
            out.push(Log::Text(hint));
        }
        out
    }

    /// Sea Serpent Grotto's Shady Sconce (mission 8).
    pub fn shady_sconce(&mut self) -> Option<Beat> {
        match (self.mission, self.status) {
            (LENDER, 0) => {
                self.status = 1;
                Some(Beat {
                    keeps: Some(crate::event_answer::Keeps::IsNot(1)),
                    ..Beat::event(SEA_SERPENT_GROTTO, 19, params(&[176]))
                })
            }
            (LENDER, 1) => Some(Beat::event(SEA_SERPENT_GROTTO, 22, None)),
            _ => None,
        }
    }

    /// Sea Serpent Grotto's Waterfall Basin (mission 8).
    pub fn waterfall_basin(&mut self) -> Option<Beat> {
        if (self.mission, self.status) != (LENDER, 1) {
            return None;
        }
        self.status = 2;
        Some(Beat::event(SEA_SERPENT_GROTTO, 20, None))
    }

    fn all_stones(keys: &Ledger) -> bool {
        (0..STONES).all(|i| keys.has_key(STONE_OF_SURYA + i))
    }

    /// Quicksand Caves' Goblin Geologist (mission 9): `map` the Map of the
    /// Quicksand Caves is held; `roll` draws the marker set.
    pub fn geologist(&mut self, keys: &mut Ledger, map: bool, roll: u64) -> Option<Beat> {
        if self.mission != RESCUE {
            return None;
        }
        let map = i32::from(map);
        if keys.has_key(NAVARATNA_TALISMAN) {
            return Some(Beat::text(QUICKSAND_CAVES, text::TALISMAN_HELD));
        }
        if self.marker_set().is_none() {
            self.marker_set = 1 + (roll % MARKER_SETS.len() as u64) as u8;
        }
        let set = i32::from(self.marker_set);
        let ev = |p: [i32; 3]| Beat::event(QUICKSAND_CAVES, 100, params(&p));
        if self.status == 0 {
            self.status = 1;
            return Some(ev([0, map, set]));
        }
        if !Self::all_stones(keys) {
            return Some(ev([2, map, set]));
        }
        let mut beat = ev([1, map, 0]);
        for i in 0..STONES {
            keys.spend_key(STONE_OF_SURYA + i);
        }
        beat.log.push(Log::Text("You hand over the nine stones."));
        self.marker_set = 0;
        keys.give_key(NAVARATNA_TALISMAN);
        Some(beat.with(Log::Obtained(NAVARATNA_TALISMAN)))
    }

    /// One of mission 9's ??? (`index` 1-20): its stone when it is in the
    /// set.
    pub fn marker(&self, keys: &mut Ledger, index: u8) -> Option<Beat> {
        if self.mission != RESCUE || keys.has_key(NAVARATNA_TALISMAN) {
            return None;
        }
        let stone = self
            .marker_set()
            .filter(|_| self.status == 1)
            .and_then(|set| set.iter().position(|i| *i == index))
            .map(|n| STONE_OF_SURYA + n as u16);
        match stone {
            Some(k) if keys.give_key(k) => {
                Some(Beat::text(QUICKSAND_CAVES, "").with(Log::Obtained(k)))
            }
            _ => Some(Beat::text(QUICKSAND_CAVES, text::NOTHING)),
        }
    }

    /// The Chamber of Oracles' Shimmering Circle: 5 completes mission 9 with
    /// the talisman, 6 mission 10.
    pub fn shimmering_circle(&mut self, keys: &Ledger) -> Option<Beat> {
        let event = match self.mission {
            RESCUE if keys.has_key(NAVARATNA_TALISMAN) => 5,
            ROAR => 6,
            _ => return None,
        };
        let done = self.complete();
        Some(Beat::event(CHAMBER_OF_ORACLES, event, None).with(done))
    }

    /// Arriving in `zone`: the festival's opening in Castle Zvahl Baileys
    /// (mission 12).
    pub fn arrive(&mut self, zone: u16) -> Option<Beat> {
        if (self.mission, zone) != (JOY, ZVAHL_BAILEYS) {
            return None;
        }
        let done = self.complete();
        Some(Beat::event(zone, 88, None).with(done))
    }

    /// The festival's people and booths (mission 13) and the Throne Room's
    /// gate (missions 13 and 14). `roll` draws the moogle to find.
    pub fn festival(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        actor: u32,
        roll: u64,
    ) -> Option<Beat> {
        use crate::event_answer::Keeps;
        let ev = |e: u16, p: &[i32]| Beat::event(zone, e, params(p));
        if (self.mission, zone, actor) == (SMASH, THRONE_ROOM, THRONE_ROOM_GATE) {
            let done = self.complete();
            return Some(ev(5, &[]).with(done));
        }
        if self.mission != CHALLENGE {
            return None;
        }
        // One kupon (or the prize) for the next.
        let mut swap = |beat: Beat, take: Option<u16>, give: u16| {
            let mut beat = beat;
            if let Some(k) = take.filter(|k| keys.spend_key(*k)) {
                beat.log.push(Log::Handed(k));
            }
            if keys.give_key(give) {
                beat.log.push(Log::Obtained(give));
            }
            beat
        };
        let (beat, next) = match (actor, self.status) {
            (LONELY_EVERGREEN, 0) => (
                Beat {
                    keeps: Some(Keeps::Is(1)),
                    ..ev(504, &[])
                },
                1,
            ),
            (LONELY_EVERGREEN, s @ 1..=2) => (ev(503, &[]), s),
            (LONELY_EVERGREEN, 3) => (
                swap(
                    ev(502, &[POCKET_MOGBOMB.into(), TRIVIA_CHALLENGE_KUPON.into()]),
                    Some(POCKET_MOGBOMB),
                    TRIVIA_CHALLENGE_KUPON,
                ),
                4,
            ),
            (LONELY_EVERGREEN, 4) => (ev(501, &[TRIVIA_CHALLENGE_KUPON.into()]), 4),
            (GOBLIN_GRENADIER, 1) => (ev(508, &[NORTHLANDS_MAP]), 2),
            (GOBLIN_GRENADIER, 2) => (
                Beat {
                    // 5, 6 and 7: the right number, with no hint, one or two.
                    keeps: Some(Keeps::Between(5, 7)),
                    ..swap(
                        ev(
                            507,
                            &[2, 0, NORTHLANDS_MAP, POCKET_MOGBOMB.into(), NORTHLANDS_MAP],
                        ),
                        None,
                        POCKET_MOGBOMB,
                    )
                },
                3,
            ),
            (GOBLIN_GRENADIER, 3) => (Beat::text(zone, text::PRIZE_HELD), 3),
            (a, 4) if OPTIONS.contains(&a) => {
                let here = OPTIONS.iter().position(|o| *o == a)? as i32 + 1;
                // Three right answers, the last of them here.
                let before = here % 3 + 1;
                (
                    swap(
                        ev(200, &[4, 0, here, before, here, 1, 0]),
                        Some(TRIVIA_CHALLENGE_KUPON),
                        GAUNTLET_CHALLENGE_KUPON,
                    ),
                    5,
                )
            }
            (SHADOWY_PILLAR, s @ 0..=4) => (ev(100, &[3]), s),
            (SHADOWY_PILLAR, 5) => (
                Beat {
                    keeps: Some(Keeps::Is(1)),
                    ..ev(100, &[1])
                },
                6,
            ),
            (SHADOWY_PILLAR, 6) => (ev(100, &[2]), 6),
            (FLAME_OF_FATE, 5) => (ev(101, &[4]), 5),
            (FLAME_OF_FATE, 6) => (
                swap(
                    ev(101, &[2]),
                    Some(GAUNTLET_CHALLENGE_KUPON),
                    FESTIVAL_SOUVENIR_KUPON,
                ),
                7,
            ),
            (FLAME_OF_FATE, 7) => (ev(101, &[3]), 7),
            (OMINOUS_PILLAR, 7) => {
                if self.marker_set != 0 {
                    return Some(ev(100, &[2, i32::from(self.marker_set) - 1]));
                }
                self.marker_set = 1 + (roll % 4) as u8;
                (
                    Beat {
                        keeps: Some(Keeps::IsNot(0)),
                        ..ev(100, &[1, i32::from(self.marker_set) - 1])
                    },
                    7,
                )
            }
            (a, 7) if CRAGGY_PILLARS.contains(&a) => {
                let i = CRAGGY_PILLARS.iter().position(|c| *c == a)?;
                if self.marker_set == 0 {
                    return Some(Beat::text(zone, text::NOTHING));
                }
                let wanted = i32::from(self.marker_set) - 1;
                let found = COHORTS[i] == wanted;
                let beat = ev(
                    101 + i as u16,
                    &[if found { 1 } else { 2 }, COHORTS[i], 1, i as i32, wanted],
                );
                if !found {
                    return Some(beat);
                }
                self.marker_set = 0;
                (
                    swap(beat, Some(FESTIVAL_SOUVENIR_KUPON), MEGA_BONANZA_KUPON),
                    8,
                )
            }
            (THRONE_ROOM_GATE, 8) => {
                let done = self.complete();
                return Some(ev(4, &[THRONE_ROOM.into()]).with(done));
            }
            _ => return None,
        };
        self.status = next;
        Some(beat)
    }
}

/// The compass point from the character toward the spot (`dx`, `dz`: the
/// spot less the character; north is +z, east +x).
fn lead(dx: f32, dz: f32) -> &'static str {
    const LEADS: [&str; 8] = [
        "Your chocobo pulls at the bit, leading you to the east.",
        "Your chocobo pulls at the bit, leading you to the northeast.",
        "Your chocobo pulls at the bit, leading you to the north.",
        "Your chocobo pulls at the bit, leading you to the northwest.",
        "Your chocobo pulls at the bit, leading you to the west.",
        "Your chocobo pulls at the bit, leading you to the southwest.",
        "Your chocobo pulls at the bit, leading you to the south.",
        "Your chocobo pulls at the bit, leading you to the southeast.",
    ];
    let turn = dz.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::FRAC_PI_4;
    LEADS[(turn.round() as usize) % 8]
}

/// The nearness hint (LandSandBoat's distance bands; engine text).
fn hint(distance: f32) -> Option<&'static str> {
    Some(match distance {
        d if d > 200. => return None,
        d if d > 120. => "This area seems one a moogle would favour.",
        d if d > 80. => "A moogle would enjoy this terrain, you feel.",
        d if d > 50. => "Moogle-friendly ground: you are getting closer.",
        d if d > 20. => "Your moogle friend has been this way, you feel.",
        d if d > 10. => "Your moogle friend often comes to this spot.",
        _ => "Fresh digging marks: your moogle is very close.",
    })
}

/// The name of a digging zone (the journal).
fn dig_zone_name(zone: u16) -> &'static str {
    match zone {
        102 => "La Theine Plateau",
        103 => "Valkurm Dunes",
        104 => "Jugner Forest",
        108 => "Konschtat Highlands",
        109 => "Pashhow Marshlands",
        117 => "Tahrongi Canyon",
        118 => "Buburimu Peninsula",
        119 => "Meriphataud Mountains",
        121 => "The Sanctuary of Zi'Tah",
        123 => "Yuhtunga Jungle",
        124 => "Yhoator Jungle",
        125 => "Western Altepa Desert",
        114 => "Eastern Altepa Desert",
        _ => "the digging zone",
    }
}

/// The journal's page of the line (engine text): the missions done and
/// what the current one asks. `None` before it begins.
pub fn journal(r: Record, keys: &Ledger) -> Option<(String, String)> {
    if r.is_default() {
        return None;
    }
    let mut body = String::new();
    for m in 0..r.mission {
        body.push_str(&format!("{} — Completed\n", MISSIONS[usize::from(m)]));
    }
    let stones = (0..STONES)
        .filter(|i| keys.has_key(STONE_OF_SURYA + i))
        .count();
    let task = match (r.mission, r.status) {
        (DRENCHED, _) => "Bring your moogle an Orcish Armor Plate, a Quadav Backscale and a Yagudo Caulk (beastmen carry them).".to_owned(),
        (HASTEN, _) => "Visit the Inconspicuous Door in Upper Jeuno.".to_owned(),
        (WELCOME, s) => format!(
            "Bring the Inconspicuous Door in Upper Jeuno {} (from {} points).",
            ["a Sturdy Metal Strip", "a Piece of Rugged Tree Bark", "a Savory Lamb Roast"][usize::from(s)],
            ["mining", "logging", "harvesting"][usize::from(s)]
        ),
        (CURSES, _) => "See Shantotto in Windurst Walls.".to_owned(),
        (ERRAND, 0) if keys.has_key(RIPE_STARFRUIT) => {
            "Bring the Ripe Starfruit and 5,000 gil to Shantotto.".to_owned()
        }
        (ERRAND, 0) => "Take the Cardians' orbs in Outer Horutoto Ruins to the ??? there and defeat the Cardians it calls.".to_owned(),
        (ERRAND, _) => "Return to the Inconspicuous Door in Upper Jeuno.".to_owned(),
        (SHOCK, _) if keys.has_key(MOLDY_WORM_EATEN_CHEST) => {
            "Bring the chest to the Inconspicuous Door in Upper Jeuno.".to_owned()
        }
        (SHOCK, _) => format!(
            "Ride a rented chocobo in {} and /dig (each dig uses Gysahl Greens) for your moogle's chest.",
            r.dig_site().map_or("the digging zone", |s| dig_zone_name(s.0))
        ),
        (LENDER, 0) => "Examine the Shady Sconce in Sea Serpent Grotto.".to_owned(),
        (LENDER, 1) => "Find the Waterfall Basin in Sea Serpent Grotto.".to_owned(),
        (LENDER, _) => "Return to the Inconspicuous Door in Upper Jeuno.".to_owned(),
        (RESCUE, _) if keys.has_key(NAVARATNA_TALISMAN) => {
            "Take the Navaratna Talisman to the Shimmering Circle in the Chamber of Oracles.".to_owned()
        }
        (RESCUE, 0) => "Find the Goblin Geologist in Quicksand Caves.".to_owned(),
        (RESCUE, _) if stones == usize::from(STONES) => {
            "Bring the nine stones to the Goblin Geologist.".to_owned()
        }
        (RESCUE, _) => format!(
            "Search the ??? of Quicksand Caves for the nine stones ({stones} of 9)."
        ),
        (ROAR, _) => "Examine the Shimmering Circle in the Chamber of Oracles again.".to_owned(),
        (RELIEF, _) => "Return to the Inconspicuous Door in Upper Jeuno.".to_owned(),
        (JOY, _) => "Go to the Mog Festival in Castle Zvahl Baileys.".to_owned(),
        (CHALLENGE, 0) => "Examine the Lonely Evergreen in Beaucedine Glacier.".to_owned(),
        (CHALLENGE, 1) => "Speak to the Goblin Grenadier in Beaucedine Glacier.".to_owned(),
        (CHALLENGE, 2) => "Open the Goblin Grenadier's chest in Beaucedine Glacier.".to_owned(),
        (CHALLENGE, 3) => {
            "Bring the Pocket Mogbomb to the Lonely Evergreen in Beaucedine Glacier.".to_owned()
        }
        (CHALLENGE, 4) => {
            "Examine Option One, Option Two or Option Three in Xarcabard.".to_owned()
        }
        (CHALLENGE, 5) => "Examine the Shadowy Pillar in Castle Zvahl Baileys.".to_owned(),
        (CHALLENGE, 6) => "Reach the Flame of Fate in Castle Zvahl Baileys.".to_owned(),
        (CHALLENGE, 7) if r.marker_set == 0 => {
            "Examine the Ominous Pillar in Castle Zvahl Keep.".to_owned()
        }
        (CHALLENGE, 7) => {
            "Find the missing moogle at one of the Craggy Pillars of Castle Zvahl Keep.".to_owned()
        }
        (CHALLENGE, _) => "Take the Mega Bonanza Kupon to the Throne Room.".to_owned(),
        (SMASH, _) => "Examine the gate of the Throne Room again.".to_owned(),
        _ => "Every mission is done.".to_owned(),
    };
    body.push_str(&task);
    Some((LINE.to_owned(), body))
}

/// Every owned event of the line (zone, event, parameters), for the census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = vec![
        (UPPER_JEUNO, 10178, [0; 8]),
        (UPPER_JEUNO, 10179, [0; 8]),
        (UPPER_JEUNO, 10180, [0; 8]),
        (UPPER_JEUNO, 10181, [0; 8]),
        (UPPER_JEUNO, 10182, [0; 8]),
        (UPPER_JEUNO, 10183, [0; 8]),
        (UPPER_JEUNO, 10184, [0; 8]),
        (UPPER_JEUNO, 10186, [0; 8]),
        (UPPER_JEUNO, 10187, [0; 8]),
        (UPPER_JEUNO, 10188, [0; 8]),
        (UPPER_JEUNO, 10189, [0; 8]),
        (WINDURST_WALLS, 506, [0; 8]),
        (WINDURST_WALLS, 507, [0; 8]),
        (WINDURST_WALLS, 508, [0; 8]),
        (WINDURST_WALLS, 509, [0; 8]),
        (OUTER_HORUTOTO_RUINS, 100, [0; 8]),
        (SEA_SERPENT_GROTTO, 19, [0; 8]),
        (SEA_SERPENT_GROTTO, 20, [0; 8]),
        (SEA_SERPENT_GROTTO, 22, [0; 8]),
        (QUICKSAND_CAVES, 100, [0; 8]),
        (CHAMBER_OF_ORACLES, 5, [0; 8]),
        (CHAMBER_OF_ORACLES, 6, [0; 8]),
        (UPPER_JEUNO, 10185, [0; 8]),
        (ZVAHL_BAILEYS, 88, [0; 8]),
        (ZVAHL_BAILEYS, 100, [3, 0, 0, 0, 0, 0, 0, 0]),
        (ZVAHL_BAILEYS, 101, [2, 0, 0, 0, 0, 0, 0, 0]),
        (BEAUCEDINE_GLACIER, 501, [0; 8]),
        (BEAUCEDINE_GLACIER, 502, [0; 8]),
        (BEAUCEDINE_GLACIER, 503, [0; 8]),
        (BEAUCEDINE_GLACIER, 504, [0; 8]),
        (BEAUCEDINE_GLACIER, 507, [2, 0, 0, 0, 0, 0, 0, 0]),
        (BEAUCEDINE_GLACIER, 508, [0; 8]),
        (XARCABARD, 200, [4, 0, 1, 2, 1, 1, 0, 0]),
        (ZVAHL_KEEP, 100, [2, 0, 0, 0, 0, 0, 0, 0]),
        (ZVAHL_KEEP, 101, [1, 1, 1, 0, 1, 0, 0, 0]),
        (ZVAHL_KEEP, 102, [1, 3, 1, 1, 3, 0, 0, 0]),
        (ZVAHL_KEEP, 103, [1, 2, 1, 2, 2, 0, 0, 0]),
        (ZVAHL_KEEP, 104, [1, 0, 1, 3, 0, 0, 0, 0]),
        (THRONE_ROOM, 4, [165, 0, 0, 0, 0, 0, 0, 0]),
        (THRONE_ROOM, 5, [0; 8]),
    ];
    out[16].2[0] = 176;
    out
}

/// The zones of the line's events; a package bakes them into its events
/// cache (`scripts/game-recipe/events.zones`).
pub const ZONES: [u16; 11] = [
    UPPER_JEUNO,
    WINDURST_WALLS,
    OUTER_HORUTOTO_RUINS,
    SEA_SERPENT_GROTTO,
    QUICKSAND_CAVES,
    CHAMBER_OF_ORACLES,
    BEAUCEDINE_GLACIER,
    XARCABARD,
    ZVAHL_BAILEYS,
    ZVAHL_KEEP,
    THRONE_ROOM,
];

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger() -> Ledger {
        Ledger::default()
    }

    /// Walks missions 1 to 9 on the record alone.
    #[test]
    fn the_line_walks_to_its_stop() {
        let mut r = Record::default();
        let mut k = ledger();
        assert!(r.moogle(false, 99, true).is_none());
        assert!(r.moogle(true, 9, true).is_none());
        let b = r.moogle(true, 10, false).unwrap();
        assert_eq!((b.event, b.log.last()), (0, Some(&Log::Completed(0))));
        assert_eq!(
            r.moogle(true, 10, false).unwrap().log,
            vec![Log::Text(text::MOOGLE_WAITS)]
        );
        assert!(r.moogle(true, 10, true).unwrap().items);
        assert_eq!(r.mission(), HASTEN);
        assert_eq!(r.door(&mut k, 0).unwrap().event, 10178);
        // Mission 4: reminders until each key item is held.
        assert_eq!(r.door(&mut k, 0).unwrap().event, 10186);
        for (key, event) in [
            (STURDY_METAL_STRIP, 10179),
            (PIECE_OF_RUGGED_TREE_BARK, 10180),
            (SAVORY_LAMB_ROAST, 10181),
        ] {
            assert!(k.give_key(key));
            assert_eq!(r.door(&mut k, 0).unwrap().event, event);
            assert!(!k.has_key(key));
        }
        assert_eq!(r.mission(), CURSES);
        assert!(r.door(&mut k, 0).is_none());
        assert_eq!(r.shantotto(&mut k, 0).unwrap().event, 506);
        // Mission 6.
        assert_eq!(r.shantotto(&mut k, 0).unwrap().event, 508);
        assert_eq!(
            r.planar_qm(&mut k).unwrap().log,
            vec![Log::Text(text::NO_ORBS)]
        );
        for o in [ORB_OF_SWORDS, ORB_OF_CUPS, ORB_OF_BATONS] {
            k.give_key(o);
        }
        let b = r.planar_qm(&mut k).unwrap();
        assert_eq!((b.event, b.fight), (100, Some(10)));
        assert!(ORBS.iter().all(|o| !k.has_key(*o)));
        r.fight_won(&mut k).unwrap();
        assert!(k.has_key(RIPE_STARFRUIT) && k.has_key(PEACH_CORAL_KEY));
        let short = r.shantotto(&mut k, 10).unwrap();
        assert_eq!((short.event, short.gil, r.status()), (507, 0, 0));
        let paid = r.shantotto(&mut k, 6000).unwrap();
        assert_eq!((paid.event, paid.gil, r.status()), (507, FEE, 1));
        assert_eq!(paid.params.unwrap()[..3], [0, 6000, 0]);
        assert!(!k.has_key(RIPE_STARFRUIT));
        assert_eq!(r.shantotto(&mut k, 0).unwrap().event, 509);
        let b = r.door(&mut k, 3).unwrap();
        assert_eq!((b.event, b.params.unwrap()[0]), (10182, 3));
        assert_eq!(r.dig_site().unwrap().0, 108);
        // Mission 7: the reminder names the same zone; digging finds the
        // chest only within reach of the spot in that zone.
        assert_eq!(r.door(&mut k, 7).unwrap().params.unwrap()[0], 3);
        let (x, z) = r.dig_site().unwrap().2[1];
        let far = r.dig(&mut k, 108, Vec3::new(x + 100., 0., z), 1);
        assert!(far[0] == Log::Text(lead(-100., 0.)) && far.len() == 2);
        assert_eq!(
            r.dig(&mut k, 109, Vec3::new(x, 0., z), 1),
            vec![Log::Text(text::DIG_NOTHING)]
        );
        let found = r.dig(&mut k, 108, Vec3::new(x + 1., 3., z), 1);
        assert_eq!(found[1], Log::Obtained(MOLDY_WORM_EATEN_CHEST));
        assert_eq!(r.door(&mut k, 0).unwrap().event, 10183);
        // Mission 8.
        assert!(r.waterfall_basin().is_none());
        assert_eq!(r.shady_sconce().unwrap().event, 19);
        assert_eq!(r.shady_sconce().unwrap().event, 22);
        assert_eq!(r.waterfall_basin().unwrap().event, 20);
        assert_eq!(r.door(&mut k, 0).unwrap().event, 10184);
        // Mission 9.
        assert!(r.shimmering_circle(&k).is_none());
        let b = r.geologist(&mut k, false, 4).unwrap();
        assert_eq!(b.params.unwrap()[..3], [0, 0, 5]);
        let set = *r.marker_set().unwrap();
        let other = (1..=20).find(|i| !set.contains(i)).unwrap();
        assert_eq!(
            r.marker(&mut k, other).unwrap().log,
            vec![Log::Text(text::NOTHING)]
        );
        for (n, i) in set.iter().enumerate() {
            let b = r.marker(&mut k, *i).unwrap();
            assert_eq!(
                b.log.last(),
                Some(&Log::Obtained(STONE_OF_SURYA + n as u16))
            );
        }
        let b = r.geologist(&mut k, true, 0).unwrap();
        assert_eq!(b.params.unwrap()[..3], [1, 1, 0]);
        assert!(k.has_key(NAVARATNA_TALISMAN) && !k.has_key(STONE_OF_SURYA));
        let b = r.shimmering_circle(&k).unwrap();
        assert_eq!((b.zone, b.event), (CHAMBER_OF_ORACLES, 5));
        assert_eq!(r.mission(), ROAR);
        // A save of the builds whose line stopped here goes on.
        let mut old = r.encode();
        old[4..12].copy_from_slice(&old_identity().to_le_bytes());
        assert_eq!(Record::decode(&old).unwrap(), r);
        old[12] = ROAR + 1;
        assert!(Record::decode(&old).is_err());
        assert!(r.door(&mut k, 0).is_none() && r.shady_sconce().is_none());
        assert_eq!(r.shimmering_circle(&k).unwrap().event, 6);
        assert_eq!(r.door(&mut k, 0).unwrap().event, 10185);
        assert!(r.arrive(ZVAHL_KEEP).is_none());
        assert_eq!(r.arrive(ZVAHL_BAILEYS).unwrap().event, 88);
        // The festival.
        let mut ask = |r: &mut Record, zone, actor, events: &[u16]| {
            for e in events {
                let b = r.festival(&mut k, zone, actor, 2).unwrap();
                assert_eq!((b.zone, b.event), (zone, *e), "{:?}", r);
                assert_eq!(Record::decode(&r.encode()).unwrap(), *r);
            }
        };
        ask(&mut r, ZVAHL_BAILEYS, SHADOWY_PILLAR, &[100]);
        ask(&mut r, BEAUCEDINE_GLACIER, LONELY_EVERGREEN, &[504, 503]);
        ask(&mut r, BEAUCEDINE_GLACIER, GOBLIN_GRENADIER, &[508]);
        ask(&mut r, BEAUCEDINE_GLACIER, LONELY_EVERGREEN, &[503]);
        ask(&mut r, BEAUCEDINE_GLACIER, GOBLIN_GRENADIER, &[507, 0]);
        ask(&mut r, BEAUCEDINE_GLACIER, LONELY_EVERGREEN, &[502, 501]);
        ask(&mut r, XARCABARD, OPTIONS[1], &[200]);
        ask(&mut r, ZVAHL_BAILEYS, SHADOWY_PILLAR, &[100, 100]);
        ask(&mut r, ZVAHL_BAILEYS, FLAME_OF_FATE, &[101, 101]);
        // Before the Ominous Pillar names a moogle the others say nothing.
        ask(&mut r, ZVAHL_KEEP, CRAGGY_PILLARS[0], &[0]);
        ask(&mut r, ZVAHL_KEEP, OMINOUS_PILLAR, &[100, 100]);
        ask(&mut r, ZVAHL_KEEP, CRAGGY_PILLARS[0], &[101]);
        ask(&mut r, ZVAHL_KEEP, CRAGGY_PILLARS[1], &[102]);
        assert_eq!(r.status(), 7);
        ask(&mut r, ZVAHL_KEEP, CRAGGY_PILLARS[2], &[103]);
        ask(&mut r, THRONE_ROOM, THRONE_ROOM_GATE, &[4, 5]);
        assert!(k.has_key(MEGA_BONANZA_KUPON));
        for spent in [
            POCKET_MOGBOMB,
            TRIVIA_CHALLENGE_KUPON,
            GAUNTLET_CHALLENGE_KUPON,
            FESTIVAL_SOUVENIR_KUPON,
        ] {
            assert!(!k.has_key(spent));
        }
        assert_eq!(r.mission(), STOP);
        // The end: nothing answers.
        assert!(r.door(&mut k, 0).is_none() && r.shimmering_circle(&k).is_none());
        assert!(r
            .festival(&mut k, THRONE_ROOM, THRONE_ROOM_GATE, 0)
            .is_none());
        assert!(journal(r, &k)
            .unwrap()
            .1
            .ends_with("Every mission is done."));
        r.validate().unwrap();
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        assert!(Record::default().is_default());
        let r = Record {
            mission: LENDER,
            status: 2,
            dig_zone: 13,
            marker_set: 0,
        };
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        let mut bad = r.encode();
        bad[13] = 3;
        assert!(Record::decode(&bad).is_err());
        let mut bad = r.encode();
        bad[12] = STOP + 1;
        assert!(Record::decode(&bad).is_err());
        let mut bad = r.encode();
        bad[5] ^= 1;
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&r.encode()[..15]).is_err());
    }

    #[test]
    fn drops_follow_their_mission_and_chance() {
        let mut k = ledger();
        let mut r = Record::default();
        assert_eq!(suit_orb("Five of Swords"), Some(ORB_OF_SWORDS));
        assert_eq!(suit_orb("Ten of Coins"), Some(ORB_OF_COINS));
        assert_eq!(suit_orb("Goblin Thug"), None);
        assert!(r.cardian_drop(&mut k, ORB_OF_CUPS, 40, 0).is_none());
        r.mission = WELCOME;
        assert!(r.helm(&mut k, crate::helm::Kind::Mining, 16, 0).is_none());
        assert!(r.helm(&mut k, crate::helm::Kind::Mining, 3, 5).is_none());
        assert!(r
            .helm(&mut k, crate::helm::Kind::Excavation, 3, 0)
            .is_none());
        assert_eq!(
            r.helm(&mut k, crate::helm::Kind::Logging, 21, 4),
            Some(Log::Obtained(PIECE_OF_RUGGED_TREE_BARK))
        );
        assert!(r.helm(&mut k, crate::helm::Kind::Logging, 21, 0).is_none());
        r.mission = ERRAND;
        // Level 40 alone: 3 * 40 + 20 = 140 per mille.
        assert!(r.cardian_drop(&mut k, ORB_OF_CUPS, 40, 140).is_none());
        assert!(r.cardian_drop(&mut k, ORB_OF_CUPS, 40, 139).is_some());
        assert_eq!((cardians_for(1), cardians_for(4)), (15, 5));
        let mut f = Fight::new(2);
        assert!(f.up(1) && !f.up(2));
        assert!(!f.defeat(0) && !f.up(0) && f.defeat(1));
    }

    #[test]
    fn every_event_zone_is_baked_and_every_marker_is_distinct() {
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for (zone, _, _) in scenes() {
            assert!(ZONES.contains(&zone) && baked.contains(&zone), "{zone}");
        }
        for zone in ZONES.iter().chain(DIG_SITES.iter().map(|s| &s.0)) {
            assert!(
                crate::landscapes::VERIFIED.iter().any(|l| l.area == *zone),
                "{zone} is not built"
            );
        }
        let mut ids: Vec<u32> = MARKERS.iter().map(|m| m.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), MARKERS.len());
        assert!(MARKER_SETS.iter().flatten().all(|i| (1..=20).contains(i)));
        for k in KEY_ITEMS {
            assert!(
                !crate::quest_log::key_item_name(k).starts_with("key item"),
                "{k}"
            );
        }
    }
}
