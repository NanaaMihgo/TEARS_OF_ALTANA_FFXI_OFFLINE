//! Assault: the Imperial Army's mercenary missions of Treasures of Aht
//! Urhgan, from the Imperial Army ID tag to the Assault points.
//!
//! The data is LandSandBoat's (`content/lsb/assault.tsv`, GPL-3.0-or-later
//! data), with BG-Wiki facts (each mission's rank, level, time, points and
//! objective, named in the table's header) for the missions LandSandBoat
//! does not script; its scripts (`globals/assault/*.lua`, `globals/instance.lua`, the
//! commanders', Rytaal's, Nareema's and the Runic Seal's scripts and
//! `assaults/Leujaoam_Sanctum/leujaoam_cleansing.lua`) were read as a
//! behaviour reference; no code is copied. The rules:
//!
//! - **Rank.** A character's mercenary rank is its highest Wildcat Badge
//!   (LandSandBoat's `xi.besieged.getMercenaryRank`, [`rank`]): the PSC
//!   Wildcat Badge of Immortal Sentries (1), then [`BADGES`] (quest-log key
//!   items). Naja Salaheem's first promotion test (LandSandBoat's
//!   `Promotion_Private_First_Class.lua`) takes an Imp Wing from a Private
//!   Second Class whose promotion count ([`Record::promotion`]: 5 for a
//!   mission's first completion, 1 again) is [`PROMOTION`] or more, for the
//!   PFC Wildcat Badge. The later tests, from Superior Private to First
//!   Lieutenant, are quests of several steps (`content/lsb/quest-chains.tsv`,
//!   their `promotion` rows; [`promotion_open`] and [`badge_before`]); the
//!   Captain's is not carried (no LandSandBoat script; BG-Wiki's asks for
//!   all 50 missions).
//! - **Missions as data.** A `mission` row and its `mob` rows describe a
//!   mission: its instance area, level, rank, time, start, points, rune
//!   and exit; each monster's place, levels, look and [`Role`] (a target
//!   whose defeat counts, a boss, or a guard that does not count); the
//!   objective is met at `progress` targets defeated. A mission of
//!   `mimic` monsters (Golden Salvage's Cursed Chests) is met instead when
//!   the chest drawn per run is examined; another chest examined wakes as a
//!   hostile guard.
//! - **Look-alikes and suspects.** Of a mission's `disguised` monsters
//!   (Siegemaster Assassination) the one drawn per run is the target, its
//!   fall meeting the objective; of its `suspect` finds (The Double Agent)
//!   the one drawn per run, examined, meets it, and each other examined
//!   takes [`FALSE_ACCUSATION`] points from the reward.
//! - **Places no source holds.** A mission's rows written without a place
//!   stand where its `place` row's rule puts them ([`spread`],
//!   ENGINE-AUTHORED): at places the area's LandSandBoat rows hold, spread
//!   over a region the engine chose from BG-Wiki's directions.
//! - **In the fight.** A `pet` row gives a monster a pet (a `pet` monster)
//!   and a call rule, read by `crate::monster_pets` with its own table's
//!   rows: the pet joins unseen beside its master and stands when the
//!   master calls it. A `fight` row is a fight rule, timed by
//!   `crate::fight_rules` (as a Limbus sector's): as it engages, so many
//!   seconds into its first or each fight, at an HP share, at a drawn time
//!   out of a fight, or as the mission opens, a monster warps ([`Act::Warp`]:
//!   it leaves its fight and stands at another of its places, its row's
//!   and its `post` rows', drawn, keeping its HP), leaves ([`Act::Leave`]:
//!   its leaving counts as its defeat) or becomes its form
//!   ([`Act::Become`]: a `form` monster stands where it stood, and counts
//!   in its stead).
//! - **Gates and hatches.** A gate mission (Imperial Agent Rescue) has
//!   objects in its ways that its monsters' `strike` moves break: used
//!   within [`GATE_REACH`] of a standing gate, such a move strikes it one
//!   time in two in place of its target, for its hits, and at the gate's
//!   hits it gives way. A hatch opens once its gate is broken; the one
//!   drawn per run meets the objective.
//! - **Finds.** A find mission (Saving Private Ryaaf, Building Bridges,
//!   Defuse the Threat, Wake the Puppet) is met when its progress of its
//!   `find` rows (a captive, switch, mine or puppet, examined) has been
//!   found: all of them, or as many as it asks; nothing counts but them.
//! - **Races.** A race mission (Supplies Recovery) gives a supply for each
//!   target felled: the character's, or its NPC allies' when their blow
//!   felled it. The first side to the `race` row's count wins; once every
//!   target is felled, the side holding more (a tie is the allies'). The
//!   race lost fails the mission.
//! - **The tag.** Rytaal in Whitegate (event 268) issues the Imperial Army
//!   ID tag (key item 787) to a character of main level [`LEVEL`] or more
//!   past Immortal Sentries who holds none and has no mission (answer 1);
//!   answer 2 gives up a mission whose orders are held and returns the tag.
//!   Back from a mission, he settles it: completed (the mission marked
//!   done) or failed, the orders and the map taken back.
//! - **Orders.** A commander (Yahsra, Isdebaaq, Famad, Lageegee, Bhoy
//!   Yhupplo; their area's event) with rank 1 or more: an answer whose low
//!   four bits are 1 takes mission `option >> 4` of the commander's area,
//!   spending the tag for the area's Assault Orders and map (refused above
//!   the character's rank); one whose low bits are 2 buys shop row
//!   `option >> 14` with the area's Assault points.
//! - **The armband.** At the staging point, the armband giver hands the
//!   Assault Armband to a character holding the area's orders.
//! - **Entry.** The staging point's Runic Seal carries a character holding
//!   the orders of its mission, the armband, main level at least the
//!   mission's, and neither entered nor failed it, to the mission's start;
//!   the armband is spent (its holder leads: +10 % points).
//! - **Inside.** The mission's time limit runs, with LandSandBoat's
//!   warnings (10 and 5 minutes, 1 minute, 30 and 10 seconds); its monsters
//!   stand; the objective is met at its required progress (one per target
//!   defeated), which unlocks the Rune of Release. Examining it pays the
//!   points (base, +10 % for the leader, +50 % the first time) and carries
//!   the character out. Time running out, or three minutes fallen, fails
//!   the mission: 100 points, and out.
//!
//! **ENGINE-AUTHORED** (documented in `docs/STATUS.md`): the tag stock is
//! not counted (the engine has no trusted real-time clock for its daily
//! restock); the armband costs no Imperial Standing (the engine carries no
//! such currency) and is handed over with a battle log line, not Nareema's
//! event; the Runic Seal and the Rune of Release are examined (no level-cap
//! menu: the cap is shown, not enforced, as an orb battlefield's), the
//! Ancient Lockbox's loot is paid as the rune is used, and the fireflies are
//! not given.
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/assault.tsv");

/// The main level Rytaal asks (`onRytaalTrigger`).
pub const LEVEL: u8 = 50;
/// Points for a failed mission (`onInstanceFailure`).
pub const FAILURE_POINTS: u32 = 100;
/// The authority clock's rate.
pub const TICKS_PER_SECOND: u32 = 60;
/// The seconds left at which the time limit warns (`globals/instance.lua`).
pub const WARNINGS: [u32; 5] = [600, 300, 60, 30, 10];
/// How long a fallen character may lie before the mission fails (180 s).
pub const FALLEN_SECONDS: u32 = 180;
/// The Imperial Army ID tag and the Assault Armband (LandSandBoat key items).
pub const ID_TAG: u16 = 787;
pub const ARMBAND: u16 = 797;
/// Nyzul Isle's orders and map (not served; see `docs/STATUS.md`).
pub const NYZUL_ORDERS: u16 = 878;
pub const NYZUL_MAP: u16 = 1871;
/// The five Assault areas with a commander.
pub const AREAS: usize = 5;
/// The highest mission number (Nyzul Isle's two are 51 and 52).
pub const MISSIONS: u8 = 52;

/// LandSandBoat's message texts the engine shows (the zones' `IDs.lua`
/// comments).
pub mod text {
    pub const TIME_TO_COMPLETE: &str =
        "You have {n} minutes (Earth time) to complete this mission.";
    pub const MISSION_FAILED: &str = "The mission has failed. Leaving area.";
    pub const RUNE_UNLOCKED: &str = "Mission objective completed. Unlocking Rune of Release ({g}).";
    /// ENGINE-AUTHORED: the line without a map square (no source names it).
    pub const RUNE_UNLOCKED_HERE: &str = "Mission objective completed. Unlocking Rune of Release.";
    pub const POINTS: &str = "You gain {n} Assault points!";
    pub const MINUTES_LEFT: &str = "Time remaining: {n} minutes (Earth time).";
    pub const SECONDS_LEFT: &str = "Time remaining: {n} seconds (Earth time).";
    pub const FALLEN: &str =
        "All party members have fallen in battle. Mission failure in 3 minutes.";
    pub const COMPLETE: &str = "Congratulations. You have been awarded Assault Points for the successful completion of your mission.";
    pub const FAILED: &str = "Your mission was not successful; however, the Empire recognizes your contribution and has awarded you Assault Points.";
    pub const OBTAINED_TAG: &str = "Obtained key item: Imperial Army ID tag.";
    pub const OBTAINED_ARMBAND: &str = "Obtained key item: Assault Armband.";
    pub const OBTAINED_ORDERS: &str = "Obtained key item: {o}.";
    /// ENGINE-AUTHORED lines.
    pub const NOT_CARRIED: &str =
        "That mission cannot be undertaken in this build; your tag is kept.";
    pub const PROMOTION_TEST: &str = "Naja Salaheem: Bring me an Imp Wing for your promotion test.";
    pub const PROMOTED: &str = "You have been promoted to {r}.";
    pub const RANK: &str = "Your mercenary rank is too low for that mission; your tag is kept.";
    pub const SEAL: &str = "A runic seal. It responds to Assault Orders and an Assault Armband.";
    pub const RUNE: &str = "A Rune of Release. It is sealed until the mission objective is met.";
    pub const ARMBAND_GIVER: &str =
        "Present your Assault Orders here to receive an Assault Armband.";
    pub const SHOP_POINTS: &str = "Not enough Assault points for that.";
    pub const SHOP_ROOM: &str = "You cannot carry that item now.";
    pub const SHOP_NOT_CARRIED: &str = "That item cannot be obtained in this build.";
    /// ENGINE: a helper's lines (Orichalcum Survey's Mulwahah).
    pub const HELPER: &str = "Find the ore vein and bring me what you dig up.";
    pub const HELPER_TOOL: &str = "Take this pickaxe. A plain one will not do here.";
    pub const HELPER_DONE: &str = "That is the ore. Well done.";
    /// ENGINE: a mission's point.
    pub const VEIN: &str = "A mining point. It wants the mission's pickaxe.";
    /// ENGINE: an escort's and an ally's lines (`crate::escort`).
    pub const ESCAPED: &str = "{n} has escaped.";
    pub const FELL: &str = "{n} has fallen.";
    pub const ESCORT: &str = "Stay close, but not too close.";
    pub const ALLY: &str = "We fight beside you.";
    /// ENGINE: a mimic mission's chests (Golden Salvage).
    pub const CHEST: &str = "A weathered chest. It might hold what you came for.";
    pub const CHEST_FOUND: &str = "Inside the chest lies the golden figurehead.";
    pub const CHEST_WOKE: &str = "The chest lurches open and lunges at you!";
    /// ENGINE: the fight rules' lines (`crate::fight_rules`).
    pub const WARPED: &str = "The {n} vanishes!";
    pub const LEFT: &str = "The {n} warps away!";
    pub const BECAME: &str = "The {n} becomes a {f}!";
    /// ENGINE: a gate mission's gates and hatches (Imperial Agent Rescue).
    pub const GATE: &str = "A dilapidated gate. Only a heavy blow would break it.";
    pub const GATE_STRUCK: &str = "The {n} shudders under the blow!";
    pub const GATE_BROKEN: &str = "The {n} gives way!";
    pub const HATCH: &str = "A pot hatch. A gate stands before it.";
    pub const HATCH_SHUT: &str = "The gate before the hatch still stands.";
    pub const HATCH_EMPTY: &str = "The pot is empty.";
    pub const HATCH_FOUND: &str = "The agent climbs out of the pot and warps to safety.";
    pub const CHEST_EMPTY: &str = "The chest holds nothing more of use.";
    /// ENGINE: a find mission's captives and switches (Saving Private
    /// Ryaaf, Building Bridges).
    pub const CAPTIVE: &str = "A captive soldier of the Imperial Army, bound and waiting.";
    pub const CAPTIVE_FOUND: &str = "You cut {n} loose. The soldier will make for the rune.";
    pub const CAPTIVE_FREE: &str = "Already freed, the soldier waits to leave with you.";
    pub const SWITCH: &str = "A lever for the backup bridge. It has not been thrown.";
    pub const SWITCH_SET: &str = "You throw the {n}. Machinery groans somewhere ahead.";
    pub const SWITCH_DONE: &str = "This lever has already been thrown.";
    /// ENGINE: a puppet mission's puppets (Wake the Puppet).
    pub const PUPPET: &str = "A dormant automaton, its key turned to the stop.";
    pub const PUPPET_WOKEN: &str =
        "You wind {n}. It whirs awake and trundles off toward the start.";
    pub const PUPPET_DONE: &str = "This automaton is already on its way back.";
    /// ENGINE: a lever mission's switches (Evade and Escape).
    pub const LEVER: &str = "A switch set into the rock. It has not been pressed.";
    pub const LEVER_SET: &str = "You press the {n}. Somewhere, stone grinds against stone.";
    pub const LEVER_DONE: &str = "This switch has already been pressed.";
    /// ENGINE: a wreck mission's wrecks (Demolition Duty).
    pub const WRECK: &str = "The hulk of a wrecked ship, fouling the channel.";
    pub const WRECK_DOWN: &str = "You set a charge to the {n}. Its timbers give way with a groan.";
    pub const WRECK_DONE: &str = "Nothing of this wreck is left to bring down.";
    /// ENGINE: a diver mission's divers (Searat Salvation).
    pub const DIVER: &str = "A Qiqirn diver, watching for a way back to its chief.";
    pub const DIVER_LED: &str = "You beckon the {n}. It scurries off toward its chief.";
    pub const DIVER_DONE: &str = "This diver is already on its way to its chief.";
    /// ENGINE: the finds of Counting Sheep, Breaking Morale, Imperial
    /// Treasure Retrieval, Lebros Supplies, Apkallu Breeding, Apkallu
    /// Seizure and Lost and Found.
    pub const SHEEP: &str = "A Karakul, penned and bleating.";
    pub const SHEEP_LED: &str = "You lead the {n} out. It trots off toward the start.";
    pub const SHEEP_DONE: &str = "This sheep is already on its way.";
    pub const CRATE: &str = "A crate of the Mamool Ja's supplies.";
    pub const CRATE_TAKEN: &str = "You make off with supplies from the {n}.";
    pub const CRATE_DONE: &str = "You have already taken what you can carry from here.";
    pub const COFFER: &str = "A coffer. Something glints inside.";
    pub const COFFER_TAKEN: &str = "You take a gem from the {n} for the Empire.";
    pub const COFFER_DONE: &str = "This coffer's gem is already taken.";
    pub const SOLDIER: &str = "A hungry soldier of the Imperial Army.";
    pub const SOLDIER_FED: &str = "You hand the {n} a meal. The soldier eats gratefully.";
    pub const SOLDIER_DONE: &str = "This soldier has eaten already.";
    pub const APKALLU: &str = "An apkallu, calling softly for its mate.";
    pub const APKALLU_LED: &str = "You coax the {n} along. It waddles off to find its mate.";
    pub const APKALLU_DONE: &str = "This apkallu is already on its way.";
    pub const HERD: &str = "A Fairy Apkallu, wary of strangers.";
    pub const HERD_LED: &str = "The {n} lets down its guard and waddles off toward the professor.";
    pub const HERD_DONE: &str = "This apkallu is already on its way to the professor.";
    /// ENGINE: Azure Ailments' physician.
    pub const PHYSICIAN: &str = "A physician of the Empire, gathering data on ailments.";
    pub const PHYSICIAN_RECORDED: &str =
        "{n} records your ailments: {k} of the {m} the study needs.";
    pub const PHYSICIAN_NOTHING: &str = "{n} finds no ailment on you not yet recorded.";
    pub const PHYSICIAN_DONE: &str = "The physician has all the data the study needs.";
    pub const CLUE: &str = "A spot where something might have been dropped.";
    pub const CLUE_FOUND: &str = "You search the spot and find the lost ring.";
    pub const CLUE_FAR: &str = "Nothing here. Tian Tian divines the ring some {d} yalms away.";
    pub const CLUE_DONE: &str = "You have already searched here.";
    /// ENGINE: a mine mission's mines (Defuse the Threat).
    pub const MINE: &str = "A land mine, half buried. Its fuse could be drawn.";
    pub const MINE_DEFUSED: &str = "You draw the mine's fuse. It is harmless now.";
    pub const MINE_DONE: &str = "This mine has already been defused.";
    /// ENGINE: a suspect mission's suspects (The Double Agent).
    pub const SUSPECT: &str = "A Qiqirn in the Empire's pay, or so it claims.";
    pub const SUSPECT_DONE: &str = "This one has already answered your accusation.";
    pub const SPY_CAUGHT: &str =
        "The accused Qiqirn's story falls apart. You have the double agent.";
    pub const SPY_WRONG: &str =
        "Not the spy. Protesting, it swears the one you want is some {d} yalms from here.";
    /// ENGINE: a race mission's supplies (Supplies Recovery).
    pub const SUPPLY_OURS: &str =
        "You recover a crate of supplies. Supplies: yours {a}, the Immortals' {b}.";
    pub const SUPPLY_THEIRS: &str =
        "The Immortals claim a crate of supplies. Supplies: yours {a}, the Immortals' {b}.";
}

/// One Assault area (`xi.assault.assaultArea` 0-4).
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub index: u8,
    pub name: &'static str,
    /// Its missions (`xi.assault.missionsByArea`), first and last.
    pub missions: (u8, u8),
    pub orders: u16,
    pub map: u16,
    /// The commander in Whitegate (owned id) and its event.
    pub commander: u32,
    pub event: u16,
}

/// A staging point's Runic Seal and armband giver.
#[derive(Clone, Debug, PartialEq)]
pub struct Staging {
    pub area: u8,
    pub zone: u16,
    pub seal: u32,
    pub seal_at: Vec3,
    pub giver: u32,
    pub giver_name: &'static str,
    pub giver_at: Point,
}

/// A monster of a mission.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    pub id: u32,
    pub name: &'static str,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
    pub levels: (u8, u8),
    pub model: u16,
    /// Its role in the objective.
    pub role: Role,
}

/// A mission monster's part in the objective (the table's `role` column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Its defeat counts toward the objective.
    Target,
    /// A target that is a notorious monster (not a troop).
    Boss,
    /// It stands in the way; its defeat does not count.
    Guard,
    /// A guard that stands only once the mission's item is found (Orichalcum
    /// Survey's Qiqirn Miners turn on the finder); its defeat does not count.
    Ambush,
    /// A chest that stands as an object until examined (Golden Salvage's
    /// Cursed Chests): the one drawn per run meets the objective, any other
    /// wakes as a hostile guard; its defeat does not count.
    Mimic,
    /// A monster's pet (a `pet` row, `crate::monster_pets`): it joins
    /// unseen beside its master and stands when its master calls it; its
    /// defeat does not count.
    Pet,
    /// The form another monster becomes (a `fight` row's `become`): it
    /// joins unseen at its former's place and stands only when its former
    /// becomes it; its defeat counts in its former's stead.
    Form,
    /// One of a mission's look-alikes (Siegemaster Assassination's Old
    /// Trolls): the one drawn per run is the target in disguise, whose
    /// defeat meets the objective (the mission's progress is 1); the
    /// others are guards.
    Disguised,
}

impl Role {
    pub fn counts(self) -> bool {
        matches!(self, Self::Target | Self::Boss | Self::Form)
    }
}

/// What an Assault fight rule (`fight` rows, timed by
/// [`crate::fight_rules`]) does to its monster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightAction {
    /// It leaves its fight and stands at another of its places (its row's
    /// and its `post` rows', drawn), once nothing fights; with `start`, its
    /// place as the mission opens is drawn among them.
    Warp,
    /// It leaves its fight and the area; its leaving counts as its defeat.
    Leave,
    /// It leaves, not defeated, and its form (owned id, a `form` monster)
    /// stands where it stood.
    Become(u32),
}

/// A fight rule of a mission's monster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    pub mob: u32,
    pub when: crate::fight_rules::When,
    pub action: FightAction,
}

/// A place a warping monster may stand at (`post` rows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub mob: u32,
    /// Server frame (y is down).
    pub at: [f32; 3],
}

/// A master's pet row (`pet` rows): its fate and its master's call rule,
/// in `crate::monster_pets`'s words (that module reads them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PetRow {
    pub master: u32,
    pub pet: u32,
    pub fate: &'static str,
    pub call: &'static str,
}

/// An object in a way that a mission monster's moves break (`gate` rows;
/// Imperial Agent Rescue's Dilapidated Gates): each `strike` move one of
/// the mission's monsters uses within [`GATE_REACH`] of it strikes it,
/// one time in two, for that move's hits; at `hits` it gives way.
#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub id: u32,
    pub name: &'static str,
    /// Server frame (y is down).
    pub at: [f32; 3],
    pub hits: u8,
}

/// An object examined once its gate is broken (`hatch` rows; Imperial
/// Agent Rescue's Pot Hatches): the one drawn per run holds what the
/// objective asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Hatch {
    pub id: u32,
    pub name: &'static str,
    /// Server frame (y is down).
    pub at: [f32; 3],
    /// The gate before it (owned id).
    pub gate: u32,
}

/// What a `find` row is (its lines): a captive to rescue or a switch to
/// set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindKind {
    Captive,
    Switch,
    /// One of a mission's suspects (The Double Agent's Qiqirn Spies),
    /// accused by examining it: the one drawn per run is the culprit, whose
    /// capture meets the objective (the mission's progress is 1); each
    /// other accused costs [`FALSE_ACCUSATION`] points and says how far the
    /// culprit is.
    Suspect,
    /// A land mine to defuse (Defuse the Threat's Qiqirn Mines), its lines.
    Mine,
    /// A puppet to wake and send back (Wake the Puppet's Mark-II
    /// automatons), its lines.
    Puppet,
    /// A switch that opens a way out (Evade and Escape's three), its lines.
    Lever,
    /// A wreck to bring down (Demolition Duty's five), its lines.
    Wreck,
    /// A diver to lead back to its chief (Searat Salvation's five), its
    /// lines.
    Diver,
    /// A sheep to lead out (Counting Sheep's Karakul), its lines.
    Sheep,
    /// A crate to take supplies from (Breaking Morale's Supplies Crates), its lines.
    Crate,
    /// A coffer to take a gem from (Imperial Treasure Retrieval's), its lines.
    Coffer,
    /// A soldier to feed (Lebros Supplies' Imperial Stormers), its lines.
    Soldier,
    /// An apkallu to send to its mate (Apkallu Breeding's), its lines.
    Apkallu,
    /// A Fairy Apkallu to herd to the professor (Apkallu Seizure's), its lines.
    Herd,
    /// A spot to search (Lost and Found's ???): the one drawn per run holds
    /// the ring, whose finding meets the objective (the mission's progress
    /// is 1); another says how far the ring is, as a suspect does, at no
    /// cost.
    Clue,
    /// A physician who records the character's negative statuses (Azure
    /// Ailments' Soulflayer Garjham): the mission's progress is the
    /// distinct statuses to record; the one find of its mission.
    Physician,
}

impl FindKind {
    /// A kind of which one find is drawn per run and meets the objective
    /// (suspects and clues).
    pub fn drawn(self) -> bool {
        matches!(self, Self::Suspect | Self::Clue)
    }
}

/// BG-Wiki (The Double Agent): the points each false accusation takes
/// from the reward.
pub const FALSE_ACCUSATION: u32 = 66;

/// An object or NPC the character finds by examining it (`find` rows;
/// Saving Private Ryaaf's captives, Building Bridges' switches): each found
/// counts toward the objective, which asks for all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub id: u32,
    pub name: &'static str,
    /// Server frame (y is down).
    pub at: [f32; 3],
    pub kind: FindKind,
}

/// The most `find` rows of a mission.
pub const MAX_FINDS: usize = 32;

/// The reach of a gate-striking move, metres (LandSandBoat's
/// `Mamool_Ja_Warder.lua`: a gate within 10 of the user).
pub const GATE_REACH: f32 = 10.;

/// ENGINE-AUTHORED: the side and height (metres) of the closed doorway a
/// standing gate makes. In the game the gate stands in a door of the
/// zone that opens when the gate breaks (LandSandBoat's
/// `Dilapidated_Gate.lua` opens its door); the engine closes a square box
/// this wide about the gate's place instead, wider than the doorway
/// whichever way it faces.
pub const GATE_SIDE: f32 = 6.;
pub const GATE_HEIGHT: f32 = 4.;

impl Gate {
    /// The closed doorway of this gate while it stands, a field door of
    /// the session (`crate::field_doors::Door`; never saved): a
    /// [`GATE_SIDE`] square box [`GATE_HEIGHT`] tall standing on `feet`,
    /// the gate's place on the floor. Bodies meet it as they meet a closed
    /// door.
    pub fn doorway(&self, feet: Vec3) -> crate::field_doors::Door {
        crate::field_doors::Door {
            id: self.id,
            name: self.name.into(),
            tag: *b"gate",
            centre: feet + Vec3::Y * (GATE_HEIGHT * 0.5),
            extent: Vec3::new(GATE_SIDE, GATE_HEIGHT, GATE_SIDE),
            yaw: 0.,
            locked: true,
            opens: Vec::new(),
        }
    }
}

/// A mission's helper, who hands over a temporary tool and takes the item
/// it finds (Orichalcum Survey's Mulwahah): handing the item over meets the
/// objective.
#[derive(Clone, Debug, PartialEq)]
pub struct Helper {
    pub id: u32,
    pub name: &'static str,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
    /// The temporary tool handed over (`crate::temporary_items`).
    pub tool: u16,
    /// The temporary item the mission asks for.
    pub item: u16,
}

/// A point the mission's tool works (`crate::helm`'s rates).
#[derive(Clone, Debug, PartialEq)]
pub struct Vein {
    pub id: u32,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
}

/// A mission's escort (`escort`, `leg`, `approach`, `walk`, `escape` and
/// `say` rows): an actor that walks a route of LandSandBoat path points;
/// its arrival meets the objective, its escape or fall fails the mission
/// (`crate::escort`).
#[derive(Clone, Debug, PartialEq)]
pub struct Escort {
    pub id: u32,
    pub name: &'static str,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
    pub level: u8,
    pub react: crate::escort::React,
    /// Walking and running speeds (LandSandBoat's speed units).
    pub speed: (u8, u8),
    /// Path points: (leg, point) and LandSandBoat's place (server frame).
    pub legs: Vec<(u8, u8, [f32; 3])>,
    pub approach: Vec<Stretch>,
    pub walk: Vec<Stretch>,
    pub escape: Vec<Stretch>,
    /// The owned zone messages it says (`crate::lsb_talk`'s text cue).
    pub says: Vec<(Say, u32)>,
}

/// A stretch of a route: points `from..=to` (reversed when `from > to`) of
/// one of `legs` (one drawn per run when several; the whole leg without a
/// span), walked out and back when `back`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub legs: Vec<u8>,
    pub span: Option<(u8, u8)>,
    pub back: bool,
}

/// When an escort speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    Start,
    Crowded,
    Monster,
    Stray,
    Tired,
    Caught,
    Arrived,
    Escaped,
}

impl Say {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "start" => Self::Start,
            "crowded" => Self::Crowded,
            "monster" => Self::Monster,
            "stray" => Self::Stray,
            "tired" => Self::Tired,
            "caught" => Self::Caught,
            "arrived" => Self::Arrived,
            "escaped" => Self::Escaped,
            _ => return None,
        })
    }
}

impl Escort {
    /// Its spot, engine frame (before grounding).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
    fn points(&self, stretches: &[Stretch], seed: &mut u64) -> Option<Vec<Vec3>> {
        let mut out = Vec::new();
        for s in stretches {
            let leg = if s.legs.len() == 1 {
                s.legs[0]
            } else {
                *seed = mix(*seed);
                s.legs[(*seed % s.legs.len() as u64) as usize]
            };
            let pts: Vec<(u8, Vec3)> = self
                .legs
                .iter()
                .filter(|(l, _, _)| *l == leg)
                .map(|(_, n, p)| (*n, Vec3::new(p[0], -p[1], p[2])))
                .collect();
            if pts.is_empty() {
                return None;
            }
            let mut picked: Vec<Vec3> = match s.span {
                None => pts.iter().map(|(_, p)| *p).collect(),
                Some((a, b)) => {
                    let (lo, hi) = (a.min(b), a.max(b));
                    let mut v: Vec<Vec3> = pts
                        .iter()
                        .filter(|(n, _)| (lo..=hi).contains(n))
                        .map(|(_, p)| *p)
                        .collect();
                    if v.len() != usize::from(hi - lo) + 1 {
                        return None;
                    }
                    if a > b {
                        v.reverse();
                    }
                    v
                }
            };
            if s.back {
                let back: Vec<Vec3> = picked.iter().rev().skip(1).copied().collect();
                picked.extend(back);
            }
            out.extend(picked);
        }
        Some(out)
    }
    /// The route of a run drawn from `seed` (one leg of several, per
    /// stretch); `None` when a stretch names a point the legs lack.
    pub fn route(&self, seed: u64) -> Option<crate::escort::Route> {
        let mut seed = seed;
        Some(crate::escort::Route::new(
            self.points(&self.approach, &mut seed)?,
            self.points(&self.walk, &mut seed)?,
            self.points(&self.escape, &mut seed)?,
        ))
    }
    /// The owned message it says at `say`.
    pub fn says(&self, say: Say) -> Option<u32> {
        self.says.iter().find(|(s, _)| *s == say).map(|(_, m)| *m)
    }
}

/// An NPC ally of a mission (`ally` rows): it follows the character and
/// strikes its enemy (`crate::escort::Follower`); the `lead`'s fall fails
/// the mission.
#[derive(Clone, Debug, PartialEq)]
pub struct Ally {
    pub id: u32,
    pub name: &'static str,
    /// LandSandBoat's position (server frame: y is down).
    pub at: [f32; 3],
    pub level: u8,
    pub lead: bool,
}

/// ENGINE: how near the lead ally must come to a mission's goal.
pub const GOAL_REACH: f32 = 8.;

impl Ally {
    /// Its spot, engine frame (before grounding).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
}

fn stretches(s: &str, line: &str) -> Result<Vec<Stretch>, String> {
    let bad = || format!("assault route: {line}");
    s.split(' ')
        .map(|t| {
            let (t, back) = match t.strip_suffix('~') {
                Some(t) => (t, true),
                None => (t, false),
            };
            let (legs, span) = match t.split_once(':') {
                Some((l, span)) => {
                    let (a, b) = span.split_once('-').ok_or_else(bad)?;
                    let a = a.parse::<u8>().map_err(|_| bad())?;
                    let b = b.parse::<u8>().map_err(|_| bad())?;
                    (l, Some((a, b)))
                }
                None => (t, None),
            };
            let legs = legs
                .split('/')
                .map(|l| l.parse::<u8>().map_err(|_| bad()))
                .collect::<Result<Vec<_>, _>>()?;
            if legs.is_empty() || (legs.len() > 1 && span.is_some()) {
                return Err(bad());
            }
            Ok(Stretch { legs, span, back })
        })
        .collect()
}

/// One loot row: nothing (`item` 0) or one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loot {
    pub item: u16,
    pub weight: u16,
}

/// A mission the engine carries (LandSandBoat scripts it).
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub id: u8,
    pub area: u8,
    pub name: &'static str,
    pub zone: u16,
    /// The main level the Runic Seal asks.
    pub level: u8,
    /// The mercenary rank a commander asks ([`rank`]).
    pub rank: u8,
    pub minutes: u32,
    pub start: Point,
    pub points: u32,
    pub progress: u8,
    pub rune: u32,
    pub rune_at: Vec3,
    pub exit: Point,
    /// The Rune of Release's map square (`releasePos`: A=0), when a source
    /// names it.
    pub grid: Option<(u8, u8)>,
    pub mobs: Vec<Mob>,
    /// Loot groups, each rolled once.
    pub loot: Vec<Vec<Loot>>,
    /// The helper whose hand-over meets the objective, if any.
    pub helper: Option<Helper>,
    /// The points its tool works; one holds the item.
    pub veins: Vec<Vein>,
    /// What the other points give when they give anything.
    pub vein_item: u16,
    /// The escort whose arrival meets the objective, if any.
    pub escort: Option<Escort>,
    /// ENGINE-AUTHORED: the place (server frame: y is down) the lead ally
    /// is taken to; its coming within [`GOAL_REACH`] meets the objective
    /// (Escort Professor Chanoix).
    pub goal: Option<[f32; 3]>,
    /// The NPC allies fighting beside the character.
    pub allies: Vec<Ally>,
    /// Its monsters' pets and their masters' calls.
    pub pets: Vec<PetRow>,
    /// Its monsters' fight rules, in table order.
    pub fights: Vec<Fight>,
    /// The places its warping monsters stand at besides their rows'.
    pub posts: Vec<Post>,
    /// The objects its monsters' moves break, and the moves (LandSandBoat
    /// mob skill ids) and the hits each counts.
    pub gates: Vec<Gate>,
    pub strikes: Vec<(u16, u8)>,
    /// The objects examined behind its gates; one drawn holds the
    /// objective.
    pub hatches: Vec<Hatch>,
    /// The objects and NPCs found by examining them; all of them meet the
    /// objective.
    pub finds: Vec<Find>,
    /// A race mission's (`race` row) supplies to win: each target felled
    /// gives one, to the character or to its allies by the felling blow;
    /// the first to this many wins, else the side holding more once every
    /// target is felled (a tie is the allies').
    pub race: Option<u8>,
    /// Described but not offered (a `held` row): the commanders refuse it
    /// as a mission not carried.
    pub held: bool,
}

impl Mission {
    /// The places monster `id` may stand at: its row's, then its `post`
    /// rows' (server frame).
    pub fn places(&self, id: u32) -> Vec<[f32; 3]> {
        self.mobs
            .iter()
            .filter(|o| o.id == id)
            .map(|o| o.at)
            .chain(self.posts.iter().filter(|p| p.mob == id).map(|p| p.at))
            .collect()
    }
    /// The monster whose form `id` is (its `become` rule's).
    pub fn former_of(&self, id: u32) -> Option<u32> {
        self.fights
            .iter()
            .find(|f| f.action == FightAction::Become(id))
            .map(|f| f.mob)
    }
    /// The time limit in 60 Hz ticks.
    pub fn limit(&self) -> u32 {
        self.minutes * 60 * TICKS_PER_SECOND
    }
    /// The Rune of Release's map square, as the game names it ("I-8").
    pub fn square(&self) -> Option<String> {
        self.grid
            .map(|(x, z)| format!("{}-{}", char::from(b'A' + x), z))
    }
    /// One completion's loot from `seed` (nothing rolled is left out).
    pub fn roll(&self, seed: u64) -> Vec<u16> {
        let mut out = Vec::new();
        for (n, g) in self.loot.iter().enumerate() {
            let total: u32 = g.iter().map(|r| u32::from(r.weight)).sum();
            let roll = (mix(seed ^ (n as u64 + 1).wrapping_mul(0x2545_f491_4f6c_dd1d))
                % u64::from(total)) as u32
                + 1;
            let mut sum = 0;
            if let Some(row) = g.iter().find(|r| {
                sum += u32::from(r.weight);
                roll <= sum
            }) {
                if row.item != 0 {
                    out.push(row.item);
                }
            }
        }
        out
    }
}

/// One shop row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ware {
    pub area: u8,
    pub slot: u8,
    pub item: u16,
    pub price: u32,
}

/// The whole table.
#[derive(Debug)]
pub struct Tables {
    /// Rytaal (owned id), his event and his closed event.
    pub rytaal: (u32, u16, u16),
    pub areas: Vec<Area>,
    pub staging: Vec<Staging>,
    pub missions: Vec<Mission>,
    pub shop: Vec<Ware>,
    /// The instance areas' starts the sources name (`entrance` rows), the
    /// places an unscripted mission's start is chosen from.
    pub entrances: Vec<Entrance>,
}

/// A start in an instance area that a source names: an instance row's or
/// a spawn file comment's (LandSandBoat), of `mission` (0: not an Assault
/// mission's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    pub zone: u16,
    pub mission: u8,
    pub at: Point,
}

fn owned(s: &str, zone: u16, line: &str) -> Result<u32, String> {
    let id = u32::from_str_radix(s, 16).map_err(|_| format!("assault id: {line}"))?;
    if id >> 24 != 1 || (id >> 12) & 0xfff != u32::from(zone) || id & 0xfff == 0 {
        return Err(format!("assault entity of another zone: {line}"));
    }
    Ok(id)
}

/// ENGINE-AUTHORED: the placement rule for a mission's rows no source
/// places (`place` rows; LandSandBoat leaves them at 0,0,0 and BG-Wiki
/// gives only directions). `n` spots taken from `anchors` (places the
/// table's LandSandBoat rows hold in the area, server frame) inside
/// `region`, one or more rectangles (server x0, z0, x1, z1, either corner
/// first): the first is the anchor nearest the first rectangle's middle,
/// each next the anchor farthest from the spots already taken (ties: the
/// earlier anchor), so the rows spread over the region; spots within
/// [`PLACE_APART`] of each other count once. `None` when the region holds
/// fewer than `n` such spots, or is none. Nothing is drawn: the same table
/// places the same way on every install.
pub fn spread(anchors: &[[f32; 3]], region: &[[f32; 4]], n: usize) -> Option<Vec<[f32; 3]>> {
    let bounds = |r: &[f32; 4]| {
        (
            (r[0].min(r[2]), r[0].max(r[2])),
            (r[1].min(r[3]), r[1].max(r[3])),
        )
    };
    let inside = |a: &[f32; 3]| {
        region.iter().any(|r| {
            let ((x0, x1), (z0, z1)) = bounds(r);
            (x0..=x1).contains(&a[0]) && (z0..=z1).contains(&a[2])
        })
    };
    let flat = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let mut pool: Vec<[f32; 3]> = Vec::new();
    for a in anchors {
        if inside(a) && pool.iter().all(|p| flat(*p, *a) >= PLACE_APART) {
            pool.push(*a);
        }
    }
    if pool.len() < n {
        return None;
    }
    let ((x0, x1), (z0, z1)) = bounds(region.first()?);
    let middle = [(x0 + x1) / 2., 0., (z0 + z1) / 2.];
    let mut taken: Vec<[f32; 3]> = Vec::with_capacity(n);
    while taken.len() < n {
        // The anchor whose score is best: nearest the middle first, then
        // farthest from those taken; strict comparison keeps the earlier.
        let score = |a: [f32; 3]| {
            if taken.is_empty() {
                -flat(a, middle)
            } else {
                taken
                    .iter()
                    .map(|t| flat(*t, a))
                    .fold(f32::INFINITY, f32::min)
            }
        };
        let mut best: Option<(usize, f32)> = None;
        for (i, a) in pool.iter().enumerate() {
            let s = score(*a);
            if best.is_none_or(|b| s > b.1) {
                best = Some((i, s));
            }
        }
        taken.push(pool.swap_remove(best?.0));
        // `swap_remove` reorders the pool; keep table order for ties.
        pool.sort_by_key(|p| anchors.iter().position(|a| a == p));
    }
    Some(taken)
}

/// Spots of the placement rule ([`spread`]) closer than this (metres,
/// across the floor) are one spot.
pub const PLACE_APART: f32 = 2.;
/// A place within this (metres, across the floor) of the mission's start
/// is not taken: nothing stands on the character as it arrives.
pub const PLACE_CLEAR: f32 = 20.;

/// A row's place: its x, y and z, or `-` three times for a place the
/// mission's `place` row gives (NaN until then).
fn spot_of(x: &str, y: &str, z: &str, line: &str) -> Result<[f32; 3], String> {
    if [x, y, z] == ["-"; 3] {
        return Ok([f32::NAN; 3]);
    }
    let float = |s: &str| {
        s.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("assault number: {line}"))
    };
    Ok([float(x)?, float(y)?, float(z)?])
}

/// Each mission's rows written `-` for their place stand at the spots its
/// `place` row's region gives ([`spread`]), in table order (its monsters,
/// then its finds), from the places the area's other rows hold (monsters
/// other than pets and forms, and finds) but those within [`PLACE_CLEAR`]
/// of the mission's start.
fn place_rows(t: &mut Tables, regions: &[(u8, Vec<[f32; 4]>)]) -> Result<(), String> {
    let unplaced = |a: &[f32; 3]| a[0].is_nan();
    // The anchors of each region's area, taken before any row is placed
    // (a placed row is no anchor for another mission).
    let mut pools: Vec<(usize, Vec<[f32; 3]>)> = Vec::new();
    for (id, _) in regions {
        let Some(k) = t.missions.iter().position(|m| m.id == *id) else {
            return Err(format!("assault place outside its mission: {id}"));
        };
        let zone = t.missions[k].zone;
        let start = t.missions[k].start.position;
        let anchors: Vec<[f32; 3]> = t
            .missions
            .iter()
            .filter(|m| m.zone == zone)
            .flat_map(|m| {
                m.mobs
                    .iter()
                    .filter(|o| !matches!(o.role, Role::Pet | Role::Form))
                    .map(|o| o.at)
                    .chain(m.finds.iter().map(|f| f.at))
            })
            .filter(|a| !unplaced(a) && (a[0] - start.x).hypot(a[2] - start.z) >= PLACE_CLEAR)
            .collect();
        pools.push((k, anchors));
    }
    for ((id, region), (k, anchors)) in regions.iter().zip(pools) {
        let m = &mut t.missions[k];
        let n = m.mobs.iter().filter(|o| unplaced(&o.at)).count()
            + m.finds.iter().filter(|f| unplaced(&f.at)).count();
        let mut spots = spread(&anchors, region, n)
            .ok_or_else(|| format!("assault mission {id}: its region holds too few places"))?
            .into_iter();
        for at in m
            .mobs
            .iter_mut()
            .map(|o| &mut o.at)
            .chain(m.finds.iter_mut().map(|f| &mut f.at))
            .filter(|a| unplaced(a))
        {
            *at = spots.next().unwrap_or(*at);
        }
    }
    let left = t.missions.iter().find(|m| {
        m.mobs.iter().any(|o| unplaced(&o.at)) || m.finds.iter().any(|f| unplaced(&f.at))
    });
    match left {
        Some(m) => Err(format!("assault mission {}: a row with no place", m.id)),
        None => Ok(()),
    }
}

pub fn parse(text: &'static str) -> Result<Tables, String> {
    let mut regions: Vec<(u8, Vec<[f32; 4]>)> = Vec::new();
    let mut t = Tables {
        rytaal: (0, 0, 0),
        areas: Vec::new(),
        staging: Vec::new(),
        missions: Vec::new(),
        shop: Vec::new(),
        entrances: Vec::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("assault number: {line}"))
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("assault integer: {line}"))
        };
        let small = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("assault value: {line}"));
        let wide = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("assault value: {line}"));
        match f[..] {
            ["rytaal", id, event, closed] => {
                t.rytaal = (
                    owned(id, crate::landscapes::AHT_URHGAN_WHITEGATE, line)?,
                    wide(event)?,
                    wide(closed)?,
                );
            }
            ["area", i, name, first, last, orders, map, commander, event] => {
                let index = small(i)?;
                let missions = (small(first)?, small(last)?);
                if usize::from(index) != t.areas.len()
                    || missions.0 != index * 10 + 1
                    || missions.1 != missions.0 + 9
                {
                    return Err(format!("assault area: {line}"));
                }
                t.areas.push(Area {
                    index,
                    name,
                    missions,
                    orders: wide(orders)?,
                    map: wide(map)?,
                    commander: owned(commander, crate::landscapes::AHT_URHGAN_WHITEGATE, line)?,
                    event: wide(event)?,
                });
            }
            ["staging", a, z, seal, sx, sy, sz, giver, name, gx, gy, gz, gr] => {
                let zone = wide(z)?;
                let at = server_point(zone, float(sx)?, float(sy)?, float(sz)?, 0);
                t.staging.push(Staging {
                    area: small(a)?,
                    zone,
                    seal: owned(seal, zone, line)?,
                    seal_at: at.position,
                    giver: owned(giver, zone, line)?,
                    giver_name: name,
                    giver_at: server_point(zone, float(gx)?, float(gy)?, float(gz)?, small(gr)?),
                });
            }
            ["mission", id, a, name, z, level, rank, minutes, x, y, w, r, points, progress, rune, rx, ry, rz, ez, ex, ey, ew, er, gx, gz] =>
            {
                let zone = wide(z)?;
                let exit_zone = wide(ez)?;
                let id = small(id)?;
                let area = small(a)?;
                if !(1..=MISSIONS).contains(&id) || usize::from(area) >= AREAS {
                    return Err(format!("assault mission: {line}"));
                }
                t.missions.push(Mission {
                    id,
                    area,
                    name,
                    zone,
                    level: small(level)?,
                    rank: small(rank)?,
                    minutes: n(minutes)?,
                    start: server_point(zone, float(x)?, float(y)?, float(w)?, small(r)?),
                    points: n(points)?,
                    progress: small(progress)?,
                    rune: owned(rune, zone, line)?,
                    rune_at: server_point(zone, float(rx)?, float(ry)?, float(rz)?, 0).position,
                    exit: server_point(exit_zone, float(ex)?, float(ey)?, float(ew)?, small(er)?),
                    grid: match (gx, gz) {
                        ("-", "-") => None,
                        _ => Some((small(gx)?, small(gz)?)),
                    },
                    mobs: Vec::new(),
                    loot: Vec::new(),
                    helper: None,
                    veins: Vec::new(),
                    vein_item: 0,
                    escort: None,
                    goal: None,
                    allies: Vec::new(),
                    pets: Vec::new(),
                    fights: Vec::new(),
                    posts: Vec::new(),
                    gates: Vec::new(),
                    strikes: Vec::new(),
                    hatches: Vec::new(),
                    finds: Vec::new(),
                    race: None,
                    held: false,
                });
            }
            ["mob", m, id, name, x, y, z, lo, hi, model, role] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault mob outside its mission: {line}"))?;
                let levels = (small(lo)?, small(hi)?);
                if levels.0 == 0 || levels.0 > levels.1 || levels.1 > 99 {
                    return Err(format!("assault mob levels: {line}"));
                }
                mission.mobs.push(Mob {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: spot_of(x, y, z, line)?,
                    levels,
                    model: wide(model)?,
                    role: match role {
                        "target" => Role::Target,
                        "boss" => Role::Boss,
                        "guard" => Role::Guard,
                        "ambush" => Role::Ambush,
                        "mimic" => Role::Mimic,
                        "pet" => Role::Pet,
                        "form" => Role::Form,
                        "disguised" => Role::Disguised,
                        _ => return Err(format!("assault mob role: {line}")),
                    },
                });
            }
            ["helper", m, id, name, x, y, z, tool, item] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault helper outside its mission: {line}"))?;
                if mission.helper.is_some() {
                    return Err(format!("assault helper twice: {line}"));
                }
                mission.helper = Some(Helper {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: [float(x)?, float(y)?, float(z)?],
                    tool: wide(tool)?,
                    item: wide(item)?,
                });
            }
            ["vein", m, id, x, y, z] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault vein outside its mission: {line}"))?;
                mission.veins.push(Vein {
                    id: owned(id, mission.zone, line)?,
                    at: [float(x)?, float(y)?, float(z)?],
                });
            }
            ["vein-item", m, item] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault vein item outside its mission: {line}"))?;
                mission.vein_item = wide(item)?;
            }
            ["escort", m, id, name, x, y, z, level, react, walk, run] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault escort outside its mission: {line}"))?;
                if mission.escort.is_some() {
                    return Err(format!("assault escort twice: {line}"));
                }
                mission.escort = Some(Escort {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: [float(x)?, float(y)?, float(z)?],
                    level: small(level)?,
                    react: match react {
                        "flee" => crate::escort::React::Flee,
                        "keep" => crate::escort::React::Keep,
                        _ => return Err(format!("assault escort react: {line}")),
                    },
                    speed: (small(walk)?, small(run)?),
                    legs: Vec::new(),
                    approach: Vec::new(),
                    walk: Vec::new(),
                    escape: Vec::new(),
                    says: Vec::new(),
                });
            }
            ["leg", m, leg, point, x, y, z] => {
                let m = small(m)?;
                let e = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .and_then(|o| o.escort.as_mut())
                    .ok_or_else(|| format!("assault leg outside an escort: {line}"))?;
                let (leg, point) = (small(leg)?, small(point)?);
                // A leg's points are listed in order, each once.
                if e.legs.iter().any(|(l, n, _)| *l == leg && *n == point)
                    || e.legs
                        .last()
                        .is_some_and(|(l, n, _)| *l == leg && *n + 1 != point)
                {
                    return Err(format!("assault leg order: {line}"));
                }
                e.legs.push((leg, point, [float(x)?, float(y)?, float(z)?]));
            }
            [kind @ ("approach" | "walk" | "escape"), m, route] => {
                let m = small(m)?;
                let e = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .and_then(|o| o.escort.as_mut())
                    .ok_or_else(|| format!("assault route outside an escort: {line}"))?;
                let r = stretches(route, line)?;
                let slot = match kind {
                    "approach" => &mut e.approach,
                    "walk" => &mut e.walk,
                    _ => &mut e.escape,
                };
                if !slot.is_empty() {
                    return Err(format!("assault route twice: {line}"));
                }
                *slot = r;
            }
            ["say", m, cue, message] => {
                let m = small(m)?;
                let e = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .and_then(|o| o.escort.as_mut())
                    .ok_or_else(|| format!("assault say outside an escort: {line}"))?;
                let cue = Say::parse(cue).ok_or_else(|| format!("assault say: {line}"))?;
                if e.says(cue).is_some() {
                    return Err(format!("assault say twice: {line}"));
                }
                e.says.push((cue, n(message)?));
            }
            ["goal", m, x, y, z] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault goal outside its mission: {line}"))?;
                if mission.goal.is_some() {
                    return Err(format!("assault goal twice: {line}"));
                }
                mission.goal = Some([float(x)?, float(y)?, float(z)?]);
            }
            ["ally", m, id, name, x, y, z, level, role] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault ally outside its mission: {line}"))?;
                let level = small(level)?;
                if level == 0 || level > 99 {
                    return Err(format!("assault ally level: {line}"));
                }
                mission.allies.push(Ally {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: [float(x)?, float(y)?, float(z)?],
                    level,
                    lead: match role {
                        "lead" => true,
                        "soldier" => false,
                        _ => return Err(format!("assault ally role: {line}")),
                    },
                });
            }
            ["pet", m, master, pet, fate, call] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault pet outside its mission: {line}"))?;
                mission.pets.push(PetRow {
                    master: owned(master, mission.zone, line)?,
                    pet: owned(pet, mission.zone, line)?,
                    fate,
                    call,
                });
            }
            ["fight", m, mob, when, ref action @ ..] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault fight outside its mission: {line}"))?;
                let when = crate::fight_rules::When::parse(when)
                    .map_err(|e| format!("assault fight: {e}: {line}"))?;
                let action = match action {
                    ["warp"] => FightAction::Warp,
                    ["leave"] => FightAction::Leave,
                    ["become", form] => FightAction::Become(owned(form, mission.zone, line)?),
                    _ => return Err(format!("assault fight action: {line}")),
                };
                mission.fights.push(Fight {
                    mob: owned(mob, mission.zone, line)?,
                    when,
                    action,
                });
            }
            ["post", m, mob, x, y, z] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault post outside its mission: {line}"))?;
                mission.posts.push(Post {
                    mob: owned(mob, mission.zone, line)?,
                    at: [float(x)?, float(y)?, float(z)?],
                });
            }
            ["gate", m, id, name, x, y, z, hits] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault gate outside its mission: {line}"))?;
                let hits = small(hits)?;
                if hits == 0 {
                    return Err(format!("assault gate hits: {line}"));
                }
                mission.gates.push(Gate {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: [float(x)?, float(y)?, float(z)?],
                    hits,
                });
            }
            ["held", m] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault held outside its mission: {line}"))?;
                if mission.held {
                    return Err(format!("assault held twice: {line}"));
                }
                mission.held = true;
            }
            ["strike", m, skill, hits] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault strike outside its mission: {line}"))?;
                let (skill, hits) = (wide(skill)?, small(hits)?);
                if hits == 0 || mission.strikes.iter().any(|s| s.0 == skill) {
                    return Err(format!("assault strike: {line}"));
                }
                mission.strikes.push((skill, hits));
            }
            ["hatch", m, id, name, x, y, z, gate] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault hatch outside its mission: {line}"))?;
                mission.hatches.push(Hatch {
                    id: owned(id, mission.zone, line)?,
                    name,
                    at: [float(x)?, float(y)?, float(z)?],
                    gate: owned(gate, mission.zone, line)?,
                });
            }
            ["race", m, need] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault race outside its mission: {line}"))?;
                let need = small(need)?;
                if need == 0 || mission.race.is_some() {
                    return Err(format!("assault race: {line}"));
                }
                mission.race = Some(need);
            }
            ["find", m, id, name, x, y, z, kind] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault find outside its mission: {line}"))?;
                let kind = match kind {
                    "captive" => FindKind::Captive,
                    "switch" => FindKind::Switch,
                    "suspect" => FindKind::Suspect,
                    "mine" => FindKind::Mine,
                    "puppet" => FindKind::Puppet,
                    "lever" => FindKind::Lever,
                    "wreck" => FindKind::Wreck,
                    "diver" => FindKind::Diver,
                    "sheep" => FindKind::Sheep,
                    "crate" => FindKind::Crate,
                    "coffer" => FindKind::Coffer,
                    "soldier" => FindKind::Soldier,
                    "apkallu" => FindKind::Apkallu,
                    "herd" => FindKind::Herd,
                    "clue" => FindKind::Clue,
                    "physician" => FindKind::Physician,
                    _ => return Err(format!("assault find kind: {line}")),
                };
                let id = owned(id, mission.zone, line)?;
                if mission.finds.iter().any(|f| f.id == id) {
                    return Err(format!("assault find twice: {line}"));
                }
                mission.finds.push(Find {
                    id,
                    name,
                    at: spot_of(x, y, z, line)?,
                    kind,
                });
            }
            ["loot", m, g, item, weight] => {
                let m = small(m)?;
                let mission = t
                    .missions
                    .iter_mut()
                    .find(|o| o.id == m)
                    .ok_or_else(|| format!("assault loot outside its mission: {line}"))?;
                let g = usize::from(small(g)?);
                if g == mission.loot.len() + 1 {
                    mission.loot.push(Vec::new());
                }
                let weight = wide(weight)?;
                if g == 0 || g != mission.loot.len() || weight == 0 {
                    return Err(format!("assault loot: {line}"));
                }
                mission.loot[g - 1].push(Loot {
                    item: wide(item)?,
                    weight,
                });
            }
            ["shop", a, slot, item, price] => {
                let ware = Ware {
                    area: small(a)?,
                    slot: small(slot)?,
                    item: wide(item)?,
                    price: n(price)?,
                };
                if usize::from(ware.area) >= AREAS
                    || ware.slot == 0
                    || ware.price == 0
                    || t.shop
                        .iter()
                        .any(|w| w.area == ware.area && w.slot == ware.slot)
                {
                    return Err(format!("assault shop: {line}"));
                }
                t.shop.push(ware);
            }
            ["entrance", z, m, x, y, w, r] => {
                let zone = wide(z)?;
                let mission = small(m)?;
                if mission > MISSIONS {
                    return Err(format!("assault entrance: {line}"));
                }
                t.entrances.push(Entrance {
                    zone,
                    mission,
                    at: server_point(zone, float(x)?, float(y)?, float(w)?, small(r)?),
                });
            }
            ["place", m, x0, z0, x1, z1] => {
                let m = small(m)?;
                if !t.missions.iter().any(|o| o.id == m) {
                    return Err(format!("assault place: {line}"));
                }
                let r = [float(x0)?, float(z0)?, float(x1)?, float(z1)?];
                match regions.iter_mut().find(|g| g.0 == m) {
                    Some(g) => g.1.push(r),
                    None => regions.push((m, vec![r])),
                }
            }
            _ => return Err(format!("assault row: {line}")),
        }
    }
    place_rows(&mut t, &regions)?;
    if t.rytaal.0 == 0 || t.areas.len() != AREAS {
        return Err("assault table shape".into());
    }
    for m in &t.missions {
        let a = &t.areas[usize::from(m.area)];
        // A form counts in its former's stead: not one more target.
        let targets = m
            .mobs
            .iter()
            .filter(|o| o.role.counts() && o.role != Role::Form)
            .count();
        check_fights(m)?;
        // A disguise mission is met by the drawn look-alike's defeat: one
        // in progress, no other target counts, and nothing else meets it.
        let disguised = m.mobs.iter().filter(|o| o.role == Role::Disguised).count();
        let disguise = disguised == 0
            || (m.progress == 1
                && targets == 0
                && disguised >= 2
                && m.helper.is_none()
                && m.escort.is_none()
                && m.hatches.is_empty()
                && m.finds.is_empty()
                && m.race.is_none()
                && m.mobs.iter().all(|o| o.role != Role::Mimic));
        let targets = targets + usize::from(disguised > 0);
        // A helper's mission is met by the hand-over: no target counts, and
        // its tool and item are temporary items its points work.
        let helper = m.helper.as_ref().is_none_or(|h| {
            m.progress == 0
                && targets == 0
                && !m.veins.is_empty()
                && m.veins.len() <= 32
                && crate::temporary_items::item(h.tool)
                    .is_some_and(|i| i.use_ == crate::temporary_items::Use::Tool)
                && crate::temporary_items::item(h.item).is_some()
        });
        // An escort's mission is met by its arrival: no target counts, and
        // its route is whole (its arrival needs a walk).
        let escort = m.escort.as_ref().is_none_or(|e| {
            m.progress == 0
                && targets == 0
                && m.helper.is_none()
                && !e.walk.is_empty()
                && e.route(0).is_some()
        });
        // A mimic mission is met by the drawn chest: no target counts, and
        // it has no helper or escort.
        let mimics = m.mobs.iter().filter(|o| o.role == Role::Mimic).count();
        let mimic = mimics == 0
            || (m.progress == 0 && targets == 0 && m.helper.is_none() && m.escort.is_none());
        // A hatch mission is met by the drawn hatch: no target counts, and
        // it has no helper, escort or chest.
        let hatch = m.hatches.is_empty()
            || (m.progress == 0
                && targets == 0
                && m.helper.is_none()
                && m.escort.is_none()
                && mimics == 0
                && m.hatches.len() <= 8);
        // A find mission is met by all its finds: no target counts, and it
        // has no helper, escort, chest or hatch.
        // A suspect mission's finds are all suspects, one of which is
        // drawn: progress 1.
        let suspects = m.finds.iter().filter(|f| f.kind.drawn()).count();
        // A physician's mission is met by the statuses it records: it has
        // one find, the physician, and asks at most every negative status.
        let physicians = m
            .finds
            .iter()
            .filter(|f| f.kind == FindKind::Physician)
            .count();
        // Another find mission is met at its progress of finds found (all
        // of them, or as many as the mission asks: Wake the Puppet's four
        // of six).
        let needed = if physicians > 0 {
            m.finds.len() == 1
                && (1..=crate::monster_skills::Status::ALL.len()).contains(&usize::from(m.progress))
        } else if suspects > 0 {
            usize::from(m.progress) == 1
        } else {
            (1..=m.finds.len()).contains(&usize::from(m.progress))
        };
        let find = m.finds.is_empty()
            || (needed
                && (suspects == 0 || (suspects == m.finds.len() && suspects >= 2))
                && targets == 0
                && m.finds.len() <= MAX_FINDS
                && m.helper.is_none()
                && m.escort.is_none()
                && mimics == 0
                && m.hatches.is_empty()
                && m.finds.iter().all(|f| m.mobs.iter().all(|o| o.id != f.id)));
        // A race mission is met by its supplies: its targets count none
        // toward `progress`, it has allies to race (no lead), and nothing
        // else meets it.
        let race = m.race.is_none_or(|need| {
            m.progress == 0
                && usize::from(need) <= targets
                && !m.allies.is_empty()
                && m.allies.iter().all(|a| !a.lead)
                && m.helper.is_none()
                && m.escort.is_none()
                && mimics == 0
                && m.hatches.is_empty()
                && m.finds.is_empty()
        });
        // An escort or ally is never one of the mission's monsters.
        let overlap = m
            .allies
            .iter()
            .map(|a| a.id)
            .chain(m.escort.iter().map(|e| e.id))
            .any(|id| m.mobs.iter().any(|o| o.id == id));
        if !(a.missions.0..=a.missions.1).contains(&m.id)
            || !helper
            || !escort
            || !mimic
            || !hatch
            || !find
            || !race
            || !disguise
            || (m.helper.is_none() && !m.veins.is_empty())
            || (m.mobs.is_empty() && m.finds.is_empty())
            || m.mobs.len() > 64
            || m.allies.len() > 16
            || (!m.allies.is_empty()
                && m.race.is_none()
                && m.allies.iter().filter(|a| a.lead).count() != 1)
            || overlap
            || (usize::from(m.progress) > targets + m.finds.len()
                && !m.finds.iter().any(|f| f.kind == FindKind::Physician))
            || (m.goal.is_some()
                && (targets != 0
                    || m.helper.is_some()
                    || m.escort.is_some()
                    || m.race.is_some()
                    || m.allies.iter().filter(|a| a.lead).count() != 1))
            || (m.progress == 0)
                != (m.helper.is_some()
                    || m.escort.is_some()
                    || m.goal.is_some()
                    || mimics > 0
                    || !m.hatches.is_empty()
                    || m.race.is_some())
            || !(1..=RANKS).contains(&m.rank)
            || !t.staging.iter().any(|s| s.area == m.area)
            || t.missions.iter().filter(|o| o.id == m.id).count() != 1
        {
            return Err(format!("assault mission {} shape", m.id));
        }
    }
    Ok(t)
}

/// The most monsters of a mission with `post` rows (a run keeps each
/// one's place).
pub const MAX_POSTED: usize = 4;
/// The most gates of a mission.
pub const MAX_GATES: usize = 4;

/// A mission's pets, fight rules, posts, gates and hatches: each names one
/// of its monsters (a pet row's pet a `pet` monster and a `pet` monster a
/// pet row's, once; a form one `become` rule's, and its former a target),
/// a fight rule's kind is one an Assault run times (not `relay`), a `warp`
/// monster has a place besides its row's, a `start` rule is a `warp`, a
/// hatch names one of the gates, a gate mission has its strikes.
fn check_fights(m: &Mission) -> Result<(), String> {
    use crate::fight_rules::When;
    let bad = |what: &str| Err(format!("assault mission {}: {what}", m.id));
    let mob = |id: u32| m.mobs.iter().find(|o| o.id == id);
    for p in &m.pets {
        if mob(p.master).is_none_or(|o| o.role == Role::Pet)
            || mob(p.pet).is_none_or(|o| o.role != Role::Pet)
            || m.pets.iter().filter(|q| q.pet == p.pet).count() != 1
        {
            return bad("a pet row");
        }
    }
    for o in m.mobs.iter().filter(|o| o.role == Role::Pet) {
        if !m.pets.iter().any(|p| p.pet == o.id) {
            return bad("a pet of no master");
        }
    }
    if m.fights.len() > crate::fight_rules::MAX_RULES {
        return bad("too many fight rules");
    }
    for f in &m.fights {
        let Some(o) = mob(f.mob) else {
            return bad("a fight rule of no monster");
        };
        if matches!(o.role, Role::Pet | Role::Mimic)
            || f.when == When::Relay
            || (f.when == When::Start && f.action != FightAction::Warp)
        {
            return bad("a fight rule");
        }
        match f.action {
            FightAction::Warp if m.places(f.mob).len() < 2 => return bad("a warp of one place"),
            FightAction::Become(form)
                if mob(form).is_none_or(|t| t.role != Role::Form)
                    || !o.role.counts()
                    || o.role == Role::Form
                    || m.fights
                        .iter()
                        .filter(|g| g.action == FightAction::Become(form))
                        .count()
                        != 1 =>
            {
                return bad("a become rule");
            }
            _ => {}
        }
    }
    for o in m.mobs.iter().filter(|o| o.role == Role::Form) {
        if m.former_of(o.id).is_none() {
            return bad("a form of no monster");
        }
    }
    let mut posted: Vec<u32> = m.posts.iter().map(|p| p.mob).collect();
    posted.sort_unstable();
    posted.dedup();
    if posted.len() > MAX_POSTED
        || posted.iter().any(|id| {
            !m.fights
                .iter()
                .any(|f| f.mob == *id && f.action == FightAction::Warp)
        })
    {
        return bad("a post");
    }
    if m.gates.len() > MAX_GATES
        || m.gates.is_empty() != m.strikes.is_empty()
        || m.hatches
            .iter()
            .any(|h| !m.gates.iter().any(|g| g.id == h.gate))
    {
        return bad("a gate or hatch");
    }
    Ok(())
}

/// The parsed table.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("content/lsb/assault.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// The area whose commander is `actor`.
pub fn commander(actor: u32) -> Option<&'static Area> {
    tables().areas.iter().find(|a| a.commander == actor)
}

/// The area mission `id` belongs to.
pub fn area_of(id: u8) -> Option<&'static Area> {
    tables()
        .areas
        .iter()
        .find(|a| (a.missions.0..=a.missions.1).contains(&id))
}

/// Carried mission `id`.
pub fn mission(id: u8) -> Option<&'static Mission> {
    tables().missions.iter().find(|m| m.id == id)
}

/// The carried mission of instance area `zone`.
pub fn in_zone(zone: u16) -> impl Iterator<Item = &'static Mission> {
    tables().missions.iter().filter(move |m| m.zone == zone)
}

/// Whether `zone` is an Assault instance area the engine carries.
pub fn is_instance(zone: u16) -> bool {
    in_zone(zone).next().is_some()
}

/// The carried mission monster `id` belongs to.
pub fn of(id: u32) -> Option<&'static Mission> {
    tables()
        .missions
        .iter()
        .find(|m| m.mobs.iter().any(|o| o.id == id))
}

/// Shop row `slot` of area `area`.
pub fn ware(area: u8, slot: u8) -> Option<Ware> {
    tables()
        .shop
        .iter()
        .copied()
        .find(|w| w.area == area && w.slot == slot)
}

/// The staging point of area `area`.
pub fn staging(area: u8) -> Option<&'static Staging> {
    tables().staging.iter().find(|s| s.area == area)
}

/// The undrawn and drawn actors the engine adds to `zone`: the Runic Seals,
/// the armband givers and the Runes of Release (id, name, place).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, &'static str, Vec3)> {
    let t = tables();
    let seals = t
        .staging
        .iter()
        .filter(move |s| s.zone == zone)
        .flat_map(|s| {
            [
                (s.seal, "Runic Seal", s.seal_at),
                (s.giver, s.giver_name, s.giver_at.position),
            ]
        });
    // Missions of one area may share one Rune of Release row: it stands once.
    let runes = in_zone(zone)
        .enumerate()
        .filter(move |(i, m)| in_zone(zone).take(*i).all(|o| o.rune != m.rune))
        .map(|(_, m)| (m.rune, "Rune of Release", m.rune_at));
    seals.chain(runes)
}

/// Whether `id` is one of `zone`'s markers.
pub fn marker(zone: u16, id: u32) -> bool {
    markers(zone).any(|(m, _, _)| m == id)
}

/// Whether `id` is a carried mission's helper, point, chest (a mimic, an
/// object until it wakes, as a Limbus mimic's disguise), gate or hatch in
/// `zone`.
pub fn helper_marker(zone: u16, id: u32) -> bool {
    in_zone(zone).any(|m| {
        m.helper.as_ref().is_some_and(|h| h.id == id)
            || m.veins.iter().any(|v| v.id == id)
            || m.mobs.iter().any(|o| o.id == id && o.role == Role::Mimic)
            || m.gates.iter().any(|g| g.id == id)
            || m.hatches.iter().any(|h| h.id == id)
            || m.finds.iter().any(|f| f.id == id)
    })
}

/// Whether `id` is a carried mission's escort or NPC ally in `zone`.
pub fn companion(zone: u16, id: u32) -> bool {
    in_zone(zone).any(|m| {
        m.escort.as_ref().is_some_and(|e| e.id == id) || m.allies.iter().any(|a| a.id == id)
    })
}

/// Whether `id` is an armband giver of `zone`.
pub fn giver(zone: u16, id: u32) -> bool {
    tables()
        .staging
        .iter()
        .any(|s| s.zone == zone && s.giver == id)
}

/// The `warp_network::Network::Assault` index of mission `id`'s way in
/// (`2 n`) or out (`2 n + 1`), `n` its row among the carried missions.
pub fn way(id: u8, out: bool) -> Option<u8> {
    let n = tables().missions.iter().position(|m| m.id == id)?;
    u8::try_from(2 * n + usize::from(out)).ok()
}

/// The Network::Assault arrivals, in index order.
pub fn arrivals() -> impl Iterator<Item = Point> {
    tables().missions.iter().flat_map(|m| [m.start, m.exit])
}

/// The warp links (from, to) the catalog's reach check takes.
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    tables().missions.iter().flat_map(|m| {
        let staging = staging(m.area).map_or(m.exit.zone, |s| s.zone);
        [(staging, m.zone), (m.zone, m.exit.zone)]
    })
}

/// Where monster `o` of mission `m` joins as the run opens (server frame):
/// a form at its former's row (ENGINE-AUTHORED: LandSandBoat's form rows
/// are parking places, 0,0,0), a pet at its master's (it then joins
/// beside its master, `crate::monster_pets`; its LandSandBoat row is a
/// parking place too), any other at its row.
pub fn joins_at(m: &Mission, o: &Mob) -> [f32; 3] {
    let id = match o.role {
        Role::Form => m.former_of(o.id).unwrap_or(o.id),
        Role::Pet => m
            .pets
            .iter()
            .find(|p| p.pet == o.id)
            .map_or(o.id, |p| p.master),
        _ => o.id,
    };
    m.mobs.iter().find(|x| x.id == id).map_or(o.at, |x| x.at)
}

/// The carried missions' monsters as quest monsters (`crate::quest_spawns`):
/// a pet is a `pet` quest monster (`crate::monster_pets`), any other the
/// mission's.
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    tables().missions.iter().flat_map(|m| {
        m.mobs.iter().map(move |o| {
            let at = joins_at(m, o);
            crate::quest_spawns::Spawn {
                zone: m.zone,
                id: o.id,
                name: o.name.to_owned(),
                at: Vec3::new(at[0], -at[1], at[2]),
                levels: o.levels,
                model: o.model,
                caller: match o.role {
                    Role::Pet => crate::quest_spawns::Caller::Pet,
                    _ => crate::quest_spawns::Caller::Assault(m.id),
                },
                troop: o.role != Role::Boss,
            }
        })
    })
}

/// The carried missions' pets (`pet` rows), for `crate::monster_pets`.
pub fn pets() -> impl Iterator<Item = &'static PetRow> {
    tables().missions.iter().flat_map(|m| &m.pets)
}

/// The Wildcat Badges from Private First Class to Captain (LandSandBoat
/// key items; `xi.besieged.badges` after the PSC Wildcat Badge, which is
/// Immortal Sentries' and carried in `crate::key_items`). A promotion gives
/// the next and takes the one before; they are key items of the quest log.
pub const BADGES: [u16; 10] = [783, 784, 794, 795, 825, 826, 827, 894, 900, 909];
/// The highest mercenary rank (Captain).
pub const RANKS: u8 = 11;
/// The promotion count a promotion test asks (`AssaultPromotion >= 25`).
pub const PROMOTION: u16 = 25;
/// The Private First Class promotion (LandSandBoat's
/// `quests/ahtUrhgan/Promotion_Private_First_Class.lua`): Naja Salaheem
/// takes an Imp Wing from a Private Second Class whose promotion count is
/// 25 or more, and gives the PFC Wildcat Badge.
pub const IMP_WING: u16 = 2163;

/// The rank Wildcat Badge `badge` gives (`None`: not one of [`BADGES`]).
pub fn badge_rank(badge: u16) -> Option<u8> {
    BADGES.iter().position(|b| *b == badge).map(|i| i as u8 + 2)
}

/// The badge a promotion to `badge` takes (LandSandBoat's promotion
/// quests delete the one before): `None` for the PFC badge, whose
/// predecessor is Immortal Sentries' PSC badge (kept, ENGINE-AUTHORED).
pub fn badge_before(badge: u16) -> Option<u16> {
    let i = BADGES.iter().position(|b| *b == badge)?;
    i.checked_sub(1).map(|i| BADGES[i])
}

/// Whether the promotion test to `badge` may begin for a character of
/// mercenary rank `rank` whose promotion count is `count`: the rank just
/// below the badge's, and the count [`PROMOTION`] or more (each
/// `Promotion_*.lua`'s `AssaultPromotion >= 25` and earlier promotion).
pub fn promotion_open(rank: u8, count: u16, badge: u16) -> bool {
    badge != CAPTAIN_BADGE && badge_rank(badge).is_some_and(|r| rank + 1 == r) && count >= PROMOTION
}

/// The Captain Wildcat Badge, the last of [`BADGES`].
pub const CAPTAIN_BADGE: u16 = 909;

/// Whether the Captain promotion (Promotion: Captain, BG-Wiki) may begin:
/// a First Lieutenant who has completed every Assault mission and the
/// Treasures of Aht Urhgan missions through mission 48 (`toau_done`); it
/// asks no promotion count.
pub fn captain_open(rank: u8, record: Record, toau_done: bool) -> bool {
    let missions = &tables().missions;
    rank + 1 == RANKS
        && toau_done
        && missions.len() == 50
        && missions.iter().all(|m| record.completed(m.id))
}

/// The ranks' names, by rank (0: none).
pub const RANK_NAMES: [&str; 12] = [
    "",
    "Private Second Class",
    "Private First Class",
    "Superior Private",
    "Lance Corporal",
    "Corporal",
    "Sergeant",
    "Sergeant Major",
    "Chief Sergeant",
    "Second Lieutenant",
    "First Lieutenant",
    "Captain",
];

/// The mercenary rank (`xi.besieged.getMercenaryRank`): the highest Wildcat
/// Badge held, 1 for the PSC Wildcat Badge, else 0.
pub fn rank(keys: &crate::key_items::KeyItems, log: &crate::quest_log::Ledger) -> u8 {
    BADGES.iter().rposition(|b| log.has_key(*b)).map_or(
        u8::from(keys.has(crate::key_items::KeyItem::PscWildcatBadge)),
        |i| i as u8 + 2,
    )
}

/// A completed mission's points for one character (`awardCompletionPoints`
/// for a party of one): base, +10 % as leader, +50 % the first time.
pub fn completion_points(base: u32, leader: bool, first: bool) -> u32 {
    let mut p = f64::from(base);
    if leader {
        p *= 1.1;
    }
    if first {
        p *= 1.5;
    }
    p.floor() as u32
}

/// The size of [`Record::encode`].
pub const RECORD_SIZE: usize = 48;
const MAGIC: &[u8; 4] = b"ASL1";

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"assault-v1:mission-0-52:flags-entered,complete,failed,leader:points-5:completed-52:promotion:keys-in-quest-log",
    )
}

const ENTERED: u8 = 1;
const COMPLETE: u8 = 2;
const FAILED: u8 = 4;
const LEADER: u8 = 8;

/// A character's Assault progress (kept beside the save,
/// `world_host::assault`). The tag, orders, armband and maps are key items
/// of the quest log (`crate::quest_log`, kept in `.quests`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// The mission taken (LandSandBoat's `getCurrentAssault`; 0 none).
    mission: u8,
    flags: u8,
    /// LandSandBoat's `AssaultPromotion` count.
    promotion: u16,
    /// Assault points per area.
    points: [u32; AREAS],
    /// Completed missions (bit `n - 1`: mission `n`).
    completed: u64,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    pub fn mission(self) -> u8 {
        self.mission
    }
    pub fn entered(self) -> bool {
        self.flags & ENTERED != 0
    }
    pub fn complete(self) -> bool {
        self.flags & COMPLETE != 0
    }
    pub fn failed(self) -> bool {
        self.flags & FAILED != 0
    }
    pub fn leader(self) -> bool {
        self.flags & LEADER != 0
    }
    pub fn points(self, area: u8) -> u32 {
        self.points.get(usize::from(area)).copied().unwrap_or(0)
    }
    pub fn promotion(self) -> u16 {
        self.promotion
    }
    pub fn completed(self, id: u8) -> bool {
        (1..=MISSIONS).contains(&id) && self.completed >> (id - 1) & 1 == 1
    }
    /// Take mission `id` (`addAssault`).
    pub fn take(&mut self, id: u8) {
        self.mission = id;
        self.flags = 0;
    }
    /// A promotion: the count starts again.
    pub fn promote(&mut self) {
        self.promotion = 0;
    }
    /// The mission given up or settled (`delAssault`).
    pub fn clear(&mut self) {
        self.mission = 0;
        self.flags = 0;
    }
    /// Entered, the armband spent (its holder leads).
    pub fn enter(&mut self) {
        self.flags |= ENTERED | LEADER;
    }
    /// The objective met and the rune used: the points paid.
    pub fn finish(&mut self, area: u8, points: u32) {
        let first = !self.completed(self.mission);
        self.flags = (self.flags | COMPLETE) & !(ENTERED | LEADER);
        self.promotion = self.promotion.saturating_add(if first { 5 } else { 1 });
        self.credit(area, points);
    }
    /// The mission failed (time or fall): 100 points.
    pub fn fail(&mut self, area: u8) {
        self.flags = (self.flags | FAILED) & !(ENTERED | LEADER);
        self.credit(area, FAILURE_POINTS);
    }
    /// Settled at Rytaal: a completed mission is marked done.
    pub fn settle(&mut self) -> bool {
        let done = self.complete();
        if done && (1..=MISSIONS).contains(&self.mission) {
            self.completed |= 1 << (self.mission - 1);
        }
        self.clear();
        done
    }
    pub fn credit(&mut self, area: u8, points: u32) {
        if let Some(p) = self.points.get_mut(usize::from(area)) {
            *p = p.saturating_add(points);
        }
    }
    /// Spend `price` of area `area`'s points; `false` without enough.
    pub fn spend(&mut self, area: u8, price: u32) -> bool {
        match self.points.get_mut(usize::from(area)) {
            Some(p) if *p >= price => {
                *p -= price;
                true
            }
            _ => false,
        }
    }
    pub fn validate(self) -> Result<(), String> {
        let bad = self.mission > MISSIONS
            || self.flags & !(ENTERED | COMPLETE | FAILED | LEADER) != 0
            || (self.mission == 0 && self.flags != 0)
            || (self.complete() && self.failed())
            || self.completed >> MISSIONS != 0;
        if bad {
            return Err("Invalid Assault record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.mission;
        b[13] = self.flags;
        b[14..16].copy_from_slice(&self.promotion.to_le_bytes());
        for (i, p) in self.points.iter().enumerate() {
            b[16 + 4 * i..20 + 4 * i].copy_from_slice(&p.to_le_bytes());
        }
        b[36..44].copy_from_slice(&self.completed.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b.try_into().map_err(|_| "Invalid Assault record extent")?;
        if &b[..4] != MAGIC
            || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity()
            || b[44..] != [0; 4]
        {
            return Err("Invalid Assault record rules/header".into());
        }
        let mut points = [0; AREAS];
        for (i, p) in points.iter_mut().enumerate() {
            *p = u32::from_le_bytes(b[16 + 4 * i..20 + 4 * i].try_into().unwrap());
        }
        let out = Self {
            mission: b[12],
            flags: b[13],
            promotion: u16::from_le_bytes([b[14], b[15]]),
            points,
            completed: u64::from_le_bytes(b[36..44].try_into().unwrap()),
        };
        out.validate()?;
        Ok(out)
    }
}

/// A logged Assault event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Mission `id` entered.
    Entered(u8),
    /// The time left, in seconds, at a warning.
    Remaining(u32),
    /// The objective of mission `id` met.
    Unlocked(u8),
    /// Points gained.
    Points(u32),
    /// The character fell (three minutes to rise).
    Fallen,
    Failed,
    /// Rytaal's settlement: completed or not.
    Settled(bool),
    TagIssued,
    ArmbandIssued,
    /// Area `index`'s orders.
    Orders(u8),
    /// A mission the engine does not carry was asked for.
    NotCarried,
    /// A mission above the character's rank was asked for.
    Rank,
    /// Naja Salaheem's promotion test: asked for (an Imp Wing), or passed
    /// (the new rank).
    PromotionTest,
    Promoted(u8),
    /// A shop purchase refused: points, room, or the item not carried.
    ShopPoints,
    ShopRoom,
    ShopNotCarried,
    /// Mission `id`'s escort escaped, or fell.
    Escaped(u8),
    EscortFell(u8),
    /// An ally (owned id) fell.
    AllyFell(u32),
    /// A mimic mission's chest opened: the drawn one (`true`) or one that
    /// woke.
    Chest(bool),
    /// A monster (owned id) warped away from its fight.
    Warped(u32),
    /// A monster left the area (its fight rule's `leave`).
    Left(u32),
    /// A monster became its form (owned ids).
    Became(u32, u32),
    /// A gate (owned id) struck by a monster's move, or broken.
    GateStruck(u32),
    GateBroken(u32),
    /// A hatch examined: what it held.
    Hatch(Hatched),
    /// A find (owned id) found: a captive rescued or a switch set.
    Found(u32),
    /// A suspect (owned id) accused: the culprit caught (`None`), or not
    /// it, the culprit some yalms away (`Some`).
    Accused(u32, Option<u16>),
    /// A physician (owned id) recorded new ailments: the distinct ones
    /// recorded, of those the mission needs.
    Recorded(u32, u8, u8),
    /// A physician (owned id) found nothing new to record.
    NothingToRecord(u32),
    /// A race mission's supply: the character's (`true`) or its allies',
    /// and the two counts after it (the character's, the allies').
    Supply(bool, u8, u8),
}

/// The kind of mission find `id`.
fn find_kind(id: u32) -> Option<FindKind> {
    tables()
        .missions
        .iter()
        .flat_map(|m| &m.finds)
        .find(|f| f.id == id)
        .map(|f| f.kind)
}

/// The name of mission monster, gate, hatch or find `id`.
fn name_of(id: u32) -> &'static str {
    tables()
        .missions
        .iter()
        .find_map(|m| {
            m.mobs
                .iter()
                .find(|o| o.id == id)
                .map(|o| o.name)
                .or_else(|| m.gates.iter().find(|g| g.id == id).map(|g| g.name))
                .or_else(|| m.hatches.iter().find(|h| h.id == id).map(|h| h.name))
                .or_else(|| m.finds.iter().find(|f| f.id == id).map(|f| f.name))
        })
        .unwrap_or("")
}

impl Event {
    /// The battle log line.
    pub fn line(self) -> String {
        match self {
            Self::Entered(id) => {
                let m = mission(id);
                format!(
                    "Assault: {}. {}",
                    m.map_or("", |m| m.name),
                    text::TIME_TO_COMPLETE.replace("{n}", &m.map_or(0, |m| m.minutes).to_string())
                )
            }
            Self::Remaining(s) if s >= 60 => {
                text::MINUTES_LEFT.replace("{n}", &(s / 60).to_string())
            }
            Self::Remaining(s) => text::SECONDS_LEFT.replace("{n}", &s.to_string()),
            Self::Unlocked(id) => match mission(id).and_then(Mission::square) {
                Some(g) => text::RUNE_UNLOCKED.replace("{g}", &g),
                None => text::RUNE_UNLOCKED_HERE.into(),
            },
            Self::Points(n) => text::POINTS.replace("{n}", &n.to_string()),
            Self::Fallen => text::FALLEN.into(),
            Self::Failed => text::MISSION_FAILED.into(),
            Self::Settled(true) => text::COMPLETE.into(),
            Self::Settled(false) => text::FAILED.into(),
            Self::TagIssued => text::OBTAINED_TAG.into(),
            Self::ArmbandIssued => text::OBTAINED_ARMBAND.into(),
            Self::Orders(a) => text::OBTAINED_ORDERS.replace(
                "{o}",
                &format!(
                    "{} Assault Orders",
                    ["Leujaoam", "Mamool Ja", "Lebros", "Periqia", "Ilrusi"]
                        .get(usize::from(a))
                        .copied()
                        .unwrap_or("")
                ),
            ),
            Self::NotCarried => text::NOT_CARRIED.into(),
            Self::Rank => text::RANK.into(),
            Self::PromotionTest => text::PROMOTION_TEST.into(),
            Self::Promoted(rank) => text::PROMOTED.replace(
                "{r}",
                RANK_NAMES.get(usize::from(rank)).copied().unwrap_or(""),
            ),
            Self::ShopPoints => text::SHOP_POINTS.into(),
            Self::ShopRoom => text::SHOP_ROOM.into(),
            Self::ShopNotCarried => text::SHOP_NOT_CARRIED.into(),
            Self::Escaped(id) => text::ESCAPED.replace(
                "{n}",
                mission(id)
                    .and_then(|m| m.escort.as_ref())
                    .map_or("", |e| e.name),
            ),
            Self::Warped(id) => text::WARPED.replace("{n}", name_of(id)),
            Self::Left(id) => text::LEFT.replace("{n}", name_of(id)),
            Self::Became(from, to) => text::BECAME
                .replace("{n}", name_of(from))
                .replace("{f}", name_of(to)),
            Self::GateStruck(id) => text::GATE_STRUCK.replace("{n}", name_of(id)),
            Self::GateBroken(id) => text::GATE_BROKEN.replace("{n}", name_of(id)),
            Self::Hatch(Hatched::Shut) => text::HATCH_SHUT.into(),
            Self::Hatch(Hatched::Empty) => text::HATCH_EMPTY.into(),
            Self::Hatch(Hatched::Found) => text::HATCH_FOUND.into(),
            Self::Accused(id, None) if find_kind(id) == Some(FindKind::Clue) => {
                text::CLUE_FOUND.into()
            }
            Self::Accused(id, Some(d)) if find_kind(id) == Some(FindKind::Clue) => {
                text::CLUE_FAR.replace("{d}", &d.to_string())
            }
            Self::Accused(_, None) => text::SPY_CAUGHT.into(),
            Self::Accused(_, Some(d)) => text::SPY_WRONG.replace("{d}", &d.to_string()),
            Self::Found(id) => match find_kind(id) {
                Some(FindKind::Switch) => text::SWITCH_SET.replace("{n}", name_of(id)),
                Some(FindKind::Mine) => text::MINE_DEFUSED.into(),
                Some(FindKind::Puppet) => text::PUPPET_WOKEN.replace("{n}", name_of(id)),
                Some(FindKind::Lever) => text::LEVER_SET.replace("{n}", name_of(id)),
                Some(FindKind::Wreck) => text::WRECK_DOWN.replace("{n}", name_of(id)),
                Some(FindKind::Diver) => text::DIVER_LED.replace("{n}", name_of(id)),
                Some(FindKind::Sheep) => text::SHEEP_LED.replace("{n}", name_of(id)),
                Some(FindKind::Crate) => text::CRATE_TAKEN.replace("{n}", name_of(id)),
                Some(FindKind::Coffer) => text::COFFER_TAKEN.replace("{n}", name_of(id)),
                Some(FindKind::Soldier) => text::SOLDIER_FED.replace("{n}", name_of(id)),
                Some(FindKind::Apkallu) => text::APKALLU_LED.replace("{n}", name_of(id)),
                Some(FindKind::Herd) => text::HERD_LED.replace("{n}", name_of(id)),
                _ => text::CAPTIVE_FOUND.replace("{n}", name_of(id)),
            },
            Self::Recorded(id, k, m) => text::PHYSICIAN_RECORDED
                .replace("{n}", name_of(id))
                .replace("{k}", &k.to_string())
                .replace("{m}", &m.to_string()),
            Self::NothingToRecord(id) => text::PHYSICIAN_NOTHING.replace("{n}", name_of(id)),
            Self::Supply(ours, mine, theirs) => (if ours {
                text::SUPPLY_OURS
            } else {
                text::SUPPLY_THEIRS
            })
            .replace("{a}", &mine.to_string())
            .replace("{b}", &theirs.to_string()),
            Self::Chest(true) => text::CHEST_FOUND.into(),
            Self::Chest(false) => text::CHEST_WOKE.into(),
            Self::EscortFell(id) => text::FELL.replace(
                "{n}",
                mission(id)
                    .and_then(|m| m.escort.as_ref())
                    .map_or("", |e| e.name),
            ),
            Self::AllyFell(ally) => text::FELL.replace(
                "{n}",
                tables()
                    .missions
                    .iter()
                    .flat_map(|m| &m.allies)
                    .find(|a| a.id == ally)
                    .map_or("", |a| a.name),
            ),
        }
    }
}

/// A mission under way (session state, never saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The mission's number.
    pub mission: u8,
    /// Defeated monsters (bit `n`: the mission's `n`th).
    defeated: u64,
    /// Ticks spent.
    spent: u32,
    /// Ticks spent fallen.
    fallen: u32,
    /// The last warning given (seconds left), 0 before any.
    warned: u32,
    pub done: bool,
    pub failed: bool,
    /// A helper's mission: the point (index into `veins`) that holds the
    /// item, and whether it was found.
    pub vein: u8,
    pub found: bool,
    /// A mimic mission: the chests examined (bit `n`: the mission's `n`th
    /// monster); `vein` is then the drawn chest's place among its chests.
    opened: u64,
    /// The woken chests not yet set on the character (bits as `opened`).
    rousing: u64,
    /// The run's seed (its draws).
    seed: u64,
    /// The fight rules' timing (rule `k`: the mission's `k`th `fight`
    /// row).
    timers: crate::fight_rules::Timers,
    /// Forms that stood (bit `n`: the mission's `n`th monster).
    stood: u64,
    /// Monsters gone without a defeat: their form stood (bits as `stood`).
    gone: u64,
    /// Warping monsters (bits as `stood`): they left their fight and stand
    /// at their new place once the area's monsters join again.
    away: u64,
    /// Each posted monster's place (index into [`Mission::places`]), in the
    /// order of the mission's `post` rows' monsters.
    places: [u8; MAX_POSTED],
    /// Each posted monster's HP percent as it last warped out of a fight
    /// (0: none to keep): its next fight starts there.
    kept: [u8; MAX_POSTED],
    /// The gates broken (bit `n`: the mission's `n`th) and each one's hits.
    broken: u8,
    hits: [u8; MAX_GATES],
    /// The hatches examined (bit `n`: the mission's `n`th).
    hatched: u8,
    /// The finds found (bit `n`: the mission's `n`th).
    finds: u32,
    /// A race mission's supplies: the character's and its allies'.
    pub supplies: (u8, u8),
    /// The monsters' last joining failed (a spot that bears no body): not
    /// tried again until a monster warps.
    pub stranded: bool,
    /// A physician's mission: the statuses recorded (bit `n`: the `n`th of
    /// [`crate::monster_skills::Status::ALL`]).
    ailments: u32,
}

/// What a fight rule did this tick (`Run::fight`), for the authority to
/// carry out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The monster warps: it leaves its fight now and stands at its new
    /// place once the area's monsters join again.
    Warp(u32),
    /// The monster leaves (its defeat counted); `true` when that met the
    /// objective.
    Leave(u32, bool),
    /// The first monster left and its form, the second, stands.
    Become(u32, u32),
}

/// What examining a hatch found (`Run::open_hatch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hatched {
    /// Its gate still stands.
    Shut,
    /// Nothing (another holds it, or it was found already).
    Empty,
    /// The drawn one: the objective met.
    Found,
}

impl Run {
    pub fn open(mission: u8) -> Self {
        Self {
            mission,
            defeated: 0,
            spent: 0,
            fallen: 0,
            warned: 0,
            done: false,
            failed: false,
            vein: 0,
            found: false,
            opened: 0,
            rousing: 0,
            seed: 0,
            timers: crate::fight_rules::Timers::default(),
            stood: 0,
            gone: 0,
            away: 0,
            places: [0; MAX_POSTED],
            kept: [0; MAX_POSTED],
            broken: 0,
            hits: [0; MAX_GATES],
            hatched: 0,
            finds: 0,
            supplies: (0, 0),
            stranded: false,
            ailments: 0,
        }
        .seeded(0)
    }
    /// The run's fight rules timed from `seed`, and its `start` warps'
    /// places drawn.
    fn seeded(mut self, seed: u64) -> Self {
        self.seed = seed;
        let Some(m) = self.definition() else {
            return self;
        };
        self.timers = crate::fight_rules::Timers::open(m.fights.iter().map(|f| f.when), seed);
        for (k, f) in m.fights.iter().enumerate() {
            if f.when != crate::fight_rules::When::Start {
                continue;
            }
            if let Some(slot) = self.posted(f.mob) {
                let n = m.places(f.mob).len() as u64;
                self.places[slot] = (mix(seed ^ (k as u64 + 1).rotate_left(17)) % n) as u8;
            }
            self.timers.fire(k, f.when, 0);
        }
        self
    }
    /// A run whose item lies in the point (or, for a mimic mission, the
    /// chest) `seed` picks among the mission's (ENGINE-AUTHORED for the
    /// points: the sources say not which; LandSandBoat draws the chest).
    pub fn open_seeded(mission: u8, seed: u64) -> Self {
        let mut run = Self::open(mission).seeded(seed);
        let veins = run.definition().map_or(0, |m| {
            if !m.veins.is_empty() {
                m.veins.len()
            } else if !m.hatches.is_empty() {
                m.hatches.len()
            } else if m.finds.iter().any(|f| f.kind.drawn()) {
                m.finds.len()
            } else if m.mobs.iter().any(|o| o.role == Role::Disguised) {
                m.mobs.iter().filter(|o| o.role == Role::Disguised).count()
            } else {
                m.mobs.iter().filter(|o| o.role == Role::Mimic).count()
            }
        });
        if veins > 0 {
            run.vein = (mix(seed) % veins as u64) as u8;
        }
        run
    }
    pub fn definition(self) -> Option<&'static Mission> {
        mission(self.mission)
    }
    fn index(self, id: u32) -> Option<usize> {
        self.definition()?.mobs.iter().position(|m| m.id == id)
    }
    /// Whether monster `id` stands: one of this mission's, not defeated,
    /// while the mission is neither failed nor ended.
    pub fn calls(self, id: u32) -> bool {
        !self.failed
            && self
                .index(id)
                .is_some_and(|i| self.defeated & (1u64 << i) == 0)
            && self
                .definition()
                .and_then(|m| {
                    m.mobs
                        .iter()
                        .position(|o| o.id == id)
                        .map(|i| (i, &m.mobs[i]))
                })
                .is_none_or(|(i, o)| {
                    let bit = 1u64 << i;
                    (self.gone | self.away) & bit == 0
                        && match o.role {
                            Role::Ambush => self.found,
                            Role::Mimic => self.opened & bit != 0,
                            Role::Form => self.stood & bit != 0,
                            // A pet is its master's (`crate::monster_pets`).
                            Role::Pet => false,
                            _ => true,
                        }
                })
    }
    /// Whether monster `id` joins the area unseen: a form not yet stood,
    /// nor gone, while the mission is neither failed nor ended.
    pub fn reserve(self, id: u32) -> bool {
        let Some(m) = self.definition() else {
            return false;
        };
        !self.failed
            && m.mobs.iter().enumerate().any(|(i, o)| {
                o.id == id
                    && o.role == Role::Form
                    && (self.stood | self.gone | self.defeated) & (1u64 << i) == 0
            })
    }
    /// The slot of posted monster `id` among the mission's (`places`).
    fn posted(self, id: u32) -> Option<usize> {
        let m = self.definition()?;
        let mut seen: Vec<u32> = Vec::new();
        for p in &m.posts {
            if !seen.contains(&p.mob) {
                seen.push(p.mob);
            }
        }
        seen.iter().position(|m| *m == id)
    }
    /// Where monster `id` joins (server frame): a posted monster at its
    /// current place, a form at its former's, any other at its row's.
    pub fn place(self, id: u32) -> Option<[f32; 3]> {
        let m = self.definition()?;
        let id = m.former_of(id).unwrap_or(id);
        let places = m.places(id);
        let at = match self.posted(id) {
            Some(slot) => places.get(usize::from(self.places[slot])),
            None => places.first(),
        };
        at.copied()
    }
    /// Whether monster `id` is away: it warped and waits to stand at its
    /// new place.
    pub fn away(self, id: u32) -> bool {
        self.index(id).is_some_and(|i| self.away & (1u64 << i) != 0)
    }
    /// The HP percent warped monster `id` keeps into its next fight, taken
    /// once (ENGINE-AUTHORED: a warp heals nothing).
    pub fn take_kept(&mut self, id: u32) -> Option<u8> {
        let slot = self.posted(id)?;
        let hp = std::mem::take(&mut self.kept[slot]);
        (hp > 0).then_some(hp)
    }
    /// Whether any monster is away.
    pub fn warping(self) -> bool {
        self.away != 0
    }
    /// The area's monsters joined again: the warped ones stand at their new
    /// places.
    pub fn rejoin(&mut self) {
        self.away = 0;
        self.stranded = false;
    }
    /// One tick of the fight rules (the run's clock: its ticks spent):
    /// `hp` gives a monster's HP percent while it stands fighting the
    /// character (`None` otherwise). Returns what the rules did.
    pub fn fight(&mut self, hp: impl Fn(u32) -> Option<u8>) -> Vec<Act> {
        let mut out = Vec::new();
        let Some(m) = self.definition() else {
            return out;
        };
        if self.failed {
            return out;
        }
        let clock = self.spent;
        for (k, f) in m.fights.iter().enumerate() {
            if !self.calls(f.mob) {
                continue;
            }
            let pct = hp(f.mob);
            if !self.timers.due(k, f.when, clock, pct) {
                continue;
            }
            let Some(i) = self.index(f.mob) else {
                continue;
            };
            match f.action {
                FightAction::Warp => {
                    let Some(slot) = self.posted(f.mob) else {
                        continue;
                    };
                    let n = m.places(f.mob).len() as u64;
                    let step = 1 + mix(self.seed ^ u64::from(clock) << 8 ^ k as u64) % (n - 1);
                    self.places[slot] = ((u64::from(self.places[slot]) + step) % n) as u8;
                    self.kept[slot] = pct.unwrap_or(0);
                    self.away |= 1u64 << i;
                    out.push(Act::Warp(f.mob));
                }
                FightAction::Leave => {
                    let met = self.defeat(f.mob) == Some(true);
                    out.push(Act::Leave(f.mob, met));
                }
                FightAction::Become(form) => {
                    let Some(j) = self.index(form) else {
                        continue;
                    };
                    self.gone |= 1u64 << i;
                    self.stood |= 1u64 << j;
                    out.push(Act::Become(f.mob, form));
                }
            }
            self.timers.fire(k, f.when, clock);
        }
        out
    }
    /// Whether gate `id` of the mission stands (not broken).
    pub fn gate_stands(self, id: u32) -> bool {
        self.definition().is_some_and(|m| {
            m.gates
                .iter()
                .position(|g| g.id == id)
                .is_some_and(|i| self.broken & (1 << i) == 0)
        })
    }
    /// Mission monster `user` used move `skill` (a LandSandBoat mob skill
    /// id): when it is a `strike` move and a gate stands where `near` says
    /// the user reaches it, the move strikes that gate one time in two
    /// (`draw`, LandSandBoat's `math.random(0, 100) > 50`). Returns the
    /// gate struck and whether it gave way.
    pub fn strike(
        &mut self,
        user: u32,
        skill: u16,
        near: impl Fn([f32; 3]) -> bool,
        draw: u64,
    ) -> Option<(u32, bool)> {
        let m = self.definition()?;
        if self.failed || !self.calls(user) {
            return None;
        }
        let hits = m.strikes.iter().find(|s| s.0 == skill)?.1;
        let i = m
            .gates
            .iter()
            .enumerate()
            .position(|(i, g)| self.broken & (1 << i) == 0 && near(g.at))?;
        if draw % 101 <= 50 {
            return None;
        }
        self.hits[i] = self.hits[i].saturating_add(hits);
        let broken = self.hits[i] >= m.gates[i].hits;
        if broken {
            self.broken |= 1 << i;
        }
        Some((m.gates[i].id, broken))
    }
    /// Hatch `id` examined: shut while its gate stands; the drawn one
    /// meets the objective (once); any other holds nothing. `None` when it
    /// is no hatch of the mission or the mission failed.
    pub fn open_hatch(&mut self, id: u32) -> Option<Hatched> {
        let m = self.definition()?;
        let i = m.hatches.iter().position(|h| h.id == id)?;
        if self.failed {
            return None;
        }
        if self.gate_stands(m.hatches[i].gate) {
            return Some(Hatched::Shut);
        }
        self.hatched |= 1 << i;
        if i == usize::from(self.vein) && !self.done {
            self.done = true;
            return Some(Hatched::Found);
        }
        Some(Hatched::Empty)
    }
    /// A race mission's target `id` felled, by the character (`ours`) or
    /// its allies: its supply counted (`None` when it is no target of a
    /// race mission, or the mission ended), and the race decided: the
    /// first to the mission's count wins; once every target is felled the
    /// side holding more (a tie is the allies'). Returns the supply event
    /// and whether the objective is now met; the race lost fails the
    /// mission.
    pub fn supply(&mut self, id: u32, ours: bool) -> Option<(Event, bool)> {
        let m = self.definition()?;
        let need = m.race?;
        if self.done || self.failed || !m.mobs.iter().any(|o| o.id == id && o.role.counts()) {
            return None;
        }
        self.defeat(id)?;
        if ours {
            self.supplies.0 += 1;
        } else {
            self.supplies.1 += 1;
        }
        let (a, b) = self.supplies;
        let targets = m.mobs.iter().filter(|o| o.role.counts()).count() as u32;
        let all = self.progress() >= targets;
        let met = a >= need || (all && a > b);
        if met {
            self.done = true;
        } else if b >= need || all {
            self.failed = true;
        }
        Some((Event::Supply(ours, a, b), met))
    }
    /// Physician `id` shown the character's negative statuses `held`
    /// (bits as [`Run::ailments`]): the distinct ones recorded after it,
    /// and whether this met the objective (`progress` of them); `None` when
    /// it is no physician of the mission, or the mission is over.
    pub fn record(&mut self, id: u32, held: u32) -> Option<(u8, bool)> {
        let m = self.definition()?;
        m.finds
            .iter()
            .find(|f| f.id == id && f.kind == FindKind::Physician)?;
        if self.failed || self.done {
            return None;
        }
        self.ailments |= held;
        let k = self.ailments.count_ones() as u8;
        let met = k >= m.progress;
        if met {
            self.done = true;
        }
        Some((k, met))
    }
    /// The distinct statuses a physician recorded.
    pub fn ailments(self) -> u32 {
        self.ailments
    }
    /// Whether find `id` of the mission was found.
    pub fn found_find(self, id: u32) -> bool {
        self.definition().is_some_and(|m| {
            m.finds
                .iter()
                .position(|f| f.id == id)
                .is_some_and(|i| self.finds & (1 << i) != 0)
        })
    }
    /// Find `id` examined: `Some(true)` when this found it and met the
    /// objective (the last of them), `Some(false)` when it found it and
    /// others remain; `None` when it is no find of the mission, was found
    /// already, or the mission failed.
    pub fn find(&mut self, id: u32) -> Option<bool> {
        let m = self.definition()?;
        let i = m.finds.iter().position(|f| f.id == id)?;
        // Once the culprit is caught, no suspect is accused.
        let caught = self.done && m.finds[i].kind.drawn();
        if self.failed || caught || self.finds & (1 << i) != 0 {
            return None;
        }
        self.finds |= 1 << i;
        let met = !self.done
            && if m.finds[i].kind.drawn() {
                i == usize::from(self.vein)
            } else {
                self.finds.count_ones() >= u32::from(m.progress)
            };
        if met {
            self.done = true;
        }
        Some(met)
    }
    /// A suspect mission's culprit (owned id): the suspect drawn for the
    /// run.
    pub fn culprit(self) -> Option<u32> {
        let m = self.definition()?;
        m.finds
            .iter()
            .filter(|f| f.kind.drawn())
            .nth(usize::from(self.vein))
            .map(|f| f.id)
    }
    /// The suspects accused that were not the culprit.
    pub fn false_accusations(self) -> u32 {
        let culprit = self.culprit();
        self.definition().map_or(0, |m| {
            m.finds
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    f.kind == FindKind::Suspect
                        && Some(f.id) != culprit
                        && self.finds & (1 << i) != 0
                })
                .count() as u32
        })
    }
    /// The event of accusing suspect `id` (after [`Run::find`]): caught,
    /// or the culprit's distance from it in yalms, rounded to 10
    /// (ENGINE-AUTHORED: the wiki's spies say close, far or a distance).
    pub fn accused(self, id: u32) -> Option<Event> {
        let m = self.definition()?;
        let culprit = self.culprit()?;
        let at = |id: u32| m.finds.iter().find(|f| f.id == id).map(|f| f.at);
        let (a, b) = (at(id)?, at(culprit)?);
        if id == culprit {
            return Some(Event::Accused(id, None));
        }
        let d = (a[0] - b[0]).hypot(a[2] - b[2]);
        Some(Event::Accused(id, Some(((d / 10.).round() * 10.) as u16)))
    }
    /// The points the mission pays before the leader's and first time's
    /// share: its base less each false accusation's.
    pub fn base_points(self) -> u32 {
        self.definition().map_or(0, |m| {
            m.points
                .saturating_sub(FALSE_ACCUSATION * self.false_accusations())
        })
    }
    /// Whether chest `id` of a mimic mission still stands closed (an
    /// object to examine).
    pub fn closed(self, id: u32) -> bool {
        self.definition().is_some_and(|m| {
            m.mobs
                .iter()
                .position(|o| o.id == id && o.role == Role::Mimic)
                .is_some_and(|i| self.opened & (1u64 << i) == 0)
        })
    }
    /// A mimic mission's chest `id` examined: `Some(true)` when it is the
    /// drawn one (the objective met; it stays a chest), `Some(false)` when
    /// it wakes (a hostile guard now); `None` when it is no closed chest or
    /// the objective is met or failed.
    pub fn open_chest(&mut self, id: u32) -> Option<bool> {
        if self.done || self.failed || !self.closed(id) {
            return None;
        }
        let m = self.definition()?;
        let i = m.mobs.iter().position(|o| o.id == id)?;
        let drawn = m
            .mobs
            .iter()
            .filter(|o| o.role == Role::Mimic)
            .position(|o| o.id == id)
            == Some(usize::from(self.vein));
        // The drawn chest stays a chest; any other wakes.
        if drawn {
            self.done = true;
        } else {
            self.opened |= 1u64 << i;
            self.rousing |= 1u64 << i;
        }
        Some(drawn)
    }
    /// The woken chests to set on the character now: those `present`
    /// says stand (each taken once).
    pub fn take_rousing(&mut self, present: impl Fn(u32) -> bool) -> Vec<u32> {
        let Some(m) = self.definition() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, o) in m.mobs.iter().enumerate() {
            if self.rousing & (1u64 << i) != 0 && present(o.id) {
                self.rousing &= !(1u64 << i);
                out.push(o.id);
            }
        }
        out
    }
    /// `id` defeated: `Some(true)` when the objective is met by it.
    pub fn defeat(&mut self, id: u32) -> Option<bool> {
        if !self.calls(id) {
            return None;
        }
        self.defeated |= 1u64 << self.index(id)?;
        let progress = self.progress();
        let met = !self.done
            && self
                .definition()
                .is_some_and(|m| m.progress > 0 && progress >= u32::from(m.progress));
        if met {
            self.done = true;
        }
        Some(met)
    }
    /// A helper's mission: its item handed over meets the objective
    /// (`true` the first time).
    pub fn deliver(&mut self) -> bool {
        if self.done || self.failed || !self.found {
            return false;
        }
        self.done = true;
        true
    }
    /// An escort's mission: its arrival meets the objective (`true` the
    /// first time).
    pub fn meet(&mut self) -> bool {
        if self.done || self.failed {
            return false;
        }
        self.done = true;
        true
    }
    /// The mission fails now (its escort or lead lost); `true` the first
    /// time.
    pub fn fail(&mut self) -> bool {
        if self.failed || self.done {
            return false;
        }
        self.failed = true;
        true
    }
    pub fn defeats(self) -> u32 {
        self.defeated.count_ones()
    }
    /// The defeats that count toward the objective (targets, and a
    /// disguise mission's drawn look-alike).
    pub fn progress(self) -> u32 {
        self.definition().map_or(0, |m| {
            m.mobs
                .iter()
                .enumerate()
                .filter(|(i, o)| {
                    (o.role.counts() || self.disguise() == Some(o.id))
                        && self.defeated & (1u64 << i) != 0
                })
                .count() as u32
        })
    }
    /// A disguise mission's drawn look-alike (owned id): the target in
    /// disguise.
    pub fn disguise(self) -> Option<u32> {
        self.definition()?
            .mobs
            .iter()
            .filter(|o| o.role == Role::Disguised)
            .nth(usize::from(self.vein))
            .map(|o| o.id)
    }
    /// The ticks left and the mission's time limit (ticks).
    pub fn remaining(self) -> Option<(u32, u32)> {
        self.definition()
            .map(|m| (m.limit().saturating_sub(self.spent), m.limit()))
    }
    /// The seconds left.
    pub fn seconds(self) -> u32 {
        self.definition()
            .map_or(0, |m| m.limit().saturating_sub(self.spent))
            .div_ceil(TICKS_PER_SECOND)
    }
    /// One 60 Hz tick with the character fallen or not: the events it
    /// brings; the mission fails at its time limit (unless the objective is
    /// met) or after three minutes fallen.
    pub fn tick(&mut self, fallen: bool) -> Vec<Event> {
        let mut out = Vec::new();
        if self.failed {
            return out;
        }
        let Some(m) = self.definition() else {
            return out;
        };
        self.spent = self.spent.saturating_add(1);
        if fallen {
            if self.fallen == 0 {
                out.push(Event::Fallen);
            }
            self.fallen += 1;
        } else {
            self.fallen = 0;
        }
        let left = m.limit().saturating_sub(self.spent);
        if !self.done {
            if let Some(w) = WARNINGS
                .iter()
                .copied()
                .find(|w| left < w * TICKS_PER_SECOND && (self.warned == 0 || *w < self.warned))
            {
                self.warned = w;
                out.push(Event::Remaining(w));
            }
        }
        if (!self.done && left == 0) || self.fallen >= FALLEN_SECONDS * TICKS_PER_SECOND {
            self.failed = true;
            out.push(Event::Failed);
        }
        out
    }
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placement_rule_spreads_rows_over_a_region() {
        // A row of anchors along x, one outside the region, one doubled.
        let anchors = [
            [0., -1., 0.],
            [10., -2., 0.],
            [10.5, -2., 0.5],
            [20., -3., 0.],
            [30., -4., 0.],
            [40., -5., 0.],
            [90., -6., 0.],
        ];
        let region = &[[40., -5., 0., 5.]];
        // The first nearest the middle (x 20), then the farthest from those
        // taken (the ends, the earlier first), then between them.
        assert_eq!(
            spread(&anchors, region, 3).unwrap(),
            [[20., -3., 0.], [0., -1., 0.], [40., -5., 0.]]
        );
        let four = spread(&anchors, region, 4).unwrap();
        assert_eq!(four[3], [10., -2., 0.]);
        // The doubled spot counts once, the outside one not at all.
        assert_eq!(spread(&anchors, region, 5).unwrap().len(), 5);
        assert!(spread(&anchors, region, 6).is_none());
        assert_eq!(spread(&anchors, region, 0).unwrap(), Vec::<[f32; 3]>::new());
        // Two rectangles: the far anchor joins, the first one's middle
        // still leads; no rectangle holds nothing.
        let two = &[[40., -5., 0., 5.], [85., -5., 95., 5.]];
        assert_eq!(
            spread(&anchors, two, 6).unwrap()[..2],
            [[20., -3., 0.], [90., -6., 0.]]
        );
        assert!(spread(&anchors, &[], 0).is_none());
        // Either corner first.
        assert_eq!(
            spread(&anchors, &[[0., 5., 40., -5.]], 3),
            spread(&anchors, region, 3)
        );
    }

    #[test]
    fn rows_written_without_a_place_stand_where_the_rule_puts_them() {
        let head = SOURCE
            .lines()
            .filter(|l| {
                ["rytaal", "area", "staging"]
                    .iter()
                    .any(|k| l.starts_with(&format!("{k}\t")))
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mission = "mission\t1\t0\tLeujaoam Cleansing\t69\t50\t1\t30\t280.000\t-7.500\t35.000\t195\t1000\t3\t010450af\t476.000\t8.479\t40.000\t79\t495.450\t-28.250\t-478.430\t32\t-\t-";
        let other = "mission\t2\t0\tOrichalcum Survey\t69\t50\t2\t30\t100.000\t-1.000\t0.000\t195\t1000\t2\t010450af\t476.000\t8.479\t40.000\t79\t495.450\t-28.250\t-478.430\t32\t-\t-";
        let rows = [
            mission,
            "mob\t1\t01045001\tLeujaoam Worm\t0.000\t-1.000\t0.000\t76\t78\t426\ttarget",
            "mob\t1\t01045002\tLeujaoam Worm\t100.000\t-1.000\t0.000\t76\t78\t426\ttarget",
            "mob\t1\t01045005\tLeujaoam Worm\t50.000\t-2.000\t0.000\t76\t78\t426\ttarget",
            other,
            "mob\t2\t01045003\tLeujaoam Worm\t-\t-\t-\t76\t78\t426\ttarget",
            "mob\t2\t01045004\tLeujaoam Worm\t-\t-\t-\t76\t78\t426\ttarget",
            "place\t2\t-10\t-10\t110\t10",
        ];
        let text: &'static str =
            Box::leak(format!("{head}\n{}\n", rows.join("\n")).into_boxed_str());
        let t = parse(text).unwrap();
        let m = t.missions.iter().find(|m| m.id == 2).unwrap();
        // The row at x 100 lies by the start (x 100), so is not taken; the
        // row at x 50 is nearest the middle, then the one at x 0.
        let at: Vec<[f32; 3]> = m.mobs.iter().map(|o| o.at).collect();
        assert_eq!(at, [[50., -2., 0.], [0., -1., 0.]]);
        // No region, or too small a one, refuses the table.
        let bare: &'static str =
            Box::leak(format!("{head}\n{}\n", rows[..rows.len() - 1].join("\n")).into_boxed_str());
        assert!(parse(bare).is_err());
        let small: &'static str = Box::leak(
            format!(
                "{head}\n{}\nplace\t2\t-10\t-10\t10\t10\n",
                rows[..rows.len() - 1].join("\n")
            )
            .into_boxed_str(),
        );
        assert!(parse(small).is_err());
    }

    #[test]
    fn the_table_holds_five_areas_and_leujaoam_cleansing() {
        validate().unwrap();
        let t = tables();
        assert_eq!(t.rytaal, (0x0103_209b, 268, 270));
        assert_eq!(t.areas.len(), AREAS);
        let names: Vec<_> = t.areas.iter().map(|a| a.name).collect();
        assert_eq!(
            names,
            [
                "Leujaoam Sanctum",
                "Mamool Ja Training Grounds",
                "Lebros Cavern",
                "Periqia",
                "Ilrusi Atoll"
            ]
        );
        // Yahsra gives Leujaoam's orders (762) and map (1866) in event 273.
        let yahsra = commander(0x0103_209e).unwrap();
        assert_eq!(
            (yahsra.index, yahsra.orders, yahsra.map, yahsra.event),
            (0, 762, 1866, 273)
        );
        assert_eq!(area_of(10).unwrap().index, 0);
        assert_eq!(area_of(11).unwrap().index, 1);
        assert_eq!(area_of(50).unwrap().index, 4);
        assert!(area_of(51).is_none());
        // Leujaoam Cleansing, Shanarha Grass Conservation, Imperial Code,
        // Bloody Rondo, Lebros Cavern's Excavation Duty, the Training
        // Grounds' Preemptive Strike, Ilrusi Atoll's Lamia No.13 and
        // Periqia's Requiem are described, then Orichalcum Survey, Seagull
        // Grounded, Red versus Blue, Troll Fugitives, Wamoura Farm Raid,
        // Extermination and Golden Salvage, then the eight unscripted
        // missions whose start is chosen by the table's rule (after, so the
        // others keep their ways' indices), then Imperial Agent Rescue,
        // then the find missions Saving Private Ryaaf and Building Bridges,
        // then the race Supplies Recovery, then the disguise mission
        // Siegemaster Assassination, then the suspect mission The Double
        // Agent, then the engine-placed Periqia missions, then Azure
        // Experiments and Evade and Escape, then Deserter, then Egg
        // Conservation, then Blitzkrieg, then Operation: Black Pearl, then
        // Demolition Duty, then Searat Salvation, then the find missions
        // Counting Sheep to Desperately Seeking Cephalopods, then Escort
        // Professor Chanoix, then Azure Ailments.
        // None is held (every described mission is offered).
        let ids: Vec<u8> = t.missions.iter().map(|m| m.id).collect();
        let held: Vec<u8> = t.missions.iter().filter(|m| m.held).map(|m| m.id).collect();
        assert!(held.is_empty());
        assert_eq!(
            ids,
            [
                1, 4, 8, 10, 21, 12, 42, 32, 2, 31, 9, 23, 27, 43, 41, 13, 18, 20, 30, 34, 36, 40,
                50, 11, 33, 35, 6, 25, 15, 38, 37, 39, 7, 24, 48, 28, 17, 29, 44, 45, 5, 14, 16,
                22, 26, 46, 47, 49, 3, 19
            ]
        );
        let m = mission(1).unwrap();
        assert_eq!(
            (m.zone, m.level, m.rank, m.minutes, m.points, m.progress),
            (69, 50, 1, 30, 1000, 14)
        );
        assert!(m.mobs.iter().all(|o| o.role == Role::Target));
        // BG-Wiki's ranks, levels, points and objectives.
        let shape = |id: u8| {
            let m = mission(id).unwrap();
            let guards = m.mobs.iter().filter(|o| o.role == Role::Guard).count();
            (m.rank, m.level, m.points, m.progress, m.mobs.len(), guards)
        };
        assert_eq!(shape(4), (4, 50, 1333, 20, 20, 0));
        assert_eq!(shape(8), (8, 70, 1333, 3, 26, 23));
        assert_eq!(shape(10), (10, 70, 1500, 1, 1, 0));
        assert_eq!(shape(7), (7, 70, 1000, 10, 10, 0));
        assert_eq!(shape(24), (4, 70, 1000, 3, 3, 3));
        assert_eq!(shape(48), (8, 70, 1333, 11, 21, 10));
        assert_eq!(shape(28), (8, 70, 1333, 6, 6, 0));
        assert_eq!(shape(17), (7, 70, 1000, 26, 26, 0));
        assert_eq!(shape(29), (9, 70, 1200, 1, 20, 19));
        assert_eq!(shape(44), (4, 50, 1000, 5, 8, 8));
        assert_eq!(shape(45), (5, 60, 1166, 5, 0, 0));
        assert_eq!(shape(5), (5, 60, 1166, 1, 0, 0));
        assert_eq!(shape(14), (4, 60, 1333, 1, 18, 18));
        assert_eq!(shape(16), (6, 50, 1000, 1, 0, 0));
        assert_eq!(shape(22), (2, 60, 1200, 12, 6, 6));
        assert_eq!(shape(26), (6, 60, 1300, 2, 7, 7));
        assert_eq!(shape(46), (6, 70, 1166, 1, 8, 8));
        assert_eq!(shape(47), (7, 60, 1000, 1, 0, 0));
        assert_eq!(shape(49), (9, 70, 1650, 1, 31, 30));
        assert_eq!(shape(3), (3, 60, 1100, 0, 16, 16));
        assert!(mission(3).unwrap().goal.is_some());
        assert_eq!(shape(19), (9, 70, 1000, 3, 62, 62));
        assert_eq!(shape(21), (1, 50, 1100, 5, 22, 17));
        assert_eq!(shape(12), (2, 60, 1000, 13, 20, 7));
        assert_eq!(shape(42), (2, 70, 1200, 1, 4, 3));
        assert_eq!(shape(32), (2, 70, 1000, 18, 18, 0));
        assert_eq!(shape(23), (3, 70, 1000, 15, 15, 0));
        // Wamoura Farm Raid's 17 Wamouracampa and four Wamoura forms.
        assert_eq!(shape(27), (7, 70, 1166, 15, 21, 0));
        assert_eq!(shape(43), (3, 70, 1100, 20, 20, 0));
        assert_eq!(shape(41), (1, 60, 1100, 0, 20, 8));
        // Sagelord Molaal Ja, 14 Trainees and five lizards.
        assert_eq!(shape(13), (3, 60, 1200, 1, 20, 14));
        assert_eq!(shape(18), (8, 70, 266, 8, 23, 15));
        assert_eq!(shape(20), (10, 70, 1500, 1, 1, 0));
        // Black Shuck and six Nocuous Infernos.
        assert_eq!(shape(30), (10, 70, 1500, 1, 7, 0));
        assert_eq!(shape(34), (4, 60, 1100, 1, 6, 5));
        assert_eq!(shape(36), (6, 50, 1000, 35, 38, 3));
        // King Goldemar and his five weapons.
        assert_eq!(shape(40), (10, 70, 1500, 1, 6, 0));
        // Imperial Agent Rescue: eleven Warders and three lizards.
        assert_eq!(shape(11), (1, 60, 1100, 0, 14, 11));
        assert_eq!(shape(50), (10, 70, 1500, 1, 2, 1));
        // Shooting Down the Baron runs 15 minutes; the rule's missions'
        // runes stand at their starts and name no square.
        assert_eq!(mission(34).unwrap().minutes, 15);
        for id in [13, 18, 20, 30, 34, 36, 40, 50] {
            let m = mission(id).unwrap();
            assert_eq!((m.rune_at, m.square()), (m.start.position, None));
        }
        // The sources' starts of the four instance areas.
        assert_eq!(t.entrances.len(), 19);
        let golden = mission(41).unwrap();
        assert_eq!(
            golden.mobs.iter().filter(|o| o.role == Role::Mimic).count(),
            12
        );
        assert!(golden.mobs.iter().all(|o| match o.role {
            Role::Mimic => o.name == "Cursed Chest",
            _ => o.name == "Percipient Fish",
        }));
        assert_eq!(mission(32).unwrap().square().as_deref(), Some("F-9"));
        let excavation = mission(21).unwrap();
        assert_eq!(excavation.zone, crate::landscapes::LEBROS_CAVERN);
        assert_eq!(excavation.square(), None);
        assert_eq!(
            Event::Unlocked(21).line(),
            "Mission objective completed. Unlocking Rune of Release."
        );
        assert!(mission(8)
            .unwrap()
            .mobs
            .iter()
            .filter(|o| o.role == Role::Boss)
            .map(|o| o.name)
            .eq(["Saizo", "Oko", "Danzo"]));
        assert_eq!(m.mobs.len(), 15);
        assert!(m
            .mobs
            .iter()
            .all(|o| o.name == "Leujaoam Worm" && o.model == 426));
        assert_eq!(m.start.position, Vec3::new(280., 7.5, 35.));
        assert_eq!(m.exit.zone, crate::landscapes::CAEDARVA_MIRE);
        assert_eq!(m.square().as_deref(), Some("I-8"));
        assert_eq!(of(0x0104_5007).unwrap().id, 1);
        assert_eq!(of(0x0104_5010).unwrap().id, 2);
        assert!(of(0x0104_5018).is_none());
        // Each area's shop holds its thirteen rows.
        for a in 0..AREAS as u8 {
            assert_eq!(t.shop.iter().filter(|w| w.area == a).count(), 13);
        }
        assert_eq!(ware(0, 1).unwrap().price, 3000);
        // The markers: Caedarva Mire's seal and Nareema, Leujaoam's rune.
        // Caedarva Mire's two staging points: Azouph Isle's (Leujaoam) and
        // Dvucca Isle's (Periqia).
        assert_eq!(markers(79).count(), 4);
        assert!(giver(79, 0x0104_f204) && !giver(79, 0x0104_f1d6));
        // The eight Leujaoam missions share its one Rune of Release.
        assert_eq!(markers(69).map(|m| m.0).collect::<Vec<_>>(), [0x0104_50af]);
        assert_eq!(way(1, false), Some(0));
        assert_eq!(way(1, true), Some(1));
        assert_eq!(way(10, true), Some(7));
        assert_eq!(way(21, false), Some(8));
        assert_eq!(way(12, true), Some(11));
        assert_eq!(arrivals().count(), 100);
        assert_eq!(way(41, true), Some(29));
        assert_eq!(way(31, false), Some(18));
        assert_eq!(way(9, true), Some(21));
        assert_eq!(way(2, false), Some(16));
        assert!(reach().all(|r| [
            (79, 69),
            (69, 79),
            (61, 63),
            (63, 61),
            (52, 66),
            (66, 52),
            (54, 55),
            (55, 54),
            (79, 56),
            (56, 79)
        ]
        .contains(&r)));
        assert_eq!(
            spawns().count(),
            15 + 20
                + 26
                + 1
                + 22
                + 20
                + 4
                + 18
                + 8
                + 17
                + 18
                + 15
                + 17
                + 20
                + 20
                + 15
                + 23
                + 1
                + 1
                + 6
                + 38
                + 1
                + 2
                // The fight rules' forms and the pets: Wamoura Farm Raid's
                // four Wamoura, Sagelord Elimination's five lizards, Black
                // Shuck's six Infernos, King Goldemar's five weapons; and
                // Imperial Agent Rescue's 14; Saving Private Ryaaf's 23;
                // Supplies Recovery's ten Imps; Siegemaster Assassination's
                // eight Old Trolls; The Double Agent's nine Puks; Operation:
                // Snake Eyes' 12; Defuse the Threat's seven Qiqirn Miners;
                // Azure Experiments' ten Lamiae; Evade and Escape's three
                // Dahaks; Deserter's eleven Lamiae and Merrows and ten
                // Draugars; Egg Conservation's six Qiqirn Egglers;
                // Blitzkrieg's 25 Molted and the Festive Firedrake;
                // Operation: Black Pearl's Jorporbor and his first wave;
                // Demolition Duty's eight Imps; Breaking Morale's 18 Mamool
                // Ja, Lebros Supplies' six Crimson Erucas, Apkallu
                // Breeding's seven Vulcanian Bombs, Apkallu Seizure's eight
                // Kelp Pugils and Desperately Seeking Cephalopods' Orobon
                // and 30 Qiqirn Pecheurs; Escort Professor Chanoix's nine
                // Frozen Bones and seven Gelid Bhoots; Azure Ailments' 62.
                + 4
                + 5
                + 6
                + 5
                + 14
                + 23
                + 10
                + 8
                + 9
                + 12
                + 7
                + 10
                + 3
                + 21
                + 6
                + 26
                + 20
                + 8
                + 18
                + 6
                + 7
                + 8
                + 31
                + 16
                + 62
        );
        assert_eq!(
            spawns()
                .filter(|s| s.caller == crate::quest_spawns::Caller::Pet)
                .count(),
            5 + 6 + 5 + 3
        );
        assert_eq!(spawns().filter(|s| !s.troop).count(), 18);
        // The Halvung Staging Point (Mount Zhayolm): its seal and Waudeen.
        assert_eq!(markers(61).count(), 2);
        assert_eq!(markers(63).count(), 1);
        assert_eq!(markers(52).count(), 2);
        assert_eq!(markers(66).count(), 1);
        assert_eq!(markers(54).count(), 2);
        assert_eq!(markers(55).count(), 1);
        assert_eq!(markers(56).count(), 1);
    }

    #[test]
    fn the_rank_is_the_highest_badge() {
        use crate::key_items::{KeyItem, KeyItems};
        let mut keys = KeyItems::default();
        let mut log = crate::quest_log::Ledger::default();
        assert_eq!(rank(&keys, &log), 0);
        assert!(keys.grant(KeyItem::PscWildcatBadge));
        assert_eq!(rank(&keys, &log), 1);
        log.give_key(BADGES[0]);
        assert_eq!(rank(&keys, &log), 2);
        log.give_key(BADGES[9]);
        assert_eq!(rank(&keys, &log), RANKS);
        // A promotion test opens for the rank below its badge at a count
        // of 25 or more, and takes the badge before.
        assert_eq!(badge_rank(784), Some(3));
        assert!(promotion_open(2, 25, 784) && !promotion_open(2, 24, 784));
        assert!(!promotion_open(3, 30, 784) && !promotion_open(1, 30, 784));
        // Captain asks no count: every mission completed and the story.
        assert!(!promotion_open(10, 30, CAPTAIN_BADGE));
        assert_eq!(BADGES.last(), Some(&CAPTAIN_BADGE));
        let mut r = Record::default();
        for m in &tables().missions {
            assert!(!captain_open(10, r, true));
            r.take(m.id);
            r.enter();
            r.finish(m.area, 0);
            assert!(r.settle());
        }
        assert!(captain_open(10, r, true));
        assert!(!captain_open(10, r, false) && !captain_open(9, r, true));
        assert!(!captain_open(11, r, true));
        assert_eq!(badge_before(784), Some(783));
        assert_eq!(badge_before(783), None);
        assert_eq!(badge_before(780), None);
    }

    #[test]
    fn a_malformed_table_is_refused() {
        let head = "rytaal\t0103209b\t268\t270\n\
            area\t0\tA\t1\t10\t762\t1866\t0103209e\t273\n\
            area\t1\tB\t11\t20\t763\t1867\t0103209f\t274\n\
            area\t2\tC\t21\t30\t764\t1868\t010320a0\t275\n\
            area\t3\tD\t31\t40\t765\t1870\t010320a1\t276\n\
            area\t4\tE\t41\t50\t766\t1869\t010320a2\t277\n";
        assert!(parse(head).is_ok());
        let leak = |s: &str| -> &'static str { Box::leak(s.to_owned().into_boxed_str()) };
        // An area out of order, a commander of another zone, a shop row
        // twice, a monster without its mission.
        for bad in [
            head.replace("area\t1\tB\t11", "area\t1\tB\t12"),
            head.replace("0103209f", "0104f09f"),
            format!("{head}shop\t0\t1\t1\t1\nshop\t0\t1\t2\t1\n"),
            format!("{head}mob\t1\t01045001\tW\t0\t0\t0\t1\t1\t426\n"),
            "rytaal\t0103209b\t268\t270\n".to_owned(),
        ] {
            assert!(parse(leak(&bad)).is_err(), "{bad}");
        }
        // A mimic mission is met by its chest: a required progress, or a
        // target beside its chests, is refused.
        let golden: String = SOURCE
            .lines()
            .filter(|l| {
                l.starts_with("rytaal")
                    || l.starts_with("area\t")
                    || l.starts_with("staging\t4\t")
                    || l.starts_with("mission\t41\t")
                    || l.starts_with("mob\t41\t")
            })
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(parse(leak(&golden)).unwrap().missions.len(), 1);
        for bad in [
            golden.replace("\t1100\t0\t0103709f", "\t1100\t1\t0103709f"),
            golden.replacen("\tguard\n", "\ttarget\n", 1),
        ] {
            assert!(parse(leak(&bad)).is_err());
        }
    }

    /// A mimic mission's run: the drawn chest is one of its chests; a chest
    /// stands closed until examined; another wakes once (and stands), the
    /// drawn one meets the objective and stays a chest; a woken chest is
    /// set on the character once it stands.
    #[test]
    fn a_mimic_mission_draws_its_chest() {
        let m = mission(41).unwrap();
        let chests: Vec<u32> = m
            .mobs
            .iter()
            .filter(|o| o.role == Role::Mimic)
            .map(|o| o.id)
            .collect();
        let mut drawn = Vec::new();
        for seed in 0..200 {
            let run = Run::open_seeded(41, seed);
            assert!(usize::from(run.vein) < chests.len());
            drawn.push(run.vein);
        }
        drawn.sort_unstable();
        drawn.dedup();
        assert_eq!(drawn.len(), chests.len());
        let mut run = Run::open(41);
        run.vein = 2;
        assert!(chests.iter().all(|c| run.closed(*c) && !run.calls(*c)));
        assert_eq!(run.open_chest(m.mobs[0].id), None);
        assert_eq!(run.open_chest(chests[0]), Some(false));
        assert!(!run.closed(chests[0]) && run.calls(chests[0]));
        assert_eq!(run.open_chest(chests[0]), None);
        assert_eq!(run.take_rousing(|_| false), Vec::<u32>::new());
        assert_eq!(run.take_rousing(|_| true), [chests[0]]);
        assert_eq!(run.take_rousing(|_| true), Vec::<u32>::new());
        assert_eq!(run.defeat(chests[0]), Some(false));
        assert_eq!(run.open_chest(chests[2]), Some(true));
        assert!(run.done && run.closed(chests[2]) && !run.calls(chests[2]));
        assert_eq!(run.open_chest(chests[1]), None);
    }

    #[test]
    fn a_disguise_mission_draws_its_target() {
        let m = mission(25).unwrap();
        let trolls: Vec<u32> = m
            .mobs
            .iter()
            .filter(|o| o.role == Role::Disguised)
            .map(|o| o.id)
            .collect();
        assert_eq!((trolls.len(), m.progress), (8, 1));
        // The placement rule stood them apart, inside their region.
        for (i, a) in m.mobs.iter().enumerate() {
            assert!((-520. ..=-240.).contains(&a.at[0]) && (-30. ..=250.).contains(&a.at[2]));
            for b in &m.mobs[i + 1..] {
                assert!((a.at[0] - b.at[0]).hypot(a.at[2] - b.at[2]) >= PLACE_APART);
            }
        }
        let mut drawn = Vec::new();
        for seed in 0..200 {
            drawn.push(Run::open_seeded(25, seed).disguise().unwrap());
        }
        drawn.sort_unstable();
        drawn.dedup();
        assert_eq!(drawn, trolls);
        let mut run = Run::open(25);
        run.vein = 5;
        assert_eq!(run.disguise(), Some(trolls[5]));
        // The look-alikes stand and count for nothing.
        for t in trolls.iter().filter(|t| **t != trolls[5]) {
            assert!(run.calls(*t));
            assert_eq!(run.defeat(*t), Some(false));
        }
        assert_eq!(run.progress(), 0);
        assert_eq!(run.defeat(trolls[5]), Some(true));
        assert!(run.done && run.progress() == 1);
    }

    #[test]
    fn a_suspect_mission_draws_its_culprit_and_counts_false_accusations() {
        let m = mission(15).unwrap();
        let spies: Vec<u32> = m.finds.iter().map(|f| f.id).collect();
        assert_eq!((spies.len(), m.progress, m.points), (26, 1, 1200));
        assert!(m.finds.iter().all(|f| f.kind == FindKind::Suspect));
        let mut drawn: Vec<u32> = (0..400)
            .map(|seed| Run::open_seeded(15, seed).culprit().unwrap())
            .collect();
        drawn.sort_unstable();
        drawn.dedup();
        assert_eq!(drawn, spies);
        let mut run = Run::open(15);
        run.vein = 20;
        assert_eq!(run.culprit(), Some(spies[20]));
        // Two wrong ones: each says how far the culprit is, and costs 66.
        for s in &spies[..2] {
            assert_eq!(run.find(*s), Some(false));
            let Some(Event::Accused(id, Some(d))) = run.accused(*s) else {
                panic!("{s:#x}");
            };
            assert_eq!(id, *s);
            assert_eq!(d % 10, 0);
        }
        assert_eq!(run.find(spies[0]), None);
        assert_eq!(run.false_accusations(), 2);
        assert_eq!(run.base_points(), 1200 - 2 * FALSE_ACCUSATION);
        assert!(!run.done);
        assert_eq!(run.find(spies[20]), Some(true));
        assert_eq!(
            run.accused(spies[20]),
            Some(Event::Accused(spies[20], None))
        );
        assert!(run.done && run.false_accusations() == 2);
        // After the capture no suspect is accused.
        assert_eq!(run.find(spies[3]), None);
        assert_eq!(run.base_points(), 1200 - 2 * FALSE_ACCUSATION);
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let mut r = Record::default();
        assert!(r.is_default());
        r.take(1);
        r.enter();
        assert!(r.entered() && r.leader());
        r.finish(0, completion_points(1000, true, true));
        assert_eq!(r.points(0), 1650);
        assert!(r.complete() && !r.entered() && !r.leader());
        assert_eq!(r.promotion(), 5);
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        assert!(r.settle());
        assert!(r.completed(1) && r.mission() == 0);
        // A second completion pays without the first-time bonus.
        assert_eq!(completion_points(1000, true, false), 1100);
        assert_eq!(completion_points(1000, false, false), 1000);
        r.take(1);
        r.fail(0);
        assert_eq!(r.points(0), 1750);
        assert!(r.failed() && !r.settle());
        assert!(r.spend(0, 1750) && !r.spend(0, 1));
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        for i in 0..RECORD_SIZE {
            let mut bad = bytes;
            bad[i] ^= 0x80;
            if !(12..44).contains(&i) || i == 13 {
                assert!(Record::decode(&bad).is_err(), "byte {i}");
            }
        }
        assert!(Record::decode(&bytes[1..]).is_err());
    }

    #[test]
    fn a_run_counts_defeats_warns_and_fails_at_its_limit() {
        let m = mission(1).unwrap();
        let mut run = Run::open(1);
        let ids: Vec<u32> = m.mobs.iter().map(|o| o.id).collect();
        assert!(run.defeat(0x0104_5010).is_none());
        for id in &ids[..13] {
            assert_eq!(run.defeat(*id), Some(false));
            assert_eq!(run.defeat(*id), None);
        }
        // The fourteenth defeat meets the objective (LandSandBoat's
        // required progress 14 of 15).
        assert_eq!(run.defeat(ids[13]), Some(true));
        assert!(run.done);
        assert_eq!(run.defeat(ids[14]), Some(false));
        // Time runs out: warnings, then failure.
        let mut t = Run::open(1);
        let mut warnings = Vec::new();
        let mut failed = false;
        for _ in 0..m.limit() {
            for e in t.tick(false) {
                match e {
                    Event::Remaining(s) => warnings.push(s),
                    Event::Failed => failed = true,
                    _ => {}
                }
            }
        }
        assert_eq!(warnings, WARNINGS);
        assert!(failed && t.failed);
        assert!(!t.calls(ids[0]));
        // Three minutes fallen fail it too.
        let mut f = Run::open(1);
        let mut events = Vec::new();
        for _ in 0..FALLEN_SECONDS * TICKS_PER_SECOND {
            events.extend(f.tick(true));
        }
        assert_eq!(events.first(), Some(&Event::Fallen));
        assert!(f.failed);
        // A met objective no longer times out.
        let mut d = Run::open(1);
        for id in &ids[..14] {
            d.defeat(*id);
        }
        for _ in 0..m.limit() + 10 {
            d.tick(false);
        }
        assert!(!d.failed);
    }

    #[test]
    fn a_completion_rolls_one_row_per_group() {
        let m = mission(1).unwrap();
        for seed in 0..64 {
            let items = m.roll(seed);
            // The appraisal group and the Remedy group always give one.
            assert!(items[0] == 2278 || items[0] == 2286, "{items:?}");
            assert_eq!(items[1], 4155);
            assert!((3..=4).contains(&items.len()), "{items:?}");
        }
    }
}
