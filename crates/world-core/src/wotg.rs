//! re797: Wings of the Goddess progress (the WTG1 record): the current
//! mission and the Cavernous Maws the character has registered.
//!
//! Retail opens the line at a Cavernous Maw of Batallia Downs, Rolanberry
//! Fields or Sauromugue Champaign: mission 1, "Cavernous Maws", plays the
//! maw's "new" event, hands over the Pure White Feather (the [S] unlock,
//! `zone_access`) and carries the character to one of the three maws' [S]
//! twins at random, which registers that maw. A registered maw carries a
//! character between today's zone and its [S] twin; a past maw registers
//! itself when it is first used (LandSandBoat's `maws` global and its
//! mission 1 script, read as a reference; the ids, bit slots and
//! destinations are its data, `content/lsb/maws.tsv`).
//!
//! The record holds what the key items cannot: the current mission and the
//! registered maws (LandSandBoat's PAST_MAW teleport bits, 0-8). A character
//! that holds the feather from before re797 (re750's stand-in unlock) has
//! done mission 1: without a record its current mission is mission 2,
//! "Back to the Beginning", and it has no maw registered. The record is
//! saved only once a maw is registered or a later mission is reached
//! (save159); every other save keeps its exact older bytes.
//!
//! re800: missions 2 and 3 (LandSandBoat's mission scripts read as a
//! reference; the event ids and parameters are its data, checked against
//! the owned event banks). Mission 2, "Back to the Beginning", is the
//! mission maws' (Batallia, Rolanberry, Sauromugue and their [S] twins)
//! owned event 501 (today) or 701 ([S]) with the maw's bit and 1; it
//! registers that maw and makes mission 3 current. Mission 3, "Cait Sith",
//! is Southern San d'Oria [S]'s owned arrival event 67, played when the
//! character arrives there from East Ronfaure [S]; it makes mission 4, "The
//! Queen of the Dance", current (not yet served). The record layout is
//! unchanged: missions 3 and 4 are new values of its mission byte (save159
//! still; builds before re800 refuse them).
//!
//! re802 (user decision 2026-11-21, binding): the retail gate is enforced.
//! Mission 2 completes only once one of the second Crystal War nation
//! quests is complete (Claws of the Griffon, Fires of Discontent or The
//! Tigress Strikes, [`crate::crystal_war::MISSION_TWO_GATE`]); until then a
//! mission maw does what any maw does (its warp event when registered, its
//! add event or nothing otherwise), as LandSandBoat's mission section,
//! inactive, leaves it to `xi.maws.onTrigger`. re800's stand-in
//! (`NATION_QUESTS_SERVED = false`) is gone. Mission 4 will wait likewise
//! ([`Progress::mission_four_ready`]). The Crystal War quest log rides in
//! the progress ([`Progress::quests`]). A character that reached mission 3
//! or 4 under re800's stand-in keeps it (missions never go back).
//!
//! re813: missions 4 and 5 (LandSandBoat's mission scripts read as a
//! reference; event ids and parameters are its data, every event found in
//! the owned banks). Mission 4, "The Queen of the Dance", past its gate
//! (one of Wrath of the Griffon, Burden of Suspicion and A Manifest
//! Problem): the Lion Springs door of Southern San d'Oria [S] (68: status
//! 1; 69 while the ticket is missing), Turlough in Upper Jeuno (10172: the
//! Mayakov Show Ticket, status 2), the door again (70: status 3 and a
//! same-area re-entry, retail's `setPos` into the same zone,
//! `crate::reentry`), the re-entry's arrival event 152 (status 4 and
//! another re-entry) and the next one's 153, which completes it (the ticket
//! is taken). Mission 5, "While the Cat is Away", is East Ronfaure [S]'s
//! owned arrival event 7 from Southern San d'Oria [S]; it makes mission 6,
//! "A Timeswept Butterfly", current (its La Vaule [S] is not baked). The
//! mission status rides in the WTG1 record's byte 9 (reserved and zero
//! before re813, so older builds refuse it, as they refuse missions past
//! 4); the ticket is the status (held at 2-4), never a separate bit.
//!
//! re814: missions 6 and 7 in La Vaule [S] (LandSandBoat's mission scripts
//! and its `purple_the_new_black` battlefield read as a reference; every
//! event in the owned bank of La Vaule [S]). Mission 6, "A Timeswept
//! Butterfly", is La Vaule [S]'s owned arrival event 1 from Jugner Forest
//! [S]. Mission 7, "Purple, the New Black": the Reinforced Gateway (`_2d1`,
//! an undrawn marker) plays 2 (status 1); then the battlefield: the gateway
//! plays the owned battlefield menu 32000 and the character enters arena 1
//! (a same-area re-entry, [`ARENA_ENTRY`]), where Galarhigg (a quest
//! monster, `crate::quest_spawns`) is called up; his defeat within the 30
//! minutes plays 32001 (status 2) and LandSandBoat's `setPos` back into the
//! zone, whose arrival plays 6 and completes the mission; mission 8, "In
//! the Name of the Father", becomes current. The battlefield itself
//! ([`Field`]) is session state (never saved): a save or a departure ends
//! it, and the arena's own gateway (`_2d3`) leads out at any time (32003).
//! Mission 8 waits for a fourth nation quest
//! ([`crate::crystal_war::MISSION_EIGHT_GATE`]), none of which the engine
//! can complete (Fire in the Hole and A Feast for Gnats have no served
//! chain; In a Haze of Glory needs Perils of the Griffon, which stops at an
//! event the owned Jugner Forest [S] bank lacks), so the Lion Springs door
//! does nothing for it (retail's gate kept). Missions 6-8 are new values of
//! the mission byte and mission 7's status 0-2 rides in byte 9 (older
//! builds refuse both).
//!
//! re835: missions 8-13 behind mission 8's gate (LandSandBoat's mission
//! scripts as a reference; every event in the owned banks): the Lion
//! Springs door's 85 (8); Raustigne's 86, the Elegant Footprints' quiz 2
//! (started with its update reply, the chosen item) and, after a zone and
//! with that item, 3 (9); Amaura's 935-941, the Humus-rich Earths of Jugner
//! Forest [S] and today's Jugner Forest, Cernunnos (a quest monster) and
//! the day's wait (10); Raustigne's 87 (11); Radford and Velda-Galda (12);
//! the Bulwark Gate's 5 (13). Mission 14 is then current (its Underpass
//! Hatch leads into the Everbloom Hollow instance, not served). The gate
//! stays closed in play (no served chain completes a fourth nation quest).
//! WTG1 itself never holds a mission past 8: a later one is recorded as
//! mission 8 at status 0 and the progress rides beside the save
//! ([`Progress::extension`], `world_host::mission_progress`), so v116 and
//! earlier read the record unchanged.
//!
//! re842: mission 8's gate opens in play (In a Haze of Glory and Light in
//! the Darkness are served, `crate::crystal_war`). Mission 14, "A Nation on
//! the Brink" (LandSandBoat's mission script): Batallia Downs [S]'s
//! Underpass Hatch plays 3 (status 1) and leads into Everbloom Hollow,
//! whose battle (`crate::instance_battles`, ENGINE-AUTHORED: LandSandBoat
//! has no instance, its event 10000 is not in the owned bank) won makes
//! status 2; the arrivals in Batallia Downs [S] then play 4, 20 and 21 (each
//! with LandSandBoat's `setPos` re-entry, statuses 3-5) and 22, which
//! completes it (re846: the Jeunoan Flag is given and kept beside the
//! save, `world_host::extras`; the title is earned, `crate::titles`). Mission 15, "Crossroads of Time", is then
//! current; its gate (Honor Under Fire, Bonds That Never Die or The
//! Forbidden Path) is not served. WTG1 and the re835 extension never hold
//! more than v118 reads: mission 14 past status 0 or a later mission rides
//! in the `.coalition` sidecar ([`Progress::story`]) and is recorded beside
//! the save as mission 14 at status 0.
//!
//! re855: mission 17, "Northland Exposure": any arrival in Beaucedine
//! Glacier [S] (136, baked) plays 13 and completes it with the Shadow Bug;
//! mission 18, "Traitor in the Midst", is current (its Regal Pawprints are
//! not served). `.extras`' story bytes keep mission 17 at status 0 for
//! v120/v121; mission 18 rides in its later-story entry
//! ([`Progress::latest_story`], `world_host::extras`).
//!
//! re861: missions 18-20 (LandSandBoat's mission scripts; every event in
//! the owned banks, `content/lsb/story-steps.tsv`). Mission 18, "Traitor in
//! the Midst": the Regal Pawprints of Beaucedine Glacier [S] (undrawn
//! markers at their owned rows) play the five Cait Sith minigames, 8-12;
//! each is the owned event's own game, played in the engine's event player
//! (its menus answered by the player while the event's other threads run),
//! and a win is its answer 1 read back ([`Pawprint`]) when the event ran
//! at least LandSandBoat's `requiredTime` (20 s for pawprints 3-5, none for
//! 6 and 7; **ENGINE**: the engine times the whole event, start to end, as
//! it does not observe the event update that starts LandSandBoat's
//! `Timer`). The five won (status 31), the first pawprint plays 14 and
//! completes it. Mission 19, "Betrayal at Beaucedine": the second pawprint
//! plays 15 (status 1), then calls up Count Halphas (a quest monster,
//! LandSandBoat's scripted spawn and look; level **ENGINE**, LandSandBoat's
//! row is level 1); his defeat makes status 2; the pawprint then plays 16
//! (status 3) and LandSandBoat's `setPos` re-entry, whose arrival plays 30
//! and completes it. Mission 20, "On Thin Ice": Raustigne's 147. Mission
//! 21, "Proof of Valor", is current (not served: its twenty signatures).
//! `.extras`' later-story entry keeps mission 18 at status 0 for v122/v123
//! and the rest in its deeper bytes ([`Progress::deepest_story`]).
use crate::crystal_war::Log;
use crate::key_items::{KeyItem, KeyItems};

/// WotG mission ids (LandSandBoat's `xi.mission.id.wotg`; the mission log
/// area is 5).
pub const CAVERNOUS_MAWS: u8 = 0;
pub const BACK_TO_THE_BEGINNING: u8 = 1;
/// re800.
pub const CAIT_SITH: u8 = 2;
pub const THE_QUEEN_OF_THE_DANCE: u8 = 3;
/// re813.
pub const WHILE_THE_CAT_IS_AWAY: u8 = 4;
pub const A_TIMESWEPT_BUTTERFLY: u8 = 5;
/// re814.
pub const PURPLE_THE_NEW_BLACK: u8 = 6;
pub const IN_THE_NAME_OF_THE_FATHER: u8 = 7;
/// re835.
pub const DANCERS_IN_DISTRESS: u8 = 8;
pub const DAUGHTER_OF_A_KNIGHT: u8 = 9;
pub const A_SPOONFUL_OF_SUGAR: u8 = 10;
pub const AFFAIRS_OF_STATE: u8 = 11;
pub const BORNE_BY_THE_WIND: u8 = 12;
pub const A_NATION_ON_THE_BRINK: u8 = 13;
/// re842.
pub const CROSSROADS_OF_TIME: u8 = 14;
/// re847: mission 16 (Lion Springs' 146) and 17 (Beaucedine Glacier [S]'s
/// zone-in 13; re855: served, the area baked).
pub const SANDSWEPT_MEMORIES: u8 = 15;
pub const NORTHLAND_EXPOSURE: u8 = 16;
/// re855: mission 18 (its Regal Pawprints are not served: 18 stays
/// current).
pub const TRAITOR_IN_THE_MIDST: u8 = 17;
/// re861: missions 19-21 (LandSandBoat's `xi.mission.id.wotg`).
pub const BETRAYAL_AT_BEAUCEDINE: u8 = 18;
pub const ON_THIN_ICE: u8 = 19;
pub const PROOF_OF_VALOR: u8 = 20;
/// re870: missions 22-31 (LandSandBoat's `xi.mission.id.wotg`; the steps
/// in [`valor`]).
pub const A_SANGUINARY_PRELUDE: u8 = 21;
pub const DUNGEONS_AND_DANCERS: u8 = 22;
pub const DISTORTER_OF_TIME: u8 = 23;
pub const THE_WILL_OF_THE_WORLD: u8 = 24;
pub const FATE_IN_HAZE: u8 = 25;
pub const THE_SCENT_OF_BATTLE: u8 = 26;
pub const ANOTHER_WORLD: u8 = 27;
pub const A_HAWK_IN_REPOSE: u8 = 28;
pub const THE_BATTLE_OF_XARCABARD: u8 = 29;
pub const PRELUDE_TO_A_STORM: u8 = 30;
/// re870: the last mission (at status 0, its variables zero) v124/v125's
/// deeper story bytes hold: a later one, or this one with any petition
/// progress, is kept there as this one at status 0, and in full in
/// `.extras`' wings entry ([`Progress::wings_story`]).
pub const LAST_DEEPER: u8 = PROOF_OF_VALOR;
mod valor;
pub use valor::*;
/// re906: missions 31 and 32 (mission 33 current, waiting for Castle Zvahl
/// Baileys [S]).
mod storm;
pub use storm::*;
/// Mission 37 in the Throne Room [S] (mission 38 current, waiting for its
/// gate quests).
mod dusk;
pub use dusk::*;
/// Missions 38 to 54, from their table.
mod epilogue;
pub use epilogue::*;
/// re861: the last mission (at status 0) v122/v123's `.extras` later-story
/// reader knows: a later one, or mission 18 past status 0, is kept there
/// as mission 18 at status 0, and in full in the entry's deeper bytes
/// ([`Progress::deepest_story`]).
pub const LAST_LATER: u8 = TRAITOR_IN_THE_MIDST;
/// re861: the Regal Pawprints of Beaucedine Glacier [S] (LandSandBoat's
/// `Regal_Pawprints_1`..`7`: the owned rows one below LandSandBoat's ids;
/// their spots, engine frame, y up).
pub const REGAL_PAWPRINTS: [(u32, [f32; 3]); 7] = [
    (0x0108_834c, [53.812, -0.307, -299.136]),
    (0x0108_834d, [-15.066, 40.249, -217.276]),
    (0x0108_834e, [-23.803, 60.055, -72.156]),
    (0x0108_834f, [96.053, 19.959, 127.652]),
    (0x0108_8350, [-167.699, 39.981, -223.946]),
    (0x0108_8351, [272.314, -0.020, -23.815]),
    (0x0108_8352, [-329.921, 100.144, 130.278]),
];
/// re861: the minigames are pawprints 3-7's events (number + 5); the first
/// pawprint's finale; mission 19's events (LandSandBoat's parameters).
pub const PAWPRINT_EVENT_BASE: u16 = 5;
pub const PAWPRINTS_FINALE: u16 = 14;
pub const PAWPRINTS_FINALE_PARAMS: [i32; 8] = [136, 300, 200, 100, 0, 9_306_117, 0, 0];
pub const BETRAYAL_EVENT: u16 = 15;
pub const BETRAYAL_PARAMS: [i32; 8] = [136, 300, 200, 100, 0, 9_306_122, 0, 0];
pub const BETRAYAL_AFTER: u16 = 16;
pub const BETRAYAL_AFTER_PARAMS: [i32; 8] = [0, 300, 200, 100, 0, 0, 0, 0];
pub const BETRAYAL_DONE: u16 = 30;
/// re861: LandSandBoat's `setPos(-15.036, -40.355, -219.202, 189)` after 16.
pub const BETRAYAL_REENTRY: Reentry = Reentry {
    at: [-15.036, -40.355, -219.202],
    rot: 189,
};
/// re861: Count Halphas (LandSandBoat's scripted spawn 17334540, the owned
/// row of the same id).
pub const COUNT_HALPHAS: u32 = 0x0108_810c;
pub const THIN_ICE_EVENT: u16 = 147;
/// re861: the five minigames won (LandSandBoat's `Status == 31`).
pub const PAWPRINTS_WON: u8 = 31;
/// re861: a minigame's winning answer (LandSandBoat's option 1) and its
/// `requiredTime` (pawprints 3-5: 20 s) in 60 Hz event ticks.
pub const PAWPRINT_WINS: i32 = 1;
pub const PAWPRINT_TIME: u32 = 20 * 60;
/// re855: the last mission v120/v121's `.extras` reader knows: a later one
/// is kept there as this one at status 0, and in full in `.extras`'
/// later-story entry ([`Progress::latest_story`]).
pub const LAST_EXTRAS: u8 = NORTHLAND_EXPOSURE;
/// re855: mission 17, Northland Exposure (LandSandBoat's mission script):
/// any arrival in Beaucedine Glacier [S] plays 13 and completes it with the
/// Shadow Bug.
pub const BEAUCEDINE_GLACIER_S: u16 = 136;
pub const NORTHLAND_EVENT: u16 = 13;
pub const SHADOW_BUG: &str = "Shadow Bug";
const GOT_SHADOW_BUG: &str = "Obtained key item: Shadow Bug.";
/// re847: the last mission v119's `.coalition` reader knows: a later one
/// is kept there as this one at status 0, and in full in `.extras`
/// ([`Progress::later_story`]).
pub const LAST_STORIED: u8 = CROSSROADS_OF_TIME;
/// re847: mission 15's arrival (LandSandBoat's `onZoneIn` of Southern San
/// d'Oria [S] from East Ronfaure [S] once `meetsMission15Reqs`) and mission
/// 16's Lion Springs door (its parameters: the allegiance, then 4095).
pub const CROSSROADS_EVENT: u16 = 145;
pub const SANDSWEPT_EVENT: u16 = 146;
/// The last mission id the engine knows by name (re800: mission 4 can be
/// current; re813: missions 4 and 5 are served, mission 6 can be current;
/// re814: missions 6 and 7 are served, mission 8 can be current; re835:
/// missions 8 to 13 are served behind mission 8's gate, mission 14 can be
/// current; re855: mission 17 is served, mission 18 can be current).
/// re906: missions 31-36 are served, mission 37 can be current. Mission 37
/// is served ([`dusk`]); missions 38 to 54, the last, are ([`epilogue`]).
pub const LAST_KNOWN: u8 = LEST_WE_FORGET;
/// re842: the last mission (at status 0) the re835 extension holds (v118
/// refuses a later one or a later status); the rest rides in `.coalition`
/// ([`Progress::story`]).
pub const LAST_EXTENDED: u8 = A_NATION_ON_THE_BRINK;
/// re842: mission 14 in Batallia Downs [S] (LandSandBoat's mission script;
/// every event in the owned bank).
pub const BATALLIA_DOWNS_S: u16 = 84;
pub const UNDERPASS_HATCH: u32 = 0x0105_43d7;
pub const HATCH_EVENT: u16 = 3;
pub const HATCH_PARAMS: [i32; 8] = [24, 5, 0, 120, 0, 0, 0, 0];
pub const NATION_RETURN: u16 = 4;
pub const NATION_SECOND: u16 = 20;
pub const NATION_THIRD: u16 = 21;
pub const NATION_DONE: u16 = 22;
/// LandSandBoat's `setPos(399.999, 8.3, -269.999, 159)` after 4, 20 and
/// 21 (a same-area re-entry; the owned floor is there, -8.30).
pub const NATION_REENTRY: Reentry = Reentry {
    at: [399.999, 8.3, -269.999],
    rot: 159,
};
pub const NATION_TITLE: &str = "Battle of Jeuno Veteran";
/// re846: the Jeunoan Flag is given (kept beside the save); the title is
/// earned by the authority (`crate::titles`).
const NATION_DONE_LINE: &str = "Obtained: Jeunoan Flag.";
/// re835: the last mission the WTG1 record itself holds (v116 and earlier
/// refuse a later one). A later mission is recorded as this one at status
/// 0 and the true progress rides beside the save ([`Progress::extension`],
/// `world_host::mission_progress`).
pub const LAST_RECORDED: u8 = IN_THE_NAME_OF_THE_FATHER;

/// re835: missions 8-14's actors and events (LandSandBoat's mission
/// scripts; every event in the owned banks; the owned ids from the zones'
/// own name tables, one row below LandSandBoat's where they differ).
pub const SOUTHERN_SAN_DORIA: u16 = 230;
pub const JUGNER_FOREST: u16 = 104;
pub const BASTOK_MARKETS_S: u16 = 87;
pub const WINDURST_WATERS_S: u16 = 94;
pub const SAUROMUGUE_CHAMPAIGN_S: u16 = 98;
pub const RAUSTIGNE: u32 = 0x0105_01ee;
pub const AMAURA: u32 = 0x010e_601f;
pub const RADFORD: u32 = 0x0105_72a2;
pub const VELDA_GALDA: u32 = 0x0105_e2a1;
/// Undrawn markers at LandSandBoat's spots (engine frame: y up).
pub const ELEGANT_FOOTPRINTS: u32 = 0x0105_239c;
pub const ELEGANT_FOOTPRINTS_AT: [f32; 3] = [46.387, -0.117, 318.210];
pub const HUMUS_PAST: u32 = 0x0105_239d;
pub const HUMUS_PRESENT: u32 = 0x0106_82b0;
pub const HUMUS_AT: [f32; 3] = [-510.535, -7.568, 289.283];
pub const BULWARK_GATE: u32 = 0x0106_22c0;
pub const BULWARK_GATE_AT: [f32; 3] = [-447.174, 1.831, 342.417];
/// Mission 10's notorious monster (Jugner Forest; `quest_spawns`).
pub const CERNUNNOS: u32 = 0x0106_81dd;
pub const FATHER_EVENT: u16 = 85;
pub const DANCERS_EVENT: u16 = 86;
pub const QUIZ_EVENT: u16 = 2;
pub const QUIZ_DONE: u16 = 3;
pub const AMAURA_ASK: u16 = 935;
pub const AMAURA_NO_BULB: u16 = 936;
pub const AMAURA_BULB: u16 = 937;
pub const AMAURA_PLANT: u16 = 938;
pub const AMAURA_RESIN: u16 = 939;
pub const AMAURA_WAIT: u16 = 940;
pub const AMAURA_DONE: u16 = 941;
pub const HUMUS_SPROUT: u16 = 33;
pub const HUMUS_RESIN: u16 = 34;
pub const SPOONFUL_EVENT: u16 = 87;
pub const VELDA_FIRST: u16 = 178;
pub const VELDA_SECOND: u16 = 179;
pub const VELDA_WAITING: u16 = 180;
pub const RADFORD_FIRST: u16 = 175;
pub const RADFORD_SECOND: u16 = 176;
pub const RADFORD_WAITING: u16 = 177;
pub const BULWARK_EVENT: u16 = 5;
pub const BULWARK_KEY: u16 = 6;
/// re835: the lines these steps show: LandSandBoat's message texts (the
/// `IDs.lua` comments of the zones, GPL-3.0-or-later, see NOTICE; its text
/// ids name the owned messages) and the engine's own pages, marked.
pub mod text {
    /// re861: Beaucedine Glacier [S]'s messages 8601, 6411 and 8603
    /// (LandSandBoat's `UNWANTED_ATTENTION`, `NOW_IS_NOT_THE_TIME`,
    /// `UNUSUAL_PRESENCE`) and the pawprints' page off their steps (6409,
    /// `NOTHING_OUT_OF_ORDINARY`), as LandSandBoat quotes them.
    pub const UNWANTED_ATTENTION: &str = "Your presence has drawn unwanted attention!";
    pub const NOW_IS_NOT_THE_TIME: &str = "Now is not the time for that!";
    pub const UNUSUAL_PRESENCE: &str = "You sense an unusual presence in the area...";
    pub const PAWPRINTS: &str = "There is nothing out of the ordinary here.";
    /// re861: a minigame's outcome (ENGINE text: LandSandBoat prints none;
    /// the event's own lines show the game).
    pub const PAWPRINT_WON: &str = "The Cait Sith bears your mark.";
    pub const PAWPRINT_LOST: &str = "The Cait Sith slipped away. The pawprints remain.";
    pub const CONCERNED_FOR_WOUNDED: &str = "Concerned for the wounded Sir Ragelise, Lilisette and Portia have been paying him regular visits as of late. Alexei Mayakov suggests that the Chateau d'Oraguille is where the two of them are likely to be.";
    pub const LILISETTE_IS_PREPARING: &str = "Lilisette is preparing a new trap in an attempt to catch the ever-elusive Cait Sith. Bring her {item} to use as bait.";
    pub const IDEAL_PLACE_TO_PLANT: &str = "This seems to be an ideal place to plant {item}.";
    pub const YOU_PLANT: &str = "You plant {item}.";
    pub const PLANTED_HERE: &str = "{item} has been planted here...";
    pub const DRAWN_UNWANTED_ATTENTION: &str = "Your presence has drawn unwanted attention!";
    pub const SENSE_UNUSUAL_PRESENCE: &str = "You sense an unusual presence in the area...";
    /// ENGINE text: LandSandBoat quotes no line for this step.
    pub const DELIVER_TO_AMAURA: &str =
        "Take the Cernunnos Resin to Amaura in Southern San d'Oria.";
    pub const SURRENDER_CEREMONY_HASTE: &str =
        "The surrender ceremony is about to commence underground. Make haste before all is lost!";
    /// Engine text: a marker with nothing for the mission.
    pub const FOOTPRINTS: &str = "Elegant footprints lead away into the forest.";
    pub const HUMUS: &str = "The earth here is rich and dark.";
    pub const BULWARK: &str = "The Bulwark Gate is firmly shut.";
}
/// re835: mission 9's quiz items (LandSandBoat's `quizItems`, 1-3).
pub const QUIZ_ITEMS: [crate::inventory::Item; 3] = [
    crate::inventory::Item::LynxMeat,
    crate::inventory::Item::GoldBeastcoin,
    crate::inventory::Item::NyumomoDoll,
];
/// re835: the mission key items (held while the progress says so).
pub const CERNUNNOS_RESIN: &str = "Cernunnos Resin";
pub const TREANT_TONIC: &str = "Bottle of Treant Tonic";
pub const BORELS_LETTER: &str = "Count Borel's Letter";
pub const HATCH_KEY: &str = "Underpass Hatch Key";
const GOT_RESIN: &str = "Obtained key item: Cernunnos Resin.";
const RESIN_HANDED: &str = "You hand over the Cernunnos Resin.";
const GOT_TONIC: &str = "Obtained key item: Bottle of Treant Tonic.";
const GOT_LETTER: &str = "Obtained key item: Count Borel's Letter.";
const GOT_KEY: &str = "Obtained key item: Underpass Hatch Key.";
/// re835: the variables of missions 9, 10 and 12 (flags of
/// [`Progress::extension`]).
const MUST_ZONE: u8 = 1;
/// Mission 10: Amaura's 936 seen (LandSandBoat's `Option`).
const AMAURA_ASKED: u8 = 2;
/// Mission 10: 938 seen in this zone (`oncePerZone`), 940 seen
/// (`amauraOption`, a local variable): both clear on zoning.
const ONCE: u8 = 4;
/// Mission 12: Windurst first (LandSandBoat's `WindurstFirst`).
const WINDURST_FIRST: u8 = 8;
const EXT_FLAGS: u8 = MUST_ZONE | AMAURA_ASKED | ONCE | WINDURST_FIRST | BUG_SPENT;
/// re835: the extension's bytes beside the save.
pub const EXTENSION_SIZE: usize = 6;

/// re800: mission 2's owned maw events (LandSandBoat's mission 2 script):
/// today's maw (Batallia, Rolanberry, Sauromugue) and its [S] twin.
pub const MISSION_TWO_PRESENT_EVENT: u16 = 501;
pub const MISSION_TWO_PAST_EVENT: u16 = 701;

/// re800: mission 3's owned arrival event: Southern San d'Oria [S] (80),
/// arriving from East Ronfaure [S] (81).
pub const MISSION_THREE_ZONE: u16 = 80;
pub const MISSION_THREE_FROM: u16 = 81;
pub const MISSION_THREE_EVENT: u16 = 67;

/// re813: mission 4's actors and events (LandSandBoat's mission 4 script;
/// the owned ids: the door's owned entity-name row, Turlough's npc_list
/// row, which is his owned row).
pub const SOUTHERN_SAN_DORIA_S: u16 = 80;
pub const EAST_RONFAURE_S: u16 = 81;
pub const UPPER_JEUNO: u16 = 244;
pub const LION_SPRINGS: u32 = 0x0105_0280;
pub const TURLOUGH: u32 = 0x010f_40c0;
/// The Lion Springs door's spot (LandSandBoat's `npcs.yaml`, `(x, -y, z)`).
pub const LION_SPRINGS_AT: [f32; 3] = [96.716, 1.0, 107.262];
/// Where 70 and 152 put the character back into Southern San d'Oria [S]
/// (LandSandBoat's `setPos(100.801, 1, 103.211, 31)`, server frame).
pub const REENTRY_AT: [f32; 3] = [100.801, 1.0, 103.211];
pub const REENTRY_ROT: u8 = 31;
pub const MISSION_FOUR_TRY: u16 = 68;
pub const MISSION_FOUR_NO_TICKET: u16 = 69;
pub const MISSION_FOUR_TICKET: u16 = 10172;
pub const MISSION_FOUR_ENTER: u16 = 70;
pub const MISSION_FOUR_DANCE: u16 = 152;
pub const MISSION_FOUR_FINALE: u16 = 153;
/// LandSandBoat's `progressEvent` parameters (`utils.MAX_UINT32 - n` read
/// as the signed word it is on the wire), and the update replies of 152
/// and 153 (option 1). The engine plays an event with its parameters and
/// has no update round trip, so an arrival event starts with its update's
/// values.
pub const MISSION_FOUR_TRY_PARAMS: [i32; 8] = [
    80,
    4_224_267,
    1756,
    -1_540_097,
    -1_239_549_953,
    427_798_150,
    3,
    4095,
];
pub const MISSION_FOUR_ENTER_PARAMS: [i32; 8] =
    [1, 0, 2964, 0, 66_453_367, 8_366_690, 4095, 131_140];
pub const MISSION_FOUR_DANCE_PARAMS: [i32; 8] =
    [1, 0, 1756, 0, 66_453_367, 8_366_690, 4095, 131_140];
pub const MISSION_FOUR_FINALE_PARAMS: [i32; 8] =
    [1, 0, 1756, 0, 66_451_386, 11_124_900, 4095, 131_140];
/// re813: mission 5's owned arrival event: East Ronfaure [S] from
/// Southern San d'Oria [S].
pub const MISSION_FIVE_EVENT: u16 = 7;
/// The highest mission 4 status (LandSandBoat's `missionStatus` 0-4).
pub const MISSION_FOUR_LAST_STATUS: u8 = 4;
pub const TICKET: &str = "Mayakov Show Ticket";

/// re814: missions 6 and 7 (LandSandBoat's mission scripts and the
/// `purple_the_new_black` battlefield; owned ids one below LandSandBoat's,
/// by La Vaule [S]'s entity-name table).
pub const JUGNER_FOREST_S: u16 = 82;
pub const LA_VAULE_S: u16 = 85;
pub const MISSION_SIX_EVENT: u16 = 1;
/// The Reinforced Gateway (`_2d1`) before the battlefield, and arena 1's
/// own gateway (`_2d3`), its way out.
pub const REINFORCED_GATEWAY: u32 = 0x0105_52da;
pub const ARENA_GATEWAY: u32 = 0x0105_52db;
/// Their spots (engine frame). ENGINE-AUTHORED from the owned collision:
/// LandSandBoat's points (`(-114.386, -3.599, -179.804)`, `(-314.386,
/// -123.5, 380.195)`) are the doors' centres, 2.7 m above their sills
/// (0.83 and 120.83), beyond a marker's 2 m reach to the floor.
pub const REINFORCED_GATEWAY_AT: [f32; 3] = [-114.386, 0.832, -179.804];
pub const ARENA_GATEWAY_AT: [f32; 3] = [-314.386, 120.832, 380.195];
pub const MISSION_SEVEN_GATEWAY: u16 = 2;
/// LandSandBoat's parameters (`utils.MAX_UINT32 - 207616` read as the
/// signed word it is on the wire).
pub const MISSION_SEVEN_GATEWAY_PARAMS: [i32; 8] = [85, 3456, -207_617, 1525, 0, 19_550_816, 0, 0];
/// The owned battlefield events (the player block): the entry menu, the
/// win and the exit (LandSandBoat's `Battlefield` 32000/32001/32003; the
/// loss event 32002 is not in the owned bank).
pub const BATTLEFIELD_MENU: u16 = 32000;
pub const BATTLEFIELD_WIN: u16 = 32001;
pub const BATTLEFIELD_EXIT: u16 = 32003;
/// Purple, the New Black's battlefield index (LandSandBoat's `index`).
pub const BATTLEFIELD_INDEX: i32 = 1;
/// The menu's parameters: the battlefields open to the character
/// (LandSandBoat's `openEntryMenu`: bit `index` of the fourth word).
pub const BATTLEFIELD_MENU_PARAMS: [i32; 8] = [0, 0, 0, 1 << BATTLEFIELD_INDEX, 0, 0, 0, 0];
pub const MISSION_SEVEN_FINALE: u16 = 6;
/// The battlefield's time limit (LandSandBoat's `timeLimit`, 30 minutes)
/// in 60 Hz ticks.
pub const BATTLEFIELD_LIMIT: u32 = 30 * 60 * 60;
/// Galarhigg of arena 1 (LandSandBoat's `GALARHIGG`, the first of three;
/// the engine has one character, so one arena).
pub const GALARHIGG: u32 = 0x0105_5131;
/// Where the character enters arena 1 (server frame and facing).
/// ENGINE-AUTHORED from the owned collision: LandSandBoat moves the
/// character in its client's entry event; the engine stands it on the
/// arena's floor 5.6 m inside arena 1's gateway, facing Galarhigg (west).
pub const ARENA_ENTRY: Reentry = Reentry {
    at: [-320.0, -120.0, 380.2],
    rot: 128,
};
/// Where a won battlefield puts the character (LandSandBoat's
/// `setPos(-260.44, 0.134, -156.652, 192)`).
pub const WIN_EXIT: Reentry = Reentry {
    at: [-260.44, 0.134, -156.652],
    rot: 192,
};
/// Where leaving or losing the battlefield puts the character.
/// ENGINE-AUTHORED from the owned collision: on the floor 4.4 m east of
/// the Reinforced Gateway it was entered from.
pub const GATEWAY_EXIT: Reentry = Reentry {
    at: [-110.0, 0.0, -179.8],
    rot: 128,
};
pub const BATTLEFIELD_NAME: &str = "Purple, The New Black";

/// re814: where a step's same-area re-entry puts the character (server
/// frame, `warp_network::server_point`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reentry {
    pub at: [f32; 3],
    pub rot: u8,
}
/// Built from finite table constants only, so equality is total.
impl Eq for Reentry {}
/// re813: mission 4's re-entries (LandSandBoat's `setPos(100.801, 1,
/// 103.211, 31)`).
pub const QUEEN_REENTRY: Reentry = Reentry {
    at: REENTRY_AT,
    rot: REENTRY_ROT,
};

/// re814: the open battlefield of mission 7 (session only): the ticks
/// left and spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub remaining: u32,
    pub elapsed: u32,
}
impl Field {
    pub fn open() -> Self {
        Self {
            remaining: BATTLEFIELD_LIMIT,
            elapsed: 0,
        }
    }
    /// One 60 Hz tick; `true` when the time is up.
    pub fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.elapsed = self.elapsed.saturating_add(1);
        self.remaining == 0
    }
    /// The win event's parameters (LandSandBoat's `onBattlefieldWin`: the
    /// arena, the clear time and time inside in seconds, the party size,
    /// the zone, the index, no skip).
    pub fn win_params(self) -> [i32; 8] {
        let secs = (self.elapsed / 60) as i32;
        [
            1,
            secs,
            1,
            secs,
            i32::from(LA_VAULE_S),
            BATTLEFIELD_INDEX,
            0,
            0,
        ]
    }
}

/// re813: what a mission step does: its owned event (zone, id,
/// parameters), the page shown, and whether it ends with a same-area
/// re-entry (`crate::reentry`; re814: and where to).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub zone: u16,
    pub event: u16,
    pub params: Option<[i32; 8]>,
    pub page: String,
    pub reenter: Option<Reentry>,
    /// The mission this step completed.
    pub completed: Option<u8>,
    /// re861: a Regal Pawprints minigame whose answer is read back.
    pub pawprint: Option<Pawprint>,
    /// re814: the step opens mission 7's battlefield (`Some(true)`) or
    /// closes it (`Some(false)`).
    pub field: Option<bool>,
    /// re835: the item the step takes (a trade: speaking while carrying
    /// it).
    pub take: Option<crate::inventory::Item>,
    /// re835: mission 10's Cernunnos is called up.
    pub call: bool,
    /// re835: the key item lines (obtained or handed over).
    pub notes: Vec<&'static str>,
    /// re846: the item the step gives (it waits while the bag is full).
    pub give: Option<crate::inventory::Item>,
    /// re870: the battle-log lines with values (mission 21's signatures).
    pub log: Vec<crate::battle::Kind>,
    /// re870: the answer read back settles the step ([`Answer`]).
    pub answer: Option<Answer>,
    /// re906: the step leads through a gate passage (its Waypoint
    /// destination index, `gate_passages`).
    pub passage: Option<u8>,
    /// re906: the crafting-satchel items a trade takes (LandSandBoat id,
    /// count: mission 21's Crossbow Bolts and Gysahl Greens).
    pub take_satchel: Option<(u16, u16)>,
    /// Where the step's end carries the character (missions 38-54).
    pub carry: Option<(crate::warp_network::Network, u8)>,
    /// The scene's answer settles the step ([`Progress::settle_epilogue`]):
    /// its row and the answer that keeps it.
    pub epilogue: Option<(u8, i32)>,
}

/// re861: a Regal Pawprints minigame waiting for its answer: the status bit
/// it wins (LandSandBoat's `pawprintNum - 3`) and the event ticks it must
/// have run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pawprint {
    pub bit: u8,
    pub required: u32,
}
impl Pawprint {
    /// Whether answer `option` after `frames` event ticks wins it (an event
    /// that could not play keeps the win, as the other offers keep theirs).
    pub fn wins(self, played: bool, option: i32, frames: u32) -> bool {
        !played || (option == PAWPRINT_WINS && frames >= self.required)
    }
}

/// re861: Count Halphas as mission 19's second pawprint sees him.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Halphas {
    /// Called up and not yet defeated.
    pub up: bool,
    /// The character is engaged in battle.
    pub engaged: bool,
}

/// The mission names the engine shows (LandSandBoat's mission script titles).
pub fn mission_name(id: u8) -> Option<&'static str> {
    Some(match id {
        CAVERNOUS_MAWS => "Cavernous Maws",
        BACK_TO_THE_BEGINNING => "Back to the Beginning",
        CAIT_SITH => "Cait Sith",
        THE_QUEEN_OF_THE_DANCE => "The Queen of the Dance",
        WHILE_THE_CAT_IS_AWAY => "While the Cat is Away",
        A_TIMESWEPT_BUTTERFLY => "A Timeswept Butterfly",
        PURPLE_THE_NEW_BLACK => "Purple, the New Black",
        IN_THE_NAME_OF_THE_FATHER => "In the Name of the Father",
        DANCERS_IN_DISTRESS => "Dancers in Distress",
        DAUGHTER_OF_A_KNIGHT => "Daughter of a Knight",
        A_SPOONFUL_OF_SUGAR => "A Spoonful of Sugar",
        AFFAIRS_OF_STATE => "Affairs of State",
        BORNE_BY_THE_WIND => "Borne by the Wind",
        A_NATION_ON_THE_BRINK => "A Nation on the Brink",
        CROSSROADS_OF_TIME => "Crossroads of Time",
        SANDSWEPT_MEMORIES => "Sandswept Memories",
        NORTHLAND_EXPOSURE => "Northland Exposure",
        TRAITOR_IN_THE_MIDST => "Traitor in the Midst",
        BETRAYAL_AT_BEAUCEDINE => "Betrayal at Beaucedine",
        ON_THIN_ICE => "On Thin Ice",
        PROOF_OF_VALOR => "Proof of Valor",
        A_SANGUINARY_PRELUDE => "A Sanguinary Prelude",
        DUNGEONS_AND_DANCERS => "Dungeons and Dancers",
        DISTORTER_OF_TIME => "Distorter of Time",
        THE_WILL_OF_THE_WORLD => "The Will of the World",
        FATE_IN_HAZE => "Fate in Haze",
        THE_SCENT_OF_BATTLE => "The Scent of Battle",
        ANOTHER_WORLD => "Another World",
        A_HAWK_IN_REPOSE => "A Hawk in Repose",
        THE_BATTLE_OF_XARCABARD => "The Battle of Xarcabard",
        PRELUDE_TO_A_STORM => "Prelude to a Storm",
        // re906.
        STORMS_CRESCENDO => "Storm's Crescendo",
        INTO_THE_BEASTS_MAW => "Into the Beast's Maw",
        THE_HUNTER_ENSNARED => "The Hunter Ensnared",
        FLIGHT_OF_THE_LION => "Flight of the Lion",
        FALL_OF_THE_HAWK => "Fall of the Hawk",
        DARKNESS_DESCENDS => "Darkness Descends",
        ADIEU_LILISETTE => "Adieu, Lilisette",
        m => {
            return epilogue::TITLES
                .get(usize::from(m).checked_sub(usize::from(BY_THE_FADING_LIGHT))?)
                .copied()
        }
    })
}

/// The number of maw bit slots (LandSandBoat's nine maw pairs).
pub const MAW_SLOTS: u8 = 9;
pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"WTG1";
const REVISION: u32 = 1;

/// The character's Wings of the Goddess progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// The current mission when the record is used (`None`: implied by the
    /// key items, [`Progress::mission`]).
    mission: Option<u8>,
    /// Registered maw bits (bit `n`: maw pair `n`).
    maws: u16,
    /// re813: the current mission's status (LandSandBoat's
    /// `missionStatus`; only mission 4 uses it, 0-4).
    status: u8,
    /// re802: the Crystal War quest log (not part of the WTG1 record).
    quests: Log,
    /// re835: missions 9-12's variables (LandSandBoat's mission `Option`,
    /// `Timer` and must-zone): the quiz item (1-3) and the flags; the day
    /// Amaura's medicine is ready. Kept beside the save with the missions
    /// past [`LAST_RECORDED`].
    option: u8,
    flags: u8,
    day: u16,
    /// re870: mission 21's petition (LandSandBoat's mission `Status` bits
    /// 0-18, `Remind` bits 0-4 as bits 19-23, `Prog` as bit 24); its
    /// signatures count in `option`. Kept in `.extras`' wings entry.
    petition: u32,
}

impl Progress {
    /// Whether the WTG1 record must be saved (a mission or a maw; the
    /// Crystal War quest log is not part of it).
    pub fn used(self) -> bool {
        self.mission.is_some() || self.maws != 0
    }
    /// re802: the Crystal War quest log.
    pub fn quests(self) -> Log {
        self.quests
    }
    pub fn quests_mut(&mut self) -> &mut Log {
        &mut self.quests
    }
    /// The current mission: the recorded one, else mission 2 for a
    /// character that holds the feather, else mission 1.
    pub fn mission(self, keys: &KeyItems) -> u8 {
        self.mission
            .unwrap_or(if keys.has(KeyItem::PureWhiteFeather) {
                BACK_TO_THE_BEGINNING
            } else {
                CAVERNOUS_MAWS
            })
    }
    /// Whether mission 1 is done.
    pub fn mission_one_done(self, keys: &KeyItems) -> bool {
        self.mission(keys) > CAVERNOUS_MAWS
    }
    pub fn registered(self, bit: u8) -> bool {
        bit < MAW_SLOTS && self.maws & (1 << bit) != 0
    }
    pub fn maws(self) -> u16 {
        self.maws
    }
    /// Register maw pair `bit`; `true` when it was new.
    pub fn register(&mut self, bit: u8) -> bool {
        if bit >= MAW_SLOTS || self.registered(bit) {
            return false;
        }
        self.maws |= 1 << bit;
        true
    }
    /// Mission 1 complete: the current mission becomes mission 2. The
    /// feather itself is a key item (`KeyItems::grant`).
    pub fn complete_mission_one(&mut self) {
        if self.mission.is_none_or(|m| m < BACK_TO_THE_BEGINNING) {
            self.mission = Some(BACK_TO_THE_BEGINNING);
        }
    }
    /// re800: complete current mission `from` (2 or 3): the next one becomes
    /// current. `false` when `from` is not the current mission (with the
    /// key items' implied mission, [`Progress::mission`]) or, re802, when
    /// it is mission 2 and its Crystal War gate is not met.
    pub fn complete(&mut self, from: u8, keys: &KeyItems) -> bool {
        if !(BACK_TO_THE_BEGINNING..LAST_KNOWN).contains(&from) || self.mission(keys) != from {
            return false;
        }
        if from == BACK_TO_THE_BEGINNING && !self.quests.mission_two_met() {
            return false;
        }
        if from > CAIT_SITH {
            return false;
        }
        self.mission = Some(from + 1);
        self.status = 0;
        true
    }
    /// re800, re802: whether mission 2 can complete now: it is current and
    /// (retail's gate) one of Claws of the Griffon, Fires of Discontent and
    /// The Tigress Strikes is complete.
    pub fn mission_two_ready(self, keys: &KeyItems) -> bool {
        keys.has(KeyItem::PureWhiteFeather)
            && self.mission(keys) == BACK_TO_THE_BEGINNING
            && self.quests.mission_two_met()
    }
    /// re802: whether mission 4 could complete now: it is current and
    /// (retail's gate) one of Wrath of the Griffon, Burden of Suspicion and
    /// A Manifest Problem is complete. Mission 4 is not served yet; this is
    /// the gate it will use.
    pub fn mission_four_ready(self, keys: &KeyItems) -> bool {
        keys.has(KeyItem::PureWhiteFeather)
            && self.mission(keys) == THE_QUEEN_OF_THE_DANCE
            && self.quests.mission_four_met()
    }
    /// re800: the owned event mission 3 plays on arriving in `zone` from
    /// `from` (Southern San d'Oria [S] from East Ronfaure [S]).
    pub fn arrival_event(self, keys: &KeyItems, from: Option<u16>, zone: u16) -> Option<u16> {
        (self.mission(keys) == CAIT_SITH
            && keys.has(KeyItem::PureWhiteFeather)
            && from == Some(MISSION_THREE_FROM)
            && zone == MISSION_THREE_ZONE)
            .then_some(MISSION_THREE_EVENT)
    }
    /// re813: the current mission's status.
    pub fn status(self) -> u8 {
        self.status
    }
    /// re813: whether the Mayakov Show Ticket is held (Turlough hands it
    /// over at status 1 -> 2; 153 takes it as mission 4 completes).
    pub fn has_ticket(self, keys: &KeyItems) -> bool {
        self.mission(keys) == THE_QUEEN_OF_THE_DANCE && self.status >= 2
    }
    /// re813: examining the Lion Springs door (Southern San d'Oria [S]) on
    /// mission 4: 68 past the gate (status 1), 69 without the ticket, 70
    /// with it (status 3 and a re-entry). `None`: the door does nothing
    /// (mission 4 not current, or its gate not met: retail's section is
    /// inactive and the door has no script of its own).
    pub fn lion_springs(&mut self, keys: &KeyItems) -> Option<Step> {
        if !keys.has(KeyItem::PureWhiteFeather) {
            return None;
        }
        // re835: mission 8 past its gate (85 completes it) and mission 9's
        // page before Raustigne.
        match self.mission(keys) {
            // Mission 38's stop (ENGINE text; its gate quests are missing).
            ADIEU_LILISETTE => return Some(Self::page(dusk_text::ADIEU_WAITS)),
            IN_THE_NAME_OF_THE_FATHER if self.quests.mission_eight_met() => {
                let a = i32::from(self.quests.allegiance());
                return Some(self.advance(
                    SOUTHERN_SAN_DORIA_S,
                    FATHER_EVENT,
                    Some([a, 13, 0, 1, 3, 4, 8, 3]),
                    Vec::new(),
                ));
            }
            DANCERS_IN_DISTRESS if self.status == 0 => {
                return Some(Step {
                    page: text::CONCERNED_FOR_WOUNDED.into(),
                    ..Step::default()
                })
            }
            // re847: mission 16, Sandswept Memories (146 completes it).
            SANDSWEPT_MEMORIES => {
                let a = i32::from(self.quests.allegiance());
                return Some(self.advance(
                    SOUTHERN_SAN_DORIA_S,
                    SANDSWEPT_EVENT,
                    Some([a, 0, 0, 0, 0, 0, 0, 4095]),
                    Vec::new(),
                ));
            }
            THE_QUEEN_OF_THE_DANCE => {}
            // re870: mission 26 past its gate.
            FATE_IN_HAZE if self.status == 0 => return self.fate_door(),
            _ => return None,
        }
        let step = |event, params, page: &str, reenter: bool| Step {
            zone: SOUTHERN_SAN_DORIA_S,
            event,
            params,
            page: page.into(),
            reenter: reenter.then_some(QUEEN_REENTRY),
            completed: None,
            field: None,
            ..Step::default()
        };
        Some(match self.status {
            0 if self.quests.mission_four_met() => {
                self.status = 1;
                step(
                    MISSION_FOUR_TRY,
                    Some(MISSION_FOUR_TRY_PARAMS),
                    "The doorman will not let you in without a ticket.",
                    false,
                )
            }
            0 => return None,
            1 => step(
                MISSION_FOUR_NO_TICKET,
                None,
                "You do not have a Mayakov Show Ticket.",
                false,
            ),
            // 2 and later (LandSandBoat's section `missionStatus >= 2`):
            // the ticket shown, status 3 and the re-entry.
            _ => {
                self.status = 3;
                step(
                    MISSION_FOUR_ENTER,
                    Some(MISSION_FOUR_ENTER_PARAMS),
                    "You show the Mayakov Show Ticket and step inside.",
                    true,
                )
            }
        })
    }
    /// re813: speaking to Turlough (Upper Jeuno) on mission 4 at status 1:
    /// 10172 and the Mayakov Show Ticket (status 2). `None`: he has nothing
    /// for the mission.
    pub fn turlough(&mut self, keys: &KeyItems) -> Option<Step> {
        if !keys.has(KeyItem::PureWhiteFeather)
            || self.mission(keys) != THE_QUEEN_OF_THE_DANCE
            || self.status != 1
        {
            return None;
        }
        self.status = 2;
        Some(Step {
            zone: UPPER_JEUNO,
            event: MISSION_FOUR_TICKET,
            params: None,
            page: format!("Obtained key item: {TICKET}."),
            reenter: None,
            completed: None,
            field: None,
            ..Step::default()
        })
    }
    /// re813: arriving in `zone` from `from` (a same-area re-entry arrives
    /// from its own area): the owned arrival event the current mission
    /// plays, the progress updated. Mission 3 (67, Southern San d'Oria [S]
    /// from East Ronfaure [S]); mission 4 at status 3 (152, another
    /// re-entry) and 4 (153, complete: the ticket is taken) on any arrival
    /// in Southern San d'Oria [S] (LandSandBoat's `onZoneIn` reads no
    /// previous zone); mission 5 (7, East Ronfaure [S] from Southern San
    /// d'Oria [S]) with the Crystal War flags its update reply carries.
    pub fn arrive(&mut self, keys: &KeyItems, from: Option<u16>, zone: u16) -> Option<Step> {
        if !keys.has(KeyItem::PureWhiteFeather) {
            return None;
        }
        let step = |event, params, reenter: bool, completed| Step {
            zone,
            event,
            params,
            page: String::new(),
            reenter: reenter.then_some(QUEEN_REENTRY),
            completed,
            field: None,
            ..Step::default()
        };
        if let Some(event) = self.arrival_event(keys, from, zone) {
            return self
                .complete(CAIT_SITH, keys)
                .then(|| step(event, None, false, Some(CAIT_SITH)));
        }
        match (self.mission(keys), zone) {
            (THE_QUEEN_OF_THE_DANCE, SOUTHERN_SAN_DORIA_S) if self.status == 3 => {
                self.status = 4;
                Some(step(
                    MISSION_FOUR_DANCE,
                    Some(MISSION_FOUR_DANCE_PARAMS),
                    true,
                    None,
                ))
            }
            (THE_QUEEN_OF_THE_DANCE, SOUTHERN_SAN_DORIA_S) if self.status == 4 => {
                self.mission = Some(WHILE_THE_CAT_IS_AWAY);
                self.status = 0;
                Some(step(
                    MISSION_FOUR_FINALE,
                    Some(MISSION_FOUR_FINALE_PARAMS),
                    false,
                    Some(THE_QUEEN_OF_THE_DANCE),
                ))
            }
            (WHILE_THE_CAT_IS_AWAY, EAST_RONFAURE_S) if from == Some(SOUTHERN_SAN_DORIA_S) => {
                use crate::crystal_war as cw;
                let flag = |q| i32::from(self.quests.completed(q));
                // LandSandBoat's update reply (option 0): the three
                // mission-4 gate quests (its order), the Rhapsodies flag
                // (no RoV log: 0), 0, 7733257, 0, 0.
                let params = [
                    flag(cw::BURDEN_OF_SUSPICION),
                    flag(cw::WRATH_OF_THE_GRIFFON),
                    flag(cw::A_MANIFEST_PROBLEM),
                    0,
                    0,
                    7_733_257,
                    0,
                    0,
                ];
                self.mission = Some(A_TIMESWEPT_BUTTERFLY);
                self.status = 0;
                Some(step(
                    MISSION_FIVE_EVENT,
                    Some(params),
                    false,
                    Some(WHILE_THE_CAT_IS_AWAY),
                ))
            }
            // re814: mission 6, La Vaule [S] from Jugner Forest [S].
            (A_TIMESWEPT_BUTTERFLY, LA_VAULE_S) if from == Some(JUGNER_FOREST_S) => {
                self.mission = Some(PURPLE_THE_NEW_BLACK);
                self.status = 0;
                Some(step(
                    MISSION_SIX_EVENT,
                    None,
                    false,
                    Some(A_TIMESWEPT_BUTTERFLY),
                ))
            }
            // re814: mission 7 after the battlefield's win: any arrival in
            // La Vaule [S] at status 2 (LandSandBoat's `onZoneIn`).
            (PURPLE_THE_NEW_BLACK, LA_VAULE_S) if self.status == 2 => {
                self.mission = Some(IN_THE_NAME_OF_THE_FATHER);
                self.status = 0;
                Some(step(
                    MISSION_SEVEN_FINALE,
                    None,
                    false,
                    Some(PURPLE_THE_NEW_BLACK),
                ))
            }
            // re847: mission 15 once its gate is met (Bonds That Never Die):
            // Southern San d'Oria [S] from East Ronfaure [S] (145).
            (CROSSROADS_OF_TIME, SOUTHERN_SAN_DORIA_S)
                if from == Some(EAST_RONFAURE_S) && self.quests.mission_fifteen_met() =>
            {
                Some(self.advance(SOUTHERN_SAN_DORIA_S, CROSSROADS_EVENT, None, Vec::new()))
            }
            // re855: mission 17 on any arrival in Beaucedine Glacier [S]
            // (13, the Shadow Bug).
            (NORTHLAND_EXPOSURE, BEAUCEDINE_GLACIER_S) => Some(self.advance(
                BEAUCEDINE_GLACIER_S,
                NORTHLAND_EVENT,
                None,
                vec![GOT_SHADOW_BUG],
            )),
            // re861: mission 19 after 16's re-entry (status 3): 30.
            (BETRAYAL_AT_BEAUCEDINE, BEAUCEDINE_GLACIER_S) if self.status == 3 => {
                Some(self.advance(BEAUCEDINE_GLACIER_S, BETRAYAL_DONE, None, Vec::new()))
            }
            // re842: mission 14 after the Everbloom Hollow battle: any
            // arrival in Batallia Downs [S] at statuses 2-5.
            (A_NATION_ON_THE_BRINK, BATALLIA_DOWNS_S) if (2..=5).contains(&self.status) => {
                self.nation_arrival()
            }
            // re870: missions 22-30.
            (m, _) if m > PROOF_OF_VALOR => self.later_arrival(m, from, zone),
            _ => None,
        }
    }
    /// re814: examining the Reinforced Gateway of La Vaule [S] on mission
    /// 7: 2 at status 0 (status 1); at status 1 the battlefield menu 32000
    /// and the entry into arena 1 (the battlefield opens afresh).
    /// `None`: the gateway does nothing (LandSandBoat's sections inactive).
    pub fn reinforced_gateway(&mut self, keys: &KeyItems) -> Option<Step> {
        if !keys.has(KeyItem::PureWhiteFeather) || self.mission(keys) != PURPLE_THE_NEW_BLACK {
            return None;
        }
        let step = |event, params, page: String, reenter, field| Step {
            zone: LA_VAULE_S,
            event,
            params: Some(params),
            page,
            reenter,
            completed: None,
            field,
            ..Step::default()
        };
        match self.status {
            0 => {
                self.status = 1;
                Some(step(
                    MISSION_SEVEN_GATEWAY,
                    MISSION_SEVEN_GATEWAY_PARAMS,
                    "The Reinforced Gateway stands before you.".into(),
                    None,
                    None,
                ))
            }
            // An open battlefield whose entry lapsed is entered afresh.
            1 => Some(step(
                BATTLEFIELD_MENU,
                BATTLEFIELD_MENU_PARAMS,
                format!("Entering the battlefield for {BATTLEFIELD_NAME}!"),
                Some(ARENA_ENTRY),
                Some(true),
            )),
            _ => None,
        }
    }
    /// re814: Galarhigg defeated inside the open battlefield `field`: the
    /// win event 32001 (status 2) and LandSandBoat's `setPos` back into the
    /// zone (its arrival plays 6). `None` off mission 7's status 1.
    pub fn battlefield_won(&mut self, keys: &KeyItems, field: Field) -> Option<Step> {
        if self.mission(keys) != PURPLE_THE_NEW_BLACK || self.status != 1 {
            return None;
        }
        self.status = 2;
        Some(Step {
            zone: LA_VAULE_S,
            event: BATTLEFIELD_WIN,
            params: Some(field.win_params()),
            page: format!("You have won the battlefield {BATTLEFIELD_NAME}!"),
            reenter: Some(WIN_EXIT),
            completed: None,
            field: Some(false),
            ..Step::default()
        })
    }
    /// re814: whether Galarhigg is called up: mission 7 at status 1 with
    /// its battlefield open.
    pub fn galarhigg_up(self, keys: &KeyItems, open: bool) -> bool {
        open && keys.has(KeyItem::PureWhiteFeather)
            && self.mission(keys) == PURPLE_THE_NEW_BLACK
            && self.status == 1
    }
    /// re835: the current mission (8-13) completes with `event`: the next
    /// one is current, its status and variables fresh.
    fn advance(
        &mut self,
        zone: u16,
        event: u16,
        params: Option<[i32; 8]>,
        notes: Vec<&'static str>,
    ) -> Step {
        let done = self.mission.unwrap_or(IN_THE_NAME_OF_THE_FATHER);
        self.mission = Some(done + 1);
        self.status = 0;
        self.option = 0;
        self.flags = 0;
        self.day = 0;
        self.petition = 0;
        Step {
            zone,
            event,
            params,
            completed: Some(done),
            notes,
            ..Step::default()
        }
    }
    fn play(zone: u16, event: u16, params: Option<[i32; 8]>) -> Step {
        Step {
            zone,
            event,
            params,
            ..Step::default()
        }
    }
    fn page(page: impl Into<String>) -> Step {
        Step {
            page: page.into(),
            ..Step::default()
        }
    }
    /// re835: the current mission past mission 7 with the feather, or
    /// `None`.
    fn later(self, keys: &KeyItems) -> Option<u8> {
        let m = self.mission(keys);
        (keys.has(KeyItem::PureWhiteFeather) && m >= IN_THE_NAME_OF_THE_FATHER).then_some(m)
    }
    /// re835: mission 9's quiz item (1-3), once the quiz is done.
    pub fn quiz_item(self) -> Option<crate::inventory::Item> {
        (self.mission == Some(DANCERS_IN_DISTRESS) && self.status == 2)
            .then(|| {
                QUIZ_ITEMS
                    .get(usize::from(self.option).wrapping_sub(1))
                    .copied()
            })
            .flatten()
    }
    /// re835: whether mission 9's or 10's must-zone mark is set.
    pub fn must_zone(self) -> bool {
        self.flags & MUST_ZONE != 0
    }
    /// re835: the mission key items held (from the mission and status;
    /// LandSandBoat's key item rewards, the names its scripts give).
    pub fn mission_key_items(self, keys: &KeyItems) -> Vec<&'static str> {
        let Some(m) = self.later(keys) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if m == DAUGHTER_OF_A_KNIGHT && self.status == 5 {
            out.push(CERNUNNOS_RESIN);
        }
        if m > DAUGHTER_OF_A_KNIGHT {
            out.push(TREANT_TONIC);
        }
        if m > AFFAIRS_OF_STATE {
            out.push(BORELS_LETTER);
        }
        // re842: LandSandBoat never takes it back.
        if m >= A_NATION_ON_THE_BRINK {
            out.push(HATCH_KEY);
        }
        // re855: mission 17's reward (mission 18 does not take it).
        if m > NORTHLAND_EXPOSURE {
            out.push(SHADOW_BUG);
        }
        // re870: missions 22-24's bugs (spent entering an instance).
        self.bug_key_items(m, &mut out);
        // re906: missions 31 and 32's flares.
        self.storm_key_items(m, &mut out);
        self.epilogue_key_items(m, &mut out);
        out
    }
    /// re835: Raustigne (Southern San d'Oria [S]): mission 9's 86 (status
    /// 1) and mission 11's 87 (complete). `None`: his own talk answers.
    pub fn raustigne(&mut self, keys: &KeyItems) -> Option<Step> {
        let a = i32::from(self.quests.allegiance());
        match self.later(keys)? {
            DANCERS_IN_DISTRESS if self.status == 0 => {
                self.status = 1;
                Some(Self::play(
                    SOUTHERN_SAN_DORIA_S,
                    DANCERS_EVENT,
                    Some([a, 10, 1, 1, 3, 4, 8, 3]),
                ))
            }
            A_SPOONFUL_OF_SUGAR => Some(self.advance(
                SOUTHERN_SAN_DORIA_S,
                SPOONFUL_EVENT,
                Some([a, 7, 0, 0, 0, 0, 3, 4095]),
                Vec::new(),
            )),
            // re861: mission 20's 147 (allegiance, 16, 1) completes it.
            ON_THIN_ICE => Some(self.advance(
                SOUTHERN_SAN_DORIA_S,
                THIN_ICE_EVENT,
                Some([a, 16, 1, 0, 0, 0, 0, 0]),
                Vec::new(),
            )),
            // re870: missions 21 and 25.
            m @ (PROOF_OF_VALOR | THE_WILL_OF_THE_WORLD) => self.later_raustigne(m),
            _ => None,
        }
    }
    /// re861: Regal Pawprints `n` (1-7, LandSandBoat's script suffix) of
    /// Beaucedine Glacier [S]. Mission 18: pawprints 3-7 play their
    /// minigame (n + 5) while its status bit is unwon (the answer read
    /// back wins it, [`Step::pawprint`]); the first plays 14 once all five
    /// are won and completes it. Mission 19: the second plays 15 (status
    /// 1); at status 1 it calls up Count Halphas (LandSandBoat's
    /// `UNWANTED_ATTENTION`) or, while he is up, answers with
    /// `NOW_IS_NOT_THE_TIME` (engaged) or `UNUSUAL_PRESENCE`; at status 2
    /// it plays 16 (status 3) with LandSandBoat's `setPos` re-entry.
    /// `None`: nothing (LandSandBoat's sections inactive).
    pub fn pawprints(&mut self, keys: &KeyItems, n: u8, halphas: Halphas) -> Option<Step> {
        self.pawprints_on(keys, n, halphas, 0)
    }
    /// re870: [`Progress::pawprints`] on Vana'diel day `today` (missions 23
    /// and 24: the first pawprint gives the spent bug again once the day
    /// is reached; the eighth plays mission 23's 20).
    pub fn pawprints_on(
        &mut self,
        keys: &KeyItems,
        n: u8,
        halphas: Halphas,
        today: u32,
    ) -> Option<Step> {
        match (self.later(keys)?, n) {
            (m @ (DUNGEONS_AND_DANCERS | DISTORTER_OF_TIME), _) => self.bug_pawprints(m, n, today),
            (TRAITOR_IN_THE_MIDST, 3..=7) => {
                let bit = n - 3;
                (self.status & (1 << bit) == 0).then(|| Step {
                    pawprint: Some(Pawprint {
                        bit,
                        required: if n <= 5 { PAWPRINT_TIME } else { 0 },
                    }),
                    ..Self::play(
                        BEAUCEDINE_GLACIER_S,
                        PAWPRINT_EVENT_BASE + u16::from(n),
                        None,
                    )
                })
            }
            (TRAITOR_IN_THE_MIDST, 1) if self.status == PAWPRINTS_WON => Some(self.advance(
                BEAUCEDINE_GLACIER_S,
                PAWPRINTS_FINALE,
                Some(PAWPRINTS_FINALE_PARAMS),
                Vec::new(),
            )),
            (BETRAYAL_AT_BEAUCEDINE, 2) => match self.status {
                0 => {
                    self.status = 1;
                    Some(Self::play(
                        BEAUCEDINE_GLACIER_S,
                        BETRAYAL_EVENT,
                        Some(BETRAYAL_PARAMS),
                    ))
                }
                1 if !halphas.up => Some(Step {
                    call: true,
                    ..Self::page(text::UNWANTED_ATTENTION)
                }),
                1 if halphas.engaged => Some(Self::page(text::NOW_IS_NOT_THE_TIME)),
                1 => Some(Self::page(text::UNUSUAL_PRESENCE)),
                2 => {
                    self.status = 3;
                    Some(Step {
                        reenter: Some(BETRAYAL_REENTRY),
                        ..Self::play(
                            BEAUCEDINE_GLACIER_S,
                            BETRAYAL_AFTER,
                            Some(BETRAYAL_AFTER_PARAMS),
                        )
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }
    /// re861: a minigame won (its status bit; mission 18 only).
    pub fn win_pawprint(&mut self, keys: &KeyItems, bit: u8) -> bool {
        if self.later(keys) != Some(TRAITOR_IN_THE_MIDST) || bit > 4 {
            return false;
        }
        let was = self.status;
        self.status |= 1 << bit;
        self.status != was
    }
    /// re861: whether Count Halphas is wanted (mission 19 at status 1).
    pub fn halphas_wanted(self, keys: &KeyItems) -> bool {
        self.later(keys) == Some(BETRAYAL_AT_BEAUCEDINE) && self.status == 1
    }
    /// re861: Count Halphas defeated: status 2 (LandSandBoat's
    /// `onMobDeath`). `true` when it counted.
    pub fn halphas_defeated(&mut self, keys: &KeyItems) -> bool {
        if !self.halphas_wanted(keys) {
            return false;
        }
        self.status = 2;
        true
    }
    /// re861: the Regal Pawprints number (1-7) of owned row `id`.
    pub fn pawprint_number(id: u32) -> Option<u8> {
        // re870: and the eighth (mission 23).
        if id == REGAL_PAWPRINTS_EIGHT.0 {
            return Some(8);
        }
        REGAL_PAWPRINTS
            .iter()
            .position(|(row, _)| *row == id)
            .map(|i| i as u8 + 1)
    }
    /// re835: the Elegant Footprints of Jugner Forest [S] (mission 9). At
    /// status 1 the quiz (2; the engine has no update round trip, so the
    /// event starts with the reply LandSandBoat sends at its end: the
    /// chosen item, `roll` 1-3), status 2 and a must-zone. At status 2,
    /// after a zone, carrying the chosen item: 3 takes it and completes
    /// the mission; else Lilisette's reminder of the item.
    pub fn elegant_footprints(
        &mut self,
        keys: &KeyItems,
        carried: impl Fn(crate::inventory::Item) -> bool,
        roll: u8,
    ) -> Option<Step> {
        if self.later(keys)? != DANCERS_IN_DISTRESS {
            return None;
        }
        match self.status {
            1 => {
                let choice = roll.clamp(1, 3);
                self.status = 2;
                self.option = choice;
                self.flags |= MUST_ZONE;
                Some(Self::play(
                    JUGNER_FOREST_S,
                    QUIZ_EVENT,
                    Some([0, 0, 0, 0, 0, 0, 0, i32::from(choice)]),
                ))
            }
            2 => {
                let item = self.quiz_item()?;
                if !self.must_zone() && carried(item) {
                    let choice = i32::from(self.option);
                    let mut step = self.advance(
                        JUGNER_FOREST_S,
                        QUIZ_DONE,
                        Some([0, 0, 0, 0, 0, 0, 0, choice]),
                        Vec::new(),
                    );
                    step.take = Some(item);
                    Some(step)
                } else {
                    Some(Self::page(
                        text::LILISETTE_IS_PREPARING.replace("{item}", item.label()),
                    ))
                }
            }
            _ => None,
        }
    }
    /// re835: Amaura (Southern San d'Oria, mission 10) on Vana'diel day
    /// `today`, `bulb` a Cernunnos Bulb carried. `None`: her own talk
    /// answers.
    pub fn amaura(&mut self, keys: &KeyItems, bulb: bool, today: u32) -> Option<Step> {
        if self.later(keys)? != DAUGHTER_OF_A_KNIGHT {
            return None;
        }
        let z = SOUTHERN_SAN_DORIA;
        match self.status {
            0 => {
                self.status = 1;
                Some(Self::play(z, AMAURA_ASK, Some([0, 2, 0, 0, 0, 0, 0, 0])))
            }
            1 if bulb => {
                self.status = 2;
                Some(Self::play(z, AMAURA_BULB, Some([0, 2, 0, 0, 0, 0, 0, 0])))
            }
            1 if self.flags & AMAURA_ASKED == 0 => {
                self.flags |= AMAURA_ASKED;
                Some(Self::play(z, AMAURA_NO_BULB, None))
            }
            3 if self.flags & ONCE == 0 => {
                self.flags |= ONCE;
                Some(Self::play(z, AMAURA_PLANT, None))
            }
            5 => {
                self.status = 6;
                self.flags = MUST_ZONE;
                self.day = (today.wrapping_add(1) & 0xffff) as u16;
                Some(Step {
                    notes: vec![RESIN_HANDED],
                    ..Self::play(z, AMAURA_RESIN, Some([0, 0, 0, 31, 0, 0, 1, 0]))
                })
            }
            6 if !self.must_zone() && self.day_reached(today) => {
                Some(self.advance(z, AMAURA_DONE, None, vec![GOT_TONIC]))
            }
            6 if self.flags & ONCE == 0 => {
                self.flags |= ONCE | MUST_ZONE;
                Some(Self::play(z, AMAURA_WAIT, None))
            }
            _ => None,
        }
    }
    /// Whether `today` has reached the recorded day (LandSandBoat's
    /// `Timer <= VanadielUniqueDay()`, read within 32,768 days).
    fn day_reached(self, today: u32) -> bool {
        ((today & 0xffff) as u16).wrapping_sub(self.day) < 0x8000
    }
    /// re835: the Humus-rich Earth of Jugner Forest [S] (mission 10): with
    /// a Cernunnos Bulb at status 2 the bulb is planted (status 3).
    pub fn humus_past(&mut self, keys: &KeyItems, bulb: bool) -> Option<Step> {
        if self.later(keys)? != DAUGHTER_OF_A_KNIGHT {
            return None;
        }
        let item = crate::inventory::Item::CernunnosBulb.label();
        match self.status {
            2 if bulb => {
                self.status = 3;
                Some(Step {
                    take: Some(crate::inventory::Item::CernunnosBulb),
                    ..Self::page(text::YOU_PLANT.replace("{item}", item))
                })
            }
            2 => Some(Self::page(
                text::IDEAL_PLACE_TO_PLANT.replace("{item}", item),
            )),
            3 => Some(Self::page(text::PLANTED_HERE.replace("{item}", item))),
            _ => None,
        }
    }
    /// re835: the Humus-rich Earth of today's Jugner Forest (mission 10):
    /// 33 at status 3 (status 4); at status 4 Cernunnos is called up
    /// (`called` once he is), and after his defeat (`defeated`, a session
    /// variable as LandSandBoat's local one) 34 hands over the Cernunnos
    /// Resin (status 5).
    pub fn humus_present(&mut self, keys: &KeyItems, called: bool, defeated: bool) -> Option<Step> {
        if self.later(keys)? != DAUGHTER_OF_A_KNIGHT {
            return None;
        }
        let z = JUGNER_FOREST;
        match self.status {
            3 => {
                self.status = 4;
                Some(Self::play(
                    z,
                    HUMUS_SPROUT,
                    Some([104, 0, 0, 53, 0, 0, 0, 0]),
                ))
            }
            4 if defeated => {
                self.status = 5;
                Some(Step {
                    notes: vec![GOT_RESIN],
                    ..Self::play(z, HUMUS_RESIN, Some([104, 300, 200, 100, 0, 1648, 0, 0]))
                })
            }
            4 if !called => Some(Step {
                call: true,
                ..Self::page(text::DRAWN_UNWANTED_ATTENTION)
            }),
            4 => Some(Self::page(text::SENSE_UNUSUAL_PRESENCE)),
            5 => Some(Self::page(text::DELIVER_TO_AMAURA)),
            _ => None,
        }
    }
    /// re835: whether Cernunnos answers mission 10's call (status 4).
    pub fn cernunnos_wanted(self, keys: &KeyItems) -> bool {
        self.later(keys) == Some(DAUGHTER_OF_A_KNIGHT) && self.status == 4
    }
    /// re835: Velda-Galda (Windurst Waters [S]): mission 12 (178 first,
    /// 179 second; 180 while Bastok's reply is awaited) and mission 13's
    /// 180.
    pub fn velda_galda(&mut self, keys: &KeyItems) -> Option<Step> {
        let z = WINDURST_WATERS_S;
        match (self.later(keys)?, self.status) {
            (AFFAIRS_OF_STATE, 0) => {
                self.status = 1;
                self.flags |= WINDURST_FIRST;
                Some(Self::play(z, VELDA_FIRST, Some([3, 2, 0, 0, 0, 0, 0, 0])))
            }
            (AFFAIRS_OF_STATE, _) if self.flags & WINDURST_FIRST != 0 => Some(Self::play(
                z,
                VELDA_WAITING,
                Some([94, 7, 0, 0, 0, 0, 0, 0]),
            )),
            (AFFAIRS_OF_STATE, _) => {
                let a = i32::from(self.quests.allegiance());
                Some(self.advance(
                    z,
                    VELDA_SECOND,
                    Some([a, 0, 1, 0, 0, 0, 0, 0]),
                    vec![GOT_LETTER],
                ))
            }
            (BORNE_BY_THE_WIND, _) => Some(Self::play(
                z,
                VELDA_WAITING,
                Some([94, 3, 0, 0, 0, 0, 0, 0]),
            )),
            _ => None,
        }
    }
    /// re835: Radford (Bastok Markets [S]): mission 12 (175 first, 176
    /// second; 177 while Windurst's reply is awaited) and mission 13's 177.
    pub fn radford(&mut self, keys: &KeyItems) -> Option<Step> {
        let z = BASTOK_MARKETS_S;
        match (self.later(keys)?, self.status) {
            (AFFAIRS_OF_STATE, 0) => {
                self.status = 1;
                Some(Self::play(
                    z,
                    RADFORD_FIRST,
                    Some([2, 27, 0, 0, 0, 0, 1, 4095]),
                ))
            }
            (AFFAIRS_OF_STATE, _) if self.flags & WINDURST_FIRST == 0 => Some(Self::play(
                z,
                RADFORD_WAITING,
                Some([87, 55, 0, 0, 0, 0, 1, 4095]),
            )),
            (AFFAIRS_OF_STATE, _) => Some(self.advance(
                z,
                RADFORD_SECOND,
                Some([3, 75, 1, 0, 0, 0, 4095, 0]),
                vec![GOT_LETTER],
            )),
            (BORNE_BY_THE_WIND, _) => Some(Self::play(
                z,
                RADFORD_WAITING,
                Some([87, 23, 0, 0, 0, 0, 0, 0]),
            )),
            _ => None,
        }
    }
    /// re835: the Bulwark Gate of Sauromugue Champaign [S]: mission 13's 5
    /// (the Underpass Hatch Key; mission 14 current), then mission 14's
    /// reminder. Mission 14 continues at Batallia Downs [S]'s Underpass
    /// Hatch into the Everbloom Hollow instance, which the engine does not
    /// serve (not baked).
    pub fn bulwark_gate(&mut self, keys: &KeyItems) -> Option<Step> {
        match self.later(keys)? {
            BORNE_BY_THE_WIND => Some(self.advance(
                SAUROMUGUE_CHAMPAIGN_S,
                BULWARK_EVENT,
                Some([98, 0, 2963, 0, 0, 0, 1, 0]),
                vec![GOT_KEY],
            )),
            A_NATION_ON_THE_BRINK => Some(Self::page(text::SURRENDER_CEREMONY_HASTE)),
            // re870: mission 27.
            THE_SCENT_OF_BATTLE => Some(self.scent_gate()),
            // re906: mission 35.
            FLIGHT_OF_THE_LION => Some(self.lion_gate()),
            _ => None,
        }
    }
    /// re835: leaving an area clears missions 9 and 10's must-zone and
    /// once-per-zone marks (LandSandBoat's `mustZone` and local variables).
    pub fn zoned(&mut self) {
        self.flags &= !(MUST_ZONE | ONCE);
        self.epilogue_zoned();
    }
    /// re835: the extension beside the save (`world_host::mission_progress`):
    /// the true mission past [`LAST_RECORDED`], its status and variables;
    /// `None` while the WTG1 record holds the whole progress.
    pub fn extension(self) -> Option<[u8; EXTENSION_SIZE]> {
        let m = self.mission.filter(|m| *m > LAST_RECORDED)?;
        // re842: past what v118 reads, mission 14 at status 0 (the rest in
        // `.coalition`, [`Progress::story`]).
        if self.story().is_some() {
            return Some([LAST_EXTENDED, 0, 0, 0, 0, 0]);
        }
        let d = self.day.to_le_bytes();
        Some([m, self.status, self.option, self.flags, d[0], d[1]])
    }
    /// re842: the mission and status beside the save in `.coalition`, when
    /// the re835 extension cannot hold them (mission 14 past status 0, or
    /// a later mission).
    pub fn story(self) -> Option<[u8; 2]> {
        let m = self.mission?;
        // re847: past what v119 reads, mission 15 at status 0 (the rest in
        // `.extras`, [`Progress::later_story`]).
        if m > LAST_STORIED {
            return Some([LAST_STORIED, 0]);
        }
        (m > LAST_EXTENDED || (m == LAST_EXTENDED && self.status > 0)).then_some([m, self.status])
    }
    /// re847: the mission and status beside the save in `.extras` when
    /// `.coalition` cannot hold them (a mission past Crossroads of Time).
    /// re855: past what v120/v121 read there, mission 17 at status 0 (the
    /// rest in the later-story entry, [`Progress::latest_story`]).
    pub fn later_story(self) -> Option<[u8; 2]> {
        let m = self.mission.filter(|m| *m > LAST_STORIED)?;
        if m > LAST_EXTRAS {
            return Some([LAST_EXTRAS, 0]);
        }
        Some([m, self.status])
    }
    /// re855: the mission and status `.extras`' later-story entry holds
    /// (`world_host::extras`): a mission past Northland Exposure.
    pub fn latest_story(self) -> Option<[u8; 2]> {
        let m = self.mission.filter(|m| *m > LAST_EXTRAS)?;
        // re861: past what v122/v123 read there, mission 18 at status 0
        // (the rest in the entry's deeper bytes, [`Progress::deepest_story`]).
        if self.deepest_story().is_some() {
            return Some([LAST_LATER, 0]);
        }
        Some([m, self.status])
    }
    /// re861: the mission and status the later-story entry's deeper bytes
    /// hold (`world_host::extras`): a mission past Traitor in the Midst, or
    /// that one past status 0.
    pub fn deepest_story(self) -> Option<[u8; 2]> {
        let m = self.mission?;
        // re870: past what v124/v125 read there, mission 21 at status 0
        // (the rest in `.extras`' wings entry, [`Progress::wings_story`]).
        if self.wings_story().is_some() {
            return Some([LAST_DEEPER, 0]);
        }
        (m > LAST_LATER || (m == LAST_LATER && self.status > 0)).then_some([m, self.status])
    }
    /// re861: the progress with its deeper bytes applied: only onto
    /// Traitor in the Midst at status 0 (as the later-story entry holds a
    /// later state) and only when valid; else unchanged.
    pub fn with_deepest_story(self, b: [u8; 2], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_LATER) || self.status != 0 {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            ..self
        };
        if p.deepest_story().is_some() && p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re855: the progress with its later-story entry applied: only onto
    /// Northland Exposure at status 0 (as the older `.extras` story holds a
    /// later mission) and only when valid; else unchanged.
    pub fn with_latest_story(self, b: [u8; 2], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_EXTRAS) || self.status != 0 || b[0] <= LAST_EXTRAS {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            ..self
        };
        if p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re847: the progress with its `.extras` story applied: only onto
    /// Crossroads of Time at status 0 (as `.coalition` holds a later
    /// mission) and only when valid; else unchanged.
    pub fn with_later_story(self, b: [u8; 2], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_STORIED) || self.status != 0 || b[0] <= LAST_STORIED {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            ..self
        };
        if p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re842: the progress with its `.coalition` story applied: only onto
    /// mission 14 at status 0 (as the extension holds it) and only when
    /// valid; else unchanged.
    pub fn with_story(self, b: [u8; 2], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_EXTENDED) || self.status != 0 {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            ..self
        };
        if p.story().is_some() && p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re842: Batallia Downs [S]'s Underpass Hatch on mission 14: 3 at
    /// status 0 or 1 (status 1; the hatch then leads into Everbloom
    /// Hollow, `gate_passages`).
    pub fn underpass_hatch(&mut self, keys: &KeyItems) -> Option<Step> {
        if self.later(keys)? != A_NATION_ON_THE_BRINK || self.status > 1 {
            return None;
        }
        self.status = 1;
        Some(Self::play(
            BATALLIA_DOWNS_S,
            HATCH_EVENT,
            Some(HATCH_PARAMS),
        ))
    }
    /// re842: whether the Everbloom Hollow battle is wanted (mission 14 at
    /// status 1).
    pub fn nation_battle_wanted(self, keys: &KeyItems) -> bool {
        self.later(keys) == Some(A_NATION_ON_THE_BRINK) && self.status == 1
    }
    /// re842: the Everbloom Hollow battle won: status 2.
    pub fn nation_battle_won(&mut self, keys: &KeyItems) -> bool {
        if !self.nation_battle_wanted(keys) {
            return false;
        }
        self.status = 2;
        true
    }
    /// re842: mission 14's arrivals in Batallia Downs [S] (LandSandBoat's
    /// `onZoneIn` by status: 4 with its update reply's parameters, 20, 21,
    /// each with the `setPos` re-entry; 22 completes it).
    fn nation_arrival(&mut self) -> Option<Step> {
        let a = i32::from(self.quests.allegiance());
        let again = |event, params, status: u8, me: &mut Self| {
            me.status = status;
            Some(Step {
                reenter: Some(NATION_REENTRY),
                ..Self::play(BATALLIA_DOWNS_S, event, params)
            })
        };
        match self.status {
            2 => again(NATION_RETURN, Some([a, 0, 1756, 0, 0, 0, 0, 0]), 3, self),
            3 => again(NATION_SECOND, None, 4, self),
            4 => again(NATION_THIRD, None, 5, self),
            5 => {
                let mut step =
                    self.advance(BATALLIA_DOWNS_S, NATION_DONE, None, vec![NATION_DONE_LINE]);
                step.give = Some(crate::inventory::Item::JeunoanFlag);
                Some(step)
            }
            _ => None,
        }
    }
    /// re835: the progress with an extension applied: only onto a record
    /// at [`LAST_RECORDED`] (as the WTG1 record holds a later mission) and
    /// only when the result is valid; else the progress unchanged.
    pub fn with_extension(self, b: [u8; EXTENSION_SIZE], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_RECORDED)
            || self.status != 0
            || b[0] <= LAST_RECORDED
            || b[0] > LAST_EXTENDED
        {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            option: b[2],
            flags: b[3],
            day: u16::from_le_bytes([b[4], b[5]]),
            ..self
        };
        if p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re835: a trusted verification seed (the viewer's warp seed
    /// `wings:N`): mission `m` (8-13, LandSandBoat's id 7-12, plus 13)
    /// current at status `n`, mission 8's gate met (Fire in the Hole
    /// complete, which no served chain reaches: verification only).
    pub fn wings_seed(m: u8, n: u8) -> Result<Self, String> {
        let mut quests = Log::verification_seed(crate::crystal_war::WRATH_OF_THE_GRIFFON, 0)?;
        quests.complete(crate::crystal_war::WRATH_OF_THE_GRIFFON);
        quests.begin(crate::crystal_war::FIRE_IN_THE_HOLE);
        quests.complete(crate::crystal_war::FIRE_IN_THE_HOLE);
        let p = Self {
            mission: Some(m),
            status: n,
            option: u8::from(m == DANCERS_IN_DISTRESS && n == 2),
            quests,
            ..Self::default()
        };
        if !(IN_THE_NAME_OF_THE_FATHER..=LAST_KNOWN).contains(&m) || !status_fits(p.mission, n) {
            return Err("Unknown Wings of the Goddess verification seed".into());
        }
        Ok(p)
    }
    /// re861: a trusted verification seed (the viewer's `wingstatus:N`,
    /// after `wings:M0`): the current mission at status `n`. Never a
    /// gameplay path.
    pub fn status_seed(self, n: u8, keys: &KeyItems) -> Result<Self, String> {
        let p = Self { status: n, ..self };
        p.validate(keys)?;
        Ok(p)
    }
    /// re842: a trusted verification seed (the viewer's warp seeds
    /// `perils:N`, `haze:N`, `light:N`): mission 8 current at status 0
    /// (its gate not met) with the Crystal War log of
    /// `crystal_war::Log::story_seed`. Never a gameplay path.
    pub fn story_seed(quest: u8, n: u8) -> Result<Self, String> {
        Ok(Self {
            mission: Some(IN_THE_NAME_OF_THE_FATHER),
            quests: Log::story_seed(quest, n)?,
            ..Self::default()
        })
    }
    /// re814: a trusted verification seed (the viewer's warp seed
    /// `purple:N`): mission 7 current at status `n` (0-2), mission 4's gate
    /// met as for `queen:N`. Never a gameplay path.
    pub fn purple_seed(n: u8) -> Result<Self, String> {
        if n > 2 {
            return Err("Unknown mission 7 verification seed".into());
        }
        Ok(Self {
            mission: Some(PURPLE_THE_NEW_BLACK),
            status: n,
            ..Self::verification_seed(0)?
        })
    }
    /// re813: a trusted verification seed (the viewer's warp seed
    /// `queen:N`): mission 4 current at status `n` with its gate met (Wrath
    /// of the Griffon complete). Never a gameplay path.
    pub fn verification_seed(n: u8) -> Result<Self, String> {
        if n > MISSION_FOUR_LAST_STATUS {
            return Err("Unknown mission 4 verification seed".into());
        }
        let mut quests = Log::verification_seed(crate::crystal_war::WRATH_OF_THE_GRIFFON, 0)?;
        quests.complete(crate::crystal_war::WRATH_OF_THE_GRIFFON);
        Ok(Self {
            mission: Some(THE_QUEEN_OF_THE_DANCE),
            maws: 0,
            status: n,
            quests,
            ..Self::default()
        })
    }
    /// Registrations and missions only grow.
    pub fn retains_history(self, previous: Self) -> bool {
        self.maws & previous.maws == previous.maws
            && self.mission.unwrap_or(0) >= previous.mission.unwrap_or(0)
            && self.quests.retains_history(previous.quests)
    }
    /// The record against the key items: a registered maw or a mission
    /// past the first needs the Pure White Feather.
    pub fn validate(self, keys: &KeyItems) -> Result<(), String> {
        if self.maws >> MAW_SLOTS != 0 {
            return Err("Wings of the Goddess record registers an unknown maw".into());
        }
        if self.mission.is_some_and(|m| m > LAST_KNOWN) {
            return Err("Wings of the Goddess record holds an unknown mission".into());
        }
        if (self.used() || self.quests.used()) && !keys.has(KeyItem::PureWhiteFeather) {
            return Err("Wings of the Goddess progress requires the Pure White Feather".into());
        }
        self.quests.validate()?;
        if !status_fits(self.mission, self.status) {
            return Err("Invalid Wings of the Goddess mission status".into());
        }
        // re835: missions 9-12's variables, only where they are used.
        let vars_ok = match self.mission {
            Some(DANCERS_IN_DISTRESS) => {
                self.flags & !MUST_ZONE == 0
                    && self.day == 0
                    && if self.status == 2 {
                        (1..=3).contains(&self.option)
                    } else {
                        self.option == 0 && self.flags == 0
                    }
            }
            Some(DAUGHTER_OF_A_KNIGHT) => {
                self.option == 0
                    && self.flags & !(MUST_ZONE | AMAURA_ASKED | ONCE) == 0
                    && (self.status == 6 || self.day == 0)
            }
            Some(AFFAIRS_OF_STATE) => {
                self.option == 0
                    && self.day == 0
                    && self.flags & !WINDURST_FIRST == 0
                    && (self.status == 1 || self.flags == 0)
            }
            // re870: missions 21-30's variables ([`valor`]).
            Some(m) if m >= PROOF_OF_VALOR => self.later_vars_fit(m),
            _ => self.option == 0 && self.flags == 0 && self.day == 0,
        };
        let petition_ok = self.petition == 0 || self.mission == Some(PROOF_OF_VALOR);
        if !vars_ok || !petition_ok || self.flags & !EXT_FLAGS != 0 {
            return Err("Invalid Wings of the Goddess mission variables".into());
        }
        if self.mission == Some(CAVERNOUS_MAWS) {
            return Err("Noncanonical Wings of the Goddess mission".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&REVISION.to_le_bytes());
            // re835: a mission past the record's last is recorded as
            // that one at status 0 (its true progress rides beside the
            // save, [`Progress::extension`]).
            let later = self.mission.is_some_and(|m| m > LAST_RECORDED);
            out[8] = if later {
                LAST_RECORDED
            } else {
                self.mission.unwrap_or(0xff)
            };
            out[9] = if later { 0 } else { self.status };
            out[10..12].copy_from_slice(&self.maws.to_le_bytes());
        }
        out
    }
    /// Decode a record slot (all zero: unused).
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong Wings of the Goddess record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != MAGIC
            || bytes[4..8] != REVISION.to_le_bytes()
            || bytes[12..].iter().any(|b| *b != 0)
        {
            return Err("Invalid Wings of the Goddess record".into());
        }
        let p = Self {
            mission: (bytes[8] != 0xff).then_some(bytes[8]),
            maws: u16::from_le_bytes([bytes[10], bytes[11]]),
            status: bytes[9],
            ..Self::default()
        };
        if !p.used() {
            return Err("Noncanonical empty Wings of the Goddess record".into());
        }
        if p.maws >> MAW_SLOTS != 0
            || p.mission.is_some_and(|m| m > LAST_RECORDED || m == 0)
            || !status_fits(p.mission, p.status)
        {
            return Err("Invalid Wings of the Goddess record".into());
        }
        Ok(p)
    }
}

/// re813: the owned events missions 4 and 5 play, with the parameters the
/// engine sends (the certification candidates and captures; mission 5's
/// with Wrath of the Griffon as the met gate).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let carried = |z| crate::warp_network::carried(z);
    let mut out = Vec::new();
    if carried(SOUTHERN_SAN_DORIA_S) {
        out.push((
            SOUTHERN_SAN_DORIA_S,
            MISSION_FOUR_TRY,
            MISSION_FOUR_TRY_PARAMS,
        ));
        out.push((SOUTHERN_SAN_DORIA_S, MISSION_FOUR_NO_TICKET, [0; 8]));
        out.push((
            SOUTHERN_SAN_DORIA_S,
            MISSION_FOUR_ENTER,
            MISSION_FOUR_ENTER_PARAMS,
        ));
        out.push((
            SOUTHERN_SAN_DORIA_S,
            MISSION_FOUR_DANCE,
            MISSION_FOUR_DANCE_PARAMS,
        ));
        out.push((
            SOUTHERN_SAN_DORIA_S,
            MISSION_FOUR_FINALE,
            MISSION_FOUR_FINALE_PARAMS,
        ));
    }
    if carried(UPPER_JEUNO) {
        out.push((UPPER_JEUNO, MISSION_FOUR_TICKET, [0; 8]));
    }
    if carried(EAST_RONFAURE_S) && carried(SOUTHERN_SAN_DORIA_S) {
        out.push((
            EAST_RONFAURE_S,
            MISSION_FIVE_EVENT,
            [0, 1, 0, 0, 0, 7_733_257, 0, 0],
        ));
    }
    // re814: missions 6 and 7 (La Vaule [S]); the win event with a
    // one-minute clear.
    if carried(LA_VAULE_S) {
        out.push((LA_VAULE_S, MISSION_SIX_EVENT, [0; 8]));
        out.push((
            LA_VAULE_S,
            MISSION_SEVEN_GATEWAY,
            MISSION_SEVEN_GATEWAY_PARAMS,
        ));
        out.push((LA_VAULE_S, BATTLEFIELD_MENU, BATTLEFIELD_MENU_PARAMS));
        out.push((
            LA_VAULE_S,
            BATTLEFIELD_WIN,
            Field {
                remaining: BATTLEFIELD_LIMIT - 3600,
                elapsed: 3600,
            }
            .win_params(),
        ));
        out.push((LA_VAULE_S, BATTLEFIELD_EXIT, [0; 8]));
        out.push((LA_VAULE_S, MISSION_SEVEN_FINALE, [0; 8]));
    }
    // re835: missions 8-13 (San d'Oria allegiance; the quiz with its first
    // item).
    let rows: [(u16, u16, [i32; 8]); 39] = [
        (
            SOUTHERN_SAN_DORIA_S,
            FATHER_EVENT,
            [1, 13, 0, 1, 3, 4, 8, 3],
        ),
        // re847: missions 15 and 16.
        (SOUTHERN_SAN_DORIA_S, CROSSROADS_EVENT, [0; 8]),
        (
            SOUTHERN_SAN_DORIA_S,
            SANDSWEPT_EVENT,
            [1, 0, 0, 0, 0, 0, 0, 4095],
        ),
        (
            SOUTHERN_SAN_DORIA_S,
            DANCERS_EVENT,
            [1, 10, 1, 1, 3, 4, 8, 3],
        ),
        (
            SOUTHERN_SAN_DORIA_S,
            SPOONFUL_EVENT,
            [1, 7, 0, 0, 0, 0, 3, 4095],
        ),
        (JUGNER_FOREST_S, QUIZ_EVENT, [0, 0, 0, 0, 0, 0, 0, 1]),
        (JUGNER_FOREST_S, QUIZ_DONE, [0, 0, 0, 0, 0, 0, 0, 1]),
        (SOUTHERN_SAN_DORIA, AMAURA_ASK, [0, 2, 0, 0, 0, 0, 0, 0]),
        (SOUTHERN_SAN_DORIA, AMAURA_NO_BULB, [0; 8]),
        (SOUTHERN_SAN_DORIA, AMAURA_BULB, [0, 2, 0, 0, 0, 0, 0, 0]),
        (SOUTHERN_SAN_DORIA, AMAURA_PLANT, [0; 8]),
        (SOUTHERN_SAN_DORIA, AMAURA_RESIN, [0, 0, 0, 31, 0, 0, 1, 0]),
        (SOUTHERN_SAN_DORIA, AMAURA_WAIT, [0; 8]),
        (SOUTHERN_SAN_DORIA, AMAURA_DONE, [0; 8]),
        (JUGNER_FOREST, HUMUS_SPROUT, [104, 0, 0, 53, 0, 0, 0, 0]),
        (
            JUGNER_FOREST,
            HUMUS_RESIN,
            [104, 300, 200, 100, 0, 1648, 0, 0],
        ),
        (WINDURST_WATERS_S, VELDA_FIRST, [3, 2, 0, 0, 0, 0, 0, 0]),
        (WINDURST_WATERS_S, VELDA_SECOND, [1, 0, 1, 0, 0, 0, 0, 0]),
        (WINDURST_WATERS_S, VELDA_WAITING, [94, 7, 0, 0, 0, 0, 0, 0]),
        (
            BASTOK_MARKETS_S,
            RADFORD_FIRST,
            [2, 27, 0, 0, 0, 0, 1, 4095],
        ),
        (
            BASTOK_MARKETS_S,
            RADFORD_SECOND,
            [3, 75, 1, 0, 0, 0, 4095, 0],
        ),
        (
            BASTOK_MARKETS_S,
            RADFORD_WAITING,
            [87, 55, 0, 0, 0, 0, 1, 4095],
        ),
        (
            SAUROMUGUE_CHAMPAIGN_S,
            BULWARK_EVENT,
            [98, 0, 2963, 0, 0, 0, 1, 0],
        ),
        // re842: mission 14 in Batallia Downs [S].
        (BATALLIA_DOWNS_S, HATCH_EVENT, HATCH_PARAMS),
        (BATALLIA_DOWNS_S, NATION_RETURN, [1, 0, 1756, 0, 0, 0, 0, 0]),
        (BATALLIA_DOWNS_S, NATION_SECOND, [0; 8]),
        (BATALLIA_DOWNS_S, NATION_THIRD, [0; 8]),
        (BATALLIA_DOWNS_S, NATION_DONE, [0; 8]),
        // re855: mission 17.
        (BEAUCEDINE_GLACIER_S, NORTHLAND_EVENT, [0; 8]),
        // re861: missions 18-20.
        (BEAUCEDINE_GLACIER_S, 8, [0; 8]),
        (BEAUCEDINE_GLACIER_S, 9, [0; 8]),
        (BEAUCEDINE_GLACIER_S, 10, [0; 8]),
        (BEAUCEDINE_GLACIER_S, 11, [0; 8]),
        (BEAUCEDINE_GLACIER_S, 12, [0; 8]),
        (
            BEAUCEDINE_GLACIER_S,
            PAWPRINTS_FINALE,
            PAWPRINTS_FINALE_PARAMS,
        ),
        (BEAUCEDINE_GLACIER_S, BETRAYAL_EVENT, BETRAYAL_PARAMS),
        (BEAUCEDINE_GLACIER_S, BETRAYAL_AFTER, BETRAYAL_AFTER_PARAMS),
        (BEAUCEDINE_GLACIER_S, BETRAYAL_DONE, [0; 8]),
        (
            SOUTHERN_SAN_DORIA_S,
            THIN_ICE_EVENT,
            [1, 16, 1, 0, 0, 0, 0, 0],
        ),
    ];
    out.extend(rows.into_iter().filter(|(z, _, _)| carried(*z)));
    // re870: missions 21-30.
    out.extend(later_scenes().into_iter().filter(|(z, _, _)| carried(*z)));
    // re906: missions 31 and 32.
    out.extend(storm_scenes().into_iter().filter(|(z, _, _)| carried(*z)));
    out
}

/// re813: a mission status other than 0 only on mission 4 (0-4); re814:
/// and on mission 7 (0-2).
fn status_fits(mission: Option<u8>, status: u8) -> bool {
    status == 0
        || (mission == Some(THE_QUEEN_OF_THE_DANCE) && status <= MISSION_FOUR_LAST_STATUS)
        || (mission == Some(PURPLE_THE_NEW_BLACK) && status <= 2)
        // re835: missions 9 (0-2), 10 (0-6) and 12 (0-1).
        || (mission == Some(DANCERS_IN_DISTRESS) && status <= 2)
        || (mission == Some(DAUGHTER_OF_A_KNIGHT) && status <= 6)
        || (mission == Some(AFFAIRS_OF_STATE) && status <= 1)
        // re842: mission 14 (0-5).
        || (mission == Some(A_NATION_ON_THE_BRINK) && status <= 5)
        // re861: mission 18's five minigame bits, mission 19 (0-3).
        || (mission == Some(TRAITOR_IN_THE_MIDST) && status <= PAWPRINTS_WON)
        || (mission == Some(BETRAYAL_AT_BEAUCEDINE) && status <= 3)
        // re870: missions 23 (0-2), 24, 28, 29 and 30 (0-1), 26 (0-2).
        || mission.is_some_and(|m| status <= valor::last_status(m))
}

/// re814: the arena gateway's step (`_2d3`): the exit event 32003 and the
/// way back out to the Reinforced Gateway, closing an open battlefield (its
/// answer is not read back: leaving is taken as chosen). Always open, so a
/// character never stays inside an arena without its battlefield.
pub fn arena_exit() -> Step {
    Step {
        zone: LA_VAULE_S,
        event: BATTLEFIELD_EXIT,
        params: None,
        page: "You leave the battlefield.".into(),
        reenter: Some(GATEWAY_EXIT),
        completed: None,
        field: Some(false),
        ..Step::default()
    }
}
/// re814: the battlefield lost to the time limit: no owned event (32002 is
/// not in the owned bank), LandSandBoat's message (La Vaule [S]'s
/// `TIME_IN_THE_BATTLEFIELD_IS_UP`) and the way back out.
pub fn battlefield_lost() -> Step {
    Step {
        zone: LA_VAULE_S,
        event: 0,
        params: None,
        page: "Your time in the battlefield is up! Now exiting...".into(),
        reenter: Some(GATEWAY_EXIT),
        completed: None,
        field: Some(false),
        ..Step::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_round_trips_and_needs_the_feather() {
        let mut keys = KeyItems::default();
        let mut p = Progress::default();
        assert!(!p.used());
        assert_eq!(p.encode(), [0; RECORD_SIZE]);
        assert_eq!(p.mission(&keys), CAVERNOUS_MAWS);
        assert!(p.register(1) && !p.register(1) && !p.register(9));
        assert!(p.validate(&keys).is_err());
        keys.grant(KeyItem::PureWhiteFeather);
        assert_eq!(p.mission(&keys), BACK_TO_THE_BEGINNING);
        p.validate(&keys).unwrap();
        let bytes = p.encode();
        assert_eq!(&bytes[..4], b"WTG1");
        assert_eq!(Progress::decode(&bytes).unwrap(), p);
        p.complete_mission_one();
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        assert!(p.retains_history(Progress::default()));
        assert!(!Progress::default().retains_history(p));
        // Tampering is refused.
        for (at, v) in [(0, b'X'), (4, 2), (8, 9), (9, 1), (11, 2), (15, 1)] {
            let mut t = p.encode();
            t[at] = v;
            assert!(Progress::decode(&t).is_err(), "{at}");
        }
        let mut empty = [0; RECORD_SIZE];
        empty[..4].copy_from_slice(b"WTG1");
        empty[4] = 1;
        empty[8] = 0xff;
        assert!(Progress::decode(&empty).is_err());
        // A feather holder from before re797 is at mission 2 without a record.
        assert!(Progress::default().mission_one_done(&keys));
        assert_eq!(
            mission_name(BACK_TO_THE_BEGINNING),
            Some("Back to the Beginning")
        );
    }

    #[test]
    fn missions_two_and_three_advance_in_order_and_round_trip() {
        let mut keys = KeyItems::default();
        let mut p = Progress::default();
        // Nothing before the feather.
        assert!(!p.mission_two_ready(&keys));
        assert!(!p.complete(BACK_TO_THE_BEGINNING, &keys));
        keys.grant(KeyItem::PureWhiteFeather);
        // re802: retail's gate: mission 2 waits for a nation quest.
        assert!(!p.mission_two_ready(&keys));
        assert!(!p.complete(BACK_TO_THE_BEGINNING, &keys));
        assert_eq!(p.mission(&keys), BACK_TO_THE_BEGINNING);
        p.quests_mut().begin(crate::crystal_war::THE_TIGRESS_STIRS);
        p.quests_mut()
            .complete(crate::crystal_war::THE_TIGRESS_STIRS);
        assert!(!p.mission_two_ready(&keys));
        p.quests_mut()
            .begin(crate::crystal_war::THE_TIGRESS_STRIKES);
        assert!(!p.mission_two_ready(&keys));
        p.quests_mut()
            .complete(crate::crystal_war::THE_TIGRESS_STRIKES);
        assert!(p.mission_two_ready(&keys));
        assert_eq!(p.arrival_event(&keys, Some(81), 80), None);
        // Mission 3 cannot complete before mission 2.
        assert!(!p.complete(CAIT_SITH, &keys));
        assert!(p.complete(BACK_TO_THE_BEGINNING, &keys));
        assert_eq!(p.mission(&keys), CAIT_SITH);
        assert!(!p.mission_two_ready(&keys));
        p.validate(&keys).unwrap();
        // The WTG1 record holds the missions and maws, not the quest log.
        let decoded = Progress::decode(&p.encode()).unwrap();
        assert_eq!((decoded.mission, decoded.maws), (p.mission, p.maws));
        // Mission 3: Southern San d'Oria [S] from East Ronfaure [S] only.
        assert_eq!(p.arrival_event(&keys, Some(81), 80), Some(67));
        assert_eq!(p.arrival_event(&keys, Some(82), 80), None);
        assert_eq!(p.arrival_event(&keys, None, 80), None);
        assert_eq!(p.arrival_event(&keys, Some(81), 82), None);
        let before = p;
        assert!(p.complete(CAIT_SITH, &keys));
        assert_eq!(p.mission(&keys), THE_QUEEN_OF_THE_DANCE);
        assert_eq!(p.arrival_event(&keys, Some(81), 80), None);
        assert!(p.retains_history(before) && !before.retains_history(p));
        // Mission 4 is current but not served: nothing completes it; its
        // gate waits for a third nation quest.
        assert!(!p.complete(THE_QUEEN_OF_THE_DANCE, &keys));
        assert!(!p.mission_four_ready(&keys));
        p.quests_mut()
            .begin(crate::crystal_war::WRATH_OF_THE_GRIFFON);
        p.quests_mut()
            .complete(crate::crystal_war::WRATH_OF_THE_GRIFFON);
        assert!(p.mission_four_ready(&keys));
        let bytes = p.encode();
        assert_eq!(bytes[8], THE_QUEEN_OF_THE_DANCE);
        assert_eq!(Progress::decode(&bytes).unwrap().mission, p.mission);
        // re813: past mission 6 is unknown to this build.
        let mut t = bytes;
        t[8] = LAST_KNOWN + 1;
        assert!(Progress::decode(&t).is_err());
        assert_eq!(mission_name(CAIT_SITH), Some("Cait Sith"));
        assert_eq!(
            mission_name(THE_QUEEN_OF_THE_DANCE),
            Some("The Queen of the Dance")
        );
    }

    #[test]
    fn mission_four_walks_its_door_ticket_and_re_entries_then_mission_five() {
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress {
            mission: Some(THE_QUEEN_OF_THE_DANCE),
            ..Progress::default()
        };
        // Retail's gate: without a third nation quest the door does nothing
        // and Turlough has nothing.
        assert_eq!(p.lion_springs(&keys), None);
        assert_eq!(p.turlough(&keys), None);
        assert_eq!(p.arrive(&keys, Some(81), 80), None);
        assert_eq!(p.status(), 0);
        *p.quests_mut() = Progress::verification_seed(0).unwrap().quests();
        // Turlough first: still nothing (status 0).
        assert_eq!(p.turlough(&keys), None);
        let s = p.lion_springs(&keys).unwrap();
        assert_eq!(
            (s.zone, s.event, s.params, s.reenter),
            (80, 68, Some(MISSION_FOUR_TRY_PARAMS), None)
        );
        assert_eq!(p.status(), 1);
        assert!(!p.has_ticket(&keys));
        assert_eq!(p.lion_springs(&keys).unwrap().event, 69);
        let s = p.turlough(&keys).unwrap();
        assert_eq!((s.zone, s.event), (244, 10172));
        assert!(p.has_ticket(&keys) && p.status() == 2);
        assert_eq!(p.turlough(&keys), None);
        // The round trip keeps the status (byte 9).
        let bytes = p.encode();
        assert_eq!(bytes[9], 2);
        let back = Progress::decode(&bytes).unwrap();
        assert_eq!((back.mission, back.status), (p.mission, p.status));
        // 70: status 3 and a re-entry; its arrival plays 152 (another
        // re-entry), the next one 153, which completes the mission.
        let s = p.lion_springs(&keys).unwrap();
        assert_eq!((s.event, s.reenter), (70, Some(QUEEN_REENTRY)));
        assert_eq!(p.status(), 3);
        assert_eq!(p.arrive(&keys, Some(80), 81), None);
        let s = p.arrive(&keys, Some(80), 80).unwrap();
        assert_eq!(
            (s.event, s.params, s.reenter, s.completed),
            (
                152,
                Some(MISSION_FOUR_DANCE_PARAMS),
                Some(QUEEN_REENTRY),
                None
            )
        );
        assert_eq!(p.status(), 4);
        p.validate(&keys).unwrap();
        // The door at status 4 is LandSandBoat's 70 again (status 3).
        let mut again = p;
        assert_eq!(again.lion_springs(&keys).unwrap().event, 70);
        assert_eq!(again.status(), 3);
        let before = p;
        let s = p.arrive(&keys, Some(80), 80).unwrap();
        assert_eq!(
            (s.event, s.reenter, s.completed),
            (153, None, Some(THE_QUEEN_OF_THE_DANCE))
        );
        assert_eq!(p.mission(&keys), WHILE_THE_CAT_IS_AWAY);
        assert!(!p.has_ticket(&keys) && p.status() == 0);
        assert!(p.retains_history(before));
        assert_eq!(p.lion_springs(&keys), None);
        // Mission 5: East Ronfaure [S] from Southern San d'Oria [S] only.
        assert_eq!(p.arrive(&keys, Some(82), 81), None);
        assert_eq!(p.arrive(&keys, Some(80), 80), None);
        let s = p.arrive(&keys, Some(80), 81).unwrap();
        assert_eq!(
            (s.zone, s.event, s.params, s.completed),
            (
                81,
                7,
                Some([0, 1, 0, 0, 0, 7_733_257, 0, 0]),
                Some(WHILE_THE_CAT_IS_AWAY)
            )
        );
        assert_eq!(p.mission(&keys), A_TIMESWEPT_BUTTERFLY);
        assert_eq!(p.arrive(&keys, Some(80), 81), None);
        p.validate(&keys).unwrap();
        assert_eq!(Progress::decode(&p.encode()).unwrap().mission, p.mission);
        assert_eq!(
            mission_name(A_TIMESWEPT_BUTTERFLY),
            Some("A Timeswept Butterfly")
        );
        // A status off mission 4, or past 4, is refused.
        let mut t = p.encode();
        t[9] = 1;
        assert!(Progress::decode(&t).is_err());
        let mut t = before.encode();
        t[9] = 5;
        assert!(Progress::decode(&t).is_err());
        // The trusted seed.
        let seed = Progress::verification_seed(2).unwrap();
        seed.validate(&keys).unwrap();
        assert!(seed.has_ticket(&keys));
        assert!(Progress::verification_seed(5).is_err());
    }

    #[test]
    fn missions_six_and_seven_walk_la_vaule_and_its_battlefield() {
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress {
            mission: Some(A_TIMESWEPT_BUTTERFLY),
            ..Progress::verification_seed(0).unwrap()
        };
        p.status = 0;
        // Mission 6: La Vaule [S] from Jugner Forest [S] only.
        assert_eq!(p.arrive(&keys, Some(85), 85), None);
        assert_eq!(p.arrive(&keys, Some(81), 85), None);
        assert_eq!(p.reinforced_gateway(&keys), None);
        let s = p.arrive(&keys, Some(82), 85).unwrap();
        assert_eq!(
            (s.zone, s.event, s.reenter, s.completed, s.field),
            (85, 1, None, Some(A_TIMESWEPT_BUTTERFLY), None)
        );
        assert_eq!((p.mission(&keys), p.status()), (PURPLE_THE_NEW_BLACK, 0));
        // Mission 7: the gateway's 2 (status 1), then the battlefield.
        let s = p.reinforced_gateway(&keys).unwrap();
        assert_eq!(
            (s.event, s.params, s.reenter, s.field),
            (2, Some(MISSION_SEVEN_GATEWAY_PARAMS), None, None)
        );
        assert_eq!(p.status(), 1);
        assert!(!p.galarhigg_up(&keys, false));
        assert!(p.galarhigg_up(&keys, true));
        let s = p.reinforced_gateway(&keys).unwrap();
        assert_eq!(
            (s.event, s.params, s.reenter, s.field),
            (
                32000,
                Some([0, 0, 0, 2, 0, 0, 0, 0]),
                Some(ARENA_ENTRY),
                Some(true)
            )
        );
        assert_eq!(p.status(), 1);
        // No arrival event at status 1; the status rides in byte 9.
        assert_eq!(p.arrive(&keys, Some(85), 85), None);
        let bytes = p.encode();
        assert_eq!((bytes[8], bytes[9]), (PURPLE_THE_NEW_BLACK, 1));
        assert_eq!(Progress::decode(&bytes).unwrap().status, 1);
        // The clock: 30 minutes, the win's parameters in seconds.
        let mut field = Field::open();
        for _ in 0..(BATTLEFIELD_LIMIT - 1) {
            assert!(!field.tick());
        }
        assert!(field.tick());
        let mut field = Field::open();
        for _ in 0..(95 * 60) {
            field.tick();
        }
        assert_eq!(field.win_params(), [1, 95, 1, 95, 85, 1, 0, 0]);
        let s = p.battlefield_won(&keys, field).unwrap();
        assert_eq!(
            (s.event, s.reenter, s.field, s.completed),
            (32001, Some(WIN_EXIT), Some(false), None)
        );
        assert_eq!(p.status(), 2);
        assert!(!p.galarhigg_up(&keys, true));
        assert_eq!(p.battlefield_won(&keys, field), None);
        p.validate(&keys).unwrap();
        // The win's re-entry: 6 completes mission 7; mission 8 is current.
        let before = p;
        let s = p.arrive(&keys, Some(85), 85).unwrap();
        assert_eq!(
            (s.event, s.completed),
            (MISSION_SEVEN_FINALE, Some(PURPLE_THE_NEW_BLACK))
        );
        assert_eq!(
            (p.mission(&keys), p.status()),
            (IN_THE_NAME_OF_THE_FATHER, 0)
        );
        assert!(p.retains_history(before));
        assert_eq!(p.reinforced_gateway(&keys), None);
        assert_eq!(p.arrive(&keys, Some(82), 85), None);
        assert_eq!(
            mission_name(IN_THE_NAME_OF_THE_FATHER),
            Some("In the Name of the Father")
        );
        // Mission 8's gate (a fourth nation quest) is not met, so the Lion
        // Springs door does nothing for it.
        assert!(!p.quests().mission_eight_met());
        assert_eq!(p.lion_springs(&keys), None);
        assert_eq!(Progress::decode(&p.encode()).unwrap().mission, p.mission);
        // Statuses: 0-2 on mission 7 only; mission 9 is unknown.
        let mut t = before.encode();
        t[9] = 3;
        assert!(Progress::decode(&t).is_err());
        let mut t = p.encode();
        t[9] = 1;
        assert!(Progress::decode(&t).is_err());
        let mut t = p.encode();
        t[8] = IN_THE_NAME_OF_THE_FATHER + 1;
        assert!(Progress::decode(&t).is_err());
        // The arena's gateway always leads out; the loss has no owned event.
        let e = arena_exit();
        assert_eq!(
            (e.event, e.reenter, e.field),
            (32003, Some(GATEWAY_EXIT), Some(false))
        );
        let l = battlefield_lost();
        assert_eq!(
            (l.event, l.reenter, l.field),
            (0, Some(GATEWAY_EXIT), Some(false))
        );
        // The trusted seed.
        let seed = Progress::purple_seed(1).unwrap();
        seed.validate(&keys).unwrap();
        assert_eq!(
            (seed.mission(&keys), seed.status()),
            (PURPLE_THE_NEW_BLACK, 1)
        );
        assert!(Progress::purple_seed(3).is_err());
        // The scenes join the candidates.
        let scenes = scenes();
        for e in [1, 2, 6, 32000, 32001, 32003] {
            assert!(scenes.iter().any(|s| s.0 == 85 && s.1 == e), "{e}");
        }
    }

    #[test]
    fn a_stand_in_mission_three_from_re800_still_loads() {
        // re800 let mission 2 complete without a nation quest; such a
        // record keeps its mission (missions never go back).
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(b"WTG1");
        bytes[4] = 1;
        bytes[8] = CAIT_SITH;
        bytes[10] = 1;
        let p = Progress::decode(&bytes).unwrap();
        p.validate(&keys).unwrap();
        assert_eq!(p.mission(&keys), CAIT_SITH);
        assert!(!p.quests().used());
    }

    /// re835: missions 8-13 behind mission 8's gate, mission 14 current;
    /// every later mission recorded as mission 8 with its progress in the
    /// extension.
    #[test]
    fn missions_eight_to_thirteen_walk_their_actors_behind_the_gate() {
        use crate::inventory::Item;
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        // Mission 8 without its gate: the door does nothing.
        let mut p = Progress::purple_seed(2).unwrap();
        p.mission = Some(IN_THE_NAME_OF_THE_FATHER);
        p.status = 0;
        assert!(!p.quests.mission_eight_met());
        assert!(p.lion_springs(&keys).is_none());
        assert!(p.extension().is_none());
        // Past the gate (verification only): 85 completes it.
        let mut p = Progress::wings_seed(IN_THE_NAME_OF_THE_FATHER, 0).unwrap();
        let s = p.lion_springs(&keys).unwrap();
        assert_eq!((s.zone, s.event, s.completed), (80, 85, Some(7)));
        assert_eq!(s.params.unwrap()[1], 13);
        assert_eq!(p.mission(&keys), DANCERS_IN_DISTRESS);
        // Mission 9: the door's page, Raustigne's 86, the quiz, a zone.
        assert_eq!(
            p.lion_springs(&keys).unwrap().page,
            text::CONCERNED_FOR_WOUNDED
        );
        assert_eq!(p.raustigne(&keys).unwrap().event, 86);
        assert!(p.raustigne(&keys).is_none());
        let none = |_: Item| false;
        let s = p.elegant_footprints(&keys, none, 2).unwrap();
        assert_eq!((s.event, s.params.unwrap()[7]), (2, 2));
        assert_eq!(p.quiz_item(), Some(Item::GoldBeastcoin));
        assert!(p.must_zone());
        let has = |i: Item| i == Item::GoldBeastcoin;
        let s = p.elegant_footprints(&keys, has, 1).unwrap();
        assert!(s.event == 0 && s.page.contains("Gold Beastcoin"));
        p.zoned();
        assert_eq!(p.elegant_footprints(&keys, none, 1).unwrap().event, 0);
        // The extension carries it; the record says mission 8.
        let ext = p.extension().unwrap();
        let bytes = p.encode();
        assert_eq!((bytes[8], bytes[9]), (IN_THE_NAME_OF_THE_FATHER, 0));
        let mut back = Progress::decode(&bytes).unwrap();
        back.quests = p.quests;
        assert_eq!(back.with_extension(ext, &keys), p);
        // A stale extension (onto another mission) is ignored.
        let other = Progress::purple_seed(1).unwrap();
        assert_eq!(other.with_extension(ext, &keys), other);
        let s = p.elegant_footprints(&keys, has, 1).unwrap();
        assert_eq!(
            (s.event, s.take, s.completed),
            (3, Some(Item::GoldBeastcoin), Some(DANCERS_IN_DISTRESS))
        );
        // Mission 10: Amaura, the bulb planted, the sprout, Cernunnos.
        assert_eq!(p.amaura(&keys, false, 10).unwrap().event, 935);
        assert_eq!(p.amaura(&keys, false, 10).unwrap().event, 936);
        assert!(p.amaura(&keys, false, 10).is_none());
        assert_eq!(p.humus_past(&keys, true), None);
        assert_eq!(p.amaura(&keys, true, 10).unwrap().event, 937);
        assert!(p
            .humus_past(&keys, false)
            .unwrap()
            .page
            .starts_with("This seems"));
        let s = p.humus_past(&keys, true).unwrap();
        assert_eq!(s.take, Some(Item::CernunnosBulb));
        assert_eq!(p.amaura(&keys, false, 10).unwrap().event, 938);
        assert!(p.amaura(&keys, false, 10).is_none());
        assert_eq!(p.humus_present(&keys, false, false).unwrap().event, 33);
        assert!(!p.cernunnos_wanted(&KeyItems::default()) && p.cernunnos_wanted(&keys));
        assert!(p.humus_present(&keys, false, false).unwrap().call);
        assert!(!p.humus_present(&keys, true, false).unwrap().call);
        assert_eq!(p.humus_present(&keys, true, true).unwrap().event, 34);
        assert_eq!(p.mission_key_items(&keys), [CERNUNNOS_RESIN]);
        assert_eq!(p.amaura(&keys, false, 10).unwrap().event, 939);
        assert!(p.must_zone());
        // The medicine is ready on day 11 after a zone: 940 (another
        // must-zone) until then, then 941.
        assert_eq!(p.amaura(&keys, false, 11).unwrap().event, 940);
        assert!(p.amaura(&keys, false, 11).is_none());
        p.zoned();
        assert_eq!(p.amaura(&keys, false, 10).unwrap().event, 940);
        p.zoned();
        let s = p.amaura(&keys, false, 11).unwrap();
        assert_eq!((s.event, s.completed), (941, Some(DAUGHTER_OF_A_KNIGHT)));
        assert_eq!(p.mission_key_items(&keys), [TREANT_TONIC]);
        // Missions 11, 12 (Bastok first), 13 and 14.
        assert_eq!(p.raustigne(&keys).unwrap().event, 87);
        assert_eq!(p.radford(&keys).unwrap().event, 175);
        assert_eq!(p.radford(&keys).unwrap().event, 177);
        let s = p.velda_galda(&keys).unwrap();
        assert_eq!((s.event, s.completed), (179, Some(AFFAIRS_OF_STATE)));
        assert_eq!(p.radford(&keys).unwrap().params.unwrap()[1], 23);
        assert_eq!(p.velda_galda(&keys).unwrap().event, 180);
        let s = p.bulwark_gate(&keys).unwrap();
        assert_eq!(
            (s.zone, s.event, s.completed),
            (98, 5, Some(BORNE_BY_THE_WIND))
        );
        assert_eq!(p.mission(&keys), A_NATION_ON_THE_BRINK);
        assert_eq!(
            p.mission_key_items(&keys),
            [TREANT_TONIC, BORELS_LETTER, HATCH_KEY]
        );
        assert_eq!(
            p.bulwark_gate(&keys).unwrap().page,
            text::SURRENDER_CEREMONY_HASTE
        );
        p.validate(&keys).unwrap();
        // Windurst first: 178, 180 while Bastok's reply waits, 176.
        let mut q = Progress::wings_seed(AFFAIRS_OF_STATE, 0).unwrap();
        assert_eq!(q.velda_galda(&keys).unwrap().event, 178);
        assert_eq!(q.velda_galda(&keys).unwrap().event, 180);
        assert_eq!(q.radford(&keys).unwrap().event, 176);
        // Invalid variables are refused.
        let mut bad = Progress::wings_seed(DANCERS_IN_DISTRESS, 2).unwrap();
        bad.option = 4;
        assert!(bad.validate(&keys).is_err());
        assert!(Progress::wings_seed(LAST_KNOWN + 1, 0).is_err());
        let scenes = scenes();
        for (z, e) in [(80, 85), (82, 2), (230, 941), (104, 34), (98, 5)] {
            assert!(scenes.iter().any(|s| s.0 == z && s.1 == e), "{z}/{e}");
        }
    }

    /// re842: mission 14 from the Underpass Hatch through the Everbloom
    /// Hollow battle and Batallia Downs [S]'s arrivals to mission 15; the
    /// re835 extension never holds more than v118 reads.
    #[test]
    fn mission_fourteen_runs_to_crossroads_of_time_beside_the_save() {
        const EVERBLOOM: u16 = 86;
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress::wings_seed(A_NATION_ON_THE_BRINK, 0).unwrap();
        assert_eq!(p.story(), None);
        assert!(!p.nation_battle_won(&keys));
        let s = p.underpass_hatch(&keys).unwrap();
        assert_eq!(
            (s.zone, s.event, s.params),
            (BATALLIA_DOWNS_S, HATCH_EVENT, Some(HATCH_PARAMS))
        );
        assert_eq!(p.status(), 1);
        assert!(p.nation_battle_wanted(&keys));
        // Beside the save: WTG1 at mission 8 status 0, the re835 extension
        // at mission 14 status 0 (v118's last), `.coalition` the rest.
        let bytes = p.encode();
        assert_eq!((bytes[8], bytes[9]), (LAST_RECORDED, 0));
        assert_eq!(
            p.extension().unwrap(),
            [A_NATION_ON_THE_BRINK, 0, 0, 0, 0, 0]
        );
        assert_eq!(p.story(), Some([A_NATION_ON_THE_BRINK, 1]));
        let base = Progress::decode(&bytes)
            .unwrap()
            .with_extension(p.extension().unwrap(), &keys);
        assert_eq!(
            (base.mission(&keys), base.status()),
            (A_NATION_ON_THE_BRINK, 0)
        );
        let back = Progress {
            quests: p.quests,
            ..base
        }
        .with_story(p.story().unwrap(), &keys);
        assert_eq!(back, p);
        // The hatch again at status 1 plays 3 again; won: status 2.
        assert!(p.underpass_hatch(&keys).is_some());
        assert!(p.nation_battle_won(&keys) && !p.nation_battle_won(&keys));
        assert!(p.underpass_hatch(&keys).is_none());
        // Batallia Downs [S]: 4, 20, 21 each with the re-entry, 22.
        let mut events = Vec::new();
        for (event, status) in [(NATION_RETURN, 3), (NATION_SECOND, 4), (NATION_THIRD, 5)] {
            let s = p.arrive(&keys, Some(EVERBLOOM), BATALLIA_DOWNS_S).unwrap();
            assert_eq!((s.event, s.reenter), (event, Some(NATION_REENTRY)));
            assert_eq!(p.status(), status);
            events.push(s.event);
        }
        let s = p
            .arrive(&keys, Some(BATALLIA_DOWNS_S), BATALLIA_DOWNS_S)
            .unwrap();
        assert_eq!(
            (s.event, s.completed),
            (NATION_DONE, Some(A_NATION_ON_THE_BRINK))
        );
        assert_eq!(s.notes, vec![NATION_DONE_LINE]);
        assert_eq!(s.give, Some(crate::inventory::Item::JeunoanFlag));
        assert_eq!(p.mission(&keys), CROSSROADS_OF_TIME);
        p.validate(&keys).unwrap();
        assert_eq!(p.story(), Some([CROSSROADS_OF_TIME, 0]));
        assert_eq!(p.extension().unwrap()[0], A_NATION_ON_THE_BRINK);
        assert_eq!(mission_name(CROSSROADS_OF_TIME), Some("Crossroads of Time"));
        // Mission 15 is not served: nothing more in Batallia Downs [S].
        assert!(p.arrive(&keys, Some(EVERBLOOM), BATALLIA_DOWNS_S).is_none());
        // A story onto another record, or past what this build knows, is
        // refused.
        let other = Progress::wings_seed(DAUGHTER_OF_A_KNIGHT, 0).unwrap();
        assert_eq!(other.with_story([CROSSROADS_OF_TIME, 0], &keys), other);
        assert_eq!(base.with_story([LAST_KNOWN + 1, 0], &keys), base);
        assert_eq!(base.with_story([A_NATION_ON_THE_BRINK, 6], &keys), base);
    }

    /// re847: mission 15 opens with Bonds That Never Die complete (145 on
    /// the arrival from East Ronfaure [S]) and mission 16 completes at the
    /// Lion Springs door (146); `.coalition` holds mission 15 at status 0
    /// (v119's last), `.extras` the rest.
    #[test]
    fn missions_fifteen_and_sixteen_ride_beside_the_save() {
        use crate::crystal_war as cw;
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress::wings_seed(CROSSROADS_OF_TIME, 0).unwrap();
        // The gate unmet: nothing on the arrival.
        assert!(p
            .arrive(&keys, Some(EAST_RONFAURE_S), SOUTHERN_SAN_DORIA_S)
            .is_none());
        *p.quests_mut() = p.quests().valor_seed(cw::BONDS_THAT_NEVER_DIE, 9).unwrap();
        assert!(p.quests().mission_fifteen_met());
        // Not from East Ronfaure [S]: nothing either.
        assert!(p
            .arrive(&keys, Some(JUGNER_FOREST_S), SOUTHERN_SAN_DORIA_S)
            .is_none());
        let s = p
            .arrive(&keys, Some(EAST_RONFAURE_S), SOUTHERN_SAN_DORIA_S)
            .unwrap();
        assert_eq!(
            (s.event, s.completed),
            (CROSSROADS_EVENT, Some(CROSSROADS_OF_TIME))
        );
        assert_eq!(p.mission(&keys), SANDSWEPT_MEMORIES);
        p.validate(&keys).unwrap();
        assert_eq!(p.story(), Some([LAST_STORIED, 0]));
        assert_eq!(p.later_story(), Some([SANDSWEPT_MEMORIES, 0]));
        // What v119 reads (mission 15 at status 0) and the `.extras` story
        // back onto exactly that.
        let base = Progress {
            mission: Some(LAST_STORIED),
            status: 0,
            ..p
        };
        assert_eq!(base.with_later_story(p.later_story().unwrap(), &keys), p);
        let s = p.lion_springs(&keys).unwrap();
        assert_eq!(
            (s.event, s.params, s.completed),
            (
                SANDSWEPT_EVENT,
                Some([1, 0, 0, 0, 0, 0, 0, 4095]),
                Some(SANDSWEPT_MEMORIES)
            )
        );
        assert_eq!(p.mission(&keys), NORTHLAND_EXPOSURE);
        assert_eq!(mission_name(NORTHLAND_EXPOSURE), Some("Northland Exposure"));
        // re855: mission 17 is Beaucedine Glacier [S]'s (below).
        assert!(p.lion_springs(&keys).is_none());
        assert_eq!(p.later_story(), Some([NORTHLAND_EXPOSURE, 0]));
        // A later story onto another record, or past what this build knows,
        // is refused.
        let other = Progress::wings_seed(A_NATION_ON_THE_BRINK, 0).unwrap();
        assert_eq!(
            other.with_later_story([SANDSWEPT_MEMORIES, 0], &keys),
            other
        );
        assert_eq!(base.with_later_story([LAST_KNOWN + 1, 0], &keys), base);
        let scenes = scenes();
        for e in [CROSSROADS_EVENT, SANDSWEPT_EVENT] {
            assert!(scenes
                .iter()
                .any(|s| s.0 == SOUTHERN_SAN_DORIA_S && s.1 == e));
        }
    }

    /// re855: mission 17 completes on any arrival in Beaucedine Glacier [S]
    /// (13, the Shadow Bug); mission 18 is current. `.coalition` keeps
    /// mission 15 and `.extras`' story bytes mission 17 at status 0 (what
    /// v120/v121 read); the later-story entry holds mission 18.
    #[test]
    fn mission_seventeen_rides_in_the_later_story_entry() {
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress::wings_seed(NORTHLAND_EXPOSURE, 0).unwrap();
        assert!(p.mission_key_items(&keys).iter().all(|k| *k != SHADOW_BUG));
        assert_eq!(p.latest_story(), None);
        assert!(p
            .arrive(&keys, Some(BATALLIA_DOWNS_S), SOUTHERN_SAN_DORIA_S)
            .is_none());
        let s = p
            .arrive(&keys, Some(BATALLIA_DOWNS_S), BEAUCEDINE_GLACIER_S)
            .unwrap();
        assert_eq!(
            (s.zone, s.event, s.completed, s.notes.clone()),
            (
                BEAUCEDINE_GLACIER_S,
                NORTHLAND_EVENT,
                Some(NORTHLAND_EXPOSURE),
                vec![GOT_SHADOW_BUG]
            )
        );
        assert_eq!(p.mission(&keys), TRAITOR_IN_THE_MIDST);
        assert_eq!(
            mission_name(TRAITOR_IN_THE_MIDST),
            Some("Traitor in the Midst")
        );
        assert!(p.mission_key_items(&keys).contains(&SHADOW_BUG));
        p.validate(&keys).unwrap();
        // Mission 18's Regal Pawprints are not served: nothing more here.
        assert!(p
            .arrive(&keys, Some(BATALLIA_DOWNS_S), BEAUCEDINE_GLACIER_S)
            .is_none());
        assert_eq!(p.story(), Some([LAST_STORIED, 0]));
        assert_eq!(p.later_story(), Some([LAST_EXTRAS, 0]));
        assert_eq!(p.latest_story(), Some([TRAITOR_IN_THE_MIDST, 0]));
        // What v120/v121 read (mission 17 at status 0) and the entry back
        // onto exactly that.
        let older = Progress {
            mission: Some(LAST_EXTRAS),
            status: 0,
            ..p
        };
        assert_eq!(older.later_story(), Some([LAST_EXTRAS, 0]));
        assert_eq!(older.latest_story(), None);
        assert_eq!(older.with_latest_story(p.latest_story().unwrap(), &keys), p);
        // Onto another record, back to an earlier mission, or past what
        // this build knows: refused.
        let other = Progress::wings_seed(SANDSWEPT_MEMORIES, 0).unwrap();
        assert_eq!(
            other.with_latest_story([TRAITOR_IN_THE_MIDST, 0], &keys),
            other
        );
        assert_eq!(
            older.with_latest_story([NORTHLAND_EXPOSURE, 0], &keys),
            older
        );
        assert_eq!(older.with_latest_story([LAST_KNOWN + 1, 0], &keys), older);
        assert!(scenes().contains(&(BEAUCEDINE_GLACIER_S, NORTHLAND_EVENT, [0; 8])));
    }

    /// re861: missions 18-20: the five minigames (each won once, by its
    /// answer and timer), the finale, Count Halphas, 16's re-entry, 30 and
    /// Raustigne's 147; past mission 18 at status 0 the story rides in the
    /// later-story entry's deeper bytes, the entry itself holding what
    /// v122/v123 read.
    #[test]
    fn missions_eighteen_to_twenty_ride_in_the_deeper_story() {
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::PureWhiteFeather);
        let mut p = Progress::wings_seed(TRAITOR_IN_THE_MIDST, 0).unwrap();
        let none = Halphas::default();
        assert_eq!(p.deepest_story(), None);
        assert_eq!(p.latest_story(), Some([TRAITOR_IN_THE_MIDST, 0]));
        // The first pawprint waits for the five; the second is mission 19's.
        assert!(p.pawprints(&keys, 1, none).is_none());
        assert!(p.pawprints(&keys, 2, none).is_none());
        for n in 3..=7u8 {
            let s = p.pawprints(&keys, n, none).unwrap();
            assert_eq!((s.zone, s.event), (BEAUCEDINE_GLACIER_S, 5 + u16::from(n)));
            let g = s.pawprint.unwrap();
            assert_eq!(g.bit, n - 3);
            assert_eq!(g.required, if n <= 5 { 20 * 60 } else { 0 });
            // Lost (another answer, or too quick for pawprints 3-5): the
            // game waits again.
            assert!(!g.wins(true, 2, 99_999));
            assert_eq!(g.wins(true, 1, 600), n > 5);
            assert!(g.wins(true, 1, 1200) && g.wins(false, 0, 0));
            assert!(p.win_pawprint(&keys, g.bit));
            assert!(!p.win_pawprint(&keys, g.bit));
            assert!(p.pawprints(&keys, n, none).is_none());
            p.validate(&keys).unwrap();
            assert_eq!(p.deepest_story(), Some([TRAITOR_IN_THE_MIDST, p.status()]));
            assert_eq!(p.latest_story(), Some([LAST_LATER, 0]));
        }
        assert_eq!(p.status(), PAWPRINTS_WON);
        let s = p.pawprints(&keys, 1, none).unwrap();
        assert_eq!(
            (s.event, s.params, s.completed),
            (
                PAWPRINTS_FINALE,
                Some(PAWPRINTS_FINALE_PARAMS),
                Some(TRAITOR_IN_THE_MIDST)
            )
        );
        assert_eq!((p.mission(&keys), p.status()), (BETRAYAL_AT_BEAUCEDINE, 0));
        assert!(!p.win_pawprint(&keys, 0));
        // Mission 19: 15, then Count Halphas.
        assert!(!p.halphas_wanted(&keys));
        let s = p.pawprints(&keys, 2, none).unwrap();
        assert_eq!((s.event, s.params), (BETRAYAL_EVENT, Some(BETRAYAL_PARAMS)));
        assert!(p.halphas_wanted(&keys));
        let s = p.pawprints(&keys, 2, none).unwrap();
        assert!(s.call && s.event == 0 && s.page == text::UNWANTED_ATTENTION);
        let up = Halphas {
            up: true,
            engaged: false,
        };
        assert_eq!(
            p.pawprints(&keys, 2, up).unwrap().page,
            text::UNUSUAL_PRESENCE
        );
        let fighting = Halphas {
            up: true,
            engaged: true,
        };
        assert_eq!(
            p.pawprints(&keys, 2, fighting).unwrap().page,
            text::NOW_IS_NOT_THE_TIME
        );
        assert!(p.halphas_defeated(&keys) && !p.halphas_defeated(&keys));
        assert_eq!(p.status(), 2);
        let s = p.pawprints(&keys, 2, none).unwrap();
        assert_eq!(
            (s.event, s.reenter),
            (BETRAYAL_AFTER, Some(BETRAYAL_REENTRY))
        );
        assert_eq!(p.status(), 3);
        assert!(p.pawprints(&keys, 2, none).is_none());
        // The re-entry's arrival: 30 completes it.
        let s = p
            .arrive(&keys, Some(BEAUCEDINE_GLACIER_S), BEAUCEDINE_GLACIER_S)
            .unwrap();
        assert_eq!(
            (s.event, s.completed),
            (BETRAYAL_DONE, Some(BETRAYAL_AT_BEAUCEDINE))
        );
        assert_eq!(p.mission(&keys), ON_THIN_ICE);
        let s = p.raustigne(&keys).unwrap();
        assert_eq!(
            (s.zone, s.event, s.completed),
            (SOUTHERN_SAN_DORIA_S, THIN_ICE_EVENT, Some(ON_THIN_ICE))
        );
        assert_eq!(s.params.unwrap()[1..3], [16, 1]);
        assert_eq!(p.mission(&keys), PROOF_OF_VALOR);
        assert_eq!(mission_name(PROOF_OF_VALOR), Some("Proof of Valor"));
        // re870: Proof of Valor is served (below twenty signatures his
        // messages, once per zone); a fresh zone for the layers below.
        assert_eq!(p.raustigne(&keys).unwrap().page, valor_text::MUST_GATHER);
        assert!(p.raustigne(&keys).is_none());
        p.zoned();
        p.validate(&keys).unwrap();
        // The layers: every older reader's cap, and back.
        assert_eq!(p.story(), Some([LAST_STORIED, 0]));
        assert_eq!(p.later_story(), Some([LAST_EXTRAS, 0]));
        assert_eq!(p.latest_story(), Some([LAST_LATER, 0]));
        assert_eq!(p.deepest_story(), Some([PROOF_OF_VALOR, 0]));
        let v123 = Progress {
            mission: Some(LAST_LATER),
            status: 0,
            ..p
        };
        assert_eq!(v123.deepest_story(), None);
        assert_eq!(v123.with_deepest_story([PROOF_OF_VALOR, 0], &keys), p);
        // Onto another state, or an invalid one: refused.
        let mid = Progress::wings_seed(BETRAYAL_AT_BEAUCEDINE, 1).unwrap();
        assert_eq!(mid.with_deepest_story([PROOF_OF_VALOR, 0], &keys), mid);
        assert_eq!(v123.with_deepest_story([LAST_LATER, 32], &keys), v123);
        assert_eq!(
            v123.with_deepest_story([BETRAYAL_AT_BEAUCEDINE, 4], &keys),
            v123
        );
        assert_eq!(v123.with_deepest_story([LAST_KNOWN + 1, 0], &keys), v123);
        assert_eq!(v123.with_deepest_story([LAST_LATER, 0], &keys), v123);
        // What re855's entry holds (mission 18 at status 0) still applies.
        let v121 = Progress {
            mission: Some(LAST_EXTRAS),
            ..v123
        };
        assert_eq!(v121.with_latest_story([LAST_LATER, 0], &keys), v123);
        let ids: Vec<u32> = REGAL_PAWPRINTS.iter().map(|r| r.0).collect();
        assert_eq!(ids.len(), 7);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(Progress::pawprint_number(*id), Some(i as u8 + 1));
        }
        for e in [
            8,
            12,
            PAWPRINTS_FINALE,
            BETRAYAL_EVENT,
            BETRAYAL_AFTER,
            BETRAYAL_DONE,
        ] {
            assert!(scenes()
                .iter()
                .any(|s| (s.0, s.1) == (BEAUCEDINE_GLACIER_S, e)));
        }
    }
}
