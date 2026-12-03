//! Limbus's sectors: NW, SW, SE, NE, Central and CS Apollyon, entered at
//! Apollyon's inner Swirling Vortexes, and Temenos's Northern, Western and
//! Eastern Towers and Central Temenos's 1st to 4th Floors and Basement,
//! entered at its Matter Diffusion Module, each with the Cosmo-Cleanse and
//! the sector's card (and, for Central and CS Apollyon and the central
//! floors, its chips).
//!
//! The data is LandSandBoat's (`content/lsb/limbus-sectors.tsv`,
//! GPL-3.0-or-later data): its legacy Limbus battlefield scripts (kept
//! under `documentation/limbus/`, live until 2025 and read here at the
//! 2024 commit whose ids are the owned client's), the sectors' spawn rows,
//! crates and portals. They were read as a behaviour reference; no code is
//! copied. The rules, as LandSandBoat's `Limbus` battlefield and the
//! sectors' scripts run them:
//!
//! - **Entry.** The sector's entry offers it while the Cosmo-Cleanse, one
//!   of the sector's cards and its chips are held; the Cosmo-Cleanse and
//!   the card are spent and the chips traded as the character goes in
//!   (`requiredKeyItems`, `requiredItems`). The time limit is the sector's,
//!   with LandSandBoat's warnings at 10 and 5 minutes, 1 minute, 30 and 10
//!   seconds; at its end the sector is lost and the character put out at
//!   the sector's loss exit.
//! - **Monsters.** A group's monsters stand from the entry (a battlefield's
//!   groups spawn with it), unless the group is `late` (LandSandBoat's
//!   `spawned = false`, or a group another group's fall adds): it stands
//!   when a rule calls it. They are quest monsters (`crate::quest_spawns`,
//!   caller [`crate::quest_spawns::Caller::Limbus`]), at the top of
//!   LandSandBoat's levels bound to 75 as every called monster; a NOTORIOUS
//!   pool takes the notorious profile.
//! - **Rules.** A group's rules say what a fall does: `death` (each fall of
//!   the group), `random` (the fall of the member drawn as the sector opens,
//!   LandSandBoat's `randomDeath`; `random2` to `random4` draw further,
//!   distinct members, as a script that shuffles its group and marks the
//!   first few), `all` (the group's last fall), a count `n` (the group's
//!   `n`th fall) or a chance (one fall in `n`, drawn from the run's seed;
//!   the Western Tower's). A rule opens a floor's gate, shows a crate at
//!   its place, shows a crate at the falling monster's place
//!   (`xi.limbus.spawnFrom`) or there the next crate of a deal not shown
//!   yet, calls a late group, adds one monster where the falling one fell
//!   (SW Apollyon's Jidra), stands a late group where it fell (Central
//!   Temenos Basement's Temenos Ghrah), adds minutes to the time limit
//!   (the Basement's marked Aerns: one member of each of a few squads of
//!   the group, drawn as the sector opens) or unlocks a deal's locked
//!   crates, opening a floor's gate when none of them stands to be opened
//!   (the Eastern Tower's Mystic Avatars). A group's rules may hold only for the entering
//!   character's race or for the day's element taken on a floor's first
//!   arrival (SW Apollyon's Fir Bholg and elementals). With a floor's gate
//!   open, walking into its trigger box carries the character to the next
//!   floor (LandSandBoat's trigger areas and teleport events).
//! - **Strikes.** A fall's `strike` rule strikes down another group's
//!   monster where it stands: it falls without its rules but its group's
//!   `struck` ones (Central Temenos 2nd Floor's elementals, whose Mystic
//!   Avatars stand where they were struck).
//! - **Fight rules.** A reserve group's monsters join the area unseen from
//!   the entry and stand only when a `fight` rule calls them: while a
//!   monster fights the character, as it engages, some seconds into its
//!   fight or once its HP falls to a share (again every so many seconds
//!   while none of the group stands), or, for a relay, whenever no member
//!   of the group it called last stands, the other (CS Apollyon's support
//!   sets, which stand again after they fall; the 3rd Floor's pets;
//!   Proto-Omega's Gunpod). A called monster is set on the character. A
//!   fight rule may also empty a deal's crates (Proto-Ultima's
//!   engagement). A sector's turn timer, from the first engagement of one
//!   of its bosses, sets the next boss in turn on the character every few
//!   minutes (CS Apollyon's). A guarded monster cannot be targeted until a
//!   group's `n`th fall (SE Apollyon's Evil Armory).
//! - **Risers.** A `reraise` group's members rise again where they fall
//!   ([`crate::monster_reraise`]: the Basement's Aerns, LandSandBoat's Aern
//!   family): a fall raises one by its chance while its rises last; it is
//!   no defeat and fires no rule, and its wait over and its body back, it
//!   stands where it fell with its share of HP and is set on the
//!   character. Only its last fall counts. Each fall may pay more coins
//!   for its rises before it.
//! - **Posts and mimics.** A `post` monster stands at a place drawn at
//!   entry from the sector's posts. A mimic stands disguised as an Armoury
//!   Crate; examined, a drawn one (`open` rules) leaves and its crate shows
//!   where it stood, any other wakes as a monster.
//! - **Crates.** A crate shown from the entry stands from it; the others
//!   show when a rule shows them, at their own place, the falling monster's
//!   or a place drawn at entry from the sector's `spot` rows (SE Apollyon's
//!   third floor). A deal's crates take their kinds (and an item crate's
//!   loot) shuffled among them at entry (the Western and Eastern Towers'
//!   floors). Opening a time crate adds the sector's extension, a
//!   recovery crate restores HP and MP (its `wz_recover_all`), an item crate
//!   rolls its loot (each group its number of times, one row by weight a
//!   roll), the loot crate rolls its loot and wins the sector; 5 seconds
//!   later (`delayToExit`) the character is put out at the win exit; a
//!   mystic crate holds nothing. Each crate opens once; opening one of
//!   linked crates (LandSandBoat's `LINKED_CRATES`) empties the others.
//!   Opening a crate also fires its role's `opens` rules (a dealt crate
//!   takes its role's): the floor's standing monsters leave without a fall,
//!   the deal's other crates are emptied or locked (a locked crate will not
//!   open until an `unlock`), a gate opens, a late group stands where the
//!   crate stands (the Eastern Tower's mystic crates and their avatars), or
//!   one member drawn from a late group does and is set on the character
//!   (Central Temenos 4th Floor's crates).
//! - **Drops.** Each monster may drop an Ancient Beastcoin at its group's
//!   drop-list rate.
//!
//! ENGINE-AUTHORED:
//! - Where the entry and each floor teleport put a character is the client's
//!   event; here it is the floor's far end from its gate (a spot of the
//!   owned floor), searched for a standable spot near it.
//! - A monster LandSandBoat walks along a path stands at the path's first
//!   point (the engine has no patrol paths); a monster or crate whose place
//!   has no owned floor stands on the nearest floor within 4 m
//!   ([`nudges`]). The bosses' empowerment, the
//!   groups' resistance mods and mob mods are not carried.
//! - The crates are always-present session objects of the area: a crate not
//!   shown yet is sealed, an opened one empty; a shown crate is moved to its
//!   place as it shows (as a mining point's place moves). A mimic's
//!   disguise is such an object under the mimic's id until it is examined.
//! - The entering character's race is its race attributes' race (a Hume
//!   while none is adopted); the engine's races carry no sex, so
//!   LandSandBoat's female-as-male rule needs nothing.
//! - A monster added where another fell stands beside the fallen body; one
//!   a crate summons stands beside the crate.
//! - A monster sent away by a crate leaves at once (LandSandBoat plays a
//!   death and hides it 15 seconds later); one fighting the character then
//!   stays until the fight ends, and its fall counts for nothing. A struck
//!   monster leaves the same way; the monster its `struck` rule adds stands
//!   at once where the struck one's place is (LandSandBoat waits 3 seconds
//!   and uses where it stood).
//! - A reserve group's monsters join the area at entry at their places
//!   (LandSandBoat spawns a support set beside its boss as it is called;
//!   here a set whose rows are parking places stands at its boss's place),
//!   unseen until called; a fallen one stands again once its body's
//!   respawn wait is over (up to 10 seconds). A called or turned monster is
//!   set on the character by the engine's admission rules, which reach
//!   50 m; one they refuse stands without fighting. HP shares and seconds
//!   are LandSandBoat's where its scripts fix them; where its job abilities
//!   draw them (a 2-hour ability at 40 to 60 percent HP) the table takes
//!   the middle, 50 percent.
//! - The run is session state (as Dynamis's hour, never saved): a restore,
//!   an arrival elsewhere or the character's fall ends it, and a character
//!   standing in a sector without a run is put out at the sector's loss exit.
use crate::bcnm::{Group as LootGroup, Loot};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/limbus-sectors.tsv");

/// Authority ticks a second.
pub const SECOND: u32 = 60;
/// LandSandBoat's time prompts (`xi.battlefield.SendTimePrompts`): seconds
/// left at which a warning is given.
pub const WARNINGS: [u32; 5] = [600, 300, 60, 30, 10];
/// LandSandBoat's `delayToExit`: from the loot crate's opening to the way
/// out (60 Hz ticks).
pub const EXIT_DELAY: u32 = 5 * SECOND;
/// Half a side of a gate's trigger box (LandSandBoat's 7 by 7 boxes) and
/// its height band (their `-4..4`).
pub const GATE_HALF: f32 = 3.5;
pub const GATE_BAND: f32 = 4.;
/// How far round a sector's places a character still stands in it (metres;
/// ENGINE-AUTHORED, for putting out a character without a run).
pub const FOOTPRINT_MARGIN: f32 = 40.;
/// Table bounds (the run's bit sets).
pub const MAX_MOBS: usize = 64;
pub const MAX_CRATES: usize = 64;
pub const MAX_GROUPS: usize = 32;
pub const MAX_FLOORS: usize = 8;
/// Distinct members a group may draw (`random` to `random4`).
pub const DRAWS: usize = 4;
/// A sector's fight rules (`fight` rows; the run's bit sets).
pub const MAX_FIGHTS: usize = 16;
/// The first action of `warp_network::Choice::Limbus` that enters a sector
/// (action `ENTER + sector index`).
pub const ENTER: u8 = 16;

/// What an Armoury Crate holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateKind {
    Item,
    Time,
    Recover,
    Loot,
    /// Holds nothing: its `opens` rules are all it does (Temenos's Eastern
    /// Tower's mystic crates).
    Mystic,
}

/// How a crate starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Shown from the entry.
    Shown,
    /// Hidden until a rule shows it.
    Hidden,
    /// Hidden; its place is drawn at entry from the sector's spots.
    Spot,
}

/// When a group's rule fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Each fall of the group's monsters.
    Death,
    /// The fall of the member drawn as the sector opens (draw 0 to 3; the
    /// draws of one group are distinct members).
    Random(u8),
    /// The examination of the mimic drawn as the sector opens (draw 0 to 3,
    /// shared with `Random`'s).
    Open(u8),
    /// The group's last fall.
    All,
    /// The group's `n`th fall.
    Count(u8),
    /// Each fall, one time in `n` (drawn from the run's seed).
    Chance(u8),
    /// A member struck down by another group's `strike` rule (Central
    /// Temenos 2nd Floor's elementals): only these rules fire for it.
    Struck,
    /// The fall of a member marked as the sector opens: one of each squad
    /// drawn from the group's `squads` row (Central Temenos Basement's
    /// time Aerns).
    Marked,
}

/// What a rule does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open floor `n`'s gate.
    Gate(u8),
    /// Show crate (owned id) at its place.
    Crate(u32),
    /// Show crate (owned id) at the falling monster's place.
    Drop(u32),
    /// The late group stands.
    Call(u8),
    /// The monster whose id is the falling one's plus `n` stands where it
    /// fell (SW Apollyon's Jidra and their adds).
    Add(u8),
    /// The examined mimic leaves and crate (owned id) shows at its place.
    Swap(u32),
    /// The next crate of deal `n` (1-based, in its row's order) not shown
    /// yet shows at the falling monster's place.
    Next(u8),
    /// Deal `n`'s locked crates unlock; when none of them stands shown and
    /// unopened, floor `gate`'s gate opens (0: none).
    Unlock(u8, u8),
    /// The monster (owned id), if it stands, is struck down: it falls
    /// without its rules but its group's `struck` ones (LandSandBoat's
    /// morphed elementals).
    Strike(u32),
    /// The time limit grows by `n` minutes (LandSandBoat's
    /// `extendTimeLimit` on a monster's fall).
    Time(u8),
    /// Late group `n` stands where the monster fell (Central Temenos
    /// Basement's Temenos Ghrah, where the last Aern went).
    Summon(u8),
}

/// What opening a crate does beyond its kind (the `opens` rows, keyed by
/// the crate whose role it holds: a dealt crate takes its role's rules).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnOpen {
    /// Floor `n`'s standing monsters leave without a fall (no rule fires,
    /// nothing drops).
    Clear(u8),
    /// Deal `n`'s other crates not opened yet are emptied.
    Empty(u8),
    /// Deal `n`'s other crates not opened yet are locked until an `unlock`.
    Lock(u8),
    /// Open floor `n`'s gate.
    Gate(u8),
    /// Late group `n` stands where the crate stands.
    Summon(u8),
    /// One member of late group `n`, drawn from the run's seed among those
    /// not yet standing or fallen, stands where the crate stands and is set
    /// on the character (Central Temenos 4th Floor's crates).
    Rouse(u8),
}

/// When a fight rule (`fight` rows) is due: each is a state of its monster
/// in a fight with the character, checked every tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// It fights the character (once a run).
    Engage,
    /// This many seconds after its first engagement, while it fights (once).
    After(u16),
    /// Its HP at `n` percent or below while it fights: once, and again every
    /// `repeat` seconds after while it fights (0: once).
    Hp(u8, u16),
    /// Each moment it fights (a `relay`).
    Relay,
}

/// What a fight rule does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightAction {
    /// Reserve group `n`'s members not standing stand (their bodies ready)
    /// and are set on the character.
    Call(u8),
    /// When no member of the group it relayed last stands (the second
    /// before any), the other stands and is set on the character (CS
    /// Apollyon's bosses' two support sets; one group twice relays it
    /// alone again).
    Relay(u8, u8),
    /// Deal `n`'s crates not opened are emptied (Proto-Ultima's
    /// engagement).
    Empty(u8),
}

/// A fight rule: what a monster's fight with the character does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    pub mob: u32,
    pub when: When,
    pub action: FightAction,
}

/// The bosses set on the character by a timer (CS Apollyon's AutoAggro).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Minutes between turns.
    pub minutes: u16,
    /// The monsters in turn order (owned ids).
    pub order: Vec<u32>,
}

/// A monster that cannot be targeted, nor engage, until a group's `n`th
/// fall (SE Apollyon's Evil Armory).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guard {
    pub mob: u32,
    pub group: u8,
    pub falls: u8,
}

/// A group whose members rise again where they fall (`reraise` rows; the
/// rule is [`crate::monster_reraise::Reraise`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Riser {
    pub group: u8,
    pub rule: crate::monster_reraise::Reraise,
    /// Each fall of a member pays one more Ancient Beastcoin for each time
    /// it rose before, up to this many (0: none).
    pub coins: u8,
}

/// A group's squads (`squads` rows): its members, in row order, split into
/// squads of these sizes; as the sector opens `draw` squads are drawn and
/// one member of each is marked (its fall fires the group's `marked`
/// rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squads {
    pub group: u8,
    pub draw: u8,
    pub sizes: Vec<u8>,
}

/// A condition on a group's rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    /// The entering character's race.
    Race(crate::attributes::Race),
    /// The day's element as the character first reaches the sector's day
    /// floor (the weekday: 0 Firesday .. 7 Darksday).
    Day(u8),
}

/// The elements of the days, Firesday first (LandSandBoat's
/// `VanadielDayElement`): the table's words for [`Cond::Day`].
pub const DAY_ELEMENTS: [&str; 8] = [
    "fire", "earth", "water", "wind", "ice", "thunder", "light", "dark",
];

/// One monster of a sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Mob {
    /// Owned entity id.
    pub id: u32,
    pub name: String,
    /// Where it stands (server frame: y is down).
    pub at: [f32; 3],
    pub levels: (u8, u8),
    /// The pool's look model (`asset_cache::monster_models`).
    pub model: u16,
    pub notorious: bool,
    /// An Armoury Crate mimic: it stands disguised until examined.
    pub mimic: bool,
    /// Its place is drawn at entry from the sector's posts.
    pub post: bool,
    pub floor: u8,
    pub group: u8,
    /// Its Ancient Beastcoin drop rate (thousandths).
    pub coin: u16,
}

/// One Armoury Crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crate {
    pub id: u32,
    pub kind: CrateKind,
    /// Its own place (server frame).
    pub at: [f32; 3],
    pub start: Start,
}

/// One floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// Arrival (server frame; ENGINE-AUTHORED).
    pub arrive: [f32; 3],
    /// The gate to the next floor: the portal entity and the middle of its
    /// trigger box (server frame); `None` on the last floor.
    pub gate: Option<(u32, [f32; 3])>,
}

/// One rule of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub group: u8,
    pub on: Trigger,
    pub action: Action,
}

/// One sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub key: String,
    pub name: String,
    pub zone: u16,
    /// The owned entry that offers it.
    pub entry: u32,
    pub minutes: u16,
    /// Minutes a time crate adds.
    pub extend: u16,
    /// The card key items it takes (any one, spent with the Cosmo-Cleanse).
    pub cards: Vec<u16>,
    /// The items traded at the entry (one each; LandSandBoat's
    /// `requiredItems`).
    pub chips: Vec<u16>,
    /// Where a win and a loss put the character out (server frame).
    pub win: [f32; 3],
    pub lose: [f32; 3],
    pub floors: Vec<Floor>,
    pub mobs: Vec<Mob>,
    pub rules: Vec<Rule>,
    pub crates: Vec<Crate>,
    /// Each item or loot crate's loot groups.
    pub loot: Vec<(u32, Vec<LootGroup>)>,
    /// The groups that do not stand from the entry (bit `group - 1`).
    pub late: u32,
    /// The places a `Start::Spot` crate is drawn from (server frame).
    pub spots: Vec<[f32; 3]>,
    /// Linked crates: opening one empties the others.
    pub links: Vec<Vec<u32>>,
    /// The places a `post` monster is drawn to (server frame).
    pub posts: Vec<[f32; 3]>,
    /// The groups' conditions: a group's rules fire only while all of its
    /// hold.
    pub conds: Vec<(u8, Cond)>,
    /// The floor whose first arrival takes the day's element.
    pub day_floor: Option<u8>,
    /// Deals: crates whose kinds (and an item crate's loot) are shuffled
    /// among them at entry, in their row's order.
    pub deals: Vec<Vec<u32>>,
    /// What opening the crate holding a role does (the role's crate id).
    pub opens: Vec<(u32, OnOpen)>,
    /// The reserve groups (bit `group - 1`; late as well): their members
    /// join the area unseen from the entry and stand when a fight rule
    /// calls them, again after they fall.
    pub reserve: u32,
    /// The fight rules (at most [`MAX_FIGHTS`]).
    pub fights: Vec<Fight>,
    /// The bosses a timer sets on the character.
    pub turn: Option<Turn>,
    /// The guarded monsters.
    pub guards: Vec<Guard>,
    /// The groups whose members rise again (one row a group).
    pub risers: Vec<Riser>,
    /// The groups' squads (one row a group).
    pub squads: Vec<Squads>,
}

/// An entry vortex or module: where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub name: String,
    /// Server frame.
    pub at: [f32; 3],
    pub rot: u8,
}

/// The parsed table.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    pub sectors: Vec<Sector>,
}

/// A server-frame place in the engine frame (y up).
pub fn engine(at: [f32; 3]) -> Vec3 {
    Vec3::new(at[0], -at[1], at[2])
}

/// How far a monster or crate may be set off its place to stand on floor:
/// the place itself, then rings of 1 to 4 m (eight bearings each). Some
/// of LandSandBoat's places (Temenos's Thrym and Goblin Warlord and the
/// crates beside them) sit over a gap in the owned collision with floor
/// all round (ENGINE-AUTHORED, as a battlefield's placement).
pub fn nudges() -> impl Iterator<Item = Vec2> {
    std::iter::once(Vec2::ZERO).chain((1..=4).flat_map(|r| {
        (0..8).map(move |b| {
            let a = b as f32 * std::f32::consts::FRAC_PI_4;
            Vec2::new(a.cos(), a.sin()) * r as f32
        })
    }))
}

impl Sector {
    /// The time limit in 60 Hz ticks.
    pub fn limit(&self) -> u32 {
        u32::from(self.minutes) * 60 * SECOND
    }
    /// Floor `n`'s arrival (1-based), engine frame.
    pub fn arrival(&self, floor: u8) -> Option<Vec3> {
        let f = self.floors.get(usize::from(floor).checked_sub(1)?)?;
        Some(engine(f.arrive))
    }
    /// Floor `n`'s gate: its portal and the middle of its box, engine frame.
    pub fn gate(&self, floor: u8) -> Option<(u32, Vec3)> {
        let f = self.floors.get(usize::from(floor).checked_sub(1)?)?;
        f.gate.map(|(id, at)| (id, engine(at)))
    }
    pub fn mob_index(&self, id: u32) -> Option<usize> {
        self.mobs.iter().position(|m| m.id == id)
    }
    pub fn crate_index(&self, id: u32) -> Option<usize> {
        self.crates.iter().position(|c| c.id == id)
    }
    /// Crate `id`'s loot groups (none for a time or recovery crate).
    pub fn loot_of(&self, id: u32) -> &[LootGroup] {
        self.loot
            .iter()
            .find(|(c, _)| *c == id)
            .map_or(&[], |(_, g)| g.as_slice())
    }
    /// Whether group `group` stands from the entry.
    pub fn stands_from_entry(&self, group: u8) -> bool {
        group >= 1 && self.late & (1 << (group - 1)) == 0
    }
    /// Whether group `group` is a reserve group.
    pub fn reserve_group(&self, group: u8) -> bool {
        (1..=MAX_GROUPS as u8).contains(&group) && self.reserve & (1 << (group - 1)) != 0
    }
    /// Group `group`'s reraise rule, if its members rise again.
    pub fn riser(&self, group: u8) -> Option<&Riser> {
        self.risers.iter().find(|r| r.group == group)
    }
    /// The members of group `group` (indices into the monsters).
    pub fn members(&self, group: u8) -> impl Iterator<Item = usize> + '_ {
        (0..self.mobs.len()).filter(move |i| self.mobs[*i].group == group)
    }
    /// The card label of the entry's menu: "Red Card" or "Red Card or
    /// Black Card".
    pub fn card_label(&self) -> String {
        self.cards
            .iter()
            .map(|c| crate::quest_log::key_item_name(*c))
            .collect::<Vec<_>>()
            .join(" or ")
    }
    /// Whether a place (engine frame) lies in the sector's footprint: within
    /// [`FOOTPRINT_MARGIN`] of the box round one of its floors (the floor's
    /// arrival, gate and monsters).
    pub fn holds(&self, at: Vec3) -> bool {
        let p = Vec2::new(at.x, at.z);
        (1..=self.floors.len() as u8).any(|n| {
            let f = &self.floors[usize::from(n) - 1];
            let places = std::iter::once(f.arrive)
                .chain(f.gate.map(|g| g.1))
                .chain(self.mobs.iter().filter(|m| m.floor == n).map(|m| m.at))
                .map(|p| Vec2::new(p[0], p[2]));
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for q in places {
                lo = lo.min(q);
                hi = hi.max(q);
            }
            p.cmpge(lo - FOOTPRINT_MARGIN).all() && p.cmple(hi + FOOTPRINT_MARGIN).all()
        })
    }
}

fn parse(text: &str) -> Result<Table, String> {
    let mut out: Vec<Sector> = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("limbus-sectors.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad("number"))
        };
        let int = |s: &str| s.parse::<u32>().map_err(|_| bad("integer"));
        let small = |s: &str| u8::try_from(int(s)?).map_err(|_| bad("small integer"));
        let short = |s: &str| u16::try_from(int(s)?).map_err(|_| bad("integer"));
        let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| bad("id"));
        let point = |x: &str, y: &str, z: &str| -> Result<[f32; 3], String> {
            Ok([float(x)?, float(y)?, float(z)?])
        };
        if f[0] == "entry" {
            let ["entry", zone, id, name, x, y, z, rot] = f[..] else {
                return Err(bad("entry columns"));
            };
            let zone = short(zone)?;
            let id = hex(id)?;
            if zone != crate::limbus::APOLLYON && zone != crate::limbus::TEMENOS
                || id >> 12 != 0x01000 | u32::from(zone)
                || name.is_empty()
                || entries.iter().any(|e| e.id == id)
            {
                return Err(bad("entry"));
            }
            entries.push(Entry {
                zone,
                id,
                name: name.into(),
                at: point(x, y, z)?,
                rot: small(rot)?,
            });
            continue;
        }
        if f[0] == "sector" {
            let ["sector", key, zone, entry, minutes, extend, cards, name] = f[..] else {
                return Err(bad("sector columns"));
            };
            if out.iter().any(|s| s.key == key) || name.is_empty() {
                return Err(bad("sector key"));
            }
            let zone = short(zone)?;
            let entry = hex(entry)?;
            if !entries.iter().any(|e| e.zone == zone && e.id == entry) {
                return Err(bad("an entry with no entry row"));
            }
            let cards = cards
                .split(',')
                .map(short)
                .collect::<Result<Vec<u16>, String>>()?;
            if cards.is_empty()
                || cards.iter().any(|c| {
                    ![
                        crate::limbus::WHITE_CARD,
                        crate::limbus::RED_CARD,
                        crate::limbus::BLACK_CARD,
                    ]
                    .contains(c)
                })
            {
                return Err(bad("card"));
            }
            let (minutes, extend) = (short(minutes)?, short(extend)?);
            if !(1..=90).contains(&minutes) || extend > 30 {
                return Err(bad("time"));
            }
            out.push(Sector {
                key: key.into(),
                name: name.into(),
                zone,
                entry,
                minutes,
                extend,
                cards,
                chips: Vec::new(),
                win: [0.; 3],
                lose: [0.; 3],
                floors: Vec::new(),
                mobs: Vec::new(),
                rules: Vec::new(),
                crates: Vec::new(),
                loot: Vec::new(),
                late: 0,
                spots: Vec::new(),
                links: Vec::new(),
                posts: Vec::new(),
                conds: Vec::new(),
                day_floor: None,
                deals: Vec::new(),
                opens: Vec::new(),
                reserve: 0,
                fights: Vec::new(),
                turn: None,
                guards: Vec::new(),
                risers: Vec::new(),
                squads: Vec::new(),
            });
            continue;
        }
        let key = f.get(1).copied().unwrap_or("");
        let Some(s) = out.iter_mut().find(|s| s.key == key) else {
            return Err(bad("row before its sector"));
        };
        let in_zone = |id: u32| id >> 12 == 0x01000 | u32::from(s.zone) && id & 0xfff != 0;
        match f[..] {
            ["exit", _, kind, x, y, z] => {
                let at = point(x, y, z)?;
                match kind {
                    "win" => s.win = at,
                    "lose" => s.lose = at,
                    _ => return Err(bad("exit kind")),
                }
            }
            ["chip", _, item] => {
                let item = short(item)?;
                if crate::inventory::Item::decode(u32::from(item)).is_err()
                    || s.chips.contains(&item)
                {
                    return Err(bad("chip"));
                }
                s.chips.push(item);
            }
            ["floor", _, floor, x, y, z, gate, gx, gy, gz] => {
                if usize::from(small(floor)?) != s.floors.len() + 1 {
                    return Err(bad("floors out of order"));
                }
                let gate = match gate {
                    "-" => None,
                    g => {
                        let id = hex(g)?;
                        if !in_zone(id) {
                            return Err(bad("gate of another zone"));
                        }
                        Some((id, point(gx, gy, gz)?))
                    }
                };
                s.floors.push(Floor {
                    arrive: point(x, y, z)?,
                    gate,
                });
            }
            ["group", _, group, on, action, arg] => {
                let on = match on {
                    "death" => Trigger::Death,
                    "random" => Trigger::Random(0),
                    "random2" => Trigger::Random(1),
                    "random3" => Trigger::Random(2),
                    "random4" => Trigger::Random(3),
                    "open" => Trigger::Open(0),
                    "open2" => Trigger::Open(1),
                    "open3" => Trigger::Open(2),
                    "open4" => Trigger::Open(3),
                    "all" => Trigger::All,
                    "struck" => Trigger::Struck,
                    "marked" => Trigger::Marked,
                    n if n.starts_with("chance") => match small(&n["chance".len()..]) {
                        Ok(n) if n > 1 => Trigger::Chance(n),
                        _ => return Err(bad("trigger")),
                    },
                    n => match small(n) {
                        Ok(n) if n > 0 => Trigger::Count(n),
                        _ => return Err(bad("trigger")),
                    },
                };
                let action = match action {
                    "gate" => Action::Gate(small(arg)?),
                    "crate" => Action::Crate(hex(arg)?),
                    "drop" => Action::Drop(hex(arg)?),
                    "call" => Action::Call(small(arg)?),
                    "add" => match small(arg)? {
                        0 => return Err(bad("add")),
                        n => Action::Add(n),
                    },
                    "swap" => Action::Swap(hex(arg)?),
                    "strike" => Action::Strike(hex(arg)?),
                    "time" => match small(arg)? {
                        n @ 1..=30 => Action::Time(n),
                        _ => return Err(bad("time")),
                    },
                    "summon" => Action::Summon(small(arg)?),
                    "next" => match small(arg)? {
                        0 => return Err(bad("next")),
                        n => Action::Next(n),
                    },
                    "unlock" => {
                        let (deal, gate) = match arg.split_once(',') {
                            Some((d, g)) => (small(d)?, small(g)?),
                            None => (small(arg)?, 0),
                        };
                        if deal == 0 {
                            return Err(bad("unlock"));
                        }
                        Action::Unlock(deal, gate)
                    }
                    _ => return Err(bad("action")),
                };
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.rules.push(Rule { group, on, action });
            }
            ["late", _, group] => {
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.late |= 1 << (group - 1);
            }
            ["reserve", _, group] => {
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                s.late |= 1 << (group - 1);
                s.reserve |= 1 << (group - 1);
            }
            ["fight", _, mob, when, action, arg] => {
                let mob = hex(mob)?;
                let seconds = |n: &str| {
                    u16::try_from(int(n)?)
                        .ok()
                        .filter(|s| (1..=3600).contains(s))
                        .ok_or_else(|| bad("fight seconds"))
                };
                let when = match when {
                    "engage" => When::Engage,
                    "relay" => When::Relay,
                    w if w.starts_with("after") => When::After(seconds(&w["after".len()..])?),
                    w if w.starts_with("hp") => {
                        let (pct, repeat) = match w["hp".len()..].split_once('/') {
                            Some((p, r)) => (small(p)?, seconds(r)?),
                            None => (small(&w["hp".len()..])?, 0),
                        };
                        if !(1..=99).contains(&pct) {
                            return Err(bad("fight hp"));
                        }
                        When::Hp(pct, repeat)
                    }
                    _ => return Err(bad("fight when")),
                };
                let action = match action {
                    "call" => FightAction::Call(small(arg)?),
                    "empty" => FightAction::Empty(small(arg)?),
                    "relay" => {
                        let (a, b) = arg.split_once(',').ok_or_else(|| bad("relay"))?;
                        FightAction::Relay(small(a)?, small(b)?)
                    }
                    _ => return Err(bad("fight action")),
                };
                if (when == When::Relay) != matches!(action, FightAction::Relay(..)) {
                    return Err(bad("a relay fight rule"));
                }
                s.fights.push(Fight { mob, when, action });
            }
            ["turn", _, minutes, ref ids @ ..] => {
                let minutes = short(minutes)?;
                let order = ids
                    .iter()
                    .map(|i| hex(i))
                    .collect::<Result<Vec<u32>, String>>()?;
                if s.turn.is_some() || !(1..=60).contains(&minutes) || order.len() < 2 {
                    return Err(bad("turn"));
                }
                s.turn = Some(Turn { minutes, order });
            }
            ["guard", _, mob, group, falls] => {
                let (group, falls) = (small(group)?, small(falls)?);
                if group == 0 || usize::from(group) > MAX_GROUPS || falls == 0 {
                    return Err(bad("guard"));
                }
                s.guards.push(Guard {
                    mob: hex(mob)?,
                    group,
                    falls,
                });
            }
            ["reraise", _, group, times, chance, hp, seconds, coins] => {
                let group = small(group)?;
                let rule = crate::monster_reraise::Reraise::parse(times, chance, hp, seconds)
                    .map_err(|e| bad(&e))?;
                let coins = small(coins)?;
                if group == 0
                    || usize::from(group) > MAX_GROUPS
                    || coins > 10
                    || s.riser(group).is_some()
                {
                    return Err(bad("reraise"));
                }
                s.risers.push(Riser { group, rule, coins });
            }
            ["squads", _, group, draw, sizes] => {
                let (group, draw) = (small(group)?, small(draw)?);
                let sizes = sizes
                    .split(',')
                    .map(small)
                    .collect::<Result<Vec<u8>, String>>()?;
                if group == 0
                    || usize::from(group) > MAX_GROUPS
                    || draw == 0
                    || usize::from(draw) > sizes.len()
                    || sizes.contains(&0)
                    || s.squads.iter().any(|q| q.group == group)
                {
                    return Err(bad("squads"));
                }
                s.squads.push(Squads { group, draw, sizes });
            }
            ["spot", _, x, y, z] => s.spots.push(point(x, y, z)?),
            ["post", _, x, y, z] => s.posts.push(point(x, y, z)?),
            ["day", _, floor] => {
                let floor = small(floor)?;
                if floor == 0 || s.day_floor.is_some() {
                    return Err(bad("day floor"));
                }
                s.day_floor = Some(floor);
            }
            ["when", _, group, what, value] => {
                let group = small(group)?;
                if group == 0 || usize::from(group) > MAX_GROUPS {
                    return Err(bad("group"));
                }
                use crate::attributes::Race;
                let cond = match (what, value) {
                    ("race", "hume") => Cond::Race(Race::Hume),
                    ("race", "elvaan") => Cond::Race(Race::Elvaan),
                    ("race", "tarutaru") => Cond::Race(Race::Tarutaru),
                    ("race", "mithra") => Cond::Race(Race::Mithra),
                    ("race", "galka") => Cond::Race(Race::Galka),
                    ("day", e) => match DAY_ELEMENTS.iter().position(|d| *d == e) {
                        Some(d) => Cond::Day(d as u8),
                        None => return Err(bad("day element")),
                    },
                    _ => return Err(bad("condition")),
                };
                s.conds.push((group, cond));
            }
            ["opens", _, id, action, arg] => {
                let id = hex(id)?;
                let n = small(arg)?;
                if n == 0 {
                    return Err(bad("opens"));
                }
                let action = match action {
                    "clear" => OnOpen::Clear(n),
                    "empty" => OnOpen::Empty(n),
                    "lock" => OnOpen::Lock(n),
                    "gate" => OnOpen::Gate(n),
                    "summon" => OnOpen::Summon(n),
                    "rouse" => OnOpen::Rouse(n),
                    _ => return Err(bad("opens action")),
                };
                s.opens.push((id, action));
            }
            ["deal", _, ref ids @ ..] => {
                let ids = ids
                    .iter()
                    .map(|i| hex(i))
                    .collect::<Result<Vec<u32>, String>>()?;
                if ids.len() < 2 {
                    return Err(bad("deal"));
                }
                s.deals.push(ids);
            }
            ["link", _, ref ids @ ..] => {
                let ids = ids
                    .iter()
                    .map(|i| hex(i))
                    .collect::<Result<Vec<u32>, String>>()?;
                if ids.len() < 2 {
                    return Err(bad("link"));
                }
                s.links.push(ids);
            }
            ["mob", _, floor, group, id, name, x, y, z, at, lo, hi, model, kind, coin] => {
                let id = hex(id)?;
                let levels = (small(lo)?, small(hi)?);
                let (notorious, mimic) = match kind {
                    "nm" => (true, false),
                    "troop" => (false, false),
                    "mimic" => (false, true),
                    _ => return Err(bad("kind")),
                };
                if !in_zone(id)
                    || name.is_empty()
                    || !matches!(at, "spawn" | "path" | "post")
                    || levels.0 == 0
                    || levels.0 > levels.1
                    || levels.1 > 120
                {
                    return Err(bad("mob"));
                }
                let coin = short(coin)?;
                if coin > 1000 {
                    return Err(bad("coin rate"));
                }
                s.mobs.push(Mob {
                    id,
                    name: name.into(),
                    at: point(x, y, z)?,
                    levels,
                    model: short(model)?,
                    notorious,
                    mimic,
                    post: at == "post",
                    floor: small(floor)?,
                    group: small(group)?,
                    coin,
                });
            }
            ["crate", _, id, kind, x, y, z, start] => {
                let id = hex(id)?;
                let kind = match kind {
                    "item" => CrateKind::Item,
                    "time" => CrateKind::Time,
                    "recover" => CrateKind::Recover,
                    "loot" => CrateKind::Loot,
                    "mystic" => CrateKind::Mystic,
                    _ => return Err(bad("crate kind")),
                };
                let start = match start {
                    "shown" => Start::Shown,
                    "hidden" => Start::Hidden,
                    "spot" => Start::Spot,
                    _ => return Err(bad("crate start")),
                };
                if !in_zone(id) {
                    return Err(bad("crate of another zone"));
                }
                s.crates.push(Crate {
                    id,
                    kind,
                    at: point(x, y, z)?,
                    start,
                });
            }
            ["loot", _, crate_id, group, rolls, item, weight] => {
                let crate_id = hex(crate_id)?;
                let group = small(group)?;
                let row = Loot {
                    item: short(item)?,
                    weight: short(weight)?,
                    amount: 1,
                };
                if row.weight == 0 || row.item == crate::bcnm::GIL {
                    return Err(bad("loot row"));
                }
                let rolls = small(rolls)?;
                let groups = match s.loot.iter_mut().find(|(c, _)| *c == crate_id) {
                    Some((_, g)) => g,
                    None => {
                        s.loot.push((crate_id, Vec::new()));
                        &mut s.loot.last_mut().unwrap().1
                    }
                };
                if usize::from(group) == groups.len() + 1 {
                    groups.push(LootGroup {
                        rolls,
                        rows: Vec::new(),
                    });
                } else if usize::from(group) != groups.len() {
                    return Err(bad("loot groups out of order"));
                }
                let g = groups.last_mut().unwrap();
                if g.rolls != rolls || rolls == 0 {
                    return Err(bad("loot rolls"));
                }
                g.rows.push(row);
            }
            _ => return Err(bad("row")),
        }
    }
    for s in &out {
        check(s)?;
    }
    // A monster or crate belongs to one sector.
    let mut ids: Vec<u32> = out
        .iter()
        .flat_map(|s| {
            s.mobs
                .iter()
                .map(|m| m.id)
                .chain(s.crates.iter().map(|c| c.id))
        })
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != all || out.len() > usize::from(u8::MAX - ENTER) {
        return Err("limbus-sectors.tsv: an id in two places".into());
    }
    if entries.iter().any(|e| !out.iter().any(|s| s.entry == e.id)) {
        return Err("limbus-sectors.tsv: an entry that offers no sector".into());
    }
    Ok(Table {
        entries,
        sectors: out,
    })
}

/// A sector's shape: every floor but the last has a gate a rule (a fall's,
/// an unlock's or a crate's) opens, every crate a rule shows is a hidden
/// crate, every late group is called (or its members added, or a crate
/// summons it), a group has members for its draws, an added
/// monster is a late one, a mimic group is all mimics and only its
/// examination swaps, the spot crates have spots and the post monsters
/// posts, a condition's group has members and a day condition a day floor,
/// the links name the sector's crates, an `opens` row names a crate, a
/// floor and a deal of the sector and summons a late group, a fall's
/// summon stands another late group, a reraise group has members and is
/// no reserve, a group's squads split all its members and its `marked`
/// rules have squads, one loot crate, the bounds of the run's bit sets.
fn check(s: &Sector) -> Result<(), String> {
    let bad = |what: &str| format!("limbus sector {}: {what}", s.key);
    let floors = s.floors.len();
    if floors == 0
        || floors > MAX_FLOORS
        || s.mobs.is_empty()
        || s.mobs.len() > MAX_MOBS
        || s.crates.len() > MAX_CRATES
        || s.win == [0.; 3]
        || s.lose == [0.; 3]
    {
        return Err(bad("shape"));
    }
    for (i, f) in s.floors.iter().enumerate() {
        let last = i + 1 == floors;
        if f.gate.is_some() == last {
            return Err(bad("gates"));
        }
        let n = i as u8 + 1;
        if !last
            && !s.rules.iter().any(|r| {
                r.action == Action::Gate(n) || matches!(r.action, Action::Unlock(_, g) if g == n)
            })
            && !s.opens.iter().any(|(_, o)| *o == OnOpen::Gate(n))
        {
            return Err(bad("a gate no rule opens"));
        }
    }
    for m in &s.mobs {
        if m.floor == 0
            || usize::from(m.floor) > floors
            || m.group == 0
            || usize::from(m.group) > MAX_GROUPS
        {
            return Err(bad("mob floor or group"));
        }
    }
    let members = |g: u8| s.mobs.iter().filter(|m| m.group == g).count();
    for r in &s.rules {
        if members(r.group) == 0 {
            return Err(bad("a rule of no group"));
        }
        let mimics = s
            .mobs
            .iter()
            .filter(|m| m.group == r.group)
            .all(|m| m.mimic);
        if matches!(r.on, Trigger::Open(_)) != matches!(r.action, Action::Swap(_))
            || matches!(r.on, Trigger::Open(_)) && !mimics
        {
            return Err(bad("an examination that swaps no mimic"));
        }
        if r.on == Trigger::Struck && !matches!(r.action, Action::Add(_)) {
            return Err(bad("a struck rule that adds no monster"));
        }
        if r.on == Trigger::Marked && !s.squads.iter().any(|q| q.group == r.group) {
            return Err(bad("a marked rule of a group with no squads"));
        }
        match r.on {
            Trigger::Random(d) | Trigger::Open(d) if usize::from(d) >= members(r.group) => {
                return Err(bad("more draws than members"))
            }
            Trigger::Count(n) if usize::from(n) > members(r.group) => {
                return Err(bad("a count past the group"))
            }
            _ => {}
        }
        match r.action {
            Action::Gate(n) if n == 0 || usize::from(n) >= floors => return Err(bad("gate rule")),
            Action::Crate(id) | Action::Drop(id) | Action::Swap(id) => {
                let c = s
                    .crates
                    .iter()
                    .find(|c| c.id == id)
                    .ok_or_else(|| bad("a rule's crate"))?;
                if c.start == Start::Shown {
                    return Err(bad("a rule shows a shown crate"));
                }
            }
            Action::Call(g) if s.stands_from_entry(g) || members(g) == 0 => {
                return Err(bad("a call of a group standing from the entry"))
            }
            Action::Summon(g)
                if g == r.group
                    || s.stands_from_entry(g)
                    || s.reserve_group(g)
                    || members(g) == 0 =>
            {
                return Err(bad("a summon of a group standing from the entry"))
            }
            Action::Next(n) | Action::Unlock(n, _) if usize::from(n) > s.deals.len() => {
                return Err(bad("a next or unlock of no deal"))
            }
            Action::Unlock(_, g) if usize::from(g) >= floors => return Err(bad("unlock gate")),
            Action::Strike(id) => {
                let k = s
                    .mob_index(id)
                    .ok_or_else(|| bad("a strike of no monster"))?;
                if s.mobs[k].group == r.group {
                    return Err(bad("a strike of its own group"));
                }
            }
            Action::Add(n) => {
                for m in s.mobs.iter().filter(|m| m.group == r.group) {
                    let added = s
                        .mobs
                        .iter()
                        .find(|a| a.id == m.id + u32::from(n))
                        .ok_or_else(|| bad("an add of no monster"))?;
                    if added.group == r.group || s.stands_from_entry(added.group) {
                        return Err(bad("an add of a monster standing from the entry"));
                    }
                }
            }
            _ => {}
        }
    }
    let added = |g: u8| {
        s.rules.iter().any(|r| match r.action {
            Action::Add(n) => s.mobs.iter().filter(|m| m.group == r.group).any(|m| {
                s.mob_index(m.id + u32::from(n))
                    .is_some_and(|a| s.mobs[a].group == g)
            }),
            _ => false,
        })
    };
    for g in 1..=MAX_GROUPS as u8 {
        let late = !s.stands_from_entry(g);
        if late
            && (members(g) == 0
                || !(s
                    .rules
                    .iter()
                    .any(|r| r.action == Action::Call(g) || r.action == Action::Summon(g))
                    || added(g)
                    || s.opens
                        .iter()
                        .any(|(_, o)| *o == OnOpen::Summon(g) || *o == OnOpen::Rouse(g))
                    || s.fights.iter().any(|f| match f.action {
                        FightAction::Call(c) => c == g,
                        FightAction::Relay(a, b) => a == g || b == g,
                        FightAction::Empty(_) => false,
                    }))
                || s.rules
                    .iter()
                    .any(|r| r.group == g && r.action == Action::Call(g)))
        {
            return Err(bad("a late group nothing calls"));
        }
    }
    for c in &s.crates {
        let has_loot = !s.loot_of(c.id).is_empty();
        if has_loot != matches!(c.kind, CrateKind::Item | CrateKind::Loot) {
            return Err(bad("crate loot"));
        }
    }
    for g in 1..=MAX_GROUPS as u8 {
        let mut group = s.mobs.iter().filter(|m| m.group == g);
        let mimic = group.clone().any(|m| m.mimic);
        if mimic && (!group.all(|m| m.mimic) || !s.stands_from_entry(g)) {
            return Err(bad("a mimic group"));
        }
    }
    let dealt: Vec<u32> = s.deals.iter().flatten().copied().collect();
    for (i, id) in dealt.iter().enumerate() {
        let c = s
            .crate_index(*id)
            .ok_or_else(|| bad("a deal of no crate"))?;
        if s.crates[c].start == Start::Spot || dealt[..i].contains(id) {
            return Err(bad("a deal crate"));
        }
    }
    for (id, o) in &s.opens {
        if s.crate_index(*id).is_none() {
            return Err(bad("an opens row of no crate"));
        }
        match *o {
            OnOpen::Clear(n) if usize::from(n) > floors => return Err(bad("a clear of no floor")),
            OnOpen::Gate(n) if usize::from(n) >= floors => return Err(bad("opens gate")),
            OnOpen::Empty(n) | OnOpen::Lock(n) if usize::from(n) > s.deals.len() => {
                return Err(bad("an opens row of no deal"))
            }
            OnOpen::Summon(g) | OnOpen::Rouse(g)
                if s.stands_from_entry(g) || s.reserve_group(g) || members(g) == 0 =>
            {
                return Err(bad("a summon of a group standing from the entry"))
            }
            _ => {}
        }
    }
    // The fight rules: a monster of the sector, reserve groups called, a
    // deal emptied; a reserve group is called by a fight rule only.
    if s.fights.len() > MAX_FIGHTS {
        return Err(bad("too many fight rules"));
    }
    for f in &s.fights {
        if s.mob_index(f.mob).is_none() {
            return Err(bad("a fight rule of no monster"));
        }
        let groups = match f.action {
            FightAction::Call(g) => [g, g],
            FightAction::Relay(a, b) => [a, b],
            FightAction::Empty(d) if d == 0 || usize::from(d) > s.deals.len() => {
                return Err(bad("a fight rule's deal"))
            }
            FightAction::Empty(_) => continue,
        };
        if groups
            .iter()
            .any(|g| !s.reserve_group(*g) || members(*g) == 0)
        {
            return Err(bad("a fight rule's group"));
        }
    }
    for g in 1..=MAX_GROUPS as u8 {
        if s.reserve_group(g)
            && (s.rules.iter().any(|r| {
                r.group == g
                    || matches!(r.action, Action::Call(c) | Action::Summon(c) if c == g)
                    || added(g)
            }) || s.mobs.iter().any(|m| m.group == g && (m.mimic || m.post)))
        {
            return Err(bad("a reserve group a fall or its own rules move"));
        }
    }
    if let Some(t) = &s.turn {
        let mut order = t.order.clone();
        order.sort_unstable();
        order.dedup();
        if order.len() != t.order.len() || t.order.iter().any(|id| s.mob_index(*id).is_none()) {
            return Err(bad("turn"));
        }
    }
    for g in &s.guards {
        if s.mob_index(g.mob).is_none() || usize::from(g.falls) > members(g.group) {
            return Err(bad("guard"));
        }
    }
    // A riser group has members and stands as a group of its own: no
    // reserve call, mimic or post moves it.
    for r in &s.risers {
        if members(r.group) == 0
            || s.reserve_group(r.group)
            || s.mobs
                .iter()
                .any(|m| m.group == r.group && (m.mimic || m.post))
        {
            return Err(bad("a reraise group"));
        }
    }
    // A group's squads split all its members.
    for q in &s.squads {
        let total: usize = q.sizes.iter().map(|n| usize::from(*n)).sum();
        if members(q.group) == 0 || total != members(q.group) {
            return Err(bad("squads"));
        }
    }
    let posted = s.mobs.iter().filter(|m| m.post).count();
    if posted > s.posts.len() || (posted == 0) != s.posts.is_empty() {
        return Err(bad("posts"));
    }
    for (g, cond) in &s.conds {
        if members(*g) == 0 {
            return Err(bad("a condition of no group"));
        }
        if matches!(cond, Cond::Day(_)) && s.day_floor.is_none() {
            return Err(bad("a day condition with no day floor"));
        }
    }
    if s.day_floor.is_some_and(|f| usize::from(f) > floors)
        || s.day_floor.is_some() && !s.conds.iter().any(|(_, c)| matches!(c, Cond::Day(_)))
    {
        return Err(bad("day floor"));
    }
    let spot_crates = s.crates.iter().filter(|c| c.start == Start::Spot).count();
    if spot_crates > s.spots.len() || (spot_crates == 0) != s.spots.is_empty() {
        return Err(bad("spots"));
    }
    if s.links
        .iter()
        .flatten()
        .any(|id| s.crate_index(*id).is_none())
    {
        return Err(bad("a link of no crate"));
    }
    if s.loot.iter().any(|(c, _)| s.crate_index(*c).is_none())
        || s.crates
            .iter()
            .filter(|c| c.kind == CrateKind::Loot)
            .count()
            != 1
    {
        return Err(bad("loot crates"));
    }
    Ok(())
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("content/lsb/limbus-sectors.tsv"))
}

/// Every sector, in table order (the index of [`Run::sector`]).
pub fn sectors() -> &'static [Sector] {
    &table().sectors
}

pub fn sector(index: usize) -> Option<&'static Sector> {
    sectors().get(index)
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// The entries, in table order (the index of
/// `warp_network::Role::LimbusEntry`).
pub fn entries() -> &'static [Entry] {
    &table().entries
}

/// Whether warp action `index` enters a sector (`ENTER + sector index`).
pub fn action(index: u8) -> bool {
    index >= ENTER && sector(usize::from(index - ENTER)).is_some()
}

/// The sectors entry `id` of `zone` offers (indices).
pub fn at_entry(zone: u16, id: u32) -> impl Iterator<Item = usize> {
    sectors()
        .iter()
        .enumerate()
        .filter(move |(_, s)| s.zone == zone && s.entry == id)
        .map(|(i, _)| i)
}

/// The sector and index of monster `id`.
pub fn mob(id: u32) -> Option<(usize, usize)> {
    sectors()
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.mob_index(id).map(|m| (i, m)))
}

/// The sector and index of crate `id` of `zone`.
pub fn crate_of(zone: u16, id: u32) -> Option<(usize, usize)> {
    sectors()
        .iter()
        .enumerate()
        .filter(|(_, s)| s.zone == zone)
        .find_map(|(i, s)| s.crate_index(id).map(|c| (i, c)))
}

/// The crates of `zone` (session objects of the area).
pub fn markers(zone: u16) -> impl Iterator<Item = &'static Crate> {
    sectors()
        .iter()
        .filter(move |s| s.zone == zone)
        .flat_map(|s| s.crates.iter())
}

/// The mimics of `zone`: monsters whose disguise, an Armoury Crate, is a
/// session object of the area until examined.
pub fn mimics(zone: u16) -> impl Iterator<Item = &'static Mob> {
    sectors()
        .iter()
        .filter(move |s| s.zone == zone)
        .flat_map(|s| s.mobs.iter().filter(|m| m.mimic))
}

/// The sector and index of mimic `id` of `zone`.
pub fn mimic_of(zone: u16, id: u32) -> Option<(usize, usize)> {
    mob(id).filter(|(s, m)| sectors()[*s].zone == zone && sectors()[*s].mobs[*m].mimic)
}

/// Whether `id` of `zone` is one of its sectors' crates or a mimic's
/// disguise (an object; a woken mimic is a monster of the population).
pub fn actor(zone: u16, id: u32) -> bool {
    crate_of(zone, id).is_some() || mimic_of(zone, id).is_some()
}

/// The sectors' monsters as quest monsters (`crate::quest_spawns`).
pub fn spawns() -> impl Iterator<Item = crate::quest_spawns::Spawn> {
    sectors().iter().flat_map(|s| {
        s.mobs.iter().map(move |m| crate::quest_spawns::Spawn {
            zone: s.zone,
            id: m.id,
            name: m.name.clone(),
            at: engine(m.at),
            levels: m.levels,
            model: m.model,
            caller: crate::quest_spawns::Caller::Limbus,
            troop: !m.notorious,
        })
    })
}

/// A logged sector event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Sector `index` entered with card key item `card` (it, the
    /// Cosmo-Cleanse and the sector's chips spent).
    Entered(u8, u16),
    /// Seconds left (a warning).
    TimeLeft(u32),
    /// Floor `n`'s gate opened, with the minutes left.
    Gate(u8, u32),
    /// Carried to floor `n`.
    Floor(u8),
    /// A time crate added this many minutes; the minutes left.
    Extended(u16, u32),
    /// A recovery crate restored HP and MP.
    Recovered,
    /// An examined Armoury Crate was a mimic.
    Mimic,
    /// Loot rows the engine does not carry, left out of a crate.
    LeftOut(u8),
    /// Opening a crate sent the floor's monsters away.
    Away,
    /// Opening a crate locked the floor's other crates.
    Locked,
    /// A monster rose where an opened crate stood.
    Summoned,
    /// The floor's locked crates can be opened again.
    Unlocked,
    /// A monster called others to its side in its fight.
    Called,
    /// A monster turned on the character (a timer set it on).
    Turned,
    /// A monster was struck down by another's fall.
    Struck,
    /// The crates not yet opened vanished.
    Vanished,
    /// A fallen monster rose again where it fell.
    Rose,
    Won(u8),
    TimedOut(u8),
    Fell(u8),
    /// It cannot be entered now (another battle, a round, a fall).
    Busy,
    /// No standable floor at the arrival (nothing spent).
    NoFloor,
}

impl Event {
    fn name(index: u8) -> &'static str {
        sector(usize::from(index)).map_or("the sector", |s| s.name.as_str())
    }
    /// The battle log line (engine text).
    pub fn line(self) -> String {
        match self {
            Self::Entered(i, card) => {
                let s = sector(usize::from(i));
                let chips = s.map_or(String::new(), |s| {
                    s.chips
                        .iter()
                        .filter_map(|c| crate::inventory::Item::decode(u32::from(*c)).ok())
                        .map(|c| format!(", the {}", c.label()))
                        .collect()
                });
                format!(
                    "The {}{chips} and the Cosmo-Cleanse are spent. You enter {}: {} minutes.",
                    crate::quest_log::key_item_name(card),
                    Self::name(i),
                    s.map_or(0, |s| s.minutes),
                )
            }
            Self::TimeLeft(s) if s >= 60 => format!("{} minute(s) remain in Limbus.", s / 60),
            Self::TimeLeft(s) => format!("{s} seconds remain in Limbus."),
            Self::Gate(n, m) => format!("A vortex opens on floor {n} ({m} minute(s) remain)."),
            Self::Floor(n) => format!("You are carried to floor {n}."),
            Self::Extended(add, left) => format!(
                "Your time in Limbus is extended by {add} minutes ({left} minute(s) remain)."
            ),
            Self::Recovered => "The crate restores your HP and MP.".into(),
            Self::Mimic => "The Armoury Crate was a mimic!".into(),
            Self::LeftOut(n) => format!("{n} reward(s) the engine does not carry are left out."),
            Self::Away => "The monsters of this floor fade away.".into(),
            Self::Locked => "The other Armoury Crates of this floor are locked.".into(),
            Self::Summoned => "Something rises from the Armoury Crate!".into(),
            Self::Unlocked => "The locked Armoury Crates can be opened again.".into(),
            Self::Called => "Reinforcements answer the call!".into(),
            Self::Turned => "Another foe turns on you!".into(),
            Self::Struck => "A monster is struck down where it stands!".into(),
            Self::Vanished => "The Armoury Crates vanish.".into(),
            Self::Rose => "A fallen foe rises again!".into(),
            Self::Won(i) => format!("{} is cleared. You will be carried out.", Self::name(i)),
            Self::TimedOut(i) => format!(
                "{}: time is up. You are carried out of Limbus.",
                Self::name(i)
            ),
            Self::Fell(i) => format!("{}: you have fallen. The sector is lost.", Self::name(i)),
            Self::Busy => "The sector cannot be entered now; nothing is spent.".into(),
            Self::NoFloor => "The sector cannot be entered here; nothing is spent.".into(),
        }
    }
}

/// How a run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Open,
    Won,
    TimedOut,
    Fell,
}

/// What opening a crate did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// Not shown yet (or not this run's sector).
    Sealed,
    /// Opened before (or a linked crate was, or a rule emptied it).
    Empty,
    /// Shown, but locked until a rule unlocks it.
    Locked,
    /// A mystic crate: it held nothing (its rules did what it does).
    Mystic,
    /// The time limit grew by this many minutes.
    Time(u16),
    Recover,
    /// An item crate's loot groups.
    Item(&'static [LootGroup]),
    /// The loot crate's groups; the sector is won.
    Loot(&'static [LootGroup]),
}

/// Where a crate a fall shows stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// At this place (server frame): its own, or its drawn spot.
    At([f32; 3]),
    /// At the falling monster's place.
    Fallen,
}

/// What a monster's fall did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fall {
    /// The events to log.
    pub events: Vec<Event>,
    /// The crates it showed and where.
    pub shown: Vec<(u32, Place)>,
    /// Whether it called a late group or added a monster.
    pub called: bool,
    /// Whether it will rise again (a `reraise` group's fall that raised
    /// it: no rule fired, and it is no defeat).
    pub rose: bool,
    /// How many times it rose before this fall.
    pub risen: u8,
}

/// What examining a sector's mimic did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// Not a disguised mimic of the open run.
    Sealed,
    /// It left; this crate shows at its place (server frame).
    Swap(u32, [f32; 3]),
    /// It wakes: a monster that stands where it was.
    Woke,
}

/// A sector under way (session state, never saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The sector's table index.
    pub sector: u8,
    /// The floor the character is on (1-based).
    pub floor: u8,
    pub phase: Phase,
    /// Ticks left.
    remaining: u32,
    /// Gates open (bit `n - 1`: floor `n`'s).
    gates: u8,
    /// Defeated monsters (bit: the sector's monster index).
    defeated: u64,
    /// Crates shown and opened (bit: the sector's crate index).
    shown: u64,
    opened: u64,
    /// Crates locked by an `opens` rule until an `unlock` (bit: the
    /// sector's crate index).
    locked: u64,
    /// Each group's drawn members (index + 1 into the sector's monsters; 0
    /// none): the ones whose falls fire its `random` rules.
    drawn: [[u8; DRAWS]; MAX_GROUPS],
    /// Each group's falls so far.
    falls: [u8; MAX_GROUPS],
    /// The groups standing (bit `group - 1`).
    called: u32,
    /// Monsters standing on their own (bit: the sector's monster index): an
    /// added monster, a woken mimic.
    raised: u64,
    /// Each monster's place (server frame, centimetres): its row's, its
    /// drawn post or where its adder fell.
    place: [[i32; 3]; MAX_MOBS],
    /// The entering character's race (`crate::attributes::Race`).
    race: u8,
    /// The day's element taken on the day floor (weekday; `NO_DAY` none).
    day: u8,
    /// Each crate's role: the index of the crate whose kind (and loot) it
    /// takes (its own, unless dealt).
    role: [u8; MAX_CRATES],
    /// The run's seed (its `chance` rules' draws).
    seed: u64,
    /// Each spot crate's drawn spot (index + 1 into the sector's spots).
    spot: [u8; MAX_CRATES],
    /// The last warning given (seconds), so each is given once.
    warned: u32,
    /// Ticks from a win to the way out.
    exit_in: u32,
    /// Ticks since the run opened.
    clock: u32,
    /// The fight rules fired (bit: the rule's index).
    fired: u32,
    /// Each fight rule's monster's first engagement (`clock + 1`; 0 not
    /// yet), and its repeat's next due tick.
    since: [u32; MAX_FIGHTS],
    next: [u32; MAX_FIGHTS],
    /// The relays whose first group stood last (bit: the rule's index).
    relayed: u32,
    /// The next turn's tick (0: the timer has not started) and the last
    /// monster turned (index + 1 into the turn order).
    turn_at: u32,
    turn_last: u8,
    /// Monsters to set on the character as they stand (bit: the sector's
    /// monster index).
    wake: u64,
    /// The monsters' last call up failed (a spot that bears no body): not
    /// tried again until a rule calls a group.
    pub stranded: bool,
    /// Monsters fallen that will rise again (bit: the sector's monster
    /// index): neither standing nor defeated until they rise.
    down: u64,
    /// Each monster's rises so far, and the tick its next rising is due.
    risen: [u8; MAX_MOBS],
    rise_at: [u32; MAX_MOBS],
    /// The members marked as the sector opened (bit: the sector's monster
    /// index): their falls fire their group's `marked` rules.
    marked: u64,
}

const NO_DAY: u8 = u8::MAX;

fn centimetres(at: [f32; 3]) -> [i32; 3] {
    at.map(|v| (v * 100.).round() as i32)
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// `items` shuffled by `seed` (Fisher-Yates).
fn shuffle<T>(items: &mut [T], seed: u64) {
    for i in (1..items.len()).rev() {
        let j = (mix(seed ^ (i as u64).rotate_left(23)) % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

impl Run {
    /// Sector `index` opened by a Hume (see [`Run::open_as`]).
    pub fn open(index: usize, seed: u64) -> Option<Self> {
        Self::open_as(index, seed, crate::attributes::Race::Hume)
    }
    /// Sector `index` opened by a character of `race`, its random members,
    /// crate spots and monster posts drawn from `seed`.
    pub fn open_as(index: usize, seed: u64, race: crate::attributes::Race) -> Option<Self> {
        let s = sector(index)?;
        let mut drawn = [[0u8; DRAWS]; MAX_GROUPS];
        for g in 1..=MAX_GROUPS as u8 {
            let draws = s
                .rules
                .iter()
                .filter_map(|r| match r.on {
                    Trigger::Random(d) | Trigger::Open(d) if r.group == g => {
                        Some(usize::from(d) + 1)
                    }
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            if draws == 0 {
                continue;
            }
            let mut members: Vec<usize> = (0..s.mobs.len())
                .filter(|m| s.mobs[*m].group == g)
                .collect();
            shuffle(&mut members, mix(seed ^ u64::from(g)));
            for (d, m) in members.iter().take(draws).enumerate() {
                drawn[usize::from(g) - 1][d] = *m as u8 + 1;
            }
        }
        let shown = s
            .crates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.start == Start::Shown)
            .fold(0u64, |b, (i, _)| b | 1 << i);
        let mut spots: Vec<u8> = (1..=s.spots.len() as u8).collect();
        shuffle(&mut spots, mix(seed.rotate_left(13) ^ 0x5bd1_e995));
        let mut spot = [0u8; MAX_CRATES];
        for (k, (i, _)) in s
            .crates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.start == Start::Spot)
            .enumerate()
        {
            spot[i] = spots[k];
        }
        let mut role = [0u8; MAX_CRATES];
        for (k, r) in role.iter_mut().enumerate() {
            *r = k as u8;
        }
        for (n, deal) in s.deals.iter().enumerate() {
            let mut kinds: Vec<u8> = deal
                .iter()
                .filter_map(|id| s.crate_index(*id))
                .map(|k| k as u8)
                .collect();
            shuffle(&mut kinds, mix(seed.rotate_left(41) ^ n as u64));
            for (id, kind) in deal.iter().zip(kinds) {
                if let Some(k) = s.crate_index(*id) {
                    role[k] = kind;
                }
            }
        }
        let mut marked = 0u64;
        for q in &s.squads {
            let members: Vec<usize> = s.members(q.group).collect();
            let mut order: Vec<usize> = (0..q.sizes.len()).collect();
            shuffle(&mut order, mix(seed.rotate_left(53) ^ u64::from(q.group)));
            let starts: Vec<usize> = q
                .sizes
                .iter()
                .scan(0usize, |at, n| {
                    let start = *at;
                    *at += usize::from(*n);
                    Some(start)
                })
                .collect();
            for squad in order.into_iter().take(usize::from(q.draw)) {
                let size = u64::from(q.sizes[squad]);
                let pick = mix(seed ^ (squad as u64 + 1).rotate_left(37)) % size;
                marked |= 1 << members[starts[squad] + pick as usize];
            }
        }
        let mut place = [[0i32; 3]; MAX_MOBS];
        for (p, m) in place.iter_mut().zip(&s.mobs) {
            *p = centimetres(m.at);
        }
        let mut posts: Vec<usize> = (0..s.posts.len()).collect();
        shuffle(&mut posts, mix(seed.rotate_left(29) ^ 0x2545_f491));
        for (k, (i, _)) in s
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| m.post)
            .enumerate()
        {
            place[i] = centimetres(s.posts[posts[k]]);
        }
        Some(Self {
            sector: index as u8,
            floor: 1,
            phase: Phase::Open,
            remaining: s.limit(),
            gates: 0,
            defeated: 0,
            shown,
            opened: 0,
            locked: 0,
            drawn,
            falls: [0; MAX_GROUPS],
            called: !s.late,
            raised: 0,
            place,
            race: race as u8,
            day: NO_DAY,
            role,
            seed,
            spot,
            warned: u32::MAX,
            exit_in: 0,
            clock: 0,
            fired: 0,
            since: [0; MAX_FIGHTS],
            next: [0; MAX_FIGHTS],
            relayed: 0,
            turn_at: 0,
            turn_last: 0,
            wake: 0,
            stranded: false,
            down: 0,
            risen: [0; MAX_MOBS],
            rise_at: [0; MAX_MOBS],
            marked,
        })
    }
    pub fn definition(&self) -> &'static Sector {
        &sectors()[usize::from(self.sector)]
    }
    pub fn open_run(&self) -> bool {
        self.phase == Phase::Open
    }
    /// Whether group `group` stands (from the entry, or called).
    pub fn group_called(&self, group: u8) -> bool {
        (1..=MAX_GROUPS as u8).contains(&group) && self.called & (1u32 << (group - 1)) != 0
    }
    /// Whether monster `id` stands: one of this sector's, not defeated, its
    /// group called or it added (a mimic once woken), while the run is
    /// open.
    pub fn up(&self, id: u32) -> bool {
        let s = self.definition();
        self.open_run()
            && s.mob_index(id).is_some_and(|i| {
                let m = &s.mobs[i];
                (self.defeated | self.down) & (1 << i) == 0
                    && (self.raised & (1 << i) != 0 || !m.mimic && self.group_called(m.group))
            })
    }
    /// Whether monster `id` belongs in the area now: it stands, it is a
    /// member of a reserve group (unseen until a fight rule calls it), or
    /// it fell and will rise again (unseen until it rises).
    pub fn joins(&self, id: u32) -> bool {
        let s = self.definition();
        self.up(id)
            || self.open_run()
                && s.mob_index(id)
                    .is_some_and(|i| s.reserve_group(s.mobs[i].group) || self.down & (1 << i) != 0)
    }
    /// Whether monster `id` fell and will rise again.
    pub fn is_down(&self, id: u32) -> bool {
        self.definition()
            .mob_index(id)
            .is_some_and(|i| self.down & (1 << i) != 0)
    }
    /// How many times monster `id` has risen this run.
    pub fn rises(&self, id: u32) -> u8 {
        self.definition().mob_index(id).map_or(0, |i| self.risen[i])
    }
    /// Whether member `id` was marked as the sector opened (its fall fires
    /// its group's `marked` rules).
    pub fn is_marked(&self, id: u32) -> bool {
        self.definition()
            .mob_index(id)
            .is_some_and(|i| self.marked & (1 << i) != 0)
    }
    /// Whether monster `id` may be targeted (and engage): a guarded one
    /// once its guard group has fallen enough.
    pub fn targetable(&self, id: u32) -> bool {
        self.definition()
            .guards
            .iter()
            .filter(|g| g.mob == id)
            .all(|g| self.falls[usize::from(g.group) - 1] >= g.falls)
    }
    /// Whether a monster waits to be set on the character as it stands.
    pub fn waking(&self) -> bool {
        self.wake != 0
    }
    /// The monsters to set on the character now that they stand (`present`:
    /// their bodies have joined); they, and any no longer standing, are
    /// taken off the list.
    pub fn take_wake(&mut self, present: impl Fn(u32) -> bool) -> Vec<u32> {
        let s = self.definition();
        let mut out = Vec::new();
        for (i, m) in s.mobs.iter().enumerate() {
            if self.wake & (1 << i) == 0 {
                continue;
            }
            if !self.up(m.id) {
                self.wake &= !(1 << i);
            } else if present(m.id) {
                self.wake &= !(1 << i);
                out.push(m.id);
            }
        }
        out
    }
    /// Whether mimic `id` still stands disguised (the run open, neither
    /// woken nor gone).
    pub fn disguised(&self, id: u32) -> bool {
        let s = self.definition();
        self.open_run()
            && s.mob_index(id)
                .is_some_and(|i| s.mobs[i].mimic && (self.defeated | self.raised) & (1 << i) == 0)
    }
    /// Where monster `id` stands (server frame): its row's place, its drawn
    /// post or where the monster that added it fell.
    pub fn place_of(&self, id: u32) -> Option<[f32; 3]> {
        let i = self.definition().mob_index(id)?;
        Some(self.place[i].map(|v| v as f32 / 100.))
    }
    /// What crate `id` holds in this run: its row's kind, or the kind it
    /// was dealt.
    pub fn kind_of(&self, id: u32) -> Option<CrateKind> {
        let s = self.definition();
        let k = s.crate_index(id)?;
        Some(s.crates[usize::from(self.role[k])].kind)
    }
    /// The entering character's race.
    pub fn race(&self) -> crate::attributes::Race {
        crate::attributes::Race::ALL
            .into_iter()
            .find(|r| *r as u8 == self.race)
            .unwrap_or(crate::attributes::Race::Hume)
    }
    /// The day's element taken on the day floor (weekday), once taken.
    pub fn day(&self) -> Option<u8> {
        (self.day != NO_DAY).then_some(self.day)
    }
    /// Whether group `group`'s conditions hold.
    fn holds_for(&self, group: u8) -> bool {
        self.definition()
            .conds
            .iter()
            .filter(|(g, _)| *g == group)
            .all(|(_, c)| match c {
                Cond::Race(r) => *r as u8 == self.race,
                Cond::Day(d) => self.day == *d,
            })
    }
    pub fn is_defeated(&self, id: u32) -> bool {
        self.definition()
            .mob_index(id)
            .is_some_and(|i| self.defeated & (1 << i) != 0)
    }
    /// The member drawn for group `group`'s `random` rules.
    pub fn drawn(&self, group: u8) -> Option<u32> {
        self.drawn_at(group, 0)
    }
    /// The member of group `group`'s draw `draw` (0 for `random`, 1 for
    /// `random2`, ...).
    pub fn drawn_at(&self, group: u8, draw: u8) -> Option<u32> {
        let i = *self
            .drawn
            .get(usize::from(group).checked_sub(1)?)?
            .get(usize::from(draw))?;
        (i != 0).then(|| self.definition().mobs[usize::from(i) - 1].id)
    }
    pub fn gate_open(&self, floor: u8) -> bool {
        (1..=8).contains(&floor) && self.gates & (1 << (floor - 1)) != 0
    }
    pub fn crate_shown(&self, id: u32) -> bool {
        self.definition()
            .crate_index(id)
            .is_some_and(|i| self.shown & (1 << i) != 0)
    }
    pub fn crate_opened(&self, id: u32) -> bool {
        self.definition()
            .crate_index(id)
            .is_some_and(|i| self.opened & (1 << i) != 0)
    }
    pub fn crate_locked(&self, id: u32) -> bool {
        self.definition()
            .crate_index(id)
            .is_some_and(|i| self.locked & (1 << i) != 0)
    }
    /// Where crate `id` stands when a rule shows it at its place (server
    /// frame): its drawn spot, else its own place.
    pub fn crate_place(&self, id: u32) -> Option<[f32; 3]> {
        let s = self.definition();
        let i = s.crate_index(id)?;
        let spot = self.spot[i];
        Some(if spot != 0 {
            s.spots[usize::from(spot) - 1]
        } else {
            s.crates[i].at
        })
    }
    /// Ticks left.
    pub fn remaining(&self) -> u32 {
        self.remaining
    }
    /// Whole minutes left (rounded up, as the log says them).
    pub fn minutes_left(&self) -> u32 {
        self.remaining.div_ceil(60 * SECOND)
    }
    /// Monster `id` defeated where it stands (see [`Run::defeat_at`]).
    pub fn defeat(&mut self, id: u32) -> Fall {
        self.defeat_at(id, None)
    }
    /// Monster `id` defeated at `fallen` (server frame; `None`: its place):
    /// its group's rules fire while the group's conditions hold. Nothing
    /// for a monster not standing.
    pub fn defeat_at(&mut self, id: u32, fallen: Option<[f32; 3]>) -> Fall {
        let mut out = Fall::default();
        if !self.up(id) {
            return out;
        }
        let fallen = fallen.or(self.place_of(id)).unwrap_or_default();
        let s = self.definition();
        let i = s.mob_index(id).unwrap();
        let group = s.mobs[i].group;
        // A riser's fall may raise it: it is no defeat and fires no rule;
        // it rises where it fell once its wait is over.
        out.risen = self.risen[i];
        if let Some(r) = s.riser(group) {
            let roll =
                mix(self.seed ^ u64::from(id).rotate_left(7) ^ (u64::from(self.risen[i]) << 40));
            if r.rule.rises(self.risen[i], roll) {
                self.down |= 1 << i;
                self.risen[i] += 1;
                self.rise_at[i] = self.clock.saturating_add(r.rule.delay_ticks());
                self.place[i] = centimetres(fallen);
                out.rose = true;
                return out;
            }
        }
        self.defeated |= 1 << i;
        let slot = usize::from(group) - 1;
        self.falls[slot] = self.falls[slot].saturating_add(1);
        let falls = self.falls[slot];
        let last = s
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group == group)
            .all(|(j, _)| self.defeated & (1 << j) != 0);
        let holds = self.holds_for(group);
        for r in s.rules.iter().filter(|r| r.group == group && holds) {
            let fires = match r.on {
                Trigger::Death => true,
                Trigger::Random(d) => self.drawn_at(group, d) == Some(id),
                Trigger::All => last,
                Trigger::Count(n) => falls == n,
                Trigger::Open(_) | Trigger::Struck => false,
                Trigger::Marked => self.marked & (1 << i) != 0,
                Trigger::Chance(n) => {
                    mix(self.seed ^ u64::from(id).rotate_left(17)).is_multiple_of(u64::from(n))
                }
            };
            if !fires {
                continue;
            }
            match r.action {
                Action::Gate(n) if !self.gate_open(n) => {
                    self.gates |= 1 << (n - 1);
                    out.events.push(Event::Gate(n, self.minutes_left()));
                }
                Action::Crate(c) | Action::Drop(c) => {
                    let Some(k) = s.crate_index(c) else {
                        continue;
                    };
                    if self.shown & (1 << k) != 0 || self.opened & (1 << k) != 0 {
                        continue;
                    }
                    self.shown |= 1 << k;
                    let place = match r.action {
                        Action::Drop(_) => Place::Fallen,
                        _ => Place::At(self.crate_place(c).unwrap_or(s.crates[k].at)),
                    };
                    out.shown.push((c, place));
                }
                Action::Call(g) if !self.group_called(g) => {
                    self.called |= 1u32 << (g - 1);
                    self.stranded = false;
                    out.called = true;
                }
                Action::Next(n) => {
                    let next = s.deals[usize::from(n) - 1]
                        .iter()
                        .filter_map(|c| s.crate_index(*c))
                        .find(|k| (self.shown | self.opened) & (1 << k) == 0);
                    if let Some(k) = next {
                        self.shown |= 1 << k;
                        out.shown.push((s.crates[k].id, Place::Fallen));
                    }
                }
                Action::Unlock(d, gate) => {
                    let mut openable = false;
                    for k in s.deals[usize::from(d) - 1]
                        .iter()
                        .filter_map(|c| s.crate_index(*c))
                    {
                        self.locked &= !(1 << k);
                        openable |= self.shown & !self.opened & (1 << k) != 0;
                    }
                    if openable {
                        out.events.push(Event::Unlocked);
                    } else if gate != 0 && !self.gate_open(gate) {
                        self.gates |= 1 << (gate - 1);
                        out.events.push(Event::Gate(gate, self.minutes_left()));
                    }
                }
                Action::Add(n) if self.add(id, n, fallen) => out.called = true,
                Action::Time(n) => {
                    self.remaining = self.remaining.saturating_add(u32::from(n) * 60 * SECOND);
                    out.events
                        .push(Event::Extended(u16::from(n), self.minutes_left()));
                }
                Action::Summon(g) if !self.group_called(g) => {
                    self.called |= 1u32 << (g - 1);
                    for (k, m) in s.mobs.iter().enumerate() {
                        if m.group == g {
                            self.place[k] = centimetres(fallen);
                        }
                    }
                    self.stranded = false;
                    out.called = true;
                }
                Action::Strike(w) if self.strike(w) => {
                    out.called = true;
                    out.events.push(Event::Struck);
                }
                _ => {}
            }
        }
        out
    }
    /// The monster whose id is `id`'s plus `n` stands at `at` (server
    /// frame), unless it stood or fell before. `true` when it does.
    fn add(&mut self, id: u32, n: u8, at: [f32; 3]) -> bool {
        let Some(a) = self.definition().mob_index(id + u32::from(n)) else {
            return false;
        };
        if (self.raised | self.defeated) & (1 << a) != 0 {
            return false;
        }
        self.raised |= 1 << a;
        self.place[a] = centimetres(at);
        self.stranded = false;
        true
    }
    /// Monster `w`, if it stands, is struck down where it stands: it falls
    /// without its group's rules but the `struck` ones. `true` when it was.
    fn strike(&mut self, w: u32) -> bool {
        if !self.up(w) {
            return false;
        }
        let s = self.definition();
        let k = s.mob_index(w).unwrap();
        let at = self.place_of(w).unwrap_or(s.mobs[k].at);
        self.defeated |= 1 << k;
        let group = s.mobs[k].group;
        if self.holds_for(group) {
            for r in s.rules.iter().filter(|r| r.group == group) {
                if let (Trigger::Struck, Action::Add(n)) = (r.on, r.action) {
                    self.add(w, n, at);
                }
            }
        }
        true
    }
    /// Monster `id`, if it stands, is gone without a fall's rules and
    /// without counting for its group (a pet whose master fell,
    /// `crate::monster_pets`); a reserve member may be called again.
    /// `true` when it stood.
    pub fn dismiss(&mut self, id: u32) -> bool {
        if !self.up(id) {
            return false;
        }
        let k = self.definition().mob_index(id).unwrap();
        self.defeated |= 1 << k;
        true
    }
    /// Group `group`'s members not standing stand again at their places
    /// (a reserve group's call). Their ids.
    fn stand(&mut self, group: u8) -> Vec<u32> {
        let s = self.definition();
        let mut stood = Vec::new();
        for i in s.members(group) {
            if !self.up(s.mobs[i].id) {
                self.defeated &= !(1 << i);
                stood.push(s.mobs[i].id);
            }
        }
        self.called |= 1u32 << (group - 1);
        stood
    }
    /// Whether no member of group `group` stands.
    fn none_up(&self, group: u8) -> bool {
        let s = self.definition();
        s.members(group).all(|i| !self.up(s.mobs[i].id))
    }
    /// One tick of the fight rules: `hp` gives a monster's HP percent while
    /// it stands fighting the character (`None` otherwise), `ready` whether
    /// a reserve member's body may stand now (gone from any fight, its
    /// respawn wait over). Returns the monsters that stood (to set on the
    /// character) and the events to log.
    pub fn fight(
        &mut self,
        hp: impl Fn(u32) -> Option<u8>,
        ready: impl Fn(u32) -> bool,
    ) -> (Vec<u32>, Vec<Event>) {
        let mut stood = Vec::new();
        let mut events = Vec::new();
        if !self.open_run() {
            return (stood, events);
        }
        let s = self.definition();
        for (k, f) in s.fights.iter().enumerate() {
            let fighting = if self.up(f.mob) { hp(f.mob) } else { None };
            if fighting.is_some() && self.since[k] == 0 {
                self.since[k] = self.clock + 1;
            }
            let Some(pct) = fighting else {
                continue;
            };
            let fired = self.fired & (1 << k) != 0;
            let due = match f.when {
                When::Engage => !fired,
                When::After(secs) => {
                    !fired && self.clock + 1 - self.since[k] >= u32::from(secs) * SECOND
                }
                When::Hp(n, repeat) => {
                    pct <= n && (!fired || repeat > 0 && self.clock >= self.next[k])
                }
                When::Relay => true,
            };
            if !due {
                continue;
            }
            // A group stands only when each member not standing is ready.
            let can = |run: &Self, g: u8| {
                s.members(g)
                    .all(|i| run.up(s.mobs[i].id) || ready(s.mobs[i].id))
            };
            match f.action {
                FightAction::Call(g) => {
                    // A repeat waits until none of the group stands.
                    if fired && !self.none_up(g) {
                        continue;
                    }
                    if !can(self, g) {
                        continue;
                    }
                    let got = self.stand(g);
                    if !got.is_empty() {
                        events.push(Event::Called);
                    }
                    stood.extend(got);
                    self.fired |= 1 << k;
                    if let When::Hp(_, repeat) = f.when {
                        self.next[k] = self.clock + u32::from(repeat) * SECOND;
                    }
                }
                FightAction::Relay(a, b) => {
                    let first_last = self.relayed & (1 << k) != 0;
                    let (last, other) = if first_last { (a, b) } else { (b, a) };
                    if !self.none_up(last) || !self.none_up(other) || !can(self, other) {
                        continue;
                    }
                    stood.extend(self.stand(other));
                    self.relayed ^= 1 << k;
                    self.fired |= 1 << k;
                    events.push(Event::Called);
                }
                FightAction::Empty(d) => {
                    let mut vanished = false;
                    for c in s.deals[usize::from(d) - 1]
                        .iter()
                        .filter_map(|c| s.crate_index(*c))
                    {
                        if self.opened & (1 << c) == 0 {
                            self.opened |= 1 << c;
                            self.locked &= !(1 << c);
                            vanished = true;
                        }
                    }
                    if vanished {
                        events.push(Event::Vanished);
                    }
                    self.fired |= 1 << k;
                }
            }
        }
        (stood, events)
    }
    /// One tick of the risers: each monster down whose wait is over and
    /// whose body `ready` says may stand rises. Returns each risen monster
    /// with where it fell (server frame) and its HP share (percent).
    pub fn rise_tick(&mut self, ready: impl Fn(u32) -> bool) -> Vec<(u32, [f32; 3], u8)> {
        let mut out = Vec::new();
        if !self.open_run() || self.down == 0 {
            return out;
        }
        let s = self.definition();
        for (i, m) in s.mobs.iter().enumerate() {
            if self.down & (1 << i) == 0 || self.clock < self.rise_at[i] || !ready(m.id) {
                continue;
            }
            self.down &= !(1 << i);
            let hp = s.riser(m.group).map_or(100, |r| r.rule.hp);
            out.push((m.id, self.place[i].map(|v| v as f32 / 100.), hp));
        }
        out
    }
    /// One tick of the turn timer: `fights` says whether a monster stands
    /// fighting the character. From the first engagement of one of the
    /// turn's monsters (the last turned), every turn's minutes the next
    /// after the last turned becomes the last turned; it is returned to
    /// set on the character when it stands.
    pub fn turn_tick(&mut self, fights: impl Fn(u32) -> bool) -> Option<u32> {
        let t = self.definition().turn.as_ref()?;
        if !self.open_run() {
            return None;
        }
        let period = u32::from(t.minutes) * 60 * SECOND;
        if self.turn_at == 0 {
            let first = t.order.iter().position(|id| self.up(*id) && fights(*id))?;
            self.turn_last = first as u8 + 1;
            self.turn_at = self.clock + period;
            return None;
        }
        if self.clock < self.turn_at {
            return None;
        }
        let next = usize::from(self.turn_last) % t.order.len();
        self.turn_last = next as u8 + 1;
        self.turn_at = self.clock + period;
        let id = t.order[next];
        self.up(id).then_some(id)
    }
    /// Examine mimic `id`: the drawn one of an `open` rule leaves and its
    /// crate shows at its place; any other wakes. Once only.
    pub fn examine(&mut self, id: u32) -> Examined {
        if !self.disguised(id) {
            return Examined::Sealed;
        }
        let s = self.definition();
        let i = s.mob_index(id).unwrap();
        let group = s.mobs[i].group;
        let at = self.place_of(id).unwrap_or(s.mobs[i].at);
        let swap = s.rules.iter().find_map(|r| match (r.on, r.action) {
            (Trigger::Open(d), Action::Swap(c))
                if r.group == group && self.drawn_at(group, d) == Some(id) =>
            {
                Some(c)
            }
            _ => None,
        });
        if let Some(c) = swap.filter(|_| self.holds_for(group)) {
            // Gone without a fall: it counts for no rule.
            self.defeated |= 1 << i;
            if let Some(k) = s.crate_index(c) {
                self.shown |= 1 << k;
            }
            return Examined::Swap(c, at);
        }
        self.raised |= 1 << i;
        self.stranded = false;
        Examined::Woke
    }
    /// Open crate `id` where it stands (see [`Run::open_crate_at`]).
    pub fn open_crate(&mut self, id: u32) -> Opened {
        self.open_crate_at(id, None).0
    }
    /// Open crate `id`, standing at `at` (server frame; `None`: its place):
    /// once, unless locked; its linked crates are emptied, and its role's
    /// `opens` rules fire (a summoned group stands at `at`). A time crate's
    /// minutes are added here; the authority pays the rest. Returns the
    /// events to log with it.
    pub fn open_crate_at(&mut self, id: u32, at: Option<[f32; 3]>) -> (Opened, Vec<Event>) {
        let mut events = Vec::new();
        let s = self.definition();
        let Some(k) = s.crate_index(id) else {
            return (Opened::Sealed, events);
        };
        if !self.open_run() || self.shown & (1 << k) == 0 {
            return (Opened::Sealed, events);
        }
        if self.opened & (1 << k) != 0 {
            return (Opened::Empty, events);
        }
        if self.locked & (1 << k) != 0 {
            return (Opened::Locked, events);
        }
        self.opened |= 1 << k;
        for link in s.links.iter().filter(|l| l.contains(&id)) {
            for other in link {
                if let Some(o) = s.crate_index(*other) {
                    self.opened |= 1 << o;
                }
            }
        }
        let role = &s.crates[usize::from(self.role[k])];
        let at = at.or(self.crate_place(id)).unwrap_or(s.crates[k].at);
        let deal = |n: u8| {
            s.deals[usize::from(n) - 1]
                .iter()
                .filter_map(|c| s.crate_index(*c))
                .filter(move |o| *o != k)
        };
        for (_, rule) in s.opens.iter().filter(|(c, _)| *c == role.id) {
            match *rule {
                OnOpen::Clear(f) => {
                    let mut away = false;
                    for (i, m) in s.mobs.iter().enumerate() {
                        if m.floor == f && (self.up(m.id) || self.down & (1 << i) != 0) {
                            // Gone without a fall: it counts for no rule
                            // (one down will not rise).
                            self.defeated |= 1 << i;
                            self.down &= !(1 << i);
                            away = true;
                        }
                    }
                    if away {
                        events.push(Event::Away);
                    }
                }
                OnOpen::Empty(n) => {
                    for o in deal(n) {
                        self.opened |= 1 << o;
                        self.locked &= !(1 << o);
                    }
                }
                OnOpen::Lock(n) => {
                    let mut locked = false;
                    for o in deal(n).filter(|o| self.opened & (1 << o) == 0) {
                        self.locked |= 1 << o;
                        locked = true;
                    }
                    if locked {
                        events.push(Event::Locked);
                    }
                }
                OnOpen::Gate(n) if !self.gate_open(n) => {
                    self.gates |= 1 << (n - 1);
                    events.push(Event::Gate(n, self.minutes_left()));
                }
                OnOpen::Summon(g) if !self.group_called(g) => {
                    self.called |= 1u32 << (g - 1);
                    for (i, m) in s.mobs.iter().enumerate() {
                        if m.group == g {
                            self.place[i] = centimetres(at);
                        }
                    }
                    self.stranded = false;
                    events.push(Event::Summoned);
                }
                OnOpen::Rouse(g) => {
                    let free: Vec<usize> = s
                        .members(g)
                        .filter(|i| (self.raised | self.defeated) & (1 << i) == 0)
                        .collect();
                    if free.is_empty() {
                        continue;
                    }
                    let pick = mix(self.seed ^ u64::from(id).rotate_left(11)) % free.len() as u64;
                    let i = free[pick as usize];
                    self.raised |= 1 << i;
                    self.wake |= 1 << i;
                    self.place[i] = centimetres(at);
                    self.stranded = false;
                    events.push(Event::Summoned);
                }
                _ => {}
            }
        }
        let opened = match role.kind {
            CrateKind::Time => {
                self.remaining = self
                    .remaining
                    .saturating_add(u32::from(s.extend) * 60 * SECOND);
                Opened::Time(s.extend)
            }
            CrateKind::Recover => Opened::Recover,
            CrateKind::Item => Opened::Item(s.loot_of(role.id)),
            CrateKind::Loot => {
                self.phase = Phase::Won;
                self.exit_in = EXIT_DELAY;
                Opened::Loot(s.loot_of(role.id))
            }
            CrateKind::Mystic => Opened::Mystic,
        };
        (opened, events)
    }
    /// One 60 Hz tick of an open run: a warning or the time-out; of a won
    /// one, the way out's delay.
    pub fn tick(&mut self) -> Option<Event> {
        match self.phase {
            Phase::Open => {
                self.clock = self.clock.saturating_add(1);
                self.remaining = self.remaining.saturating_sub(1);
                if self.remaining == 0 {
                    self.phase = Phase::TimedOut;
                    return Some(Event::TimedOut(self.sector));
                }
                let seconds = self.remaining / SECOND;
                let due = WARNINGS
                    .into_iter()
                    .find(|w| seconds < *w && self.warned > *w)?;
                self.warned = due;
                Some(Event::TimeLeft(due))
            }
            Phase::Won => {
                self.exit_in = self.exit_in.saturating_sub(1);
                None
            }
            Phase::TimedOut | Phase::Fell => None,
        }
    }
    /// The character fell: the run is lost.
    pub fn fall(&mut self) -> Option<Event> {
        if !self.open_run() {
            return None;
        }
        self.phase = Phase::Fell;
        Some(Event::Fell(self.sector))
    }
    /// Whether the run has ended and its way out is due.
    pub fn out_due(&self) -> bool {
        match self.phase {
            Phase::Open => false,
            Phase::Won => self.exit_in == 0,
            Phase::TimedOut | Phase::Fell => true,
        }
    }
    /// Where the way out puts the character (engine frame): the win exit
    /// after a win, else the loss exit.
    pub fn exit(&self) -> Vec3 {
        let s = self.definition();
        engine(if self.phase == Phase::Won {
            s.win
        } else {
            s.lose
        })
    }
    /// The next floor when `at` (engine frame) stands in the current floor's
    /// open gate's trigger box.
    pub fn at_gate(&self, at: Vec3) -> Option<u8> {
        if !self.open_run() || !self.gate_open(self.floor) {
            return None;
        }
        let (_, g) = self.definition().gate(self.floor)?;
        ((at.x - g.x).abs() <= GATE_HALF
            && (at.z - g.z).abs() <= GATE_HALF
            && (at.y - g.y).abs() <= GATE_BAND)
            .then_some(self.floor + 1)
    }
    /// Carried to floor `n` on weekday `weekday` (0 Firesday .. 7
    /// Darksday): the sector's day floor takes the day's element on the
    /// first arrival.
    pub fn arrive(&mut self, floor: u8, weekday: u8) {
        self.floor = floor;
        if self.day == NO_DAY && self.definition().day_floor == Some(floor) {
            self.day = weekday % 8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(key: &str) -> usize {
        sectors().iter().position(|s| s.key == key).unwrap()
    }
    fn nw() -> usize {
        index("nw")
    }

    #[test]
    fn the_table_holds_nw_apollyon() {
        validate().unwrap();
        let s = &sectors()[nw()];
        assert_eq!((s.zone, s.entry), (crate::limbus::APOLLYON, 0x0102_6162));
        assert_eq!((s.minutes, s.extend), (30, 5));
        assert_eq!(s.cards, [crate::limbus::RED_CARD]);
        assert!(s.chips.is_empty());
        assert_eq!(s.floors.len(), 5);
        assert_eq!(s.mobs.len(), 34);
        assert_eq!(s.crates.len(), 21);
        // Four item crates and the loot crate hold loot.
        assert_eq!(s.loot.len(), 5);
        let kind = |k| s.crates.iter().filter(|c| c.kind == k).count();
        assert_eq!(
            (
                kind(CrateKind::Item),
                kind(CrateKind::Time),
                kind(CrateKind::Recover),
                kind(CrateKind::Loot)
            ),
            (4, 12, 4, 1)
        );
        // The gates are LandSandBoat's portals (PORTAL[1..4]).
        let gates: Vec<u32> = (1..=4).map(|f| s.gate(f).unwrap().0).collect();
        assert_eq!(gates, [0x0102_616a, 0x0102_616b, 0x0102_616c, 0x0102_6168]);
        assert!(s.gate(5).is_none());
        // Every monster is a quest monster of Apollyon (caller Limbus).
        let spawns: Vec<_> = spawns().filter(|sp| sp.zone == s.zone).collect();
        // NW, SW, SE, NE, Central (with its Gunpod) and CS Apollyon (with
        // its two pets).
        assert_eq!(spawns.len(), 34 + 59 + 36 + 51 + 2 + 24);
        assert!(spawns
            .iter()
            .all(|sp| sp.caller == crate::quest_spawns::Caller::Limbus));
        for s in sectors() {
            for m in &s.mobs {
                let q = crate::quest_spawns::spawn(m.id).expect("a quest spawn");
                assert_eq!(q.name, m.name);
                assert!(q.level() <= 75);
            }
            // Each crate is an object of its zone and of no other.
            let other = if s.zone == crate::limbus::APOLLYON {
                crate::limbus::TEMENOS
            } else {
                crate::limbus::APOLLYON
            };
            for c in &s.crates {
                assert!(actor(s.zone, c.id));
                assert!(!actor(other, c.id));
            }
            // The exits lie out of the sector's footprint, the arrivals in it.
            assert!(
                !s.holds(engine(s.win)) && !s.holds(engine(s.lose)),
                "{}",
                s.key
            );
            for f in 1..=s.floors.len() as u8 {
                assert!(s.holds(s.arrival(f).unwrap()), "{} {f}", s.key);
            }
            // No entry stands in a sector of its zone.
            for e in entries().iter().filter(|e| e.zone == s.zone) {
                assert!(!s.holds(engine(e.at)), "{} {:#010x}", s.key, e.id);
            }
        }
        let e = &entries()[0];
        assert_eq!(
            (e.zone, e.id, e.name.as_str()),
            (s.zone, s.entry, "Swirling Vortex")
        );
        // The west vortex offers NW and SW Apollyon.
        let west: Vec<&str> = at_entry(crate::limbus::APOLLYON, 0x0102_6162)
            .map(|i| sectors()[i].key.as_str())
            .collect();
        assert_eq!(west, ["nw", "sw"]);
        // The east vortex offers SE, NE, Central and CS Apollyon; Temenos's
        // module its towers and central floors.
        let east: Vec<&str> = at_entry(crate::limbus::APOLLYON, 0x0102_6163)
            .map(|i| sectors()[i].key.as_str())
            .collect();
        assert_eq!(east, ["se", "ne", "ca", "cs"]);
        let module: Vec<&str> = at_entry(crate::limbus::TEMENOS, 0x0102_51a4)
            .map(|i| sectors()[i].key.as_str())
            .collect();
        assert_eq!(module, ["tn", "tw", "te", "c1", "c2", "c3", "c4", "cb"]);
        assert_eq!(entries().len(), 3);
    }

    /// The other sectors' shapes, as their scripts hold them.
    #[test]
    fn the_table_holds_the_other_sectors() {
        let se = &sectors()[index("se")];
        assert_eq!((se.minutes, se.extend, se.floors.len()), (30, 10, 4));
        assert_eq!(se.cards, [crate::limbus::BLACK_CARD]);
        assert_eq!(
            (se.mobs.len(), se.crates.len(), se.spots.len()),
            (36, 10, 6)
        );
        assert_eq!(
            se.crates.iter().filter(|c| c.start == Start::Spot).count(),
            3
        );
        let ne = &sectors()[index("ne")];
        assert_eq!((ne.minutes, ne.extend, ne.floors.len()), (30, 5, 5));
        assert_eq!((ne.mobs.len(), ne.crates.len()), (51, 21));
        // Floor 3's sweeper and cleaners stand once floor 2's gate opens.
        assert_eq!(ne.late, 0b1110_0000);
        assert!(ne
            .mobs
            .iter()
            .filter(|m| m.floor == 3)
            .all(|m| !ne.stands_from_entry(m.group)));
        let tn = &sectors()[index("tn")];
        assert_eq!(
            (tn.zone, tn.minutes, tn.extend),
            (crate::limbus::TEMENOS, 30, 15)
        );
        assert_eq!(tn.cards, [crate::limbus::WHITE_CARD]);
        assert_eq!(
            (tn.floors.len(), tn.mobs.len(), tn.crates.len()),
            (7, 48, 19)
        );
        assert_eq!(tn.links.len(), 6);
        let ca = &sectors()[index("ca")];
        assert_eq!(
            ca.cards,
            [crate::limbus::RED_CARD, crate::limbus::BLACK_CARD]
        );
        assert_eq!(ca.chips, [1909, 1910, 1987, 1988]);
        // Proto-Omega and the Gunpod it ejects.
        assert_eq!((ca.floors.len(), ca.mobs.len()), (1, 2));
        assert_eq!(ca.card_label(), "Red Card or Black Card");
        // Central Temenos's 1st and 3rd Floors: one floor each, 45 minutes
        // with no extension, the Emerald and the Ivory Chip.
        // (The 3rd Floor's with its masters' three pets.)
        for (key, chip, mobs) in [("c1", 1906, 6), ("c3", 1904, 24)] {
            let c = &sectors()[index(key)];
            assert_eq!((c.zone, c.entry), (crate::limbus::TEMENOS, 0x0102_51a4));
            assert_eq!((c.minutes, c.extend), (45, 0));
            assert_eq!(c.cards, [crate::limbus::WHITE_CARD]);
            assert_eq!(c.chips, [chip]);
            assert_eq!((c.floors.len(), c.mobs.len(), c.crates.len()), (1, mobs, 1));
        }
    }

    /// The run: random falls open the gates, boss falls show their crates,
    /// crates open once, a time crate extends, the loot crate wins.
    #[test]
    fn a_run_opens_its_gates_and_crates() {
        let s = &sectors()[nw()];
        let mut run = Run::open(nw(), 7).unwrap();
        assert_eq!(run.remaining(), 30 * 60 * 60);
        // The time and recovery crates stand from the entry; the item and
        // loot crates do not.
        for c in &s.crates {
            assert_eq!(
                run.crate_shown(c.id),
                matches!(c.kind, CrateKind::Time | CrateKind::Recover),
                "{:#010x}",
                c.id
            );
        }
        let item1 = 0x0102_6046;
        assert_eq!(run.open_crate(item1), Opened::Sealed);
        // Pluto's fall shows floor 1's item crate where Pluto fell.
        let fall = run.defeat(0x0102_6049);
        assert!(fall.events.is_empty());
        assert_eq!(fall.shown, [(item1, Place::Fallen)]);
        assert!(run.crate_shown(item1));
        assert!(matches!(run.open_crate(item1), Opened::Item(g) if g.len() == 4));
        assert_eq!(run.open_crate(item1), Opened::Empty);
        // A Bardha other than the drawn one opens nothing; the drawn one
        // opens floor 1's gate.
        let drawn = run.drawn(2).unwrap();
        assert_eq!(s.mobs[s.mob_index(drawn).unwrap()].name, "Bardha");
        for m in s.mobs.iter().filter(|m| m.group == 2 && m.id != drawn) {
            assert_eq!(run.defeat(m.id), Fall::default());
        }
        assert!(!run.gate_open(1));
        assert_eq!(run.defeat(drawn).events, vec![Event::Gate(1, 30)]);
        assert!(run.gate_open(1));
        // A defeated monster no longer stands and counts once.
        assert!(!run.up(drawn) && run.defeat(drawn) == Fall::default());
        // The gate's box carries the character to floor 2.
        let (_, g) = s.gate(1).unwrap();
        assert_eq!(run.at_gate(g + Vec3::new(3., 0., -3.)), Some(2));
        assert_eq!(run.at_gate(g + Vec3::new(4., 0., 0.)), None);
        run.arrive(2, 0);
        assert_eq!(run.at_gate(g), None);
        // A time crate adds five minutes, once.
        let time = s.crates.iter().find(|c| c.kind == CrateKind::Time).unwrap();
        let before = run.remaining();
        assert_eq!(run.open_crate(time.id), Opened::Time(5));
        assert_eq!(run.remaining(), before + 5 * 60 * 60);
        assert_eq!(run.open_crate(time.id), Opened::Empty);
        // Kaiser Behemoth's fall shows the loot crate at its place; opening
        // it wins, and the way out follows five seconds later at the win
        // exit.
        let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
        assert_eq!(run.open_crate(loot.id), Opened::Sealed);
        assert_eq!(
            run.defeat(0x0102_6079).shown,
            [(loot.id, Place::At(loot.at))]
        );
        assert!(matches!(run.open_crate(loot.id), Opened::Loot(g) if g.len() == 5));
        assert_eq!(run.phase, Phase::Won);
        assert!(!run.up(0x0102_607a));
        for _ in 0..EXIT_DELAY - 1 {
            assert_eq!(run.tick(), None);
            assert!(!run.out_due());
        }
        run.tick();
        assert!(run.out_due());
        assert_eq!(run.exit(), engine(s.win));
    }

    /// SE Apollyon's count rules: the second, fourth and eighth falls of a
    /// floor's troop show its time, recovery and item crates; floor 3's go
    /// to three distinct drawn spots.
    #[test]
    fn counts_show_crates_and_spots_are_drawn() {
        let i = index("se");
        let s = &sectors()[i];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let run = Run::open(i, seed).unwrap();
            let places: Vec<[f32; 3]> = s
                .crates
                .iter()
                .filter(|c| c.start == Start::Spot)
                .map(|c| run.crate_place(c.id).unwrap())
                .collect();
            assert_eq!(places.len(), 3);
            for p in &places {
                assert!(s.spots.contains(p));
                seen.insert(p[0].to_bits());
            }
            assert!(places[0] != places[1] && places[1] != places[2] && places[0] != places[2]);
        }
        assert!(seen.len() > 3, "{seen:?}");
        let mut run = Run::open(i, 3).unwrap();
        assert!(s.crates.iter().all(|c| !run.crate_shown(c.id)));
        let amoebas: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 2)
            .map(|m| m.id)
            .collect();
        let mut shown = Vec::new();
        for (n, id) in amoebas.iter().enumerate() {
            let fall = run.defeat(*id);
            for (c, place) in fall.shown {
                assert_eq!(place, Place::Fallen);
                shown.push((n + 1, s.crates[s.crate_index(c).unwrap()].kind));
            }
        }
        assert_eq!(
            shown,
            [
                (2, CrateKind::Time),
                (4, CrateKind::Recover),
                (8, CrateKind::Item)
            ]
        );
        // Ghost Clot's fall opens the first gate.
        assert_eq!(run.defeat(0x0102_6080).events, [Event::Gate(1, 30)]);
        // Floor 3's crates show at their drawn spots.
        let inhumers: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 6)
            .map(|m| m.id)
            .collect();
        assert!(run.defeat(inhumers[0]).shown.is_empty());
        let fall = run.defeat(inhumers[1]);
        let (c, place) = fall.shown[0];
        assert_eq!(place, Place::At(run.crate_place(c).unwrap()));
        assert!(s.spots.contains(&run.crate_place(c).unwrap()));
    }

    /// NE Apollyon: floor 1's draws are distinct bosses; floor 3's groups
    /// stand once floor 2's drawn member falls.
    #[test]
    fn draws_are_distinct_and_late_groups_are_called() {
        let i = index("ne");
        let s = &sectors()[i];
        for seed in 0..64 {
            let run = Run::open(i, seed).unwrap();
            let (a, b) = (run.drawn_at(1, 0).unwrap(), run.drawn_at(1, 1).unwrap());
            assert_ne!(a, b);
            for id in [a, b] {
                assert_eq!(s.mobs[s.mob_index(id).unwrap()].group, 1);
            }
        }
        let mut run = Run::open(i, 5).unwrap();
        let sweeper = s.mobs.iter().find(|m| m.group == 6).unwrap().id;
        assert!(!run.up(sweeper) && !run.group_called(6));
        // A late monster's fall before its call counts for nothing.
        assert_eq!(run.defeat(sweeper), Fall::default());
        let drawn = run.drawn(5).unwrap();
        let fall = run.defeat(drawn);
        assert!(fall.called);
        assert_eq!(fall.events, [Event::Gate(2, 30)]);
        assert!(run.up(sweeper) && run.group_called(7) && run.group_called(8));
        // The second draw shows floor 1's item crate where it fell.
        let item = run.drawn_at(1, 1).unwrap();
        assert_eq!(run.defeat(item).shown, [(0x0102_60b1, Place::Fallen)]);
    }

    /// Temenos's Northern Tower: a floor's first fall of its vortex group
    /// opens the gate; its crate group's last fall shows three linked
    /// crates, and opening one empties the other two.
    #[test]
    fn linked_crates_open_once() {
        let i = index("tn");
        let s = &sectors()[i];
        let mut run = Run::open(i, 9).unwrap();
        let group = |g: u8| -> Vec<u32> {
            s.mobs
                .iter()
                .filter(|m| m.group == g)
                .map(|m| m.id)
                .collect()
        };
        let dustmen = group(1);
        assert_eq!(run.defeat(dustmen[1]).events, [Event::Gate(1, 30)]);
        assert!(run.defeat(dustmen[0]).events.is_empty());
        let slaughtermen = group(2);
        assert!(run.defeat(slaughtermen[0]).shown.is_empty());
        let shown = run.defeat(slaughtermen[1]).shown;
        assert_eq!(shown.len(), 3);
        let ids: Vec<u32> = shown.iter().map(|(c, _)| *c).collect();
        assert_eq!(run.open_crate(ids[1]), Opened::Time(15));
        assert_eq!(run.open_crate(ids[0]), Opened::Empty);
        assert_eq!(run.open_crate(ids[2]), Opened::Empty);
    }

    /// SW Apollyon's shape: four floors, the race-bound Fir Bholg, the
    /// Jidra on eight drawn posts and their adds, ten mimics, eight
    /// elemental groups bound to the day's element on floor 4.
    #[test]
    fn the_table_holds_sw_apollyon() {
        let s = &sectors()[index("sw")];
        assert_eq!((s.entry, s.minutes, s.extend), (0x0102_6162, 30, 10));
        assert_eq!(s.cards, [crate::limbus::RED_CARD]);
        assert_eq!((s.floors.len(), s.mobs.len(), s.crates.len()), (4, 59, 10));
        assert_eq!(
            (s.posts.len(), s.mobs.iter().filter(|m| m.post).count()),
            (8, 8)
        );
        assert_eq!(s.mobs.iter().filter(|m| m.mimic).count(), 10);
        assert_eq!(s.day_floor, Some(4));
        assert_eq!(s.late, 1 << 7);
        assert_eq!(s.links.len(), 2);
        let gates: Vec<u32> = (1..=3).map(|f| s.gate(f).unwrap().0).collect();
        assert_eq!(gates, [0x0102_616e, 0x0102_616f, 0x0102_6170]);
        // Each Fir Bholg pair answers to one race, each elemental trio to
        // one day.
        let races: Vec<Cond> = (1..=5)
            .map(|g| s.conds.iter().find(|(c, _)| *c == g).unwrap().1)
            .collect();
        use crate::attributes::Race;
        assert_eq!(
            races,
            [
                Race::Elvaan,
                Race::Galka,
                Race::Hume,
                Race::Mithra,
                Race::Tarutaru
            ]
            .map(Cond::Race)
        );
        let days: Vec<u8> = (10..=17)
            .filter_map(|g| match s.conds.iter().find(|(c, _)| *c == g)?.1 {
                Cond::Day(d) => Some(d),
                _ => None,
            })
            .collect();
        assert_eq!(days, [3, 7, 1, 0, 4, 6, 2, 5]);
    }

    /// SW Apollyon's floor 1: only the group of the entering character's
    /// race opens the gate (its drawn member) and shows the linked crates
    /// (its last fall).
    #[test]
    fn the_entering_race_picks_the_fir_bholg() {
        use crate::attributes::Race;
        let i = index("sw");
        let s = &sectors()[i];
        for (race, group) in [(Race::Hume, 3u8), (Race::Galka, 2), (Race::Tarutaru, 5)] {
            let mut run = Run::open_as(i, 11, race).unwrap();
            assert_eq!(run.race(), race);
            // Every other pair falls: nothing opens or shows.
            for m in s.mobs.iter().filter(|m| m.floor == 1 && m.group != group) {
                assert_eq!(run.defeat(m.id), Fall::default(), "{race:?}");
            }
            assert!(!run.gate_open(1));
            let pair: Vec<u32> = s
                .mobs
                .iter()
                .filter(|m| m.group == group)
                .map(|m| m.id)
                .collect();
            let drawn = run.drawn(group).unwrap();
            let other = *pair.iter().find(|id| **id != drawn).unwrap();
            assert_eq!(run.defeat(other), Fall::default());
            let fall = run.defeat(drawn);
            assert_eq!(fall.events, [Event::Gate(1, 30)]);
            assert_eq!(fall.shown.len(), 3);
        }
    }

    /// SW Apollyon's floor 2: the Jidra stand on eight distinct drawn posts
    /// (the boss on one of them); each Jidra's fall adds its own Arboricole
    /// where it fell; the adds' last fall shows the floor's crates.
    #[test]
    fn jidra_stand_on_drawn_posts_and_call_their_adds() {
        let i = index("sw");
        let s = &sectors()[i];
        let jidra: Vec<u32> = s.mobs.iter().filter(|m| m.post).map(|m| m.id).collect();
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..16 {
            let run = Run::open(i, seed).unwrap();
            let mut places: Vec<[i32; 3]> = jidra
                .iter()
                .map(|id| run.place_of(*id).unwrap().map(|v| (v * 10.) as i32))
                .collect();
            seen.insert(places[0]);
            places.sort_unstable();
            places.dedup();
            assert_eq!(places.len(), 8);
        }
        assert!(seen.len() > 2, "{seen:?}");
        let mut run = Run::open(i, 4).unwrap();
        let adds: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 8)
            .map(|m| m.id)
            .collect();
        assert!(adds.iter().all(|id| !run.up(*id)));
        for (n, j) in s.mobs.iter().filter(|m| m.group == 7).enumerate() {
            let at = [-150., -0.5, -500. + n as f32];
            let fall = run.defeat_at(j.id, Some(at));
            assert!(fall.called);
            let add = j.id + 7;
            assert!(run.up(add));
            assert_eq!(run.place_of(add), Some(at));
        }
        for (n, id) in adds.iter().enumerate() {
            let shown = run.defeat(*id).shown;
            assert_eq!(shown.len(), if n + 1 == adds.len() { 3 } else { 0 });
        }
        assert_eq!(run.defeat(0x0102_6011).events, [Event::Gate(2, 30)]);
    }

    /// SW Apollyon's floor 3: the first three drawn mimics leave for the
    /// time, item and recovery crates where they stood; any other wakes as
    /// a monster; the fourth drawn one's fall opens the gate.
    #[test]
    fn mimics_swap_for_crates_or_wake() {
        let i = index("sw");
        let s = &sectors()[i];
        let mut run = Run::open(i, 21).unwrap();
        let drawn: Vec<u32> = (0..4).map(|d| run.drawn_at(9, d).unwrap()).collect();
        for m in s.mobs.iter().filter(|m| m.mimic) {
            assert!(run.disguised(m.id) && !run.up(m.id));
        }
        for (d, kind) in [CrateKind::Time, CrateKind::Item, CrateKind::Recover]
            .into_iter()
            .enumerate()
        {
            let at = run.place_of(drawn[d]).unwrap();
            let Examined::Swap(c, place) = run.examine(drawn[d]) else {
                panic!("{d}");
            };
            assert_eq!(s.crates[s.crate_index(c).unwrap()].kind, kind);
            assert_eq!(place, at);
            assert!(run.crate_shown(c) && !run.disguised(drawn[d]) && !run.up(drawn[d]));
            assert_eq!(run.examine(drawn[d]), Examined::Sealed);
        }
        let other = s
            .mobs
            .iter()
            .find(|m| m.mimic && !drawn.contains(&m.id))
            .unwrap()
            .id;
        assert_eq!(run.examine(other), Examined::Woke);
        assert!(run.up(other) && !run.disguised(other));
        assert!(run.defeat(other).events.is_empty());
        assert_eq!(run.examine(drawn[3]), Examined::Woke);
        assert_eq!(run.defeat(drawn[3]).events, [Event::Gate(3, 30)]);
    }

    /// SW Apollyon's floor 4: the day's element is taken on the first
    /// arrival there; only its elementals' last fall shows the loot crate.
    #[test]
    fn the_days_element_picks_the_elementals() {
        let i = index("sw");
        let s = &sectors()[i];
        let loot = 0x0102_602d;
        // Iceday (4): the Ice Elementals.
        let mut run = Run::open(i, 2).unwrap();
        run.arrive(3, 1);
        assert_eq!(run.day(), None);
        run.arrive(4, 4);
        run.arrive(4, 6);
        assert_eq!(run.day(), Some(4));
        for m in s
            .mobs
            .iter()
            .filter(|m| m.floor == 4 && m.name != "Ice Elemental")
        {
            assert!(run.defeat(m.id).shown.is_empty());
        }
        let ice: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.name == "Ice Elemental")
            .map(|m| m.id)
            .collect();
        assert!(run.defeat(ice[0]).shown.is_empty());
        assert!(run.defeat(ice[1]).shown.is_empty());
        let shown = run.defeat(ice[2]).shown;
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].0, loot);
        // Without the day taken, nothing shows it.
        let mut run = Run::open(i, 2).unwrap();
        for m in s.mobs.iter().filter(|m| m.floor == 4) {
            assert!(run.defeat(m.id).shown.is_empty());
        }
    }

    /// Temenos's Western Tower: each floor's three crates are dealt the
    /// item, time and recovery roles at entry (the item one paying the
    /// floor's loot); a fall shows the floor's next crate one time in four,
    /// three at most, where it fell; any fall opens the gate.
    #[test]
    fn dealt_crates_show_by_chance() {
        let i = index("tw");
        let s = &sectors()[i];
        assert_eq!((s.floors.len(), s.mobs.len(), s.crates.len()), (7, 51, 19));
        assert_eq!(s.deals.len(), 6);
        let mut firsts = std::collections::BTreeSet::new();
        let (mut falls, mut shows) = (0u32, 0u32);
        for seed in 0..64 {
            let mut run = Run::open(i, seed).unwrap();
            for deal in &s.deals {
                let mut kinds: Vec<CrateKind> =
                    deal.iter().map(|c| run.kind_of(*c).unwrap()).collect();
                if deal == &s.deals[0] {
                    firsts.insert(format!("{kinds:?}"));
                }
                kinds.sort_by_key(|k| *k as u8);
                assert_eq!(
                    kinds,
                    [CrateKind::Item, CrateKind::Time, CrateKind::Recover]
                );
            }
            // Floor 1's tigers: each fall opens the gate, the crates show
            // in their row's order.
            let mut shown = Vec::new();
            for m in s.mobs.iter().filter(|m| m.floor == 1) {
                let fall = run.defeat(m.id);
                falls += 1;
                for (c, place) in fall.shown {
                    assert_eq!(place, Place::Fallen);
                    shown.push(c);
                    shows += 1;
                }
                assert!(run.gate_open(1));
            }
            assert!(shown.len() <= 3);
            assert_eq!(shown, s.deals[0][..shown.len()]);
            // The crate dealt the item role pays floor 1's loot; the time
            // one extends.
            for c in &shown {
                match run.kind_of(*c).unwrap() {
                    CrateKind::Item => {
                        assert!(
                            matches!(run.open_crate(*c), Opened::Item(g) if g == s.loot_of(s.deals[0][0]))
                        )
                    }
                    CrateKind::Time => assert_eq!(run.open_crate(*c), Opened::Time(15)),
                    CrateKind::Recover => assert_eq!(run.open_crate(*c), Opened::Recover),
                    CrateKind::Loot | CrateKind::Mystic => unreachable!(),
                }
            }
        }
        assert!(firsts.len() > 2, "{firsts:?}");
        // About one fall in four shows a crate (fewer: three at most).
        assert!(
            shows * 10 > falls && shows * 3 < falls,
            "{shows} of {falls}"
        );
    }

    /// Temenos's Eastern Tower's shape: seven floors, four elementals and
    /// four dealt crates (item, mystic, time, recovery) on each of the first
    /// six, two of each on the seventh (the loot and mystic crates); each
    /// floor's Mystic Avatar stands only when its mystic crate calls it.
    #[test]
    fn the_table_holds_the_eastern_tower() {
        let s = &sectors()[index("te")];
        assert_eq!((s.entry, s.minutes, s.extend), (0x0102_51a4, 30, 15));
        assert_eq!(s.cards, [crate::limbus::WHITE_CARD]);
        assert_eq!((s.floors.len(), s.mobs.len(), s.crates.len()), (7, 33, 26));
        assert_eq!(s.deals.len(), 7);
        assert_eq!(s.late, 0b10_1010_1010_1010);
        let kind = |k| s.crates.iter().filter(|c| c.kind == k).count();
        assert_eq!(
            [
                kind(CrateKind::Item),
                kind(CrateKind::Mystic),
                kind(CrateKind::Time),
                kind(CrateKind::Recover),
                kind(CrateKind::Loot)
            ],
            [6, 7, 6, 6, 1]
        );
        let gates: Vec<u32> = (1..=6).map(|f| s.gate(f).unwrap().0).collect();
        assert_eq!(
            gates,
            [
                0x0102_51b4,
                0x0102_51b5,
                0x0102_51b6,
                0x0102_51b7,
                0x0102_51b8,
                0x0102_51b9
            ]
        );
        // Each mystic crate calls its floor's avatar.
        for c in s.crates.iter().filter(|c| c.kind == CrateKind::Mystic) {
            let summon = s.opens.iter().find_map(|(id, o)| match o {
                OnOpen::Summon(g) if *id == c.id => Some(*g),
                _ => None,
            });
            let avatar = s.mobs.iter().find(|m| Some(m.group) == summon).unwrap();
            assert_eq!(avatar.name, "Mystic Avatar");
            assert!(!s.stands_from_entry(avatar.group));
        }
    }

    /// The Eastern Tower's first floor of `seed`'s run: its elementals'
    /// falls show the floor's crates one by one in their row's order;
    /// returns the run and the shown crates.
    fn eastern_floor_one(seed: u64) -> (Run, Vec<u32>) {
        let i = index("te");
        let s = &sectors()[i];
        let mut run = Run::open(i, seed).unwrap();
        let mut shown = Vec::new();
        for m in s.mobs.iter().filter(|m| m.group == 1) {
            let fall = run.defeat(m.id);
            assert!(fall.events.is_empty());
            for (c, place) in fall.shown {
                assert_eq!(place, Place::Fallen);
                shown.push(c);
            }
        }
        assert_eq!(shown, s.deals[0]);
        (run, shown)
    }

    /// A mystic crate: its opening sends the floor's monsters away, locks
    /// the floor's other crates and calls the avatar where it stood; the
    /// avatar's fall unlocks the shown crates, and any of them opens the
    /// gate (and empties the rest). With no other crate shown, the avatar's
    /// fall opens the gate itself.
    #[test]
    fn a_mystic_crate_calls_its_avatar_and_locks_the_floor() {
        let i = index("te");
        let s = &sectors()[i];
        let avatar = s.mobs.iter().find(|m| m.group == 2).unwrap().id;
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..48 {
            let (mut run, shown) = eastern_floor_one(seed);
            let mystic = *shown
                .iter()
                .find(|c| run.kind_of(**c) == Some(CrateKind::Mystic))
                .unwrap();
            seen.insert(mystic);
            assert!(!run.up(avatar));
            let at = [355., -0.5, 150.];
            let (opened, events) = run.open_crate_at(mystic, Some(at));
            assert_eq!(opened, Opened::Mystic);
            // Every elemental already fell: none is sent away.
            assert_eq!(events, [Event::Locked, Event::Summoned]);
            assert!(run.up(avatar));
            assert_eq!(run.place_of(avatar), Some(at));
            for c in shown.iter().filter(|c| **c != mystic) {
                assert!(run.crate_locked(*c));
                assert_eq!(run.open_crate(*c), Opened::Locked);
            }
            assert_eq!(run.open_crate(mystic), Opened::Empty);
            let fall = run.defeat(avatar);
            assert_eq!(fall.events, [Event::Unlocked]);
            assert!(!run.gate_open(1));
            let other = *shown.iter().find(|c| **c != mystic).unwrap();
            let (_, events) = run.open_crate_at(other, None);
            assert_eq!(events, [Event::Gate(1, 30)]);
            for c in shown.iter().filter(|c| **c != mystic && **c != other) {
                assert_eq!(run.open_crate(*c), Opened::Empty);
            }
        }
        // The mystic role is dealt to each of the floor's crates.
        assert_eq!(seen.len(), 4, "{seen:?}");
        // Opened first, before any other crate shows: the floor's other
        // monsters go, the hidden crates never show, and the avatar's fall
        // opens the gate.
        let seed = (0..64)
            .find(|seed| {
                let run = Run::open(i, *seed).unwrap();
                run.kind_of(s.deals[0][0]) == Some(CrateKind::Mystic)
            })
            .unwrap();
        let mut run = Run::open(i, seed).unwrap();
        let elementals: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 1)
            .map(|m| m.id)
            .collect();
        assert_eq!(run.defeat(elementals[0]).shown.len(), 1);
        let (_, events) = run.open_crate_at(s.deals[0][0], None);
        assert_eq!(events, [Event::Away, Event::Locked, Event::Summoned]);
        for id in &elementals[1..] {
            assert!(!run.up(*id));
            assert_eq!(run.defeat(*id), Fall::default());
        }
        assert_eq!(run.defeat(avatar).events, [Event::Gate(1, 30)]);
        for c in &s.deals[0][1..] {
            assert!(!run.crate_shown(*c));
        }
    }

    /// Any other crate of an Eastern Tower floor sends the floor's monsters
    /// away, empties the floor's other crates (shown or not) and opens the
    /// gate; a time crate extends the clock as well.
    #[test]
    fn an_eastern_crate_sends_the_floor_away_and_opens_the_gate() {
        let i = index("te");
        let s = &sectors()[i];
        let seed = (0..64)
            .find(|seed| {
                let run = Run::open(i, *seed).unwrap();
                run.kind_of(s.deals[0][0]) == Some(CrateKind::Time)
            })
            .unwrap();
        let mut run = Run::open(i, seed).unwrap();
        let elementals: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 1)
            .map(|m| m.id)
            .collect();
        run.defeat(elementals[0]);
        let (opened, events) = run.open_crate_at(s.deals[0][0], None);
        assert_eq!(opened, Opened::Time(15));
        assert_eq!(events, [Event::Away, Event::Gate(1, 30)]);
        assert!(elementals[1..].iter().all(|id| !run.up(*id)));
        for c in &s.deals[0][1..] {
            assert!(run.crate_opened(*c) && !run.crate_shown(*c));
        }
        assert!(!run.up(s.mobs.iter().find(|m| m.group == 2).unwrap().id));
    }

    /// The Eastern Tower's last floor: the Dark Elementals' last fall shows
    /// the loot and mystic crates; Fenrir, called by the mystic one, locks
    /// the loot crate until he falls.
    #[test]
    fn the_eastern_towers_last_floor_holds_the_loot_behind_fenrir() {
        let i = index("te");
        let s = &sectors()[i];
        let seed = (0..64)
            .find(|seed| {
                let run = Run::open(i, *seed).unwrap();
                run.kind_of(s.deals[6][0]) == Some(CrateKind::Mystic)
            })
            .unwrap();
        let mut run = Run::open(i, seed).unwrap();
        let dark: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.group == 13)
            .map(|m| m.id)
            .collect();
        assert!(run.defeat(dark[0]).shown.is_empty());
        assert_eq!(run.defeat(dark[1]).shown.len(), 2);
        let (mystic, loot) = (s.deals[6][0], s.deals[6][1]);
        assert_eq!(run.kind_of(loot), Some(CrateKind::Loot));
        let (_, events) = run.open_crate_at(mystic, None);
        assert_eq!(events, [Event::Locked, Event::Summoned]);
        assert_eq!(run.open_crate(loot), Opened::Locked);
        let fenrir = s.mobs.iter().find(|m| m.group == 14).unwrap();
        assert_eq!(fenrir.model, 792);
        assert_eq!(run.defeat(fenrir.id).events, [Event::Unlocked]);
        assert!(matches!(run.open_crate(loot), Opened::Loot(g) if g == s.loot_of(s.deals[6][0])));
        assert_eq!(run.phase, Phase::Won);
    }

    /// LandSandBoat's warnings come once each, then the time-out.
    #[test]
    fn the_clock_warns_and_runs_out() {
        let mut run = Run::open(nw(), 1).unwrap();
        let mut warned = Vec::new();
        let mut end = None;
        for _ in 0..30 * 60 * 60 {
            match run.tick() {
                Some(Event::TimeLeft(s)) => warned.push(s),
                Some(e) => end = Some(e),
                None => {}
            }
        }
        assert_eq!(warned, WARNINGS);
        assert_eq!(end, Some(Event::TimedOut(run.sector)));
        assert!(run.out_due());
        assert_eq!(run.exit(), engine(run.definition().lose));
        // A fall loses an open run only.
        let mut run = Run::open(nw(), 1).unwrap();
        assert_eq!(run.fall(), Some(Event::Fell(run.sector)));
        assert_eq!(run.fall(), None);
        assert!(run.out_due());
    }

    /// Every group with a `random` rule draws one of its own members, and
    /// the draw follows the seed.
    #[test]
    fn the_draws_are_members_of_their_groups() {
        let s = &sectors()[nw()];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let run = Run::open(nw(), seed).unwrap();
            for g in [2, 4, 6, 8] {
                let id = run.drawn(g).unwrap();
                assert_eq!(s.mobs[s.mob_index(id).unwrap()].group, g);
                if g == 2 {
                    seen.insert(id);
                }
            }
            assert_eq!(run.drawn(1), None);
        }
        assert!(seen.len() > 3, "{seen:?}");
    }

    #[test]
    fn a_malformed_table_is_refused() {
        let head = "entry\t38\t01026162\tV\t0\t0\t0\t0\nsector\tx\t38\t01026162\t30\t5\t350\tX\n";
        assert!(parse("floor\tx\t1\t0\t0\t0\t-\t0\t0\t0\n").is_err());
        assert!(parse(&format!("{head}sector\tx\t38\t01026162\t30\t5\t350\tX\n")).is_err());
        // A sector whose entry has no entry row, an entry of another zone.
        assert!(parse("sector\tx\t38\t01026162\t30\t5\t350\tX\n").is_err());
        assert!(parse("entry\t38\t01025162\tV\t0\t0\t0\t0\n").is_err());
        assert!(parse(&head.replace("\t350\t", "\t734\t")).is_err());
        assert!(parse(&head.replace("\t350\t", "\t350,734\t")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\tsometimes\tgate\t1\n")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\t0\tgate\t1\n")).is_err());
        assert!(parse(&format!("{head}group\tx\t1\tdeath\tsummon\t1\n")).is_err());
        // A chip the bag does not hold.
        assert!(parse(&format!("{head}chip\tx\t65000\n")).is_err());
        // A sector with no floors is refused by its shape.
        assert!(parse(head).is_err());
        // A one-floor sector: a monster whose fall shows the loot crate.
        let one = format!(
            "{head}exit\tx\twin\t1\t0\t1\nexit\tx\tlose\t2\t0\t2\n\
             floor\tx\t1\t0\t0\t0\t-\t0\t0\t0\n\
             mob\tx\t1\t1\t01026001\tM\t0\t0\t0\tspawn\t1\t1\t1\tnm\t0\n\
             crate\tx\t01026002\tloot\t0\t0\t0\thidden\n\
             loot\tx\t01026002\t1\t1\t1875\t50\n\
             group\tx\t1\tdeath\tcrate\t01026002\n"
        );
        assert!(parse(&one).is_ok());
        // A late group nothing calls, a count past its group, a draw past
        // its members, a link of no crate.
        assert!(parse(&format!("{one}late\tx\t1\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\t2\tcrate\t01026002\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\trandom2\tcrate\t01026002\n")).is_err());
        assert!(parse(&format!("{one}link\tx\t01026002\t01026003\n")).is_err());
        // A spot crate with no spots.
        let spot = one.replace("0\thidden", "0\tspot");
        assert!(parse(&spot).is_err());
        assert!(parse(&format!("{spot}spot\tx\t1\t0\t1\n")).is_ok());
        // A condition: a race or a day word the table does not know, a day
        // condition with no day floor, a day floor with no day condition.
        assert!(parse(&format!("{one}when\tx\t1\trace\tmoogle\n")).is_err());
        assert!(parse(&format!("{one}when\tx\t1\trace\tgalka\n")).is_ok());
        assert!(parse(&format!("{one}when\tx\t1\tday\tfire\n")).is_err());
        assert!(parse(&format!("{one}day\tx\t1\n")).is_err());
        assert!(parse(&format!("{one}day\tx\t1\nwhen\tx\t1\tday\tfire\n")).is_ok());
        assert!(parse(&format!("{one}day\tx\t1\nwhen\tx\t1\tday\tmud\n")).is_err());
        // A post monster with no post; an add of no late monster; a swap
        // with no mimic.
        let post = one.replace("\tspawn\t", "\tpost\t");
        assert!(parse(&post).is_err());
        assert!(parse(&format!("{post}post\tx\t1\t0\t1\n")).is_ok());
        assert!(parse(&format!("{one}group\tx\t1\tdeath\tadd\t1\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\topen\tswap\t01026002\n")).is_err());
        // An add of a late monster of another group.
        let add = format!(
            "{one}mob\tx\t1\t2\t01026003\tA\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             late\tx\t2\n"
        );
        assert!(parse(&add).is_err());
        assert!(parse(&format!("{add}group\tx\t1\tdeath\tadd\t2\n")).is_ok());
        // A deal of a shown crate or of no crate, a next of no deal, a
        // chance of one in one.
        assert!(parse(&format!("{one}deal\tx\t01026002\t01026009\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\tchance4\tnext\t1\n")).is_err());
        assert!(parse(&format!("{one}group\tx\t1\tchance1\tgate\t1\n")).is_err());
        let deal = format!(
            "{one}crate\tx\t01026003\ttime\t0\t0\t0\thidden\n\
             crate\tx\t01026004\trecover\t0\t0\t0\thidden\n\
             deal\tx\t01026003\t01026004\n"
        );
        assert!(parse(&deal).is_ok());
        assert!(parse(&format!("{deal}group\tx\t1\tchance4\tnext\t1\n")).is_ok());
        assert!(parse(&format!("{deal}deal\tx\t01026003\t01026004\n")).is_err());
        // An opens row: of no crate, of no deal, a gate past the floors, a
        // summon of a group standing from the entry; an unlock of no deal.
        assert!(parse(&format!("{deal}opens\tx\t01026003\tempty\t1\n")).is_ok());
        assert!(parse(&format!("{deal}opens\tx\t01026009\tempty\t1\n")).is_err());
        assert!(parse(&format!("{deal}opens\tx\t01026003\tlock\t2\n")).is_err());
        assert!(parse(&format!("{deal}opens\tx\t01026003\tgate\t1\n")).is_err());
        assert!(parse(&format!("{deal}opens\tx\t01026003\tsummon\t1\n")).is_err());
        assert!(parse(&format!("{deal}opens\tx\t01026003\tvanish\t1\n")).is_err());
        assert!(parse(&format!("{deal}group\tx\t1\tdeath\tunlock\t1\n")).is_ok());
        assert!(parse(&format!("{deal}group\tx\t1\tdeath\tunlock\t2\n")).is_err());
        assert!(parse(&format!("{deal}group\tx\t1\tdeath\tunlock\t1,1\n")).is_err());
        assert!(parse(&format!("{add}opens\tx\t01026002\tsummon\t2\n")).is_ok());
        let mystic = deal.replace("\ttime\t", "\tmystic\t");
        assert!(parse(&mystic).is_ok());
        // Fight rules: a call of a reserve group parses; of a late group not
        // reserve, of a group standing from the entry, of no monster, a relay
        // by another trigger, an empty of no deal do not.
        let reserve = format!(
            "{one}mob\tx\t1\t2\t01026003\tA\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             reserve\tx\t2\n"
        );
        assert!(parse(&reserve).is_err());
        let call = format!("{reserve}fight\tx\t01026001\thp50\tcall\t2\n");
        assert!(parse(&call).is_ok());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\thp50/300\tcall\t2\n")).is_ok());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\tafter120\tcall\t2\n")).is_ok());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\trelay\trelay\t2,2\n")).is_ok());
        assert!(parse(&format!(
            "{reserve}fight\tx\t01026001\tengage\trelay\t2,2\n"
        ))
        .is_err());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\trelay\tcall\t2\n")).is_err());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\thp0\tcall\t2\n")).is_err());
        assert!(parse(&format!("{reserve}fight\tx\t01026009\thp50\tcall\t2\n")).is_err());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\thp50\tcall\t1\n")).is_err());
        assert!(parse(&format!("{reserve}fight\tx\t01026001\tengage\tempty\t1\n")).is_err());
        assert!(parse(&format!("{add}fight\tx\t01026001\thp50\tcall\t2\n")).is_err());
        // A reserve group a fall moves.
        assert!(parse(&format!("{call}group\tx\t1\tdeath\tadd\t2\n")).is_err());
        // A turn of known, distinct monsters; a guard within its group.
        assert!(parse(&format!("{call}turn\tx\t7\t01026001\t01026003\n")).is_ok());
        assert!(parse(&format!("{call}turn\tx\t7\t01026001\t01026001\n")).is_err());
        assert!(parse(&format!("{call}turn\tx\t7\t01026001\t01026009\n")).is_err());
        assert!(parse(&format!("{call}guard\tx\t01026003\t1\t1\n")).is_ok());
        assert!(parse(&format!("{call}guard\tx\t01026003\t1\t2\n")).is_err());
        // A strike of another group's monster, a struck rule that adds; a
        // strike of its own group, a struck rule that opens a gate.
        let strike = format!("{add}group\tx\t2\tdeath\tadd\t1\n");
        assert!(parse(&strike).is_err());
        let strike = format!(
            "{one}mob\tx\t1\t2\t01026003\tB\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             mob\tx\t1\t3\t01026004\tC\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             late\tx\t3\n\
             group\tx\t1\tdeath\tstrike\t01026003\n\
             group\tx\t2\tstruck\tadd\t1\n"
        );
        assert!(parse(&strike).is_ok());
        assert!(parse(&format!("{strike}group\tx\t2\tdeath\tstrike\t01026003\n")).is_err());
        assert!(parse(&format!("{strike}group\tx\t2\tstruck\tgate\t1\n")).is_err());
        // A rouse of a late group; not of a reserve one.
        assert!(parse(&format!("{add}opens\tx\t01026002\trouse\t2\n")).is_ok());
        assert!(parse(&format!("{call}opens\tx\t01026002\trouse\t2\n")).is_err());
    }

    fn cs() -> usize {
        index("cs")
    }

    /// CS Apollyon's fight rules: a boss that fights calls its first support
    /// set, then whenever the set it called last is gone the other (again);
    /// nothing stands while it does not fight or a set's bodies are not
    /// ready; the turn timer sets the next boss on the character seven
    /// minutes after the first engagement, and every seven minutes after.
    #[test]
    fn bosses_relay_their_supports_and_turn_in_order() {
        let s = &sectors()[cs()];
        let mut run = Run::open(cs(), 3).unwrap();
        let (jack, naqba, dee) = (0x0102_6109, 0x0102_6111, 0x0102_6118);
        let ids = |g: u8| -> Vec<u32> { s.members(g).map(|i| s.mobs[i].id).collect() };
        let (a, b) = (ids(2), ids(3));
        // Every support joins; none stands.
        for m in &s.mobs {
            assert!(run.joins(m.id));
            assert_eq!(run.up(m.id), [jack, naqba, dee].contains(&m.id));
        }
        let fights = |id: u32| (id == jack).then_some(100u8);
        assert_eq!(run.fight(|_| None, |_| true), (vec![], vec![]));
        // Not ready: nothing.
        assert_eq!(run.fight(fights, |_| false).0, Vec::<u32>::new());
        assert_eq!(
            run.fight(fights, |_| true),
            (a.clone(), vec![Event::Called])
        );
        assert_eq!(run.fight(fights, |_| true).0, Vec::<u32>::new());
        for id in &a {
            run.defeat(*id);
        }
        assert_eq!(run.fight(fights, |_| true).0, b);
        for id in &b {
            run.defeat(*id);
        }
        assert_eq!(run.fight(fights, |_| true).0, a);
        // The turns: Dee Wapa after Jackbodokk, then Na'Qba (20 minutes
        // hold two turns).
        assert_eq!(run.turn_tick(|id| id == jack), None);
        for _ in 0..7 * 60 * SECOND - 1 {
            run.tick();
            assert_eq!(run.turn_tick(|_| false), None);
        }
        run.tick();
        assert_eq!(run.turn_tick(|_| false), Some(dee));
        // A fallen boss is not set on the character; its turn passes.
        run.defeat(naqba);
        for _ in 0..7 * 60 * SECOND {
            run.tick();
        }
        assert_eq!(run.turn_tick(|_| false), None);
        assert!(run.open_run());
        // A fallen boss calls nothing: with Jackbodokk and Na'Qba fallen,
        // only Dee Wapa's first set answers, and his Yagudo's Elemental.
        run.defeat(jack);
        let mut dee_calls = ids(6);
        dee_calls.extend(ids(10));
        assert_eq!(ids(10), [0x0102_6119]);
        assert_eq!(run.fight(|_| Some(100), |_| true).0, dee_calls);
        // Grognard Impaler (Jackbodokk's second set) calls his Orc's Wyvern
        // as he first fights in the run, once.
        assert_eq!(ids(9), [0x0102_6110]);
        let mut run = Run::open(cs(), 3).unwrap();
        let impaler = 0x0102_610f;
        let jack_fights = |id: u32| (id == jack).then_some(100u8);
        run.fight(jack_fights, |_| true);
        for id in &a {
            run.defeat(*id);
        }
        assert_eq!(run.fight(jack_fights, |_| true).0, b);
        assert!(run.up(impaler));
        let both = |id: u32| (id == jack || id == impaler).then_some(100u8);
        assert_eq!(run.fight(both, |_| true).0, ids(9));
        run.defeat(0x0102_6110);
        assert_eq!(run.fight(both, |_| true).0, Vec::<u32>::new());
    }

    /// Central Temenos's 2nd Floor: an elemental's fall strikes down the
    /// one weak to it, whose avatar stands where it stood; a struck one
    /// fires no other rule.
    #[test]
    fn a_fall_strikes_down_the_weak_elemental() {
        let i = index("c2");
        let s = &sectors()[i];
        let mut run = Run::open(i, 5).unwrap();
        let (fire, ice, shiva, ifrit) = (0x0102_5109, 0x0102_510a, 0x0102_5110, 0x0102_510f);
        assert!(!run.up(shiva) && !run.joins(shiva));
        let fall = run.defeat(fire);
        assert_eq!(fall.events, [Event::Struck]);
        assert!(fall.called);
        assert!(run.is_defeated(ice) && run.up(shiva) && !run.up(ifrit));
        assert_eq!(
            run.place_of(shiva),
            Some(s.mobs[s.mob_index(ice).unwrap()].at)
        );
        // The struck Ice Elemental counts no fall of its own.
        assert_eq!(run.defeat(ice), Fall::default());
    }

    fn cb() -> usize {
        index("cb")
    }

    /// Central Temenos's Basement: 15 minutes, 5 more a marked Aern; the
    /// White Card and the Metal Chip; its 27 Aerns rise up to five times,
    /// in ten squads of which six are marked; eight pets in reserve, the
    /// Temenos Ghrah late.
    #[test]
    fn the_table_holds_central_temenos_basement() {
        let s = &sectors()[cb()];
        assert_eq!((s.zone, s.entry), (crate::limbus::TEMENOS, 0x0102_51a4));
        assert_eq!((s.minutes, s.extend), (15, 5));
        assert_eq!(s.cards, [crate::limbus::WHITE_CARD]);
        assert_eq!(s.chips, [2127]);
        assert_eq!((s.floors.len(), s.mobs.len(), s.crates.len()), (1, 36, 1));
        assert_eq!(s.members(1).count(), 27);
        assert_eq!(
            s.risers,
            [Riser {
                group: 1,
                rule: crate::monster_reraise::Reraise {
                    times: 5,
                    chance: 40,
                    hp: 100,
                    seconds: 12,
                },
                coins: 3,
            }]
        );
        assert_eq!(s.squads.len(), 1);
        assert_eq!((s.squads[0].draw, s.squads[0].sizes.len()), (6, 10));
        assert!((2..=9).all(|g| s.reserve_group(g)));
        assert!(!s.stands_from_entry(10) && !s.reserve_group(10));
        assert_eq!(s.fights.len(), 8);
    }

    /// One member of each of six squads is marked, never two of a squad,
    /// and the draw follows the seed.
    #[test]
    fn six_squads_each_mark_one_aern() {
        let s = &sectors()[cb()];
        let members: Vec<u32> = s.members(1).map(|i| s.mobs[i].id).collect();
        let mut draws = std::collections::BTreeSet::new();
        for seed in 0..40u64 {
            let run = Run::open(cb(), seed).unwrap();
            let mut at = 0;
            let mut marked = 0;
            for size in &s.squads[0].sizes {
                let squad = &members[at..at + usize::from(*size)];
                let n = squad.iter().filter(|id| run.is_marked(**id)).count();
                assert!(n <= 1, "seed {seed}");
                marked += n;
                at += usize::from(*size);
            }
            assert_eq!(marked, 6);
            assert!(s
                .mobs
                .iter()
                .filter(|m| m.group != 1)
                .all(|m| !run.is_marked(m.id)));
            draws.insert(
                members
                    .iter()
                    .map(|id| run.is_marked(*id))
                    .collect::<Vec<_>>(),
            );
        }
        assert!(draws.len() > 10);
        let (a, b) = (Run::open(cb(), 3).unwrap(), Run::open(cb(), 3).unwrap());
        assert!(members
            .iter()
            .all(|id| a.is_marked(*id) == b.is_marked(*id)));
    }

    /// An Aern's fall may raise it: it is no defeat and fires no rule; 12
    /// seconds later (its body ready) it rises where it fell at full HP. Its
    /// rises stop at five; its last fall counts, a marked one extends the
    /// clock; the last Aern's fall stands the Ghrah where it fell, whose
    /// fall shows the loot crate.
    #[test]
    fn the_basements_aerns_rise_until_their_last_fall() {
        let s = &sectors()[cb()];
        let ghrah = 0x0102_5140;
        let loot = 0x0102_511c;
        for seed in [1u64, 2, 17, 99] {
            let mut run = Run::open(cb(), seed).unwrap();
            assert!(!run.up(ghrah) && !run.joins(ghrah));
            let aerns: Vec<u32> = s.members(1).map(|i| s.mobs[i].id).collect();
            let (mut rose, mut extended) = (0, 0);
            let mut last = [0f32; 3];
            for (n, id) in aerns.iter().enumerate() {
                let at = [n as f32, -1., -400. - n as f32];
                loop {
                    assert!(run.up(*id));
                    let before = run.remaining();
                    let risen = run.rises(*id);
                    let fall = run.defeat_at(*id, Some(at));
                    assert_eq!(fall.risen, risen);
                    if !fall.rose {
                        assert!(run.is_defeated(*id) && !run.is_down(*id));
                        let marked = run.is_marked(*id);
                        let extend = Event::Extended(5, run.minutes_left());
                        assert_eq!(fall.events.contains(&extend), marked);
                        if marked {
                            extended += 1;
                            assert_eq!(run.remaining(), before + 5 * 60 * SECOND);
                        }
                        break;
                    }
                    rose += 1;
                    assert!(fall.events.is_empty() && fall.shown.is_empty());
                    assert!(run.is_down(*id) && !run.up(*id) && run.joins(*id));
                    assert!(!run.is_defeated(*id));
                    assert_eq!(run.rises(*id), risen + 1);
                    // Not before its wait, nor while its body is not ready.
                    for _ in 0..12 * SECOND - 1 {
                        run.tick();
                    }
                    assert!(run.rise_tick(|_| true).is_empty());
                    run.tick();
                    assert!(run.rise_tick(|_| false).is_empty());
                    assert_eq!(run.rise_tick(|_| true), [(*id, at, 100)]);
                    assert!(run.up(*id) && !run.is_down(*id));
                    assert_eq!(run.place_of(*id), Some(at));
                }
                assert!(run.rises(*id) <= 5);
                last = at;
                // The Ghrah stands only after the last Aern's last fall.
                assert_eq!(run.up(ghrah), n + 1 == aerns.len());
            }
            assert_eq!(extended, 6);
            assert!(rose > 0, "seed {seed}");
            assert_eq!(run.place_of(ghrah), Some(last));
            assert!(!run.crate_shown(loot));
            assert!(!run.defeat(ghrah).rose);
            assert!(run.crate_shown(loot));
            assert!(matches!(run.open_crate(loot), Opened::Loot(_)));
        }
    }

    /// An Aern rises at most five times; an ended run raises none.
    #[test]
    fn a_riser_stops_rising_after_its_rises() {
        let i = cb();
        let id = 0x0102_511d;
        for seed in 0..50u64 {
            let mut run = Run::open(i, seed).unwrap();
            let mut falls = 0;
            while run.up(id) || run.is_down(id) {
                if run.is_down(id) {
                    for _ in 0..12 * SECOND {
                        run.tick();
                    }
                    assert_eq!(run.rise_tick(|_| true).len(), 1);
                    continue;
                }
                run.defeat(id);
                falls += 1;
                assert!(falls <= 6);
            }
            assert_eq!(usize::from(run.rises(id)) + 1, falls);
            assert!(run.is_defeated(id));
        }
        let seed = (0..200u64)
            .find(|seed| Run::open(i, *seed).unwrap().defeat(id).rose)
            .unwrap();
        let mut run = Run::open(i, seed).unwrap();
        assert!(run.defeat(id).rose);
        run.phase = Phase::TimedOut;
        for _ in 0..12 * SECOND {
            run.tick();
        }
        assert!(run.rise_tick(|_| true).is_empty());
        assert!(!run.joins(id));
    }

    /// The reraise and squads rows, the marked trigger and the time and
    /// summon actions: malformed rows are refused.
    #[test]
    fn a_malformed_riser_is_refused() {
        let head = "entry\t37\t010251a4\tV\t0\t0\t0\t0\n\
             sector\tx\t37\t010251a4\t15\t5\t349\tX\n\
             exit\tx\twin\t1\t0\t1\nexit\tx\tlose\t2\t0\t2\n\
             floor\tx\t1\t0\t0\t0\t-\t0\t0\t0\n\
             mob\tx\t1\t1\t01025001\tA\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             mob\tx\t1\t1\t01025002\tA\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             mob\tx\t1\t1\t01025003\tA\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             mob\tx\t1\t2\t01025004\tG\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             late\tx\t2\n\
             crate\tx\t01025005\tloot\t0\t0\t0\thidden\n\
             loot\tx\t01025005\t1\t1\t1875\t50\n\
             group\tx\t2\tall\tcrate\t01025005\n";
        // The late Ghrah stands only by the summon.
        assert!(parse(head).is_err());
        let one = format!("{head}group\tx\t1\tall\tsummon\t2\n");
        assert!(parse(&one).is_ok());
        let ok = format!(
            "{one}reraise\tx\t1\t5\t40\t100\t12\t3\nsquads\tx\t1\t2\t1,2\n\
             group\tx\t1\tmarked\ttime\t5\n"
        );
        assert!(parse(&ok).is_ok());
        // Another group may rise too (the late one here).
        assert!(parse(&format!("{ok}reraise\tx\t2\t1\t100\t50\t600\t0\n")).is_ok());
        for bad in [
            // Reraise: words out of bounds, too many coins, a group of no
            // members, a second row of a group, a short row.
            "reraise\tx\t2\t0\t40\t100\t12\t3\n",
            "reraise\tx\t2\t5\t0\t100\t12\t3\n",
            "reraise\tx\t2\t5\t101\t100\t12\t3\n",
            "reraise\tx\t2\t5\t40\t0\t12\t3\n",
            "reraise\tx\t2\t5\t40\t100\t0\t3\n",
            "reraise\tx\t2\t5\t40\t100\t601\t3\n",
            "reraise\tx\t2\t5\t40\t100\t12\t11\n",
            "reraise\tx\t2\t5\t40\t100\t12\tthree\n",
            "reraise\tx\t0\t5\t40\t100\t12\t3\n",
            "reraise\tx\t3\t5\t40\t100\t12\t3\n",
            "reraise\tx\t1\t5\t40\t100\t12\t3\n",
            "reraise\tx\t2\t5\t40\t100\t12\n",
            // Squads: sizes not the group's members, no draw, a draw past
            // the squads, an empty squad, a second row, a group of none.
            "squads\tx\t2\t1\t2\n",
            "squads\tx\t2\t0\t1\n",
            "squads\tx\t2\t2\t1\n",
            "squads\tx\t2\t1\t0,1\n",
            "squads\tx\t1\t1\t3\n",
            "squads\tx\t3\t1\t3\n",
            "squads\tx\t2\t1\tone\n",
            // A marked rule of a group with no squads; time out of bounds.
            "group\tx\t2\tmarked\ttime\t5\n",
            "group\tx\t1\tdeath\ttime\t0\n",
            "group\tx\t1\tdeath\ttime\t31\n",
            // A summon of a group standing from the entry, of its own
            // group, of no group.
            "group\tx\t2\tall\tsummon\t1\n",
            "group\tx\t1\tall\tsummon\t1\n",
            "group\tx\t1\tall\tsummon\t3\n",
        ] {
            assert!(parse(&format!("{ok}{bad}")).is_err(), "{bad:?}");
        }
        // The squads' sizes must split the group: 1 and 1 do not split 3.
        assert!(parse(&ok.replace("\t1,2\n", "\t1,1\n")).is_err());
        // A reserve group does not rise, nor is it summoned.
        let reserve = format!(
            "{one}mob\tx\t1\t3\t01025006\tP\t0\t0\t0\tspawn\t1\t1\t1\ttroop\t0\n\
             reserve\tx\t3\nfight\tx\t01025001\thp50\tcall\t3\n"
        );
        assert!(parse(&reserve).is_ok());
        assert!(parse(&format!("{reserve}reraise\tx\t3\t1\t100\t100\t1\t0\n")).is_err());
        assert!(parse(&format!("{reserve}group\tx\t1\tdeath\tsummon\t3\n")).is_err());
    }
}
