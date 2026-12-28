//! re816: Seekers of Adoulin, the first slice (post-75 phase 7): the
//! retail way into Adoulin, its first missions, the Waypoints of Adoulin
//! and its frontier, and the Geomancer and Rune Fencer unlock quests (the
//! SOA1 record).
//!
//! LandSandBoat's mission, quest and Waypoint scripts are read as a
//! behaviour reference (no code copied); the ids, positions, events and
//! Waypoint table values are its data (`content/lsb/soa.tsv`, GPL-3.0-or-later) and
//! every event is in the owned banks.
//!
//! **The way in (retail's gate, user decision 2026-11-21: kept even where it
//! blocks).** Mission 1-1, "Rumors from the West", is current for every
//! character (LandSandBoat sets it at creation). Darcia in Lower Jeuno plays
//! 10117 and hands over the Geomagnetron (mission 1-2, "The Geomagnetron").
//! Examining a Geomagnetic Fount (the base game's dungeons and fields) on
//! mission 1-2 attunes it; Darcia then plays 10118 and hands over the
//! Adoulinian Charter Permit (mission 1-3, "Onward to Adoulin"). The Waypoint
//! of Lower Jeuno plays 10120 and carries the character to Ceizak
//! Battlegrounds (LandSandBoat's `setPos`), whose arrival plays 3 and
//! completes 1-3. The engine has no event menu round trip, so 10117's paid
//! skip (1,000,000 gil) is not offered: the accepting option is taken, as
//! the other owned menus. That device is mission 1-3's only: Waypoints
//! exist in Adoulin and its frontier only (user decision 2026-11-20), so
//! Lower Jeuno's own Waypoint menu (10121) is not served.
//!
//! **Missions 1-4 and 1-5.** Arriving in Western Adoulin on 1-4,
//! "Heartwings and the Kindhearted", plays 2; Brenton then plays 3 (1-5,
//! "Pioneer Registration"): the Pioneer's Badge, the Map of Adoulin and
//! 1,000 bayld. Mission 1-6, "Life on the Frontier", is current and waits
//! for its imprimatur gate (LandSandBoat's `imprimaturGate`: imprimaturs
//! spent on coalition assignments, which neither LandSandBoat nor the
//! engine has), so Brenton's 4 is not offered (retail's gate kept).
//!
//! **Waypoints** (LandSandBoat's `waypoint` global as a reference).
//! Examining a Waypoint of Western or Eastern Adoulin, Yahse Hunting
//! Grounds or Ceizak Battlegrounds attunes it (its unlock slot in SOA1).
//! An attuned Waypoint's menu warps to the others for kinetic units: within
//! the cities 1 (15 between the cities' own and another group's), to the
//! frontier 2 within one area, 50 across, and only from a city Waypoint.
//! Kinetic units are charged by trading crystals to a Waypoint (re817: the
//! menu's crystal trade, `authority::field_drop_actions`; crystals drop under
//! Signet, `field_drops`); a warp the stock cannot pay is refused ("Your
//! stock of kinetic units is insufficient."), retail's rule kept.
//!
//! **Geomancer: "Dances with Luopans"** (Sylvie, Western Adoulin; main
//! level 30). 31 (or 32 after a refusal) accepts the quest; an Ergon Locus
//! of the character's nation (La Theine Plateau, Konschtat Highlands,
//! Tahrongi Canyon) gives the Fistful of Homeland Soil. re817: Sylvie then
//! takes a Petrified Log (a field drop since re817: speaking to her while
//! carrying one is the trade) for the Luopan (34); with it, resting inside
//! one of the Ergon Locus areas of Ceizak Battlegrounds or Yahse Hunting
//! Grounds (LandSandBoat's cylindrical trigger areas) for a random half
//! minute to eight minutes wells up the mystical warmth; Sylvie's 36 then
//! completes the quest (the Plate of Indi-Poison, the Matre Bell, the
//! Geomancer and its job gesture; 35 is her reminder while the warmth is
//! still wanted). The retail quest works, so the job station no longer
//! unlocks the Geomancer (a career that already unlocked it keeps it).
//!
//! **Rune Fencer: "Children of the Rune"** (Octavien, Eastern Adoulin; main
//! level 30). 23 (or 24) accepts it; the Yahse Wildflower of Yahse Hunting
//! Grounds gives the Yahse Wildflower Petal; 26 then completes it: the
//! Sowilo Claymore, the Rune Fencer job and its job gesture (29 hands the
//! claymore over later when the bag was full). The retail quest works, so
//! the job station no longer unlocks Rune Fencer (a career that already
//! unlocked it keeps it).
//!
//! SOA1 is saved only once something in it differs from a fresh
//! character's (save165/journal147); every other save keeps its bytes.
//!
//! **re835.** Flavors of Our Lives (Berghent's 80/81, its answer read
//! back; Masad's 83/104; Dewalt's 85/105) runs to its Rala Waterways step
//! (not baked). Missions 1-6 (Brenton's 4), 1-7 (Ploh Trishbahk), 1-8
//! (Levil's 6/7, its answer read back), 2-1 (Masad's 8), 2-1-1 (Levil's 9)
//! and 2-1-2 (Eastern Adoulin's trigger area 1, 1502) are served behind
//! 1-6's imprimatur gate (LandSandBoat's `imprimaturGate`), which nothing
//! opens: no coalition assignment spends an imprimatur. 2-2 waits for
//! Cirdas Caverns. SOA1 holds 1-6 at the latest; later missions, Flavors of
//! Our Lives, the imprimaturs and the Adoulin fame ride beside the save
//! ([`Record::extension`], `world_host::mission_progress`).
//!
//! **re839.** Engine-authored Coalition Assignments (`crate::coalition`)
//! spend imprimaturs and raise the Adoulin fame, so 1-6's and 1-8's gates
//! open in play. 2-2 (Cirdas Caverns' trigger area 1, 12), 2-2-1 (Yorcia
//! Weald's zone-in 1) and 2-2-2 (Yorcia's Tear at the Ergon Locus ???, the
//! Pellucid Afflusion's 2) run to 2-3, and Flavors of Our Lives completes
//! (Chalvava's 8, the Blightberry, Berghent's 87). The re835 extension keeps
//! 2-2 and `Prog` 2 at most (v118's reader); the desk, a later mission and
//! the later flags ride in `.coalition` ([`Record::coalition_extension`]).
//!
//! **re855.** 2-5-2 to 2-7 (LandSandBoat's mission scripts, the rows of
//! `content/lsb/story-steps.tsv`): Rala Waterways' zone-in 356 (status 1),
//! Sluice Gate #6's 343 (the password prompt: the engine plays no text
//! entry, so History's password is taken as entered, LandSandBoat's option
//! 0) with the Note Detailing Seditious Plans, Ploh Trishbahk's 1505 (2-6),
//! Chalvava's 344/345 (2-6-1, option 1 read back; the Box of Adoulinian
//! Tomatoes) and 360, Ploh Trishbahk's 1506 (2-6-2), Sluice Gate #6's 352
//! (2-7); 2-7-1 Behind the Sluices is current (its crank, sluice gate
//! battle and Leafkin steps are not served). `.extras`' story bytes keep
//! 2-5-2 at status 0 for v120/v121; the rest rides in its later-story entry
//! ([`Record::latest_story`], `world_host::extras`).
//!
//! **re861.** 2-7-1 to 3-1-1 (LandSandBoat's mission scripts and its
//! `behind_the_sluices` instance; the rows of `content/lsb/story-steps.tsv`).
//! 2-7-1: the Storage Container hands over the Waterway Facility Crank;
//! without it Sluice Gate #6 answers with Rala's owned 8090
//! (`PERHAPS_THE_WISEST`); with it 359 (status 1), then 361, whose answer
//! 1 (read back) makes status 2; the Antiquated Sluice Gate then spends
//! the crank and opens the sluice battle (`crate::instance_battles`).
//! **ENGINE**: LandSandBoat's instance entry 5511 is a menu its server
//! fills through an event update (the owned event alone lists only "None."
//! and "Stonewalled."), so it is not played: the gate's own line opens the
//! battle. Rala Waterways
//! [U] is not in the catalog, so the battle is fought in Rala Waterways
//! before the Antiquated Sluice Gate, against The Keeper and The Briars at
//! Rala's own owned rows (LandSandBoat's four foes are [U]'s rows; their
//! equipped looks have no owned monster rig, so they are drawn with the
//! owned Crystal Warrior rigs), levels the engine's; a lost battle gives
//! the crank again at the Storage Container. Won: status 3 and
//! LandSandBoat's `setPos` back by the gate, whose arrival plays 353 and
//! completes it. 2-7-2: Eastern Adoulin's trigger area 1 plays 1507 (the
//! next day's `Timer` for 2-7-3). 2-7-3: Levil's 129 past the imprimatur
//! gate (30) and the `Timer` (option 1 completes it, another answer status
//! 1), else 126. 3-1-0: Western Adoulin's trigger area 1 (the airship
//! docks) plays 130; 3-1-1: Eastern Adoulin's trigger area 1 plays 1509
//! (Levil's 138 meanwhile). 3-1-2, A Curse from the Past, is current (not
//! served). `.extras`' later-story entry keeps 2-7-1 at status 0 for
//! v122/v123 and the rest in its deeper bytes ([`Record::deepest_story`]).
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/soa.tsv");

/// The areas (LandSandBoat zone ids).
pub const LOWER_JEUNO: u16 = 245;
pub const WESTERN_ADOULIN: u16 = 256;
pub const EASTERN_ADOULIN: u16 = 257;
pub const YAHSE_HUNTING_GROUNDS: u16 = 260;
pub const CEIZAK_BATTLEGROUNDS: u16 = 261;
pub const AREAS: [u16; 4] = [
    WESTERN_ADOULIN,
    EASTERN_ADOULIN,
    YAHSE_HUNTING_GROUNDS,
    CEIZAK_BATTLEGROUNDS,
];
/// The homeland Ergon Loci (the nations' starting fields).
pub const LA_THEINE_PLATEAU: u16 = 102;
pub const KONSCHTAT_HIGHLANDS: u16 = 108;
pub const TAHRONGI_CANYON: u16 = 117;

/// The actors: owned ids (LandSandBoat's npc_list rows; in the Adoulin
/// areas the owned rows are one below LandSandBoat's, `lsb-entities.tsv`).
pub const DARCIA: u32 = 0x010f_50df;
pub const BRENTON: u32 = 0x0110_008f;
pub const SYLVIE: u32 = 0x0110_0089;
pub const OCTAVIEN: u32 = 0x0110_1073;
/// re835: missions 1-6 to 2-1-2, Flavors of Our Lives and the fame
/// checker (owned rows one below LandSandBoat's, `lsb-entities.tsv`).
pub const LEVIL: u32 = 0x0110_0090;
pub const MASAD: u32 = 0x0110_0164;
pub const BERGHENT: u32 = 0x0110_0135;
pub const DEWALT: u32 = 0x0110_00bd;
pub const IYVAH_HALOHM: u32 = 0x0110_108c;
pub const PLOH_TRISHBAHK: u32 = 0x0110_108d;
/// re835: the owned events (LandSandBoat's mission and quest scripts).
pub const BRENTON_FRONTIER: u16 = 4;
pub const PLOH_DINNER: u16 = 1500;
pub const PLOH_NOT_YET: u16 = 1501;
pub const LEVIL_ARCIELA: u16 = 6;
pub const LEVIL_ARCIELA_AGAIN: u16 = 7;
pub const MASAD_BUDDING: u16 = 8;
pub const LEVIL_LIGHT: u16 = 9;
pub const LEVIL_BUDDING: u16 = 102;
pub const LEVIL_HEIRLOOM: u16 = 103;
pub const HEIRLOOM_EVENT: u16 = 1502;
pub const FLAVORS_OFFER: u16 = 80;
pub const FLAVORS_OFFER_AGAIN: u16 = 81;
pub const FLAVORS_REMINDER: u16 = 82;
pub const FLAVORS_MASAD: u16 = 83;
pub const FLAVORS_DEWALT: u16 = 85;
pub const FLAVORS_MASAD_WAIT: u16 = 104;
pub const FLAVORS_DEWALT_AGAIN: u16 = 105;
pub const FAME_CHECK: u16 = 562;
/// LandSandBoat's answers: Flavors of Our Lives' 80/81 and Levil's 6/7
/// accept with option 1.
pub const ACCEPTS: i32 = 1;
/// re835: Eastern Adoulin's trigger area 1 (LandSandBoat's
/// `defineZoneAroundXYZ(zone, 1, 100.580, -40.150, -63.830, 7)`: a cube of
/// half side 7 m around Ploh Trishbahk; engine frame, y up).
pub const HEIRLOOM_AREA: ([f32; 3], f32) = ([100.580, 40.150, -63.830], 7.);
/// re835: Ploh Trishbahk's dinner hours (LandSandBoat's `isDinnerTime`:
/// Vana'diel 15:00 to 22:59).
pub const DINNER_HOURS: std::ops::RangeInclusive<u32> = 15..=22;
/// re835: LandSandBoat's imprimatur gates (`imprimaturGate(player, n)`:
/// imprimaturs spent at least 100 minus Adoulin fame level times n).
pub const FRONTIER_GATE: u16 = 10;
pub const ARCIELA_GATE: u16 = 20;
pub const FLAVORS: &str = "Flavors of Our Lives";
pub const DINNER_INVITATION: &str = "Dinner Invitation";
/// re835: LandSandBoat's fame ranks (`xi.data.fame.rankPoints`, its ten-
/// times scale).
pub const FAME_RANKS: [u16; 9] = [0, 50, 125, 225, 325, 425, 488, 550, 613];
/// re835: the extension's bytes beside the save.
pub const EXTENSION_SIZE: usize = 14;
/// re839: the `.coalition` sidecar's bytes per record: the desk
/// (`coalition::SIZE`), a mission past An Aimless Journey (0: none) and
/// the later flags.
pub const COALITION_SIZE: usize = crate::coalition::SIZE + 2;

/// SoA mission ids (LandSandBoat's `xi.mission.id.soa`, log area 12).
pub const RUMORS_FROM_THE_WEST: u8 = 0;
pub const THE_GEOMAGNETRON: u8 = 1;
pub const ONWARD_TO_ADOULIN: u8 = 3;
pub const HEARTWINGS_AND_THE_KINDHEARTED: u8 = 5;
pub const PIONEER_REGISTRATION: u8 = 6;
pub const LIFE_ON_THE_FRONTIER: u8 = 7;
/// re835.
pub const MEETING_OF_THE_MINDS: u8 = 8;
pub const ARCIELA_APPEARS_AGAIN: u8 = 9;
pub const BUDDING_PROSPECTS: u8 = 11;
pub const THE_LIGHT_SHINING_IN_YOUR_EYES: u8 = 12;
pub const THE_HEIRLOOM: u8 = 13;
pub const AN_AIMLESS_JOURNEY: u8 = 14;
/// re839: missions 2-2-1, 2-2-2 and 2-3 (Cirdas Caverns, Yorcia Weald).
pub const ORTHARSYNE: u8 = 15;
pub const IN_THE_PRESENCE_OF_ROYALTY: u8 = 16;
pub const THE_TWIN_WORLD_TREES: u8 = 17;
/// re842: 2-3 to 2-5-1 (LandSandBoat's `xi.mission.id.soa`).
pub const HONOR_AND_AUDACITY: u8 = 18;
pub const THE_WATERGARDEN_COLISEUM: u8 = 19;
pub const FRICTION_AND_FISSURES: u8 = 20;
pub const THE_CELENNIA_MEMORIAL_LIBRARY: u8 = 21;
/// re847: 2-5-2 (LandSandBoat's `xi.mission.id.soa`).
pub const FOR_WHOM_DO_WE_TOIL: u8 = 23;
/// re855: 2-6 to 2-7-1 (LandSandBoat's `xi.mission.id.soa`).
pub const AIMING_FOR_YGNAS: u8 = 26;
pub const CALAMITY_IN_THE_KITCHEN: u8 = 27;
pub const ARCIELAS_PROMISE: u8 = 29;
pub const PREDATORS_AND_PREY: u8 = 30;
pub const BEHIND_THE_SLUICES: u8 = 31;
/// re861: 2-7-2 to 3-1-2 (LandSandBoat's `xi.mission.id.soa`).
pub const THE_LEAFKIN_MONARCH: u8 = 34;
pub const YGGDRASIL: u8 = 35;
pub const RETURN_OF_THE_EXORCIST: u8 = 37;
pub const THE_MERCILESS_ONE: u8 = 38;
pub const A_CURSE_FROM_THE_PAST: u8 = 39;
/// re861: the last mission (at status 0) v122/v123's later-story reader
/// knows: a later one, or 2-7-1 past status 0 or with its crank, is kept
/// there as 2-7-1 at status 0, and in full in the entry's deeper bytes
/// ([`Record::deepest_story`]).
pub const LAST_LATER: u8 = BEHIND_THE_SLUICES;
/// re871: the last mission (at status 0, no chapter-3 flags) v124/v125's
/// deeper-bytes reader knows: a later state is kept there as this one,
/// and in full in `.extras`' further story entry ([`Record::further_story`]).
pub const LAST_DEEPER: u8 = A_CURSE_FROM_THE_PAST;
/// re871: Seekers of Adoulin 3-1-2 to 3-3-5.
/// re907: Teodor's dice game and 3-4-0 to 3-5-3.
pub mod boom_or_bust;
pub mod chapter_four;
pub mod chapter_three;
pub mod chapter_three_late;
/// re861: 2-7-1 to 3-1-1's owned events and actors (LandSandBoat's
/// mission scripts and `behind_the_sluices`; every event in the owned
/// banks).
pub const SLUICE_CRANKED: u16 = 359;
pub const SLUICE_CRANKED_PARAMS: [i32; 8] = [258, 102, 0, 0, 0, 0, 0, 0];
pub const SLUICE_ENTER: u16 = 361;
/// LandSandBoat's instance entry menu (`xi.instance.lookup`'s 25900 row:
/// `startEvent(5511, 258, 8)`); re871: played, its update replies served
/// (`crate::event_updates`: `updateEvent(258, 8, 0, 1, 0, 0, 0, 1)` and
/// `(..., 8)`), its end read back: zone work 0x1001 [`SLUICE_ENTERED`]
/// (8, the instance entered; "None." and "No." leave 0x40000000).
pub const SLUICE_INSTANCE: u16 = 5511;
pub const SLUICE_INSTANCE_PARAMS: [i32; 8] = [258, 8, 0, 0, 0, 0, 0, 0];
pub const SLUICE_ENTERED: i32 = 8;
/// re871: Rala Waterways [U]'s event 1000 (LandSandBoat's
/// `onInstanceComplete`), whose end (option 0) `setPos`es back into Rala
/// Waterways.
pub const SLUICE_COMPLETE: u16 = 1000;
pub const RALA_WATERWAYS_U: u16 = crate::landscapes::RALA_WATERWAYS_U;
/// re871: the instance's four foes and Arciela (LandSandBoat's
/// `instance_entities` of 25900, Rala Waterways [U]'s own owned rows: the
/// zone's table numbers them as LandSandBoat does).
pub const ARCIELA_BTS: u32 = 0x0110_3042;
pub const THE_KEEPER_U: u32 = 0x0110_3043;
pub const MISTDAGGER: u32 = 0x0110_3044;
pub const THE_BRIARS_ELVAAN: u32 = 0x0110_3045;
pub const THE_BRIARS_GALKA: u32 = 0x0110_3046;
/// re871: Arciela's alter ego (LandSandBoat's Trust: Arciela, 965), the
/// ally the battle seats beside the character (`authority::trust_actions`'
/// guest seat; LandSandBoat's own ally is the instance's mob 17838146 with
/// `allegiance: player`).
pub const ARCIELA_TRUST: u16 = 965;
/// re871: the foes' LandSandBoat looks (`data/zones/rala_waterways_u/
/// mobs.yaml`, `type: equipped`): race, face and the eight `slot << 12 |
/// model` words (head, body, hands, legs, feet, main, sub, ranged).
pub const FOE_LOOKS: [(u32, u8, u8, [u16; 8]); 4] = [
    (
        THE_KEEPER_U,
        1,
        1,
        [4441, 8536, 12288, 16728, 20483, 24756, 28672, 0],
    ),
    (
        MISTDAGGER,
        2,
        2,
        [4096, 8421, 12472, 16472, 20664, 24891, 28987, 0],
    ),
    (
        THE_BRIARS_ELVAAN,
        3,
        1,
        [4441, 8293, 12288, 16387, 20483, 24846, 28672, 0],
    ),
    (
        THE_BRIARS_GALKA,
        8,
        2,
        [4096, 8534, 12630, 16726, 20822, 24671, 28672, 0],
    ),
];
/// re871: a sluice foe's look (`lsb_npcs`' equipped looks).
pub fn foe_look(id: u32) -> Option<(u8, u8, [u16; 8])> {
    FOE_LOOKS
        .iter()
        .find(|f| f.0 == id)
        .map(|f| (f.1, f.2, f.3))
}
pub const SLUICE_RETURN: u16 = 353;
pub const LEAFKIN_EVENT: u16 = 1507;
pub const LEVIL_YGGDRASIL: u16 = 129;
/// (126 is 2-5-2 to 2-7's [`LEVIL_TOIL`] too, with its parameter 238 here.)
pub const LEVIL_YGGDRASIL_WAIT: u16 = LEVIL_TOIL;
pub const YGGDRASIL_GATE: u16 = 30;
pub const EXORCIST_EVENT: u16 = 130;
pub const EXORCIST_PARAMS: [i32; 8] = [256, 23, 2964, 0, 0, 0, 0, 0];
pub const LEVIL_EXORCIST: u16 = 138;
pub const MERCILESS_EVENT: u16 = 1509;
/// re861: Rala Waterways' Storage Container and Antiquated Sluice Gate
/// (LandSandBoat's 17834348 and 17834298, the owned rows three below).
pub const STORAGE_CONTAINER: u32 = 0x0110_2169;
pub const ANTIQUATED_SLUICE_GATE: u32 = 0x0110_2137;
/// re861: LandSandBoat's `setPos(-530.6, -5.7, 59.9, 128)` after the
/// instance (server frame).
pub const SLUICE_RETURN_AT: ([f32; 3], u8) = ([-530.6, -5.7, 59.9], 128);
/// re861: Western Adoulin's trigger area 1 (LandSandBoat's
/// `registerCuboidTriggerArea(1, 13, 0, 123.518, 28, 0, 173)`: x 13-28, z
/// 123.518-173; its y bounds coincide, so the engine checks x and z only).
pub const AIRSHIP_AREA: ([f32; 2], [f32; 2]) = ([13.0, 123.518], [28.0, 173.0]);
pub const CRANK: &str = "Waterway Facility Crank";
pub const GOT_CRANK: &str = "Obtained key item: Waterway Facility Crank.";
pub const LOST_CRANK: &str = "Lost key item: Waterway Facility Crank.";
/// re861: 2-7-1's flag (kept in the later-story entry's deeper bytes).
const CRANK_HELD: u8 = 1;
/// re855: the last mission (at status 0) v120/v121's `.extras` reader
/// knows: a later one, or 2-5-2 past status 0, is kept there as 2-5-2 at
/// status 0, and in full in `.extras`' later-story entry
/// ([`Record::latest_story`]).
pub const LAST_EXTRAS: u8 = FOR_WHOM_DO_WE_TOIL;
/// re855: 2-5-2 to 2-7's owned events and actors (LandSandBoat's mission
/// scripts; every event in the owned banks): Rala Waterways' zone-in 356
/// (2-5-2, status 1), Sluice Gate #6's 343 (2-5-2's password; complete)
/// and 352 (2-7, complete), Ploh Trishbahk's 1505 (2-6, parameter 257) and
/// 1506 (2-6-2, parameters 257, 23, 2964), Chalvava's 344 (2-6-1, parameter
/// 258; option 1 completes it, another leaves status 1), 345 (again) and
/// 360 (2-6-2's line).
pub const TOIL_ARRIVAL: u16 = 356;
pub const SLUICE_PASSWORD: u16 = 343;
pub const SLUICE_PREDATORS: u16 = 352;
pub const PLOH_YGNAS: u16 = 1505;
pub const PLOH_PROMISE: u16 = 1506;
pub const PLOH_PROMISE_PARAMS: [i32; 8] = [257, 23, 2964, 0, 0, 0, 0, 0];
pub const CHALVAVA_CALAMITY: u16 = 344;
pub const CHALVAVA_CALAMITY_AGAIN: u16 = 345;
pub const CHALVAVA_PROMISE: u16 = 360;
/// re855: Sluice Gate #6 of Rala Waterways (LandSandBoat's 17834346, the
/// owned row three below it as the zone's other rows: `0x01102167`).
pub const SLUICE_GATE: u32 = 0x0110_2167;
/// re855: the mission key items (LandSandBoat's rewards; lines of their
/// own, as the other mission key items past what SOA1 holds).
pub const SEDITIOUS_PLANS: &str = "Obtained key item: Note Detailing Seditious Plans.";
pub const ADOULINIAN_TOMATOES: &str = "Obtained key item: Box of Adoulinian Tomatoes.";
/// re847: the last mission v119's `.coalition` reader knows (a later one,
/// and a status of 2-5-1 past 0, rides in `.extras`,
/// [`Record::later_story`]).
pub const LAST_STORIED: u8 = THE_CELENNIA_MEMORIAL_LIBRARY;
/// re847: The Celennia Memorial Library (284) and its 2-5-1 actors
/// (LandSandBoat's mission script; the owned rows of the zone's table):
/// Yefafa's 1 (parameter 284), History's 1003 (parameter 1; its update
/// with option 1 shows the password: status 1), Levil's 125 then.
pub const CELENNIA_MEMORIAL_LIBRARY: u16 = 284;
pub const YEFAFA: u32 = 0x0111_c01e;
pub const HISTORY: u32 = 0x0111_c018;
pub const YEFAFA_EVENT: u16 = 1;
pub const HISTORY_EVENT: u16 = 1003;
pub const LEVIL_LIBRARY_DONE: u16 = 125;
pub const LEVIL_TOIL: u16 = 126;
/// re842: their owned events (LandSandBoat's mission scripts; every one in
/// the owned banks): Eastern Adoulin's trigger area 2 (2-3), Rala
/// Waterways' zone-in (2-4-0), Yeggha Dolashi (2-4-1), Levil (127 the
/// reminder, 123 2-5-0, 124 2-5-1's).
pub const TWIN_TREES_EVENT: u16 = 1503;
pub const RALA_ARRIVAL: u16 = 342;
pub const YEGGHA_EVENT: u16 = 0;
pub const LEVIL_RUMORS: u16 = 127;
pub const LEVIL_FRICTION: u16 = 123;
pub const LEVIL_LIBRARY: u16 = 124;
pub const YEGGHA_DOLASHI: u32 = 0x0110_2146;
/// re842: Eastern Adoulin's trigger area 2 (LandSandBoat's 7 m cube round
/// Oscairn, engine frame).
pub const TWIN_TREES_AREA: ([f32; 3], f32) = ([-80.214, 0.150, 30.717], 7.);
/// re842: Flavors of Our Lives' other rewards (LandSandBoat's
/// `quest.reward`: 500 EXP and the title Potation Pathfinder; the engine
/// keeps no title list, the completed quest is the record).
pub const FLAVORS_EXP: u32 = 500;
pub const FLAVORS_TITLE: &str = "Potation Pathfinder";
/// re839: the last mission v118's extension reader knows (a later one is
/// kept there as this one at status 0, and in full in `.coalition`).
pub const EXTENDED: u8 = AN_AIMLESS_JOURNEY;
/// re839: the owned events (LandSandBoat's mission and quest scripts).
pub const CIRDAS_LOCUS_EVENT: u16 = 12;
pub const YORCIA_ARRIVAL: u16 = 1;
pub const PELLUCID_EVENT: u16 = 2;
pub const CHALVAVA_EVENT: u16 = 8;
pub const CHALVAVA_AGAIN: u16 = 9;
pub const FLAVORS_DONE: u16 = 87;
/// re839: Cirdas Caverns' trigger area 1 (LandSandBoat's cube of half side
/// 15 m around the Ergon Locus at (-140, 10, 60); engine frame, y up).
pub const CIRDAS_AREA: ([f32; 3], f32) = ([-140.0, -10.0, 60.0], 15.);
/// re839: the actors (owned rows of their zones' tables).
pub const PELLUCID_AFFLUSION: u32 = 0x0110_724f;
pub const YORCIA_LOCUS_QM: u32 = 0x0110_7250;
pub const CHALVAVA: u32 = 0x0110_213d;
pub const HARVESTING_POINT: u32 = 0x0110_41e5;
pub const RALA_WATERWAYS: u16 = 258;
pub const YORCIA_WEALD: u16 = 263;
pub const CIRDAS_CAVERNS: u16 = 270;
/// re839: Flavors of Our Lives' reward (LandSandBoat's 300 bayld; its 500
/// EXP and title are not served).
pub const FLAVORS_BAYLD: u32 = 300;
/// The missions in order (a mission never goes back).
pub const MISSIONS: [u8; 70] = [
    RUMORS_FROM_THE_WEST,
    THE_GEOMAGNETRON,
    ONWARD_TO_ADOULIN,
    HEARTWINGS_AND_THE_KINDHEARTED,
    PIONEER_REGISTRATION,
    LIFE_ON_THE_FRONTIER,
    MEETING_OF_THE_MINDS,
    ARCIELA_APPEARS_AGAIN,
    BUDDING_PROSPECTS,
    THE_LIGHT_SHINING_IN_YOUR_EYES,
    THE_HEIRLOOM,
    AN_AIMLESS_JOURNEY,
    ORTHARSYNE,
    IN_THE_PRESENCE_OF_ROYALTY,
    THE_TWIN_WORLD_TREES,
    HONOR_AND_AUDACITY,
    THE_WATERGARDEN_COLISEUM,
    FRICTION_AND_FISSURES,
    THE_CELENNIA_MEMORIAL_LIBRARY,
    FOR_WHOM_DO_WE_TOIL,
    // re855.
    AIMING_FOR_YGNAS,
    CALAMITY_IN_THE_KITCHEN,
    ARCIELAS_PROMISE,
    PREDATORS_AND_PREY,
    BEHIND_THE_SLUICES,
    // re861.
    THE_LEAFKIN_MONARCH,
    YGGDRASIL,
    RETURN_OF_THE_EXORCIST,
    THE_MERCILESS_ONE,
    A_CURSE_FROM_THE_PAST,
    // re871.
    chapter_three::THE_PURGATION,
    chapter_three::THE_KEY,
    chapter_three::THE_PRINCESSS_DILEMMA,
    chapter_three::DARK_CLOUDS_AHEAD,
    chapter_three::THE_SMALLEST_OF_FAVORS,
    chapter_three::SUMMONED_BY_SPIRITS,
    chapter_three::EVIL_ENTITIES,
    chapter_three::ADOULIN_CALLING,
    chapter_three::THE_DISAPPEARANCE_OF_NYLINE,
    chapter_three::SHARED_CONSCIOUSNESS,
    chapter_three::CLEAR_SKIES,
    chapter_three::THE_MAN_IN_BLACK,
    // re907.
    chapter_three_late::TO_THE_VICTOR,
    chapter_three_late::AN_EXTRAORDINARY_GENTLEMAN,
    chapter_three_late::THE_ORDERS_TREASURES,
    chapter_three_late::AUGUSTS_HEIRLOOM,
    chapter_three_late::BEAUTY_AND_THE_BEAST,
    chapter_three_late::WILDCAT_WITH_A_GOLD_PELT,
    chapter_three_late::IN_SEARCH_OF_ARCIELA,
    chapter_three_late::LOOKING_FOR_LEADS,
    chapter_three_late::DRIFTING_NORTHWEST,
    // re911.
    chapter_three_late::KUMHAU_THE_FLASHFROST_NAAKUAL,
    chapter_three_late::SOUL_SIPHON,
    chapter_three_late::STONEWALLED,
    chapter_three_late::SALVATION,
    // 3-6-5 to 4-3-2 (4-3-2 current after 4-3-1; not served).
    chapter_four::GLIMMER_OF_PORTENT,
    chapter_four::INTO_THE_FIRE,
    chapter_four::MELVIEN_DE_MALECROIX,
    chapter_four::COURIER_CATASTROPHE,
    chapter_four::DONE_AND_DELIVERED,
    chapter_four::MINISTERIAL_WHISPERS,
    chapter_four::A_DAY_IN_THE_LIFE_OF_A_PIONEER,
    chapter_four::LIGHTING_THE_WAY,
    chapter_four::SAJJAKA,
    chapter_four::STUDYING_UP,
    chapter_four::A_VOW_OF_TRUTH,
    chapter_four::DARRCUILN,
    chapter_four::THE_GATES,
    chapter_four::MORIMAR,
    chapter_four::A_NEW_FORCE_ARISES,
];
/// re835: the missions the SOA1 record itself holds (v116 and earlier
/// refuse a later one): a later mission is recorded as Life on the
/// Frontier and rides beside the save ([`Record::extension`]).
pub const RECORDED: usize = 6;

pub fn mission_name(id: u8) -> Option<&'static str> {
    Some(match id {
        RUMORS_FROM_THE_WEST => "Rumors from the West",
        THE_GEOMAGNETRON => "The Geomagnetron",
        ONWARD_TO_ADOULIN => "Onward to Adoulin",
        HEARTWINGS_AND_THE_KINDHEARTED => "Heartwings and the Kindhearted",
        PIONEER_REGISTRATION => "Pioneer Registration",
        LIFE_ON_THE_FRONTIER => "Life on the Frontier",
        MEETING_OF_THE_MINDS => "Meeting of the Minds",
        ARCIELA_APPEARS_AGAIN => "Arciela Appears Again",
        BUDDING_PROSPECTS => "Budding Prospects",
        THE_LIGHT_SHINING_IN_YOUR_EYES => "The Light Shining in Your Eyes",
        THE_HEIRLOOM => "The Heirloom",
        AN_AIMLESS_JOURNEY => "An Aimless Journey",
        ORTHARSYNE => "Ortharsyne",
        IN_THE_PRESENCE_OF_ROYALTY => "In the Presence of Royalty",
        THE_TWIN_WORLD_TREES => "The Twin World Trees",
        HONOR_AND_AUDACITY => "Honor and Audacity",
        THE_WATERGARDEN_COLISEUM => "The Watergarden Coliseum",
        FRICTION_AND_FISSURES => "Friction and Fissures",
        THE_CELENNIA_MEMORIAL_LIBRARY => "The Celennia Memorial Library",
        FOR_WHOM_DO_WE_TOIL => "For Whom Do We Toil?",
        AIMING_FOR_YGNAS => "Aiming for Ygnas",
        CALAMITY_IN_THE_KITCHEN => "Calamity in the Kitchen",
        ARCIELAS_PROMISE => "Arciela's Promise",
        PREDATORS_AND_PREY => "Predators and Prey",
        BEHIND_THE_SLUICES => "Behind the Sluices",
        THE_LEAFKIN_MONARCH => "The Leafkin Monarch",
        YGGDRASIL => "Yggdrasil",
        RETURN_OF_THE_EXORCIST => "Return of the Exorcist",
        THE_MERCILESS_ONE => "The Merciless One",
        A_CURSE_FROM_THE_PAST => "A Curse from the Past",
        // re871.
        chapter_three::THE_PURGATION => "The Purgation",
        chapter_three::THE_KEY => "The Key",
        chapter_three::THE_PRINCESSS_DILEMMA => "The Princess's Dilemma",
        chapter_three::DARK_CLOUDS_AHEAD => "Dark Clouds Ahead",
        chapter_three::THE_SMALLEST_OF_FAVORS => "The Smallest of Favors",
        chapter_three::SUMMONED_BY_SPIRITS => "Summoned by Spirits",
        chapter_three::EVIL_ENTITIES => "Evil Entities",
        chapter_three::ADOULIN_CALLING => "Adoulin Calling",
        chapter_three::THE_DISAPPEARANCE_OF_NYLINE => "The Disappearance of Nyline",
        chapter_three::SHARED_CONSCIOUSNESS => "Shared Consciousness",
        chapter_three::CLEAR_SKIES => "Clear Skies",
        chapter_three::THE_MAN_IN_BLACK => "The Man in Black",
        chapter_three_late::TO_THE_VICTOR => "To the Victor",
        chapter_three_late::AN_EXTRAORDINARY_GENTLEMAN => "An Extraordinary Gentleman",
        chapter_three_late::THE_ORDERS_TREASURES => "The Order's Treasures",
        chapter_three_late::AUGUSTS_HEIRLOOM => "August's Heirloom",
        chapter_three_late::BEAUTY_AND_THE_BEAST => "Beauty and the Beast",
        chapter_three_late::WILDCAT_WITH_A_GOLD_PELT => "Wildcat with a Gold Pelt",
        chapter_three_late::IN_SEARCH_OF_ARCIELA => "In Search of Arciela",
        chapter_three_late::LOOKING_FOR_LEADS => "Looking for Leads",
        chapter_three_late::DRIFTING_NORTHWEST => "Drifting Northwest",
        chapter_three_late::KUMHAU_THE_FLASHFROST_NAAKUAL => "Kumhau, the Flashfrost Naakual",
        chapter_three_late::SOUL_SIPHON => "Soul Siphon",
        chapter_three_late::STONEWALLED => "Stonewalled",
        chapter_three_late::SALVATION => "Salvation",
        chapter_four::GLIMMER_OF_PORTENT => "Glimmer of Portent",
        chapter_four::INTO_THE_FIRE => "...Into the Fire",
        chapter_four::MELVIEN_DE_MALECROIX => "Melvien de Malecroix",
        chapter_four::COURIER_CATASTROPHE => "Courier Catastrophe",
        chapter_four::DONE_AND_DELIVERED => "Done and Delivered",
        chapter_four::MINISTERIAL_WHISPERS => "Ministerial Whispers",
        chapter_four::A_DAY_IN_THE_LIFE_OF_A_PIONEER => "A Day in the Life of a Pioneer",
        chapter_four::LIGHTING_THE_WAY => "Lighting the Way",
        chapter_four::SAJJAKA => "Sajjaka",
        chapter_four::STUDYING_UP => "Studying Up",
        chapter_four::A_VOW_OF_TRUTH => "A Vow of Truth",
        chapter_four::DARRCUILN => "Darrcuiln",
        chapter_four::THE_GATES => "The Gates",
        chapter_four::MORIMAR => "Morimar",
        chapter_four::A_NEW_FORCE_ARISES => "A New Force Arises",
        _ => return None,
    })
}

/// The owned events (LandSandBoat's mission and quest scripts).
pub const DARCIA_OFFER: u16 = 10117;
pub const DARCIA_PERMIT: u16 = 10118;
pub const JEUNO_WAYPOINT_EVENT: u16 = 10120;
pub const CEIZAK_ARRIVAL: u16 = 3;
pub const ADOULIN_ARRIVAL: u16 = 2;
pub const BRENTON_REGISTRATION: u16 = 3;
/// 10117's parameters: mission 1-1 (`0, turnOffDungeonInfo +
/// turnOffAskingForWork`) and mission 1-2 before the fount (`1,
/// turnOffAskingForWork`).
pub const OFFER_PARAMS: [i32; 8] = [0, 8 + 32, 0, 0, 0, 0, 0, 0];
pub const OFFER_AGAIN_PARAMS: [i32; 8] = [1, 32, 0, 0, 0, 0, 0, 0];
/// Dances with Luopans (quest log 9, id 118) at Sylvie.
pub const LUOPANS_OFFER: u16 = 31;
pub const LUOPANS_OFFER_AGAIN: u16 = 32;
pub const LUOPANS_REMINDER: u16 = 33;
/// re817: the Petrified Log trade, the luopan reminder and the completion.
pub const LUOPANS_TRADE: u16 = 34;
pub const LUOPANS_LUOPAN: u16 = 35;
pub const LUOPANS_DONE: u16 = 36;
/// re817: the Ergon Locus areas of Dances with Luopans (zone, x, z,
/// radius; LandSandBoat's cylindrical trigger areas, server x and z).
pub const LOCUS_AREAS: [(u16, f32, f32, f32); 3] = [
    (CEIZAK_BATTLEGROUNDS, 357.819, -250.201, 11.),
    (CEIZAK_BATTLEGROUNDS, 87.2, 72.9, 8.),
    (YAHSE_HUNTING_GROUNDS, -447.7, 362.799, 6.6),
];
/// re817: the rest a Locus area asks, in seconds (LandSandBoat: three
/// healing ticks of 10 s, at most eight minutes).
pub const LOCUS_REST: (u32, u32) = (30, 8 * 60);
/// Children of the Rune (quest log 9, id 119) at Octavien.
pub const RUNE_OFFER: u16 = 23;
pub const RUNE_OFFER_AGAIN: u16 = 24;
pub const RUNE_REMINDER: u16 = 25;
pub const RUNE_ENHANCEMENT: u16 = 26;
pub const RUNE_DEFAULT: u16 = 27;
pub const RUNE_DONE: u16 = 28;
pub const RUNE_REWARD_PENDING: u16 = 29;
/// LandSandBoat's `ADVANCED_JOB_LEVEL` (main job).
pub const QUEST_LEVEL: u8 = 30;
/// Mission 1-5's bayld.
pub const REGISTRATION_BAYLD: u32 = 1_000;
/// The kinetic unit ceiling (LandSandBoat's 50,000).
pub const KINETIC_CAP: u16 = 50_000;

/// The owned Waypoint lines, by number (`crate::owned_text`): the install
/// gives their text at run time. Every zone with a Waypoint holds them
/// under its own numbers; Western Adoulin's (zone 256) give them here.
pub mod lines {
    use crate::owned_text::Line;
    pub const ZONE: u16 = 256;
    /// A Waypoint examined.
    pub const WAYPOINT: Line = Line::new(ZONE, 7782, 0);
    /// The etching on a Waypoint about its crystal trade.
    pub const KINETIC_TRADE: Line = Line::new(ZONE, 7804, 0);
    pub const ALL: [Line; 2] = [WAYPOINT, KINETIC_TRADE];
}

/// An owned Waypoint line as shown ("" when hidden).
pub fn say(line: crate::owned_text::Line) -> String {
    crate::owned_text::text(line, &crate::owned_text::Fill::default())
}

/// The owned text the engine shows (Western Adoulin's and King Ranperre's
/// Tomb's English event messages; LandSandBoat's text ids name them). The
/// lines not marked Engine text are LandSandBoat's quotes of them (the
/// zones' `IDs.lua` comments, GPL-3.0-or-later, see NOTICE).
pub mod text {
    pub const FOUNT_ATTUNED: &str =
        "Your Geomagnetron has been attuned to a geomagnetic fount in the corresponding locale.";
    pub const FOUNT_ALREADY: &str =
        "Your device has already been attuned to a geomagnetic fount in the corresponding locale.";
    pub const FOUNT_FAINT: &str = "A faint energy wafts up from the ground.";
    pub const WAYPOINT_ATTUNED: &str = "Your Geomagnetron has been attuned to a geomagnetic fount";
    /// Engine text: the crystal trade refused with no crystals carried.
    pub const NO_CRYSTALS: &str = "You carry no crystals to trade.";
    pub const INSUFFICIENT_UNITS: &str = "Your stock of kinetic units is insufficient.";
    /// re817: the crystal trade (Western Adoulin's English event messages,
    /// LandSandBoat's 7838-7842).
    pub const KINETIC_LIMIT: &str =
        "You have reached your limit of kinetic units and cannot charge your artifact any further.";
    pub const KINETIC_CHARGED: &str = "Your artifact has been charged with {n} kinetic unit{s}. Your current stock of kinetic units totals {total}.";
    pub const KINETIC_TERMINAL: &str =
        "Your artifact has been charged to its terminal volume of kinetic units.";
    pub const KINETIC_SURPLUS: &str = "A surplus of {n} kinetic units has been lost to the aether.";
    /// Engine text: the menu row of the crystal trade.
    pub const KINETIC_ROW: &str = "Trade crystals | {n} kinetic units";
    /// Engine text: the stock line of the menu.
    pub const STOCK: &str = "Kinetic units: {n}";
    /// re817: a Locus area (Ceizak Battlegrounds' and Yahse Hunting
    /// Grounds' English event messages).
    pub const UNCANNY_SENSATION: &str = "You are assaulted by an uncanny sensation.";
    pub const ENERGIES_COURSE: &str = "The arcane energies begin to course within your veins.";
    pub const MYSTICAL_WARMTH: &str = "You feel a mystical warmth welling up inside you!";
    /// Engine text: an Ergon Locus with nothing to give.
    pub const LOCUS: &str = "An Ergon Locus pulses faintly.";
    /// Engine text: the Yahse Wildflower with nothing to give.
    pub const WILDFLOWER: &str = "A delicate wildflower sways in the breeze.";
    /// re855: Rala Waterways' owned message 6409 (LandSandBoat's
    /// `NOTHING_OUT_OF_ORDINARY`), Sluice Gate #6's page off its steps.
    pub const NOTHING_OUT_OF_ORDINARY: &str = "There is nothing out of the ordinary here.";
    /// re861: Rala Waterways' owned 8090 (LandSandBoat's
    /// `PERHAPS_THE_WISEST`, its key item named).
    /// re861: the Antiquated Sluice Gate opening (ENGINE text).
    pub const SLUICE_OPENS: &str =
        "You fit the crank to the decrepit sluice gate and turn it. The gate grinds open.";
    pub const PERHAPS_THE_WISEST: &str = "Perhaps the wisest approach would be to search for a Waterway Facility Crank with which to open the decrepit sluice gate.";
}

/// The key items SOA1 holds (LandSandBoat's `xi.keyItem` names), each a
/// flag bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Geomagnetron = 0,
    AdoulinianCharterPermit = 1,
    PioneersBadge = 2,
    MapOfAdoulin = 3,
    FistfulOfHomelandSoil = 4,
    Luopan = 5,
    YahseWildflowerPetal = 6,
    JobGestureGeomancer = 7,
    JobGestureRuneFencer = 8,
}
impl Key {
    pub const ALL: [Self; 9] = [
        Self::Geomagnetron,
        Self::AdoulinianCharterPermit,
        Self::PioneersBadge,
        Self::MapOfAdoulin,
        Self::FistfulOfHomelandSoil,
        Self::Luopan,
        Self::YahseWildflowerPetal,
        Self::JobGestureGeomancer,
        Self::JobGestureRuneFencer,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Geomagnetron => "Geomagnetron",
            Self::AdoulinianCharterPermit => "Adoulinian Charter Permit",
            Self::PioneersBadge => "Pioneer's Badge",
            Self::MapOfAdoulin => "Map of Adoulin",
            Self::FistfulOfHomelandSoil => "Fistful of Homeland Soil",
            Self::Luopan => "Luopan",
            Self::YahseWildflowerPetal => "Yahse Wildflower Petal",
            Self::JobGestureGeomancer => "Job Gesture: Geomancer",
            Self::JobGestureRuneFencer => "Job Gesture: Rune Fencer",
        }
    }
    fn bit(self) -> u16 {
        1 << self as u16
    }
}
/// The other flag bits: the fount attuned on mission 1-2 (LandSandBoat's
/// `SOA` char var), Dances with Luopans refused once (`Declined`).
const CHARGED: u16 = 1 << 12;
const LUOPANS_DECLINED: u16 = 1 << 13;
/// re817: Dances with Luopans' mystical warmth (LandSandBoat's `Prog`).
const LUOPANS_WARMTH: u16 = 1 << 14;
const FLAGS: u16 = ((1 << 9) - 1) | CHARGED | LUOPANS_DECLINED | LUOPANS_WARMTH;

/// A quest's status (LandSandBoat's `xi.questStatus`).
pub const AVAILABLE: u8 = 0;
pub const ACCEPTED: u8 = 1;
pub const COMPLETED: u8 = 2;
/// Children of the Rune's `RUN_COTR` states.
pub const COTR_TRIGGERED: u8 = 1;
pub const COTR_ENHANCEMENT: u8 = 2;
pub const COTR_REWARD_PENDING: u8 = 3;

/// One Waypoint of Adoulin or its frontier.
#[derive(Clone, Debug, PartialEq)]
pub struct Waypoint {
    /// Owned entity id.
    pub id: u32,
    pub zone: u16,
    /// Where the site stands (engine frame).
    pub at: Vec3,
    /// LandSandBoat's waypoint index (1-9 Western Adoulin, 21-29 Eastern,
    /// 31-34 Yahse, 41-44 Ceizak).
    pub index: u8,
    /// Its group: 1 and 2 the cities, 3-9 the frontier.
    pub group: u8,
    /// Its owned menu event.
    pub event: u16,
    /// Its unlock slot (bit of SOA1's Waypoint field).
    pub unlock: u8,
    /// Where a warp to it arrives.
    pub arrival: Point,
    pub label: &'static str,
}
impl Waypoint {
    pub fn city(&self) -> bool {
        matches!(self.group, 1 | 2)
    }
    /// A warp's kinetic units from `self` to `to` (LandSandBoat's table):
    /// a city destination 1 within the cities or the same area, else 15; a
    /// frontier destination 2 within its area, else 50. `None` when the
    /// route is not offered (the frontier is reached only from a city).
    pub fn cost_to(&self, to: &Waypoint) -> Option<u16> {
        if !to.city() && !self.city() {
            return None;
        }
        let same = self.zone == to.zone || (self.city() && to.city());
        Some(match (to.city(), same) {
            (true, true) => 1,
            (true, false) => 15,
            (false, true) => 2,
            (false, false) => 50,
        })
    }
}

/// What a marker of this module is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fount,
    Locus,
    Wildflower,
    /// Lower Jeuno's Waypoint (mission 1-3's device only).
    JeunoWaypoint,
}
/// An undrawn talk target of this module.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub kind: Kind,
    pub id: u32,
    pub zone: u16,
    pub at: Vec3,
    pub name: &'static str,
}

struct Tables {
    waypoints: Vec<Waypoint>,
    markers: Vec<Marker>,
    onward: Point,
}

fn entity(zone: u16, index: &str) -> Result<u32, String> {
    let index = u32::from_str_radix(index, 16).map_err(|_| format!("soa index {index}"))?;
    if index == 0 || index > 0xfff {
        return Err(format!("soa index {index}"));
    }
    Ok(0x0100_0000 | u32::from(zone) << 12 | index)
}

fn float(s: &str) -> Result<f32, String> {
    s.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or(format!("soa number {s:?}"))
}

fn build() -> Result<Tables, String> {
    let mut waypoints = Vec::new();
    let mut markers = Vec::new();
    let mut sites = std::collections::HashMap::new();
    let mut onward = None;
    for line in SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let zone: u16 = f
            .get(1)
            .and_then(|z| z.parse().ok())
            .ok_or(format!("soa row {line:?}"))?;
        let spot = |i: usize| -> Result<Vec3, String> {
            Ok(Vec3::new(float(f[i])?, -float(f[i + 1])?, float(f[i + 2])?))
        };
        match (f[0], f.len()) {
            ("site", 8) => {
                sites.insert((zone, f[2]), spot(3)?);
            }
            ("waypoint", 12) => {
                let n = |i: usize| -> Result<u32, String> {
                    f[i].parse().map_err(|_| format!("soa waypoint {line:?}"))
                };
                let at = *sites
                    .get(&(zone, f[2]))
                    .ok_or(format!("soa waypoint without its site: {line:?}"))?;
                waypoints.push(Waypoint {
                    id: entity(zone, f[2])?,
                    zone,
                    at,
                    index: n(3)?.try_into().map_err(|_| "soa waypoint index")?,
                    group: n(4)?.try_into().map_err(|_| "soa waypoint group")?,
                    event: n(5)?.try_into().map_err(|_| "soa waypoint event")?,
                    unlock: n(6)?.try_into().map_err(|_| "soa waypoint unlock")?,
                    arrival: server_point(
                        zone,
                        float(f[7])?,
                        float(f[8])?,
                        float(f[9])?,
                        n(10)?.try_into().map_err(|_| "soa waypoint rot")?,
                    ),
                    label: f[11],
                });
            }
            (kind @ ("fount" | "locus" | "wildflower" | "jeuno"), 8) => markers.push(Marker {
                kind: match kind {
                    "fount" => Kind::Fount,
                    "locus" => Kind::Locus,
                    "wildflower" => Kind::Wildflower,
                    _ => Kind::JeunoWaypoint,
                },
                id: entity(zone, f[2])?,
                zone,
                at: spot(3)?,
                name: f[7],
            }),
            ("onward", 8) => {
                onward = Some(server_point(
                    zone,
                    float(f[3])?,
                    float(f[4])?,
                    float(f[5])?,
                    f[6].parse().map_err(|_| "soa onward rot")?,
                ));
            }
            _ => return Err(format!("soa row {line:?}")),
        }
    }
    for (i, w) in waypoints.iter().enumerate() {
        if waypoints[..i]
            .iter()
            .any(|v| v.id == w.id || v.unlock == w.unlock || v.index == w.index)
            || w.unlock >= 64
            || !AREAS.contains(&w.zone)
        {
            return Err(format!(
                "soa waypoint {} repeats or is out of range",
                w.label
            ));
        }
    }
    for (i, m) in markers.iter().enumerate() {
        if markers[..i].iter().any(|n| n.id == m.id) || waypoints.iter().any(|w| w.id == m.id) {
            return Err(format!("soa marker {:08x} repeats", m.id));
        }
    }
    Ok(Tables {
        waypoints,
        markers,
        onward: onward.ok_or("soa: Onward to Adoulin's arrival")?,
    })
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("re816 Seekers of Adoulin tables"))
}

pub fn waypoints() -> &'static [Waypoint] {
    &tables().waypoints
}
pub fn waypoint(unlock: u8) -> Option<&'static Waypoint> {
    waypoints().iter().find(|w| w.unlock == unlock)
}
pub fn markers() -> &'static [Marker] {
    &tables().markers
}
pub fn marker(zone: u16, id: u32) -> Option<&'static Marker> {
    markers().iter().find(|m| m.zone == zone && m.id == id)
}
/// Where Onward to Adoulin's Waypoint carries the character (Ceizak
/// Battlegrounds, LandSandBoat's `setPos`).
pub fn onward_arrival() -> Point {
    tables().onward
}
/// The nation whose character an Ergon Locus of `zone` answers
/// (LandSandBoat's `homelandSoilNation`).
pub fn locus_nation(zone: u16) -> Option<crate::warp_network::Nation> {
    use crate::warp_network::Nation;
    Some(match zone {
        LA_THEINE_PLATEAU => Nation::SanDoria,
        KONSCHTAT_HIGHLANDS => Nation::Bastok,
        TAHRONGI_CANYON => Nation::Windurst,
        _ => return None,
    })
}

/// The walking-access passages a catalog with Adoulin holds besides its
/// zone lines (`world_host::connections`' reach check): Onward to
/// Adoulin's Waypoint (Lower Jeuno to Ceizak Battlegrounds) and a Home
/// Point back (Western Adoulin's to Lower Jeuno's).
pub fn passages() -> [(u16, u16); 2] {
    [
        (LOWER_JEUNO, CEIZAK_BATTLEGROUNDS),
        (WESTERN_ADOULIN, LOWER_JEUNO),
    ]
}

/// The owned scenes of this module the certification candidates hold.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let carried = crate::warp_network::carried;
    let mut out = Vec::new();
    if !AREAS.iter().all(|z| carried(*z)) || !carried(LOWER_JEUNO) {
        return out;
    }
    out.push((LOWER_JEUNO, DARCIA_OFFER, OFFER_PARAMS));
    out.push((LOWER_JEUNO, DARCIA_PERMIT, [0; 8]));
    out.push((LOWER_JEUNO, JEUNO_WAYPOINT_EVENT, [0; 8]));
    out.push((CEIZAK_BATTLEGROUNDS, CEIZAK_ARRIVAL, [0; 8]));
    out.push((WESTERN_ADOULIN, ADOULIN_ARRIVAL, [0; 8]));
    out.push((WESTERN_ADOULIN, BRENTON_REGISTRATION, [0; 8]));
    for e in [
        LUOPANS_OFFER,
        LUOPANS_REMINDER,
        LUOPANS_TRADE,
        LUOPANS_LUOPAN,
        LUOPANS_DONE,
    ] {
        out.push((WESTERN_ADOULIN, e, [0; 8]));
    }
    for e in [RUNE_OFFER, RUNE_REMINDER, RUNE_ENHANCEMENT, RUNE_DONE] {
        out.push((EASTERN_ADOULIN, e, [0; 8]));
    }
    // re835: missions 1-6 to 2-1-2, Flavors of Our Lives, the fame check.
    for e in [
        BRENTON_FRONTIER,
        LEVIL_ARCIELA,
        LEVIL_ARCIELA_AGAIN,
        MASAD_BUDDING,
        LEVIL_LIGHT,
        LEVIL_BUDDING,
        LEVIL_HEIRLOOM,
        FLAVORS_OFFER,
        FLAVORS_OFFER_AGAIN,
        FLAVORS_REMINDER,
        FLAVORS_MASAD,
        FLAVORS_DEWALT,
        FLAVORS_MASAD_WAIT,
        FLAVORS_DEWALT_AGAIN,
    ] {
        out.push((WESTERN_ADOULIN, e, [0; 8]));
    }
    for e in [PLOH_DINNER, PLOH_NOT_YET, HEIRLOOM_EVENT] {
        out.push((EASTERN_ADOULIN, e, [0; 8]));
    }
    out.push((EASTERN_ADOULIN, FAME_CHECK, [0, 1, 0, 0, 0, 0, 0, 0]));
    // re839: missions 2-2 to 2-2-2 and Flavors of Our Lives' Rala Waterways
    // step, where the build carries those areas.
    if [RALA_WATERWAYS, YORCIA_WEALD, CIRDAS_CAVERNS]
        .iter()
        .all(|z| carried(*z))
    {
        out.push((CIRDAS_CAVERNS, CIRDAS_LOCUS_EVENT, [0; 8]));
        out.push((YORCIA_WEALD, YORCIA_ARRIVAL, [0; 8]));
        out.push((
            YORCIA_WEALD,
            PELLUCID_EVENT,
            [i32::from(YORCIA_WEALD), 0, 0, 0, 0, 0, 0, 0],
        ));
        out.push((RALA_WATERWAYS, CHALVAVA_EVENT, [0; 8]));
        out.push((RALA_WATERWAYS, CHALVAVA_AGAIN, [0; 8]));
        out.push((WESTERN_ADOULIN, FLAVORS_DONE, [0; 8]));
        // re842: 2-3 to 2-5-1.
        out.push((EASTERN_ADOULIN, TWIN_TREES_EVENT, [0; 8]));
        out.push((RALA_WATERWAYS, RALA_ARRIVAL, [0; 8]));
        out.push((RALA_WATERWAYS, YEGGHA_EVENT, [0; 8]));
        for e in [LEVIL_RUMORS, LEVIL_FRICTION, LEVIL_LIBRARY] {
            out.push((WESTERN_ADOULIN, e, [0; 8]));
        }
        // re847: 2-5-1 in The Celennia Memorial Library, and 2-5-2's Levil.
        if carried(CELENNIA_MEMORIAL_LIBRARY) {
            out.push((
                CELENNIA_MEMORIAL_LIBRARY,
                YEFAFA_EVENT,
                [i32::from(CELENNIA_MEMORIAL_LIBRARY), 0, 0, 0, 0, 0, 0, 0],
            ));
            out.push((
                CELENNIA_MEMORIAL_LIBRARY,
                HISTORY_EVENT,
                [1, 0, 0, 0, 0, 0, 0, 0],
            ));
        }
        for e in [LEVIL_LIBRARY_DONE, LEVIL_TOIL] {
            out.push((WESTERN_ADOULIN, e, [0; 8]));
        }
        // re855: 2-5-2 to 2-7.
        for e in [TOIL_ARRIVAL, SLUICE_PASSWORD, SLUICE_PREDATORS] {
            out.push((RALA_WATERWAYS, e, [0; 8]));
        }
        let rala = [i32::from(RALA_WATERWAYS), 0, 0, 0, 0, 0, 0, 0];
        for e in [CHALVAVA_CALAMITY, CHALVAVA_CALAMITY_AGAIN, CHALVAVA_PROMISE] {
            out.push((RALA_WATERWAYS, e, rala));
        }
        out.push((
            EASTERN_ADOULIN,
            PLOH_YGNAS,
            [i32::from(EASTERN_ADOULIN), 0, 0, 0, 0, 0, 0, 0],
        ));
        out.push((EASTERN_ADOULIN, PLOH_PROMISE, PLOH_PROMISE_PARAMS));
        // re861: 2-7-1 to 3-1-1.
        out.push((RALA_WATERWAYS, SLUICE_CRANKED, SLUICE_CRANKED_PARAMS));
        out.push((RALA_WATERWAYS, SLUICE_ENTER, [0; 8]));
        out.push((RALA_WATERWAYS, SLUICE_RETURN, [0; 8]));
        out.push((EASTERN_ADOULIN, LEAFKIN_EVENT, [0; 8]));
        out.push((EASTERN_ADOULIN, MERCILESS_EVENT, [0; 8]));
        out.push((WESTERN_ADOULIN, LEVIL_YGGDRASIL, [268, 0, 0, 0, 0, 0, 0, 0]));
        out.push((WESTERN_ADOULIN, EXORCIST_EVENT, EXORCIST_PARAMS));
        out.push((WESTERN_ADOULIN, LEVIL_EXORCIST, [0; 8]));
        // re871: 2-7-1's instance menu and its completion, 3-1-2 to 3-3-5.
        out.push((RALA_WATERWAYS, SLUICE_INSTANCE, SLUICE_INSTANCE_PARAMS));
        if carried(RALA_WATERWAYS_U) {
            out.push((RALA_WATERWAYS_U, SLUICE_COMPLETE, [0; 8]));
        }
        out.extend(chapter_three::scenes());
        // re907: 3-4-0 to 3-5-3.
        out.extend(chapter_three_late::scenes());
        // 3-6-4 to 4-2-4.
        out.extend(chapter_four::scenes());
    }
    out
}

/// re839: whether `id` of `zone` is one of the later actors (Chalvava,
/// Yorcia Weald's Ergon Locus ??? and Pellucid Afflusion, Yahse's
/// Harvesting Point): undrawn talk targets.
pub fn later_actor(zone: u16, id: u32) -> bool {
    matches!(
        (zone, id),
        (RALA_WATERWAYS, CHALVAVA)
            | (YORCIA_WEALD, YORCIA_LOCUS_QM)
            | (YORCIA_WEALD, PELLUCID_AFFLUSION)
            | (YAHSE_HUNTING_GROUNDS, HARVESTING_POINT)
            | (CELENNIA_MEMORIAL_LIBRARY, HISTORY)
            | (RALA_WATERWAYS, SLUICE_GATE)
            | (RALA_WATERWAYS, STORAGE_CONTAINER)
            | (RALA_WATERWAYS, ANTIQUATED_SLUICE_GATE)
    ) || chapter_three::ACTORS
        .iter()
        // re907: and 3-5-0's.
        .chain(chapter_three_late::ACTORS.iter())
        // And 4-1-1's to 4-2-4's.
        .chain(chapter_four::ACTORS.iter())
        .any(|a| {
            // re871: chapter 3's, unless placed as a drawn resident.
            (a.0, a.1) == (zone, id) && !crate::lsb_npcs::area_npcs(zone).any(|r| r.id == id)
        })
}

/// A completed step's log line (session feedback).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Mission(u8),
    KeyItem(Key),
    Bayld(u32),
    QuestAccepted(&'static str),
    QuestCompleted(&'static str),
    Attuned(u8),
    JobUnlocked(crate::jobs::Job),
    NoRoom(crate::inventory::Item),
    Expended(u16),
    /// re817: a crystal trade charged the stock (its new total).
    Charged(u16),
    /// re835: a line of its own (a mission key item handed over).
    Note(&'static str),
    /// re839: a Coalition Assignment (`crate::coalition`, its id) undertaken,
    /// its count in the field, its objective met, reported, cancelled.
    Undertook(u8),
    Counted(u8, u8),
    Objective(u8),
    Reported(u8),
    Cancelled(u8),
    /// re839: Adoulin fame from a coalition (its index, added, total).
    Fame(u8, u16, u16),
    /// re839: an imprimatur awarded (the stock after it).
    Imprimatur(u8),
}
impl Event {
    pub fn line(self) -> String {
        match self {
            Self::Note(line) => line.into(),
            Self::Mission(id) => format!(
                "Seekers of Adoulin: {} complete.",
                mission_name(id).unwrap_or("Seekers of Adoulin")
            ),
            Self::KeyItem(k) => format!("Obtained key item: {}.", k.name()),
            Self::Bayld(n) => format!("You obtained {n} bayld!"),
            Self::QuestAccepted(q) => format!("Quest accepted: {q}."),
            Self::QuestCompleted(q) => format!("Quest complete: {q}."),
            Self::Attuned(unlock) => format!(
                "{} {}!",
                text::WAYPOINT_ATTUNED,
                waypoint(unlock).map_or("", |w| w.label)
            ),
            Self::JobUnlocked(job) => format!("You can now become a {}!", job.label()),
            Self::NoRoom(item) => format!("No room for the {}. Free a bag slot.", item.label()),
            // LandSandBoat's quotes (`EXPENDED_KINETIC_UNITS` and
            // `ARTIFACT_HAS_BEEN_CHARGED`, Western Adoulin's `IDs.lua`
            // comments, GPL-3.0-or-later, see NOTICE).
            Self::Expended(n) => format!(
                "You have expended {n} kinetic unit{} and will be transported to another locale.",
                if n == 1 { "" } else { "s" }
            ),
            Self::Charged(total) => format!("Your current stock of kinetic units totals {total}."),
            // re839: engine text, but the fame line (the owned 7401's).
            Self::Undertook(id) => format!(
                "Coalition assignment undertaken: {}",
                crate::coalition::assignment(id).map_or_else(String::new, |a| a.label())
            ),
            Self::Counted(id, n) => {
                let a = crate::coalition::assignment(id);
                crate::coalition::text::PROGRESS
                    .replace("{a}", &a.map_or_else(String::new, |a| a.label()))
                    .replace("{n}", &n.to_string())
                    .replace(
                        "{m}",
                        &a.map_or(0, crate::coalition::Desk::wanted).to_string(),
                    )
            }
            Self::Objective(id) => format!(
                "Assignment objective complete. Report to the {}'s Task Delegator.",
                crate::coalition::assignment(id).map_or("", |a| a.coalition.name())
            ),
            Self::Reported(id) => format!(
                "Coalition assignment complete: {}",
                crate::coalition::assignment(id).map_or_else(String::new, |a| a.label())
            ),
            Self::Cancelled(id) => format!(
                "Coalition assignment cancelled: {}",
                crate::coalition::assignment(id).map_or_else(String::new, |a| a.label())
            ),
            Self::Fame(c, added, total) => format!(
                "{}: Personal fame acquired: {added} pts. Total personal fame: {total} pts.",
                crate::coalition::Coalition::ALL
                    .get(usize::from(c))
                    .map_or("", |c| c.name())
            ),
            Self::Imprimatur(stock) => {
                format!("You receive an imprimatur. You now hold {stock}.")
            }
        }
    }
}

/// Children of the Rune's reward: LandSandBoat's item_equipment and
/// item_weapon rows (level 1, Rune Fencer, great sword, DMG 15, delay 444;
/// its HP+5 has no engine consumer here).
pub const SOWILO_CLAYMORE: crate::equipment::Weapon = crate::equipment::Weapon {
    item: crate::inventory::Item::SowiloClaymore,
    level: 1,
    jobs: 1 << crate::jobs::Job::RuneFencer as u32,
    damage: 15,
    client_delay: 444,
};

pub const LUOPANS: &str = "Dances with Luopans";
pub const RUNE: &str = "Children of the Rune";

/// SOA1: the character's Seekers of Adoulin progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    mission: u8,
    status: u8,
    flags: u16,
    luopans: u8,
    rune: u8,
    cotr: u8,
    waypoints: u64,
    kinetic: u16,
    bayld: u32,
    /// re835 (kept beside the save, [`Record::extension`]): Flavors of Our
    /// Lives' status, `Prog` and `Timer` day; Budding Prospects' `Timer`
    /// day (0: unset); the extension flags; the imprimaturs spent on
    /// coalition assignments and the Adoulin fame (LandSandBoat's ten-times
    /// scale), which nothing in the engine raises yet.
    flavors: u8,
    flavors_prog: u8,
    flavors_day: u16,
    budding_day: u16,
    xflags: u8,
    imprimaturs: u16,
    fame: u16,
    /// re839: the Coalition Assignment desk (`crate::coalition`, ENGINE-
    /// AUTHORED), kept in its own `.coalition` sidecar: never in SOA1 or
    /// the re835 extension.
    coalition: crate::coalition::Desk,
    /// re839: kept in `.coalition` too (as is a mission past An Aimless
    /// Journey): the flags below.
    xflags2: u8,
    /// re842: the current mission's `Timer` day (LandSandBoat's mission
    /// var: 2-3 after 2-2-2, 2-5-0 after 2-4-1; 0 unset), kept in the
    /// `.coalition` story bytes. re861: and 2-7-3's (after 2-7-2), kept in
    /// the later-story entry's deeper bytes.
    mday: u16,
    /// re861: 2-7-1's Waterway Facility Crank ([`CRANK_HELD`]), kept in the
    /// later-story entry's deeper bytes.
    xflags3: u8,
    /// re871: chapter 3's flags (`chapter_three`: 3-1-2's key items and
    /// Ploh Trishbahk's word, 3-3-3's door), kept in `.extras`' further
    /// story entry ([`Record::further_story`]).
    xflags4: u8,
}

/// re839: Yorcia's Tear (2-2-2), the Blightberry, Flavors of Our Lives at
/// `Prog` 3 (Chalvava's).
const TEAR: u8 = 1;
const BLIGHTBERRY: u8 = 2;
const FLAVORS_THREE: u8 = 4;

/// re835: the extension flags: the Dinner Invitation (mission 1-7) and
/// Flavors of Our Lives refused once (LandSandBoat's local variable).
const DINNER: u8 = 1;
const FLAVORS_REFUSED: u8 = 2;
const XFLAGS: u8 = DINNER | FLAVORS_REFUSED;
const GOT_DINNER: &str = "Obtained key item: Dinner Invitation.";
const DINNER_HANDED: &str = "You hand over the Dinner Invitation.";

pub const RECORD_SIZE: usize = 32;
const MAGIC: &[u8; 4] = b"SOA1";

/// What an owned event step does besides playing (for the authority).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub event: u16,
    pub params: [i32; 8],
    /// Onward to Adoulin: the warp to Ceizak Battlegrounds follows.
    pub onward: bool,
    /// Children of the Rune: the reward is due now (the Sowilo Claymore,
    /// the job and its gesture), if the bag has room.
    pub rune_reward: bool,
    /// re817: Dances with Luopans' trade takes one Petrified Log.
    pub take_log: bool,
    /// re817: Dances with Luopans' reward is due now (the Plate of
    /// Indi-Poison, the Matre Bell, the job and its gesture), if the bag
    /// has room.
    pub luopans_reward: bool,
    /// re835: an offer whose answer is read back (`crate::event_answer`):
    /// the record another answer than [`ACCEPTS`] leaves.
    pub otherwise: Option<Record>,
    /// re842: experience points the step awards (Flavors of Our Lives).
    pub exp: u32,
    /// re871: the line of those points (`None`: Flavors of Our Lives').
    pub exp_line: Option<&'static str>,
    /// re861: the step opens 2-7-1's sluice battle.
    pub sluice_battle: bool,
    /// re871: the answer that keeps the step's outcome when it is not
    /// [`ACCEPTS`] (The Princess's Dilemma's 2).
    pub keeps: Option<i32>,
    /// re871: 2-7-1's instance menu (5511): the record before it (the crank
    /// held), which another answer than [`SLUICE_ENTERED`] restores; the
    /// kept answer carries the character into Rala Waterways [U].
    pub sluice_entry: Option<Record>,
    /// re907: Masad's dice game (134): its answer is read back and settles
    /// 3-4-0/3-4-1 ([`Record::settle_boom_or_bust`]); the talk changed
    /// nothing.
    pub boom_or_bust: bool,
    /// re911: LandSandBoat's `setPos` after the event: the gate passage
    /// (`crate::gate_passages` index) the host carries the character
    /// through once the event ends.
    pub carry: Option<u8>,
    /// re911: with [`Step::carry`], the record before the step, which an
    /// answer other than [`Step::keeps`] restores (the passage withdrawn).
    pub carry_unless: Option<Record>,
    /// The scene point of `level99-areas.tsv` the step's end carries the
    /// character to (4-3).
    pub scene: Option<&'static str>,
    /// 4-1-2: the items the step takes (the trade, as Dances with Luopans'
    /// log).
    pub take: Option<(crate::inventory::Item, u16)>,
}
impl Step {
    fn play(event: u16) -> Self {
        Self {
            event,
            ..Self::default()
        }
    }
}

impl Record {
    /// Whether the SOA1 record must be saved: its own fields (re835: as
    /// recorded, the extension aside) differ from a fresh character's.
    pub fn used(self) -> bool {
        self.recorded() != Self::default()
    }
    /// re835: the record as SOA1 holds it: a mission past Life on the
    /// Frontier recorded as that one at status 0, the extension's fields
    /// left out.
    fn recorded(self) -> Self {
        let later = !MISSIONS[..RECORDED].contains(&self.mission);
        Self {
            mission: if later {
                LIFE_ON_THE_FRONTIER
            } else {
                self.mission
            },
            status: if later { 0 } else { self.status },
            flavors: 0,
            flavors_prog: 0,
            flavors_day: 0,
            budding_day: 0,
            xflags: 0,
            imprimaturs: 0,
            fame: 0,
            coalition: Default::default(),
            xflags2: 0,
            mday: 0,
            xflags3: 0,
            xflags4: 0,
            ..self
        }
    }
    /// re839: the record as the re835 extension holds it (v118's reader):
    /// a mission past An Aimless Journey as that one at status 0, Flavors
    /// of Our Lives at `Prog` 2 at most, the `.coalition` fields left out.
    fn extended(self) -> Self {
        let past = self.mission > EXTENDED;
        Self {
            mission: if past { EXTENDED } else { self.mission },
            status: if past { 0 } else { self.status },
            flavors_prog: self.flavors_prog.min(2),
            coalition: Default::default(),
            xflags2: 0,
            mday: 0,
            xflags3: 0,
            xflags4: 0,
            ..self
        }
    }
    /// re842: the mission `Timer` day kept in `.coalition` (0: none).
    /// re861: only at the missions v118-v123 keep one there (2-7-3's rides
    /// in the later-story entry's deeper bytes).
    pub fn mission_day(self) -> u16 {
        if matches!(self.mission, THE_TWIN_WORLD_TREES | FRICTION_AND_FISSURES) {
            self.mday
        } else {
            0
        }
    }
    /// re842: the record with its `.coalition` mission day applied (only
    /// onto a record without one, at a mission that keeps one, and only
    /// when valid).
    pub fn with_mission_day(self, day: u16) -> Self {
        if day == 0 || self.mday != 0 {
            return self;
        }
        let r = Self { mday: day, ..self };
        if r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// re842: whether the mission `Timer` is reached on day `today`
    /// (LandSandBoat's `Timer <= VanadielUniqueDay()`; unset passes).
    fn mission_day_reached(self, today: u32) -> bool {
        self.mday == 0 || ((today & 0xffff) as u16).wrapping_sub(self.mday) < 0x8000
    }
    fn set_mission_day(&mut self, today: u32) {
        self.mday = ((today.wrapping_add(1)) & 0xffff).max(1) as u16;
    }
    /// re842: Eastern Adoulin's trigger area 2 (2-3, The Twin World Trees)
    /// once its `Timer` is reached: 1503 completes it.
    pub fn twin_trees_area(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != THE_TWIN_WORLD_TREES || !self.mission_day_reached(today) {
            return None;
        }
        self.mday = 0;
        self.complete(HONOR_AND_AUDACITY, log);
        Some(Step::play(TWIN_TREES_EVENT))
    }
    /// re842: Yeggha Dolashi in Rala Waterways (2-4-1): 0 completes it and
    /// sets 2-5-0's `Timer` (the next day).
    pub fn yeggha(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != THE_WATERGARDEN_COLISEUM {
            return None;
        }
        self.complete(FRICTION_AND_FISSURES, log);
        self.set_mission_day(today);
        Some(Step::play(YEGGHA_EVENT))
    }
    /// re842: Levil past 2-2-2: 127 (2-3 to 2-4-1's reminder), 123 (2-5-0
    /// once its `Timer` is reached, complete; else 127), 124 (2-5-1, whose
    /// Celennia Memorial Library is not served).
    fn levil_later(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            THE_TWIN_WORLD_TREES | HONOR_AND_AUDACITY | THE_WATERGARDEN_COLISEUM => {
                Some(Step::play(LEVIL_RUMORS))
            }
            FRICTION_AND_FISSURES if self.mission_day_reached(today) => {
                self.mday = 0;
                self.complete(THE_CELENNIA_MEMORIAL_LIBRARY, log);
                Some(Step::play(LEVIL_FRICTION))
            }
            FRICTION_AND_FISSURES => Some(Step::play(LEVIL_RUMORS)),
            // re847: 125 once History has shown the password (status 1).
            THE_CELENNIA_MEMORIAL_LIBRARY if self.status == 1 => {
                self.status = 0;
                self.complete(FOR_WHOM_DO_WE_TOIL, log);
                Some(Step::play(LEVIL_LIBRARY_DONE))
            }
            THE_CELENNIA_MEMORIAL_LIBRARY => Some(Step::play(LEVIL_LIBRARY)),
            // re855: and 2-6's and 2-7's (LandSandBoat's `mission:event(126)`).
            FOR_WHOM_DO_WE_TOIL | AIMING_FOR_YGNAS | PREDATORS_AND_PREY => {
                Some(Step::play(LEVIL_TOIL))
            }
            // re861: 2-7-3 past its imprimatur gate and `Timer`: 129
            // (268, declined before); option 1 (read back) completes it,
            // another answer leaves status 1. Else 126 (238).
            YGGDRASIL
                if self.imprimatur_gate(YGGDRASIL_GATE) && self.mission_day_reached(today) =>
            {
                let declined = self.status;
                let otherwise = Self { status: 1, ..*self };
                self.mday = 0;
                self.complete(RETURN_OF_THE_EXORCIST, log);
                Some(Step {
                    params: [268, i32::from(declined), 0, 0, 0, 0, 0, 0],
                    otherwise: Some(otherwise),
                    ..Step::play(LEVIL_YGGDRASIL)
                })
            }
            YGGDRASIL => Some(Step {
                params: [238, 0, 0, 0, 0, 0, 0, 0],
                ..Step::play(LEVIL_YGGDRASIL_WAIT)
            }),
            // re861: 3-1-0 and 3-1-1's (LandSandBoat's `mission:event(138)`).
            RETURN_OF_THE_EXORCIST | THE_MERCILESS_ONE => Some(Step::play(LEVIL_EXORCIST)),
            // re871: 3-1-2 to 3-3-5.
            _ => self.levil_chapter_three(today, log),
        }
    }
    /// re861: whether the Waterway Facility Crank is held (2-7-1).
    pub fn crank(self) -> bool {
        self.xflags3 & CRANK_HELD != 0
    }
    /// re861: the Storage Container of Rala Waterways: on 2-7-1 without
    /// the crank (at status 0, LandSandBoat's; ENGINE: or at status 2
    /// after a lost battle spent it) it hands the crank over. `None`: its
    /// own page.
    pub fn storage_container(&mut self, log: &mut Vec<Event>) -> Option<&'static str> {
        if self.mission != BEHIND_THE_SLUICES || self.crank() || !matches!(self.status, 0 | 2) {
            return None;
        }
        self.xflags3 |= CRANK_HELD;
        log.push(Event::Note(GOT_CRANK));
        Some(GOT_CRANK)
    }
    /// re861: Sluice Gate #6's page on 2-7-1 without the crank (Rala's
    /// owned 8090, LandSandBoat's `PERHAPS_THE_WISEST`).
    pub fn sluice_page(self) -> Option<&'static str> {
        (self.mission == BEHIND_THE_SLUICES && !self.crank() && self.status < 2)
            .then_some(text::PERHAPS_THE_WISEST)
    }
    /// re861: the Antiquated Sluice Gate on 2-7-1 at status 2 with the
    /// crank. re871: its instance menu 5511 (LandSandBoat's
    /// `xi.instance.onTrigger`), the crank spent as the menu is entered
    /// (`afterInstanceRegister`'s `KEYITEM_LOST`, the line waiting for the
    /// answer) and the character carried into Rala Waterways [U]
    /// ([`Step::sluice_entry`]: another answer restores the crank and the
    /// stay).
    pub fn antiquated_gate(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != BEHIND_THE_SLUICES || self.status != 2 || !self.crank() {
            return None;
        }
        let before = *self;
        self.xflags3 &= !CRANK_HELD;
        log.push(Event::Note(LOST_CRANK));
        Some(Step {
            params: SLUICE_INSTANCE_PARAMS,
            sluice_entry: Some(before),
            ..Step::play(SLUICE_INSTANCE)
        })
    }
    /// re861: the sluice battle won (2-7-1 at status 2): status 3 (the
    /// arrival after LandSandBoat's `setPos` plays 353).
    pub fn sluice_battle_won(&mut self) -> bool {
        if self.mission != BEHIND_THE_SLUICES || self.status != 2 {
            return false;
        }
        self.status = 3;
        true
    }
    /// re861: whether the sluice battle is wanted (2-7-1 at status 2, the
    /// crank spent).
    pub fn sluice_battle_wanted(self) -> bool {
        self.mission == BEHIND_THE_SLUICES && self.status == 2 && !self.crank()
    }
    /// re861: Western Adoulin's trigger area 1 (3-1-0): 130 completes it.
    pub fn airship_area(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        (self.mission == RETURN_OF_THE_EXORCIST).then(|| {
            self.complete(THE_MERCILESS_ONE, log);
            Step {
                params: EXORCIST_PARAMS,
                ..Step::play(EXORCIST_EVENT)
            }
        })
    }
    /// re855: Sluice Gate #6 of Rala Waterways: 2-5-2 at status 1 plays
    /// 343, the password prompt, and completes it with the Note Detailing
    /// Seditious Plans (LandSandBoat's option 0: the password HGSI entered
    /// both times; the engine plays no text entry, so the password History
    /// showed is taken as entered); 2-7 plays 352 and completes it. `None`:
    /// the gate's own page.
    pub fn sluice_gate(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        let order = |m| MISSIONS.iter().position(|x| *x == m);
        match (self.mission, self.status) {
            (FOR_WHOM_DO_WE_TOIL, 1) => {
                self.complete(AIMING_FOR_YGNAS, log);
                log.push(Event::Note(SEDITIOUS_PLANS));
                Some(Step::play(SLUICE_PASSWORD))
            }
            (PREDATORS_AND_PREY, _) => {
                self.complete(BEHIND_THE_SLUICES, log);
                Some(Step::play(SLUICE_PREDATORS))
            }
            // re861: 2-7-1 with the crank: 359 (status 1); then 361, whose
            // answer 1 (read back) makes status 2 (another leaves it).
            (BEHIND_THE_SLUICES, 0) if self.crank() => {
                self.status = 1;
                Some(Step {
                    params: SLUICE_CRANKED_PARAMS,
                    ..Step::play(SLUICE_CRANKED)
                })
            }
            (BEHIND_THE_SLUICES, 1 | 2) if self.crank() => {
                let otherwise = *self;
                self.status = 2;
                Some(Step {
                    otherwise: Some(otherwise),
                    ..Step::play(SLUICE_ENTER)
                })
            }
            // re861: past 2-7-1, 361 (LandSandBoat's `replaceDefault`).
            _ if order(self.mission) > order(BEHIND_THE_SLUICES) => Some(Step::play(SLUICE_ENTER)),
            _ => None,
        }
    }
    /// re855: the mission key items held past what SOA1 holds (from the
    /// mission: LandSandBoat never takes them back in the served steps).
    pub fn mission_key_items(self) -> Vec<&'static str> {
        let order = |m| MISSIONS.iter().position(|x| *x == m);
        let mut out = Vec::new();
        if order(self.mission) > order(FOR_WHOM_DO_WE_TOIL) {
            out.push("Note Detailing Seditious Plans");
        }
        if order(self.mission) > order(CALAMITY_IN_THE_KITCHEN) {
            out.push("Box of Adoulinian Tomatoes");
        }
        // re861: 2-7-1's crank while held.
        if self.crank() {
            out.push(CRANK);
        }
        // re871: 3-1-2's and 3-1-3's.
        out.extend(self.chapter_three_key_items());
        // re907: 3-5-0's and 3-5-3's.
        out.extend(self.late_key_items());
        // 3-6-4's and 4-2-4's.
        out.extend(self.four_key_items());
        out
    }
    /// re847: Yefafa in The Celennia Memorial Library on 2-5-1 (1, its
    /// parameter the zone).
    pub fn yefafa(self) -> Option<Step> {
        (self.mission == THE_CELENNIA_MEMORIAL_LIBRARY).then(|| Step {
            params: [i32::from(CELENNIA_MEMORIAL_LIBRARY), 0, 0, 0, 0, 0, 0, 0],
            ..Step::play(YEFAFA_EVENT)
        })
    }
    /// re847: the History shelf on 2-5-1: 1003 (parameter 1); the password
    /// shown (LandSandBoat's update with option 1: status 1; the engine
    /// applies it with the talk).
    pub fn history(&mut self) -> Option<Step> {
        if self.mission != THE_CELENNIA_MEMORIAL_LIBRARY {
            return None;
        }
        self.status = 1;
        Some(Step {
            params: [1, 0, 0, 0, 0, 0, 0, 0],
            ..Step::play(HISTORY_EVENT)
        })
    }
    /// re847: the mission and status beside the save in `.extras` when
    /// `.coalition` cannot hold them (2-5-1 past status 0, a later mission).
    /// re855: past what v120/v121 read there (a mission past 2-5-2, or
    /// 2-5-2 past status 0), 2-5-2 at status 0 (the rest in the later-story
    /// entry, [`Record::latest_story`]).
    pub fn later_story(self) -> Option<[u8; 2]> {
        if self.latest_story().is_some() {
            return Some([LAST_EXTRAS, 0]);
        }
        (self.mission > LAST_STORIED || (self.mission == LAST_STORIED && self.status > 0))
            .then_some([self.mission, self.status])
    }
    /// re855: the mission and status `.extras`' later-story entry holds
    /// (`world_host::extras`): a mission past 2-5-2, or 2-5-2 past status 0.
    pub fn latest_story(self) -> Option<[u8; 2]> {
        let order = |m| MISSIONS.iter().position(|x| *x == m);
        // re861: past what v122/v123 read there, 2-7-1 at status 0 (the
        // rest in the entry's deeper bytes, [`Record::deepest_story`]).
        if self.deepest_story().is_some() {
            return Some([LAST_LATER, 0]);
        }
        (order(self.mission) > order(LAST_EXTRAS)
            || (self.mission == LAST_EXTRAS && self.status > 0))
            .then_some([self.mission, self.status])
    }
    /// re861: the later-story entry's deeper bytes (`world_host::extras`):
    /// the mission, its status, the later flags and 2-7-3's `Timer` day,
    /// when past what v122/v123 read (a mission past 2-7-1, or 2-7-1 past
    /// status 0 or with its crank).
    pub fn deepest_story(self) -> Option<[u8; 5]> {
        // re871: past what v124/v125 read there, 3-1-2 at status 0 (the
        // rest in `.extras`' further story entry, [`Record::further_story`]).
        if self.further_story().is_some() {
            return Some([LAST_DEEPER, 0, 0, 0, 0]);
        }
        let order = |m| MISSIONS.iter().position(|x| *x == m);
        let past = order(self.mission) > order(LAST_LATER)
            || (self.mission == LAST_LATER && (self.status > 0 || self.xflags3 != 0));
        let d = if self.mission == YGGDRASIL {
            self.mday
        } else {
            0
        }
        .to_le_bytes();
        past.then_some([self.mission, self.status, self.xflags3, d[0], d[1]])
    }
    /// re861: the record with its deeper bytes applied: only onto 2-7-1 at
    /// status 0 without the crank (as the later-story entry holds a later
    /// state) and only when valid; else unchanged.
    pub fn with_deepest_story(self, b: [u8; 5]) -> Self {
        if self.mission != LAST_LATER || self.status != 0 || self.xflags3 != 0 {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            xflags3: b[2],
            mday: u16::from_le_bytes([b[3], b[4]]),
            ..self
        };
        if r.deepest_story().is_some() && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// re855: the record with its later-story entry applied: only onto
    /// 2-5-2 at status 0 (as the older `.extras` story holds a later
    /// mission) and only when valid; else unchanged.
    pub fn with_latest_story(self, b: [u8; 2]) -> Self {
        if self.mission != LAST_EXTRAS || self.status != 0 {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            ..self
        };
        if r.latest_story().is_some() && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// re847: the record with its `.extras` story applied: only onto 2-5-1
    /// at status 0 (as `.coalition` holds a later mission) and only when
    /// valid; else unchanged.
    pub fn with_later_story(self, b: [u8; 2]) -> Self {
        if self.mission != LAST_STORIED || self.status != 0 || b[0] < LAST_STORIED {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            ..self
        };
        if r.later_story().is_some() && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// re842: [`Record::levil`] on Vana'diel day `today` (the later
    /// missions' `Timer`).
    pub fn levil_on(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        self.levil(log).or_else(|| self.levil_later(today, log))
    }
    /// re835: the extension beside the save (`world_host::mission_progress`),
    /// `None` when SOA1 holds the whole progress.
    pub fn extension(self) -> Option<[u8; EXTENSION_SIZE]> {
        let rec = self.recorded();
        // re839: the desk and the later progress ride in `.coalition`.
        let this = self.extended();
        if rec == this {
            return None;
        }
        let mut b = [0; EXTENSION_SIZE];
        b[0] = this.mission;
        b[1] = this.status;
        b[2] = this.flavors;
        b[3] = this.flavors_prog;
        b[4] = this.xflags;
        b[5..7].copy_from_slice(&this.flavors_day.to_le_bytes());
        b[7..9].copy_from_slice(&this.budding_day.to_le_bytes());
        b[9..11].copy_from_slice(&this.imprimaturs.to_le_bytes());
        b[11..13].copy_from_slice(&this.fame.to_le_bytes());
        Some(b)
    }
    /// re835: the record with an extension applied, only onto the record
    /// it was taken from (the same recorded fields) and only when valid;
    /// else the record unchanged.
    pub fn with_extension(self, b: [u8; EXTENSION_SIZE]) -> Self {
        let r = Self {
            mission: b[0],
            status: b[1],
            flavors: b[2],
            flavors_prog: b[3],
            xflags: b[4],
            flavors_day: u16::from_le_bytes([b[5], b[6]]),
            budding_day: u16::from_le_bytes([b[7], b[8]]),
            imprimaturs: u16::from_le_bytes([b[9], b[10]]),
            fame: u16::from_le_bytes([b[11], b[12]]),
            ..self
        };
        let bare = Self {
            coalition: Default::default(),
            xflags2: 0,
            mday: 0,
            xflags3: 0,
            xflags4: 0,
            ..self
        };
        if b[13] != 0 || r.recorded() != bare || r.validate().is_err() {
            return self;
        }
        r
    }
    /// re835: Adoulin fame level 1-9 (LandSandBoat's `getFameLevel`).
    pub fn fame_level(self) -> u8 {
        FAME_RANKS.iter().filter(|p| self.fame >= **p).count() as u8
    }
    /// re835: imprimaturs spent on coalition assignments (none: the engine
    /// has no coalition assignments, nor does LandSandBoat).
    pub fn imprimaturs_spent(self) -> u16 {
        self.imprimaturs
    }
    /// re835: LandSandBoat's `imprimaturGate(player, n)`.
    pub fn imprimatur_gate(self, n: u16) -> bool {
        self.imprimaturs >= 100u16.saturating_sub(u16::from(self.fame_level()) * n)
    }
    /// re835: Flavors of Our Lives' status and `Prog`.
    pub fn flavors(self) -> (u8, u8) {
        (self.flavors, self.flavors_prog)
    }
    /// re835: whether the Dinner Invitation is held.
    pub fn dinner_invitation(self) -> bool {
        self.xflags & DINNER != 0
    }
    pub fn mission(self) -> u8 {
        self.mission
    }
    pub fn status(self) -> u8 {
        self.status
    }
    pub fn has(self, key: Key) -> bool {
        self.flags & key.bit() != 0
    }
    fn give(&mut self, key: Key, log: &mut Vec<Event>) {
        if !self.has(key) {
            self.flags |= key.bit();
            log.push(Event::KeyItem(key));
        }
    }
    fn take(&mut self, key: Key) {
        self.flags &= !key.bit();
    }
    pub fn charged(self) -> bool {
        self.flags & CHARGED != 0
    }
    pub fn luopans(self) -> u8 {
        self.luopans
    }
    pub fn rune(self) -> u8 {
        self.rune
    }
    pub fn cotr(self) -> u8 {
        self.cotr
    }
    pub fn bayld(self) -> u32 {
        self.bayld
    }
    /// A quest of the log pays `n` bayld (`crate::quest_log::Chain::bayld`).
    pub fn add_bayld(&mut self, n: u32) {
        self.bayld = self.bayld.saturating_add(n);
    }
    pub fn kinetic(self) -> u16 {
        self.kinetic
    }
    pub fn attuned(self, unlock: u8) -> bool {
        unlock < 64 && self.waypoints & (1 << unlock) != 0
    }
    fn complete(&mut self, next: u8, log: &mut Vec<Event>) {
        log.push(Event::Mission(self.mission));
        self.mission = next;
        self.status = 0;
    }

    /// Darcia in Lower Jeuno (missions 1-1 and 1-2).
    pub fn darcia(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            RUMORS_FROM_THE_WEST => {
                self.complete(THE_GEOMAGNETRON, log);
                self.give(Key::Geomagnetron, log);
                Some(Step {
                    params: OFFER_PARAMS,
                    ..Step::play(DARCIA_OFFER)
                })
            }
            THE_GEOMAGNETRON if self.charged() => {
                self.complete(ONWARD_TO_ADOULIN, log);
                self.flags &= !CHARGED;
                self.give(Key::Geomagnetron, log);
                self.give(Key::AdoulinianCharterPermit, log);
                Some(Step::play(DARCIA_PERMIT))
            }
            THE_GEOMAGNETRON => Some(Step {
                params: OFFER_AGAIN_PARAMS,
                ..Step::play(DARCIA_OFFER)
            }),
            _ => None,
        }
    }
    /// A Geomagnetic Fount examined: its page.
    pub fn fount(&mut self) -> &'static str {
        match self.mission {
            THE_GEOMAGNETRON if self.charged() => text::FOUNT_ALREADY,
            THE_GEOMAGNETRON => {
                self.flags |= CHARGED;
                text::FOUNT_ATTUNED
            }
            _ => text::FOUNT_FAINT,
        }
    }
    /// Lower Jeuno's Waypoint (mission 1-3): 10120, then the warp to
    /// Ceizak Battlegrounds (status 1). Again while status 1 is held (the
    /// warp was refused or lapsed): the same.
    pub fn jeuno_waypoint(&mut self) -> Option<Step> {
        (self.mission == ONWARD_TO_ADOULIN).then(|| {
            self.status = 1;
            Step {
                onward: true,
                ..Step::play(JEUNO_WAYPOINT_EVENT)
            }
        })
    }
    /// re871: [`Record::arrive`] from area `from` on Vana'diel day `today`:
    /// first chapter 3's zone-ins (The Celennia Memorial Library's 2 and 3,
    /// Ceizak Battlegrounds' 20 from Western Adoulin).
    pub fn arrive_from(
        &mut self,
        zone: u16,
        from: Option<u16>,
        today: u32,
        log: &mut Vec<Event>,
    ) -> Option<Step> {
        self.arrive_chapter_three(zone, from, today, log)
            .or_else(|| self.arrive(zone, log))
    }
    /// Arriving in `zone` (missions 1-3 and 1-4).
    pub fn arrive(&mut self, zone: u16, log: &mut Vec<Event>) -> Option<Step> {
        match (self.mission, self.status, zone) {
            (ONWARD_TO_ADOULIN, 1, CEIZAK_BATTLEGROUNDS) => {
                self.complete(HEARTWINGS_AND_THE_KINDHEARTED, log);
                Some(Step::play(CEIZAK_ARRIVAL))
            }
            // re842: Honor and Audacity (2-4-0): Rala Waterways' zone-in.
            (HONOR_AND_AUDACITY, _, RALA_WATERWAYS) => {
                self.complete(THE_WATERGARDEN_COLISEUM, log);
                Some(Step::play(RALA_ARRIVAL))
            }
            // re855: For Whom Do We Toil? (2-5-2): Rala Waterways' zone-in
            // at status 0 plays 356 (status 1).
            (FOR_WHOM_DO_WE_TOIL, 0, RALA_WATERWAYS) => {
                self.status = 1;
                Some(Step::play(TOIL_ARRIVAL))
            }
            // re861: Behind the Sluices (2-7-1) after the sluice battle
            // (status 3): Rala Waterways' zone-in 353.
            (BEHIND_THE_SLUICES, 3, RALA_WATERWAYS) => {
                self.complete(THE_LEAFKIN_MONARCH, log);
                Some(Step::play(SLUICE_RETURN))
            }
            // re839: Ortharsyne (2-2-1): Yorcia Weald's zone-in 1.
            (ORTHARSYNE, _, YORCIA_WEALD) => {
                self.complete(IN_THE_PRESENCE_OF_ROYALTY, log);
                Some(Step::play(YORCIA_ARRIVAL))
            }
            (HEARTWINGS_AND_THE_KINDHEARTED, _, WESTERN_ADOULIN) => {
                self.complete(PIONEER_REGISTRATION, log);
                Some(Step::play(ADOULIN_ARRIVAL))
            }
            _ => None,
        }
    }
    /// Brenton in Western Adoulin (mission 1-5; 1-6 waits for its
    /// imprimatur gate).
    pub fn brenton(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        // re835: 1-6 past its imprimatur gate: 4 and the Dinner Invitation.
        if self.mission == LIFE_ON_THE_FRONTIER && self.imprimatur_gate(FRONTIER_GATE) {
            self.complete(MEETING_OF_THE_MINDS, log);
            self.xflags |= DINNER;
            log.push(Event::Note(GOT_DINNER));
            return Some(Step::play(BRENTON_FRONTIER));
        }
        (self.mission == PIONEER_REGISTRATION).then(|| {
            self.complete(LIFE_ON_THE_FRONTIER, log);
            self.give(Key::PioneersBadge, log);
            self.give(Key::MapOfAdoulin, log);
            self.bayld = self.bayld.saturating_add(REGISTRATION_BAYLD);
            log.push(Event::Bayld(REGISTRATION_BAYLD));
            Step::play(BRENTON_REGISTRATION)
        })
    }
    /// Sylvie in Western Adoulin (Dances with Luopans) at main level
    /// `level`. `None`: her own talk answers.
    /// re817: `log_carried`, a Petrified Log is carried (the trade).
    pub fn sylvie(&mut self, level: u8, log_carried: bool, log: &mut Vec<Event>) -> Option<Step> {
        match self.luopans {
            AVAILABLE if level >= QUEST_LEVEL => {
                let again = self.flags & LUOPANS_DECLINED != 0;
                self.flags &= !LUOPANS_DECLINED;
                self.luopans = ACCEPTED;
                log.push(Event::QuestAccepted(LUOPANS));
                Some(Step::play(if again {
                    LUOPANS_OFFER_AGAIN
                } else {
                    LUOPANS_OFFER
                }))
            }
            ACCEPTED if self.flags & LUOPANS_WARMTH != 0 => Some(Step {
                luopans_reward: true,
                ..Step::play(LUOPANS_DONE)
            }),
            ACCEPTED if self.has(Key::Luopan) => Some(Step::play(LUOPANS_LUOPAN)),
            ACCEPTED if log_carried && self.has(Key::FistfulOfHomelandSoil) => {
                self.take(Key::FistfulOfHomelandSoil);
                self.give(Key::Luopan, log);
                Some(Step {
                    take_log: true,
                    ..Step::play(LUOPANS_TRADE)
                })
            }
            ACCEPTED => Some(Step::play(LUOPANS_REMINDER)),
            _ => None,
        }
    }
    /// An Ergon Locus of `zone` for a character of `nation`: the Fistful
    /// of Homeland Soil while Dances with Luopans is accepted.
    pub fn locus(
        &mut self,
        zone: u16,
        nation: crate::warp_network::Nation,
        log: &mut Vec<Event>,
    ) -> bool {
        if self.luopans != ACCEPTED
            || locus_nation(zone) != Some(nation)
            || self.has(Key::FistfulOfHomelandSoil)
            || self.has(Key::Luopan)
        {
            return false;
        }
        self.give(Key::FistfulOfHomelandSoil, log);
        true
    }
    /// Octavien in Eastern Adoulin (Children of the Rune) at main level
    /// `level`. Every state answers.
    pub fn octavien(&mut self, level: u8, log: &mut Vec<Event>) -> Step {
        if self.rune == COMPLETED {
            return Step::play(RUNE_DONE);
        }
        match self.cotr {
            COTR_REWARD_PENDING => {
                return Step {
                    rune_reward: true,
                    ..Step::play(RUNE_REWARD_PENDING)
                }
            }
            COTR_ENHANCEMENT => {
                self.cotr = COTR_REWARD_PENDING;
                return Step {
                    params: [1, 0, 0, 0, 0, 0, 0, 0],
                    rune_reward: true,
                    ..Step::play(RUNE_ENHANCEMENT)
                };
            }
            _ => {}
        }
        if self.rune == ACCEPTED && self.has(Key::YahseWildflowerPetal) {
            self.cotr = COTR_REWARD_PENDING;
            return Step {
                rune_reward: true,
                ..Step::play(RUNE_ENHANCEMENT)
            };
        }
        if self.rune == ACCEPTED {
            return Step::play(RUNE_REMINDER);
        }
        if self.cotr == COTR_TRIGGERED || level >= QUEST_LEVEL {
            let again = self.cotr == COTR_TRIGGERED;
            self.cotr = 0;
            self.rune = ACCEPTED;
            log.push(Event::QuestAccepted(RUNE));
            return Step::play(if again { RUNE_OFFER_AGAIN } else { RUNE_OFFER });
        }
        Step::play(RUNE_DEFAULT)
    }
    /// The reward of Children of the Rune was handed over.
    /// re817: whether the Luopan waits for its mystical warmth.
    pub fn locus_wanted(self) -> bool {
        self.luopans == ACCEPTED && self.has(Key::Luopan) && self.flags & LUOPANS_WARMTH == 0
    }
    /// re817: the mystical warmth welled up (a rest in a Locus area).
    pub fn warm(&mut self) -> bool {
        if !self.locus_wanted() {
            return false;
        }
        self.flags |= LUOPANS_WARMTH;
        true
    }
    /// re817: Dances with Luopans completed (its reward given).
    pub fn luopans_rewarded(&mut self, log: &mut Vec<Event>) {
        self.flags &= !LUOPANS_WARMTH;
        self.take(Key::Luopan);
        self.luopans = COMPLETED;
        self.give(Key::JobGestureGeomancer, log);
        log.push(Event::QuestCompleted(LUOPANS));
    }
    pub fn rune_rewarded(&mut self, log: &mut Vec<Event>) {
        self.cotr = 0;
        self.take(Key::YahseWildflowerPetal);
        self.rune = COMPLETED;
        self.give(Key::JobGestureRuneFencer, log);
        log.push(Event::QuestCompleted(RUNE));
    }
    /// The Yahse Wildflower: the petal while Children of the Rune is
    /// accepted.
    pub fn wildflower(&mut self, log: &mut Vec<Event>) -> bool {
        if self.rune != ACCEPTED || self.has(Key::YahseWildflowerPetal) {
            return false;
        }
        self.give(Key::YahseWildflowerPetal, log);
        true
    }
    /// Attune a Waypoint; `true` when it was new.
    pub fn attune(&mut self, unlock: u8, log: &mut Vec<Event>) -> bool {
        if waypoint(unlock).is_none() || self.attuned(unlock) {
            return false;
        }
        self.waypoints |= 1 << unlock;
        log.push(Event::Attuned(unlock));
        true
    }
    /// Charge kinetic units (a crystal trade's units; LandSandBoat's
    /// ceiling, the surplus lost). The engine has no crystals yet, so play
    /// never calls it; it is the trade's hook. Returns the units kept.
    pub fn charge_kinetic(&mut self, n: u16) -> u16 {
        let before = self.kinetic;
        self.kinetic = self.kinetic.saturating_add(n).min(KINETIC_CAP);
        self.kinetic - before
    }
    /// Spend kinetic units; `false` (nothing spent) when the stock is short.
    pub fn spend_kinetic(&mut self, n: u16) -> bool {
        if self.kinetic < n {
            return false;
        }
        self.kinetic -= n;
        true
    }

    /// re835: Ploh Trishbahk in Eastern Adoulin (mission 1-7) at Vana'diel
    /// hour `hour`: at dinner time 1500 takes the Dinner Invitation and
    /// completes it; else 1501.
    pub fn ploh_trishbahk(&mut self, hour: u32, log: &mut Vec<Event>) -> Option<Step> {
        // re871: 3-1-2's 1519/1520/1524.
        if let Some(step) = self.ploh_chapter_three() {
            return Some(step);
        }
        // re907: 3-4-4's 1514, 3-5-0's 5063, 3-5-2's 1516.
        if let Some(step) = self.ploh_late(log) {
            return Some(step);
        }
        // re855: 2-6 (1505) and 2-6-2 (1506) complete with him.
        match self.mission {
            AIMING_FOR_YGNAS => {
                self.complete(CALAMITY_IN_THE_KITCHEN, log);
                return Some(Step {
                    params: [i32::from(EASTERN_ADOULIN), 0, 0, 0, 0, 0, 0, 0],
                    ..Step::play(PLOH_YGNAS)
                });
            }
            ARCIELAS_PROMISE => {
                self.complete(PREDATORS_AND_PREY, log);
                return Some(Step {
                    params: PLOH_PROMISE_PARAMS,
                    ..Step::play(PLOH_PROMISE)
                });
            }
            _ => {}
        }
        if self.mission != MEETING_OF_THE_MINDS {
            return None;
        }
        if !DINNER_HOURS.contains(&hour) {
            return Some(Step::play(PLOH_NOT_YET));
        }
        self.xflags &= !DINNER;
        log.push(Event::Note(DINNER_HANDED));
        self.complete(ARCIELA_APPEARS_AGAIN, log);
        Some(Step::play(PLOH_DINNER))
    }
    /// re835: Levil in Western Adoulin: mission 1-8 past its imprimatur
    /// gate (6, again 7 after a refusal; option 1 accepts and completes
    /// it, another answer leaves status 1), 2-1's reminder 102, 2-1-1's 9
    /// (complete) and 2-1-2's reminder 103.
    pub fn levil(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            ARCIELA_APPEARS_AGAIN if self.imprimatur_gate(ARCIELA_GATE) => {
                let event = if self.status == 0 {
                    LEVIL_ARCIELA
                } else {
                    LEVIL_ARCIELA_AGAIN
                };
                let otherwise = Self { status: 1, ..*self };
                self.complete(BUDDING_PROSPECTS, log);
                Some(Step {
                    otherwise: Some(otherwise),
                    ..Step::play(event)
                })
            }
            BUDDING_PROSPECTS => Some(Step::play(LEVIL_BUDDING)),
            THE_LIGHT_SHINING_IN_YOUR_EYES => {
                self.complete(THE_HEIRLOOM, log);
                Some(Step::play(LEVIL_LIGHT))
            }
            THE_HEIRLOOM => Some(Step::play(LEVIL_HEIRLOOM)),
            _ => None,
        }
    }
    /// re835: Masad in Western Adoulin on Vana'diel day `today`: mission
    /// 2-1 once Flavors of Our Lives is complete, or its day wait is over
    /// with the quest at `Prog` 2 (8, complete); else Flavors of Our Lives'
    /// step (83: `Prog` 1 and both waits; 104 while it waits).
    pub fn masad(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        // re907: 3-4-0's and 3-4-1's dice game.
        if let Some(step) = self.masad_late() {
            return Some(step);
        }
        let today16 = (today & 0xffff) as u16;
        let reached = |day: u16| day != 0 && today16.wrapping_sub(day) < 0x8000;
        if self.mission == BUDDING_PROSPECTS
            && (self.flavors == COMPLETED
                || (reached(self.budding_day)
                    && self.flavors == ACCEPTED
                    && self.flavors_prog >= 2))
        {
            self.budding_day = 0;
            self.complete(THE_LIGHT_SHINING_IN_YOUR_EYES, log);
            return Some(Step::play(MASAD_BUDDING));
        }
        match (self.flavors, self.flavors_prog) {
            (ACCEPTED, 0) => {
                let next = (today.wrapping_add(1) & 0xffff) as u16;
                let order = |m| MISSIONS.iter().position(|x| *x == m);
                if order(self.mission) <= order(BUDDING_PROSPECTS) {
                    self.budding_day = next.max(1);
                }
                self.flavors_day = next.max(1);
                self.flavors_prog = 1;
                Some(Step::play(FLAVORS_MASAD))
            }
            (ACCEPTED, 1) => Some(Step::play(FLAVORS_MASAD_WAIT)),
            _ => None,
        }
    }
    /// re835: Berghent in Western Adoulin (Flavors of Our Lives): 80 (81
    /// after a refusal) offers it, option 1 accepts; 82 the reminder.
    pub fn berghent(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        // re839: the Blightberry brought back.
        if let Some(step) = self.flavors_done(log) {
            return Some(step);
        }
        match self.flavors {
            AVAILABLE => {
                let again = self.xflags & FLAVORS_REFUSED != 0;
                let otherwise = Self {
                    xflags: self.xflags | FLAVORS_REFUSED,
                    ..*self
                };
                self.xflags &= !FLAVORS_REFUSED;
                self.flavors = ACCEPTED;
                log.push(Event::QuestAccepted(FLAVORS));
                Some(Step {
                    otherwise: Some(otherwise),
                    ..Step::play(if again {
                        FLAVORS_OFFER_AGAIN
                    } else {
                        FLAVORS_OFFER
                    })
                })
            }
            ACCEPTED => Some(Step::play(FLAVORS_REMINDER)),
            _ => None,
        }
    }
    /// re835: Dewalt in Western Adoulin (Flavors of Our Lives): 85 at
    /// `Prog` 1 (`Prog` 2; the blightberry is then sought in Rala
    /// Waterways, which the engine has not baked), 105 the reminder.
    pub fn dewalt(&mut self) -> Option<Step> {
        match (self.flavors, self.flavors_prog) {
            (ACCEPTED, 1) => {
                self.flavors_prog = 2;
                Some(Step::play(FLAVORS_DEWALT))
            }
            (ACCEPTED, 2) => Some(Step::play(FLAVORS_DEWALT_AGAIN)),
            _ => None,
        }
    }
    /// re839: the Coalition Assignment desk record.
    pub fn desk(self) -> crate::coalition::Desk {
        self.coalition
    }
    /// re839: the desk's sidecar bytes (`None`: a fresh desk).
    pub fn coalition_extension(self) -> Option<[u8; COALITION_SIZE]> {
        let held = self.coalition != crate::coalition::Desk::default()
            || self.mission > EXTENDED
            || self.xflags2 != 0
            || self.flavors_prog > 2;
        held.then(|| {
            let d = self.coalition.encode();
            let mut flags = self.xflags2 & (TEAR | BLIGHTBERRY);
            if self.flavors_prog > 2 {
                flags |= FLAVORS_THREE;
            }
            [
                d[0],
                d[1],
                d[2],
                d[3],
                // re847: past what v119 reads, 2-5-1 (the rest in
                // `.extras`, [`Record::later_story`]).
                if self.mission > EXTENDED {
                    self.mission.min(LAST_STORIED)
                } else {
                    0
                },
                flags,
            ]
        })
    }
    /// re839: the record with its desk sidecar applied, only onto a record
    /// without a desk yet, of a registered pioneer, and only when valid.
    pub fn with_coalition(self, b: [u8; COALITION_SIZE]) -> Self {
        let Ok(d) = crate::coalition::Desk::decode([b[0], b[1], b[2], b[3]]) else {
            return self;
        };
        if self.coalition != crate::coalition::Desk::default()
            || self.xflags2 != 0
            || !self.has(Key::PioneersBadge)
            || b[5] & !(TEAR | BLIGHTBERRY | FLAVORS_THREE) != 0
        {
            return self;
        }
        let mut r = Self {
            coalition: d,
            xflags2: b[5] & (TEAR | BLIGHTBERRY),
            ..self
        };
        if b[4] != 0 {
            if self.mission != EXTENDED || self.status != 0 || b[4] <= EXTENDED {
                return self;
            }
            r.mission = b[4];
        }
        if b[5] & FLAVORS_THREE != 0 {
            if (self.flavors, self.flavors_prog) != (ACCEPTED, 2) {
                return self;
            }
            r.flavors_prog = 3;
        }
        if r.validate().is_err() {
            return self;
        }
        r
    }
    /// re839: Cirdas Caverns' trigger area 1 entered (2-2, An Aimless
    /// Journey): 12 completes it.
    pub fn cirdas_area(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        (self.mission == AN_AIMLESS_JOURNEY).then(|| {
            self.complete(ORTHARSYNE, log);
            Step::play(CIRDAS_LOCUS_EVENT)
        })
    }
    /// re839: Yorcia Weald's Ergon Locus ??? (2-2-2): Yorcia's Tear.
    pub fn yorcia_locus(&mut self) -> Option<&'static str> {
        if self.mission != IN_THE_PRESENCE_OF_ROYALTY || self.xflags2 & TEAR != 0 {
            return None;
        }
        self.xflags2 |= TEAR;
        Some("Obtained key item: Yorcia's Tear.")
    }
    /// re839: the Pellucid Afflusion with Yorcia's Tear (2-2-2): 2 (zone
    /// 263) completes it, Rosulatia's Pome; 2-3 is current.
    pub fn pellucid(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != IN_THE_PRESENCE_OF_ROYALTY || self.xflags2 & TEAR == 0 {
            return None;
        }
        self.xflags2 &= !TEAR;
        self.complete(THE_TWIN_WORLD_TREES, log);
        // re842: 2-3's `Timer` (LandSandBoat: the next day).
        self.set_mission_day(today);
        log.push(Event::Note("Obtained key item: Rosulatia's Pome."));
        Some(Step {
            params: [i32::from(YORCIA_WEALD), 0, 0, 0, 0, 0, 0, 0],
            ..Step::play(PELLUCID_EVENT)
        })
    }
    /// re839: Chalvava in Rala Waterways (Flavors of Our Lives): 8 at
    /// `Prog` 2 (`Prog` 3), 9 the reminder until the Blightberry.
    pub fn chalvava(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        // re855: Calamity in the Kitchen (2-6-1): 344 (345 again); option
        // 1 (read back) completes it with the Box of Adoulinian Tomatoes,
        // another answer leaves status 1. Arciela's Promise (2-6-2): 360.
        let rala = [i32::from(RALA_WATERWAYS), 0, 0, 0, 0, 0, 0, 0];
        match self.mission {
            CALAMITY_IN_THE_KITCHEN => {
                let event = if self.status == 0 {
                    CHALVAVA_CALAMITY
                } else {
                    CHALVAVA_CALAMITY_AGAIN
                };
                let otherwise = Self { status: 1, ..*self };
                self.complete(ARCIELAS_PROMISE, log);
                log.push(Event::Note(ADOULINIAN_TOMATOES));
                return Some(Step {
                    params: rala,
                    otherwise: Some(otherwise),
                    ..Step::play(event)
                });
            }
            ARCIELAS_PROMISE => {
                return Some(Step {
                    params: rala,
                    ..Step::play(CHALVAVA_PROMISE)
                })
            }
            _ => {}
        }
        match (self.flavors, self.flavors_prog) {
            (ACCEPTED, 2) => {
                self.flavors_prog = 3;
                Some(Step::play(CHALVAVA_EVENT))
            }
            (ACCEPTED, 3) if self.xflags2 & BLIGHTBERRY == 0 => Some(Step::play(CHALVAVA_AGAIN)),
            _ => None,
        }
    }
    /// re839: a Harvesting Point of Yahse Hunting Grounds at `Prog` 3: the
    /// Blightberry (ENGINE-AUTHORED: LandSandBoat harvests it with a sickle;
    /// the engine's gathering points (`crate::helm`) leave Yahse out, so
    /// examining the point gives it).
    pub fn harvest(&mut self) -> Option<&'static str> {
        if (self.flavors, self.flavors_prog) != (ACCEPTED, 3) || self.xflags2 & BLIGHTBERRY != 0 {
            return None;
        }
        self.xflags2 |= BLIGHTBERRY;
        Some("Obtained key item: Blightberry.")
    }
    /// re839: Berghent with the Blightberry: 87 completes Flavors of Our
    /// Lives (300 bayld).
    pub fn flavors_done(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if (self.flavors, self.flavors_prog) != (ACCEPTED, 3) || self.xflags2 & BLIGHTBERRY == 0 {
            return None;
        }
        self.xflags2 &= !BLIGHTBERRY;
        self.flavors = COMPLETED;
        self.flavors_prog = 0;
        self.flavors_day = 0;
        self.bayld = self.bayld.saturating_add(FLAVORS_BAYLD);
        log.push(Event::QuestCompleted(FLAVORS));
        log.push(Event::Bayld(FLAVORS_BAYLD));
        // re842: the 500 EXP (the authority awards it, `Step::exp`); re846:
        // the title is earned by the authority (`crate::titles`).
        Some(Step {
            exp: FLAVORS_EXP,
            ..Step::play(FLAVORS_DONE)
        })
    }
    /// re839: speaking to a coalition's Task Delegator: its pages (the
    /// first visit gives the stock).
    pub fn desk_pages(&mut self, c: crate::coalition::Coalition) -> Vec<String> {
        use crate::coalition::{lines as l, say};
        use crate::owned_text::Fill;
        let none = Fill::default();
        let max = Fill::numbers(&[i32::from(crate::coalition::STOCK_MAX)]);
        let greet = crate::coalition::greeting(c);
        if !self.has(Key::PioneersBadge) {
            let mut pages = vec![greet, say(c, &l::NOT_REGISTERED, &none)];
            pages.retain(|p| !p.is_empty());
            return pages;
        }
        let mut pages = vec![greet];
        if self.coalition.visit() {
            pages.push(say(c, &[l::FIRST_VISIT], &none));
            pages.push(say(c, &l::SYSTEM[..1], &none));
            pages.push(say(c, &l::SYSTEM[1..], &max));
            pages.push(say(c, &[l::FIRST_STOCK], &max));
        }
        if let Some(a) = self.coalition.held().filter(|a| a.coalition == c) {
            if self.coalition.done() {
                pages.push(say(
                    c,
                    &[l::WELCOME_BACK],
                    &Fill::numbers(&[i32::from(c.pick())]),
                ));
            }
            let count = match a.task {
                crate::coalition::Task::Defeat { count, .. } => {
                    format!(" ({}/{count})", self.coalition.progress)
                }
                _ => String::new(),
            };
            pages.push(
                format!("{} {} [{}]{count}", a.label(), a.objective(), a.detail).replace("  ", " "),
            );
        } else {
            pages.push(say(c, &[l::OFFER], &none));
        }
        // A line the install does not give is left out.
        pages.retain(|p| !p.is_empty());
        pages
    }
    /// re839: the desk's question with the stock (owned 7329).
    pub fn desk_question(self) -> String {
        crate::owned_text::text(
            crate::coalition::lines::WHAT,
            &crate::owned_text::Fill::numbers(&[i32::from(self.coalition.stock)]),
        )
    }
    /// re839: why a desk row (`coalition::REPORT`, `CANCEL` or an
    /// assignment id) cannot be taken at coalition `c`'s desk, carrying
    /// `carried` of the held delivery's item.
    pub fn desk_blocker(
        self,
        c: crate::coalition::Coalition,
        code: u8,
        carried: u16,
    ) -> Option<String> {
        use crate::coalition::{text as t, Task};
        if !self.has(Key::PioneersBadge) {
            let why = crate::coalition::say(
                c,
                &crate::coalition::lines::NOT_REGISTERED,
                &Default::default(),
            );
            // ENGINE: the reason when the install gives no line.
            return Some(if why.is_empty() {
                "Requires the Pioneer's Badge".into()
            } else {
                why
            });
        }
        let held = self.coalition.held();
        let mine = held.filter(|a| a.coalition == c);
        match code {
            crate::coalition::REPORT => {
                let Some(a) = mine else {
                    return Some(t::NOTHING_HELD.into());
                };
                let ready = match a.task {
                    Task::Deliver { count, .. } => carried >= u16::from(count),
                    _ => self.coalition.done(),
                };
                (!ready).then(|| t::NOT_DONE.into())
            }
            crate::coalition::CANCEL => mine.is_none().then(|| t::NOTHING_HELD.into()),
            id => {
                if crate::coalition::assignment(id).is_none_or(|a| a.coalition != c) {
                    return Some("This desk does not offer that".into());
                }
                if let Some(h) = held {
                    return Some(if h.coalition == c {
                        t::HELD.into()
                    } else {
                        t::HELD_ELSEWHERE.replace("{c}", h.coalition.name())
                    });
                }
                (self.coalition.stock == 0).then(|| t::NO_STOCK.into())
            }
        }
    }
    /// re839: take a desk row at coalition `c`'s desk: `Ok` with the desk's
    /// pages after it and, on a delivery's report, the item and count to
    /// take from the bag. `Err`: the blocker.
    #[allow(clippy::type_complexity)]
    pub fn desk_choose(
        &mut self,
        c: crate::coalition::Coalition,
        code: u8,
        carried: u16,
        log: &mut Vec<Event>,
    ) -> Result<(Vec<String>, Option<(crate::inventory::Item, u8)>), String> {
        use crate::coalition::{lines as l, Task, STOCK_MAX};
        if let Some(reason) = self.desk_blocker(c, code, carried) {
            return Err(reason);
        }
        let mut take = None;
        let lines = match code {
            crate::coalition::REPORT => {
                let a = self.coalition.held().ok_or("No assignment held")?;
                if let Task::Deliver { item, count } = a.task {
                    take = Some((item, count));
                }
                self.coalition.held = 0;
                self.coalition.progress = 0;
                self.coalition.stock = (self.coalition.stock + 1).min(STOCK_MAX);
                self.imprimaturs = self.imprimaturs.saturating_add(1);
                let before = self.fame;
                self.fame = self.fame.saturating_add(crate::coalition::FAME).min(2500);
                self.bayld = self.bayld.saturating_add(crate::coalition::BAYLD);
                log.push(Event::Reported(a.id));
                log.push(Event::Bayld(crate::coalition::BAYLD));
                log.push(Event::Fame(c as u8, self.fame - before, self.fame));
                log.push(Event::Imprimatur(self.coalition.stock));
                vec![
                    crate::coalition::say(c, &[l::REWARD], &Default::default()),
                    crate::coalition::say(c, &[l::GOODBYE], &Default::default()),
                ]
            }
            crate::coalition::CANCEL => {
                let a = self.coalition.held().ok_or("No assignment held")?;
                self.coalition.held = 0;
                self.coalition.progress = 0;
                self.coalition.stock = (self.coalition.stock + 1).min(STOCK_MAX);
                log.push(Event::Cancelled(a.id));
                vec![crate::coalition::say(
                    c,
                    &[l::CANCELLED],
                    &Default::default(),
                )]
            }
            id => {
                let a = crate::coalition::assignment(id).ok_or("Unknown coalition assignment")?;
                self.coalition.held = a.id;
                self.coalition.progress = 0;
                self.coalition.stock -= 1;
                log.push(Event::Undertook(a.id));
                vec![
                    format!("{} {} [{}]", a.label(), a.objective(), a.detail).replace("  ", " "),
                    crate::coalition::say(
                        c,
                        &[l::USED],
                        &crate::owned_text::Fill::numbers(&[1, i32::from(self.coalition.stock)]),
                    ),
                ]
            }
        };
        let mut lines = lines;
        lines.retain(|p| !p.is_empty());
        Ok((lines, take))
    }
    /// re839: a field spawn named `name` of `zone` defeated: counts for a
    /// held patrol or clearing.
    pub fn desk_defeat(&mut self, zone: u16, name: &str, log: &mut Vec<Event>) -> bool {
        let Some(a) = self.coalition.held() else {
            return false;
        };
        let crate::coalition::Task::Defeat {
            zone: z,
            name: n,
            count,
        } = a.task
        else {
            return false;
        };
        if z != zone || n != name || self.coalition.progress >= count {
            return false;
        }
        self.coalition.progress += 1;
        log.push(Event::Counted(a.id, self.coalition.progress));
        if self.coalition.progress >= count {
            log.push(Event::Objective(a.id));
        }
        true
    }
    /// re839: the character stands at `p` in `zone` (`cheer`: a `/cheer`
    /// begins there): a held survey, frontline support or morale boost is
    /// met.
    pub fn desk_place(&mut self, zone: u16, p: Vec3, cheer: bool, log: &mut Vec<Event>) -> bool {
        use crate::coalition::{in_locus, near_waypoint, Task};
        let Some(a) = self.coalition.held() else {
            return false;
        };
        if self.coalition.progress > 0 {
            return false;
        }
        let met = match a.task {
            Task::Reach {
                zone: z,
                waypoint,
                radius,
            } => z == zone && near_waypoint(zone, waypoint, radius, p),
            Task::Survey { zone: z } => z == zone && in_locus(zone, p),
            Task::Cheer {
                zone: z,
                waypoint,
                radius,
            } => cheer && z == zone && near_waypoint(zone, waypoint, radius, p),
            _ => false,
        };
        if met {
            self.coalition.progress = 1;
            log.push(Event::Objective(a.id));
        }
        met
    }
    /// re839: a trusted verification seed (the viewer's warp seed
    /// `coalition:N`): a registered pioneer at mission 1-6 who has
    /// completed `n` assignments (their imprimaturs spent, fame and bayld),
    /// the stock full, none held. Never a gameplay path.
    pub fn coalition_seed(n: u16) -> Result<Self, String> {
        let mut r = Self::verification_seed(LIFE_ON_THE_FRONTIER)?;
        let mut log = Vec::new();
        r.give(Key::PioneersBadge, &mut log);
        r.give(Key::MapOfAdoulin, &mut log);
        r.bayld = REGISTRATION_BAYLD + u32::from(n) * crate::coalition::BAYLD;
        r.imprimaturs = n;
        r.fame = n.saturating_mul(crate::coalition::FAME).min(2500);
        r.coalition.visit();
        r.validate()?;
        Ok(r)
    }
    /// re839: a trusted verification seed (`soastep:M`, after
    /// `coalition:N`): mission `m` current (LandSandBoat's id, 7 and later)
    /// with what its earlier steps hand over (the Dinner Invitation on
    /// 1-7; from 2-1 Flavors of Our Lives complete), the desk's imprimaturs
    /// spent and fame kept: the gates are the coalition's, not a seeded
    /// count. Never a gameplay path.
    pub fn mission_step_seed(mut self, m: u8) -> Result<Self, String> {
        let at = MISSIONS
            .iter()
            .position(|x| *x == m)
            .filter(|at| *at >= RECORDED - 1)
            .ok_or("Unknown Seekers of Adoulin step seed")?;
        self.mission = m;
        self.status = 0;
        if m == MEETING_OF_THE_MINDS {
            self.xflags |= DINNER;
        }
        if at
            >= MISSIONS
                .iter()
                .position(|x| *x == BUDDING_PROSPECTS)
                .unwrap()
        {
            self.flavors = COMPLETED;
        }
        self.validate()?;
        Ok(self)
    }
    /// re861: a trusted verification seed (`soastatus:N`, after
    /// `soastep:M`): the current mission at status `n`; on 2-7-1 at status
    /// 1 or 2 with its crank. Never a gameplay path.
    pub fn mission_status_seed(mut self, n: u8) -> Result<Self, String> {
        self.status = n;
        if self.mission == BEHIND_THE_SLUICES && matches!(n, 1 | 2) {
            self.xflags3 |= CRANK_HELD;
        }
        // re871: 3-1-2 at status 2 holds both relics.
        if self.mission == A_CURSE_FROM_THE_PAST && n == 2 {
            self.xflags4 = chapter_three::RELICS;
        }
        self.validate()?;
        Ok(self)
    }
    /// re839: a trusted verification seed (`assignment:N`, after
    /// `coalition:N`): assignment `id` held, its imprimatur used. Never a
    /// gameplay path.
    pub fn assignment_seed(mut self, id: u8) -> Result<Self, String> {
        let a = crate::coalition::assignment(id).ok_or("Unknown coalition assignment seed")?;
        if !self.coalition.visited() || self.coalition.held != 0 || self.coalition.stock == 0 {
            return Err("Assignment seed needs a coalition seed first".into());
        }
        self.coalition.held = a.id;
        self.coalition.stock -= 1;
        self.validate()?;
        Ok(self)
    }

    /// re835: Iyvah Halohm in Eastern Adoulin (the fame checker): 562 with
    /// the imprimaturs spent, the Adoulin fame level and the six coalition
    /// ranks (none).
    pub fn iyvah_halohm(self) -> Step {
        Step {
            params: [
                i32::from(self.imprimaturs),
                i32::from(self.fame_level()),
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            ..Step::play(FAME_CHECK)
        }
    }
    /// re835: entering Eastern Adoulin's trigger area 1 (mission 2-1-2):
    /// 1502 completes The Heirloom; An Aimless Journey (2-2) is then
    /// current, which Cirdas Caverns (not baked) continues.
    pub fn heirloom_area(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        (self.mission == THE_HEIRLOOM).then(|| {
            self.complete(AN_AIMLESS_JOURNEY, log);
            Step::play(HEIRLOOM_EVENT)
        })
    }
    /// re861: Eastern Adoulin's trigger area 1 on 2-7-2 (1507: complete,
    /// 2-7-3's `Timer` the next day) and 3-1-1 (1509: complete) on day
    /// `today`.
    pub fn castle_gate_area(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            THE_LEAFKIN_MONARCH => {
                self.complete(YGGDRASIL, log);
                self.set_mission_day(today);
                Some(Step::play(LEAFKIN_EVENT))
            }
            THE_MERCILESS_ONE => {
                self.complete(A_CURSE_FROM_THE_PAST, log);
                Some(Step::play(MERCILESS_EVENT))
            }
            // re871: 3-1-3's 1510.
            chapter_three::THE_PURGATION => self.purgation_area(today, log),
            // re907: 3-5-1's 1515.
            chapter_three_late::WILDCAT_WITH_A_GOLD_PELT => self.castle_gate_late(log),
            _ => None,
        }
    }
    /// re835: a trusted verification seed (the viewer's warp seed
    /// `adoulin:N`): mission `n` current (LandSandBoat's id, 7 and later)
    /// with 1-5's key items, the imprimatur gates met (100 imprimaturs
    /// spent, which nothing in the engine grants: verification only) and,
    /// from 2-1, Flavors of Our Lives at `Prog` 2 with its waits over.
    pub fn adoulin_seed(n: u8) -> Result<Self, String> {
        let at = MISSIONS
            .iter()
            .position(|m| *m == n)
            .filter(|at| *at >= RECORDED - 1)
            .ok_or("Unknown Seekers of Adoulin verification seed")?;
        let mut r = Self {
            mission: n,
            imprimaturs: 100,
            ..Self::default()
        };
        let mut log = Vec::new();
        for k in [
            Key::Geomagnetron,
            Key::AdoulinianCharterPermit,
            Key::PioneersBadge,
            Key::MapOfAdoulin,
        ] {
            r.give(k, &mut log);
        }
        r.bayld = REGISTRATION_BAYLD;
        if n == MEETING_OF_THE_MINDS {
            r.xflags |= DINNER;
        }
        if at
            >= MISSIONS
                .iter()
                .position(|m| *m == BUDDING_PROSPECTS)
                .unwrap()
        {
            r.flavors = ACCEPTED;
            r.flavors_prog = 2;
            r.flavors_day = 1;
            r.budding_day = 1;
        }
        r.validate()?;
        Ok(r)
    }
    /// A trusted verification seed (the viewer's warp seed `soa:N`):
    /// mission `n` current (LandSandBoat id; Onward to Adoulin at status 0)
    /// with the key items its earlier steps hand over. Never a gameplay
    /// path.
    pub fn verification_seed(n: u8) -> Result<Self, String> {
        let at = MISSIONS
            .iter()
            .position(|m| *m == n)
            .ok_or("Unknown Seekers of Adoulin verification seed")?;
        let mut r = Self {
            mission: n,
            ..Self::default()
        };
        let mut log = Vec::new();
        if at >= 1 {
            r.give(Key::Geomagnetron, &mut log);
        }
        if at >= 2 {
            r.give(Key::AdoulinianCharterPermit, &mut log);
        }
        Ok(r)
    }
    pub fn validate(self) -> Result<(), String> {
        if !MISSIONS.contains(&self.mission) {
            return Err("SOA1 names an unknown mission".into());
        }
        // re835: and Arciela Appears Again's status 1 (a refused offer).
        // re847: and 2-5-1's status 1 (History's password shown).
        if self.status
            > u8::from(matches!(
                self.mission,
                ONWARD_TO_ADOULIN
                    | ARCIELA_APPEARS_AGAIN
                    | THE_CELENNIA_MEMORIAL_LIBRARY
                    // re855: 2-5-2 past Rala Waterways' zone-in, 2-6-1
                    // after another answer.
                    | FOR_WHOM_DO_WE_TOIL
                    | CALAMITY_IN_THE_KITCHEN
                    // re861: 2-7-3 after another answer.
                    | YGGDRASIL
            ))
            // re861: 2-7-1's four statuses.
            && !(self.mission == BEHIND_THE_SLUICES && self.status <= 3)
            // re871: 3-1-2's three.
            && !(self.mission == A_CURSE_FROM_THE_PAST && self.status <= 2)
            // re907: To the Victor's `Status` (1, 2).
            && !(self.mission == chapter_three_late::TO_THE_VICTOR
                && self.status <= chapter_three_late::AFTER_LOSS)
            // re911: 3-6-1's and 3-6-2's way out (1) and back (2).
            && !(matches!(
                self.mission,
                chapter_three_late::KUMHAU_THE_FLASHFROST_NAAKUAL | chapter_three_late::SOUL_SIPHON
            ) && self.status <= chapter_three_late::BACK)
            // 3-6-3 after its battle (1).
            && !(self.mission == chapter_three_late::STONEWALLED
                && self.status <= chapter_three_late::STONEWALL_WON)
            // 4-1-5's must-zone, 4-2's and 4-2-2's way up and back.
            && !self.four_status_ok()
        {
            return Err("SOA1 mission status out of range".into());
        }
        // re871: chapter 3's flags. re907: and the late ones.
        self.validate_chapter_three()?;
        self.validate_late()?;
        // re861: the crank only on 2-7-1, before the battle's return.
        if self.xflags3 & !CRANK_HELD != 0
            || (self.crank() && (self.mission != BEHIND_THE_SLUICES || self.status > 2))
        {
            return Err("SOA1 later flags out of range".into());
        }
        if self.flags & !FLAGS != 0 {
            return Err("SOA1 flags out of range".into());
        }
        if self.luopans > COMPLETED || self.rune > COMPLETED || self.cotr > COTR_REWARD_PENDING {
            return Err("SOA1 quest state out of range".into());
        }
        if self.waypoints & !known_waypoints() != 0 {
            return Err("SOA1 attunes an unknown waypoint".into());
        }
        if self.kinetic > KINETIC_CAP {
            return Err("SOA1 kinetic units out of range".into());
        }
        // re835: the extension's fields.
        let flavors_ok = match self.flavors {
            AVAILABLE => self.flavors_prog == 0 && self.flavors_day == 0,
            ACCEPTED => self.flavors_prog <= 3 && (self.flavors_prog > 0 || self.flavors_day == 0),
            _ => self.flavors_prog == 0 && self.flavors_day == 0,
        };
        if !flavors_ok
            || self.xflags & !XFLAGS != 0
            || (self.xflags & FLAVORS_REFUSED != 0 && self.flavors != AVAILABLE)
            || (self.dinner_invitation() && self.mission != MEETING_OF_THE_MINDS)
            || self.fame > 2500
        {
            return Err("SOA1 extension out of range".into());
        }
        // re839: the coalition desk and the later flags.
        self.coalition.validate()?;
        if self.xflags2 & !(TEAR | BLIGHTBERRY) != 0
            || (self.xflags2 & TEAR != 0 && self.mission != IN_THE_PRESENCE_OF_ROYALTY)
            || (self.xflags2 & BLIGHTBERRY != 0
                && (self.flavors, self.flavors_prog) != (ACCEPTED, 3))
        {
            return Err("SOA1 later progress out of range".into());
        }
        // re842: a mission `Timer` only where a mission keeps one.
        if self.mday != 0
            && !matches!(
                self.mission,
                THE_TWIN_WORLD_TREES | FRICTION_AND_FISSURES | YGGDRASIL
            )
            // re871: 3-1-4's, 3-2-2's and 3-3-5's.
            && !chapter_three::TIMED.contains(&self.mission)
            // 3-6-5's and 4-1-5's.
            && !chapter_four::TIMED.contains(&self.mission)
        {
            return Err("SOA1 mission timer out of range".into());
        }
        Ok(())
    }
    /// A later record keeps every earlier attunement and never goes back a
    /// mission or a quest.
    pub fn retains_history(self, previous: Self) -> bool {
        let order = |m| MISSIONS.iter().position(|x| *x == m);
        order(self.mission) >= order(previous.mission)
            && self.waypoints & previous.waypoints == previous.waypoints
            && self.luopans >= previous.luopans
            && self.rune >= previous.rune
            && self.flavors >= previous.flavors
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            // re835: as recorded (the extension rides beside the save).
            let s = self.recorded();
            out[..4].copy_from_slice(MAGIC);
            out[4] = s.mission;
            out[5] = s.status;
            out[6..8].copy_from_slice(&self.flags.to_le_bytes());
            out[8] = self.luopans;
            out[9] = self.rune;
            out[10] = self.cotr;
            out[12..20].copy_from_slice(&self.waypoints.to_le_bytes());
            out[20..22].copy_from_slice(&self.kinetic.to_le_bytes());
            out[22..26].copy_from_slice(&self.bayld.to_le_bytes());
        }
        out
    }
    /// The record of a save165 slot (all zero: unused).
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Wrong SOA1 extent".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..4] != MAGIC || b[11] != 0 || b[26..] != [0; 6] {
            return Err("Invalid SOA1 record".into());
        }
        let r = Self {
            mission: b[4],
            status: b[5],
            flags: u16::from_le_bytes([b[6], b[7]]),
            luopans: b[8],
            rune: b[9],
            cotr: b[10],
            waypoints: u64::from_le_bytes(b[12..20].try_into().unwrap()),
            kinetic: u16::from_le_bytes([b[20], b[21]]),
            bayld: u32::from_le_bytes(b[22..26].try_into().unwrap()),
            ..Self::default()
        };
        // re835: SOA1 itself holds Life on the Frontier at the latest.
        if !MISSIONS[..RECORDED].contains(&r.mission) {
            return Err("SOA1 names an unknown mission".into());
        }
        r.validate()?;
        if !r.used() {
            return Err("Noncanonical empty SOA1 record".into());
        }
        Ok(r)
    }
}

fn known_waypoints() -> u64 {
    waypoints().iter().fold(0, |m, w| m | 1 << w.unlock)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_the_four_areas_waypoints_the_founts_and_the_loci() {
        let count = |z| waypoints().iter().filter(|w| w.zone == z).count();
        assert_eq!(
            [
                count(WESTERN_ADOULIN),
                count(EASTERN_ADOULIN),
                count(YAHSE_HUNTING_GROUNDS),
                count(CEIZAK_BATTLEGROUNDS)
            ],
            [9, 9, 4, 4]
        );
        let platea = waypoints().iter().find(|w| w.index == 1).unwrap();
        assert_eq!(
            (platea.id, platea.unlock, platea.event, platea.label),
            (0x0110_00b4, 0, 5000, "Platea Triumphus")
        );
        assert_eq!(platea.arrival.position, Vec3::new(4.896, 0., -4.789));
        let kinds = |k| markers().iter().filter(|m| m.kind == k).count();
        assert_eq!(kinds(Kind::Locus), 3);
        assert_eq!(kinds(Kind::Wildflower), 1);
        assert_eq!(kinds(Kind::JeunoWaypoint), 1);
        assert!(kinds(Kind::Fount) >= 30);
        let krt = marker(190, 0x010b_e203).unwrap();
        assert_eq!(krt.kind, Kind::Fount);
        assert_eq!(krt.at, Vec3::new(223.312, 0.261, 175.141));
        assert_eq!(onward_arrival().zone, CEIZAK_BATTLEGROUNDS);
        assert_eq!(
            onward_arrival().position,
            Vec3::new(169.638, -0.491, -27.128)
        );
    }

    #[test]
    fn waypoint_costs_follow_the_city_and_frontier_rules() {
        let w = |i| waypoints().iter().find(|w| w.index == i).unwrap();
        // Within the cities (Western to Eastern counts as the same).
        assert_eq!(w(1).cost_to(w(2)), Some(1));
        assert_eq!(w(1).cost_to(w(21)), Some(1));
        // City to frontier: across areas 50.
        assert_eq!(w(1).cost_to(w(41)), Some(50));
        // Frontier to city: 15; frontier to frontier: not offered.
        assert_eq!(w(41).cost_to(w(1)), Some(15));
        assert_eq!(w(41).cost_to(w(42)), None);
        assert_eq!(w(41).cost_to(w(31)), None);
    }

    #[test]
    fn missions_run_from_darcia_to_pioneer_registration_and_stop_at_the_imprimatur_gate() {
        let mut r = Record::default();
        let mut log = Vec::new();
        assert!(!r.used());
        assert_eq!(r.fount(), text::FOUNT_FAINT);
        assert!(r.jeuno_waypoint().is_none());
        let s = r.darcia(&mut log).unwrap();
        assert_eq!((s.event, s.params), (DARCIA_OFFER, OFFER_PARAMS));
        assert_eq!(r.mission(), THE_GEOMAGNETRON);
        assert!(r.has(Key::Geomagnetron));
        // Before the fount: the offer again, nothing changes.
        let s = r.darcia(&mut log).unwrap();
        assert_eq!((s.event, s.params), (DARCIA_OFFER, OFFER_AGAIN_PARAMS));
        assert_eq!(r.mission(), THE_GEOMAGNETRON);
        assert_eq!(r.fount(), text::FOUNT_ATTUNED);
        assert_eq!(r.fount(), text::FOUNT_ALREADY);
        assert_eq!(r.darcia(&mut log).unwrap().event, DARCIA_PERMIT);
        assert_eq!(r.mission(), ONWARD_TO_ADOULIN);
        assert!(r.has(Key::AdoulinianCharterPermit) && !r.charged());
        assert!(r.darcia(&mut log).is_none());
        // Western Adoulin before Ceizak: nothing.
        assert!(r.arrive(WESTERN_ADOULIN, &mut log).is_none());
        assert!(r.arrive(CEIZAK_BATTLEGROUNDS, &mut log).is_none());
        let s = r.jeuno_waypoint().unwrap();
        assert!(s.onward && s.event == JEUNO_WAYPOINT_EVENT);
        assert_eq!(r.status(), 1);
        assert_eq!(
            r.arrive(CEIZAK_BATTLEGROUNDS, &mut log).unwrap().event,
            CEIZAK_ARRIVAL
        );
        assert_eq!(r.mission(), HEARTWINGS_AND_THE_KINDHEARTED);
        assert!(r.brenton(&mut log).is_none());
        assert_eq!(
            r.arrive(WESTERN_ADOULIN, &mut log).unwrap().event,
            ADOULIN_ARRIVAL
        );
        assert_eq!(r.brenton(&mut log).unwrap().event, BRENTON_REGISTRATION);
        assert_eq!(r.mission(), LIFE_ON_THE_FRONTIER);
        assert_eq!(r.bayld(), REGISTRATION_BAYLD);
        assert!(r.has(Key::PioneersBadge) && r.has(Key::MapOfAdoulin));
        // Mission 1-6 waits for its imprimatur gate.
        assert!(r.brenton(&mut log).is_none());
        assert_eq!(
            log.iter()
                .filter(|e| matches!(e, Event::Mission(_)))
                .count(),
            5
        );
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        assert!(r.retains_history(Record::default()));
        assert!(!Record::default().retains_history(r));
        // re835: the gate is LandSandBoat's: 100 minus fame level x 10
        // imprimaturs spent (fame level 1, none spent: closed).
        assert_eq!((r.fame_level(), r.imprimaturs_spent()), (1, 0));
        assert!(!r.imprimatur_gate(FRONTIER_GATE));
        assert_eq!(r.iyvah_halohm().params[..2], [0, 1]);
    }

    /// re835: Flavors of Our Lives to its Rala Waterways step, then 1-6 to
    /// 2-1-2 past the imprimatur gates (verification seeds), every later
    /// mission recorded as 1-6 with its progress in the extension.
    #[test]
    fn flavors_and_missions_one_six_to_two_one_two_ride_in_the_extension() {
        let mut log = Vec::new();
        let mut r = Record::verification_seed(PIONEER_REGISTRATION).unwrap();
        r.brenton(&mut log).unwrap();
        // Flavors of Our Lives at mission 1-6: offered, refused, again.
        let s = r.berghent(&mut log).unwrap();
        assert_eq!(s.event, FLAVORS_OFFER);
        let refused = s.otherwise.unwrap();
        assert_eq!(refused.flavors(), (AVAILABLE, 0));
        r = refused;
        let s = r.berghent(&mut log).unwrap();
        assert_eq!(s.event, FLAVORS_OFFER_AGAIN);
        assert_eq!(r.flavors(), (ACCEPTED, 0));
        assert_eq!(r.berghent(&mut log).unwrap().event, FLAVORS_REMINDER);
        assert!(r.dewalt().is_none());
        assert_eq!(r.masad(40, &mut log).unwrap().event, FLAVORS_MASAD);
        assert_eq!(r.masad(40, &mut log).unwrap().event, FLAVORS_MASAD_WAIT);
        assert_eq!(r.dewalt().unwrap().event, FLAVORS_DEWALT);
        assert_eq!(r.dewalt().unwrap().event, FLAVORS_DEWALT_AGAIN);
        assert_eq!(r.flavors(), (ACCEPTED, 2));
        assert!(r.masad(41, &mut log).is_none());
        // SOA1 keeps its bytes; the extension holds the quest.
        let ext = r.extension().unwrap();
        let back = Record::decode(&r.encode()).unwrap();
        assert_eq!(back.flavors(), (AVAILABLE, 0));
        assert_eq!(back.with_extension(ext), r);
        assert_eq!(Record::default().with_extension(ext), Record::default());
        // Past the gates (verification only).
        let mut r = Record::adoulin_seed(LIFE_ON_THE_FRONTIER).unwrap();
        assert!(r.imprimatur_gate(FRONTIER_GATE));
        assert_eq!(r.brenton(&mut log).unwrap().event, BRENTON_FRONTIER);
        assert!(r.dinner_invitation());
        assert_eq!(r.mission(), MEETING_OF_THE_MINDS);
        assert_eq!(r.ploh_trishbahk(9, &mut log).unwrap().event, PLOH_NOT_YET);
        assert_eq!(r.ploh_trishbahk(18, &mut log).unwrap().event, PLOH_DINNER);
        assert!(!r.dinner_invitation());
        let s = r.levil(&mut log).unwrap();
        assert_eq!(s.event, LEVIL_ARCIELA);
        assert_eq!(r.mission(), BUDDING_PROSPECTS);
        let declined = s.otherwise.unwrap();
        assert_eq!(
            (declined.mission(), declined.status()),
            (ARCIELA_APPEARS_AGAIN, 1)
        );
        let mut d = declined;
        assert_eq!(d.levil(&mut log).unwrap().event, LEVIL_ARCIELA_AGAIN);
        assert_eq!(r.levil(&mut log).unwrap().event, LEVIL_BUDDING);
        // 2-1 needs Flavors of Our Lives at Prog 2 and its day.
        assert!(r.masad(5, &mut log).is_none());
        let mut r = Record::adoulin_seed(BUDDING_PROSPECTS).unwrap();
        assert_eq!(r.masad(5, &mut log).unwrap().event, MASAD_BUDDING);
        assert_eq!(r.levil(&mut log).unwrap().event, LEVIL_LIGHT);
        assert_eq!(r.levil(&mut log).unwrap().event, LEVIL_HEIRLOOM);
        assert_eq!(r.heirloom_area(&mut log).unwrap().event, HEIRLOOM_EVENT);
        assert_eq!(r.mission(), AN_AIMLESS_JOURNEY);
        assert!(r.heirloom_area(&mut log).is_none());
        let bytes = r.encode();
        assert_eq!((bytes[4], bytes[5]), (LIFE_ON_THE_FRONTIER, 0));
        let back = Record::decode(&bytes).unwrap();
        assert_eq!(back.with_extension(r.extension().unwrap()), r);
        // SOA1 itself refuses a later mission; the extension its damage.
        let mut later = bytes;
        later[4] = MEETING_OF_THE_MINDS;
        assert!(Record::decode(&later).is_err());
        let mut bad = r.extension().unwrap();
        bad[13] = 1;
        assert_eq!(back.with_extension(bad), back);
    }

    #[test]
    fn children_of_the_rune_completes_and_dances_with_luopans_stops_at_the_log() {
        let mut r = Record::default();
        let mut log = Vec::new();
        assert_eq!(r.octavien(29, &mut log).event, RUNE_DEFAULT);
        assert!(!r.wildflower(&mut log));
        assert_eq!(r.octavien(30, &mut log).event, RUNE_OFFER);
        assert_eq!(r.rune(), ACCEPTED);
        assert_eq!(r.octavien(30, &mut log).event, RUNE_REMINDER);
        assert!(r.wildflower(&mut log));
        assert!(!r.wildflower(&mut log));
        let s = r.octavien(30, &mut log);
        assert!(s.rune_reward && s.event == RUNE_ENHANCEMENT);
        assert_eq!(r.cotr(), COTR_REWARD_PENDING);
        // A full bag: 29 next time, still due.
        let s = r.octavien(30, &mut log);
        assert!(s.rune_reward && s.event == RUNE_REWARD_PENDING);
        r.rune_rewarded(&mut log);
        assert_eq!(r.rune(), COMPLETED);
        assert!(r.has(Key::JobGestureRuneFencer) && !r.has(Key::YahseWildflowerPetal));
        assert_eq!(r.octavien(30, &mut log).event, RUNE_DONE);

        assert!(r.sylvie(29, false, &mut log).is_none());
        assert_eq!(r.sylvie(30, false, &mut log).unwrap().event, LUOPANS_OFFER);
        assert_eq!(
            r.sylvie(30, false, &mut log).unwrap().event,
            LUOPANS_REMINDER
        );
        use crate::warp_network::Nation;
        assert!(!r.locus(KONSCHTAT_HIGHLANDS, Nation::SanDoria, &mut log));
        assert!(r.locus(LA_THEINE_PLATEAU, Nation::SanDoria, &mut log));
        assert!(!r.locus(LA_THEINE_PLATEAU, Nation::SanDoria, &mut log));
        assert!(r.has(Key::FistfulOfHomelandSoil));
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        // re817: the Petrified Log, the Locus rest and the completion.
        assert_eq!(
            r.sylvie(30, false, &mut log).unwrap().event,
            LUOPANS_REMINDER
        );
        assert!(!r.locus_wanted() && !r.warm());
        let t = r.sylvie(30, true, &mut log).unwrap();
        assert!(t.take_log && t.event == LUOPANS_TRADE);
        assert!(r.has(Key::Luopan) && !r.has(Key::FistfulOfHomelandSoil));
        assert_eq!(r.sylvie(30, true, &mut log).unwrap().event, LUOPANS_LUOPAN);
        assert!(r.locus_wanted() && r.warm() && !r.warm());
        let d = r.sylvie(30, false, &mut log).unwrap();
        assert!(d.luopans_reward && d.event == LUOPANS_DONE);
        r.luopans_rewarded(&mut log);
        assert_eq!(r.luopans(), COMPLETED);
        assert!(r.has(Key::JobGestureGeomancer) && !r.has(Key::Luopan));
        assert!(r.sylvie(30, true, &mut log).is_none());
        r.validate().unwrap();
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
    }

    #[test]
    fn waypoints_attune_once_and_the_record_refuses_unknown_values() {
        let mut r = Record::default();
        let mut log = Vec::new();
        assert!(r.attune(0, &mut log));
        assert!(!r.attune(0, &mut log));
        assert!(!r.attune(63, &mut log));
        assert!(r.attuned(0));
        assert!(!r.spend_kinetic(1));
        assert!(r.spend_kinetic(0));
        let mut b = r.encode();
        assert_eq!(&b[..4], b"SOA1");
        assert_eq!(Record::decode(&b).unwrap(), r);
        b[11] = 1;
        assert!(Record::decode(&b).is_err());
        b[11] = 0;
        // re817: Dances with Luopans may be completed; a state past it is not.
        b[8] = COMPLETED;
        assert!(Record::decode(&b).is_ok());
        b[8] = COMPLETED + 1;
        assert!(Record::decode(&b).is_err());
        b[8] = 0;
        b[4] = 2;
        assert!(Record::decode(&b).is_err());
        b[4] = 0;
        b[12..20].copy_from_slice(&(1u64 << 63).to_le_bytes());
        assert!(Record::decode(&b).is_err());
        assert_eq!(
            Record::decode(&[0; RECORD_SIZE]).unwrap(),
            Record::default()
        );
        let mut empty = [0; RECORD_SIZE];
        empty[..4].copy_from_slice(b"SOA1");
        assert!(Record::decode(&empty).is_err());
        assert_eq!(
            scenes().len(),
            // re835: 18 more (1-6 to 2-1-2, Flavors of Our Lives, 562); re839:
            // 6 more (2-2 to 2-2-2, Chalvava's two, Berghent's 87); re842: 6 more
            // (2-3 to 2-5-1); re847: 4 more (2-5-1's Yefafa and History,
            // Levil's 125 and 126); re855: 8 more (2-5-2 to 2-7); re861: 8 more (2-7-1 to 3-1-1);
            // re871: 26 more (5511, Rala Waterways [U]'s 1000, 3-1-2 to 3-3-5);
            // re907: 13 more (3-4-0 to 3-5-3); re911: 8 more (3-6-0 to 3-6-2);
            // 3-6-3's 2 (Cirdas Caverns [U]'s 1000, Cirdas Caverns' 30);
            // 3-6-4 to 4-3-1's 23 (`chapter_four::scenes`).
            if AREAS.iter().all(|z| crate::warp_network::carried(*z)) {
                137
            } else {
                0
            }
        );
    }

    /// re839: missions 2-2 to 2-2-2 and Flavors of Our Lives' Rala step;
    /// the re835 extension keeps what v118 reads (2-2, `Prog` 2), the rest
    /// rides in `.coalition`.
    #[test]
    fn missions_two_two_to_the_twin_world_trees_and_the_blightberry_ride_beside() {
        let mut r = Record::adoulin_seed(AN_AIMLESS_JOURNEY).unwrap();
        let mut log = Vec::new();
        assert_eq!(r.arrive(YORCIA_WEALD, &mut log), None);
        assert_eq!(
            r.cirdas_area(&mut log).map(|s| s.event),
            Some(CIRDAS_LOCUS_EVENT)
        );
        assert_eq!(r.mission(), ORTHARSYNE);
        assert_eq!(
            r.arrive(YORCIA_WEALD, &mut log).map(|s| s.event),
            Some(YORCIA_ARRIVAL)
        );
        assert_eq!(r.pellucid(0, &mut log), None);
        assert!(r.yorcia_locus().is_some());
        assert!(r.yorcia_locus().is_none());
        // Beside the save: the extension at 2-2 (v118's last), the rest in
        // `.coalition`; applied in that order they give the record back.
        let ext = r.extension().unwrap();
        assert_eq!(ext[0], AN_AIMLESS_JOURNEY);
        let side = r.coalition_extension().unwrap();
        assert_eq!(side[4], IN_THE_PRESENCE_OF_ROYALTY);
        let base = r.recorded().with_extension(ext);
        assert_eq!(base.mission(), AN_AIMLESS_JOURNEY);
        assert_eq!(base.with_coalition(side), r);
        let s = r.pellucid(100, &mut log).unwrap();
        assert_eq!((s.event, s.params[0]), (PELLUCID_EVENT, 263));
        assert_eq!(r.mission(), THE_TWIN_WORLD_TREES);
        assert!(r.validate().is_ok());
        // re842: 2-3 waits for its `Timer` (the next day), then 1503; Rala
        // Waterways' zone-in 342 (2-4-0); Yeggha Dolashi's 0 (2-4-1, the
        // next `Timer`); Levil's 127 until then, 123 (2-5-0); 2-5-1 current
        // (its library not served: Levil's 124).
        assert_eq!(r.mission_day(), 101);
        assert_eq!(r.twin_trees_area(100, &mut log), None);
        assert_eq!(
            r.levil_on(100, &mut log).map(|s| s.event),
            Some(LEVIL_RUMORS)
        );
        // Beside the save: the day rides in the `.coalition` story bytes,
        // applied after the desk sidecar.
        let side = r.coalition_extension().unwrap();
        let ext = r.extension().unwrap();
        let base = r.recorded().with_extension(ext).with_coalition(side);
        assert_eq!(base.mission_day(), 0);
        assert_eq!(base.with_mission_day(r.mission_day()), r);
        assert_eq!(
            r.twin_trees_area(101, &mut log).map(|s| s.event),
            Some(TWIN_TREES_EVENT)
        );
        assert_eq!((r.mission(), r.mission_day()), (HONOR_AND_AUDACITY, 0));
        assert_eq!(r.yeggha(101, &mut log), None);
        assert_eq!(
            r.arrive(RALA_WATERWAYS, &mut log).map(|s| s.event),
            Some(RALA_ARRIVAL)
        );
        assert_eq!(r.mission(), THE_WATERGARDEN_COLISEUM);
        assert_eq!(r.yeggha(102, &mut log).map(|s| s.event), Some(YEGGHA_EVENT));
        assert_eq!((r.mission(), r.mission_day()), (FRICTION_AND_FISSURES, 103));
        assert_eq!(
            r.levil_on(102, &mut log).map(|s| s.event),
            Some(LEVIL_RUMORS)
        );
        assert_eq!(
            r.levil_on(103, &mut log).map(|s| s.event),
            Some(LEVIL_FRICTION)
        );
        assert_eq!(r.mission(), THE_CELENNIA_MEMORIAL_LIBRARY);
        assert_eq!(
            r.levil_on(103, &mut log).map(|s| s.event),
            Some(LEVIL_LIBRARY)
        );
        assert!(r.validate().is_ok());
        // re847: The Celennia Memorial Library: Yefafa's 1 (284), History's
        // 1003 (status 1, kept in `.extras` only), Levil's 125 completes
        // 2-5-1 and 126 is 2-5-2's; `.coalition` holds 2-5-1 (v119's last).
        assert_eq!(r.later_story(), None);
        let y = r.yefafa().unwrap();
        assert_eq!((y.event, y.params[0]), (YEFAFA_EVENT, 284));
        let h = r.history().unwrap();
        assert_eq!((h.event, h.params[0], r.status), (HISTORY_EVENT, 1, 1));
        assert!(r.validate().is_ok());
        assert_eq!(r.later_story(), Some([THE_CELENNIA_MEMORIAL_LIBRARY, 1]));
        assert_eq!(
            r.coalition_extension().unwrap()[4],
            THE_CELENNIA_MEMORIAL_LIBRARY
        );
        let older = Record { status: 0, ..r };
        assert_eq!(older.with_later_story(r.later_story().unwrap()), r);
        assert_eq!(
            r.levil_on(104, &mut log).map(|s| s.event),
            Some(LEVIL_LIBRARY_DONE)
        );
        assert_eq!((r.mission(), r.status), (FOR_WHOM_DO_WE_TOIL, 0));
        assert!(r.yefafa().is_none() && r.history().is_none());
        assert_eq!(r.levil_on(104, &mut log).map(|s| s.event), Some(LEVIL_TOIL));
        assert_eq!(r.later_story(), Some([FOR_WHOM_DO_WE_TOIL, 0]));
        assert_eq!(
            r.coalition_extension().unwrap()[4],
            THE_CELENNIA_MEMORIAL_LIBRARY
        );
        assert_eq!(
            Record {
                mission: THE_CELENNIA_MEMORIAL_LIBRARY,
                ..r
            }
            .with_later_story([FOR_WHOM_DO_WE_TOIL, 0]),
            r
        );
        // Onto another mission, or an unknown one: refused.
        assert_eq!(older.with_later_story([200, 0]), older);
        // A day where no mission keeps one is refused.
        assert_eq!(r.with_mission_day(5), r);
        // v118's extension still holds 2-2 at status 0 for every later one.
        assert_eq!(r.extension().unwrap()[0], AN_AIMLESS_JOURNEY);
        // Flavors of Our Lives: Chalvava's 8, the Harvesting Point's
        // Blightberry, Berghent's 87 (300 bayld).
        let mut f = Record::adoulin_seed(BUDDING_PROSPECTS).unwrap();
        assert_eq!(f.flavors(), (ACCEPTED, 2));
        assert_eq!(f.harvest(), None);
        assert_eq!(
            f.chalvava(&mut Vec::new()).map(|s| s.event),
            Some(CHALVAVA_EVENT)
        );
        assert_eq!(
            f.chalvava(&mut Vec::new()).map(|s| s.event),
            Some(CHALVAVA_AGAIN)
        );
        let ext = f.extension().unwrap();
        assert_eq!(ext[3], 2);
        let side = f.coalition_extension().unwrap();
        assert_eq!(f.recorded().with_extension(ext).with_coalition(side), f);
        assert!(f.harvest().is_some());
        assert_eq!(f.chalvava(&mut Vec::new()), None);
        let bayld = f.bayld();
        // re842: and the 500 EXP the authority awards (re846: the title
        // is the authority's, `crate::titles`).
        let done = f.berghent(&mut log).unwrap();
        assert_eq!((done.event, done.exp), (FLAVORS_DONE, FLAVORS_EXP));
        assert_eq!(f.flavors(), (COMPLETED, 0));
        assert_eq!(f.bayld(), bayld + FLAVORS_BAYLD);
        assert!(f.validate().is_ok());
    }

    /// re855: 2-5-2 to 2-7: Rala Waterways' zone-in 356, Sluice Gate #6's
    /// 343 (the password taken as entered), Ploh Trishbahk's 1505 and
    /// 1506, Chalvava's 344 (its answer read back) and 360, Sluice Gate
    /// #6's 352; 2-7-1 is current. `.extras`' story bytes keep 2-5-2 at
    /// status 0 (what v120/v121 read), the later-story entry the rest.
    #[test]
    fn missions_two_five_two_to_two_seven_ride_in_the_later_story_entry() {
        let mut log = Vec::new();
        let mut r = Record::adoulin_seed(FOR_WHOM_DO_WE_TOIL).unwrap();
        assert_eq!(r.latest_story(), None);
        assert_eq!(r.later_story(), Some([FOR_WHOM_DO_WE_TOIL, 0]));
        assert!(r.sluice_gate(&mut log).is_none());
        assert_eq!(
            r.arrive(RALA_WATERWAYS, &mut log).map(|s| s.event),
            Some(TOIL_ARRIVAL)
        );
        assert_eq!((r.mission(), r.status()), (FOR_WHOM_DO_WE_TOIL, 1));
        assert!(r.arrive(RALA_WATERWAYS, &mut log).is_none());
        r.validate().unwrap();
        assert_eq!(r.later_story(), Some([LAST_EXTRAS, 0]));
        assert_eq!(r.latest_story(), Some([FOR_WHOM_DO_WE_TOIL, 1]));
        let older = Record { status: 0, ..r };
        assert_eq!(older.with_latest_story(r.latest_story().unwrap()), r);
        assert_eq!(r.levil_on(104, &mut log).map(|s| s.event), Some(LEVIL_TOIL));
        assert_eq!(
            r.sluice_gate(&mut log).map(|s| s.event),
            Some(SLUICE_PASSWORD)
        );
        assert_eq!(r.mission(), AIMING_FOR_YGNAS);
        assert!(log.contains(&Event::Note(SEDITIOUS_PLANS)));
        assert_eq!(r.mission_key_items(), ["Note Detailing Seditious Plans"]);
        assert_eq!(r.levil_on(104, &mut log).map(|s| s.event), Some(LEVIL_TOIL));
        let s = r.ploh_trishbahk(10, &mut log).unwrap();
        assert_eq!((s.event, s.params[0]), (PLOH_YGNAS, 257));
        assert_eq!(r.mission(), CALAMITY_IN_THE_KITCHEN);
        // 344: option 1 completes it; another answer leaves status 1, and
        // 345 asks again.
        let s = r.chalvava(&mut log).unwrap();
        assert_eq!((s.event, s.params[0]), (CHALVAVA_CALAMITY, 258));
        let otherwise = s.otherwise.unwrap();
        assert_eq!(
            (otherwise.mission(), otherwise.status()),
            (CALAMITY_IN_THE_KITCHEN, 1)
        );
        otherwise.validate().unwrap();
        let mut again = otherwise;
        assert_eq!(
            again.chalvava(&mut Vec::new()).map(|s| s.event),
            Some(CHALVAVA_CALAMITY_AGAIN)
        );
        assert_eq!(r.mission(), ARCIELAS_PROMISE);
        assert!(log.contains(&Event::Note(ADOULINIAN_TOMATOES)));
        assert_eq!(
            r.chalvava(&mut log).map(|s| s.event),
            Some(CHALVAVA_PROMISE)
        );
        assert_eq!(r.mission(), ARCIELAS_PROMISE);
        let s = r.ploh_trishbahk(10, &mut log).unwrap();
        assert_eq!((s.event, s.params), (PLOH_PROMISE, PLOH_PROMISE_PARAMS));
        assert_eq!(r.mission(), PREDATORS_AND_PREY);
        assert_eq!(r.levil_on(104, &mut log).map(|s| s.event), Some(LEVIL_TOIL));
        assert_eq!(
            r.sluice_gate(&mut log).map(|s| s.event),
            Some(SLUICE_PREDATORS)
        );
        assert_eq!(r.mission(), BEHIND_THE_SLUICES);
        assert_eq!(mission_name(BEHIND_THE_SLUICES), Some("Behind the Sluices"));
        assert!(r.sluice_gate(&mut log).is_none());
        assert_eq!(
            r.mission_key_items(),
            [
                "Note Detailing Seditious Plans",
                "Box of Adoulinian Tomatoes"
            ]
        );
        r.validate().unwrap();
        // What the older readers hold: `.missions` 2-2, `.coalition` 2-5-1,
        // `.extras`' story bytes 2-5-2 at status 0; the entry back onto
        // exactly that.
        assert_eq!(r.extension().unwrap()[0], AN_AIMLESS_JOURNEY);
        assert_eq!(
            r.coalition_extension().unwrap()[4],
            THE_CELENNIA_MEMORIAL_LIBRARY
        );
        assert_eq!(r.later_story(), Some([LAST_EXTRAS, 0]));
        let older = Record {
            mission: LAST_EXTRAS,
            status: 0,
            ..r
        };
        assert_eq!(
            Record {
                mission: THE_CELENNIA_MEMORIAL_LIBRARY,
                ..older
            }
            .with_later_story(r.later_story().unwrap()),
            older
        );
        assert_eq!(older.with_latest_story(r.latest_story().unwrap()), r);
        // Onto another mission, back to 2-5-2 at status 0, or an unknown
        // mission: refused.
        let other = Record {
            mission: THE_CELENNIA_MEMORIAL_LIBRARY,
            ..older
        };
        assert_eq!(other.with_latest_story([BEHIND_THE_SLUICES, 0]), other);
        assert_eq!(older.with_latest_story([FOR_WHOM_DO_WE_TOIL, 0]), older);
        assert_eq!(older.with_latest_story([200, 0]), older);
        assert_eq!(older.with_latest_story([AIMING_FOR_YGNAS, 1]), older);
        let scenes = scenes();
        for e in [TOIL_ARRIVAL, SLUICE_PASSWORD, SLUICE_PREDATORS] {
            assert!(scenes.contains(&(RALA_WATERWAYS, e, [0; 8])));
        }
        assert!(scenes.contains(&(EASTERN_ADOULIN, PLOH_PROMISE, PLOH_PROMISE_PARAMS)));
        assert!(later_actor(RALA_WATERWAYS, SLUICE_GATE));
    }

    /// re861: 2-7-1 to 3-1-1: the crank, 359/361 (its answer), the
    /// Antiquated Sluice Gate's 5511 (the crank spent, the battle opened),
    /// the battle's win and 353, 1507 and 2-7-3's `Timer`, Levil's 129
    /// (its answer) or 126, 130 and 1509; past 2-7-1 at status 0 the story
    /// rides in the later-story entry's deeper bytes, the entry itself
    /// holding what v122/v123 read.
    #[test]
    fn missions_two_seven_one_to_three_one_one_ride_in_the_deeper_story() {
        let mut log = Vec::new();
        let mut r = Record::adoulin_seed(BEHIND_THE_SLUICES).unwrap();
        assert_eq!(r.latest_story(), Some([BEHIND_THE_SLUICES, 0]));
        assert_eq!(r.deepest_story(), None);
        // Without the crank: the gate's page; nothing at the old gate.
        assert!(!r.crank());
        assert_eq!(r.sluice_page(), Some(text::PERHAPS_THE_WISEST));
        assert!(r.antiquated_gate(&mut log).is_none());
        assert_eq!(r.storage_container(&mut log), Some(GOT_CRANK));
        assert!(r.crank() && r.storage_container(&mut log).is_none());
        assert_eq!(r.mission_key_items().last(), Some(&CRANK));
        r.validate().unwrap();
        assert_eq!(r.deepest_story(), Some([BEHIND_THE_SLUICES, 0, 1, 0, 0]));
        assert_eq!(r.latest_story(), Some([LAST_LATER, 0]));
        assert_eq!(r.sluice_page(), None);
        let s = r.sluice_gate(&mut log).unwrap();
        assert_eq!((s.event, s.params), (SLUICE_CRANKED, SLUICE_CRANKED_PARAMS));
        assert_eq!(r.status(), 1);
        // 361: answer 1 makes status 2; another keeps the record before.
        let s = r.sluice_gate(&mut log).unwrap();
        assert_eq!(s.event, SLUICE_ENTER);
        assert_eq!(s.otherwise.unwrap().status(), 1);
        assert_eq!(r.status(), 2);
        assert!(!r.sluice_battle_wanted());
        let s = r.antiquated_gate(&mut log).unwrap();
        // re871: the instance menu is played (its updates served).
        assert_eq!(
            (s.event, s.params),
            (SLUICE_INSTANCE, SLUICE_INSTANCE_PARAMS)
        );
        assert!(s.sluice_entry.unwrap().crank() && !r.crank());
        assert!(log.contains(&Event::Note(LOST_CRANK)));
        assert!(r.sluice_battle_wanted());
        r.validate().unwrap();
        // ENGINE: a lost battle; the container hands the crank over again.
        let mut retry = r;
        assert_eq!(retry.storage_container(&mut log), Some(GOT_CRANK));
        assert!(retry.antiquated_gate(&mut log).is_some());
        assert!(r.sluice_battle_won() && !r.sluice_battle_won());
        assert_eq!(r.status(), 3);
        assert!(r.storage_container(&mut log).is_none());
        let s = r.arrive(RALA_WATERWAYS, &mut log).unwrap();
        assert_eq!(s.event, SLUICE_RETURN);
        assert_eq!(r.mission(), THE_LEAFKIN_MONARCH);
        assert!(log.contains(&Event::Mission(BEHIND_THE_SLUICES)));
        // Past 2-7-1 the gate plays 361.
        assert_eq!(r.sluice_gate(&mut log).map(|s| s.event), Some(SLUICE_ENTER));
        // 2-7-2: the castle gate's area on day 500; 2-7-3's Timer is 501.
        assert!(r.airship_area(&mut log).is_none());
        let s = r.castle_gate_area(500, &mut log).unwrap();
        assert_eq!(s.event, LEAFKIN_EVENT);
        assert_eq!(r.mission(), YGGDRASIL);
        assert!(r.castle_gate_area(500, &mut log).is_none());
        r.validate().unwrap();
        assert_eq!(r.mission_day(), 0, "not kept in .coalition");
        assert_eq!(r.deepest_story(), Some([YGGDRASIL, 0, 0, 245, 1]));
        // Levil: 126 (238) on day 500; 129 (268, 0) on 501.
        let s = r.levil_on(500, &mut log).unwrap();
        assert_eq!((s.event, s.params[0]), (LEVIL_YGGDRASIL_WAIT, 238));
        let s = r.levil_on(501, &mut log).unwrap();
        assert_eq!(
            (s.event, s.params[0], s.params[1]),
            (LEVIL_YGGDRASIL, 268, 0)
        );
        let declined = s.otherwise.unwrap();
        assert_eq!((declined.mission(), declined.status()), (YGGDRASIL, 1));
        declined.validate().unwrap();
        let mut again = declined;
        assert_eq!(again.levil_on(501, &mut log).unwrap().params[1], 1);
        assert_eq!(r.mission(), RETURN_OF_THE_EXORCIST);
        assert_eq!(
            r.levil_on(501, &mut log).map(|s| s.event),
            Some(LEVIL_EXORCIST)
        );
        assert!(r.castle_gate_area(501, &mut log).is_none());
        let s = r.airship_area(&mut log).unwrap();
        assert_eq!((s.event, s.params), (EXORCIST_EVENT, EXORCIST_PARAMS));
        assert_eq!(r.mission(), THE_MERCILESS_ONE);
        let s = r.castle_gate_area(501, &mut log).unwrap();
        assert_eq!(s.event, MERCILESS_EVENT);
        assert_eq!(r.mission(), A_CURSE_FROM_THE_PAST);
        assert_eq!(
            mission_name(A_CURSE_FROM_THE_PAST),
            Some("A Curse from the Past")
        );
        r.validate().unwrap();
        // The layers: every older reader's cap, and back.
        assert_eq!(r.later_story(), Some([LAST_EXTRAS, 0]));
        assert_eq!(r.latest_story(), Some([LAST_LATER, 0]));
        let deep = r.deepest_story().unwrap();
        assert_eq!(deep, [A_CURSE_FROM_THE_PAST, 0, 0, 0, 0]);
        let v123 = Record {
            mission: LAST_LATER,
            status: 0,
            ..r
        };
        assert_eq!(v123.deepest_story(), None);
        assert_eq!(v123.with_deepest_story(deep), r);
        // A day only at 2-7-3, a crank only on 2-7-1, an unknown mission,
        // or onto another state: refused.
        assert_eq!(
            v123.with_deepest_story([RETURN_OF_THE_EXORCIST, 0, 0, 1, 0]),
            v123
        );
        assert_eq!(v123.with_deepest_story([YGGDRASIL, 0, 1, 0, 0]), v123);
        assert_eq!(v123.with_deepest_story([36, 0, 0, 0, 0]), v123);
        assert_eq!(
            v123.with_deepest_story([BEHIND_THE_SLUICES, 4, 0, 0, 0]),
            v123
        );
        let cranked = Record {
            xflags3: CRANK_HELD,
            ..v123
        };
        assert_eq!(cranked.with_deepest_story(deep), cranked);
        // Yggdrasil's day comes back from the deeper bytes.
        let ygg = Record {
            mission: YGGDRASIL,
            mday: 501,
            ..v123
        };
        assert_eq!(v123.with_deepest_story(ygg.deepest_story().unwrap()), ygg);
        let scenes = scenes();
        for e in [SLUICE_CRANKED, SLUICE_ENTER, SLUICE_RETURN] {
            assert!(scenes.iter().any(|s| (s.0, s.1) == (RALA_WATERWAYS, e)));
        }
        for e in [LEAFKIN_EVENT, MERCILESS_EVENT] {
            assert!(scenes.iter().any(|s| (s.0, s.1) == (EASTERN_ADOULIN, e)));
        }
        for e in [LEVIL_YGGDRASIL, EXORCIST_EVENT, LEVIL_EXORCIST] {
            assert!(scenes.iter().any(|s| (s.0, s.1) == (WESTERN_ADOULIN, e)));
        }
        assert!(later_actor(RALA_WATERWAYS, STORAGE_CONTAINER));
        assert!(later_actor(RALA_WATERWAYS, ANTIQUATED_SLUICE_GATE));
    }

    /// re855: the served steps of 2-5-2 to 2-7 and WotG mission 17 are
    /// LandSandBoat's rows of `content/lsb/story-steps.tsv`.
    #[test]
    fn story_steps_table_matches_the_served_constants() {
        let rows: Vec<Vec<&str>> = include_str!("../content/lsb/story-steps.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.split('\t').collect())
            .collect();
        // re861: and WotG 18-20, 2-7-1 to 3-1-1. re871: 2-7-1's instance and
        // 3-1-2 to 3-3-5. re907: 3-4-0 to 3-6-0. re911: 3-6-1 to 3-6-3.
        // And 3-6-4 to 4-2-4's 24.
        assert_eq!(rows.len(), 116);
        let id = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
        for (at, r) in rows.iter().enumerate() {
            assert_eq!(r.len(), 11, "{r:?}");
            // re871: a later row of the same log, mission, actor and event
            // supersedes it.
            if rows[at + 1..]
                .iter()
                .any(|l| (l[0], l[1], l[3], l[5]) == (r[0], r[1], r[3], r[5]))
            {
                continue;
            }
            if r[0] == "soa"
                && (chapter_four::tests::story_row(r) || chapter_three::tests::story_row(r))
            {
                continue;
            }
            let mission: u8 = r[1].parse().unwrap();
            let zone: u16 = r[2].parse().unwrap();
            let event: u16 = if r[5] == "-" {
                0
            } else {
                r[5].parse().unwrap()
            };
            let params: Vec<i32> = r[6].split(',').filter_map(|p| p.parse().ok()).collect();
            if r[0] == "wotg" {
                use crate::wotg;
                let owned = (r[4] != "-").then(|| id(r[4]));
                match (mission, r[3]) {
                    (wotg::NORTHLAND_EXPOSURE, _) => assert_eq!(
                        (zone, event, r[8].parse::<u8>().unwrap(), r[9]),
                        (
                            wotg::BEAUCEDINE_GLACIER_S,
                            wotg::NORTHLAND_EVENT,
                            wotg::TRAITOR_IN_THE_MIDST,
                            wotg::SHADOW_BUG
                        )
                    ),
                    // re861: the pawprints (LandSandBoat's suffix n: its
                    // owned row, its event n + 5 or the finale).
                    (wotg::TRAITOR_IN_THE_MIDST | wotg::BETRAYAL_AT_BEAUCEDINE, name)
                        if name.starts_with("Regal_Pawprints_") =>
                    {
                        let n: u8 = name["Regal_Pawprints_".len()..].parse().unwrap();
                        assert_eq!(wotg::Progress::pawprint_number(owned.unwrap()), Some(n));
                        match event {
                            8..=12 => {
                                assert_eq!(event, wotg::PAWPRINT_EVENT_BASE + u16::from(n));
                                assert_eq!(r[7].parse::<i32>().unwrap(), wotg::PAWPRINT_WINS);
                            }
                            wotg::PAWPRINTS_FINALE => {
                                assert_eq!(params, wotg::PAWPRINTS_FINALE_PARAMS);
                                assert_eq!(
                                    r[8].parse::<u8>().unwrap(),
                                    wotg::BETRAYAL_AT_BEAUCEDINE
                                );
                            }
                            wotg::BETRAYAL_EVENT => assert_eq!(params, wotg::BETRAYAL_PARAMS),
                            wotg::BETRAYAL_AFTER => {
                                assert_eq!(params, wotg::BETRAYAL_AFTER_PARAMS);
                                assert!(r[10].contains("-15.036 -40.355 -219.202 189"));
                                assert_eq!(wotg::BETRAYAL_REENTRY.at, [-15.036, -40.355, -219.202]);
                            }
                            0 => assert!(r[10].contains("17334540")),
                            other => panic!("unserved pawprint event {other}"),
                        }
                    }
                    (wotg::BETRAYAL_AT_BEAUCEDINE, "zone-in") => {
                        assert_eq!(event, wotg::BETRAYAL_DONE);
                        assert_eq!(r[8].parse::<u8>().unwrap(), wotg::ON_THIN_ICE);
                    }
                    (wotg::ON_THIN_ICE, "Raustigne") => {
                        assert_eq!(
                            (owned, event),
                            (Some(wotg::RAUSTIGNE), wotg::THIN_ICE_EVENT)
                        );
                        assert_eq!(r[8].parse::<u8>().unwrap(), wotg::PROOF_OF_VALOR);
                    }
                    other => panic!("unserved wotg row {other:?}"),
                }
                continue;
            }
            assert!(MISSIONS.contains(&mission));
            let owned = (r[4] != "-").then(|| id(r[4]));
            let expect = match (r[3], event) {
                ("zone-in", TOIL_ARRIVAL) => (FOR_WHOM_DO_WE_TOIL, RALA_WATERWAYS, None),
                ("Sluice_Gate_6", SLUICE_PASSWORD) => {
                    (FOR_WHOM_DO_WE_TOIL, RALA_WATERWAYS, Some(SLUICE_GATE))
                }
                ("Sluice_Gate_6", SLUICE_PREDATORS) => {
                    (PREDATORS_AND_PREY, RALA_WATERWAYS, Some(SLUICE_GATE))
                }
                ("Levil", LEVIL_TOIL) => (mission, WESTERN_ADOULIN, Some(LEVIL)),
                ("Ploh_Trishbahk", PLOH_YGNAS) => {
                    (AIMING_FOR_YGNAS, EASTERN_ADOULIN, Some(PLOH_TRISHBAHK))
                }
                ("Ploh_Trishbahk", PLOH_PROMISE) => {
                    assert_eq!(r[6], "257,23,2964");
                    assert_eq!(PLOH_PROMISE_PARAMS[..3], [257, 23, 2964]);
                    (ARCIELAS_PROMISE, EASTERN_ADOULIN, Some(PLOH_TRISHBAHK))
                }
                ("Chalvava", CHALVAVA_CALAMITY | CHALVAVA_CALAMITY_AGAIN) => {
                    assert_eq!(r[7].parse::<i32>().unwrap(), ACCEPTS);
                    (CALAMITY_IN_THE_KITCHEN, RALA_WATERWAYS, Some(CHALVAVA))
                }
                ("Chalvava", CHALVAVA_PROMISE) => {
                    (ARCIELAS_PROMISE, RALA_WATERWAYS, Some(CHALVAVA))
                }
                // re861.
                ("Storage_Container", 0) => {
                    assert_eq!(r[9], CRANK);
                    (BEHIND_THE_SLUICES, RALA_WATERWAYS, Some(STORAGE_CONTAINER))
                }
                ("Sluice_Gate_6", 0 | SLUICE_CRANKED | SLUICE_ENTER) => {
                    if event == SLUICE_CRANKED {
                        assert_eq!(params, SLUICE_CRANKED_PARAMS[..2]);
                    }
                    (BEHIND_THE_SLUICES, RALA_WATERWAYS, Some(SLUICE_GATE))
                }
                ("zone-in", SLUICE_RETURN) => (BEHIND_THE_SLUICES, RALA_WATERWAYS, None),
                ("trigger-area-1", LEAFKIN_EVENT) => (THE_LEAFKIN_MONARCH, EASTERN_ADOULIN, None),
                ("trigger-area-1", MERCILESS_EVENT) => (THE_MERCILESS_ONE, EASTERN_ADOULIN, None),
                ("trigger-area-1", EXORCIST_EVENT) => {
                    assert_eq!(params, EXORCIST_PARAMS[..3]);
                    (RETURN_OF_THE_EXORCIST, WESTERN_ADOULIN, None)
                }
                ("Levil", LEVIL_YGGDRASIL) => (YGGDRASIL, WESTERN_ADOULIN, Some(LEVIL)),
                ("Levil", LEVIL_EXORCIST) => (mission, WESTERN_ADOULIN, Some(LEVIL)),
                other => panic!("unserved row {other:?}"),
            };
            assert_eq!((mission, zone, owned), expect, "{r:?}");
            if r[8] != "-" {
                let next: u8 = r[8].parse().unwrap();
                let at = MISSIONS.iter().position(|m| *m == mission).unwrap();
                assert!(next == mission || MISSIONS[at + 1] == next, "{r:?}");
            }
        }
        assert!(SEDITIOUS_PLANS.contains("Note Detailing Seditious Plans"));
        assert!(ADOULINIAN_TOMATOES.contains("Box of Adoulinian Tomatoes"));
    }
}
