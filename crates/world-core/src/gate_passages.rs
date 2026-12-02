//! re839: the passages into the areas the blocked story gates wait for
//! (user decision 2026-11-23: "add the missing areas").
//!
//! Three are WotG instances with no zone line (LandSandBoat's
//! `instance_list`): Ruhotz Silvermines (93) behind Pashhow Marshlands [S]'s
//! Corroded Door, Everbloom Hollow (86) behind Batallia Downs [S]'s
//! Underpass Hatch, Ghoyu's Reverie (129) behind The Garlaige Citadel
//! [S]'s Wooden Crates (In a Haze of Glory's shelter; its exit `setPos`
//! returns there). Rala
//! Waterways (258) is linked to both Adoulin cities by its owned zone lines;
//! Cirdas Caverns (270) and Yorcia Weald (263) lie beyond the frontier's
//! Gates and are reached through the Enigmatic Devices (LandSandBoat's
//! Waypoint table 301/302, one-way, 150 kinetic units) from a city Waypoint,
//! with a Home Point (Yorcia Weald's) back.
//!
//! **ENGINE-AUTHORED.** The instances are entered and left through undrawn
//! talk targets at the owned entity rows of their doors (the entrance's
//! LandSandBoat row, the instance's own exit row): examining one with the
//! Pure White Feather (the [S] access) carries the character to the other
//! side (a warp request the host carries out, as Onward to Adoulin's).
//! re842: the instances' battles of Light in the Darkness, In a Haze of
//! Glory and WotG mission 14 open on the arrival when their quest wants
//! them (`crate::instance_battles`); Fire in the Hole's is not served. The
//! Enigmatic Device rows are offered by a city Waypoint once Seekers of
//! Adoulin mission 2-2 (An Aimless Journey) is current or later.
//! Everbloom Hollow's and Ghoyu's Reverie's entries are points on their
//! owned floors (LandSandBoat's start for both is a placeholder).
//!
//! re847: Bonds That Never Die's way into Everbloom Hollow (Jugner Forest
//! [S]'s Mossy Stump at `Prog` 3, the quest's own step, ENGINE-AUTHORED) and
//! back (LandSandBoat's `setPos` into Jugner Forest [S] once its battle is
//! won), neither a marker of its own; and The Celennia Memorial Library
//! (284), whose way in from Eastern Adoulin is a door the owned zone data
//! gives no line to (ENGINE-AUTHORED: an undrawn door at the owned unnamed
//! `Door:` row 0x011010b0, 1.9 m behind LandSandBoat's return point, which
//! of the five unnamed doors is the library's is not known) and whose "Door:
//! Back to Town" (its owned row; LandSandBoat's event 26 is not played, the
//! passage carries the character at once) returns to LandSandBoat's
//! `setPos(-86.2, -0.15, -76, 220)`. The library's doors need no Pure White
//! Feather.
use crate::warp_network::{server_point, Point};

pub use crate::landscapes::{
    CELENNIA_MEMORIAL_LIBRARY, CIRDAS_CAVERNS, EASTERN_ADOULIN, EVERBLOOM_HOLLOW, GHOYUS_REVERIE,
    RALA_WATERWAYS, RUHOTZ_SILVERMINES, YORCIA_WEALD,
};
pub const JUGNER_FOREST_S: u16 = 82;
pub const GARLAIGE_CITADEL_S: u16 = 164;
pub const BATALLIA_DOWNS_S: u16 = 84;
pub const PASHHOW_MARSHLANDS_S: u16 = 90;
pub const WESTERN_ADOULIN: u16 = 256;

/// ENGINE-AUTHORED entries (server frame) of the two instances whose
/// LandSandBoat start is a placeholder: each bundle's own playable spawn.
pub const EVERBLOOM_ENTRY: [f32; 3] = [2.517, 1.069, 16.834];
pub const GHOYU_ENTRY: [f32; 3] = [9.667, -10.0, 8.667];
/// ENGINE-AUTHORED entry (server frame) of Cirdas Caverns [U], for which
/// LandSandBoat lists no instance start: the spot of the zone's Hollowed
/// Pathway (LandSandBoat's `npc_list` row; the same point its 3-6-3 `setPos`
/// uses in Cirdas Caverns), beside the battle's own spawn rows.
pub const CIRDAS_U_ENTRY: [f32; 3] = [-100.727, 29.696, 216.184];
/// LandSandBoat's arrivals (server x, y, z, rotation).
pub const RUHOTZ_ENTRY: ([f32; 3], u8) = ([-22.5, 1.6, 40.0], 192);
/// Cirdas Caverns: LandSandBoat's Enigmatic Device point (-108.288, 4,
/// -12.37) has no owned floor below it; the arrival is the zone's own
/// default (its `Zone.lua` `setPos` for a character without a position).
pub const CIRDAS_DEVICE: ([f32; 3], u8) = ([-180.0, 30.0, -314.0], 203);
pub const YORCIA_DEVICE: ([f32; 3], u8) = ([171.0, 4.47, -259.0], 128);
/// The Enigmatic Devices' kinetic units (LandSandBoat's 150) and their
/// Waypoint destination indices (the unlock slots LandSandBoat gives them).
pub const DEVICE_UNITS: u16 = 150;
pub const CIRDAS_SLOT: u8 = 52;
pub const YORCIA_SLOT: u8 = 53;

/// One instance passage: a marker in `zone` that carries the character to
/// `arrival` in the other area.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    /// Owned entity id of the marker (its zone's own row).
    pub id: u32,
    pub zone: u16,
    pub name: &'static str,
    /// Where the marker stands (server x, y, z).
    pub at: [f32; 3],
    pub arrival: Point,
    /// The Waypoint network's destination index of this passage.
    pub index: u8,
    /// re847: an undrawn marker of its own (else a quest step's way).
    pub marker: bool,
    /// re847: the [S] access (the Pure White Feather) is needed.
    pub feather: bool,
}

/// The first destination index of these passages in the Waypoint network
/// (after Onward to Adoulin's).
pub const FIRST_INDEX: u8 = 0xf0;
/// re847: Bonds That Never Die's ways into and out of Everbloom Hollow.
pub const MOSSY_STUMP_INDEX: u8 = FIRST_INDEX + 6;
pub const BONDS_RETURN_INDEX: u8 = FIRST_INDEX + 7;
/// re870: WotG missions 23 and 24's ways back into Beaucedine Glacier [S]
/// (LandSandBoat's `setPos` after each instance; indices 10 and 11 left
/// free for other passages).
pub const DANCERS_RETURN_INDEX: u8 = FIRST_INDEX + 12;
pub const DISTORTER_RETURN_INDEX: u8 = FIRST_INDEX + 13;
/// re870: Blood of Heroes' ways into Ghoyu's Reverie (the Forbidding
/// Portal of Xarcabard [S], ENGINE-AUTHORED) and back (LandSandBoat's
/// `setPos`).
pub const HEROES_PORTAL_INDEX: u8 = FIRST_INDEX + 14;
pub const HEROES_RETURN_INDEX: u8 = FIRST_INDEX + 15;
pub const XARCABARD_S: u16 = 137;
pub const FORBIDDING_PORTAL: u32 = 0x0108_928c;
/// re906: the second block of passage indices (0xf0-0xff are all held),
/// after Onward to Adoulin's 200: the Bastok route's three instances
/// (Fire in the Hole's Stonehoused Adit, Honor Under Fire's Beastman
/// Ensign, What Price Loyalty's Forbidding Portal; all ENGINE-AUTHORED)
/// and WotG missions 31 and 32's (the Spell-worked Snow and the Excavated
/// Snow of Xarcabard [S], LandSandBoat's notes: "Instance is triggered at
/// the Spell-Worked Snow", "Instance entry at Excavated Snow"), each in
/// and back out (LandSandBoat's `setPos`; ENGINE: Fire in the Hole's to
/// the Adit itself, as it has none).
pub const SECOND_INDEX: u8 = 0xe0;
pub const ADIT_INDEX: u8 = SECOND_INDEX;
pub const FIRE_RETURN_INDEX: u8 = SECOND_INDEX + 1;
pub const ENSIGN_INDEX: u8 = SECOND_INDEX + 2;
pub const HONOR_RETURN_INDEX: u8 = SECOND_INDEX + 3;
pub const LOYALTY_PORTAL_INDEX: u8 = SECOND_INDEX + 4;
pub const LOYALTY_RETURN_INDEX: u8 = SECOND_INDEX + 5;
pub const PRELUDE_SNOW_INDEX: u8 = SECOND_INDEX + 6;
pub const PRELUDE_RETURN_INDEX: u8 = SECOND_INDEX + 7;
pub const CRESCENDO_SNOW_INDEX: u8 = SECOND_INDEX + 8;
pub const CRESCENDO_RETURN_INDEX: u8 = SECOND_INDEX + 9;
/// re906: WotG mission 33's way from Castle Zvahl Baileys [S]'s Peculiar
/// Glint into Ghoyu's Reverie (ENGINE-AUTHORED) and LandSandBoat's
/// `setPos` back.
pub const MAW_GLINT_INDEX: u8 = SECOND_INDEX + 10;
pub const MAW_RETURN_INDEX: u8 = SECOND_INDEX + 11;
/// Seekers of Adoulin 3-6-3's ways: Kamihr Drifts' Hollowed Pathway into
/// Cirdas Caverns [U] (ENGINE-AUTHORED, [`CIRDAS_U_ENTRY`]), the battle won
/// (LandSandBoat's `setPos` into Cirdas Caverns after 1000) and the battle
/// lost or the instance found without its battle (ENGINE-AUTHORED: back to
/// the Hollowed Pathway's own return point in Kamihr Drifts).
pub const STONEWALL_ENTRY_INDEX: u8 = SECOND_INDEX + 12;
pub const STONEWALL_WON_INDEX: u8 = SECOND_INDEX + 13;
pub const STONEWALL_LOST_INDEX: u8 = SECOND_INDEX + 14;
/// LandSandBoat's `setPos(-100.727, 29.696, 216.184, 64)` into Cirdas
/// Caverns (server x, y, z, rotation).
pub const STONEWALL_RETURN: ([f32; 3], u8) = ([-100.727, 29.696, 216.184], 64);
pub use crate::landscapes::CIRDAS_CAVERNS_U;
pub const PECULIAR_GLINT: u32 = 0x0108_a30a;
pub const NORTH_GUSTABERG_S: u16 = 88;
pub const VUNKERL_INLET_S: u16 = 83;
pub const STONEHOUSED_ADIT: u32 = 0x0105_83aa;
pub const BEASTMAN_ENSIGN: u32 = 0x0105_3301;
pub const SPELL_WORKED_SNOW: u32 = 0x0108_9296;
pub const EXCAVATED_SNOW: u32 = 0x0108_9297;
pub const BEAUCEDINE_GLACIER_S: u16 = 136;
/// re847: the library's doors.
pub const LIBRARY_DOOR: u32 = 0x0110_10b0;
pub const LIBRARY_EXIT: u32 = 0x0111_c01c;
pub const MOSSY_STUMP: u32 = 0x0105_23b0;
/// LandSandBoat's library arrival (`Zone.lua`: `setPos(-96, -2, -87, 94)`)
/// and the way back (`Door_Back_to_Town`: `setPos(-86.2, -0.15, -76, 220)`).
pub const LIBRARY_ENTRY: ([f32; 3], u8) = ([-96.0, -2.0, -87.0], 94);
pub const LIBRARY_RETURN: ([f32; 3], u8) = ([-86.2, -0.15, -76.0], 220);

/// The six instance passages (entrance and exit of each instance).
pub fn passages() -> Vec<Passage> {
    let pt = |zone, a: [f32; 3], rot| server_point(zone, a[0], a[1], a[2], rot);
    let ruhotz = pt(RUHOTZ_SILVERMINES, RUHOTZ_ENTRY.0, RUHOTZ_ENTRY.1);
    let everbloom = pt(EVERBLOOM_HOLLOW, EVERBLOOM_ENTRY, 0);
    let ghoyu = pt(GHOYUS_REVERIE, GHOYU_ENTRY, 0);
    vec![
        Passage {
            id: CORRODED_DOOR,
            zone: PASHHOW_MARSHLANDS_S,
            name: "Corroded Door",
            at: [-385.602, 21.970, 456.359],
            arrival: ruhotz,
            index: FIRST_INDEX,
            marker: true,
            feather: true,
        },
        Passage {
            id: RUHOTZ_EXIT,
            zone: RUHOTZ_SILVERMINES,
            name: "Lacuna Whorl",
            at: exit_spot(RUHOTZ_ENTRY.0),
            // Light in the Darkness's own `setPos` out of the instance is
            // the door itself; ENGINE-AUTHORED: 3 m in front of it, on the
            // owned floor the doorway lacks.
            arrival: pt(PASHHOW_MARSHLANDS_S, [-385.602, 21.970, 453.4], 0),
            index: FIRST_INDEX + 1,
            marker: true,
            feather: true,
        },
        Passage {
            id: UNDERPASS_HATCH,
            zone: BATALLIA_DOWNS_S,
            name: "Underpass Hatch",
            at: [314.083, -1.160, -181.455],
            arrival: everbloom,
            index: FIRST_INDEX + 2,
            marker: true,
            feather: true,
        },
        Passage {
            id: EVERBLOOM_EXIT,
            zone: EVERBLOOM_HOLLOW,
            name: "Lacuna Whorl",
            at: exit_spot(EVERBLOOM_ENTRY),
            arrival: pt(BATALLIA_DOWNS_S, [302.747, -1.0, -174.367], 31),
            index: FIRST_INDEX + 3,
            marker: true,
            feather: true,
        },
        Passage {
            id: WOODEN_CRATES,
            zone: GARLAIGE_CITADEL_S,
            name: "Wooden Crates",
            // re842: ENGINE-AUTHORED: LandSandBoat's spot (-0.717, 3.347,
            // -99.535) is on top of the crate stack, out of sight and reach
            // of the floor; the marker stands on the deck in front of it.
            at: [-3.0, 4.95, -104.2],
            arrival: ghoyu,
            index: FIRST_INDEX + 4,
            marker: true,
            feather: true,
        },
        Passage {
            id: GHOYU_EXIT,
            zone: GHOYUS_REVERIE,
            name: "Lacuna Whorl",
            at: exit_spot(GHOYU_ENTRY),
            arrival: pt(GARLAIGE_CITADEL_S, [2.436, 6.235, -99.966], 127),
            index: FIRST_INDEX + 5,
            marker: true,
            feather: true,
        },
        // re847.
        Passage {
            id: MOSSY_STUMP,
            zone: JUGNER_FOREST_S,
            name: "Mossy Stump",
            at: [-289.636, -0.147, 86.352],
            arrival: everbloom,
            index: MOSSY_STUMP_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: EVERBLOOM_HOLLOW,
            name: "Jugner Forest [S]",
            at: EVERBLOOM_ENTRY,
            arrival: pt(
                JUGNER_FOREST_S,
                crate::crystal_war::BONDS_RETURN.0,
                crate::crystal_war::BONDS_RETURN.1,
            ),
            index: BONDS_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        // re870.
        Passage {
            id: 0,
            zone: EVERBLOOM_HOLLOW,
            name: "Beaucedine Glacier [S]",
            at: EVERBLOOM_ENTRY,
            arrival: pt(
                BEAUCEDINE_GLACIER_S,
                crate::wotg::DANCERS_RETURN.0,
                crate::wotg::DANCERS_RETURN.1,
            ),
            index: DANCERS_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: RUHOTZ_SILVERMINES,
            name: "Beaucedine Glacier [S]",
            at: RUHOTZ_ENTRY.0,
            arrival: pt(
                BEAUCEDINE_GLACIER_S,
                crate::wotg::DISTORTER_RETURN.0,
                crate::wotg::DISTORTER_RETURN.1,
            ),
            index: DISTORTER_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: FORBIDDING_PORTAL,
            zone: XARCABARD_S,
            name: "Forbidding Portal",
            at: [320.0, -10.835, 158.699],
            arrival: ghoyu,
            index: HEROES_PORTAL_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: GHOYUS_REVERIE,
            name: "Xarcabard [S]",
            at: GHOYU_ENTRY,
            arrival: pt(
                XARCABARD_S,
                crate::crystal_war::HEROES_RETURN.0,
                crate::crystal_war::HEROES_RETURN.1,
            ),
            index: HEROES_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        // re906.
        Passage {
            id: STONEHOUSED_ADIT,
            zone: NORTH_GUSTABERG_S,
            name: "Stonehoused Adit",
            at: crate::crystal_war::STONEHOUSED_ADIT_AT,
            arrival: ruhotz,
            index: ADIT_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: RUHOTZ_SILVERMINES,
            name: "North Gustaberg [S]",
            at: RUHOTZ_ENTRY.0,
            arrival: pt(
                NORTH_GUSTABERG_S,
                crate::crystal_war::FIRE_RETURN.0,
                crate::crystal_war::FIRE_RETURN.1,
            ),
            index: FIRE_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: BEASTMAN_ENSIGN,
            zone: VUNKERL_INLET_S,
            name: "Beastman Ensign",
            at: crate::crystal_war::BEASTMAN_ENSIGN_AT,
            arrival: everbloom,
            index: ENSIGN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: EVERBLOOM_HOLLOW,
            name: "Vunkerl Inlet [S]",
            at: EVERBLOOM_ENTRY,
            arrival: pt(
                VUNKERL_INLET_S,
                crate::crystal_war::HONOR_RETURN.0,
                crate::crystal_war::HONOR_RETURN.1,
            ),
            index: HONOR_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: FORBIDDING_PORTAL,
            zone: XARCABARD_S,
            name: "Forbidding Portal",
            at: [320.0, -10.835, 158.699],
            arrival: everbloom,
            index: LOYALTY_PORTAL_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: EVERBLOOM_HOLLOW,
            name: "Xarcabard [S]",
            at: EVERBLOOM_ENTRY,
            arrival: pt(
                XARCABARD_S,
                crate::crystal_war::LOYALTY_RETURN.0,
                crate::crystal_war::LOYALTY_RETURN.1,
            ),
            index: LOYALTY_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: SPELL_WORKED_SNOW,
            zone: XARCABARD_S,
            name: "Spell-worked Snow",
            at: [75.990, -24.249, -248.090],
            arrival: ghoyu,
            index: PRELUDE_SNOW_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: GHOYUS_REVERIE,
            name: "Xarcabard [S]",
            at: GHOYU_ENTRY,
            arrival: pt(
                XARCABARD_S,
                crate::wotg::PRELUDE_RETURN.0,
                crate::wotg::PRELUDE_RETURN.1,
            ),
            index: PRELUDE_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: EXCAVATED_SNOW,
            zone: XARCABARD_S,
            name: "Excavated Snow",
            at: [147.791, -17.644, -14.919],
            arrival: ghoyu,
            index: CRESCENDO_SNOW_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: GHOYUS_REVERIE,
            name: "Xarcabard [S]",
            at: GHOYU_ENTRY,
            arrival: pt(
                XARCABARD_S,
                crate::wotg::CRESCENDO_RETURN.0,
                crate::wotg::CRESCENDO_RETURN.1,
            ),
            index: CRESCENDO_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: PECULIAR_GLINT,
            zone: CASTLE_ZVAHL_BAILEYS_S,
            name: "Peculiar Glint",
            at: [179.439, -24.056, 100.032],
            arrival: ghoyu,
            index: MAW_GLINT_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: 0,
            zone: GHOYUS_REVERIE,
            name: "Castle Zvahl Baileys [S]",
            at: GHOYU_ENTRY,
            arrival: pt(
                CASTLE_ZVAHL_BAILEYS_S,
                crate::wotg::MAW_RETURN.0,
                crate::wotg::MAW_RETURN.1,
            ),
            index: MAW_RETURN_INDEX,
            marker: false,
            feather: true,
        },
        Passage {
            id: LIBRARY_DOOR,
            zone: EASTERN_ADOULIN,
            name: "Door: The Celennia Memorial Library",
            at: [-87.4, -0.15, -77.5],
            arrival: pt(CELENNIA_MEMORIAL_LIBRARY, LIBRARY_ENTRY.0, LIBRARY_ENTRY.1),
            index: FIRST_INDEX + 8,
            marker: true,
            feather: false,
        },
        Passage {
            id: LIBRARY_EXIT,
            zone: CELENNIA_MEMORIAL_LIBRARY,
            name: "Door: Back to Town",
            at: [-92.357, -4.050, -82.323],
            arrival: pt(EASTERN_ADOULIN, LIBRARY_RETURN.0, LIBRARY_RETURN.1),
            index: FIRST_INDEX + 9,
            marker: true,
            feather: false,
        },
        // re871: SoA 2-7-1's instance, Rala Waterways [U]: in through the
        // Antiquated Sluice Gate's instance menu (5511 entered), out by
        // LandSandBoat's `setPos` after the battle (won: event 1000's; lost:
        // `onInstanceFailure`'s, ENGINE: at the same point, below). Quest
        // steps, no markers.
        Passage {
            id: crate::soa::ANTIQUATED_SLUICE_GATE,
            zone: RALA_WATERWAYS,
            name: "Antiquated Sluice Gate",
            at: [-529.361, -7.000, 59.989],
            arrival: pt(RALA_WATERWAYS_U, SLUICE_ENTRY.0, SLUICE_ENTRY.1),
            index: SLUICE_ENTRY_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: RALA_WATERWAYS_U,
            name: "Rala Waterways",
            at: SLUICE_ENTRY.0,
            arrival: pt(
                RALA_WATERWAYS,
                crate::soa::SLUICE_RETURN_AT.0,
                crate::soa::SLUICE_RETURN_AT.1,
            ),
            index: SLUICE_WON_INDEX,
            marker: false,
            feather: false,
        },
        // re905: Xarcabard [S]'s Zvahl Portcullis (LandSandBoat's `_3t1`)
        // plays its owned event 29 ("Yes." / "No."); the answer 1 carries
        // the character to its `onEventFinish` `setPos` in Castle Zvahl
        // Baileys [S] (`PORTCULLIS_EVENT`). The owned floor stops a
        // character at x -411.7 in front of the closed gate, so the owned
        // line z3t2 behind it is reached only through the portcullis; the
        // line z3u0 leads back. ENGINE-AUTHORED: LandSandBoat's door spot
        // (-422.0, -46.25, 20.0) lies 10 m behind the bars, beyond talking
        // reach; the examine spot stands on the floor before them.
        Passage {
            id: ZVAHL_PORTCULLIS,
            zone: XARCABARD_S,
            name: "Zvahl Portcullis",
            at: [-411.5, -43.5, 20.0],
            arrival: pt(CASTLE_ZVAHL_BAILEYS_S, BAILEYS_ENTRY.0, BAILEYS_ENTRY.1),
            index: ZVAHL_PORTCULLIS_INDEX,
            marker: true,
            feather: true,
        },
        // re911: Seekers of Adoulin 3-6-1 and 3-6-2's `setPos` (quest steps,
        // no markers): Kamihr Drifts' Crawling Cave (30) to Ceizak
        // Battlegrounds and Ceizak's zone-in 27 back; Hollowed Pathway (32,
        // answer 0) to Cirdas Caverns and Cirdas' zone-in 29 back.
        Passage {
            id: crate::soa::chapter_three_late::CRAWLING_CAVE,
            zone: KAMIHR_DRIFTS,
            name: "Crawling Cave",
            at: crate::soa::chapter_three_late::CRAWLING_SPOT,
            arrival: pt(CEIZAK_BATTLEGROUNDS, KUMHAU_CEIZAK.0, KUMHAU_CEIZAK.1),
            index: KUMHAU_PASSAGE_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: CEIZAK_BATTLEGROUNDS,
            name: "Kamihr Drifts",
            at: KUMHAU_CEIZAK.0,
            arrival: pt(KAMIHR_DRIFTS, KUMHAU_BACK.0, KUMHAU_BACK.1),
            index: KUMHAU_RETURN_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: crate::soa::chapter_three_late::HOLLOWED_PATHWAY,
            zone: KAMIHR_DRIFTS,
            name: "Hollowed Pathway",
            at: crate::soa::chapter_three_late::HOLLOWED_SPOT,
            arrival: pt(CIRDAS_CAVERNS, SIPHON_CIRDAS.0, SIPHON_CIRDAS.1),
            index: SIPHON_PASSAGE_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: CIRDAS_CAVERNS,
            name: "Kamihr Drifts",
            at: SIPHON_CIRDAS.0,
            arrival: pt(KAMIHR_DRIFTS, SIPHON_BACK.0, SIPHON_BACK.1),
            index: SIPHON_RETURN_INDEX,
            marker: false,
            feather: false,
        },
        // Seekers of Adoulin 3-6-3: into Cirdas Caverns [U] from Kamihr
        // Drifts' Hollowed Pathway, and out of it won or lost.
        Passage {
            id: 0,
            zone: KAMIHR_DRIFTS,
            name: "Hollowed Pathway",
            at: crate::soa::chapter_three_late::HOLLOWED_SPOT,
            arrival: pt(CIRDAS_CAVERNS_U, CIRDAS_U_ENTRY, 0),
            index: STONEWALL_ENTRY_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: CIRDAS_CAVERNS_U,
            name: "Cirdas Caverns",
            at: CIRDAS_U_ENTRY,
            arrival: pt(CIRDAS_CAVERNS, STONEWALL_RETURN.0, STONEWALL_RETURN.1),
            index: STONEWALL_WON_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: CIRDAS_CAVERNS_U,
            name: "Kamihr Drifts",
            at: CIRDAS_U_ENTRY,
            arrival: pt(KAMIHR_DRIFTS, SIPHON_BACK.0, SIPHON_BACK.1),
            index: STONEWALL_LOST_INDEX,
            marker: false,
            feather: false,
        },
        // Seekers of Adoulin 4-2 and 4-2-2's `setPos` (quest steps, no
        // markers): Kamihr Drifts' Alpine Trail (44, 45; answer 1) up to
        // Mount Kamihr, and Mount Kamihr's zone-ins (1, 2) back down.
        Passage {
            id: crate::soa::chapter_four::ALPINE_TRAIL,
            zone: KAMIHR_DRIFTS,
            name: "Alpine Trail",
            at: crate::soa::chapter_four::ALPINE_SPOT,
            arrival: pt(MOUNT_KAMIHR, SUMMIT_ARRIVAL.0, SUMMIT_ARRIVAL.1),
            index: SUMMIT_PASSAGE_INDEX,
            marker: false,
            feather: false,
        },
        Passage {
            id: 0,
            zone: MOUNT_KAMIHR,
            name: "Kamihr Drifts",
            at: SUMMIT_ARRIVAL.0,
            arrival: pt(KAMIHR_DRIFTS, SUMMIT_BACK.0, SUMMIT_BACK.1),
            index: SUMMIT_RETURN_INDEX,
            marker: false,
            feather: false,
        },
    ]
}

/// Seekers of Adoulin 4-2's Mount Kamihr and its `setPos` points
/// (LandSandBoat's mission scripts; server x, y, z, rotation): the summit
/// and Kamihr Drifts below the Alpine Trail.
pub use crate::landscapes::MOUNT_KAMIHR;
pub const SUMMIT_ARRIVAL: ([f32; 3], u8) = ([306.42, -0.051, -24.974], 199);
pub const SUMMIT_BACK: ([f32; 3], u8) = ([-8.495, 0.454, 487.467], 12);
/// Their destination indices (below 3-6-2's).
pub const SUMMIT_PASSAGE_INDEX: u8 = SECOND_INDEX - 5;
pub const SUMMIT_RETURN_INDEX: u8 = SECOND_INDEX - 6;

/// re911: Kamihr Drifts (SoA 3-6) and the `setPos` points of 3-6-1 and
/// 3-6-2 (LandSandBoat's mission scripts; server x, y, z, rotation).
pub use crate::landscapes::{CEIZAK_BATTLEGROUNDS, KAMIHR_DRIFTS};
pub const KUMHAU_CEIZAK: ([f32; 3], u8) = ([429.938, 0.412, 176.818], 128);
pub const KUMHAU_BACK: ([f32; 3], u8) = ([-344.003, 40.676, -381.140], 12);
pub const SIPHON_CIRDAS: ([f32; 3], u8) = ([495.312, 29.905, 379.563], 112);
pub const SIPHON_BACK: ([f32; 3], u8) = ([-210.208, 40.218, -447.346], 243);
/// Their destination indices (below re906's SECOND_INDEX block; moved at
/// the merge, where the portcullis' neighbours met re906's MAW_RETURN_INDEX).
pub const KUMHAU_PASSAGE_INDEX: u8 = SECOND_INDEX - 1;
pub const KUMHAU_RETURN_INDEX: u8 = SECOND_INDEX - 2;
pub const SIPHON_PASSAGE_INDEX: u8 = SECOND_INDEX - 3;
pub const SIPHON_RETURN_INDEX: u8 = SECOND_INDEX - 4;

/// re905: Castle Zvahl Baileys [S], beyond Xarcabard [S]'s Zvahl
/// Portcullis.
pub use crate::landscapes::CASTLE_ZVAHL_BAILEYS_S;
/// Xarcabard [S]'s Zvahl Portcullis (its owned row `28b`).
pub const ZVAHL_PORTCULLIS: u32 = 0x0108_928b;
/// (FIRST_INDEX + 0..15 are all held: the one below them.)
pub const ZVAHL_PORTCULLIS_INDEX: u8 = FIRST_INDEX - 1;
/// The portcullis' owned event (LandSandBoat's `startEvent(29)`) and the
/// answer that goes through (its `onEventFinish`: `option == 1`).
pub const PORTCULLIS_EVENT: u16 = 29;
pub const PORTCULLIS_GOES: i32 = 1;
/// LandSandBoat's `setPos(412.024, -12, -20.047, 128)` into Castle Zvahl
/// Baileys [S] (also its `Zone.lua` default point).
pub const BAILEYS_ENTRY: ([f32; 3], u8) = ([412.024, -12.0, -20.047], 128);

/// re905: the owned event a marker door plays before its passage, and the
/// answer that keeps the passage (another answer withdraws it).
pub fn event_of(zone: u16, id: u32) -> Option<(u16, i32)> {
    ((zone, id) == (XARCABARD_S, ZVAHL_PORTCULLIS)).then_some((PORTCULLIS_EVENT, PORTCULLIS_GOES))
}

/// re905: the served scenes of the marker doors (zone, event, parameters).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    vec![(XARCABARD_S, PORTCULLIS_EVENT, [0; 8])]
}

/// re871: Rala Waterways [U] (SoA 2-7-1's instance).
pub use crate::landscapes::RALA_WATERWAYS_U;
/// LandSandBoat's `instance_list` entry of 25900 (server frame, rotation).
pub const SLUICE_ENTRY: ([f32; 3], u8) = ([-153.0, -5.7, -380.0], 0);
pub const SLUICE_ENTRY_INDEX: u8 = FIRST_INDEX + 10;
/// The way back from the battle, won or lost (re870 holds +12..+15).
/// ENGINE: LandSandBoat's `onInstanceFailure` `setPos` (-529.361, -7.000,
/// 59.988) is the gate's own spot, off the owned floor of its walkway; the
/// lost battle returns to the won `setPos` (`soa::SLUICE_RETURN_AT`), 1.2 m
/// back from the gate on it.
pub const SLUICE_WON_INDEX: u8 = FIRST_INDEX + 11;
pub const SLUICE_LOST_INDEX: u8 = SLUICE_WON_INDEX;

/// The owned entity rows of the markers (each zone's own name table).
pub const CORRODED_DOOR: u32 = 0x0105_a2ec;
pub const UNDERPASS_HATCH: u32 = 0x0105_43d7;
pub const WOODEN_CRATES: u32 = 0x010a_4259;
/// Each instance's Lacuna Whorl (LandSandBoat places it by the instance
/// script, no position: ENGINE-AUTHORED, 2 m beside the entry).
pub const RUHOTZ_EXIT: u32 = 0x0105_d09b;
pub const EVERBLOOM_EXIT: u32 = 0x0105_609a;
pub const GHOYU_EXIT: u32 = 0x0108_10f5;
fn exit_spot(a: [f32; 3]) -> [f32; 3] {
    [a[0] + 2., a[1], a[2]]
}

/// The walking-access passages these areas add to the reach check
/// (`world_host::connections`), besides Rala Waterways' and Cirdas
/// Caverns' <-> Yorcia Weald's zone lines: each instance in and out, the
/// Enigmatic Devices from Western Adoulin's Waypoints, and Yorcia Weald's
/// Home Point back to Western Adoulin's.
pub fn reach() -> Vec<(u16, u16)> {
    let mut out: Vec<(u16, u16)> = passages()
        .iter()
        .map(|p| (p.zone, p.arrival.zone))
        .collect();
    out.push((WESTERN_ADOULIN, CIRDAS_CAVERNS));
    out.push((WESTERN_ADOULIN, YORCIA_WEALD));
    out.push((YORCIA_WEALD, WESTERN_ADOULIN));
    out
}

/// re848: whether `id` is a gate passage's door marker (any zone).
pub fn is_marker(id: u32) -> bool {
    passages().iter().any(|p| p.id == id && p.marker)
}
pub fn passage(zone: u16, id: u32) -> Option<Passage> {
    passages()
        .into_iter()
        .find(|p| p.zone == zone && p.id == id)
}
pub fn by_index(index: u8) -> Option<Passage> {
    passages().into_iter().find(|p| p.index == index)
}

/// The text a marker shows (ENGINE-AUTHORED).
pub mod text {
    pub const LEADS: &str = "The way leads onward.";
    pub const SEALED: &str = "It is sealed fast. The way beyond lies in the past.";
}
