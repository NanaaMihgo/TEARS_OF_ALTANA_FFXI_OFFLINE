//! The quest log: fame, the status of LandSandBoat's quests, the key items
//! they hand out and the quests the engine carries as data.
//!
//! **Data.** `content/lsb/quests.tsv` (LandSandBoat, GPL-3.0-or-later, a
//! data copy with its source commit in the header) holds the quests of one
//! shape: talking to one resident begins the quest, and handing one resident
//! a fixed set of items completes it. Each row carries LandSandBoat's quest
//! log and id, so the residents' own rules (`crate::lsb_talk`: `(quest LOG
//! ID)`, `(quest_done LOG ID)`, `(fame AREA)`, `(fame_points AREA)`) read
//! this ledger.
//!
//! **Fame** follows LandSandBoat's behaviour (read as a reference; no code
//! copied): fifteen pools of points; an area's fame is its pool, except
//! Jeuno (its own pool plus a third of the three nations'), Selbina and
//! Rabao (half of San d'Oria's and Bastok's together, and a gain there goes
//! to both) and Norg (its own pool). Levels 2 to 9 begin at 50, 125, 225,
//! 325, 425, 488, 550 and 613 points.
//!
//! **ENGINE-AUTHORED.**
//! - There is no trade window: talking to the quest's resident while
//!   holding the items hands them over.
//! - The event that begins a quest is played and the quest is accepted,
//!   whatever is answered in it.
//! - A quest's experience reward is not given.
//! - A traded item the engine has no item for (a monster drop used by
//!   nothing else) is kept in the ledger's pouch, filled by field drops
//!   (`crate::field_drops`) while its quest is accepted.
//! - A repeatable quest gives its fame and gil each time, as LandSandBoat's
//!   does; its title and items once.
//!
//! **Quests of several steps.** `content/lsb/quest-chains.tsv` holds quests
//! as an ordered list of steps: each step is talking to (or examining) one
//! resident or one point of `content/lsb/quest-points.tsv`, perhaps with
//! items handed over or only at night, and plays the step's event. The
//! first step begins the quest, the last completes it. The points are
//! undrawn objects at LandSandBoat's spots (a door, flowers), examined like
//! a resident is talked to. ENGINE-AUTHORED: an event is played and the
//! step counts whatever is answered in it; a job a quest unlocks in
//! LandSandBoat is already open in the engine, so the quest gives only its
//! other rewards.
//!
//! **Weapon-skill quests.** `content/lsb/weapon-skill-quests.tsv` holds
//! LandSandBoat's quests that teach a weapon skill. They share one shape:
//! the quest's resident hands out the Weapon Training Guide, later the Map
//! to the Annals of Truth; a monster in a dungeon holds the Annals of
//! Truth; bringing them back teaches the skill. ENGINE-AUTHORED: there is
//! no weapon of trials and no weapon-skill points, so the guide and the map
//! are handed out together; the monster is not called at a ???, it stands
//! at its spot while the map is held (`crate::quest_spawns`); and the
//! quest needs what the engine's own station step needs (the level cap and
//! the weapon's skill), not LandSandBoat's skill number.
//!
//! Kept beside the save (`world_host::quest_log`), like the meal.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/quests.tsv");

pub const LOGS: usize = 11;
pub const QUESTS: usize = 256;
pub const AREAS: usize = 16;
pub const POOLS: usize = 15;
pub const MAX_KEY_ITEM: u16 = 4095;
pub const POUCH: usize = 16;
pub const POUCH_STACK: u16 = 99;
pub const MAX_FAME: u16 = 30_000;
const STATUS_BYTES: usize = LOGS * QUESTS / 4;
pub(crate) const KEY_BYTES: usize = (MAX_KEY_ITEM as usize + 1) / 8;
/// The quests of several steps that can be under way at once.
pub const CHAINS: usize = 128;
/// The same in the records of versions 2 to 4.
const CHAINS_V4: usize = 16;
/// The record older builds wrote (version 1: no step progress).
pub const RECORD_SIZE_V1: usize = 2 + STATUS_BYTES + POOLS * 2 + KEY_BYTES + POUCH * 4;
/// Version 2: with step progress, without the steps' counts.
pub const RECORD_SIZE_V2: usize = RECORD_SIZE_V1 + CHAINS_V4 * 3;
/// Version 3: with the counts, in 16 bits each.
pub const RECORD_SIZE_V3: usize = RECORD_SIZE_V2 + CHAINS_V4 * 2;
/// Version 4: 32 bits a count (a round of visits has a bit for each).
pub const RECORD_SIZE_V4: usize = RECORD_SIZE_V2 + CHAINS_V4 * 4;
/// Version 5: [`CHAINS`] quests under way, and the steps of [`REWRITTEN`].
pub const RECORD_SIZE: usize = RECORD_SIZE_V1 + CHAINS * 7;
const VERSION: u8 = 5;
/// The quests whose steps changed with record version 5: for each number of
/// steps done in an older record (from 1), the steps done now and the count
/// of the step under way (a round's visits already made).
type Rewritten = (u8, u16, &'static [(u8, u32)]);
const REWRITTEN: [Rewritten; 9] = [
    // Grimy Signposts, A Test of True Love, Save the Clock Tower, Scattered
    // into Shadow, Even More Gullibles Travels, An Explorers Footsteps: what
    // may be done in any order is one round.
    (0, 66, &[(1, 0), (1, 0b1), (1, 0b11), (1, 0b111), (2, 0)]),
    (1, 62, &[(1, 0), (1, 0b1), (1, 0b11), (2, 0), (3, 0)]),
    (3, 3, &ROUND_OF_TEN),
    (
        3,
        61,
        &[(1, 0), (1, 0b1), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0)],
    ),
    (5, 9, &[(1, 0), (2, 0), (2, 0b1), (2, 0b11), (3, 0)]),
    (4, 19, &ROUND_OF_SEVENTEEN),
    // Ayame and Kaede: the ??? is looked at again after the fight.
    (1, 60, &[(1, 0), (2, 0), (3, 0), (5, 0), (6, 0), (7, 0)]),
    // Faded Promises: the chest and Kagetora between the talks with Ayame.
    (1, 73, &[(1, 0), (4, 0), (5, 0)]),
    // A Question of Taste: Angelica and Etteh Sulaej before the frame, and
    // the frame again after the fight.
    (5, 3, &[(1, 0), (4, 0), (5, 0)]),
];
const ROUND_OF_TEN: [(u8, u32); 11] = round();
const ROUND_OF_SEVENTEEN: [(u8, u32); 18] = round();
/// Steps 1 to N - 1 of an older table, now the round of visits that is step
/// 1 (its visits in the same order), then the step after it.
const fn round<const N: usize>() -> [(u8, u32); N] {
    let mut out = [(2, 0); N];
    let mut i = 0;
    while i + 1 < N {
        out[i] = (1, (1 << i) - 1);
        i += 1;
    }
    out
}
/// The most residents one round of visits (`visit` row) names.
pub const VISITS: usize = 32;

/// The points at which fame levels 2 to 9 begin.
pub const FAME_LEVELS: [u16; 8] = [50, 125, 225, 325, 425, 488, 550, 613];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Status {
    Available = 0,
    Accepted = 1,
    Completed = 2,
}

/// One carried quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    pub log: u8,
    pub id: u16,
    pub name: String,
    /// The zone, resident and event that begin it.
    pub begin: (u16, String, u16),
    /// The zone, resident and event that complete it.
    pub end: (u16, String, u16),
    /// The fame (area, level) and main job level it needs.
    pub fame: Option<(u8, u8)>,
    pub level: u8,
    /// The items handed over (item, count).
    pub trade: Vec<(u16, u16)>,
    pub repeatable: bool,
    pub gil: u32,
    pub fame_gain: Option<(u8, u16)>,
    /// Not given (see the module's notes).
    pub exp: u32,
    pub title: Option<u16>,
    pub item: Option<u16>,
    pub key_item: Option<u16>,
    /// Quests that must be completed first.
    pub after: Vec<(u8, u16)>,
    /// Quests that must be under way or completed first.
    pub begun: Vec<(u8, u16)>,
    /// The fame points of the first time, where a repeat gives fewer.
    pub fame_first: Option<u16>,
}

impl Quest {
    /// The id its battle log lines carry (`battle::Kind::QuestAccepted`).
    pub fn code(&self) -> u32 {
        CODE | u32::from(self.log) << 16 | u32::from(self.id)
    }
}

const CODE: u32 = 0x5100_0000;

/// The data of the weapon-skill quests (data only).
pub const WEAPON_SKILL_SOURCE: &str = include_str!("../content/lsb/weapon-skill-quests.tsv");

/// The key items of a weapon-skill quest (LandSandBoat's numbers).
pub const WEAPON_TRAINING_GUIDE: u16 = 343;
pub const MAP_TO_THE_ANNALS: u16 = 344;
pub const ANNALS_OF_TRUTH: u16 = 345;

/// One weapon-skill quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponSkillQuest {
    pub log: u8,
    pub id: u16,
    pub name: String,
    /// The zone and resident, and the events that begin and complete it.
    pub zone: u16,
    pub npc: String,
    pub begin: u16,
    pub end: u16,
    pub fame_gain: Option<(u8, u16)>,
    /// The retail weapon skill number.
    pub weapon_skill: u16,
    /// Its monster (`crate::quest_spawns`).
    pub monster: u32,
}

impl WeaponSkillQuest {
    pub fn code(&self) -> u32 {
        CODE | u32::from(self.log) << 16 | u32::from(self.id)
    }
}

pub fn parse_weapon_skill_quests(source: &str) -> Result<Vec<WeaponSkillQuest>, String> {
    let mut out: Vec<WeaponSkillQuest> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |what: &str| format!("weapon-skill-quests.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 11 {
            return Err(at("11 columns"));
        }
        let num = |s: &str, max: u32| match s.parse::<u32>() {
            Ok(v) if v <= max => Ok(v),
            _ => Err(at("number")),
        };
        let fame_gain = if f[7] == "-" {
            None
        } else {
            Some((num(f[7], AREAS as u32 - 1)? as u8, num(f[8], 1000)? as u16))
        };
        let quest = WeaponSkillQuest {
            log: num(f[0], LOGS as u32 - 1)? as u8,
            id: num(f[1], QUESTS as u32 - 1)? as u16,
            name: f[2].to_string(),
            zone: num(f[3], 65535)? as u16,
            npc: f[4].replace('_', " "),
            begin: num(f[5], 65535)? as u16,
            end: num(f[6], 65535)? as u16,
            fame_gain,
            weapon_skill: num(f[9], 65535)? as u16,
            monster: num(f[10], u32::MAX)?,
        };
        if quest.name.is_empty()
            || quest.npc.is_empty()
            || out
                .last()
                .is_some_and(|p| (p.log, p.id) >= (quest.log, quest.id))
        {
            return Err(at("a name, an NPC and rows in log and id order"));
        }
        out.push(quest);
    }
    Ok(out)
}

/// The weapon-skill quests, in log and id order.
pub fn weapon_skill_quests() -> &'static [WeaponSkillQuest] {
    static TABLE: OnceLock<Vec<WeaponSkillQuest>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let t = parse_weapon_skill_quests(WEAPON_SKILL_SOURCE)
            .expect("content/lsb/weapon-skill-quests.tsv");
        assert!(
            t.iter().all(|w| quest(w.log, w.id).is_none()),
            "a quest in both quest tables"
        );
        t
    })
}

pub fn weapon_skill_quest(log: u8, id: u16) -> Option<&'static WeaponSkillQuest> {
    weapon_skill_quests()
        .iter()
        .find(|q| (q.log, q.id) == (log, id))
}

/// The data of the quests of several steps and of their points (data only).
pub const CHAIN_SOURCE: &str = include_str!("../content/lsb/quest-chains.tsv");
pub const POINT_SOURCE: &str = include_str!("../content/lsb/quest-points.tsv");

/// The parameter that stands for how many visits of a round are left after
/// this one (`left` in the table).
pub const LEFT: i32 = i32::MIN;

/// One of a round's residents or points (`Step::visits`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub zone: u16,
    pub name: String,
    /// What it plays; `None`: nothing of its own (a monument, a chest).
    pub event: Option<u16>,
}

/// One step of a quest: its target (zone, LandSandBoat name), the event it
/// plays, the items handed over and whether it happens only at night.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub zone: u16,
    pub target: String,
    /// The event the step plays (`None`: none is played).
    pub event: Option<u16>,
    pub trade: Vec<(u16, u16)>,
    /// A quest key item the step asks for (`needs` row): another quest's
    /// reward, held and kept.
    pub needs_key: Option<u16>,
    /// Items the character must be wearing (`worn` row): ENGINE-AUTHORED,
    /// the item anywhere it can be equipped rather than LandSandBoat's one
    /// named slot.
    pub worn: Vec<u16>,
    /// Gil the step takes (`pay` row): ENGINE-AUTHORED, a hand-over of
    /// money where LandSandBoat's trade window takes gil.
    pub pay: u32,
    pub night: bool,
    /// A step that is a monster's defeat (`crate::quest_spawns`): the
    /// monster stands at its spot while this step is next.
    pub monster: Option<u32>,
    /// The event's parameters (item numbers its lines name).
    pub params: [i32; 8],
    /// Items handed to the character when the step is done.
    pub gifts: Vec<(u16, u16)>,
    /// A step that is seeing every colour of the weather: the areas whose
    /// arrival shows one (area, its event), with `trade`'s first item held.
    pub rainbow: Vec<(u16, u16)>,
    /// A step that is a round: each of these residents or points once, in
    /// any order (`visit` row). `trade` is what each visit asks to see
    /// (`show` row), `gifts` what each hands over (`each` row).
    pub visits: Vec<Visit>,
    /// A step that is the defeat of any monster of the step's zone whose
    /// name holds the step's target.
    pub fell: bool,
    /// A step that is arriving in the step's zone.
    pub arrive: bool,
    /// A step that is this many defeats of any monster (0: not one).
    pub kills: u16,
    /// A step that happens only from 18:00 to 5:00 Vana'diel time (`dusk`
    /// row: LandSandBoat's Abyssea scripts' `VanadielHour()` window).
    pub dusk: bool,
    /// A step that happens only while at least this many of these quests
    /// are completed (`tally` row).
    pub tally: Option<(u8, Vec<(u8, u16)>)>,
    /// A step that happens only while a Traverser Stone is held (`stone`
    /// row: `crate::abyssea`'s count).
    pub stone: bool,
    /// The second event table the step's event is read from (`table` row:
    /// Aht Urhgan Whitegate's 1000, LandSandBoat's `text_table = 0`);
    /// `None`: the zone's own.
    pub table: Option<u16>,
    /// Where the step's end carries the character (`carry` row: a scene
    /// point of `crate::level99_areas`, LandSandBoat's `setPos`).
    pub carry: Option<u8>,
    /// A step that takes one of several hand-overs (`either` row), the one
    /// the trade window offers.
    pub either: Vec<Either>,
    /// A step that takes items over many visits (`amass` row).
    pub amass: Option<Amass>,
    /// A step that happens only in a party of at least this many, the
    /// character at this level or below (`party` row). ENGINE-AUTHORED: the
    /// alter egos count as the party.
    pub party: Option<(u8, Option<u8>)>,
    /// A Vigil weapon the step asks for with all its weapon skill points
    /// (`myth` row, Unlocking a Myth).
    pub myth: Option<Myth>,
    /// What calls the monster of a defeat step (`call` row); `None`: it
    /// stands while the step is next.
    pub call: Option<Call>,
}

/// A `call` row: the object whose examining calls the monsters of the
/// defeat steps before it, all together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The object, in the step's zone (a point of `quest-points.tsv`).
    pub target: String,
    /// The monsters: those of this step and of the defeat steps after it of
    /// the same call, then the row's extra ones. Beaten in any order.
    pub foes: Vec<u32>,
    /// The defeat steps done once all have fallen, this one among them.
    pub steps: usize,
    /// Items that must be held, and whether the object takes them.
    pub trade: Vec<(u16, u16)>,
    pub taken: bool,
    /// The object is examined again once all have fallen, and only that
    /// moves the quest on.
    pub again: bool,
    /// The owned line the call shows: LandSandBoat's quote of it, the
    /// message number to look near and the offset from the quoted line.
    pub line: Option<(u32, String, u32)>,
}
impl Call {
    /// The bits of the step's count (`Ledger::count`): called; the items
    /// handed over; from [`Self::FALLEN`] on, one for each foe that fell.
    const CALLED: u32 = 1;
    const PAID: u32 = 2;
    const FALLEN: u32 = 2;

    pub fn called(&self, count: u32) -> bool {
        count & Self::CALLED != 0
    }
    pub fn paid(&self, count: u32) -> bool {
        count & Self::PAID != 0
    }
    pub fn fell(&self, count: u32, n: usize) -> bool {
        count >> (Self::FALLEN + n as u32) & 1 != 0
    }
    /// Whether all have fallen.
    pub fn won(&self, count: u32) -> bool {
        self.called(count) && (0..self.foes.len()).all(|n| self.fell(count, n))
    }
}

/// One hand-over of an `either` row: `item` x count joined by `+`, with
/// `gil:N` taken too, its own event `@N` and what it gives (`>item`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Either {
    pub trade: Vec<(u16, u16)>,
    pub pay: u32,
    pub event: Option<u16>,
    pub gift: Option<u16>,
}

/// An `amass` row: the step is done once `wanted` of `items` (each with the
/// gil one pays) are handed over; each visit takes every one held, playing
/// `event` until the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Amass {
    pub wanted: u32,
    pub event: u16,
    pub items: Vec<(u16, u32)>,
}

/// A `myth` row: the step before it happens only while this Vigil weapon
/// is held with all its weapon skill points (`crate::weapon_points`;
/// LandSandBoat's trade of the weapon, which is handed back, so it is
/// shown, not taken). While the step is next its target plays `short`'s
/// events instead: the first while the weapon holds a fifth of its points
/// or less, the second four fifths or less, the third fewer than all; and
/// `waiting` while the weapon is not held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Myth {
    pub item: u16,
    pub short: [u16; 3],
    pub waiting: u16,
}

/// One quest of several steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub log: u8,
    pub id: u16,
    pub name: String,
    pub level: u8,
    pub fame: Option<(u8, u8)>,
    pub after: Vec<(u8, u16)>,
    pub gil: u32,
    pub fame_gain: Option<(u8, u16)>,
    pub title: Option<u16>,
    pub item: Option<u16>,
    pub key_item: Option<u16>,
    /// The fame it needs beside `fame` (area, level), when its row names
    /// several.
    pub more_fame: Vec<(u8, u8)>,
    /// A key item its first step asks for (`holds` row), another quest's
    /// reward.
    pub holds: Option<u16>,
    /// It begins only once this many steps of this quest are done, or it is
    /// completed (`reached` row: log, quest, steps).
    pub reached: Option<(u8, u16, u8)>,
    /// The main job it asks for (retail number).
    pub job: Option<u8>,
    /// The advanced job (retail number) this quest opens in the original
    /// (`crate::session_rules::Rules::job_quests`).
    pub unlocks: Option<u8>,
    /// The job whose artifact set this quest pays from: a starting job's
    /// chain (1-6, `crate::artifact_chains::Chain`) or an advanced job (7-20,
    /// its own gear module).
    /// Its last step hands a piece of that set out.
    pub artifact: Option<u8>,
    /// Which piece of it (`crate::artifact_chains::Piece`; 1 the weapon).
    pub artifact_piece: u8,
    /// It begins only while one of these quests is accepted or completed
    /// (`begun` row; empty: no such gate).
    pub begun: Vec<(u8, u16)>,
    /// It begins only while this quest is neither accepted nor completed
    /// (`instead` row: The Rivalry or The Competition).
    pub instead: Option<(u8, u16)>,
    /// It begins only from this Wings of the Goddess mission on (1-54), with
    /// this quest of the Crystal War's own log completed
    /// (`crate::crystal_war`; `wings` row).
    pub wings: Option<(u8, Option<u8>)>,
    /// An Assault promotion test (`promotion` row, `crate::assault`): its
    /// key item is a Wildcat Badge; it begins only for the rank before
    /// that badge with the promotion count asked, and its completion takes
    /// the badge before and starts the count again.
    pub promotion: bool,
    /// The mythic weapon skill its completion teaches (`mythic` row: the
    /// retail weapon skill id; Unlocking a Myth). It is learned for the
    /// quest's job while the quest is completed.
    pub mythic: Option<u16>,
    /// Experience points, cruor and bayld its completion pays (`reward`
    /// rows).
    pub exp: u32,
    pub cruor: u32,
    pub bayld: u32,
    pub steps: Vec<Step>,
}

impl Visit {
    /// The name the player sees: a point's shown one.
    pub fn shown(&self) -> &str {
        points()
            .iter()
            .find(|p| p.zone == self.zone && p.name == self.name)
            .map_or(self.name.as_str(), |p| p.shown.as_str())
    }
}

impl Chain {
    pub fn code(&self) -> u32 {
        CODE | u32::from(self.log) << 16 | u32::from(self.id)
    }
    fn key(&self) -> u16 {
        u16::from(self.log) << 8 | self.id
    }
}

/// An object a step is examined at.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub zone: u16,
    /// The owned entity row.
    pub id: u32,
    /// LandSandBoat's NPC name (a step's target) and the name shown.
    pub name: String,
    pub shown: String,
    /// LandSandBoat's spot (server frame: y is down).
    pub at: [f32; 3],
}

pub fn parse_points(source: &str) -> Result<Vec<Point>, String> {
    let mut out = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("quest-points.tsv line {}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 || f[2].is_empty() || f[3].is_empty() {
            return Err(bad());
        }
        let zone: u16 = f[0].parse().map_err(|_| bad())?;
        let id = u32::from_str_radix(f[1], 16).map_err(|_| bad())?;
        if (id >> 12) & 0xfff != u32::from(zone) || id >> 24 != 1 {
            return Err(bad());
        }
        let mut at = [0f32; 3];
        for (v, s) in at.iter_mut().zip(&f[4..7]) {
            *v = s.parse().map_err(|_| bad())?;
        }
        out.push(Point {
            zone,
            id,
            // As a step's target: underscores read as spaces.
            name: f[2].replace('_', " "),
            shown: f[3].to_string(),
            at,
        });
    }
    Ok(out)
}

/// The points of the quests of several steps.
pub fn points() -> &'static [Point] {
    static TABLE: OnceLock<Vec<Point>> = OnceLock::new();
    TABLE.get_or_init(|| parse_points(POINT_SOURCE).expect("content/lsb/quest-points.tsv"))
}

pub fn point(zone: u16, id: u32) -> Option<&'static Point> {
    points().iter().find(|p| p.zone == zone && p.id == id)
}

/// Where a point is talked to on `world`: its spot on the floor. ENGINE: one
/// that hangs over the floor, or lies in a wall or a pool without any (a
/// lamp, a door, a well), is met at the nearest floor of its height within a
/// few steps, or else on the floor under it. `None` where neither is.
pub fn stand(world: &crate::collision::CollisionWorld, at: [f32; 3]) -> Option<glam::Vec3> {
    /// Metres up and down that are its own floor.
    const LEVEL: f32 = 2.;
    /// Metres it may hang over the floor.
    const HANGS: f32 = 8.;
    let at = glam::Vec3::new(at[0], -at[1], at[2]);
    let floor = |xz: glam::Vec2, under: f32| {
        world
            .ground(xz, at.y + LEVEL)
            .filter(|g| at.y - g.height <= under)
            .map(|g| glam::Vec3::new(xz.x, g.height, xz.y))
    };
    let own = glam::Vec2::new(at.x, at.z);
    floor(own, LEVEL)
        .or_else(|| {
            (1..=8)
                .flat_map(|ring| (0..16).map(move |turn| (ring, turn)))
                .find_map(|(ring, turn)| {
                    let way = glam::Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 16.);
                    floor(own + way * ring as f32 * 0.5, LEVEL)
                })
        })
        .or_else(|| floor(own, HANGS))
}

pub fn parse_chains(source: &str) -> Result<Vec<Chain>, String> {
    let mut out: Vec<Chain> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |what: &str| format!("quest-chains.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let num = |s: &str, max: u32| match s.parse::<u32>() {
            Ok(v) if v <= max => Ok(v),
            _ => Err(at("number")),
        };
        let opt = |s: &str, max: u32| -> Result<Option<u32>, String> {
            if s == "-" {
                Ok(None)
            } else {
                num(s, max).map(Some)
            }
        };
        let pairs = |s: &str, sep: char| -> Result<Vec<(u32, u32)>, String> {
            if s == "-" {
                return Ok(Vec::new());
            }
            s.split(' ')
                .map(|p| {
                    let (a, b) = p.split_once(sep).ok_or_else(|| at("pair"))?;
                    Ok((num(a, 65535)?, num(b, 65535)?))
                })
                .collect()
        };
        let params = |list: Option<&str>| -> Result<[i32; 8], String> {
            let mut p = [0i32; 8];
            let Some(list) = list.filter(|s| *s != "-") else {
                return Ok(p);
            };
            let values: Vec<&str> = list.split(',').collect();
            if values.len() > 8 {
                return Err(at("at most eight parameters"));
            }
            for (slot, v) in p.iter_mut().zip(values) {
                *slot = match v {
                    "left" => LEFT,
                    v => v.parse().map_err(|_| at("parameter"))?,
                };
            }
            Ok(p)
        };
        match (f[0], f.len()) {
            ("quest", 13) => {
                let fame = pairs(f[5], ':')?;
                let fame_gain = match opt(f[8], AREAS as u32 - 1)? {
                    Some(a) => Some((a as u8, num(f[9], 1000)? as u16)),
                    None => None,
                };
                let chain = Chain {
                    log: num(f[1], LOGS as u32 - 1)? as u8,
                    id: num(f[2], QUESTS as u32 - 1)? as u16,
                    name: f[3].to_string(),
                    level: num(f[4], 99)? as u8,
                    fame: fame.first().map(|(a, l)| (*a as u8, *l as u8)),
                    after: pairs(f[6], ':')?
                        .into_iter()
                        .map(|(l, q)| (l as u8, q as u16))
                        .collect(),
                    gil: num(f[7], crate::currency::MAX_GIL)?,
                    fame_gain,
                    title: opt(f[10], 65535)?.map(|v| v as u16),
                    item: opt(f[11], 65535)?.map(|v| v as u16),
                    key_item: opt(f[12], u32::from(MAX_KEY_ITEM))?.map(|v| v as u16),
                    more_fame: fame
                        .iter()
                        .skip(1)
                        .map(|(a, l)| (*a as u8, *l as u8))
                        .collect(),
                    holds: None,
                    reached: None,
                    job: None,
                    unlocks: None,
                    artifact: None,
                    artifact_piece: 1,
                    begun: Vec::new(),
                    instead: None,
                    wings: None,
                    promotion: false,
                    mythic: None,
                    exp: 0,
                    cruor: 0,
                    bayld: 0,
                    steps: Vec::new(),
                };
                if chain.name.is_empty()
                    || fame.iter().any(|(a, l)| *a as usize >= AREAS || *l > 9)
                    || out.iter().any(|c| (c.log, c.id) == (chain.log, chain.id))
                    || out.last().is_some_and(|c| c.steps.is_empty())
                {
                    return Err(at("quest row"));
                }
                out.push(chain);
            }
            ("step", 6) | ("step", 7) => {
                let step = Step {
                    zone: num(f[1], 65535)? as u16,
                    target: f[2].replace('_', " "),
                    event: opt(f[3], 65535)?.map(|v| v as u16),
                    trade: pairs(f[4], 'x')?
                        .into_iter()
                        .map(|(i, c)| (i as u16, c.max(1) as u16))
                        .collect(),
                    night: match f[5] {
                        "any" => false,
                        "night" => true,
                        _ => return Err(at("when")),
                    },
                    monster: None,
                    params: params(f.get(6).copied())?,
                    gifts: Vec::new(),
                    rainbow: Vec::new(),
                    visits: Vec::new(),
                    fell: false,
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    arrive: false,
                    kills: 0,
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                };
                let chain = out.last_mut().ok_or_else(|| at("a step before a quest"))?;
                if f[2].is_empty() || chain.steps.len() >= 200 {
                    return Err(at("step row"));
                }
                chain.steps.push(step);
            }
            ("hunt", 4) => {
                let step = Step {
                    zone: num(f[1], 65535)? as u16,
                    target: f[2].replace('_', " "),
                    event: None,
                    trade: Vec::new(),
                    night: false,
                    monster: Some(num(f[3], u32::MAX)?),
                    params: [0; 8],
                    gifts: Vec::new(),
                    rainbow: Vec::new(),
                    visits: Vec::new(),
                    fell: false,
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    arrive: false,
                    kills: 0,
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                };
                let chain = out.last_mut().ok_or_else(|| at("a hunt before a quest"))?;
                // The first step begins the quest at a resident or point.
                if f[2].is_empty() || chain.steps.is_empty() {
                    return Err(at("hunt row"));
                }
                chain.steps.push(step);
            }
            ("rainbow", 3) => {
                let held = pairs(f[1], 'x')?;
                let step = Step {
                    zone: 0,
                    target: String::new(),
                    event: None,
                    trade: held
                        .into_iter()
                        .map(|(i, c)| (i as u16, c.max(1) as u16))
                        .collect(),
                    night: false,
                    monster: None,
                    params: [0; 8],
                    gifts: Vec::new(),
                    rainbow: pairs(f[2], ':')?
                        .into_iter()
                        .map(|(z, e)| (z as u16, e as u16))
                        .collect(),
                    visits: Vec::new(),
                    fell: false,
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    arrive: false,
                    kills: 0,
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                };
                let chain = out.last_mut().ok_or_else(|| at("a step before a quest"))?;
                if chain.steps.is_empty() || step.rainbow.is_empty() || step.trade.len() != 1 {
                    return Err(at("rainbow row"));
                }
                chain.steps.push(step);
            }
            ("visit", 2) | ("visit", 3) => {
                let params = params(f.get(2).copied())?;
                let visits = f[1]
                    .split(' ')
                    .map(|v| {
                        let p: Vec<&str> = v.split(':').collect();
                        match p.as_slice() {
                            [zone, npc, event] if !npc.is_empty() => Ok(Visit {
                                zone: num(zone, 65535)? as u16,
                                name: npc.replace('_', " "),
                                event: opt(event, 65535)?.map(|e| e as u16),
                            }),
                            _ => Err(at("visit row")),
                        }
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let chain = out.last_mut().ok_or_else(|| at("a step before a quest"))?;
                let twice = |i: usize| {
                    visits[..i]
                        .iter()
                        .any(|v| (v.zone, &v.name) == (visits[i].zone, &visits[i].name))
                };
                if chain.steps.is_empty() || visits.len() > VISITS || (0..visits.len()).any(twice) {
                    return Err(at("visit row"));
                }
                chain.steps.push(Step {
                    zone: visits[0].zone,
                    target: String::new(),
                    event: None,
                    trade: Vec::new(),
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    night: false,
                    monster: None,
                    params,
                    gifts: Vec::new(),
                    rainbow: Vec::new(),
                    visits,
                    fell: false,
                    arrive: false,
                    kills: 0,
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                });
            }
            ("reward", 3) => {
                let value = num(f[2], 1_000_000)?;
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && value > 0)
                    .ok_or_else(|| at("a reward row after its quest row"))?;
                let slot = match f[1] {
                    "exp" => &mut chain.exp,
                    "cruor" => &mut chain.cruor,
                    "bayld" => &mut chain.bayld,
                    _ => return Err(at("reward row")),
                };
                if std::mem::replace(slot, value) != 0 {
                    return Err(at("reward row"));
                }
            }
            ("job", 2) | ("artifact", 2) | ("artifact", 3) | ("unlocks", 2) => {
                let value = num(f[1], 255)? as u8;
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty())
                    .ok_or_else(|| at("a job or artifact row after its quest row"))?;
                if f[0] == "job" {
                    chain.job = Some(value);
                } else if f[0] == "unlocks" {
                    chain.unlocks = Some(value);
                } else {
                    // A starting job's chain (1-6) or an advanced job with
                    // a set of its own (Paladin 7 to Scholar 20).
                    if !(1..=20).contains(&value) {
                        return Err(at("artifact chain"));
                    }
                    chain.artifact = Some(value);
                    if let Some(piece) = f.get(2) {
                        let piece = num(piece, 255)? as u8;
                        crate::artifact_chains::Piece::decode(piece)
                            .map_err(|_| at("artifact piece"))?;
                        chain.artifact_piece = piece;
                    }
                }
            }
            ("fell", 3) => {
                let step = Step {
                    zone: num(f[1], 65535)? as u16,
                    target: f[2].replace('_', " "),
                    event: None,
                    trade: Vec::new(),
                    night: false,
                    monster: None,
                    params: [0; 8],
                    gifts: Vec::new(),
                    rainbow: Vec::new(),
                    visits: Vec::new(),
                    fell: true,
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    arrive: false,
                    kills: 0,
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                };
                let chain = out.last_mut().ok_or_else(|| at("a step before a quest"))?;
                if f[2].is_empty() || chain.steps.is_empty() {
                    return Err(at("fell row"));
                }
                chain.steps.push(step);
            }
            ("needs", 2) => {
                let key = num(f[1], u32::from(MAX_KEY_ITEM))? as u16;
                let step = out
                    .last_mut()
                    .filter(|c| c.steps.len() > 1)
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .ok_or_else(|| at("needs after a later step at a resident or point"))?;
                // The key item is another carried quest's reward.
                step.needs_key = Some(key);
            }
            ("pay", 2) => {
                let gil = num(f[1], crate::currency::MAX_GIL)?;
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .filter(|s| s.pay == 0 && gil > 0)
                    .ok_or_else(|| at("pay after a step at a resident or point"))?;
                step.pay = gil;
            }
            ("worn", 2) => {
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .ok_or_else(|| at("worn after a step at a resident or point"))?;
                for item in f[1].split_whitespace() {
                    let item = num(item, u32::from(u16::MAX))? as u16;
                    if crate::inventory::Item::decode(u32::from(item)).is_err() {
                        return Err(format!("quest-chains.tsv: {item} cannot be worn"));
                    }
                    step.worn.push(item);
                }
                if step.worn.is_empty() {
                    return Err(at("worn row"));
                }
            }
            ("show", 2) | ("each", 2) => {
                let items: Vec<(u16, u16)> = pairs(f[1], 'x')?
                    .into_iter()
                    .map(|(i, c)| (i as u16, c.max(1) as u16))
                    .collect();
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.visits.is_empty() && !items.is_empty())
                    .ok_or_else(|| at("a show or each row after a visit row"))?;
                let slot = if f[0] == "show" {
                    &mut step.trade
                } else {
                    &mut step.gifts
                };
                if !slot.is_empty() {
                    return Err(at("a second show or each row"));
                }
                *slot = items;
            }
            ("gift", 2) => {
                let gifts = pairs(f[1], 'x')?;
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| s.visits.is_empty())
                    .ok_or_else(|| at("a gift after a step"))?;
                if gifts.is_empty() {
                    return Err(at("gift row"));
                }
                step.gifts
                    .extend(gifts.into_iter().map(|(i, c)| (i as u16, c.max(1) as u16)));
            }
            ("arrive", 3) | ("arrive", 4) | ("kills", 2) => {
                let arrive = f[0] == "arrive";
                let step = Step {
                    zone: if arrive { num(f[1], 65535)? as u16 } else { 0 },
                    target: String::new(),
                    event: if arrive {
                        opt(f[2], 65535)?.map(|v| v as u16)
                    } else {
                        None
                    },
                    trade: Vec::new(),
                    night: false,
                    monster: None,
                    params: {
                        let mut p = [0i32; 8];
                        if let Some(list) = f.get(3).filter(|_| arrive) {
                            for (slot, v) in p.iter_mut().zip(list.split(',')) {
                                *slot = v.parse().map_err(|_| at("parameter"))?;
                            }
                        }
                        p
                    },
                    gifts: Vec::new(),
                    rainbow: Vec::new(),
                    visits: Vec::new(),
                    fell: false,
                    needs_key: None,
                    worn: Vec::new(),
                    pay: 0,
                    arrive,
                    kills: if arrive {
                        0
                    } else {
                        num(f[1], 60000)?.max(1) as u16
                    },
                    dusk: false,
                    tally: None,
                    stone: false,
                    table: None,
                    myth: None,
                    carry: None,
                    either: Vec::new(),
                    amass: None,
                    party: None,
                    call: None,
                };
                let chain = out.last_mut().ok_or_else(|| at("a step before a quest"))?;
                // The first step begins the quest at a resident or point,
                // or by arriving in an area (never by a count of defeats).
                if chain.steps.is_empty() && !arrive {
                    return Err(at("first step"));
                }
                chain.steps.push(step);
            }
            ("dusk", 1) | ("stone", 1) => {
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| {
                        (!s.target.is_empty() || s.arrive) && s.monster.is_none() && !s.fell
                    })
                    .ok_or_else(|| {
                        at("dusk or stone after a step at a resident, point or arrival")
                    })?;
                if f[0] == "dusk" {
                    step.dusk = true;
                } else {
                    step.stone = true;
                }
            }
            ("tally", 3) => {
                let count = num(f[1], 255)? as u8;
                let quests: Vec<(u8, u16)> = pairs(f[2], ':')?
                    .into_iter()
                    .map(|(l, q)| (l as u8, q as u16))
                    .collect();
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() || s.arrive)
                    .ok_or_else(|| at("tally after a step at a resident, point or arrival"))?;
                if count == 0 || usize::from(count) > quests.len() || step.tally.is_some() {
                    return Err(at("tally row"));
                }
                step.tally = Some((count, quests));
            }
            ("begun", 2) => {
                let quests: Vec<(u8, u16)> = pairs(f[1], ':')?
                    .into_iter()
                    .map(|(l, q)| (l as u8, q as u16))
                    .collect();
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.begun.is_empty())
                    .ok_or_else(|| at("a begun row after its quest row"))?;
                if quests.is_empty() {
                    return Err(at("begun row"));
                }
                chain.begun = quests;
            }
            ("holds", 2) => {
                let key = num(f[1], u32::from(MAX_KEY_ITEM))? as u16;
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.holds.is_none())
                    .ok_or_else(|| at("a holds row after its quest row"))?;
                chain.holds = Some(key);
            }
            ("reached", 3) => {
                let (steps, quest) = (num(f[2], 200)? as u8, pairs(f[1], ':')?);
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.reached.is_none())
                    .ok_or_else(|| at("a reached row after its quest row"))?;
                let [(log, id)] = quest[..] else {
                    return Err(at("reached row"));
                };
                chain.reached = Some((log as u8, id as u16, steps));
            }
            ("wings", 3) => {
                let mission = num(f[1], 54)? as u8;
                let quest = match f[2] {
                    "-" => None,
                    q => Some(num(q, u32::from(crate::crystal_war::MAX_ID))? as u8),
                };
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.wings.is_none() && mission > 0)
                    .ok_or_else(|| at("a wings row after its quest row"))?;
                chain.wings = Some((mission, quest));
            }
            ("carry", 2) => {
                let to = crate::level99_areas::scene_point(f[1])
                    .ok_or_else(|| at("a scene point of level99-areas.tsv"))?;
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| s.carry.is_none() && s.visits.is_empty() && s.rainbow.is_empty())
                    .ok_or_else(|| at("carry after a step"))?;
                step.carry = Some(to);
            }
            ("either", 2) => {
                let sets = f[1]
                    .split(' ')
                    .map(|set| {
                        let (set, gift) = match set.split_once('>') {
                            Some((s, g)) => (s, Some(num(g, 65535)? as u16)),
                            None => (set, None),
                        };
                        let (set, event) = match set.split_once('@') {
                            Some((s, e)) => (s, Some(num(e, 65535)? as u16)),
                            None => (set, None),
                        };
                        let mut one = Either {
                            trade: Vec::new(),
                            pay: 0,
                            event,
                            gift,
                        };
                        for part in set.split('+') {
                            match part.strip_prefix("gil:") {
                                Some(g) => one.pay = num(g, crate::currency::MAX_GIL)?,
                                None => {
                                    let (i, c) = part.split_once('x').unwrap_or((part, "1"));
                                    let count = num(c, 65535)?.max(1) as u16;
                                    one.trade.push((num(i, 65535)? as u16, count));
                                }
                            }
                        }
                        Ok(one)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let step = out
                    .last_mut()
                    .filter(|c| c.steps.len() > 1)
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .filter(|s| s.trade.is_empty() && s.either.is_empty())
                    .filter(|_| sets.iter().all(|e| !e.trade.is_empty()))
                    .ok_or_else(|| at("either after a later step at a resident or point"))?;
                step.either = sets;
            }
            ("amass", 4) => {
                let amass = Amass {
                    wanted: num(f[1], 1_000_000)?,
                    event: num(f[2], 65535)? as u16,
                    items: pairs(f[3], ':')?
                        .into_iter()
                        .map(|(i, g)| (i as u16, g))
                        .collect(),
                };
                let step = out
                    .last_mut()
                    .filter(|c| c.steps.len() > 1)
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .filter(|s| s.trade.is_empty() && s.either.is_empty() && s.amass.is_none())
                    .filter(|_| amass.wanted > 0 && !amass.items.is_empty())
                    .ok_or_else(|| at("amass after a later step at a resident or point"))?;
                step.amass = Some(amass);
            }
            ("party", 3) => {
                let least = num(f[1], 6)? as u8;
                let level = opt(f[2], 99)?.map(|v| v as u8);
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .filter(|s| s.party.is_none() && least > 1)
                    .ok_or_else(|| at("party after a step at a resident or point"))?;
                step.party = Some((least, level));
            }
            ("instead", 2) => {
                let other = pairs(f[1], ':')?;
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.instead.is_none() && other.len() == 1)
                    .ok_or_else(|| at("an instead row after its quest row"))?;
                chain.instead = Some((other[0].0 as u8, other[0].1 as u16));
            }
            ("table", 2) => {
                let table = num(f[1], 65535)? as u16;
                let step = out
                    .last_mut()
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.event.is_some() && s.table.is_none())
                    .ok_or_else(|| at("table after a step at a resident or point with an event"))?;
                // The one second event table the engine reads: Whitegate's.
                if table != crate::aht_urhgan_events::SECOND_TABLE
                    || step.zone != crate::aht_urhgan_events::WHITEGATE
                {
                    return Err(at("table row"));
                }
                step.table = Some(table);
            }
            ("myth", 6) => {
                let n = |i: usize| num(f[i], 65535).map(|v| v as u16);
                let myth = Myth {
                    item: n(1)?,
                    short: [n(2)?, n(3)?, n(4)?],
                    waiting: n(5)?,
                };
                let step = out
                    .last_mut()
                    .filter(|c| c.steps.len() > 1)
                    .and_then(|c| c.steps.last_mut())
                    .filter(|s| !s.target.is_empty() && s.monster.is_none() && !s.fell)
                    .filter(|s| s.myth.is_none() && s.trade.is_empty())
                    .ok_or_else(|| at("myth after a later step at a resident or point"))?;
                // A Vigil weapon (`crate::weapon_points`).
                if crate::inventory::Item::decode(u32::from(myth.item))
                    .ok()
                    .and_then(crate::weapon_points::row)
                    .is_none()
                {
                    return Err(at("myth row"));
                }
                step.myth = Some(myth);
            }
            ("call", 8) => {
                let hunts = num(f[2], 10)? as usize;
                let (items, taken) = match f[3].strip_prefix("hold:") {
                    Some(held) => (held, false),
                    None => (f[3], true),
                };
                let trade: Vec<(u16, u16)> = pairs(items, 'x')?
                    .into_iter()
                    .map(|(i, c)| (i as u16, c as u16))
                    .collect();
                let again = match f[4] {
                    "again" => true,
                    "-" => false,
                    _ => return Err(at("call row")),
                };
                let line = match f[5].split_once('+') {
                    None if f[5] == "-" => None,
                    Some((n, offset)) if !f[6].is_empty() && f[6] != "-" => {
                        Some((num(n, 65535)?, f[6].to_string(), num(offset, 100)?))
                    }
                    _ => return Err(at("call row's line")),
                };
                let more: Vec<u32> = match f[7] {
                    "-" => Vec::new(),
                    ids => ids
                        .split(' ')
                        .map(|i| num(i, u32::MAX))
                        .collect::<Result<_, _>>()?,
                };
                let steps = out
                    .last_mut()
                    .map(|c| &mut c.steps)
                    .filter(|s| hunts > 0 && s.len() > hunts && !f[1].is_empty())
                    .ok_or_else(|| at("a call after its hunt rows"))?;
                let first = steps.len() - hunts;
                let zone = steps[first].zone;
                let mut foes: Vec<u32> = Vec::new();
                for s in &steps[first..] {
                    match s.monster {
                        Some(m) if s.zone == zone && s.call.is_none() => foes.push(m),
                        _ => return Err(at("a call after its hunt rows")),
                    }
                }
                foes.extend(more);
                if foes.len() > 16 {
                    return Err(at("call row"));
                }
                for (n, s) in steps[first..].iter_mut().enumerate() {
                    s.call = Some(Call {
                        target: f[1].replace('_', " "),
                        foes: foes[n..].to_vec(),
                        steps: hunts - n,
                        trade: trade.clone(),
                        taken,
                        again,
                        line: line.clone(),
                    });
                }
            }
            ("mythic", 2) => {
                let ws = num(f[1], 65535)? as u16;
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && c.mythic.is_none())
                    .ok_or_else(|| at("a mythic row after its quest row"))?;
                // A mythic weapon skill row.
                if crate::retail_weapon_skills::from_id(ws)
                    .and_then(crate::retail_weapon_skills::row)
                    .is_none_or(|r| r.gate != crate::retail_weapon_skills::Gate::Mythic)
                {
                    return Err(at("mythic row"));
                }
                chain.mythic = Some(ws);
            }
            ("promotion", 1) => {
                let chain = out
                    .last_mut()
                    .filter(|c| c.steps.is_empty() && !c.promotion)
                    .ok_or_else(|| at("a promotion row after its quest row"))?;
                // Its key item is a Wildcat Badge past Private First Class.
                if !chain
                    .key_item
                    .is_some_and(|k| crate::assault::BADGES[1..].contains(&k))
                {
                    return Err(at("promotion row"));
                }
                chain.promotion = true;
            }
            _ => return Err(at("a quest, step, hunt, arrive or kills row")),
        }
    }
    if out.last().is_some_and(|c| c.steps.is_empty()) {
        return Err("quest-chains.tsv: a quest without steps".into());
    }
    // A rewarded item is handed over at a resident or point, or on arriving.
    if out.iter().any(|c| {
        (c.item.is_some()
            && c.steps
                .last()
                .is_some_and(|s| s.monster.is_some() || s.kills > 0 || !s.visits.is_empty()))
            || (c.artifact.is_some()
                && c.steps
                    .last()
                    .is_some_and(|s| s.monster.is_some() || s.fell || s.kills > 0))
    }) {
        return Err("quest-chains.tsv: a rewarded item needs a last step at a resident".into());
    }
    for c in &out {
        let carried = |a: &(u8, u16)| {
            out.iter().any(|p| (p.log, p.id) == *a)
                || quest(a.0, a.1).is_some()
                || crate::abyssea::LEDGER_QUESTS.contains(a)
        };
        if !c.after.iter().all(carried)
            || !c.begun.iter().all(carried)
            || !c.reached.iter().all(|(l, q, steps)| {
                out.iter()
                    .any(|p| (p.log, p.id) == (*l, *q) && usize::from(*steps) < p.steps.len())
            })
            || !c
                .steps
                .iter()
                .filter_map(|s| s.tally.as_ref())
                .all(|(_, q)| q.iter().all(carried))
        {
            return Err(format!(
                "quest-chains.tsv: {} needs a quest not carried",
                c.name
            ));
        }
        // A mythic weapon skill is taught on its own job, with that job's
        // Vigil weapon.
        if let Some(ws) = c.mythic {
            let row = c.job.and_then(crate::weapon_points::for_job);
            if row.is_none_or(|r| {
                r.ws != ws
                    || !c
                        .steps
                        .iter()
                        .any(|s| s.myth.is_some_and(|m| m.item == r.item as u16))
            }) {
                return Err(format!(
                    "quest-chains.tsv: {} teaches another job's weapon skill",
                    c.name
                ));
            }
        }
        // A key item a step asks for is the reward of a carried quest.
        if c.steps
            .iter()
            .filter_map(|s| s.needs_key)
            .chain(c.holds)
            .any(|k| {
                !out.iter().any(|o| o.key_item == Some(k))
                    && !table().iter().any(|q| q.key_item == Some(k))
            })
        {
            return Err(format!(
                "quest-chains.tsv: {} needs a key item no carried quest rewards",
                c.name
            ));
        }
        // An item the engine has no item for is kept in the pouch: one
        // quest must reward it and another take it.
        let taken = |i: u16| {
            out.iter()
                .flat_map(|c| &c.steps)
                .flat_map(|s| s.trade.iter().chain(s.either.iter().flat_map(|e| &e.trade)))
                .any(|(t, _)| *t == i)
        };
        let given = |i: u16| {
            out.iter().any(|c| {
                c.item == Some(i) || c.steps.iter().flat_map(|s| &s.gifts).any(|(g, _)| *g == i)
            })
        };
        if c.steps
            .iter()
            .flat_map(|s| &s.gifts)
            .any(|(i, _)| !holdable(*i) && !taken(*i))
        {
            return Err(format!(
                "quest-chains.tsv: {} hands out an unknown item",
                c.name
            ));
        }
        if c.item.is_some_and(|i| !holdable(i) && !taken(i)) {
            return Err(format!(
                "quest-chains.tsv: {} rewards an unknown item",
                c.name
            ));
        }
        if c.steps
            .iter()
            .flat_map(|s| &s.either)
            .any(|e| e.gift.is_some_and(|i| !holdable(i)))
        {
            return Err(format!(
                "quest-chains.tsv: {} gives an unknown item",
                c.name
            ));
        }
        let asked = |s: &Step| -> Vec<u16> {
            s.trade
                .iter()
                .chain(s.either.iter().flat_map(|e| &e.trade))
                .map(|(i, _)| *i)
                .chain(s.amass.iter().flat_map(|a| &a.items).map(|(i, _)| *i))
                .chain(s.call.iter().flat_map(|c| &c.trade).map(|(i, _)| *i))
                .collect()
        };
        if c.steps.iter().flat_map(asked).any(|i| {
            let i = &i;
            !holdable(*i)
                && !given(*i)
                && !crate::field_drops::yields(*i)
                && !crate::fishing::creel_item(*i)
        }) {
            return Err(format!(
                "quest-chains.tsv: {} takes an unknown item",
                c.name
            ));
        }
    }
    Ok(out)
}

/// The quests of several steps.
pub fn chains() -> &'static [Chain] {
    static TABLE: OnceLock<Vec<Chain>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let t = parse_chains(CHAIN_SOURCE).expect("content/lsb/quest-chains.tsv");
        assert!(
            t.iter()
                .all(|c| quest(c.log, c.id).is_none() && weapon_skill_quest(c.log, c.id).is_none()),
            "a quest in two quest tables"
        );
        t
    })
}

pub fn chain(log: u8, id: u16) -> Option<&'static Chain> {
    chains().iter().find(|c| (c.log, c.id) == (log, id))
}

/// The key items quests lend on their way.
pub const QUEST_KEY_SOURCE: &str = include_str!("../content/lsb/quest-key-items.tsv");

/// The key items one quest of several steps hands over and takes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lent {
    pub log: u8,
    pub id: u16,
    /// What each step does, in order.
    pub rows: Vec<LentRow>,
}
/// One key item a quest gives or takes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LentRow {
    /// The step that does it, and which visit of it when the step is a round.
    pub step: u8,
    pub visit: Option<u8>,
    pub gives: bool,
    pub key: u16,
}
impl Lent {
    /// What a character holds of it after `done` steps, with the visits
    /// `seen` of the round under way: each key item its rows named, and
    /// whether they left it with the character.
    fn after(&self, done: usize, seen: u32) -> Vec<(u16, bool)> {
        let mut out: Vec<(u16, bool)> = Vec::new();
        for r in &self.rows {
            let step = usize::from(r.step);
            if step < done || (step == done && r.visit.is_some_and(|v| seen >> v & 1 == 1)) {
                match out.iter_mut().find(|(k, _)| *k == r.key) {
                    Some(last) => last.1 = r.gives,
                    None => out.push((r.key, r.gives)),
                }
            }
        }
        out
    }
    fn gives(&self, key: u16) -> bool {
        self.rows.iter().any(|r| r.gives && r.key == key)
    }
}

fn parse_lent(source: &str) -> Result<Vec<Lent>, String> {
    let mut out: Vec<Lent> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("quest-key-items.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let [log, id, step, verb, key] = f[..] else {
            return Err(bad("five columns"));
        };
        let (Ok(log), Ok(id)) = (log.parse::<u8>(), id.parse::<u16>()) else {
            return Err(bad("quest"));
        };
        let chain = chain(log, id).ok_or_else(|| bad("no such quest of several steps"))?;
        let last = chain.steps.len() as u8 - 1;
        // "3" is a step, "3.1" a visit of a step that is a round.
        let (step, visit) = match step.split_once('.') {
            Some((s, v)) => (s, Some(v)),
            None => (step, None),
        };
        let step = match step {
            "end" => last,
            s => s
                .parse()
                .ok()
                .filter(|s| *s <= last)
                .ok_or_else(|| bad("step"))?,
        };
        let visit = visit
            .map(|v| {
                v.parse()
                    .ok()
                    .filter(|v: &u8| usize::from(*v) < chain.steps[usize::from(step)].visits.len())
                    .ok_or_else(|| bad("visit"))
            })
            .transpose()?;
        let gives = match verb {
            "gain" => true,
            "lose" => false,
            _ => return Err(bad("gain or lose")),
        };
        let key = key
            .parse()
            .ok()
            .filter(|k| *k <= MAX_KEY_ITEM)
            .ok_or_else(|| bad("key item"))?;
        if out.last().is_none_or(|l| (l.log, l.id) != (log, id)) {
            if out.iter().any(|l| (l.log, l.id) == (log, id)) {
                return Err(bad("a quest's rows stand apart"));
            }
            out.push(Lent {
                log,
                id,
                rows: Vec::new(),
            });
        }
        let rows = &mut out.last_mut().expect("just pushed").rows;
        if rows.last().is_some_and(|r| r.step > step) {
            return Err(bad("steps out of order"));
        }
        rows.push(LentRow {
            step,
            visit,
            gives,
            key,
        });
    }
    Ok(out)
}

pub fn lent() -> &'static [Lent] {
    static TABLE: OnceLock<Vec<Lent>> = OnceLock::new();
    TABLE.get_or_init(|| parse_lent(QUEST_KEY_SOURCE).expect("content/lsb/quest-key-items.tsv"))
}

impl Chain {
    /// A minimal quest: only an accepting scene and an item trade at the
    /// same resident. At most two steps, every one at one target, the last
    /// handing over items or gil, and none of them a fight, a defeat count,
    /// an arrival, a weather tour, a worn, held or Vigil weapon condition, a
    /// tally or a time window; the quest hands out no artifact piece and
    /// teaches no weapon skill. The project counts these with the carried
    /// quests (its own policy), but [`counts`] reports them apart.
    pub fn minimal(&self) -> bool {
        let Some(last) = self.steps.last() else {
            return false;
        };
        self.steps.len() <= 2
            && self
                .steps
                .iter()
                .all(|s| (s.zone, s.target.as_str()) == (last.zone, last.target.as_str()))
            && (!last.trade.is_empty() || last.pay > 0)
            && self.steps.iter().all(|s| {
                s.monster.is_none()
                    && !s.fell
                    && !s.arrive
                    && s.kills == 0
                    && s.rainbow.is_empty()
                    && s.visits.is_empty()
                    && s.either.is_empty()
                    && s.amass.is_none()
                    && s.party.is_none()
                    && s.needs_key.is_none()
                    && s.worn.is_empty()
                    && !s.night
                    && !s.dusk
                    && s.tally.is_none()
                    && !s.stone
                    && s.myth.is_none()
            })
            && self.artifact.is_none()
            && self.mythic.is_none()
            && !self.promotion
    }
}

/// The ten carried Abyssea quests that cannot be completed yet
/// (docs/STATUS.md, Story), as `quest-chains.tsv` names them: [`counts`]
/// leaves them out, as it leaves out the eight Assault promotion tests (a
/// rank, not a quest of the log).
pub const WAITING_ABYSSEA: [&str; 10] = [
    "Megadrile Menace",
    "The Beast of Bastore",
    "A Delectable Demon",
    "A Man-eating Mite",
    "The Forbidden Frontier",
    "Scars of Abyssea",
    "Heroes of Abyssea",
    "Champions of Abyssea",
    "A Sea Dogs Summons",
    "Death and Rebirth",
];

/// The quest count docs/STATUS.md reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    /// Quests carried through more than an accepting scene and a trade at
    /// one resident.
    pub full: usize,
    /// Quests that are only an accepting scene and an item trade at one
    /// resident: every `quests.tsv` quest and the chains
    /// [`Chain::minimal`] picks.
    pub minimal: usize,
}

/// The carried quests counted (every quest of `quests.tsv`,
/// `quest-chains.tsv` and `weapon-skill-quests.tsv` but the promotion tests
/// and [`WAITING_ABYSSEA`]), split into full and minimal ones.
pub fn counts() -> Counts {
    let chains = chains()
        .iter()
        .filter(|c| !c.promotion && !WAITING_ABYSSEA.contains(&c.name.as_str()));
    let (minimal, full): (Vec<&Chain>, Vec<&Chain>) = chains.partition(|c| c.minimal());
    Counts {
        full: full.len() + weapon_skill_quests().len(),
        minimal: minimal.len() + table().len(),
    }
}

/// The colours of the rainbow step: the six elements' weathers and clear
/// skies.
pub const RAINBOW: u8 = 7;

/// The rainbow colour of weather id `weather` (`crate::zone_weather`): its
/// element's (fire, ice, wind, earth, thunder, water), 6 under clear or
/// sunny skies, none under clouds, mist, light or dark.
pub fn colour(weather: u8) -> Option<u8> {
    match crate::zone_weather::TAGS.get(usize::from(weather))? {
        b"fine" | b"suny" => Some(6),
        _ => crate::zone_weather::element(weather).filter(|e| *e < 6),
    }
}

/// The items residents' lines and the quests' events name through their
/// parameters (the events cache keeps their owned names): the parameters
/// that are item numbers (256 and up; smaller values are counts and
/// options), and what the quests take, hand out and pay with.
pub fn message_items() -> Vec<u32> {
    let steps = || chains().iter().flat_map(|c| &c.steps);
    let handed = steps()
        .flat_map(|s| s.trade.iter().chain(&s.gifts))
        .map(|(item, _)| *item)
        .chain(chains().iter().filter_map(|c| c.item))
        .chain(crate::support_job::ITEMS.map(|i| i as u16))
        .map(u32::from);
    let mut out: Vec<u32> = steps()
        .flat_map(|s| s.params)
        .filter_map(|p| u32::try_from(p).ok())
        .chain(handed)
        .filter(|p| (256..65536).contains(p))
        .chain(crate::lsb_talk::message_items())
        // The guild masters' rank test items (some under 256).
        .chain(crate::crafting::test_items().map(u32::from))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The quest that opens advanced job `job` (retail number) in the
/// original.
pub fn job_quest(job: u8) -> Option<&'static Chain> {
    chains().iter().find(|c| c.unlocks == Some(job))
}

/// Whether Vana'diel minute-of-day `minute` is night for a step (21:30 to
/// 5:40, LandSandBoat's Save My Son).
/// 18:00 to 5:00 Vana'diel time (`minute` of the day): LandSandBoat's
/// Abyssea scripts' `VanadielHour() >= 18 or < 5`.
pub fn dusk(minute: u32) -> bool {
    let minute = minute % 1440;
    !(5 * 60..18 * 60).contains(&minute)
}

pub fn night(minute: u32) -> bool {
    !(5 * 60 + 40 + 1..=21 * 60 + 30).contains(&(minute % 1440))
}

/// Whether the engine can complete this quest.
pub fn completes(log: u8, id: u16) -> bool {
    quest(log, id).is_some() || weapon_skill_quest(log, id).is_some() || chain(log, id).is_some()
}

/// The name of the carried quest of a battle log id.
pub fn name_by_code(code: u32) -> Option<&'static str> {
    if code & 0xff00_0000 != CODE {
        return None;
    }
    let (log, id) = (((code >> 16) & 0xff) as u8, (code & 0xffff) as u16);
    quest(log, id)
        .map(|q| q.name.as_str())
        .or_else(|| weapon_skill_quest(log, id).map(|q| q.name.as_str()))
        .or_else(|| chain(log, id).map(|q| q.name.as_str()))
}

/// The carried trade quest of a battle log id.
pub fn by_code(code: u32) -> Option<&'static Quest> {
    if code & 0xff00_0000 != CODE {
        return None;
    }
    quest(((code >> 16) & 0xff) as u8, (code & 0xffff) as u16)
}

pub fn parse(source: &str) -> Result<Vec<Quest>, String> {
    let mut out: Vec<Quest> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |what: &str| format!("quests.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 21 {
            return Err(at("21 columns"));
        }
        let num = |s: &str| s.parse::<u32>().map_err(|_| at("number"));
        let opt = |s: &str| -> Result<Option<u32>, String> {
            if s == "-" {
                Ok(None)
            } else {
                num(s).map(Some)
            }
        };
        let small = |v: u32, max: u32| {
            if v <= max {
                Ok(v)
            } else {
                Err(at("range"))
            }
        };
        let pairs = |s: &str, sep: char| -> Result<Vec<(u32, u32)>, String> {
            if s == "-" {
                return Ok(Vec::new());
            }
            s.split(' ')
                .map(|p| {
                    let (a, b) = p.split_once(sep).ok_or_else(|| at("pair"))?;
                    Ok((num(a)?, num(b)?))
                })
                .collect()
        };
        let log = small(num(f[0])?, LOGS as u32 - 1)? as u8;
        let id = small(num(f[1])?, QUESTS as u32 - 1)? as u16;
        let name = |s: &str| {
            if s.is_empty() || s.contains(' ') {
                Err(at("NPC name"))
            } else {
                Ok(s.replace('_', " "))
            }
        };
        let fame = pairs(f[9], ':')?;
        if fame.len() > 1 {
            return Err(at("one fame condition"));
        }
        let fame = match fame.first() {
            Some(&(a, l)) => Some((small(a, AREAS as u32 - 1)? as u8, small(l, 9)? as u8)),
            None => None,
        };
        let trade = pairs(f[11], 'x')?
            .into_iter()
            .map(|(i, c)| Ok((small(i, 65535)? as u16, small(c, 99)?.max(1) as u16)))
            .collect::<Result<Vec<_>, String>>()?;
        if trade.is_empty() || f[2].is_empty() {
            return Err(at("a name and a trade"));
        }
        let (fame_first, fame_points) = match f[15].split_once('/') {
            Some((first, again)) => (Some(small(num(first)?, 1000)? as u16), again),
            None => (None, f[15]),
        };
        let fame_gain = match opt(f[14])? {
            Some(a) => Some((
                small(a, AREAS as u32 - 1)? as u8,
                small(num(fame_points)?, 1000)? as u16,
            )),
            None => None,
        };
        // "~3:6" asks for a quest accepted or completed, "3:6" for one
        // completed.
        let quests = |begun: bool| -> Result<Vec<(u8, u16)>, String> {
            f[20]
                .split(' ')
                .filter(|q| *q != "-" && q.starts_with('~') == begun)
                .map(|q| {
                    let (l, q) = q
                        .trim_start_matches('~')
                        .split_once(':')
                        .ok_or_else(|| at("pair"))?;
                    Ok((
                        small(num(l)?, LOGS as u32 - 1)? as u8,
                        small(num(q)?, QUESTS as u32 - 1)? as u16,
                    ))
                })
                .collect()
        };
        let key_item = match opt(f[19])? {
            Some(k) => Some(small(k, u32::from(MAX_KEY_ITEM))? as u16),
            None => None,
        };
        let quest = Quest {
            log,
            id,
            name: f[2].to_string(),
            begin: (
                small(num(f[3])?, 65535)? as u16,
                name(f[4])?,
                small(num(f[5])?, 65535)? as u16,
            ),
            end: (
                small(num(f[6])?, 65535)? as u16,
                name(f[7])?,
                small(num(f[8])?, 65535)? as u16,
            ),
            fame,
            level: small(num(f[10])?, 99)? as u8,
            trade,
            repeatable: match f[12] {
                "0" => false,
                "1" => true,
                _ => return Err(at("repeatable")),
            },
            gil: small(num(f[13])?, crate::currency::MAX_GIL)?,
            fame_gain,
            exp: num(f[16])?,
            title: opt(f[17])?
                .map(|t| small(t, 65535).map(|t| t as u16))
                .transpose()?,
            item: opt(f[18])?
                .map(|t| small(t, 65535).map(|t| t as u16))
                .transpose()?,
            key_item,
            after: quests(false)?,
            begun: quests(true)?,
            fame_first,
        };
        if out
            .last()
            .is_some_and(|p| (p.log, p.id) >= (quest.log, quest.id))
        {
            return Err(at("rows in log and id order"));
        }
        out.push(quest);
    }
    for q in &out {
        if q.after
            .iter()
            .any(|a| !out.iter().any(|p| (p.log, p.id) == *a))
        {
            return Err(format!("quests.tsv: {} needs a quest not carried", q.name));
        }
        // A rewarded item must be one the engine can hand over.
        if q.item.is_some_and(|i| !holdable(i)) {
            return Err(format!("quests.tsv: {} rewards an unknown item", q.name));
        }
    }
    Ok(out)
}

/// The carried quests, in log and id order.
pub fn table() -> &'static [Quest] {
    static TABLE: OnceLock<Vec<Quest>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/quests.tsv"))
}

pub fn quest(log: u8, id: u16) -> Option<&'static Quest> {
    let t = table();
    t.binary_search_by_key(&(log, id), |q| (q.log, q.id))
        .ok()
        .map(|i| &t[i])
}

/// Every item id a carried quest's step takes (`quest-chains.tsv` steps and
/// `quests.tsv` trades), in no order.
pub fn traded_items() -> &'static std::collections::HashSet<u16> {
    static SET: OnceLock<std::collections::HashSet<u16>> = OnceLock::new();
    SET.get_or_init(|| {
        chains()
            .iter()
            .flat_map(|c| &c.steps)
            .flat_map(|s| &s.trade)
            .map(|(i, _)| *i)
            .chain(table().iter().flat_map(|q| &q.trade).map(|(i, _)| *i))
            .collect()
    })
}

/// Every item id a carried quest hands over (a reward or a gift).
pub fn given_items() -> &'static std::collections::HashSet<u16> {
    static SET: OnceLock<std::collections::HashSet<u16>> = OnceLock::new();
    SET.get_or_init(|| {
        chains()
            .iter()
            .flat_map(|c| {
                c.item
                    .into_iter()
                    .chain(c.steps.iter().flat_map(|s| s.gifts.iter().map(|(i, _)| *i)))
                    .chain(
                        c.steps
                            .iter()
                            .flat_map(|s| s.either.iter().filter_map(|e| e.gift)),
                    )
            })
            .chain(table().iter().filter_map(|q| q.item))
            .collect()
    })
}

/// Whether `item` is kept in the pouch: a carried quest takes it (or
/// hands it on) and the engine has no item for it. A quest of several
/// steps may take one a field monster drops (`field_drops::yields`).
/// A fishing item is never a pouch item: the creel keeps it (`re878`).
pub fn pouch_item(item: u16) -> bool {
    !holdable(item)
        && !crate::fishing::creel_item(item)
        && (table()
            .iter()
            .any(|q| q.trade.iter().any(|(i, _)| *i == item))
            || chains().iter().any(|c| {
                c.item == Some(item)
                    || c.steps.iter().any(|s| {
                        s.gifts.iter().any(|(g, _)| *g == item)
                            || s.trade.iter().any(|(t, _)| *t == item)
                    })
            }))
}

/// Whether the engine has an item for `item` (the bag's or the satchel's).
fn holdable(item: u16) -> bool {
    crate::crafting::item(item).is_some()
        || crate::inventory::Item::decode(u32::from(item)).is_ok()
        // The creel (Indomitable Spirit's Ebisu Fishing Rod).
        || crate::fishing::creel_item(item)
}

/// The names of the pouch items and quest key items (data only).
pub const NAMES: &str = include_str!("../content/lsb/quest-names.tsv");

fn names() -> &'static [(bool, u16, &'static str)] {
    static TABLE: OnceLock<Vec<(bool, u16, &'static str)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        NAMES
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert!(
                    f.len() == 3 && matches!(f[0], "item" | "key"),
                    "quest-names.tsv"
                );
                (f[0] == "key", f[1].parse().expect("quest-names.tsv"), f[2])
            })
            .collect()
    })
}

/// The name of a traded or rewarded item.
pub fn item_name(item: u16) -> String {
    names()
        .iter()
        .find(|(key, id, _)| !key && *id == item)
        .map_or_else(|| crate::crafting::item_name(item), |n| n.2.to_string())
}

/// The name of a quest key item.
pub fn key_item_name(key: u16) -> String {
    names()
        .iter()
        .find(|(k, id, _)| *k && *id == key)
        .map_or_else(|| format!("key item {key}"), |n| n.2.to_string())
}

/// The fame areas with a name in the journal.
pub const FAME_AREAS: [(u8, &str); 6] = [
    (0, "San d'Oria"),
    (1, "Bastok"),
    (2, "Windurst"),
    (3, "Jeuno"),
    (4, "Selbina and Rabao"),
    (5, "Norg"),
];

/// One page of the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The quest it tells of (log, id); none for the Fame page.
    pub key: Option<(u8, u16)>,
    pub title: String,
    pub body: String,
}

/// The point `name` of `zone` as a task names it: "the ??? in Korroloka
/// Tunnel (map 5, K-8)".
fn point_words(zone: u16, name: &str) -> String {
    let area = crate::warp_network::area_name(zone).unwrap_or("its area");
    let point = points().iter().find(|p| p.zone == zone && p.name == name);
    let shown = point.map_or(name, |p| p.shown.as_str());
    let place = point.and_then(|p| {
        let at = glam::Vec3::new(p.at[0], -p.at[1], p.at[2]);
        crate::map_grid::about(zone, at)
    });
    match place {
        Some(place) => format!("the {shown} in {area} ({place})"),
        None => format!("the {shown} in {area}"),
    }
}

/// What a step whose monsters are called asks for now.
fn call_task(step: &Step, call: &Call, count: u32, held: &impl Fn(u16) -> u16) -> String {
    let point = point_words(step.zone, &call.target);
    if call.won(count) {
        return format!("examine {point} again");
    }
    let mut names: Vec<(String, usize)> = Vec::new();
    for (n, foe) in call.foes.iter().enumerate() {
        if call.fell(count, n) {
            continue;
        }
        let name = crate::quest_spawns::spawn(*foe)
            .map_or_else(|| step.target.clone(), |s| s.name.clone());
        match names.iter_mut().find(|(k, _)| *k == name) {
            Some((_, c)) => *c += 1,
            None => names.push((name, 1)),
        }
    }
    let foes = names
        .iter()
        .map(|(name, n)| match n {
            1 => name.clone(),
            n => format!("{name} x{n}"),
        })
        .collect::<Vec<_>>()
        .join(", ");
    if call.called(count) {
        return format!("defeat {foes} at {point}");
    }
    let wants: Vec<String> = call
        .trade
        .iter()
        .filter(|_| !call.paid(count))
        .map(|(i, c)| format!("{} {} / {c}", item_name(*i), held(*i).min(*c)))
        .collect();
    let with = if wants.is_empty() {
        String::new()
    } else {
        format!(", with {}", wants.join(", "))
    };
    format!("examine {point}{with}, which calls {foes}")
}

/// The line LandSandBoat quotes for message `message` of point `actor`'s
/// call, and its offset (`crate::lsb_talk::quote`).
pub fn call_quote(actor: u32, message: u32) -> Option<(&'static str, u32)> {
    let point = points().iter().find(|p| p.id == actor)?;
    chains()
        .iter()
        .flat_map(|c| &c.steps)
        .filter(|s| s.zone == point.zone)
        .filter_map(|s| s.call.as_ref())
        .filter(|c| c.target == point.name)
        .filter_map(|c| c.line.as_ref())
        .find(|(m, _, _)| *m == message)
        .map(|(_, quote, offset)| (quote.as_str(), *offset))
}

/// Every quest the journal can list (log, id): the handed-over ones, those
/// of several steps and the weapon skill trials.
#[cfg(test)]
pub(crate) fn table_keys() -> Vec<(u8, u16)> {
    let mut out: Vec<(u8, u16)> = table().iter().map(|q| (q.log, q.id)).collect();
    out.extend(chains().iter().map(|c| (c.log, c.id)));
    out.extend(weapon_skill_quests().iter().map(|q| (q.log, q.id)));
    out
}

/// The journal's pages: fame and key items, then each begun quest. `held`
/// counts a craft item in the bag or satchel.
pub fn pages(ledger: &Ledger, held: impl Fn(u16) -> u16) -> Vec<Page> {
    let mut out = Vec::new();
    let hunts: Vec<&WeaponSkillQuest> = weapon_skill_quests()
        .iter()
        .filter(|q| ledger.status(q.log, q.id) != Status::Available)
        .collect();
    let begun: Vec<&Quest> = table()
        .iter()
        .filter(|q| ledger.status(q.log, q.id) != Status::Available)
        .collect();
    if ledger.is_default() {
        return out;
    }
    let mut body = FAME_AREAS
        .iter()
        .map(|(a, name)| format!("{name}: level {}", ledger.fame_level(*a)))
        .collect::<Vec<_>>()
        .join("\n");
    let keys: Vec<String> = ledger.keys().map(key_item_name).collect();
    if !keys.is_empty() {
        body.push_str(&format!("\n\nKey items: {}", keys.join(", ")));
    }
    out.push(Page {
        key: None,
        title: "Fame".to_string(),
        body,
    });
    for q in begun {
        let done = ledger.status(q.log, q.id) == Status::Completed;
        let mut body = if done && !q.repeatable {
            "Completed".to_string()
        } else {
            let wants = q
                .trade
                .iter()
                .map(|(i, c)| {
                    let have = if pouch_item(*i) {
                        ledger.pouch(*i)
                    } else {
                        held(*i)
                    };
                    format!("{} {} / {c}", item_name(*i), have.min(*c))
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{}\n\nBring {} in {}: {wants}. E talks and hands them over.",
                if done {
                    "Completed; can be repeated"
                } else {
                    "Active"
                },
                q.end.1,
                crate::warp_network::area_name(q.end.0).unwrap_or("its area"),
            )
        };
        if !done || q.repeatable {
            let mut rewards = Vec::new();
            if q.gil > 0 {
                rewards.push(format!("{} gil", q.gil));
            }
            if let Some(i) = q.item.filter(|_| !done) {
                rewards.push(item_name(i));
            }
            if let Some(k) = q.key_item.filter(|_| !done) {
                rewards.push(key_item_name(k));
            }
            if !rewards.is_empty() {
                body.push_str(&format!(" Reward: {}.", rewards.join(", ")));
            }
        }
        out.push(Page {
            key: Some((q.log, q.id)),
            title: q.name.clone(),
            body,
        });
    }
    for c in chains()
        .iter()
        .filter(|c| ledger.status(c.log, c.id) != Status::Available)
    {
        let body = match ledger.status(c.log, c.id) {
            Status::Accepted => match c.steps.get(ledger.steps_done(c)) {
                Some(step) => {
                    let shown = points()
                        .iter()
                        .find(|p| p.zone == step.zone && p.name == step.target)
                        .map_or(step.target.as_str(), |p| p.shown.as_str());
                    let mut body = format!(
                        "Active\n\nNext: {shown} in {}",
                        crate::warp_network::area_name(step.zone).unwrap_or("its area"),
                    );
                    if step.arrive {
                        body = format!(
                            "Active\n\nNext: go to {}",
                            crate::warp_network::area_name(step.zone).unwrap_or("its area"),
                        );
                    }
                    if !step.rainbow.is_empty() {
                        body = format!(
                            "Active\n\nNext: carry {} into the fields under every weather: {} / {} colours seen",
                            step.trade.first().map_or_else(String::new, |(i, _)| item_name(*i)),
                            ledger.count(c).count_ones(),
                            RAINBOW
                        );
                    }
                    if !step.visits.is_empty() {
                        let seen = ledger.count(c);
                        let left: Vec<String> = step
                            .visits
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| seen >> i & 1 == 0)
                            .map(|(_, v)| {
                                let area =
                                    crate::warp_network::area_name(v.zone).unwrap_or("its area");
                                format!("{} in {area}", v.shown())
                            })
                            .collect();
                        body = format!(
                            "Active\n\nNext: in any order, {} / {} done; still {}",
                            step.visits.len() - left.len(),
                            step.visits.len(),
                            left.join(", ")
                        );
                    }
                    if step.kills > 0 {
                        body = format!(
                            "Active\n\nNext: defeat monsters: {} / {}",
                            ledger.count(c).min(u32::from(step.kills)),
                            step.kills
                        );
                    }
                    if step.monster.is_some() || step.fell {
                        body = format!(
                            "Active\n\nNext: defeat {shown} in {}",
                            crate::warp_network::area_name(step.zone).unwrap_or("its area"),
                        );
                    }
                    if let Some(call) = &step.call {
                        body = format!(
                            "Active\n\nNext: {}",
                            call_task(step, call, ledger.count(c), &held)
                        );
                    }
                    if step.night {
                        body.push_str(", at night");
                    }
                    if let Some(key) = step.needs_key {
                        body.push_str(&format!(", holding {}", key_item_name(key)));
                    }
                    if step.pay > 0 {
                        body.push_str(&format!(", with {} gil", step.pay));
                    }
                    for item in &step.worn {
                        body.push_str(&format!(", wearing {}", item_name(*item)));
                    }
                    for (item, count) in &step.trade {
                        body.push_str(&format!(
                            ", with {} {} / {count}",
                            item_name(*item),
                            held(*item).min(*count)
                        ));
                    }
                    if let Some((least, level)) = step.party {
                        body.push_str(&format!(
                            ", in a party of {least} or more (alter egos count)"
                        ));
                        if let Some(level) = level {
                            body.push_str(&format!(", at level {level} or below"));
                        }
                    }
                    if !step.either.is_empty() {
                        let sets: Vec<String> = step
                            .either
                            .iter()
                            .map(|e| {
                                let mut parts: Vec<String> = e
                                    .trade
                                    .iter()
                                    .map(|(i, n)| match n {
                                        1 => item_name(*i),
                                        n => format!("{n} {}", item_name(*i)),
                                    })
                                    .collect();
                                if e.pay > 0 {
                                    parts.push(format!("{} gil", e.pay));
                                }
                                parts.join(" + ")
                            })
                            .collect();
                        body.push_str(&format!(", and trade one of: {}", sets.join("; ")));
                    }
                    if let Some(a) = &step.amass {
                        let names: Vec<String> =
                            a.items.iter().map(|(i, _)| item_name(*i)).collect();
                        body.push_str(&format!(
                            ", and trade {}: {} / {} handed over",
                            names.join(" and "),
                            ledger.count(c).min(a.wanted),
                            a.wanted
                        ));
                    }
                    body.push('.');
                    body
                }
                None => "Active".to_string(),
            },
            _ => "Completed".to_string(),
        };
        out.push(Page {
            key: Some((c.log, c.id)),
            title: c.name.clone(),
            body,
        });
    }
    for q in hunts {
        let giver = format!(
            "{} in {}",
            q.npc,
            crate::warp_network::area_name(q.zone).unwrap_or("its area")
        );
        let body = if ledger.status(q.log, q.id) == Status::Completed {
            "Completed".to_string()
        } else if ledger.has_key(ANNALS_OF_TRUTH) {
            format!("Active\n\nYou hold the Annals of Truth. Return to {giver}.")
        } else {
            let (name, zone) = crate::quest_spawns::spawn(q.monster)
                .map_or(("its keeper", 0), |s| (s.name.as_str(), s.zone));
            format!(
                "Active\n\nThe Map to the Annals of Truth leads to {}: defeat {name} there for the Annals, then return to {giver}.",
                crate::warp_network::area_name(zone).unwrap_or("a dungeon"),
            )
        };
        out.push(Page {
            key: Some((q.log, q.id)),
            title: q.name.clone(),
            body,
        });
    }
    out
}

/// The character's quest ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ledger {
    status: [u8; STATUS_BYTES],
    fame: [u16; POOLS],
    keys: [u8; KEY_BYTES],
    pouch: [(u16, u16); POUCH],
    /// The step each quest of several steps under way has reached
    /// (log << 8 | id, steps done; 0 steps: a free slot).
    chains: [(u16, u8); CHAINS],
    /// The count of the step each such quest is on (a step of defeats).
    counts: [u32; CHAINS],
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            status: [0; STATUS_BYTES],
            fame: [0; POOLS],
            keys: [0; KEY_BYTES],
            pouch: [(0, 0); POUCH],
            chains: [(0, 0); CHAINS],
            counts: [0; CHAINS],
        }
    }
}

/// The pools an area's fame reads (each with its divisor) and the pools a
/// gain there goes to.
fn pools(area: u8) -> (&'static [usize], u16, &'static [usize]) {
    match area {
        0..=2 => {
            const P: [[usize; 1]; 3] = [[0], [1], [2]];
            (&P[area as usize], 1, &P[area as usize])
        }
        3 => (&[0, 1, 2], 3, &[4]),
        4 => (&[0, 1], 2, &[0, 1]),
        5 => (&[3], 1, &[3]),
        6..=14 => {
            const P: [[usize; 1]; 9] = [[5], [6], [7], [8], [9], [10], [11], [12], [13]];
            (&P[area as usize - 6], 1, &P[area as usize - 6])
        }
        _ => (&[14], 1, &[14]),
    }
}

impl Ledger {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn status(&self, log: u8, id: u16) -> Status {
        let (log, id) = (usize::from(log), usize::from(id));
        if log >= LOGS || id >= QUESTS {
            return Status::Available;
        }
        let bit = (log * QUESTS + id) * 2;
        match self.status[bit / 8] >> (bit % 8) & 3 {
            1 => Status::Accepted,
            2 => Status::Completed,
            _ => Status::Available,
        }
    }
    fn set_status(&mut self, log: u8, id: u16, status: Status) {
        let bit = (usize::from(log) * QUESTS + usize::from(id)) * 2;
        let byte = &mut self.status[bit / 8];
        *byte = *byte & !(3 << (bit % 8)) | (status as u8) << (bit % 8);
    }
    /// The fame points of LandSandBoat fame area `area`.
    pub fn fame_points(&self, area: u8) -> u16 {
        if usize::from(area) >= AREAS {
            return 0;
        }
        let (read, divisor, _) = pools(area);
        let sum: u32 = read.iter().map(|p| u32::from(self.fame[*p])).sum();
        let own = if area == 3 {
            u32::from(self.fame[4])
        } else {
            0
        };
        (own + sum / u32::from(divisor)).min(u32::from(u16::MAX)) as u16
    }
    /// The fame level (1-9) of `area`.
    pub fn fame_level(&self, area: u8) -> u8 {
        let points = self.fame_points(area);
        1 + FAME_LEVELS.iter().filter(|t| points >= **t).count() as u8
    }
    pub fn add_fame(&mut self, area: u8, points: u16) {
        if usize::from(area) >= AREAS {
            return;
        }
        for p in pools(area).2 {
            self.fame[*p] = self.fame[*p].saturating_add(points).min(MAX_FAME);
        }
    }
    pub fn has_key(&self, key: u16) -> bool {
        key <= MAX_KEY_ITEM && self.keys[usize::from(key / 8)] >> (key % 8) & 1 == 1
    }
    fn grant_key(&mut self, key: u16) {
        if key <= MAX_KEY_ITEM {
            self.keys[usize::from(key / 8)] |= 1 << (key % 8);
        }
    }
    /// Whether Unlocking a Myth has taught mythic weapon skill `ws` (the
    /// retail id) to job `job` (retail number): its quest is completed.
    pub fn mythic_learned(&self, ws: u16, job: u8) -> bool {
        chains().iter().any(|c| {
            c.mythic == Some(ws)
                && c.job == Some(job)
                && self.status(c.log, c.id) == Status::Completed
        })
    }
    /// How many steps of `chain` are done (0: not begun, or completed).
    pub fn steps_done(&self, chain: &Chain) -> usize {
        self.chains
            .iter()
            .find(|(k, s)| *s > 0 && *k == chain.key())
            .map_or(0, |(_, s)| usize::from(*s))
    }
    /// The step of `chain` that is next, if the quest can go on: its first
    /// step while it can begin (`level`: the main job's), a later one while
    /// it is under way.
    pub fn next_step(&self, chain: &'static Chain, level: u8) -> Option<&'static Step> {
        match self.status(chain.log, chain.id) {
            Status::Completed => None,
            Status::Accepted => chain.steps.get(self.steps_done(chain)),
            Status::Available => {
                let open = level >= chain.level
                    && chain
                        .fame
                        .iter()
                        .chain(&chain.more_fame)
                        .all(|(area, needed)| self.fame_level(*area) >= *needed)
                    && chain.holds.is_none_or(|k| self.has_key(k))
                    && chain.reached.is_none_or(|(l, q, steps)| {
                        match (self.status(l, q), crate::quest_log::chain(l, q)) {
                            (Status::Completed, _) => true,
                            (Status::Accepted, Some(c)) => self.steps_done(c) >= usize::from(steps),
                            _ => false,
                        }
                    })
                    && chain
                        .after
                        .iter()
                        .all(|(l, q)| self.status(*l, *q) == Status::Completed)
                    && (chain.begun.is_empty()
                        || chain
                            .begun
                            .iter()
                            .any(|(l, q)| self.status(*l, *q) != Status::Available))
                    && chain
                        .instead
                        .is_none_or(|(l, q)| self.status(l, q) == Status::Available)
                    && (chain.steps.len() == 1 || self.chains.iter().any(|(_, s)| *s == 0));
                open.then(|| &chain.steps[0])
            }
        }
    }
    /// The next step of `chain` is done. Returns whether that completed
    /// the quest (its status, fame and key item are then set; the caller
    /// gives the gil, title and item).
    pub fn advance(&mut self, chain: &Chain) -> bool {
        let done = self.steps_done(chain) + 1;
        let slot = self
            .chains
            .iter()
            .position(|(k, s)| *s > 0 && *k == chain.key());
        if let Some(i) = slot {
            self.counts[i] = 0;
        }
        if done >= chain.steps.len() {
            if let Some(i) = slot {
                self.chains[i] = (0, 0);
            }
            self.set_status(chain.log, chain.id, Status::Completed);
            if let Some((area, points)) = chain.fame_gain {
                self.add_fame(area, points);
            }
            if let Some(key) = chain.key_item {
                self.grant_key(key);
            }
            return true;
        }
        self.set_status(chain.log, chain.id, Status::Accepted);
        match slot.or_else(|| self.chains.iter().position(|(_, s)| *s == 0)) {
            Some(i) => self.chains[i] = (chain.key(), done as u8),
            // `next_step` offers a first step only with a free slot.
            None => unreachable!("no free chain slot"),
        }
        false
    }
    /// `chain` is no longer under way: it reads as never begun.
    pub fn withdraw(&mut self, chain: &Chain) {
        if self.status(chain.log, chain.id) != Status::Accepted {
            return;
        }
        for (slot, count) in self.chains.iter_mut().zip(&mut self.counts) {
            if slot.1 > 0 && slot.0 == chain.key() {
                (*slot, *count) = ((0, 0), 0);
            }
        }
        self.set_status(chain.log, chain.id, Status::Available);
    }
    /// The quest of several steps whose next step is arriving in `zone`
    /// (at `minute` of the Vana'diel day, its conditions met).
    pub fn chain_arrival(&self, zone: u16, minute: u32) -> Option<&'static Chain> {
        chains().iter().find(|c| {
            self.status(c.log, c.id) == Status::Accepted
                && c.steps
                    .get(self.steps_done(c))
                    .is_some_and(|s| s.arrive && s.zone == zone && self.step_open(s, minute))
        })
    }
    /// Whether `step`'s hour window (`dusk`) and quest tally (`tally`) let
    /// it happen at `minute` of the Vana'diel day.
    pub fn step_open(&self, step: &Step, minute: u32) -> bool {
        (!step.dusk || dusk(minute))
            && step.tally.as_ref().is_none_or(|(count, quests)| {
                quests
                    .iter()
                    .filter(|(l, q)| self.status(*l, *q) == Status::Completed)
                    .count()
                    >= usize::from(*count)
            })
    }
    /// Raise quest `log`/`id` to `status` (never lowers it): a quest whose
    /// progress another record keeps (`crate::abyssea::LEDGER_QUESTS`).
    pub fn mark(&mut self, log: u8, id: u16, status: Status) {
        if usize::from(log) < LOGS && usize::from(id) < QUESTS && self.status(log, id) < status {
            self.set_status(log, id, status);
        }
    }
    /// Arriving in `zone` under the weather colour `colour` (0-6) while a
    /// quest's next step is the rainbow and this colour is new to it: the
    /// colour is kept. Returns the quest, the area's event and whether all
    /// seven are now seen (the caller moves the quest on).
    pub fn see_colour(&mut self, zone: u16, colour: u8) -> Option<(&'static Chain, u16, bool)> {
        if colour >= RAINBOW {
            return None;
        }
        for c in chains() {
            if self.status(c.log, c.id) != Status::Accepted {
                continue;
            }
            let Some(step) = c.steps.get(self.steps_done(c)) else {
                continue;
            };
            let Some((_, event)) = step.rainbow.iter().find(|(z, _)| *z == zone) else {
                continue;
            };
            let Some(i) = self
                .chains
                .iter()
                .position(|(k, s)| *s > 0 && *k == c.key())
            else {
                continue;
            };
            if self.counts[i] >> colour & 1 == 1 {
                continue;
            }
            self.counts[i] |= 1 << colour;
            return Some((c, *event, self.counts[i] == (1 << RAINBOW) - 1));
        }
        None
    }
    /// The quest under way whose round of visits still wants `name` of
    /// `zone`: the visit's number and event.
    pub fn visit(&self, zone: u16, name: &str) -> Option<(&'static Chain, usize, &'static Visit)> {
        chains()
            .iter()
            .filter(|c| self.status(c.log, c.id) == Status::Accepted)
            .find_map(|c| {
                let step = c.steps.get(self.steps_done(c))?;
                let seen = self.count(c);
                let (i, v) = step
                    .visits
                    .iter()
                    .enumerate()
                    .find(|(i, v)| v.zone == zone && v.name == name && seen >> i & 1 == 0)?;
                Some((c, i, v))
            })
    }
    /// Visit `n` of the round `chain` is on is made. Returns whether every
    /// one now is (the caller moves the quest on).
    pub fn visited(&mut self, chain: &Chain, n: usize) -> bool {
        let Some(want) = chain
            .steps
            .get(self.steps_done(chain))
            .map(|s| s.visits.len())
        else {
            return false;
        };
        let slot = self
            .chains
            .iter()
            .position(|(k, s)| *s > 0 && *k == chain.key());
        slot.filter(|_| n < want).is_some_and(|i| {
            self.counts[i] |= 1 << n;
            self.counts[i].count_ones() as usize >= want
        })
    }
    /// A monster fell: each quest whose next step is a count of defeats
    /// counts it. Returns the quests whose count is now full (the caller
    /// moves them on).
    pub fn count_defeat(&mut self) -> Vec<&'static Chain> {
        let mut full = Vec::new();
        for c in chains() {
            if self.status(c.log, c.id) != Status::Accepted {
                continue;
            }
            let Some(needed) = c
                .steps
                .get(self.steps_done(c))
                .map(|s| s.kills)
                .filter(|k| *k > 0)
            else {
                continue;
            };
            if let Some(i) = self
                .chains
                .iter()
                .position(|(k, s)| *s > 0 && *k == c.key())
            {
                self.counts[i] = self.counts[i].saturating_add(1);
                if self.counts[i] >= u32::from(needed) {
                    full.push(c);
                }
            }
        }
        full
    }
    /// `n` more counted for the step `chain` is on (`Step::amass`): the
    /// new count.
    pub fn count_more(&mut self, chain: &Chain, n: u32) -> u32 {
        self.chains
            .iter()
            .position(|(k, s)| *s > 0 && *k == chain.key())
            .map_or(0, |i| {
                self.counts[i] = self.counts[i].saturating_add(n);
                self.counts[i]
            })
    }
    /// The count of the step `chain` is on.
    pub fn count(&self, chain: &Chain) -> u32 {
        self.chains
            .iter()
            .position(|(k, s)| *s > 0 && *k == chain.key())
            .map_or(0, |i| self.counts[i])
    }
    /// A key item bought (a map of `crate::map_vendors`).
    pub fn buy_key(&mut self, key: u16) {
        self.grant_key(key);
    }
    /// A key item a story outside the quest table gives (A Moogle Kupo
    /// d'Etat, `crate::amk`): `false` when it is already held.
    pub fn give_key(&mut self, key: u16) -> bool {
        if key > MAX_KEY_ITEM || self.has_key(key) {
            return false;
        }
        self.grant_key(key);
        true
    }
    /// Such a key item handed over: `false` when it is not held.
    pub fn spend_key(&mut self, key: u16) -> bool {
        if !self.has_key(key) {
            return false;
        }
        self.take_key(key);
        true
    }
    fn take_key(&mut self, key: u16) {
        if key <= MAX_KEY_ITEM {
            self.keys[usize::from(key / 8)] &= !(1 << (key % 8));
        }
    }
    /// Begin a weapon-skill quest: the guide and the map (see the module's
    /// notes). `false` when it is begun or done, or another's guide is held.
    pub fn begin_weapon_skill(&mut self, quest: &WeaponSkillQuest) -> bool {
        if self.status(quest.log, quest.id) != Status::Available
            || self.has_key(WEAPON_TRAINING_GUIDE)
        {
            return false;
        }
        self.set_status(quest.log, quest.id, Status::Accepted);
        self.grant_key(WEAPON_TRAINING_GUIDE);
        self.grant_key(MAP_TO_THE_ANNALS);
        true
    }
    /// Whether the monster of weapon-skill quest (`log`, `id`) is up: the
    /// quest is accepted, the map held and the Annals not yet.
    pub fn hunts(&self, log: u8, id: u16) -> bool {
        self.status(log, id) == Status::Accepted
            && self.has_key(MAP_TO_THE_ANNALS)
            && !self.has_key(ANNALS_OF_TRUTH)
    }
    /// The quests whose next step is the defeat of a monster named `name`
    /// in `zone`.
    pub fn chain_fells(&self, zone: u16, name: &str) -> Vec<&'static Chain> {
        chains()
            .iter()
            .filter(|c| {
                self.status(c.log, c.id) == Status::Accepted
                    && c.steps
                        .get(self.steps_done(c))
                        .is_some_and(|s| s.fell && s.zone == zone && name.contains(&s.target))
            })
            .collect()
    }
    /// Whether quest monster `monster` is the next step of a quest of
    /// several steps under way (one that is called: while it is, until it
    /// falls).
    pub fn chain_hunts(&self, monster: u32) -> Option<&'static Chain> {
        chains().iter().find(|c| {
            self.status(c.log, c.id) == Status::Accepted
                && c.steps
                    .get(self.steps_done(c))
                    .is_some_and(|s| match &s.call {
                        Some(call) => {
                            let count = self.count(c);
                            call.called(count)
                                && call
                                    .foes
                                    .iter()
                                    .position(|f| *f == monster)
                                    .is_some_and(|n| !call.fell(count, n))
                        }
                        None => s.monster == Some(monster),
                    })
        })
    }
    /// The quests under way whose next step's monsters are called at an
    /// object, with that call.
    pub fn calls(
        &self,
    ) -> impl Iterator<Item = (&'static Chain, &'static Step, &'static Call)> + '_ {
        chains().iter().filter_map(|c| {
            let step = c.steps.get(self.steps_done(c))?;
            let call = step.call.as_ref()?;
            (self.status(c.log, c.id) == Status::Accepted).then_some((c, step, call))
        })
    }
    fn mark_call(&mut self, chain: &Chain, bits: u32, clear: bool) {
        let slot = self
            .chains
            .iter()
            .position(|(k, s)| *s > 0 && *k == chain.key());
        if let Some(i) = slot {
            self.counts[i] = if clear { bits } else { self.counts[i] | bits };
        }
    }
    /// The monsters of `chain`'s `call` are called (its items handed over).
    pub fn call(&mut self, chain: &Chain) {
        self.mark_call(chain, Call::CALLED | Call::PAID, false);
    }
    /// `monster` of `chain`'s `call` fell. Whether that was the last.
    pub fn call_fell(&mut self, chain: &Chain, call: &Call, monster: u32) -> bool {
        if let Some(n) = call.foes.iter().position(|f| *f == monster) {
            self.mark_call(chain, 1 << (Call::FALLEN + n as u32), false);
        }
        call.won(self.count(chain))
    }
    /// The character left: a call not won ends (what was handed over stays
    /// handed over).
    pub fn end_calls(&mut self) {
        let open: Vec<(&Chain, u32)> = self
            .calls()
            .map(|(c, _, call)| (c, call, self.count(c)))
            .filter(|(_, call, count)| call.called(*count) && !call.won(*count))
            .map(|(c, _, count)| (c, count & Call::PAID))
            .collect();
        for (chain, bits) in open {
            self.mark_call(chain, bits, true);
        }
    }
    /// The monster `monster` fell: its quest's Annals of Truth.
    pub fn take_annals(&mut self, monster: u32) -> Option<&'static WeaponSkillQuest> {
        let quest = weapon_skill_quests()
            .iter()
            .find(|q| q.monster == monster && self.hunts(q.log, q.id))?;
        self.grant_key(ANNALS_OF_TRUTH);
        Some(quest)
    }
    /// Whether weapon-skill quest `quest` can be completed (the Annals held).
    pub fn weapon_skill_ready(&self, quest: &WeaponSkillQuest) -> bool {
        self.status(quest.log, quest.id) == Status::Accepted && self.has_key(ANNALS_OF_TRUTH)
    }
    /// Complete it: the three key items go, its fame comes.
    pub fn complete_weapon_skill(&mut self, quest: &WeaponSkillQuest) {
        self.set_status(quest.log, quest.id, Status::Completed);
        for key in [WEAPON_TRAINING_GUIDE, MAP_TO_THE_ANNALS, ANNALS_OF_TRUTH] {
            self.take_key(key);
        }
        if let Some((area, points)) = quest.fame_gain {
            self.add_fame(area, points);
        }
    }
    /// The key items held, a bit each: what two moments are compared by.
    pub(crate) fn key_bits(&self) -> [u8; KEY_BYTES] {
        let mut out = [0u8; KEY_BYTES];
        // Lent by a quest, unless another has taken it since.
        for quest in lent() {
            let (done, seen) = match self.status(quest.log, quest.id) {
                Status::Available => continue,
                Status::Completed => (usize::MAX, 0),
                Status::Accepted => match chain(quest.log, quest.id) {
                    Some(c) => (self.steps_done(c), self.count(c)),
                    None => continue,
                },
            };
            for (key, held) in quest.after(done, seen) {
                let taken = held
                    && lent().iter().any(|other| {
                        (other.log, other.id) != (quest.log, quest.id)
                            && !other.gives(key)
                            && self.status(other.log, other.id) == Status::Completed
                            && other.rows.iter().any(|r| r.key == key)
                    });
                if held && !taken {
                    out[usize::from(key / 8)] |= 1 << (key % 8);
                }
            }
        }
        for (o, own) in out.iter_mut().zip(self.keys) {
            *o |= own;
        }
        out
    }
    /// The key items held (LandSandBoat numbers): those of its own record and
    /// those its quests have lent it. The quests' follow from how far each
    /// has come, so a save made before they were counted has them too.
    pub fn keys(&self) -> impl Iterator<Item = u16> {
        let bits = self.key_bits();
        (0..=MAX_KEY_ITEM).filter(move |k| bits[usize::from(k / 8)] >> (k % 8) & 1 == 1)
    }
    /// How many of pouch item `item` are held.
    pub fn pouch(&self, item: u16) -> u16 {
        self.pouch
            .iter()
            .find(|(i, c)| *i == item && *c > 0)
            .map_or(0, |(_, c)| *c)
    }
    /// The pouch's items (item, count).
    pub fn pouch_items(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.pouch.iter().copied().filter(|(_, c)| *c > 0)
    }
    /// Whether an open quest (accepted, or repeatable and done) still
    /// wants pouch item `item`.
    pub fn wants(&self, item: u16) -> bool {
        pouch_item(item)
            && (table().iter().any(|q| {
                self.open(q)
                    && q.trade
                        .iter()
                        .any(|(i, c)| *i == item && self.pouch(item) < *c)
            }) || chains().iter().any(|c| {
                // A quest of several steps under way: a step still to
                // come takes it.
                self.status(c.log, c.id) == Status::Accepted
                    && c.steps[self.steps_done(c).min(c.steps.len())..]
                        .iter()
                        .flat_map(|s| &s.trade)
                        .any(|(i, n)| *i == item && self.pouch(item) < *n)
            }))
    }
    /// Put one `item` in the pouch; `false` when it is full.
    pub fn collect(&mut self, item: u16) -> bool {
        if item == 0 {
            return false;
        }
        let slot = match self.pouch.iter().position(|(i, c)| *i == item && *c > 0) {
            Some(i) => Some(i),
            None => self.pouch.iter().position(|(_, c)| *c == 0),
        };
        match slot {
            Some(i) if self.pouch[i].1 < POUCH_STACK || self.pouch[i].0 != item => {
                let count = if self.pouch[i].0 == item {
                    self.pouch[i].1
                } else {
                    0
                };
                self.pouch[i] = (item, count + 1);
                true
            }
            _ => false,
        }
    }
    /// Take `count` of pouch item `item` (a quest step's hand-over).
    pub fn spend_pouch(&mut self, item: u16, count: u16) {
        self.spend(item, count);
    }
    fn spend(&mut self, item: u16, count: u16) {
        if let Some(slot) = self
            .pouch
            .iter_mut()
            .find(|(i, c)| *i == item && *c >= count)
        {
            slot.1 -= count;
            if slot.1 == 0 {
                *slot = (0, 0);
            }
        }
    }
    /// Why `quest` cannot begin for a character of main job level `level`.
    pub fn begin_blocker(&self, quest: &Quest, level: u8) -> Option<&'static str> {
        if self.status(quest.log, quest.id) != Status::Available {
            return Some("already begun");
        }
        if quest
            .fame
            .is_some_and(|(area, needed)| self.fame_level(area) < needed)
        {
            return Some("fame");
        }
        if level < quest.level {
            return Some("level");
        }
        if quest
            .after
            .iter()
            .any(|(l, q)| self.status(*l, *q) != Status::Completed)
            || quest
                .begun
                .iter()
                .any(|(l, q)| self.status(*l, *q) == Status::Available)
        {
            return Some("an earlier quest");
        }
        None
    }
    pub fn accept(&mut self, quest: &Quest) {
        self.set_status(quest.log, quest.id, Status::Accepted);
    }
    /// Whether `quest` can be handed in now (accepted, or repeatable and
    /// done before).
    pub fn open(&self, quest: &Quest) -> bool {
        match self.status(quest.log, quest.id) {
            Status::Accepted => true,
            Status::Completed => quest.repeatable,
            Status::Available => false,
        }
    }
    /// Complete `quest`: its status, fame and key item. Returns whether it
    /// was completed for the first time. The caller takes the items and
    /// gives the gil, title and item.
    pub fn complete(&mut self, quest: &Quest) -> bool {
        let first = self.status(quest.log, quest.id) != Status::Completed;
        self.set_status(quest.log, quest.id, Status::Completed);
        if let Some((area, points)) = quest.fame_gain {
            self.add_fame(area, quest.fame_first.filter(|_| first).unwrap_or(points));
        }
        if let Some(key) = quest.key_item.filter(|_| first) {
            self.grant_key(key);
        }
        for (item, count) in &quest.trade {
            if pouch_item(*item) {
                self.spend(*item, *count);
            }
        }
        first
    }
    pub fn validate(&self) -> Result<(), String> {
        let bad_status = (0..LOGS * QUESTS).any(|i| self.status[i / 4] >> (i % 4 * 2) & 3 == 3);
        let bad_pouch = self.pouch.iter().enumerate().any(|(n, (i, c))| {
            (*c == 0) != (*i == 0)
                || *c > POUCH_STACK
                || (*c > 0 && self.pouch[..n].iter().any(|(p, _)| p == i))
        });
        let bad_chain = self.chains.iter().enumerate().any(|(n, (k, s))| {
            (*s == 0) != (*k == 0 && *s == 0)
                || (*s > 0
                    && (self.chains[..n].iter().any(|(p, ps)| *ps > 0 && p == k)
                        || chain((*k >> 8) as u8, *k & 0xff)
                            .is_none_or(|c| usize::from(*s) >= c.steps.len())))
        });
        if bad_status || bad_pouch || bad_chain || self.fame.iter().any(|f| *f > MAX_FAME) {
            Err("Invalid quest ledger".into())
        } else {
            Ok(())
        }
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[0] = VERSION;
        let mut at = 2;
        b[at..at + STATUS_BYTES].copy_from_slice(&self.status);
        at += STATUS_BYTES;
        for f in self.fame {
            b[at..at + 2].copy_from_slice(&f.to_le_bytes());
            at += 2;
        }
        b[at..at + KEY_BYTES].copy_from_slice(&self.keys);
        at += KEY_BYTES;
        for (i, c) in self.pouch {
            b[at..at + 2].copy_from_slice(&i.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&c.to_le_bytes());
            at += 4;
        }
        for (k, s) in self.chains {
            b[at..at + 2].copy_from_slice(&k.to_le_bytes());
            b[at + 2] = s;
            at += 3;
        }
        for c in self.counts {
            b[at..at + 4].copy_from_slice(&c.to_le_bytes());
            at += 4;
        }
        b
    }
    /// The record as an older build wrote it (`version` 1 to 4): what the
    /// tests of older saves read.
    #[doc(hidden)]
    pub fn encode_as(&self, version: u8) -> Vec<u8> {
        let now = self.encode();
        let mut b = now[..RECORD_SIZE_V1].to_vec();
        b[0] = version;
        if version >= 2 {
            b.extend_from_slice(&now[RECORD_SIZE_V1..RECORD_SIZE_V2]);
        }
        for count in &self.counts[..CHAINS_V4] {
            match version {
                3 => b.extend_from_slice(&(*count as u16).to_le_bytes()),
                4 => b.extend_from_slice(&count.to_le_bytes()),
                _ => {}
            }
        }
        b
    }
    /// A record older than version 5: its quests' steps under the table of
    /// now ([`REWRITTEN`]).
    fn renumber(&mut self) {
        // Cooks Pride asks Maysoon no more: Hoist the Jelly Roger does.
        const COOKS_PRIDE: u16 = 3 << 8 | 16;
        for (slot, count) in self.chains.iter_mut().zip(&mut self.counts) {
            let (log, id) = ((slot.0 >> 8) as u8, slot.0 & 0xff);
            if slot.1 == 0 {
                continue;
            }
            if let Some((.., steps)) = REWRITTEN.iter().find(|r| (r.0, r.1) == (log, id)) {
                if let Some((step, seen)) = steps.get(usize::from(slot.1) - 1) {
                    // A round begins with its visits; another step that
                    // moved keeps what it had counted.
                    if *seen > 0 || *step != slot.1 {
                        *count = *seen;
                    }
                    slot.1 = *step;
                }
            }
        }
        if let Some(slot) = self
            .chains
            .iter_mut()
            .find(|(k, s)| *s > 0 && *k == COOKS_PRIDE)
        {
            let soup = slot.1 > 2;
            slot.1 = 1;
            if soup {
                self.set_status(2, 51, Status::Completed);
            }
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        // Older builds' records: version 1 has no step progress, version 2
        // no counts, version 3 counts of 16 bits, version 4 fewer quests
        // under way.
        let known = (b.len() == RECORD_SIZE && b[0] == VERSION)
            || (b.len() == RECORD_SIZE_V4 && b[0] == 4)
            || (b.len() == RECORD_SIZE_V3 && b[0] == 3)
            || (b.len() == RECORD_SIZE_V2 && b[0] == 2)
            || (b.len() == RECORD_SIZE_V1 && b[0] == 1);
        if !known || b[1] != 0 {
            return Err("Unknown quest ledger record".into());
        }
        let mut out = Self::default();
        let mut at = 2;
        out.status.copy_from_slice(&b[at..at + STATUS_BYTES]);
        at += STATUS_BYTES;
        for f in &mut out.fame {
            *f = u16::from_le_bytes([b[at], b[at + 1]]);
            at += 2;
        }
        out.keys.copy_from_slice(&b[at..at + KEY_BYTES]);
        at += KEY_BYTES;
        for slot in &mut out.pouch {
            *slot = (
                u16::from_le_bytes([b[at], b[at + 1]]),
                u16::from_le_bytes([b[at + 2], b[at + 3]]),
            );
            at += 4;
        }
        let (version, slots) = match b[0] {
            VERSION => (VERSION, CHAINS),
            older => (older, CHAINS_V4),
        };
        if version >= 2 {
            for slot in &mut out.chains[..slots] {
                *slot = (u16::from_le_bytes([b[at], b[at + 1]]), b[at + 2]);
                at += 3;
            }
        }
        let wide = version >= 4;
        if version >= 3 {
            for count in &mut out.counts[..slots] {
                let low = u32::from(u16::from_le_bytes([b[at], b[at + 1]]));
                *count = low;
                at += 2;
                if wide {
                    *count |= u32::from(u16::from_le_bytes([b[at], b[at + 1]])) << 16;
                    at += 2;
                }
            }
        }
        if version < 5 {
            out.renumber();
        }
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quest lends its key items as it goes and takes them back; the ones
    /// it leaves stay, and a save from before they were counted has them.
    #[test]
    fn quests_lend_key_items_and_take_them_back() {
        const OLD_POCKET_WATCH: u16 = 197;
        const OLD_BOOTS: u16 = 198;
        const CRAWLER_BLOOD: u16 = 201;
        assert!(lent().len() > 200, "{}", lent().len());
        let quest = chain(0, 85).expect("Enveloped in Darkness");
        let mut l = Ledger::default();
        let held = |l: &Ledger| l.keys().collect::<Vec<_>>();
        assert!(held(&l).is_empty());
        let mut after = Vec::new();
        for _ in &quest.steps {
            l.advance(quest);
            after.push(held(&l));
        }
        assert_eq!(l.status(0, 85), Status::Completed);
        assert_eq!(
            after,
            [
                vec![OLD_POCKET_WATCH],
                vec![OLD_BOOTS],
                vec![OLD_BOOTS, CRAWLER_BLOOD],
                vec![],
                vec![]
            ]
        );
    }

    #[test]
    fn a_damaged_quest_key_item_table_is_refused() {
        for bad in [
            "0\t85\t0\tgain",
            "0\t85\t9\tgain\t197",
            "0\t85\t0\tlend\t197",
            "0\t85\t0\tgain\t5000",
            "0\t85\t2\tgain\t201\n0\t85\t1\tgain\t198",
            "99\t85\t0\tgain\t197",
        ] {
            assert!(parse_lent(bad).is_err(), "{bad}");
        }
    }

    /// docs/STATUS.md's quest count, computed from the tables: the full
    /// quests and the minimal ones (an accepting scene and an item trade at
    /// one resident) apart. A change to the tables that moves these numbers
    /// updates STATUS in the same commit.
    #[test]
    fn the_quest_count_splits_full_and_minimal_quests() {
        // Every quests.tsv quest is minimal by its shape.
        for q in table() {
            assert_eq!(q.begin.1, q.end.1, "{}", q.name);
            assert!(!q.trade.is_empty(), "{}", q.name);
        }
        for name in WAITING_ABYSSEA {
            let c = chains().iter().find(|c| c.name == name);
            assert!(c.is_some_and(|c| c.log == 8), "{name}");
        }
        assert_eq!(chains().iter().filter(|c| c.promotion).count(), 9);
        // Donate to Recycling: Romeo's talk, then five Onion Daggers to him.
        assert!(chain(4, 16).unwrap().minimal());
        // Making the Grade: three steps at two residents.
        assert!(!chain(2, 4).unwrap().minimal());
        let c = counts();
        assert_eq!((c.full, c.minimal), (396, 130), "{c:?}");
    }

    #[test]
    fn the_table_parses_and_names_residents_of_the_npc_list() {
        let t = table();
        assert_eq!(t.len(), 22);
        for q in t {
            for (zone, npc, _) in [&q.begin, &q.end] {
                assert!(
                    crate::lsb_npcs::rows()
                        .iter()
                        .any(|r| r.zone == *zone && r.name == *npc),
                    "{} {npc}",
                    q.name
                );
            }
            assert_eq!(by_code(q.code()), Some(q));
            for (item, _) in &q.trade {
                assert!(holdable(*item) || pouch_item(*item));
                // ... and one the engine has no item for must drop somewhere.
                assert!(
                    holdable(*item) || crate::field_drops::yields(*item),
                    "{} takes item {item}, which nothing yields",
                    q.name
                );
            }
        }
        // Minesweeper (Bastok 39): three pinches of soot, repeatable.
        let q = quest(1, 39).unwrap();
        assert_eq!((q.name.as_str(), q.repeatable), ("Minesweeper", true));
        assert_eq!(q.trade, vec![(560, 3)]);
        assert!(pouch_item(634) && !pouch_item(560) && !pouch_item(880));
        // A piece monsters drop is a bag item.
        assert!(!pouch_item(16631));
        assert!(by_code(7).is_none());
        // A row out of order, or with a missing column, is refused.
        let rows: Vec<&str> = SOURCE.lines().filter(|l| !l.starts_with('#')).collect();
        assert!(parse(&format!("{}\n{}\n", rows[1], rows[0])).is_err());
        assert!(parse(rows[0].rsplit_once('\t').unwrap().0).is_err());
    }

    #[test]
    fn fame_pools_follow_the_areas() {
        let mut l = Ledger::default();
        assert_eq!((l.fame_points(1), l.fame_level(1)), (0, 1));
        l.add_fame(1, 120);
        assert_eq!((l.fame_points(1), l.fame_level(1)), (120, 2));
        // Selbina and Rabao read half of San d'Oria's and Bastok's; Jeuno a
        // third of the three nations' plus its own.
        assert_eq!(l.fame_points(4), 60);
        assert_eq!(l.fame_points(3), 40);
        l.add_fame(3, 10);
        assert_eq!(l.fame_points(3), 50);
        l.add_fame(4, 30);
        assert_eq!((l.fame_points(0), l.fame_points(1)), (30, 150));
        l.add_fame(5, 613);
        assert_eq!(l.fame_level(5), 9);
        assert_eq!(l.fame_points(16), 0);
        for _ in 0..100 {
            l.add_fame(2, 1000);
        }
        assert_eq!(l.fame_points(2), MAX_FAME);
        l.validate().unwrap();
    }

    #[test]
    fn a_quest_begins_fills_its_pouch_and_completes() {
        let q = quest(1, 39).unwrap();
        let mut l = Ledger::default();
        assert_eq!(l.begin_blocker(q, 1), None);
        l.accept(q);
        assert_eq!(l.begin_blocker(q, 1), Some("already begun"));
        // Its soot is a bag item: nothing of it goes to the pouch.
        assert!(l.open(q) && !l.wants(560));
        assert!(l.complete(q), "the first time");
        assert_eq!(l.status(1, 39), Status::Completed);
        assert_eq!(l.fame_points(1), 8);
        // The Antique Collector's sword is a dropped piece: the bag keeps it.
        let collector = quest(3, 25).unwrap();
        assert!(!l.wants(16631), "not accepted yet");
        l.accept(collector);
        assert!(!l.wants(16631));
        assert!(l.complete(collector) && l.has_key(410));
        assert!(l.open(q), "repeatable");
        assert!(!l.complete(q));
        assert_eq!(l.fame_points(1), 16);
        // Rivals needs Bastok fame 3.
        let rivals = quest(1, 20).unwrap();
        assert_eq!(l.begin_blocker(rivals, 75), Some("fame"));
        l.add_fame(1, 225);
        assert_eq!(l.begin_blocker(rivals, 75), None);
        l.take_key(410);
        // The Bare Bones hands out its key item once.
        let bones = quest(1, 38).unwrap();
        l.accept(bones);
        assert!(l.complete(bones) && l.has_key(392) && !l.open(bones));
        assert_eq!(l.keys().collect::<Vec<_>>(), vec![392]);
    }

    #[test]
    fn the_journal_lists_fame_and_begun_quests() {
        let mut l = Ledger::default();
        assert!(pages(&l, |_| 0).is_empty());
        let q = quest(1, 39).unwrap();
        l.accept(q);
        let p = pages(&l, |item| u16::from(item == 560));
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].title, "Fame");
        assert!(p[0].body.contains("Bastok: level 1"));
        assert_eq!(p[1].title, "Minesweeper");
        assert!(p[1].body.contains("Zeruhn Soot 1 / 3"), "{}", p[1].body);
        assert!(
            p[1].body.contains("Bring Gerbaum in Bastok Mines"),
            "{}",
            p[1].body
        );
        assert!(p[1].body.contains("Reward: 150 gil."));
        let bones = quest(1, 38).unwrap();
        l.accept(bones);
        l.complete(bones);
        let p = pages(&l, |_| 0);
        assert!(p[0].body.contains("Key items: Map of the Dangruf Wadi"));
        assert!(p
            .iter()
            .any(|p| p.title == "The Bare Bones" && p.body == "Completed"));
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let mut l = Ledger::default();
        assert!(l.is_default());
        l.accept(quest(1, 39).unwrap());
        l.collect(560);
        l.add_fame(0, 77);
        l.grant_key(4095);
        let bytes = l.encode();
        assert_eq!(Ledger::decode(&bytes).unwrap(), l);
        let mut bad = bytes;
        bad[0] = 9;
        assert!(Ledger::decode(&bad).is_err());
        let mut bad = bytes;
        bad[2] = 0xff;
        assert!(Ledger::decode(&bad).is_err(), "status 3");
        assert!(Ledger::decode(&bytes[1..]).is_err());
        // The pouch holds sixteen kinds.
        let mut full = Ledger::default();
        for i in 1..=16 {
            assert!(full.collect(i));
        }
        assert!(!full.collect(17) && full.collect(3));
        full.validate().unwrap();
    }
}
