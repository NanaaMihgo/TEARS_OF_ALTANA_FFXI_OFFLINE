//! Rhapsodies of Vana'diel: the add-on storyline's missions as far as the
//! engine carries them (1-1 to 2-25; the line stops at 2-26, Where
//! Divinities Collide: LandSandBoat scripts nothing after it).
//!
//! Behaviour reference: LandSandBoat's `scripts/missions/rov/*.lua` and
//! `scripts/globals/rhapsodies.lua` (GPL-3.0-or-later; read as a reference,
//! never copied). The data taken from them, re-expressed here: the mission
//! order, each step's zone, area or speaker, the owned event id and its
//! parameters, the key item and item ids, the trigger areas, which story
//! characters each mission needs and when they are away, and the spots of
//! the line's markers and monsters (`sql/npc_list.sql`,
//! `sql/mob_spawn_points.sql`, `sql/mob_pools.sql`; see NOTICE and
//! docs/research/provenance.md).
//!
//! The steps (index = this module's step number; LandSandBoat's
//! `xi.mission.id.rov` in brackets):
//! - **0 Rhapsodies of Vana'diel [0]:** arriving in a town of the three
//!   nations at main level 3 plays 30035.
//! - **1 Resonance [2]:** arriving in Selbina plays 176 (the Selbina path),
//!   in Mhaura 368 (the Mhaura path).
//! - **2 Emissary from the Seas [3]:** Naillina (Selbina, 14) or Numi
//!   Adaligo (Mhaura, 50), settled by the answer 1.
//! - **3 Set Free [4]:** three Clumps of Bee Pollen to Abelard (Selbina,
//!   178) or three Mandragora Dewdrops to Ekokoko (Mhaura, 370); without
//!   them, 181 or 373. Gilgamesh's Introductory Letter when support jobs
//!   are locked.
//! - **4 The Beginning [6]:** Pacomart (Selbina, 179) or Tonasav (Mhaura,
//!   371) send the character to Norg on the answer 1; Norg's Oaken Door
//!   plays 276 (the Reisenjima Sanctorium Orb); Heillal 281.
//! - **5 Flames of Prayer [10]:** the Oaken Door, 277 (Rhapsody in White).
//! - **6 The Path Untraveled [12]:** a Shattered Telepoint (Konschtat
//!   Highlands, La Theine Plateau or Tahrongi Canyon), 3, 14 or 41.
//! - **7 At the Heaven's Door [18]:** Qufim Island's Undulating Confluence,
//!   63.
//! - **8 The Lion's Roar [20]:** the Confluence calls Ophiotaurus; its fall
//!   completes the mission.
//! - **9 Eddies of Despair I [22]:** the Confluence, 64, carries the
//!   character to Escha - Zi'Tah (`crate::level99_areas`), whose arrival
//!   plays 1 and completes the mission.
//! - **10 A Land After Time [26]:** a Shattered Telepoint, 4, 15 or 42
//!   (Rhapsody in Umber).
//! - **11 Fate's Call [28]:** arriving in a nation town at nation rank 6
//!   plays 30036.
//! - **12 What Lies Beyond [30]:** the Oaken Door, 278.
//! - **13 The Ties that Bind [32]:** the Sea Serpent Grotto's ???, 34.
//! - **14 Impurity [34]:** the Yuhtunga Jungle's ???, 212.
//! - **15 The Lost Avatar [36]:** the same ??? calls Siren; after her fall
//!   it plays 213 (Rhapsody in Azure).
//! - **16 Volto Oscuro [40]:** the Oaken Door, 279.
//! - **17 Ring My Bell [42]:** the Oaken Door, 284 (283 while Tenzen is
//!   away).
//! - **18 Spirits Awoken [44]:** arriving in Lower Delkfutt's Tower from
//!   Qufim Island plays 51.
//! - **19 Crashing Waves [46]:** Ru'Lude Gardens' trigger area 1 plays 10244
//!   once Chains of Promathia's A Vessel Without a Captain is done (10245
//!   once before).
//! - **20 Call to Serve [48]:** arriving in Port Jeuno plays 399 (402 once
//!   while Tenzen is away).
//! - **21 Numbering Days [50]:** Upper Jeuno's Door:"Marble Bridge", 10221.
//! - **22 Inescapable Binds [52]:** arriving in Aht Urhgan Whitegate plays
//!   165.
//! - **23 Ever Forward [56]:** with Treasures of Aht Urhgan at Royal
//!   Puppeteer, the Imperial Whitegate plays 166 (Ever Forward and Aphmau's
//!   Light both done), or arriving in a nation town plays 30039 (Aphmau's
//!   Light becomes current).
//! - **24 Aphmau's Light [62]:** the Imperial Whitegate, 166.
//! - **25 Reunited [64]:** Nadeey, 167.
//! - **26 Take Wing [66]:** Whitegate's trigger area 5, 168.
//! - **27 Prime Number [68]:** arriving in the Alzadaal Undersea Ruins plays
//!   124; the next arrival in The Shrouded Maw plays 12.
//! - **28 From the Ruins [70]:** the Imperial Whitegate, 169 (Rhapsody in
//!   Crimson).
//! - **29 Cauterize [72]:** a ??? by the Cavernous Maw of Batallia Downs,
//!   Rolanberry Fields or Sauromugue Champaign, or of their [S] areas
//!   (Lightsworm); Uncertain Destinations [78] is completed with it.
//! - **31 Ganged Up On [80]:** arriving in Southern San d'Oria [S] plays 183
//!   (185 once while Lilisette is away).
//! - **32 Sacrifice [83]:** arriving in the Walk of Echoes plays 26 (before
//!   Wings of the Goddess's Fate in Haze, with Lilisette and Cait Sith
//!   present); its Ornate Door plays 27 and carries the character to
//!   Grauberg [S], whose arrival plays 47.
//! - **33 Somber Dreams [86]:** Grauberg [S]'s ??? by its Veridical Conflux
//!   calls Cetus; after its fall the ??? plays 48; the second ??? plays 49,
//!   whose answer 99 carries the character into the Walk of Echoes, whose
//!   arrival from Grauberg [S] plays 28 (answer 1).
//! - **34 Of Light and Darkness [92]:** the Oaken Door, 285.
//! - **35 Temporary Farewells [94]:** Misareaux Coast's ???, 15.
//! - **36 Brushing Up [96]:** the same ???, 16; its answer (1 to 3) names
//!   the dish Iroha asks for, 0 leaves the mission.
//! - **37 Keep On Giving [98]:** the dish (a Beef Stewpot, a Serving of Zaru
//!   Soba or thirty Spicy Crackers) handed over at the same ???, 17;
//!   without it, 19.
//! - **38 Past Imperfect [100]:** the Oaken Door, 286.
//! - **39 The Cursed Temple [102]:** with Rise of the Zilart's The Temple of
//!   Uggalepih done before it began, the arrival in the temple plays 93 once
//!   and its Granite Door 94, which completes the next mission too; done
//!   while it is current, it moves the line on to the next mission.
//! - **40 Wisdom of Our Forefathers [103]:** the Granite Door, 94.
//! - **41 Where Divinities Collide [104]:** the stop ([`STOP`]).
//!
//! The Whitegate events 165 to 169 are in Whitegate's second event table
//! (`crate::aht_urhgan_events::SECOND_TABLE`), which LandSandBoat names with
//! their text-table argument.
//!
//! ENGINE readings:
//! - The key items are the retail ones, kept in the quest log's key-item
//!   set (`crate::quest_log`) like the other add-on lines'; the line's place
//!   is the [`Record`].
//! - The alter ego ciphers the line hands out (Lion II, Zeid II, Tenzen II,
//!   Prishe II, Nashmeira II, Lilisette II; [`CIPHERS`]) are given as the
//!   mission completes (`authority::trust_actions::rov_ciphers`); one the
//!   bag cannot take waits for a Trust giver. Set Free's Copper A.M.A.N.
//!   Voucher is not given.
//! - There is no trade window: speaking to Abelard or Ekokoko while holding
//!   three of the items hands them over.
//! - The Shattered Telepoints' The Path Untraveled scenes (3, 14 and 41) ask
//!   where to go until the answer is Qufim Island: run headless with the
//!   default answers they never end (`event_run ... picks=0,2`).
//! - Gilgamesh's Introductory Letter unlocks support jobs with Isacio
//!   (Selbina) or Vera (Mhaura): `authority::support_quest_actions`.
//! - The Walk of Echoes is entered through Grauberg [S]'s Veridical Conflux
//!   (`crate::level99_areas`, ENGINE-AUTHORED: LandSandBoat scripts no way
//!   in for Sacrifice); its arrival plays 26 each time, as LandSandBoat's
//!   zone-in does. Sacrifice's checks of the Crystal War quests A Forbidden
//!   Reunion and Champion of the Dawn are not made: the engine has neither
//!   quest. Somber Dreams' title (Abyssal Purveyor) is not given.
//! - Cetus is a quest monster at LandSandBoat's spot, bound to level 75
//!   (LandSandBoat's 150 is its placeholder); no export converts its look
//!   (2929), so it is fought unseen, as Siren.
//! - The scenes whose update reply depends on the character (51, 165, 183,
//!   399) take the reply's values as their parameters; the engine sends no
//!   update reply for them.
//! - Reunited's 167 takes the Astral Candescence as Whitegate's (the engine
//!   has no Besieged).
//! - The Boarding Permit Inescapable Binds asks for is not a key item of the
//!   engine: reaching Whitegate is taken as holding it.
//! - Ophiotaurus and Siren are quest monsters at LandSandBoat's spots
//!   (`crate::quest_spawns`, caller `rov`), called by the ??? while wanted;
//!   Siren is bound to level 75, the engine's enemy bound.
//! - The Temple of Uggalepih's Granite Door stands at LandSandBoat's spot
//!   under another free door row of the zone's name table: the door's own
//!   row is the engine's guardian door of the San d'Oria finale
//!   (`crate::nation_mission::finale`).
//! - The trigger areas are checked on the ground plane each tick.
//! - The engine's battle-log and page lines are engine text.
use crate::quest_log::Ledger;
use glam::Vec3;

/// The zones of the line.
pub const SHROUDED_MAW: u16 = 10;
pub const MISAREAUX_COAST: u16 = crate::landscapes::MISAREAUX_COAST;
pub const AHT_URHGAN_WHITEGATE: u16 = 50;
pub const ALZADAAL_UNDERSEA_RUINS: u16 = 72;
pub const SOUTHERN_SAN_DORIA_S: u16 = 80;
pub const BATALLIA_DOWNS_S: u16 = 84;
pub const ROLANBERRY_FIELDS_S: u16 = 91;
pub const SAUROMUGUE_CHAMPAIGN_S: u16 = 98;
pub const LA_THEINE_PLATEAU: u16 = 102;
pub const BATALLIA_DOWNS: u16 = 105;
pub const KONSCHTAT_HIGHLANDS: u16 = 108;
pub const ROLANBERRY_FIELDS: u16 = 110;
pub const TAHRONGI_CANYON: u16 = 117;
pub const SAUROMUGUE_CHAMPAIGN: u16 = 120;
pub const YUHTUNGA_JUNGLE: u16 = 123;
pub const QUFIM_ISLAND: u16 = 126;
pub const TEMPLE_OF_UGGALEPIH: u16 = 159;
pub const SEA_SERPENT_GROTTO: u16 = 176;
pub const GRAUBERG_S: u16 = 89;
pub const WALK_OF_ECHOES: u16 = crate::landscapes::WALK_OF_ECHOES;
pub const ESCHA_ZITAH: u16 = crate::landscapes::ESCHA_ZITAH;
pub const LOWER_DELKFUTTS_TOWER: u16 = 184;
pub const RULUDE_GARDENS: u16 = 243;
pub const UPPER_JEUNO: u16 = 244;
pub const PORT_JEUNO: u16 = 246;
pub const SELBINA: u16 = 248;
pub const MHAURA: u16 = 249;
pub const NORG: u16 = 252;

/// The towns of the three nations (LandSandBoat's `rovEntryZones`).
pub const NATION_TOWNS: [u16; 10] = [230, 231, 232, 234, 235, 236, 238, 239, 240, 241];

/// The owned rows the line speaks through (the zones' own name tables).
pub const NAILLINA: u32 = 0x010f_8010;
pub const ABELARD: u32 = 0x010f_800f;
/// One row before LandSandBoat's 0x010f807d.
pub const PACOMART: u32 = 0x010f_807c;
pub const NUMI_ADALIGO: u32 = 0x010f_9011;
pub const EKOKOKO: u32 = 0x010f_9010;
/// One row before LandSandBoat's 0x010f9096.
pub const TONASAV: u32 = 0x010f_9095;
pub const HEILLAL: u32 = 0x010f_c00a;
/// Norg's Oaken Door (LandSandBoat's `_700`).
pub const OAKEN_DOOR: u32 = 0x010f_c032;
pub const OAKEN_DOOR_AT: Vec3 = Vec3::new(101.969, 8.554, -12.0);
/// Upper Jeuno's Door:"Marble Bridge" (LandSandBoat's `_6s1`), the Chains of
/// Promathia session actor (`crate::cop_missions::MARBLE_BRIDGE_DOOR`).
pub const MARBLE_BRIDGE_DOOR: u32 = crate::cop_missions::MARBLE_BRIDGE_DOOR.id;
pub const IMPERIAL_WHITEGATE: u32 = 0x0103_2041;
pub const NADEEY: u32 = 0x0103_20f1;
/// Qufim Island's Undulating Confluence (seven rows before LandSandBoat's
/// 0x0107e208).
pub const UNDULATING_CONFLUENCE: u32 = 0x0107_e201;
pub const UNDULATING_CONFLUENCE_AT: Vec3 = Vec3::new(-204.531, 20.027, 75.318);
/// The Sea Serpent Grotto's ??? (LandSandBoat's `qm7`, one row before its
/// 0x010b022f).
pub const GROTTO_QM: u32 = 0x010b_022e;
pub const GROTTO_QM_AT: Vec3 = Vec3::new(110.909, -9.095, -6.851);
/// The Yuhtunga Jungle's ??? (LandSandBoat's `qm11`, one row before its
/// 0x0107b292).
pub const JUNGLE_QM: u32 = 0x0107_b291;
pub const JUNGLE_QM_AT: Vec3 = Vec3::new(-409.553, -17.356, -380.626);
/// The Walk of Echoes' Ornate Door (LandSandBoat's `_521`, the owned row).
/// ENGINE-AUTHORED spot: on the floor 2.25 m below LandSandBoat's
/// (-700, -20.25, -303.398) and 1.6 m before it, as a marker needs.
pub const ORNATE_DOOR: u32 = 0x010b_620d;
pub const ORNATE_DOOR_AT: Vec3 = Vec3::new(-700.0, 18.0, -305.0);
/// Misareaux Coast's ??? (LandSandBoat's `qm_rov2_20`, one row before its
/// 0x01019185).
pub const COAST_QM: u32 = 0x0101_9184;
pub const COAST_QM_AT: Vec3 = Vec3::new(-44.741, 23.753, 568.504);
/// The Temple of Uggalepih's Granite Door (LandSandBoat's `_4fx`; see the
/// module's notes on its row).
pub const GRANITE_DOOR: u32 = 0x0109_f1f9;
pub const GRANITE_DOOR_AT: Vec3 = Vec3::new(340.0, 1.899, 331.656);
/// Grauberg [S]'s two ??? by its Veridical Conflux (LandSandBoat's
/// `qm_cetus` and `qm_conflux`, one row before its 0x0105936e and
/// 0x01059370, as its Veridical Conflux).
pub const QM_CETUS: u32 = 0x0105_936d;
pub const QM_CETUS_AT: Vec3 = Vec3::new(-127.055, 7.849, 600.212);
pub const QM_CONFLUX: u32 = 0x0105_936f;
pub const QM_CONFLUX_AT: Vec3 = Vec3::new(-140.635, 6.75, 583.273);
/// The line's monsters (LandSandBoat's spawn ids, the owned rows).
pub const OPHIOTAURUS: u32 = 17_293_666;
pub const SIREN: u32 = 17_281_547;
pub const CETUS: u32 = 17_142_452;

/// A Shattered Telepoint: its zone, owned row (one before LandSandBoat's),
/// spot (engine frame: LandSandBoat's x, -y, z) and its events (The Path
/// Untraveled's, A Land After Time's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Telepoint {
    pub zone: u16,
    pub id: u32,
    pub at: Vec3,
    pub untraveled: u16,
    pub after_time: u16,
}
pub const TELEPOINTS: [Telepoint; 3] = [
    Telepoint {
        zone: KONSCHTAT_HIGHLANDS,
        id: 0x0106_c22b,
        at: Vec3::new(140.0, -19.104, 220.0),
        untraveled: 3,
        after_time: 4,
    },
    Telepoint {
        zone: LA_THEINE_PLATEAU,
        id: 0x0106_6263,
        at: Vec3::new(340.0, -19.104, -60.0),
        untraveled: 14,
        after_time: 15,
    },
    Telepoint {
        zone: TAHRONGI_CANYON,
        id: 0x0107_5252,
        at: Vec3::new(180.0, -35.15, 260.0),
        untraveled: 41,
        after_time: 42,
    },
];

/// A ??? by a Cavernous Maw (Cauterize; LandSandBoat's `qm_maw`): its zone,
/// owned row, spot, event and parameters (the second is filled in at play).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maw {
    pub zone: u16,
    pub id: u32,
    pub at: Vec3,
    pub event: u16,
    pub params: [i32; 8],
}
/// `utils.MAX_UINT32 - n` as the event's 32-bit parameter.
const fn neg(n: i64) -> i32 {
    (u32::MAX as i64 - n) as u32 as i32
}
/// The six ???. The owned rows lie seven (Batallia Downs), four (Rolanberry
/// Fields, Sauromugue Champaign) or one ([S] areas) before LandSandBoat's.
pub const MAWS: [Maw; 6] = [
    Maw {
        zone: BATALLIA_DOWNS,
        id: 0x0106_92a1,
        at: Vec3::new(-45.270, -0.062, 442.144),
        event: 20,
        params: [0, 0, 0, neg(1), 436_377, 183, 624_793, 21_299],
    },
    Maw {
        zone: ROLANBERRY_FIELDS,
        id: 0x0106_e28a,
        at: Vec3::new(-195.115, -8.043, 356.352),
        event: 18,
        params: [0, 0, 0, neg(1), neg(687_432), neg(1_173), 32_387, 0],
    },
    Maw {
        zone: SAUROMUGUE_CHAMPAIGN,
        id: 0x0107_823b,
        at: Vec3::new(367.966, -9.147, -222.028),
        event: 19,
        params: [0, 0, 0, neg(1), neg(2_049), neg(1_325_423_232), 1, 3_871],
    },
    Maw {
        zone: BATALLIA_DOWNS_S,
        id: 0x0105_43f4,
        at: Vec3::new(-44.530, -0.127, 431.877),
        event: 23,
        params: [0, 0, 0, neg(1), 1_996_485_631, 2_147_483_519, 3, 0],
    },
    Maw {
        zone: ROLANBERRY_FIELDS_S,
        id: 0x0105_b382,
        at: Vec3::new(-202.456, -7.999, 362.522),
        event: 19,
        params: [0, 0, 0, neg(1), 0, 1, 0, 7],
    },
    Maw {
        zone: SAUROMUGUE_CHAMPAIGN_S,
        id: 0x0106_238e,
        at: Vec3::new(374.040, -9.292, -226.315),
        event: 31,
        params: [0, 0, 0, neg(1), 0, 4_653_057, 0, 1],
    },
];

/// Ru'Lude Gardens' trigger area 1 (LandSandBoat's
/// `registerCuboidTriggerArea(1, -16, 2, 32, 16, 4, 86)`: x -16 to 16, z 32
/// to 86), on the ground plane.
pub const RULUDE_AREA: ([f32; 2], [f32; 2]) = ([-16.0, 32.0], [16.0, 86.0]);
/// Aht Urhgan Whitegate's trigger area 5 (x 64 to 95, z -137 to -123).
pub const WHITEGATE_AREA: ([f32; 2], [f32; 2]) = ([64.0, -137.0], [95.0, -123.0]);

/// The line's key items (LandSandBoat's `xi.ki`), kept in the quest log's
/// key-item set.
pub const GILGAMESHS_INTRODUCTORY_LETTER: u16 = 2825;
pub const REISENJIMA_SANCTORIUM_ORB: u16 = 2837;
pub const LIGHTSWORM: u16 = 2843;
pub const RHAPSODY_IN_WHITE: u16 = 2884;
pub const RHAPSODY_IN_UMBER: u16 = 2885;
pub const RHAPSODY_IN_AZURE: u16 = 2886;
pub const RHAPSODY_IN_CRIMSON: u16 = 2887;
// The rest, from missions the engine does not carry yet
// ([`crate::rhapsodies`] holds what they do).
pub const RHAPSODY_IN_EMERALD: u16 = 2888;
pub const RHAPSODY_IN_MAUVE: u16 = crate::limbus::RHAPSODY_IN_MAUVE;
pub const RHAPSODY_IN_FUCHSIA: u16 = 2890;
pub const RHAPSODY_IN_PUCE: u16 = 2891;
pub const RHAPSODY_IN_OCHRE: u16 = 2892;
/// Every key item the line gives.
pub const KEY_ITEMS: [u16; 7] = [
    GILGAMESHS_INTRODUCTORY_LETTER,
    REISENJIMA_SANCTORIUM_ORB,
    LIGHTSWORM,
    RHAPSODY_IN_WHITE,
    RHAPSODY_IN_UMBER,
    RHAPSODY_IN_AZURE,
    RHAPSODY_IN_CRIMSON,
];

/// Set Free's items: three Clumps of Bee Pollen (Selbina) or three
/// Mandragora Dewdrops (Mhaura).
pub const BEE_POLLEN: u16 = 9082;
pub const MANDRAGORA_DEWDROP: u16 = 9083;
pub const SET_FREE_COUNT: u16 = 3;
/// The dishes Brushing Up's answers 1 to 3 choose (item, count).
pub const DISHES: [(u16, u16); 3] = [(5547, 1), (5727, 1), (4466, 30)];

/// Norg's first Home Point (`warp_network`'s Home Point menu index): where
/// The Beginning's answer sends the character (LandSandBoat's
/// `setPos(0, 0, 0, 0, NORG)`, the zone's own entry; ENGINE: its Home
/// Point).
pub const NORG_HOME_POINT: u8 = 41;

/// The steps' names, by index.
pub const MISSIONS: [&str; 42] = [
    "Rhapsodies of Vana'diel",
    "Resonance",
    "Emissary from the Seas",
    "Set Free",
    "The Beginning",
    "Flames of Prayer",
    "The Path Untraveled",
    "At the Heaven's Door",
    "The Lion's Roar",
    "Eddies of Despair I",
    "A Land After Time",
    "Fate's Call",
    "What Lies Beyond",
    "The Ties that Bind",
    "Impurity",
    "The Lost Avatar",
    "Volto Oscuro",
    "Ring My Bell",
    "Spirits Awoken",
    "Crashing Waves",
    "Call to Serve",
    "Numbering Days",
    "Inescapable Binds",
    "Ever Forward",
    "Aphmau's Light",
    "Reunited",
    "Take Wing",
    "Prime Number",
    "From the Ruins",
    "Cauterize",
    "Uncertain Destinations",
    "Ganged Up On",
    "Sacrifice",
    "Somber Dreams",
    "Of Light and Darkness",
    "Temporary Farewells",
    "Brushing Up",
    "Keep On Giving",
    "Past Imperfect",
    "The Cursed Temple",
    "Wisdom of Our Forefathers",
    "Where Divinities Collide",
];
pub const LINE: &str = "Rhapsodies of Vana'diel";

pub const RHAPSODIES: u8 = 0;
pub const RESONANCE: u8 = 1;
pub const EMISSARY: u8 = 2;
pub const SET_FREE: u8 = 3;
pub const THE_BEGINNING: u8 = 4;
pub const FLAMES_OF_PRAYER: u8 = 5;
pub const PATH_UNTRAVELED: u8 = 6;
pub const HEAVENS_DOOR: u8 = 7;
pub const LIONS_ROAR: u8 = 8;
pub const EDDIES_OF_DESPAIR: u8 = 9;
pub const LAND_AFTER_TIME: u8 = 10;
pub const FATES_CALL: u8 = 11;
pub const WHAT_LIES_BEYOND: u8 = 12;
pub const TIES_THAT_BIND: u8 = 13;
pub const IMPURITY: u8 = 14;
pub const LOST_AVATAR: u8 = 15;
pub const VOLTO_OSCURO: u8 = 16;
pub const RING_MY_BELL: u8 = 17;
pub const SPIRITS_AWOKEN: u8 = 18;
pub const CRASHING_WAVES: u8 = 19;
pub const CALL_TO_SERVE: u8 = 20;
pub const NUMBERING_DAYS: u8 = 21;
pub const INESCAPABLE_BINDS: u8 = 22;
pub const EVER_FORWARD: u8 = 23;
pub const APHMAUS_LIGHT: u8 = 24;
pub const REUNITED: u8 = 25;
pub const TAKE_WING: u8 = 26;
pub const PRIME_NUMBER: u8 = 27;
pub const FROM_THE_RUINS: u8 = 28;
pub const CAUTERIZE: u8 = 29;
/// Completed with Cauterize; never current.
pub const UNCERTAIN_DESTINATIONS: u8 = 30;
pub const GANGED_UP_ON: u8 = 31;
pub const SACRIFICE: u8 = 32;
pub const SOMBER_DREAMS: u8 = 33;
pub const OF_LIGHT_AND_DARKNESS: u8 = 34;
pub const TEMPORARY_FAREWELLS: u8 = 35;
pub const BRUSHING_UP: u8 = 36;
pub const KEEP_ON_GIVING: u8 = 37;
pub const PAST_IMPERFECT: u8 = 38;
pub const THE_CURSED_TEMPLE: u8 = 39;
pub const WISDOM_OF_OUR_FOREFATHERS: u8 = 40;
pub const WHERE_DIVINITIES_COLLIDE: u8 = 41;
/// Where the line stops: Temporary Farewells is current and waits.
pub const STOP: u8 = WHERE_DIVINITIES_COLLIDE;

/// The main job level the first scene needs.
pub const LEVEL: u8 = 3;
/// The nation rank Fate's Call needs (LandSandBoat: above 5).
pub const FATES_CALL_RANK: u8 = 6;

/// `crate::mission_line::ZILART` index of The Celestial Nexus (its
/// completion lets Lion's ghost appear in the scenes).
const CELESTIAL_NEXUS: u8 = 15;
/// `crate::mission_line::ZILART` index of The Temple of Uggalepih.
const ZILART_TEMPLE: u8 = 3;
/// `crate::mission_line::PROMATHIA` indices the line asks about.
mod cop {
    pub const DISTANT_BELIEFS: u8 = 5;
    pub const CALL_OF_THE_WYRMKING: u8 = 8;
    pub const VESSEL_WITHOUT_A_CAPTAIN: u8 = 9;
    pub const THE_ROAD_FORKS: u8 = 10;
    pub const DARKNESS_NAMED: u8 = 12;
    pub const SLANDEROUS_UTTERINGS: u8 = 16;
    pub const DESIRES_OF_EMPTINESS: u8 = 18;
    pub const THREE_PATHS: u8 = 19;
    pub const FOR_WHOM_THE_VERSE: u8 = 20;
    pub const A_PLACE_TO_RETURN: u8 = 21;
    pub const MORE_QUESTIONS: u8 = 22;
    pub const ONE_TO_BE_FEARED: u8 = 23;
    pub const FLAMES_IN_THE_DARKNESS: u8 = 25;
    pub const WARRIORS_PATH: u8 = 28;
    pub const GARDEN_OF_ANTIQUITY: u8 = 29;
    pub const WHEN_ANGELS_FALL: u8 = 31;
    pub const DAWN: u8 = 32;
}
/// `crate::wotg` (LandSandBoat's `xi.mission.id.wotg`) missions the line
/// asks about.
mod wotg {
    pub const THE_WILL_OF_THE_WORLD: u8 = 24;
    pub const FATE_IN_HAZE: u8 = 25;
    pub const FORK_IN_THE_ROAD: u8 = 49;
    pub const MAIDEN_OF_THE_DUSK: u8 = 50;
}

/// The story characters a mission needs present (LandSandBoat's
/// `xi.rhapsodies.character`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Character {
    Prishe,
    Tenzen,
    Aphmau,
    Lilisette,
    CaitSith,
}

/// What the line reads of the character's other lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// Main job level.
    pub level: u8,
    /// Rank in the character's nation.
    pub rank: u8,
    /// Support jobs unlocked (LandSandBoat's `hasJob(0)`).
    pub support: bool,
    /// Rise of the Zilart steps completed (`mission_line::ZILART`).
    pub zilart: u8,
    /// Chains of Promathia steps completed: the current step's index.
    pub cop: u8,
    /// Treasures of Aht Urhgan steps completed: the current step's index.
    pub toau: u8,
    /// Wings of the Goddess's current mission (`crate::wotg`).
    pub wotg: u8,
}

impl Context {
    /// Lion's ghost appears (Rise of the Zilart's The Celestial Nexus done).
    fn lion(self) -> i32 {
        i32::from(self.zilart > CELESTIAL_NEXUS)
    }
    /// Whether `c` is away on the character's own line now
    /// (LandSandBoat's `xi.rhapsodies.unavailability`).
    pub fn away(self, c: Character) -> bool {
        use cop::*;
        match c {
            Character::Prishe => matches!(
                self.cop,
                DARKNESS_NAMED
                    | SLANDEROUS_UTTERINGS
                    | DESIRES_OF_EMPTINESS
                    | THREE_PATHS
                    | FOR_WHOM_THE_VERSE
                    | A_PLACE_TO_RETURN
                    | MORE_QUESTIONS
                    | ONE_TO_BE_FEARED
                    | WARRIORS_PATH
                    | GARDEN_OF_ANTIQUITY
                    | WHEN_ANGELS_FALL
                    | DAWN
            ),
            Character::Tenzen => matches!(
                self.cop,
                CALL_OF_THE_WYRMKING
                    | VESSEL_WITHOUT_A_CAPTAIN
                    | DESIRES_OF_EMPTINESS
                    | WARRIORS_PATH
                    | GARDEN_OF_ANTIQUITY
                    | WHEN_ANGELS_FALL
                    | DAWN
            ),
            Character::Aphmau => matches!(self.toau, 0..=10 | 18..=20 | 25..=45),
            Character::Lilisette => {
                matches!(self.wotg, 0..=4 | 19..=24 | 37..=46 | 51..=53)
            }
            Character::CaitSith => matches!(self.wotg, 0 | 1 | 51..=53),
        }
    }
    /// Whether every character mission `m` needs is present
    /// (LandSandBoat's `xi.rhapsodies.charactersAvailable`).
    pub fn present(self, m: u8) -> bool {
        use Character::*;
        let needs: &[Character] = match m {
            RING_MY_BELL | CRASHING_WAVES | CALL_TO_SERVE => &[Tenzen],
            NUMBERING_DAYS | INESCAPABLE_BINDS => &[Tenzen, Prishe],
            EVER_FORWARD => &[Prishe],
            TAKE_WING | PRIME_NUMBER | FROM_THE_RUINS => &[Tenzen, Aphmau],
            CAUTERIZE | UNCERTAIN_DESTINATIONS => &[CaitSith],
            GANGED_UP_ON => &[Lilisette],
            SACRIFICE | SOMBER_DREAMS | OF_LIGHT_AND_DARKNESS => &[Lilisette, CaitSith],
            // LandSandBoat lists Spirits Awoken, Reunited, The Cursed Temple
            // and Wisdom of Our Forefathers too, but its scripts of them do
            // not ask.
            PAST_IMPERFECT => &[Tenzen],
            _ => &[],
        };
        needs.iter().all(|c| !self.away(*c))
    }
}

/// A line of the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// A mission completed (its index).
    Completed(u8),
    /// A key item obtained.
    Obtained(u16),
    /// Items handed over (id, count).
    HandedItems(u16, u16),
    /// A monster called (engine text).
    Called(&'static str),
    /// A monster fallen (engine text).
    Fallen(&'static str),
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
            Self::HandedItems(i, n) => format!(
                "You hand over {n} x {}.",
                crate::inventory::Item::decode(u32::from(i))
                    .map_or_else(|_| crate::quest_log::item_name(i), |i| i.label().to_owned())
            ),
            Self::Called(name) => format!("{name} appears!"),
            Self::Fallen(name) => format!("{name} falls."),
            Self::Text(t) => t.to_owned(),
        }
    }
}

/// Engine text (ENGINE-AUTHORED).
pub mod text {
    pub const NOTHING: &str = "You find nothing out of the ordinary.";
    pub const TELEPOINT: &str =
        "The Shattered Telepoint hums faintly. A voice from beyond it speaks of a path no one has walked before.";
    pub const LETTER: &str =
        "Show the letter to Isacio in Selbina or Vera in Mhaura, with a main job of level 18 or higher, to unlock support jobs.";
    pub const CETUS_FIRST: &str = "A sense of foreboding fills the air.";
    pub const SIREN_FIRST: &str = "Something stirs in the depths of the jungle.";
    pub const COAST: &str = "Iroha waits for the dish she asked for.";
    pub const NOT_YET: &str = "You cannot progress in this mission now.";
}

/// What a talk, an arrival or an area does: the owned event (in `zone`, or
/// in `table` when it is a second event table's; `event` 0 plays none), its
/// answer, the battle-log lines and what it takes, calls or sends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beat {
    pub zone: u16,
    pub event: u16,
    pub params: Option<[i32; 8]>,
    /// The event file the event is in when it is not `zone`'s own.
    pub table: Option<u16>,
    /// The answer that keeps the outcome (another brings back the record
    /// and key items before it).
    pub keeps: Option<i32>,
    /// The one answer that does not keep the outcome (any other does).
    pub refuses: Option<i32>,
    /// The kept answer sends the character to Norg's Home Point.
    pub to_norg: bool,
    /// The event's end carries the character to this
    /// `warp_network::Network::Level99` destination (on the answer `keeps`,
    /// or on any answer without one); another answer withdraws the way and
    /// keeps the record as the talk left it.
    pub to: Option<u8>,
    pub log: Vec<Log>,
    /// The items the talk takes.
    pub takes: Option<(u16, u16)>,
    /// The monster the talk calls.
    pub calls: Option<u32>,
    /// The speaker's page (engine text).
    pub page: Option<&'static str>,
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
    fn whitegate(event: u16, params: Option<[i32; 8]>) -> Self {
        Self {
            table: Some(crate::aht_urhgan_events::SECOND_TABLE),
            ..Self::event(AHT_URHGAN_WHITEGATE, event, params)
        }
    }
    fn page(zone: u16, page: &'static str) -> Self {
        Self {
            zone,
            page: Some(page),
            ..Self::default()
        }
    }
    fn with(mut self, log: impl IntoIterator<Item = Log>) -> Self {
        self.log.extend(log);
        self
    }
}

/// Up to eight parameters.
fn params(p: &[i32]) -> Option<[i32; 8]> {
    let mut out = [0; 8];
    out[..p.len()].copy_from_slice(p);
    Some(out)
}
/// Only the eighth parameter (LandSandBoat's `{ [7] = value }`).
fn eighth(v: i32) -> Option<[i32; 8]> {
    params(&[0, 0, 0, 0, 0, 0, 0, v])
}

/// Where a point lies on a trigger area's ground plane.
fn inside(area: ([f32; 2], [f32; 2]), x: f32, z: f32) -> bool {
    let ([x0, z0], [x1, z1]) = area;
    (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
}

/// The alter ego ciphers the line hands out (LandSandBoat's rov mission
/// rewards): the mission whose completion gives each. LandSandBoat gives
/// Nashmeira II's at Ever Forward or Aphmau's Light, whichever completes
/// first.
pub const CIPHERS: [(u8, crate::inventory::Item); 6] = [
    (LAND_AFTER_TIME, crate::inventory::Item::CipherLionII),
    (VOLTO_OSCURO, crate::inventory::Item::CipherZeidII),
    (CRASHING_WAVES, crate::inventory::Item::CipherTenzenII),
    (CALL_TO_SERVE, crate::inventory::Item::CipherPrisheII),
    (EVER_FORWARD, crate::inventory::Item::CipherNashmeiraII),
    (GANGED_UP_ON, crate::inventory::Item::CipherLilisetteII),
];
/// The ciphers whose mission `record` has completed.
pub fn owed_ciphers(record: Record) -> impl Iterator<Item = crate::inventory::Item> {
    CIPHERS
        .into_iter()
        .filter(move |(m, _)| record.mission > *m)
        .map(|(_, item)| item)
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"ROV1";

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"rov-v3:steps-0-41:stop-41:path-1-2:flags-blocked,siren,shown,maw,sent,cetus,conflux,early:dish-0-3:keys-in-quest-log",
    )
}

/// The rules of the records of the builds that stopped at Temporary
/// Farewells; such a record is a valid record of these rules (it holds no
/// dish and an earlier step) and is read as one.
fn identity_v2() -> u64 {
    crate::area::fingerprint(
        b"rov-v2:steps-0-35:stop-35:path-1-2:flags-blocked,siren,shown,maw,sent,cetus,conflux:keys-in-quest-log",
    )
}

/// The rules of the records of the builds that stopped at Sacrifice; such a
/// record is a valid record of these rules (its steps and flags are a
/// subset of them) and is read as one.
fn identity_v1() -> u64 {
    crate::area::fingerprint(
        b"rov-v1:steps-0-32:stop-32:path-1-2:flags-blocked,siren,shown,maw:keys-in-quest-log",
    )
}

/// Record flags.
/// A Land After Time was seen below nation rank 6 (What Lies Beyond's
/// fifth parameter).
const BLOCKED: u8 = 1 << 0;
/// The Lost Avatar's Siren has fallen.
const SIREN_DOWN: u8 = 1 << 1;
/// The current mission's "not yet" scene has played (10245, 402, 185), or
/// The Cursed Temple's arrival scene (93).
const SHOWN: u8 = 1 << 2;
/// Prime Number's scene in The Shrouded Maw waits.
const MAW_SCENE: u8 = 1 << 3;
/// Sacrifice's Ornate Door has sent the character to Grauberg [S]
/// (LandSandBoat's status 2).
const SENT: u8 = 1 << 4;
/// Somber Dreams' Cetus has fallen (status 1).
const CETUS_DOWN: u8 = 1 << 5;
/// Somber Dreams' first ??? has played 48 (status 2).
const CONFLUX: u8 = 1 << 6;
/// The Cursed Temple began before Rise of the Zilart's The Temple of
/// Uggalepih was done.
const EARLY: u8 = 1 << 7;

/// The character's place on the line (kept beside the save,
/// `world_host::rov`). A default record has not begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// The current step's index.
    mission: u8,
    /// The path Resonance chose: 1 Selbina, 2 Mhaura (0 before it).
    path: u8,
    flags: u8,
    /// The dish Brushing Up's answer chose ([`DISHES`], 1 to 3; 0: none
    /// chosen, read as the first), while Keep On Giving is current.
    dish: u8,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The current step's index.
    pub fn mission(self) -> u8 {
        self.mission
    }
    /// A record at `mission` on `path` (tests).
    #[cfg(test)]
    pub(crate) fn at(mission: u8, path: u8) -> Self {
        let r = Self {
            mission,
            path,
            flags: 0,
            dish: 0,
        };
        r.validate().unwrap();
        r
    }
    /// The path Resonance chose (1 Selbina, 2 Mhaura).
    pub fn path(self) -> u8 {
        self.path
    }
    /// The items the current step asks to be handed over (item, count).
    pub fn asks(self) -> Option<(u16, u16)> {
        match (self.mission, self.path) {
            (SET_FREE, 1) => Some((BEE_POLLEN, SET_FREE_COUNT)),
            (SET_FREE, 2) => Some((MANDRAGORA_DEWDROP, SET_FREE_COUNT)),
            (KEEP_ON_GIVING, _) => Some(DISHES[usize::from(self.dish.saturating_sub(1))]),
            _ => None,
        }
    }
    /// Brushing Up's kept answer: the dish asked for. Nothing when another
    /// step is current or the dish is chosen.
    pub fn choose_dish(&mut self, option: i32) {
        if self.mission == KEEP_ON_GIVING && self.dish == 0 && (1..=3).contains(&option) {
            self.dish = option as u8;
        }
    }
    /// The Temple of Uggalepih done while The Cursed Temple was current
    /// moves the line on to Wisdom of Our Forefathers.
    fn temple_done(&mut self, keys: &mut Ledger, cx: Context) -> Vec<Log> {
        if self.mission == THE_CURSED_TEMPLE && self.has(EARLY) && cx.zilart > ZILART_TEMPLE {
            self.complete(keys)
        } else {
            Vec::new()
        }
    }
    fn has(self, flag: u8) -> bool {
        self.flags & flag != 0
    }
    /// The step's own key item.
    fn reward(m: u8) -> Option<u16> {
        match m {
            THE_BEGINNING => Some(REISENJIMA_SANCTORIUM_ORB),
            FLAMES_OF_PRAYER => Some(RHAPSODY_IN_WHITE),
            LAND_AFTER_TIME => Some(RHAPSODY_IN_UMBER),
            LOST_AVATAR => Some(RHAPSODY_IN_AZURE),
            FROM_THE_RUINS => Some(RHAPSODY_IN_CRIMSON),
            CAUTERIZE => Some(LIGHTSWORM),
            _ => None,
        }
    }
    /// Complete the current step: its key item, the next step (Ever Forward
    /// at the Imperial Whitegate and Cauterize complete the step after them
    /// too), the step's own flags cleared.
    fn complete(&mut self, keys: &mut Ledger) -> Vec<Log> {
        let done = self.mission;
        let mut log = vec![Log::Completed(done)];
        if let Some(k) = Self::reward(done) {
            if keys.give_key(k) {
                log.push(Log::Obtained(k));
            }
        }
        self.flags &= !(SIREN_DOWN | SHOWN | SENT | CETUS_DOWN | CONFLUX | EARLY);
        self.dish = 0;
        if done == WHAT_LIES_BEYOND {
            self.flags &= !BLOCKED;
        }
        self.mission = match done {
            CAUTERIZE => {
                log.push(Log::Completed(UNCERTAIN_DESTINATIONS));
                GANGED_UP_ON
            }
            m => m + 1,
        };
        log
    }
    pub fn validate(self) -> Result<(), String> {
        let m = self.mission;
        let bad = m > STOP
            || m == UNCERTAIN_DESTINATIONS
            || self.path > 2
            || ((m > RESONANCE) != (self.path != 0))
            || (self.has(BLOCKED) && !(FATES_CALL..=WHAT_LIES_BEYOND).contains(&m))
            || (self.has(SIREN_DOWN) && m != LOST_AVATAR)
            || (self.has(SHOWN)
                && !matches!(
                    m,
                    CRASHING_WAVES | CALL_TO_SERVE | GANGED_UP_ON | THE_CURSED_TEMPLE
                ))
            || (self.has(MAW_SCENE) && m <= PRIME_NUMBER)
            || (self.has(SENT) && m != SACRIFICE)
            || ((self.has(CETUS_DOWN) || self.has(CONFLUX)) && m != SOMBER_DREAMS)
            || (self.has(CETUS_DOWN) && self.has(CONFLUX))
            || (self.has(EARLY) && m != THE_CURSED_TEMPLE)
            || self.dish > 3
            || (self.dish != 0 && m != KEEP_ON_GIVING);
        if bad {
            return Err("Invalid Rhapsodies of Vana'diel record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.mission;
        b[13] = self.path;
        b[14] = self.flags;
        b[15] = self.dish;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid Rhapsodies of Vana'diel record extent")?;
        if &b[..4] != MAGIC
            || ![identity(), identity_v2(), identity_v1()]
                .contains(&u64::from_le_bytes(b[4..12].try_into().unwrap()))
        {
            return Err("Invalid Rhapsodies of Vana'diel record rules/header".into());
        }
        let out = Self {
            mission: b[12],
            path: b[13],
            flags: b[14],
            dish: b[15],
        };
        out.validate()?;
        Ok(out)
    }

    /// Arriving in `zone` from `from`. The arrival's scene, if any.
    pub fn arrive(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        from: Option<u16>,
        cx: Context,
    ) -> Option<Beat> {
        // Prime Number's follow-up in The Shrouded Maw.
        if zone == SHROUDED_MAW && self.has(MAW_SCENE) {
            self.flags &= !MAW_SCENE;
            return Some(Beat::event(zone, 12, None));
        }
        if zone == TEMPLE_OF_UGGALEPIH {
            let log = self.temple_done(keys, cx);
            if !log.is_empty() {
                return Some(
                    Beat {
                        zone,
                        ..Beat::default()
                    }
                    .with(log),
                );
            }
        }
        let town = NATION_TOWNS.contains(&zone);
        let m = self.mission;
        let event = match m {
            RHAPSODIES if town && cx.level >= LEVEL => Beat::event(zone, 30035, None),
            RESONANCE if matches!(zone, SELBINA | MHAURA) => {
                let (path, event) = if zone == SELBINA { (1, 176) } else { (2, 368) };
                self.path = path;
                Beat::event(zone, event, None)
            }
            FATES_CALL if town && cx.rank >= FATES_CALL_RANK => Beat::event(zone, 30036, None),
            SPIRITS_AWOKEN if zone == LOWER_DELKFUTTS_TOWER && from == Some(QUFIM_ISLAND) => {
                let vessel = i32::from(cx.cop >= cop::THE_ROAD_FORKS);
                Beat::event(zone, 51, params(&[0, vessel]))
            }
            CALL_TO_SERVE if zone == PORT_JEUNO => {
                if !cx.present(m) {
                    if self.has(SHOWN) {
                        return None;
                    }
                    self.flags |= SHOWN;
                    return Some(Beat::event(zone, 402, None));
                }
                let darkness = if cx.cop > cop::DARKNESS_NAMED { 2 } else { 0 };
                Beat::event(zone, 399, params(&[0, darkness, 1, 1]))
            }
            INESCAPABLE_BINDS if zone == AHT_URHGAN_WHITEGATE && cx.present(m) => {
                let toau = i32::from(cx.toau >= crate::mission_line::ROYAL_PUPPETEER)
                    + i32::from(cx.toau > crate::mission_line::PASSING_GLORY);
                let cop = i32::from(cx.cop > cop::WARRIORS_PATH);
                Beat::whitegate(165, params(&[toau, 0, cop]))
            }
            EVER_FORWARD if town && cx.toau >= crate::mission_line::ROYAL_PUPPETEER => {
                self.flags &= !(SIREN_DOWN | SHOWN);
                self.mission = APHMAUS_LIGHT;
                return Some(Beat::event(zone, 30039, None).with([Log::Completed(EVER_FORWARD)]));
            }
            PRIME_NUMBER if zone == ALZADAAL_UNDERSEA_RUINS => {
                let log = self.complete(keys);
                self.flags |= MAW_SCENE;
                return Some(Beat::event(zone, 124, None).with(log));
            }
            GANGED_UP_ON if zone == SOUTHERN_SAN_DORIA_S => {
                if !cx.present(m) {
                    if self.has(SHOWN) {
                        return None;
                    }
                    self.flags |= SHOWN;
                    return Some(Beat::event(zone, 185, None));
                }
                let haze = i32::from(cx.wotg >= wotg::FATE_IN_HAZE);
                Beat::event(zone, 183, params(&[haze, haze]))
            }
            // Eddies of Despair I: the arrival the Confluence's 64 carried
            // the character to (its update reply's value as the eighth
            // parameter).
            EDDIES_OF_DESPAIR if zone == ESCHA_ZITAH => Beat::event(zone, 1, eighth(2 * cx.lion())),
            SACRIFICE if zone == GRAUBERG_S && self.has(SENT) => Beat::event(zone, 47, None),
            SACRIFICE
                if zone == WALK_OF_ECHOES && cx.wotg < wotg::FATE_IN_HAZE && cx.present(m) =>
            {
                return Some(Beat::event(zone, 26, None));
            }
            SOMBER_DREAMS
                if zone == WALK_OF_ECHOES
                    && from == Some(GRAUBERG_S)
                    && self.has(CONFLUX)
                    && cx.present(m) =>
            {
                let maiden = if cx.wotg > wotg::MAIDEN_OF_THE_DUSK {
                    3
                } else {
                    0
                };
                let log = self.complete(keys);
                return Some(Beat {
                    keeps: Some(1),
                    ..Beat::event(zone, 28, params(&[maiden])).with(log)
                });
            }
            THE_CURSED_TEMPLE
                if zone == TEMPLE_OF_UGGALEPIH && cx.zilart > ZILART_TEMPLE && !self.has(SHOWN) =>
            {
                self.flags |= SHOWN;
                return Some(Beat::event(zone, 93, None));
            }
            _ => return None,
        };
        let log = self.complete(keys);
        Some(event.with(log))
    }

    /// Standing at (`x`, `z`) in `zone`: a trigger area's scene, if any.
    pub fn area(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        x: f32,
        z: f32,
        cx: Context,
    ) -> Option<Beat> {
        match self.mission {
            CRASHING_WAVES if zone == RULUDE_GARDENS && inside(RULUDE_AREA, x, z) => {
                if cx.present(CRASHING_WAVES) && cx.cop > cop::VESSEL_WITHOUT_A_CAPTAIN {
                    let progressed = i32::from(cx.cop >= cop::DARKNESS_NAMED);
                    let current = i32::from(cx.cop > cop::DARKNESS_NAMED);
                    let log = self.complete(keys);
                    Some(
                        Beat::event(zone, 10244, params(&[progressed, progressed, current, 0]))
                            .with(log),
                    )
                } else if !self.has(SHOWN) {
                    self.flags |= SHOWN;
                    Some(Beat::event(zone, 10245, None))
                } else {
                    None
                }
            }
            TAKE_WING if zone == AHT_URHGAN_WHITEGATE && inside(WHITEGATE_AREA, x, z) => {
                let path = i32::from(cx.cop > cop::WARRIORS_PATH);
                let log = self.complete(keys);
                Some(Beat::whitegate(168, params(&[path])).with(log))
            }
            _ => None,
        }
    }

    /// Speaking to (or examining) the line's `actor` in `zone`. `held`: the
    /// three items Set Free asks of this path are held.
    pub fn talk(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        actor: u32,
        cx: Context,
        held: bool,
    ) -> Option<Beat> {
        let m = self.mission;
        let path = self.path;
        // A step completed at once.
        let done = |r: &mut Self, keys: &mut Ledger, beat: Beat| {
            let log = r.complete(keys);
            Some(beat.with(log))
        };
        match (m, zone, actor) {
            (EMISSARY, SELBINA, NAILLINA) if path == 1 => {
                let log = self.complete(keys);
                Some(Beat {
                    keeps: Some(1),
                    ..Beat::event(zone, 14, eighth(1)).with(log)
                })
            }
            (EMISSARY, MHAURA, NUMI_ADALIGO) if path == 2 => {
                let log = self.complete(keys);
                Some(Beat {
                    keeps: Some(1),
                    ..Beat::event(zone, 50, eighth(1)).with(log)
                })
            }
            (SET_FREE, SELBINA, ABELARD) if path == 1 => {
                Some(self.set_free(keys, zone, (178, 181), BEE_POLLEN, held, cx))
            }
            (SET_FREE, MHAURA, EKOKOKO) if path == 2 => {
                Some(self.set_free(keys, zone, (370, 373), MANDRAGORA_DEWDROP, held, cx))
            }
            (THE_BEGINNING, SELBINA, PACOMART) if path == 1 => Some(Beat {
                keeps: Some(1),
                to_norg: true,
                ..Beat::event(zone, 179, None)
            }),
            (THE_BEGINNING, MHAURA, TONASAV) if path == 2 => Some(Beat {
                keeps: Some(1),
                to_norg: true,
                ..Beat::event(zone, 371, None)
            }),
            (THE_BEGINNING, NORG, OAKEN_DOOR) => done(self, keys, Beat::event(zone, 276, None)),
            (THE_BEGINNING, NORG, HEILLAL) => Some(Beat::event(zone, 281, None)),
            (FLAMES_OF_PRAYER, NORG, OAKEN_DOOR) => {
                let rank3 = i32::from(cx.rank >= 3);
                done(self, keys, Beat::event(zone, 277, eighth(rank3)))
            }
            (PATH_UNTRAVELED, z, a) if telepoint(z, a).is_some() => {
                let t = telepoint(z, a)?;
                done(
                    self,
                    keys,
                    Beat {
                        page: Some(text::TELEPOINT),
                        ..Beat::event(zone, t.untraveled, eighth(cx.lion()))
                    },
                )
            }
            (HEAVENS_DOOR, QUFIM_ISLAND, UNDULATING_CONFLUENCE) => {
                done(self, keys, Beat::event(zone, 63, eighth(cx.lion())))
            }
            (LIONS_ROAR, QUFIM_ISLAND, UNDULATING_CONFLUENCE) => Some(Beat {
                zone,
                calls: Some(OPHIOTAURUS),
                ..Beat::default().with([Log::Called("Ophiotaurus")])
            }),
            // The mission completes on the arrival in Escha - Zi'Tah.
            (EDDIES_OF_DESPAIR, QUFIM_ISLAND, UNDULATING_CONFLUENCE) => Some(Beat {
                to: crate::level99_areas::way_into(QUFIM_ISLAND, ESCHA_ZITAH),
                ..Beat::event(zone, 64, eighth(cx.lion()))
            }),
            (LAND_AFTER_TIME, z, a) if telepoint(z, a).is_some() => {
                let t = telepoint(z, a)?;
                let rank6 = cx.rank >= 6;
                let beat = Beat::event(
                    zone,
                    t.after_time,
                    params(&[i32::from(zone), 0, 0, 0, 0, 0, i32::from(rank6), cx.lion()]),
                );
                let log = self.complete(keys);
                if !rank6 {
                    self.flags |= BLOCKED;
                }
                Some(beat.with(log))
            }
            (WHAT_LIES_BEYOND, NORG, OAKEN_DOOR) => {
                let blocked = i32::from(self.has(BLOCKED));
                done(
                    self,
                    keys,
                    Beat::event(zone, 278, params(&[0, 0, 0, 0, 0, blocked])),
                )
            }
            (TIES_THAT_BIND, SEA_SERPENT_GROTTO, GROTTO_QM) => {
                done(self, keys, Beat::event(zone, 34, None))
            }
            (IMPURITY, YUHTUNGA_JUNGLE, JUNGLE_QM) => {
                done(self, keys, Beat::event(zone, 212, None))
            }
            (LOST_AVATAR, YUHTUNGA_JUNGLE, JUNGLE_QM) => {
                if self.has(SIREN_DOWN) {
                    done(self, keys, Beat::event(zone, 213, None))
                } else {
                    Some(Beat {
                        zone,
                        calls: Some(SIREN),
                        ..Beat::default().with([Log::Text(text::SIREN_FIRST), Log::Called("Siren")])
                    })
                }
            }
            (VOLTO_OSCURO, NORG, OAKEN_DOOR) => {
                let tenzen = i32::from(cx.cop >= cop::VESSEL_WITHOUT_A_CAPTAIN);
                done(self, keys, Beat::event(zone, 279, eighth(tenzen)))
            }
            (RING_MY_BELL, NORG, OAKEN_DOOR) => {
                if !cx.present(m) {
                    return Some(Beat::event(zone, 283, None));
                }
                let prishe = i32::from(cx.cop >= cop::DISTANT_BELIEFS);
                let tenzen = match cx.cop {
                    c if c >= cop::DAWN => 2,
                    c if c >= cop::VESSEL_WITHOUT_A_CAPTAIN => 1,
                    _ => 0,
                };
                done(
                    self,
                    keys,
                    Beat::event(zone, 284, params(&[tenzen, prishe])),
                )
            }
            (NUMBERING_DAYS, UPPER_JEUNO, MARBLE_BRIDGE_DOOR) => {
                let promathia = i32::from(cx.cop > cop::DARKNESS_NAMED)
                    + i32::from(cx.cop >= cop::FLAMES_IN_THE_DARKNESS);
                done(
                    self,
                    keys,
                    Beat::event(zone, 10221, params(&[0, promathia, 1, 0])),
                )
            }
            (EVER_FORWARD | APHMAUS_LIGHT, AHT_URHGAN_WHITEGATE, IMPERIAL_WHITEGATE) => {
                if cx.toau < crate::mission_line::ROYAL_PUPPETEER {
                    return Some(Beat::page(zone, text::NOT_YET));
                }
                let mut log = Vec::new();
                if m == EVER_FORWARD {
                    log.push(Log::Completed(EVER_FORWARD));
                }
                log.push(Log::Completed(APHMAUS_LIGHT));
                self.flags &= !(SIREN_DOWN | SHOWN);
                self.mission = REUNITED;
                Some(Beat::whitegate(166, None).with(log))
            }
            (REUNITED, AHT_URHGAN_WHITEGATE, NADEEY) => {
                done(self, keys, Beat::whitegate(167, params(&[1])))
            }
            (FROM_THE_RUINS, AHT_URHGAN_WHITEGATE, IMPERIAL_WHITEGATE) => {
                let will = i32::from(cx.wotg > wotg::THE_WILL_OF_THE_WORLD);
                done(self, keys, Beat::whitegate(169, params(&[0, will])))
            }
            (SACRIFICE, WALK_OF_ECHOES, ORNATE_DOOR) if !self.has(SENT) => {
                if !cx.present(m) {
                    return Some(Beat::page(zone, text::NOT_YET));
                }
                self.flags |= SENT;
                Some(Beat {
                    to: Some(crate::level99_areas::sacrifice_index()),
                    ..Beat::event(zone, 27, params(&[0, 0, 0, 3000]))
                })
            }
            (SOMBER_DREAMS, GRAUBERG_S, QM_CETUS) => {
                if self.has(CETUS_DOWN) {
                    self.flags = (self.flags & !CETUS_DOWN) | CONFLUX;
                    Some(Beat::event(zone, 48, None))
                } else if self.has(CONFLUX) {
                    None
                } else {
                    Some(Beat {
                        zone,
                        calls: Some(CETUS),
                        ..Beat::default().with([Log::Text(text::CETUS_FIRST), Log::Called("Cetus")])
                    })
                }
            }
            (SOMBER_DREAMS, GRAUBERG_S, QM_CONFLUX) if self.has(CONFLUX) => Some(Beat {
                keeps: Some(99),
                to: crate::level99_areas::way_into(GRAUBERG_S, WALK_OF_ECHOES),
                ..Beat::event(zone, 49, params(&[89, 23, 2964, 0, 0, 6_881_300]))
            }),
            (OF_LIGHT_AND_DARKNESS, NORG, OAKEN_DOOR) => {
                done(self, keys, Beat::event(zone, 285, None))
            }
            (TEMPORARY_FAREWELLS, MISAREAUX_COAST, COAST_QM) => {
                done(self, keys, Beat::event(zone, 15, params(&[25, 23, 2964])))
            }
            (BRUSHING_UP, MISAREAUX_COAST, COAST_QM) => {
                let beat = Beat {
                    refuses: Some(0),
                    ..Beat::event(zone, 16, params(&[25]))
                };
                done(self, keys, beat)
            }
            (KEEP_ON_GIVING, MISAREAUX_COAST, COAST_QM) => {
                let (item, count) = self.asks()?;
                if !held {
                    return Some(Beat {
                        page: Some(text::COAST),
                        ..Beat::event(zone, 19, params(&[i32::from(self.dish.saturating_sub(1))]))
                    });
                }
                let zilart = if cx.zilart > CELESTIAL_NEXUS { 3 } else { 1 };
                let beat = Beat {
                    takes: Some((item, count)),
                    ..Beat::event(zone, 17, params(&[zilart, 23]))
                }
                .with([Log::HandedItems(item, count)]);
                done(self, keys, beat)
            }
            (PAST_IMPERFECT, NORG, OAKEN_DOOR) => {
                if !cx.present(m) {
                    return Some(Beat::page(zone, text::NOT_YET));
                }
                let temple =
                    i32::from(cx.zilart >= ZILART_TEMPLE) + i32::from(cx.zilart > ZILART_TEMPLE);
                let log = self.complete(keys);
                if cx.zilart <= ZILART_TEMPLE {
                    self.flags |= EARLY;
                }
                Some(Beat::event(zone, 286, params(&[temple])).with(log))
            }
            (THE_CURSED_TEMPLE | WISDOM_OF_OUR_FOREFATHERS, TEMPLE_OF_UGGALEPIH, GRANITE_DOOR) => {
                let mut log = self.temple_done(keys, cx);
                if self.mission == WISDOM_OF_OUR_FOREFATHERS {
                    log.extend(self.complete(keys));
                    let p = [0, 1, 1, neg(599), 318_489, neg(1237), 437_038];
                    return Some(Beat::event(zone, 94, params(&p)).with(log));
                }
                if cx.zilart <= ZILART_TEMPLE {
                    return Some(Beat::page(zone, text::NOT_YET));
                }
                log.extend(self.complete(keys));
                log.extend(self.complete(keys));
                let p = [1, 3, 340_159, neg(10), 323_822, neg(1813), 640_938];
                Some(Beat::event(zone, 94, params(&p)).with(log))
            }
            (CAUTERIZE, z, a) if maw(z, a).is_some() => {
                if !cx.present(m) {
                    return Some(Beat::page(zone, text::NOT_YET));
                }
                let w = maw(z, a)?;
                let mut p = w.params;
                p[1] = i32::from(cx.wotg >= wotg::FORK_IN_THE_ROAD);
                done(self, keys, Beat::event(zone, w.event, Some(p)))
            }
            _ => None,
        }
    }

    /// Set Free at Abelard or Ekokoko: the items handed over (178, 370) or
    /// the hint (181, 373).
    fn set_free(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        (trade, hint): (u16, u16),
        item: u16,
        held: bool,
        cx: Context,
    ) -> Beat {
        if !held {
            return Beat::event(zone, hint, None);
        }
        let support = i32::from(cx.support);
        let mut beat = Beat {
            takes: Some((item, SET_FREE_COUNT)),
            ..Beat::event(zone, trade, params(&[0, 0, 0, 0, 0, 0, support]))
        }
        .with([Log::HandedItems(item, SET_FREE_COUNT)]);
        if !cx.support && keys.give_key(GILGAMESHS_INTRODUCTORY_LETTER) {
            beat.log.push(Log::Obtained(GILGAMESHS_INTRODUCTORY_LETTER));
            beat.log.push(Log::Text(text::LETTER));
        }
        let log = self.complete(keys);
        beat.with(log)
    }

    /// Whether `monster` is wanted now (Ophiotaurus on The Lion's Roar,
    /// Siren on The Lost Avatar until her fall).
    pub fn wants(self, monster: u32) -> bool {
        match monster {
            OPHIOTAURUS => self.mission == LIONS_ROAR,
            SIREN => self.mission == LOST_AVATAR && !self.has(SIREN_DOWN),
            CETUS => self.mission == SOMBER_DREAMS && !self.has(CETUS_DOWN) && !self.has(CONFLUX),
            _ => false,
        }
    }

    /// `monster` defeated while wanted.
    pub fn defeated(&mut self, keys: &mut Ledger, monster: u32) -> Vec<Log> {
        if !self.wants(monster) {
            return Vec::new();
        }
        match monster {
            OPHIOTAURUS => {
                let mut log = vec![Log::Fallen("Ophiotaurus")];
                log.extend(self.complete(keys));
                log
            }
            CETUS => {
                self.flags |= CETUS_DOWN;
                vec![Log::Fallen("Cetus")]
            }
            _ => {
                self.flags |= SIREN_DOWN;
                vec![Log::Fallen("Siren")]
            }
        }
    }
}

/// The Shattered Telepoint of `zone` if `actor` is it.
pub fn telepoint(zone: u16, actor: u32) -> Option<&'static Telepoint> {
    TELEPOINTS.iter().find(|t| t.zone == zone && t.id == actor)
}

/// The Cavernous Maw's ??? of `zone` if `actor` is it.
pub fn maw(zone: u16, actor: u32) -> Option<&'static Maw> {
    MAWS.iter().find(|m| m.zone == zone && m.id == actor)
}

/// The line's undrawn markers of `zone`: (id, name, spot).
pub fn markers(zone: u16) -> Vec<(u32, &'static str, Vec3)> {
    let mut out = Vec::new();
    match zone {
        NORG => out.push((OAKEN_DOOR, "Oaken Door", OAKEN_DOOR_AT)),
        QUFIM_ISLAND => out.push((
            UNDULATING_CONFLUENCE,
            "Undulating Confluence",
            UNDULATING_CONFLUENCE_AT,
        )),
        MISAREAUX_COAST => out.push((COAST_QM, "???", COAST_QM_AT)),
        TEMPLE_OF_UGGALEPIH => out.push((GRANITE_DOOR, "Granite Door", GRANITE_DOOR_AT)),
        SEA_SERPENT_GROTTO => out.push((GROTTO_QM, "???", GROTTO_QM_AT)),
        YUHTUNGA_JUNGLE => out.push((JUNGLE_QM, "???", JUNGLE_QM_AT)),
        WALK_OF_ECHOES => out.push((ORNATE_DOOR, "Ornate Door", ORNATE_DOOR_AT)),
        GRAUBERG_S => {
            out.push((QM_CETUS, "???", QM_CETUS_AT));
            out.push((QM_CONFLUX, "???", QM_CONFLUX_AT));
        }
        _ => {}
    }
    out.extend(
        TELEPOINTS
            .iter()
            .filter(|t| t.zone == zone)
            .map(|t| (t.id, "Shattered Telepoint", t.at)),
    );
    out.extend(
        MAWS.iter()
            .filter(|m| m.zone == zone)
            .map(|m| (m.id, "???", m.at)),
    );
    out
}

/// Whether `id` is one of the line's undrawn markers in `zone`.
pub fn marker(zone: u16, id: u32) -> bool {
    markers(zone).iter().any(|(m, _, _)| *m == id)
}

/// Whether resident or marker `id` of `zone` speaks for the line.
pub fn actor(zone: u16, id: u32) -> bool {
    matches!(
        (zone, id),
        (SELBINA, NAILLINA | ABELARD | PACOMART)
            | (MHAURA, NUMI_ADALIGO | EKOKOKO | TONASAV)
            | (NORG, HEILLAL)
            | (UPPER_JEUNO, MARBLE_BRIDGE_DOOR)
            | (AHT_URHGAN_WHITEGATE, IMPERIAL_WHITEGATE | NADEEY)
    ) || marker(zone, id)
}

/// The journal's page of the line (engine text): the missions done and
/// what the current one asks. `None` before it begins.
pub fn journal(r: Record) -> Option<(String, String)> {
    if r.is_default() {
        return None;
    }
    let mut body = String::new();
    for m in 0..r.mission {
        body.push_str(&format!("{} — Completed\n", MISSIONS[usize::from(m)]));
    }
    let (town, man) = if r.path == 1 {
        (
            "Selbina",
            [
                "Naillina",
                "Abelard",
                "three Clumps of Bee Pollen",
                "Pacomart",
            ],
        )
    } else {
        (
            "Mhaura",
            [
                "Numi Adaligo",
                "Ekokoko",
                "three Mandragora Dewdrops",
                "Tonasav",
            ],
        )
    };
    let task = match r.mission {
        RESONANCE => "Visit Selbina or Mhaura.".to_owned(),
        EMISSARY => format!("Speak with {} in {town}.", man[0]),
        SET_FREE => format!("Bring {} to {} in {town}.", man[2], man[1]),
        THE_BEGINNING => format!(
            "Speak with {} in {town}, then examine the Oaken Door in Norg.",
            man[3]
        ),
        FLAMES_OF_PRAYER | WHAT_LIES_BEYOND | VOLTO_OSCURO | RING_MY_BELL | OF_LIGHT_AND_DARKNESS => {
            "Examine the Oaken Door in Norg.".to_owned()
        }
        PATH_UNTRAVELED | LAND_AFTER_TIME => "Examine a Shattered Telepoint in Konschtat Highlands, La Theine Plateau or Tahrongi Canyon.".to_owned(),
        HEAVENS_DOOR | LIONS_ROAR | EDDIES_OF_DESPAIR => {
            "Examine the Undulating Confluence on Qufim Island.".to_owned()
        }
        FATES_CALL => "Return to a city of your nation once you hold nation rank 6.".to_owned(),
        TIES_THAT_BIND => "Search the Sea Serpent Grotto.".to_owned(),
        IMPURITY | LOST_AVATAR => "Search the depths of the Yuhtunga Jungle.".to_owned(),
        SPIRITS_AWOKEN => "Enter Lower Delkfutt's Tower from Qufim Island.".to_owned(),
        CRASHING_WAVES => "Approach the palace in Ru'Lude Gardens.".to_owned(),
        CALL_TO_SERVE => "Visit Port Jeuno.".to_owned(),
        NUMBERING_DAYS => "Examine Door:\"Marble Bridge\" in Upper Jeuno.".to_owned(),
        INESCAPABLE_BINDS => "Travel to Aht Urhgan Whitegate.".to_owned(),
        EVER_FORWARD | APHMAUS_LIGHT => "Visit the Imperial Whitegate in Aht Urhgan Whitegate.".to_owned(),
        REUNITED => "Speak with Nadeey in Aht Urhgan Whitegate.".to_owned(),
        TAKE_WING => "Walk to the Shaharat Teahouse in Aht Urhgan Whitegate.".to_owned(),
        PRIME_NUMBER => "Enter the Alzadaal Undersea Ruins.".to_owned(),
        FROM_THE_RUINS => "Visit the Imperial Whitegate in Aht Urhgan Whitegate.".to_owned(),
        CAUTERIZE => "Search beside the Cavernous Maw of Batallia Downs, Rolanberry Fields or Sauromugue Champaign.".to_owned(),
        GANGED_UP_ON => "Travel to Southern San d'Oria [S].".to_owned(),
        SACRIFICE => "Enter the Walk of Echoes through the Veridical Conflux of Grauberg [S] and examine the Ornate Door.".to_owned(),
        SOMBER_DREAMS => "Search beside the Veridical Conflux of Grauberg [S].".to_owned(),
        TEMPORARY_FAREWELLS | BRUSHING_UP => "Search Misareaux Coast.".to_owned(),
        KEEP_ON_GIVING => {
            let (item, count) = r.asks().unwrap_or(DISHES[0]);
            format!(
                "Bring {count} x {} to the ??? of Misareaux Coast.",
                crate::quest_log::item_name(item)
            )
        }
        PAST_IMPERFECT => "Examine the Oaken Door in Norg.".to_owned(),
        THE_CURSED_TEMPLE => "Complete The Temple of Uggalepih (Rise of the Zilart), then examine the Granite Door in the north-east of the Temple of Uggalepih.".to_owned(),
        WISDOM_OF_OUR_FOREFATHERS => "Examine the Granite Door in the north-east of the Temple of Uggalepih.".to_owned(),
        _ => format!(
            "{} is not carried yet: the line stops here.",
            MISSIONS[usize::from(STOP)]
        ),
    };
    body.push_str(&task);
    Some((LINE.to_owned(), body))
}

/// Every owned event of the line (event file, event, parameters), for the
/// census. Whitegate's second table's events are keyed by its file number.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let p = |v: &[i32]| params(v).unwrap();
    let mut out: Vec<(u16, u16, [i32; 8])> = NATION_TOWNS
        .iter()
        .flat_map(|z| {
            [
                (*z, 30035, [0; 8]),
                (*z, 30036, [0; 8]),
                (*z, 30039, [0; 8]),
            ]
        })
        .collect();
    let table = crate::aht_urhgan_events::SECOND_TABLE;
    out.extend([
        (SELBINA, 176, [0; 8]),
        (MHAURA, 368, [0; 8]),
        (SELBINA, 14, eighth(1).unwrap()),
        (MHAURA, 50, eighth(1).unwrap()),
        (SELBINA, 178, p(&[0, 0, 0, 0, 0, 0, 0])),
        (SELBINA, 181, [0; 8]),
        (MHAURA, 370, p(&[0, 0, 0, 0, 0, 0, 0])),
        (MHAURA, 373, [0; 8]),
        (SELBINA, 179, [0; 8]),
        (MHAURA, 371, [0; 8]),
        (NORG, 276, [0; 8]),
        (NORG, 281, [0; 8]),
        (NORG, 277, eighth(1).unwrap()),
        (QUFIM_ISLAND, 63, [0; 8]),
        (QUFIM_ISLAND, 64, [0; 8]),
        (NORG, 278, [0; 8]),
        (SEA_SERPENT_GROTTO, 34, [0; 8]),
        (YUHTUNGA_JUNGLE, 212, [0; 8]),
        (YUHTUNGA_JUNGLE, 213, [0; 8]),
        (NORG, 279, [0; 8]),
        (NORG, 284, p(&[1, 1])),
        (NORG, 283, [0; 8]),
        (LOWER_DELKFUTTS_TOWER, 51, [0; 8]),
        (RULUDE_GARDENS, 10244, p(&[1, 1, 1, 0])),
        (RULUDE_GARDENS, 10245, [0; 8]),
        (PORT_JEUNO, 399, p(&[0, 2, 1, 1])),
        (PORT_JEUNO, 402, [0; 8]),
        (UPPER_JEUNO, 10221, p(&[0, 2, 1, 0])),
        (table, 165, [0; 8]),
        (table, 166, [0; 8]),
        (table, 167, p(&[1])),
        (table, 168, [0; 8]),
        (table, 169, [0; 8]),
        (ALZADAAL_UNDERSEA_RUINS, 124, [0; 8]),
        (SHROUDED_MAW, 12, [0; 8]),
        (SOUTHERN_SAN_DORIA_S, 183, [0; 8]),
        (SOUTHERN_SAN_DORIA_S, 185, [0; 8]),
        (ESCHA_ZITAH, 1, eighth(2).unwrap()),
        (WALK_OF_ECHOES, 26, [0; 8]),
        (WALK_OF_ECHOES, 27, p(&[0, 0, 0, 3000])),
        (GRAUBERG_S, 47, [0; 8]),
        (GRAUBERG_S, 48, [0; 8]),
        (GRAUBERG_S, 49, p(&[89, 23, 2964, 0, 0, 6_881_300])),
        (WALK_OF_ECHOES, 28, [0; 8]),
        (NORG, 285, [0; 8]),
        (MISAREAUX_COAST, 15, p(&[25, 23, 2964])),
        (MISAREAUX_COAST, 16, p(&[25])),
        (MISAREAUX_COAST, 17, p(&[1, 23])),
        (MISAREAUX_COAST, 19, [0; 8]),
        (NORG, 286, [0; 8]),
        (TEMPLE_OF_UGGALEPIH, 93, [0; 8]),
        (
            TEMPLE_OF_UGGALEPIH,
            94,
            p(&[1, 3, 340_159, neg(10), 323_822, neg(1813), 640_938]),
        ),
    ]);
    out.extend(TELEPOINTS.iter().flat_map(|t| {
        [
            (t.zone, t.untraveled, [0; 8]),
            (t.zone, t.after_time, p(&[i32::from(t.zone)])),
        ]
    }));
    out.extend(MAWS.iter().map(|m| (m.zone, m.event, m.params)));
    out
}

/// The zones of the line's events (Whitegate's second table under its file
/// number); a package bakes them into its events cache
/// (`scripts/game-recipe/events.zones`).
pub fn zones() -> Vec<u16> {
    let mut out: Vec<u16> = scenes().into_iter().map(|(z, _, _)| z).collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A character with every other line far enough along: nation rank 6,
    /// Chains of Promathia, Treasures of Aht Urhgan and Wings of the Goddess
    /// finished as far as the engine carries them.
    fn ready() -> Context {
        Context {
            level: 75,
            rank: 6,
            support: true,
            zilart: 21,
            cop: 33,
            toau: 48,
            wotg: 30,
        }
    }

    /// Walks the whole line to its stop on the record alone, the Mhaura path.
    #[test]
    fn the_line_walks_to_its_stop() {
        let cx = ready();
        let mut r = Record::default();
        let mut k = Ledger::default();
        // 1-1: a nation town at level 3.
        let low = Context { level: 2, ..cx };
        assert!(r.arrive(&mut k, 230, None, low).is_none());
        assert!(r.arrive(&mut k, SELBINA, None, cx).is_none());
        let b = r.arrive(&mut k, 241, Some(240), cx).unwrap();
        assert_eq!((b.zone, b.event), (241, 30035));
        assert_eq!(r.mission(), RESONANCE);
        // 1-2: Mhaura.
        let b = r.arrive(&mut k, MHAURA, None, cx).unwrap();
        assert_eq!(b.event, 368);
        assert_eq!(r.path(), 2);
        // 1-3: Numi Adaligo, not Naillina.
        assert!(r.talk(&mut k, SELBINA, NAILLINA, cx, false).is_none());
        let b = r.talk(&mut k, MHAURA, NUMI_ADALIGO, cx, false).unwrap();
        assert_eq!((b.event, b.keeps, b.params.unwrap()[7]), (50, Some(1), 1));
        // 1-4: the hint, then the dewdrops (support jobs locked: the letter).
        let locked = Context {
            support: false,
            ..cx
        };
        let b = r.talk(&mut k, MHAURA, EKOKOKO, locked, false).unwrap();
        assert_eq!((b.event, r.mission()), (373, SET_FREE));
        let b = r.talk(&mut k, MHAURA, EKOKOKO, locked, true).unwrap();
        assert_eq!((b.event, b.takes), (370, Some((MANDRAGORA_DEWDROP, 3))));
        assert!(k.has_key(GILGAMESHS_INTRODUCTORY_LETTER));
        // 1-5: Tonasav sends the character to Norg; the door completes it.
        let b = r.talk(&mut k, MHAURA, TONASAV, cx, false).unwrap();
        assert!(b.to_norg && b.keeps == Some(1) && b.event == 371);
        assert_eq!(r.mission(), THE_BEGINNING);
        assert_eq!(r.talk(&mut k, NORG, HEILLAL, cx, false).unwrap().event, 281);
        assert_eq!(
            r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap().event,
            276
        );
        assert!(k.has_key(REISENJIMA_SANCTORIUM_ORB));
        // 1-6.
        let b = r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[7]), (277, 1));
        assert!(k.has_key(RHAPSODY_IN_WHITE));
        // 1-7: a telepoint's own scene.
        let t = TELEPOINTS[1];
        let b = r.talk(&mut k, t.zone, t.id, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[7]), (14, 1));
        // 1-8 to 1-10 at the Confluence; Ophiotaurus between.
        let q = (QUFIM_ISLAND, UNDULATING_CONFLUENCE);
        assert_eq!(r.talk(&mut k, q.0, q.1, cx, false).unwrap().event, 63);
        assert!(!r.wants(OPHIOTAURUS) || r.mission() == LIONS_ROAR);
        let b = r.talk(&mut k, q.0, q.1, cx, false).unwrap();
        assert_eq!((b.event, b.calls), (0, Some(OPHIOTAURUS)));
        assert!(r.wants(OPHIOTAURUS) && !r.wants(SIREN));
        assert_eq!(
            r.defeated(&mut k, OPHIOTAURUS)[0],
            Log::Fallen("Ophiotaurus")
        );
        assert!(r.defeated(&mut k, OPHIOTAURUS).is_empty());
        let b = r.talk(&mut k, q.0, q.1, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[7]), (64, 1));
        // 64 carries the character to Escha - Zi'Tah, whose arrival plays 1
        // and completes 1-10.
        assert_eq!(
            b.to,
            crate::level99_areas::way_into(QUFIM_ISLAND, ESCHA_ZITAH)
        );
        assert!(b.log.is_empty() && r.mission() == EDDIES_OF_DESPAIR);
        assert!(r.arrive(&mut k, QUFIM_ISLAND, None, cx).is_none());
        let b = r
            .arrive(&mut k, ESCHA_ZITAH, Some(QUFIM_ISLAND), cx)
            .unwrap();
        assert_eq!((b.event, b.params.unwrap()[7]), (1, 2));
        assert!(b.log.contains(&Log::Completed(EDDIES_OF_DESPAIR)));
        // 1-11 below rank 6: blocked, and What Lies Beyond says so.
        let rank5 = Context { rank: 5, ..cx };
        let t = TELEPOINTS[2];
        let b = r.talk(&mut k, t.zone, t.id, rank5, false).unwrap();
        assert_eq!(b.event, 42);
        assert_eq!(b.params.unwrap(), [117, 0, 0, 0, 0, 0, 0, 1]);
        assert!(k.has_key(RHAPSODY_IN_UMBER));
        // 1-12 needs rank 6.
        assert!(r.arrive(&mut k, 230, None, rank5).is_none());
        assert_eq!(r.arrive(&mut k, 230, None, cx).unwrap().event, 30036);
        let b = r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[5]), (278, 1));
        // 1-14 to 1-16.
        assert_eq!(
            r.talk(&mut k, SEA_SERPENT_GROTTO, GROTTO_QM, cx, false)
                .unwrap()
                .event,
            34
        );
        let j = (YUHTUNGA_JUNGLE, JUNGLE_QM);
        assert_eq!(r.talk(&mut k, j.0, j.1, cx, false).unwrap().event, 212);
        assert_eq!(
            r.talk(&mut k, j.0, j.1, cx, false).unwrap().calls,
            Some(SIREN)
        );
        assert!(r.wants(SIREN));
        assert_eq!(r.defeated(&mut k, SIREN), vec![Log::Fallen("Siren")]);
        assert!(!r.wants(SIREN));
        assert_eq!(r.talk(&mut k, j.0, j.1, cx, false).unwrap().event, 213);
        assert!(k.has_key(RHAPSODY_IN_AZURE));
        // 1-17 and 1-18 at the door; Tenzen away first.
        assert_eq!(
            r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap().event,
            279
        );
        let away = Context {
            cop: cop::DAWN,
            ..cx
        };
        assert_eq!(
            r.talk(&mut k, NORG, OAKEN_DOOR, away, false).unwrap().event,
            283
        );
        assert_eq!(r.mission(), RING_MY_BELL);
        let b = r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap();
        assert_eq!(
            (b.event, b.params.unwrap()[..2].to_vec()),
            (284, vec![2, 1])
        );
        // 2-1: from Qufim Island only.
        assert!(r
            .arrive(&mut k, LOWER_DELKFUTTS_TOWER, Some(SELBINA), cx)
            .is_none());
        let b = r
            .arrive(&mut k, LOWER_DELKFUTTS_TOWER, Some(QUFIM_ISLAND), cx)
            .unwrap();
        assert_eq!((b.event, b.params.unwrap()[1]), (51, 1));
        // 2-2: Ru'Lude's area; before A Vessel Without a Captain, 10245 once.
        let early = Context { cop: 4, ..cx };
        assert!(r.area(&mut k, RULUDE_GARDENS, 0.0, 10.0, early).is_none());
        assert_eq!(
            r.area(&mut k, RULUDE_GARDENS, 0.0, 50.0, early)
                .unwrap()
                .event,
            10245
        );
        assert!(r.area(&mut k, RULUDE_GARDENS, 0.0, 50.0, early).is_none());
        let b = r.area(&mut k, RULUDE_GARDENS, 0.0, 50.0, cx).unwrap();
        assert_eq!(
            (b.event, b.params.unwrap()[..3].to_vec()),
            (10244, vec![1, 1, 1])
        );
        // 2-3, 2-4.
        assert_eq!(r.arrive(&mut k, PORT_JEUNO, None, cx).unwrap().event, 399);
        assert_eq!(
            r.talk(&mut k, UPPER_JEUNO, MARBLE_BRIDGE_DOOR, cx, false)
                .unwrap()
                .event,
            10221
        );
        // 2-5: Whitegate's second table.
        let b = r.arrive(&mut k, AHT_URHGAN_WHITEGATE, None, cx).unwrap();
        assert_eq!(
            (b.event, b.table, b.params.unwrap()[..3].to_vec()),
            (165, Some(1000), vec![2, 0, 1])
        );
        assert_eq!(r.mission(), EVER_FORWARD);
        // 2-7 by the nation route: Aphmau's Light, then the gate.
        let b = r.arrive(&mut k, 232, None, cx).unwrap();
        assert_eq!((b.event, r.mission()), (30039, APHMAUS_LIGHT));
        let w = (AHT_URHGAN_WHITEGATE, IMPERIAL_WHITEGATE);
        assert_eq!(r.talk(&mut k, w.0, w.1, cx, false).unwrap().event, 166);
        assert_eq!(r.mission(), REUNITED);
        assert_eq!(r.talk(&mut k, w.0, NADEEY, cx, false).unwrap().event, 167);
        // 2-11: the teahouse area.
        assert!(r.area(&mut k, w.0, 0.0, 0.0, cx).is_none());
        assert_eq!(r.area(&mut k, w.0, 80.0, -130.0, cx).unwrap().event, 168);
        // 2-12, then the Shrouded Maw's scene once.
        assert_eq!(
            r.arrive(&mut k, ALZADAAL_UNDERSEA_RUINS, None, cx)
                .unwrap()
                .event,
            124
        );
        assert_eq!(r.arrive(&mut k, SHROUDED_MAW, None, cx).unwrap().event, 12);
        assert!(r.arrive(&mut k, SHROUDED_MAW, None, cx).is_none());
        let b = r.talk(&mut k, w.0, w.1, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[1]), (169, 1));
        assert!(k.has_key(RHAPSODY_IN_CRIMSON));
        // 2-14: Cait Sith away, then a maw's ???.
        let m = MAWS[4];
        let gone = Context { wotg: 1, ..cx };
        assert_eq!(
            r.talk(&mut k, m.zone, m.id, gone, false).unwrap().page,
            Some(text::NOT_YET)
        );
        let b = r.talk(&mut k, m.zone, m.id, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[1]), (19, 0));
        assert!(b.log.contains(&Log::Completed(UNCERTAIN_DESTINATIONS)));
        assert!(k.has_key(LIGHTSWORM));
        assert_eq!(r.mission(), GANGED_UP_ON);
        // 2-16: Lilisette away (185 once), then 183.
        let away = Context { wotg: 20, ..cx };
        assert_eq!(
            r.arrive(&mut k, SOUTHERN_SAN_DORIA_S, None, away)
                .unwrap()
                .event,
            185
        );
        assert!(r.arrive(&mut k, SOUTHERN_SAN_DORIA_S, None, away).is_none());
        let b = r.arrive(&mut k, SOUTHERN_SAN_DORIA_S, None, cx).unwrap();
        assert_eq!(
            (b.event, b.params.unwrap()[..2].to_vec()),
            (183, vec![1, 1])
        );
        assert_eq!(r.mission(), SACRIFICE);
        // 2-17: the Walk of Echoes' arrival plays 26 before Fate in Haze;
        // the Ornate Door plays 27 and sends the character to Grauberg [S],
        // whose arrival plays 47.
        let early = Context { wotg: 10, ..cx };
        assert_eq!(
            r.arrive(&mut k, WALK_OF_ECHOES, Some(GRAUBERG_S), early)
                .unwrap()
                .event,
            26
        );
        assert!(r
            .arrive(&mut k, WALK_OF_ECHOES, Some(GRAUBERG_S), cx)
            .is_none());
        assert!(r.arrive(&mut k, GRAUBERG_S, None, cx).is_none());
        let gone = Context { wotg: 51, ..cx };
        assert_eq!(
            r.talk(&mut k, WALK_OF_ECHOES, ORNATE_DOOR, gone, false)
                .unwrap()
                .page,
            Some(text::NOT_YET)
        );
        let b = r
            .talk(&mut k, WALK_OF_ECHOES, ORNATE_DOOR, cx, false)
            .unwrap();
        assert_eq!((b.event, b.params.unwrap()[3]), (27, 3000));
        assert_eq!(b.to, Some(crate::level99_areas::sacrifice_index()));
        assert_eq!((b.keeps, r.mission()), (None, SACRIFICE));
        assert!(r
            .talk(&mut k, WALK_OF_ECHOES, ORNATE_DOOR, cx, false)
            .is_none());
        r.validate().unwrap();
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        let b = r
            .arrive(&mut k, GRAUBERG_S, Some(WALK_OF_ECHOES), cx)
            .unwrap();
        assert_eq!(b.event, 47);
        assert_eq!(r.mission(), SOMBER_DREAMS);
        // 2-18: the ??? calls Cetus; after its fall 48; the second ??? 49,
        // whose 99 carries the character into the Walk of Echoes; its
        // arrival from Grauberg [S] plays 28 on the answer 1.
        assert!(r.talk(&mut k, GRAUBERG_S, QM_CONFLUX, cx, false).is_none());
        let b = r.talk(&mut k, GRAUBERG_S, QM_CETUS, cx, false).unwrap();
        assert_eq!((b.event, b.calls), (0, Some(CETUS)));
        assert!(r.wants(CETUS) && !r.wants(SIREN));
        assert_eq!(r.defeated(&mut k, CETUS), vec![Log::Fallen("Cetus")]);
        assert!(!r.wants(CETUS));
        assert_eq!(
            r.talk(&mut k, GRAUBERG_S, QM_CETUS, cx, false)
                .unwrap()
                .event,
            48
        );
        assert!(r.talk(&mut k, GRAUBERG_S, QM_CETUS, cx, false).is_none());
        let b = r.talk(&mut k, GRAUBERG_S, QM_CONFLUX, cx, false).unwrap();
        assert_eq!((b.event, b.keeps), (49, Some(99)));
        assert_eq!(
            b.to,
            crate::level99_areas::way_into(GRAUBERG_S, WALK_OF_ECHOES)
        );
        r.validate().unwrap();
        assert!(r
            .arrive(&mut k, WALK_OF_ECHOES, Some(QUFIM_ISLAND), cx)
            .is_none());
        let b = r
            .arrive(&mut k, WALK_OF_ECHOES, Some(GRAUBERG_S), cx)
            .unwrap();
        assert_eq!((b.event, b.keeps, b.params.unwrap()[0]), (28, Some(1), 0));
        assert_eq!(r.mission(), OF_LIGHT_AND_DARKNESS);
        // 2-19: the Oaken Door, 285.
        assert_eq!(
            r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap().event,
            285
        );
        // 2-20 to 2-22: Misareaux Coast's ???; the answer names the dish.
        let c = (MISAREAUX_COAST, COAST_QM);
        let b = r.talk(&mut k, c.0, c.1, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[2]), (15, 2964));
        let b = r.talk(&mut k, c.0, c.1, cx, false).unwrap();
        assert_eq!((b.event, b.refuses, b.keeps), (16, Some(0), None));
        assert_eq!(r.asks(), Some(DISHES[0]));
        r.choose_dish(3);
        r.choose_dish(2);
        assert_eq!(r.asks(), Some((4466, 30)));
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        let b = r.talk(&mut k, c.0, c.1, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[0], b.takes), (19, 2, None));
        let b = r.talk(&mut k, c.0, c.1, cx, true).unwrap();
        assert_eq!(
            (b.event, b.params.unwrap()[0], b.takes),
            (17, 3, Some((4466, 30)))
        );
        // 2-23: the Oaken Door, Tenzen present.
        let away = Context {
            cop: cop::DAWN,
            ..cx
        };
        let b = r.talk(&mut k, NORG, OAKEN_DOOR, away, false).unwrap();
        assert_eq!((b.page, r.mission()), (Some(text::NOT_YET), PAST_IMPERFECT));
        // The temple not done yet: its completion moves the line on.
        let before = Context { zilart: 3, ..cx };
        let mut early = r;
        let b = early.talk(&mut k, NORG, OAKEN_DOOR, before, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[0]), (286, 1));
        let u = (TEMPLE_OF_UGGALEPIH, GRANITE_DOOR);
        assert!(early.arrive(&mut k, u.0, None, before).is_none());
        let b = early.talk(&mut k, u.0, u.1, before, false).unwrap();
        assert_eq!(b.page, Some(text::NOT_YET));
        assert_eq!(Record::decode(&early.encode()).unwrap(), early);
        let b = early.arrive(&mut k, u.0, None, cx).unwrap();
        assert_eq!((b.event, early.mission()), (0, WISDOM_OF_OUR_FOREFATHERS));
        let b = early.talk(&mut k, u.0, u.1, cx, false).unwrap();
        assert_eq!(b.params.unwrap()[..2], [0, 1]);
        assert_eq!(early.mission(), STOP);
        // Done before: 93 once, and 94 completes both.
        let b = r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[0]), (286, 2));
        assert_eq!(r.arrive(&mut k, u.0, None, cx).unwrap().event, 93);
        assert!(r.arrive(&mut k, u.0, None, cx).is_none());
        let b = r.talk(&mut k, u.0, u.1, cx, false).unwrap();
        assert_eq!((b.event, b.params.unwrap()[3]), (94, -11));
        assert!(b.log.contains(&Log::Completed(WISDOM_OF_OUR_FOREFATHERS)));
        assert_eq!(r.mission(), STOP);
        r.validate().unwrap();
        assert!(journal(r).unwrap().1.contains("stops here"));
        // The stop: nothing answers.
        assert!(r.arrive(&mut k, 230, None, cx).is_none());
        assert!(r.talk(&mut k, NORG, OAKEN_DOOR, cx, false).is_none());
    }

    #[test]
    fn the_selbina_path_and_the_gate_route() {
        let cx = ready();
        let mut r = Record::default();
        let mut k = Ledger::default();
        r.arrive(&mut k, 230, None, cx).unwrap();
        assert_eq!(r.arrive(&mut k, SELBINA, None, cx).unwrap().event, 176);
        assert!(r.talk(&mut k, MHAURA, NUMI_ADALIGO, cx, false).is_none());
        assert_eq!(
            r.talk(&mut k, SELBINA, NAILLINA, cx, false).unwrap().event,
            14
        );
        let b = r.talk(&mut k, SELBINA, ABELARD, cx, true).unwrap();
        assert_eq!((b.event, b.takes), (178, Some((BEE_POLLEN, 3))));
        // Support jobs unlocked: no letter.
        assert!(!k.has_key(GILGAMESHS_INTRODUCTORY_LETTER));
        assert_eq!(b.params.unwrap()[6], 1);
        assert_eq!(
            r.talk(&mut k, SELBINA, PACOMART, cx, false).unwrap().event,
            179
        );
        // Ever Forward at the gate completes Aphmau's Light too, and only at
        // Royal Puppeteer.
        let mut r = Record {
            mission: EVER_FORWARD,
            path: 1,
            flags: 0,
            dish: 0,
        };
        let w = (AHT_URHGAN_WHITEGATE, IMPERIAL_WHITEGATE);
        let early = Context { toau: 5, ..cx };
        assert_eq!(
            r.talk(&mut k, w.0, w.1, early, false).unwrap().page,
            Some(text::NOT_YET)
        );
        assert!(r.arrive(&mut k, 230, None, early).is_none());
        let b = r.talk(&mut k, w.0, w.1, cx, false).unwrap();
        assert_eq!(
            b.log,
            vec![Log::Completed(EVER_FORWARD), Log::Completed(APHMAUS_LIGHT)]
        );
        assert_eq!(r.mission(), REUNITED);
    }

    #[test]
    fn the_characters_are_away_as_the_reference_says() {
        let cx = ready();
        assert!((0..=STOP).all(|m| cx.present(m)));
        let at = |cop: u8| Context { cop, ..cx };
        assert!(at(12).away(Character::Prishe) && !at(12).away(Character::Tenzen));
        assert!(at(9).away(Character::Tenzen) && !at(9).away(Character::Prishe));
        assert!(!at(0).away(Character::Tenzen));
        assert!(Context { toau: 0, ..cx }.away(Character::Aphmau));
        assert!(!Context { toau: 11, ..cx }.away(Character::Aphmau));
        assert!(Context { wotg: 2, ..cx }.away(Character::Lilisette));
        assert!(!Context { wotg: 2, ..cx }.away(Character::CaitSith));
        assert!(!at(9).present(RING_MY_BELL) && at(9).present(EVER_FORWARD));
        // Two scenes that do not ask who is there.
        assert!(at(9).present(SPIRITS_AWOKEN) && at(9).present(REUNITED));
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        assert!(Record::default().is_default());
        Record::default().validate().unwrap();
        let r = Record {
            mission: LOST_AVATAR,
            path: 2,
            flags: SIREN_DOWN,
            dish: 0,
        };
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        // A record of the builds that stopped at Sacrifice is read.
        let mut old = r.encode();
        old[4..12].copy_from_slice(&identity_v1().to_le_bytes());
        assert_eq!(Record::decode(&old).unwrap(), r);
        // A record of the builds that stopped at Temporary Farewells goes on
        // from there.
        let mut stopped = Record::at(TEMPORARY_FAREWELLS, 1);
        let mut old = stopped.encode();
        old[4..12].copy_from_slice(&identity_v2().to_le_bytes());
        assert_eq!(Record::decode(&old).unwrap(), stopped);
        assert_eq!(
            stopped
                .talk(
                    &mut Ledger::default(),
                    MISAREAUX_COAST,
                    COAST_QM,
                    ready(),
                    false
                )
                .unwrap()
                .event,
            15
        );
        for (at, value) in [
            (12, STOP + 1),
            (14, 0x80),
            (12, UNCERTAIN_DESTINATIONS),
            (13, 3),
            (13, 0),
            (14, BLOCKED),
            (14, SHOWN),
            (14, MAW_SCENE),
            (15, 1),
        ] {
            let mut bad = r.encode();
            bad[at] = value;
            assert!(Record::decode(&bad).is_err(), "{at} {value}");
        }
        let mut bad = r.encode();
        bad[5] ^= 1;
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&r.encode()[..15]).is_err());
        // No path before Resonance is done.
        let early = Record {
            mission: RESONANCE,
            path: 1,
            flags: 0,
            dish: 0,
        };
        assert!(early.validate().is_err());
    }

    #[test]
    fn the_cauterize_parameters_are_the_references_words() {
        assert_eq!(neg(1), -2);
        assert_eq!(MAWS[0].params[3], -2);
        assert_eq!(MAWS[1].params[4], (4_294_967_295u32 - 687_432) as i32);
        assert_eq!(MAWS[2].params[5], (4_294_967_295u32 - 1_325_423_232) as i32);
    }

    #[test]
    fn every_event_zone_is_baked_and_built() {
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for zone in zones() {
            assert!(baked.contains(&zone), "{zone} is not baked");
            let area = if zone == crate::aht_urhgan_events::SECOND_TABLE {
                AHT_URHGAN_WHITEGATE
            } else {
                zone
            };
            assert!(
                crate::landscapes::VERIFIED.iter().any(|l| l.area == area),
                "{zone} is not built"
            );
        }
        for zone in [UPPER_JEUNO, SEA_SERPENT_GROTTO, YUHTUNGA_JUNGLE, NORG] {
            assert!(crate::landscapes::VERIFIED.iter().any(|l| l.area == zone));
        }
        for k in KEY_ITEMS {
            assert!(
                !crate::quest_log::key_item_name(k).starts_with("key item"),
                "{k}"
            );
        }
        for (item, _) in DISHES {
            assert!(crate::crafting::item(item).is_some(), "{item}");
        }
        for item in [BEE_POLLEN, MANDRAGORA_DEWDROP] {
            assert!(
                crate::inventory::Item::decode(u32::from(item)).is_ok(),
                "{item}"
            );
        }
        // The two monsters are quest monsters of their missions.
        for (id, name, zone, m) in [
            (OPHIOTAURUS, "Ophiotaurus", QUFIM_ISLAND, LIONS_ROAR),
            (SIREN, "Siren", YUHTUNGA_JUNGLE, LOST_AVATAR),
        ] {
            let s = crate::quest_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (zone, name));
            assert_eq!(s.caller, crate::quest_spawns::Caller::Rhapsodies(m));
        }
    }
}
