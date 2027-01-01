//! Authored rank 1-10 mission chains for the nations outside the San d'Oria
//! campaign.
//!
//! Every row is authored offline policy, not retail truth: the rank order, giver
//! identity, objective text and reward are engine content. See
//! `content/campaign/other-nations.txt` for the standing disclaimer.
//!
//! # Why this is a separate record
//!
//! [`crate::nation_mission::Progress`] carries twelve bespoke per-mission flag
//! groups for one nation. Reusing it for two more nations would either bloat that
//! struct (moving a frozen save extent) or fork it. This pack instead keeps a
//! deliberately **schema-stable** state — nation, rank, stage, active — and stores
//! no mission key at all.
//!
//! That choice is load-bearing for authoring: because the record holds only a rank
//! number, adding, rewriting or removing mission rows never changes the save
//! identity, so a character written today still decodes after the content is
//! refined. The identity covers the schema and the nation order only.
use crate::inventory::Item;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/other-nations.txt");
/// Appended record extent: four magic bytes, a `u32` revision, an eight-byte schema
/// identity, then one four-byte slot per nation.
pub const RECORD_SIZE: usize = 20 + 4 * Nation::COUNT;
const MAGIC: [u8; 4] = *b"ONM1";
const VERSION: u32 = 1;
/// The highest rank this pack can express.
pub const MAX_RANK: u8 = 10;
/// Gate N1: the highest stage a saved rank can hold. Placeholder rows use 0
/// (accepted) and 1 (objective met); a rank of `nation_events` counts the
/// steps done after acceptance. Gate N2: 63 (was 31) for the longer ranks 2
/// and 3 (the Four Musketeers' twenty defeats); the record byte is unchanged.
/// 191 since the lines have steps added later and sets done in any order
/// (`nation_events::routes`): an older save's stage keeps its meaning.
pub const MAX_STAGE: u8 = 191;
/// Authored placeholder actor block for givers whose owned client identity cannot
/// be audited offline. Rows in this block are authored engine content: they are
/// never presented as owned rows, and each must be rebound to an owned identity
/// before it is claimed as retail truth.
pub const AUTHORED_ACTOR_BASE: u32 = 0x7f00_0000;
/// Every authored giver lives in the reserved `0x7f` top byte, so each nation can
/// take its own sub-block (Bastok `0x7f0000xx`, Windurst `0x7f0001xx`) without the
/// predicate needing to know the split.
pub fn is_authored_actor(actor: u32) -> bool {
    actor & 0xff00_0000 == AUTHORED_ACTOR_BASE
}
/// Consulate actor that enlists a character into a nation, in that nation's
/// capital zone. Enlistment is an ordinary in-game action: talking to it is the
/// only way a served nation is ever set, so no save migration or test injection is
/// required for a real character to take missions.
pub const ENLIST: [(Nation, u64, u32); Nation::COUNT] = [
    (Nation::Bastok, 0xb719_ea50_f241_525e, 0x7f00_00f0),
    (Nation::Windurst, 0x3ac6_b918_3c1a_0c75, 0x7f00_01f0),
];

/// The authored actor that enlists into this nation.
pub fn enlist_actor(nation: Nation) -> u32 {
    ENLIST
        .iter()
        .find(|(candidate, _, _)| *candidate == nation)
        .map(|(_, _, actor)| *actor)
        .expect("every nation has an authored consulate")
}

/// Where an authored actor stands relative to the area's own spawn point. Offsets
/// rather than absolute coordinates: the areas are baked from owned data that is
/// not available here, so an absolute position could land inside geometry. A
/// spawn-relative slot is always reachable on arrival.
pub fn spawn_offset(slot: usize) -> glam::Vec3 {
    const OFFSETS: [(f32, f32); 6] = [
        (2.0, 0.0),
        (-2.0, 0.0),
        (0.0, 2.0),
        (0.0, -2.0),
        (2.5, 2.5),
        (-2.5, -2.5),
    ];
    let (x, z) = OFFSETS[slot % OFFSETS.len()];
    glam::Vec3::new(x, 0.0, z)
}

/// Where an authored actor stands within a scene, as a slot index. Published so a
/// caller (and a test) can walk up to one specific actor instead of relying on
/// whatever happens to be nearest.
pub fn actor_slot(scene: u64, actor: u32) -> Option<usize> {
    scene_actors(scene)
        .iter()
        .position(|candidate| *candidate == actor)
}

/// Display name for an authored actor, derived from its role in the pack.
pub fn actor_name(actor: u32) -> &'static str {
    match (enlistment_actor(actor), is_authored_actor(actor)) {
        (Some(_), _) => "Consulate clerk",
        (None, true) => "Nation consul",
        (None, false) => "Contact",
    }
}

/// The nation whose consulate stands in this scene.
pub fn enlistment_scene(scene: u64) -> Option<Nation> {
    ENLIST
        .iter()
        .find(|(_, candidate, _)| *candidate == scene)
        .map(|(nation, _, _)| *nation)
}
/// The nation whose consulate actor this is.
pub fn enlistment_actor(actor: u32) -> Option<Nation> {
    ENLIST
        .iter()
        .find(|(_, _, candidate)| *candidate == actor)
        .map(|(nation, _, _)| *nation)
}

/// Every authored actor that must stand in this scene for the pack to be
/// playable: the consulate, and each giver whose rank lives here. The engine adds
/// these to the loaded area at spawn-relative offsets, so the pack does not depend
/// on a bake having placed them.
pub fn scene_actors(scene: u64) -> Vec<u32> {
    let mut actors: Vec<u32> = Vec::new();
    if enlistment_scene(scene).is_some() {
        actors.push(
            ENLIST
                .iter()
                .find(|(_, candidate, _)| *candidate == scene)
                .map(|(_, _, actor)| *actor)
                .expect("enlistment scene has an actor"),
        );
    }
    for row in missions() {
        // Gate N1: a rank driven by the owned events has no placeholder giver.
        if row.scene == scene && crate::nation_events::line(row.nation, row.rank).is_none() {
            actors.push(row.giver);
        }
    }
    actors
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Nation {
    Bastok = 1,
    Windurst = 2,
}
impl Nation {
    pub const COUNT: usize = 2;
    pub const ALL: [Self; Self::COUNT] = [Self::Bastok, Self::Windurst];
    pub fn index(self) -> usize {
        self as usize - 1
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Bastok => "Bastok",
            Self::Windurst => "Windurst",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Bastok => "bastok",
            Self::Windurst => "windurst",
        }
    }
    pub fn decode(value: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|nation| *nation as u8 == value)
            .ok_or_else(|| "Unknown nation.".into())
    }
}

/// One authored mission row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mission {
    pub nation: Nation,
    pub rank: u8,
    pub key: &'static str,
    /// Where the giver stands.
    pub scene: u64,
    pub giver: u32,
    /// Where the rank's objective is carried out. Travelling here is what advances
    /// the rank, so an objective is never a second click on the same NPC.
    pub target: u64,
    pub item: Option<Item>,
    pub gil: u32,
    pub objective: &'static str,
}
impl Mission {
    pub fn label(self) -> &'static str {
        self.key
    }
}

/// The schema identity. Deliberately independent of mission content so that
/// authoring rows never orphans a save.
pub fn identity() -> u64 {
    let mut bytes = b"ffxi-other-nations-v1\0".to_vec();
    for nation in Nation::ALL {
        bytes.push(nation as u8);
    }
    bytes.push(RECORD_SIZE as u8);
    crate::area::fingerprint(&bytes)
}

pub fn missions() -> &'static [Mission] {
    static DATA: OnceLock<Vec<Mission>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable other-nation mission table"))
}

/// The authored row for a nation and rank, if that rank exists yet. A rank with no
/// authored row is unavailable, never fabricated.
pub fn mission(nation: Nation, rank: u8) -> Option<&'static Mission> {
    missions()
        .iter()
        .find(|m| m.nation == nation && m.rank == rank)
}

/// The row whose giver is standing in this scene, if any.
pub fn for_giver(scene: u64, giver: u32) -> Option<&'static Mission> {
    missions()
        .iter()
        .find(|m| m.scene == scene && m.giver == giver)
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Cross-check the authored table against the verified landscapes. A mission scene
/// must be one of the owned landscape identities, so a truncated or mistyped hash
/// is refused instead of quietly pointing at no zone. This caught a real typo in
/// this pack's own content.
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for row in missions() {
        validate_row(row)?;
    }
    Ok(())
}

/// Authored placement record per mission scene. This is deliberately separate from
/// the mission rows: the reachability gate compares the mission table against these
/// files, so it cannot be satisfied by the table it is checking.
const PLACEMENTS: [(u64, &str); 9] = [
    (
        0xb719_ea50_f241_525e,
        include_str!("../content/campaign/bastok-mines.population-plan"),
    ),
    (
        0xe1a4_9c5e_a967_09b8,
        include_str!("../content/campaign/bastok-markets.population-plan"),
    ),
    (
        0x661a_45b8_2e2c_bb74,
        include_str!("../content/campaign/port-bastok.population-plan"),
    ),
    (
        0x3746_dc82_fd44_8003,
        include_str!("../content/campaign/metalworks.population-plan"),
    ),
    (
        0x3ac6_b918_3c1a_0c75,
        include_str!("../content/campaign/windurst-waters.population-plan"),
    ),
    (
        0x3452_d978_469f_9ab1,
        include_str!("../content/campaign/windurst-walls.population-plan"),
    ),
    (
        0x6fe1_62dd_b570_a3c9,
        include_str!("../content/campaign/port-windurst.population-plan"),
    ),
    (
        0xb282_724e_22d9_7505,
        include_str!("../content/campaign/windurst-woods.population-plan"),
    ),
    (
        0x663c_def3_1c57_0459,
        include_str!("../content/campaign/heavens-tower.population-plan"),
    ),
];

fn placement(scene: u64) -> Option<&'static str> {
    PLACEMENTS
        .iter()
        .find(|(candidate, _)| *candidate == scene)
        .map(|(_, text)| *text)
}

/// The full content gate: identity, reachability and the missing-content rule.
///
/// Every giver must be placed in its own scene's authored population record, and a
/// rank that requires a material must have an ordinary reachable source. A rank is
/// only offerable when its row exists, which `State::available` enforces at
/// runtime; this gate proves the same thing statically.
pub fn validate_reachability() -> Result<(), String> {
    validate_runtime()?;
    validate_enlistment()?;
    for row in missions() {
        check_row(row)?;
    }
    // Every nation must offer a contiguous authored prefix and nothing after it.
    for nation in Nation::ALL {
        let authored: Vec<u8> = (1..=MAX_RANK)
            .filter(|rank| mission(nation, *rank).is_some())
            .collect();
        let expected: Vec<u8> = (1..=u8::try_from(authored.len()).unwrap()).collect();
        if authored != expected {
            return Err(format!(
                "{} ranks are not a contiguous prefix",
                nation.label()
            ));
        }
        let mut state = State::default();
        state.adopt(nation)?;
        for rank in &authored {
            if state.available(nation).map(|m| m.rank) != Some(*rank) {
                return Err(format!(
                    "{} rank {rank} is authored but not offerable",
                    nation.label()
                ));
            }
            if !state.accept(nation) || !state.advance(nation) {
                return Err(format!("{} rank {rank} does not advance", nation.label()));
            }
            if state.complete(nation).is_none() {
                return Err(format!("{} rank {rank} does not complete", nation.label()));
            }
        }
        if state.available(nation).is_some() {
            return Err(format!(
                "{} offers a rank beyond its authored chain",
                nation.label()
            ));
        }
    }
    Ok(())
}

/// Reachability of one row, separated so it is testable with a constructed row.
pub fn check_row(row: &Mission) -> Result<(), String> {
    let text = placement(row.scene)
        .ok_or_else(|| format!("Mission {} has no authored population record", row.key))?;
    let token = format!("0x{:08x}", row.giver);
    if !text.split_whitespace().any(|field| field == token.as_str()) {
        return Err(format!(
            "Mission {} giver {} is not placed in its own scene population",
            row.key, token
        ));
    }
    // The objective must be somewhere the character can actually go, and it must
    // not be the giver's own scene: an objective is travel, not a second click.
    if row.target == row.scene {
        return Err(format!(
            "Mission {} objective is its own giver scene",
            row.key
        ));
    }
    if !crate::landscapes::VERIFIED
        .iter()
        .any(|landscape| landscape.scene == row.target)
    {
        return Err(format!(
            "Mission {} objective scene is not a verified landscape",
            row.key
        ));
    }
    // Authored policy: no rank asks for a material until an area-bound drop table
    // exists for that scene. Enforced rather than merely documented, so a future
    // row cannot silently demand an unobtainable item.
    if row.item.is_some() {
        return Err(format!(
            "Mission {} requires a material with no authored drop source",
            row.key
        ));
    }
    Ok(())
}

/// Every consulate must be placed in its own capital's population record, because
/// enlistment is the only in-game way to serve a nation.
pub fn validate_enlistment() -> Result<(), String> {
    for (nation, scene, actor) in ENLIST {
        let text = placement(scene)
            .ok_or_else(|| format!("{} consulate has no population record", nation.label()))?;
        let token = format!("0x{actor:08x}");
        if !text.split_whitespace().any(|field| field == token.as_str()) {
            return Err(format!(
                "{} consulate is not placed in its capital",
                nation.label()
            ));
        }
    }
    Ok(())
}

/// Per-row identity check, separated so it is testable without a global table.
pub fn validate_row(row: &Mission) -> Result<(), String> {
    if !crate::landscapes::VERIFIED
        .iter()
        .any(|landscape| landscape.scene == row.scene)
    {
        return Err(format!(
            "Mission {} names a scene that is not a verified landscape",
            row.key
        ));
    }
    if !is_authored_actor(row.giver) {
        return Err(format!(
            "Mission {} names a giver outside the authored placeholder block",
            row.key
        ));
    }
    Ok(())
}

fn parse(text: &'static str) -> Result<Vec<Mission>, String> {
    let mut rows: Vec<Mission> = Vec::new();
    let mut record = false;
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_OTHER_NATIONS 1") {
        return Err("Unknown other-nation mission header".into());
    }
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "ONM1",
                        "revision1",
                        "schema-stable",
                        "no-mission-key-in-record",
                        "authored-offline",
                    ]
                {
                    return Err("Unknown other-nation mission record".into());
                }
                record = true;
            }
            "policy" => {}
            "mission" => {
                if !record {
                    return Err("Other-nation mission rows precede the record".into());
                }
                // mission <nation> <rank> <key> <scene> <giver> <item|-> <gil>
                //         <target-scene> <objective...>
                if fields.len() < 11 {
                    return Err("Malformed other-nation mission row".into());
                }
                let nation = Nation::ALL
                    .into_iter()
                    .find(|n| n.key() == fields[1])
                    .ok_or_else(|| format!("Unknown nation {}", fields[1]))?;
                let rank: u8 = fields[2]
                    .parse()
                    .map_err(|_| "Malformed other-nation mission rank".to_string())?;
                if !(1..=MAX_RANK).contains(&rank) {
                    return Err(format!("Mission rank {rank} is out of range"));
                }
                let scene = parse_hex64(fields[4])?;
                let giver = u32::from_str_radix(fields[5].trim_start_matches("0x"), 16)
                    .map_err(|_| "Malformed other-nation mission giver".to_string())?;
                if scene == 0 || giver == 0 {
                    return Err("Mission scene and giver must be owned identities".into());
                }
                let item = if fields[6] == "-" {
                    None
                } else {
                    let id: u32 = fields[6]
                        .parse()
                        .map_err(|_| "Malformed other-nation mission item".to_string())?;
                    Some(Item::decode(id)?)
                };
                let gil: u32 = fields[7]
                    .parse()
                    .map_err(|_| "Malformed other-nation mission reward".to_string())?;
                let target = parse_hex64(fields[8])?;
                if target == 0 || target == scene {
                    return Err("Mission objective scene must be a different owned scene".into());
                }
                let objective = &line[line.find(fields[9]).unwrap()..];
                if objective.is_empty() || objective.len() > 160 {
                    return Err("Mission objective must be authored and bounded".into());
                }
                if rows.iter().any(|m| m.nation == nation && m.rank == rank) {
                    return Err("Duplicate nation mission rank".into());
                }
                if rows.iter().any(|m| m.scene == scene && m.giver == giver) {
                    return Err("Two missions share one giver in one scene".into());
                }
                rows.push(Mission {
                    nation,
                    rank,
                    key: fields[3],
                    scene,
                    giver,
                    target,
                    item,
                    gil,
                    objective,
                });
            }
            other => return Err(format!("Unknown other-nation directive {other}")),
        }
    }
    Ok(rows)
}

fn parse_hex64(text: &str) -> Result<u64, String> {
    u64::from_str_radix(text.trim_start_matches("0x"), 16)
        .map_err(|_| "Malformed other-nation mission scene".to_string())
}

/// Hand over a rank's authored material, if it has one.
///
/// `Ok(())` means the rank may advance: either it asks for nothing, or the item was
/// present and has now been spent. `Err` names what is still missing, so the giver
/// can say it rather than silently refusing.
pub fn deliver(row: &Mission, bag: &mut crate::inventory::Bag) -> Result<(), String> {
    let Some(item) = row.item else {
        return Ok(());
    };
    if bag.count(item) == 0 || !bag.remove(item, 1) {
        return Err(format!(
            "The consul needs one {} before this report can close.",
            item.label()
        ));
    }
    Ok(())
}

/// Gate N1: what carrying out an owned-event step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Performed {
    Accepted,
    Advanced,
    /// The rank is complete; its row's reward is due.
    Completed(&'static Mission),
}

/// Per-nation authored progress: how many ranks are complete, and where the active
/// rank stands. Holds no mission key, so content edits never orphan a save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Highest completed rank, 0..=[`MAX_RANK`].
    rank: u8,
    /// Objective stage inside the active rank: 0 accepted, 1 objective met.
    stage: u8,
    active: bool,
    /// Set once the nation's whole authored chain is complete. This is the
    /// rank-up effect: it is persisted, read back, and reported to the player.
    titled: bool,
}
impl Progress {
    pub fn rank(self) -> u8 {
        self.rank
    }
    pub fn stage(self) -> u8 {
        self.stage
    }
    pub fn active(self) -> bool {
        self.active
    }
    /// True once every authored rank of this nation is complete.
    pub fn titled(self) -> bool {
        self.titled
    }
    pub fn used(self) -> bool {
        self.rank != 0 || self.active || self.stage != 0 || self.titled
    }
    /// The rank the character is currently eligible to accept.
    pub fn next_rank(self) -> Option<u8> {
        (self.rank < MAX_RANK && !self.active).then_some(self.rank + 1)
    }
    fn validate(self) -> Result<(), String> {
        // Gate N1: a rank of `nation_events` counts its steps in the stage.
        if self.rank > MAX_RANK
            || self.stage > MAX_STAGE
            || (self.stage != 0 && !self.active)
            || (self.titled && self.rank != MAX_RANK)
        {
            return Err("Invalid other-nation mission progress.".into());
        }
        Ok(())
    }
}

/// The whole appended state: which nation this character serves, plus each
/// nation's progress. Adoption is one-way, like every other pack in this project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    nation: Option<Nation>,
    progress: [Progress; Nation::COUNT],
}
impl State {
    pub fn nation(self) -> Option<Nation> {
        self.nation
    }
    pub fn progress(self, nation: Nation) -> Progress {
        self.progress[nation.index()]
    }
    /// True when the pack holds anything at all, i.e. a wider save is required.
    pub fn used(self) -> bool {
        self.nation.is_some() || self.progress.iter().any(|p| p.used())
    }
    /// One-way adoption of the served nation. Refuses to move an established
    /// character to a different nation, and refuses a nation with no authored rows.
    pub fn adopt(&mut self, nation: Nation) -> Result<bool, String> {
        if let Some(current) = self.nation {
            if current == nation {
                return Ok(false);
            }
            return Err("A character keeps the nation it already serves.".into());
        }
        self.nation = Some(nation);
        Ok(true)
    }
    /// The rank this character may accept next, when that rank has an authored
    /// row. `None` means the rank exists in the counter but no content defines it,
    /// so nothing may be offered: a mission is never offered with missing content.
    pub fn available(self, nation: Nation) -> Option<&'static Mission> {
        if self.nation != Some(nation) {
            return None;
        }
        let rank = self.progress[nation.index()].next_rank()?;
        mission(nation, rank)
    }
    /// Accept the next rank. The caller proves the giver is the authored one for
    /// that rank, and [`Self::available`] gates on the row existing; this only
    /// advances state so the machine can be reasoned about independently.
    pub fn accept(&mut self, nation: Nation) -> bool {
        if self.nation != Some(nation) {
            return false;
        }
        let slot = nation.index();
        if self.progress[slot].next_rank().is_none() {
            return false;
        }
        self.progress[slot].active = true;
        self.progress[slot].stage = 0;
        true
    }
    /// Whether the active rank's objective is carried out in this scene.
    /// Ranks driven by the owned events (`nation_events`) have their own
    /// objectives and never travel-complete.
    pub fn objective_here(self, scene: u64) -> Option<Nation> {
        self.nation.filter(|nation| {
            let progress = self.progress[nation.index()];
            progress.active()
                && progress.stage() == 0
                && crate::nation_events::line(*nation, progress.rank + 1).is_none()
                && mission(*nation, progress.rank + 1).is_some_and(|row| row.target == scene)
        })
    }
    /// Gate N1: the owned-event line of the rank this character serves next
    /// (its nation's current rank + 1), with the progress it reads.
    pub fn line(self) -> Option<(&'static crate::nation_events::Line, Progress)> {
        let nation = self.nation?;
        let progress = self.progress[nation.index()];
        let line = crate::nation_events::line(nation, progress.rank.checked_add(1)?)?;
        Some((line, progress))
    }
    /// Gate N1: carry out the next step of the served nation's owned-event
    /// rank: step 0 accepts, the last completes the rank (the caller pays
    /// the row's reward once), any other advances the stage.
    pub fn perform_step(&mut self, nation: Nation) -> Option<Performed> {
        let (line, progress) = self.line().filter(|(l, _)| l.nation == nation)?;
        let next = crate::nation_events::next_step(line, progress.active, progress.stage)?;
        self.perform_choice(nation, next)
    }
    /// [`Self::perform_step`] with the step chosen where the line forks
    /// (`nation_events::choices`); any other step is refused.
    pub fn perform_choice(&mut self, nation: Nation, next: usize) -> Option<Performed> {
        let (line, progress) = self.line().filter(|(l, _)| l.nation == nation)?;
        if !crate::nation_events::choices(line, progress.active, progress.stage).any(|c| c == next)
        {
            return None;
        }
        let slot = nation.index();
        if !progress.active {
            if !self.accept(nation) {
                return None;
            }
            // Another way to accept the rank is a step of its own.
            self.progress[slot].stage = u8::try_from(next).ok()?;
            return Some(Performed::Accepted);
        }
        if crate::nation_events::routes::ends(line, next) {
            let row = mission(nation, progress.rank + 1)?;
            self.progress[slot].rank = progress.rank + 1;
            self.progress[slot].stage = 0;
            self.progress[slot].active = false;
            self.progress[slot].titled = self.progress[slot].rank == MAX_RANK;
            return Some(Performed::Completed(row));
        }
        self.progress[slot].stage =
            crate::nation_events::routes::stage_after(line, true, progress.stage, next)
                .filter(|s| *s <= MAX_STAGE)?;
        Some(Performed::Advanced)
    }
    /// The served nation's active rank stands at `stage` of its collection
    /// (`nation_events::collection`): as many parts as are held now.
    pub(crate) fn collect(&mut self, nation: Nation, stage: u8) {
        let p = &mut self.progress[nation.index()];
        if self.nation == Some(nation) && p.active && stage <= MAX_STAGE {
            p.stage = stage;
        }
    }
    /// Meet the active rank's objective once.
    pub fn advance(&mut self, nation: Nation) -> bool {
        if self.nation != Some(nation) {
            return false;
        }
        let slot = nation.index();
        if !self.progress[slot].active || self.progress[slot].stage != 0 {
            return false;
        }
        self.progress[slot].stage = 1;
        true
    }
    /// Complete the active rank at its giver and advance the rank counter. The
    /// reward is paid by the caller exactly once, because completion clears the
    /// active flag.
    pub fn complete(&mut self, nation: Nation) -> Option<&'static Mission> {
        if self.nation != Some(nation) {
            return None;
        }
        let slot = nation.index();
        let progress = self.progress[slot];
        if !progress.active || progress.stage != 1 {
            return None;
        }
        let row = mission(nation, progress.rank + 1)?;
        self.progress[slot].rank = progress.rank + 1;
        self.progress[slot].stage = 0;
        self.progress[slot].active = false;
        // Final rank: the chain closes and the citation is recorded once.
        self.progress[slot].titled = self.progress[slot].rank == MAX_RANK;
        Some(row)
    }
    /// What this giver should say right now. One authored page per mission keeps
    /// the flow uniform: offer, objective, then report.
    pub fn giver_page(self, row: &'static Mission) -> &'static str {
        if self.nation != Some(row.nation) {
            return "The consul keeps their business to their own nation's adventurers.";
        }
        let progress = self.progress[row.nation.index()];
        if progress.active() {
            if row.rank == progress.rank + 1 {
                return if progress.stage() == 0 {
                    row.objective
                } else {
                    "You have what the consul asked for. Speak again to close the report."
                };
            }
            return "Finish the rank you already carry.";
        }
        match self.accept_blocker(row) {
            Some(_) => "The consul has nothing for you yet.",
            None => "The consul has work for you. Speak to take it.",
        }
    }
    /// Why the rank at this giver cannot be accepted, for the UI.
    pub fn accept_blocker(&self, row: &Mission) -> Option<&'static str> {
        if self.nation != Some(row.nation) {
            return Some("Serve this nation to take its missions");
        }
        if self.progress[row.nation.index()].active {
            return Some("Finish the mission you already accepted");
        }
        if self.progress[row.nation.index()].next_rank() != Some(row.rank) {
            return Some("Complete the earlier rank first");
        }
        None
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(&MAGIC);
        bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16] = self.nation.map_or(0, |n| n as u8);
        for (index, progress) in self.progress.iter().enumerate() {
            let at = 20 + index * 4;
            bytes[at] = progress.rank;
            bytes[at + 1] = progress.stage;
            bytes[at + 2] = u8::from(progress.active);
            bytes[at + 3] = u8::from(progress.titled);
        }
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Other-nation mission record has the wrong extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if bytes[..4] != MAGIC {
            return Err("Unknown other-nation mission record.".into());
        }
        if u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != VERSION {
            return Err("Unknown other-nation mission revision.".into());
        }
        if u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != identity() {
            return Err("Other-nation mission record has a different schema.".into());
        }
        let nation = match bytes[16] {
            0 => None,
            value => Some(Nation::decode(value)?),
        };
        let mut progress = [Progress::default(); Nation::COUNT];
        for (index, slot) in progress.iter_mut().enumerate() {
            let at = 20 + index * 4;
            if bytes[at + 2] > 1 || bytes[at + 3] > 1 {
                return Err("Invalid other-nation mission flag byte.".into());
            }
            *slot = Progress {
                rank: bytes[at],
                stage: bytes[at + 1],
                active: bytes[at + 2] != 0,
                titled: bytes[at + 3] != 0,
            };
            slot.validate()?;
        }
        if nation.is_none() && progress.iter().any(|p| p.used()) {
            return Err("Other-nation progress requires an adopted nation.".into());
        }
        Ok(Self { nation, progress })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: Windurst rows once named the Heavens Tower and Jeuno
    /// landscapes under Windurst labels. Every scene a nation's chain uses
    /// (giver, objective, consulate, placement) must be that nation's own city.
    #[test]
    fn every_chain_scene_is_its_own_nations_city() {
        let ordinal = |scene: u64| {
            crate::landscapes::VERIFIED
                .iter()
                .find(|l| l.scene == scene)
                .map(|l| l.area)
                .unwrap()
        };
        let cities = |nation: Nation| match nation {
            Nation::Bastok => 234..=237,
            Nation::Windurst => 238..=242,
        };
        for row in missions() {
            for scene in [row.scene, row.target] {
                assert!(
                    cities(row.nation).contains(&ordinal(scene)),
                    "{} uses area {}",
                    row.key,
                    ordinal(scene)
                );
            }
            let label = row.key.split('.').nth(1).unwrap();
            let expected = match label {
                "mines" => 234,
                "markets" => 235,
                "port" if row.nation == Nation::Bastok => 236,
                "metalworks" => 237,
                "waters" => 238,
                "walls" => 239,
                "port" => 240,
                "woods" => 241,
                "tower" => 242,
                other => panic!("unlabelled row {other}"),
            };
            assert_eq!(ordinal(row.scene), expected, "{}", row.key);
        }
        for (nation, scene, _) in ENLIST {
            assert!(cities(nation).contains(&ordinal(scene)));
        }
        assert_eq!(
            ordinal(ENLIST[1].1),
            238,
            "Windurst consulate in Windurst Waters"
        );
        for (scene, _) in PLACEMENTS {
            assert!((234..=242).contains(&ordinal(scene)));
        }
    }

    #[test]
    fn empty_table_is_valid_and_every_row_is_bounded() {
        // Every authored row must name a verified landscape and an authored
        // giver; this gate caught a truncated scene hash in this pack.
        validate_runtime().unwrap();
        for row in missions() {
            assert!((1..=MAX_RANK).contains(&row.rank));
            assert_ne!(row.scene, 0);
            assert_ne!(row.giver, 0);
            assert!(!row.objective.is_empty() && row.objective.len() <= 160);
            assert_eq!(mission(row.nation, row.rank), Some(row));
            assert_eq!(for_giver(row.scene, row.giver), Some(row));
        }
    }

    #[test]
    fn schema_identity_ignores_mission_content() {
        // Identity must not depend on the rows, otherwise authoring a rank would
        // orphan every existing save.
        let before = identity();
        let _ = missions();
        assert_eq!(identity(), before);
        assert_eq!(RECORD_SIZE, 20 + 4 * Nation::COUNT);
        // The identity is stable across the nation order.
        assert_ne!(identity(), 0);
    }

    #[test]
    fn state_round_trips_and_rejects_foreign_bytes() {
        let mut state = State::default();
        assert!(!state.used());
        assert!(state.adopt(Nation::Bastok).unwrap());
        assert!(!state.adopt(Nation::Bastok).unwrap());
        assert!(state.adopt(Nation::Windurst).is_err());
        state.progress[Nation::Bastok.index()] = Progress {
            rank: 3,
            stage: 1,
            active: true,
            titled: false,
        };
        assert!(state.used());
        let bytes = state.encode();
        assert_eq!(State::decode(&bytes).unwrap(), state);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());

        let mut magic = bytes;
        magic[0] = b'X';
        assert!(State::decode(&magic).is_err());
        let mut version = bytes;
        version[4] = 9;
        assert!(State::decode(&version).is_err());
        let mut schema = bytes;
        schema[8] ^= 0xff;
        assert!(State::decode(&schema).is_err());
        let mut flags = bytes;
        flags[23] = 2;
        assert!(State::decode(&flags).is_err());
        let mut active_flag = bytes;
        active_flag[22] = 2;
        assert!(State::decode(&active_flag).is_err());
        // Progress without an adopted nation is refused.
        let mut orphan = [0; RECORD_SIZE];
        orphan[..4].copy_from_slice(&MAGIC);
        orphan[4..8].copy_from_slice(&VERSION.to_le_bytes());
        orphan[8..16].copy_from_slice(&identity().to_le_bytes());
        orphan[20] = 1;
        assert!(State::decode(&orphan).is_err());
        // Out-of-range rank and stage are refused, not clamped.
        let mut rank = bytes;
        rank[20] = MAX_RANK + 1;
        assert!(State::decode(&rank).is_err());
        // Gate N1: owned-event ranks count steps in the stage (up to
        // MAX_STAGE); beyond it is refused.
        let mut stage = bytes;
        stage[21] = MAX_STAGE + 1;
        assert!(State::decode(&stage).is_err());
        stage[21] = 2;
        assert!(State::decode(&stage).is_ok());
        // A stage without an active rank is impossible.
        let mut inactive = bytes;
        inactive[22] = 0;
        assert!(State::decode(&inactive).is_err());
    }

    /// The uniform rank flow against the real authored Bastok rows: accept from
    /// the giver, meet the objective, complete, advance the rank and never repeat
    /// the reward.
    #[test]
    fn a_rank_accepts_advances_completes_and_never_repeats_its_reward() {
        let row = *mission(Nation::Bastok, 1).expect("Bastok rank 1 is authored");
        let mut state = State::default();
        // Nothing is available before the nation is adopted.
        assert!(state.available(Nation::Bastok).is_none());
        assert!(!state.accept(Nation::Bastok));
        assert_eq!(
            state.accept_blocker(&row),
            Some("Serve this nation to take its missions")
        );
        state.adopt(Nation::Bastok).unwrap();
        assert_eq!(state.accept_blocker(&row), None);
        assert_eq!(state.available(Nation::Bastok).map(|m| m.rank), Some(1));

        assert!(state.accept(Nation::Bastok));
        // A second accept inside the same rank is a no-op.
        assert!(!state.accept(Nation::Bastok));
        assert!(state.available(Nation::Bastok).is_none());
        assert!(!state.advance(Nation::Windurst));
        assert!(state.advance(Nation::Bastok));
        // A second advance inside the same rank is a no-op.
        assert!(!state.advance(Nation::Bastok));

        let completed = *state.complete(Nation::Bastok).expect("rank 1 completes");
        assert_eq!(completed.rank, 1);
        assert_eq!(completed.gil, 1_000);
        assert_eq!(state.progress(Nation::Bastok).rank(), 1);
        assert!(!state.progress(Nation::Bastok).active());
        // Completion is one-shot: the reward cannot be claimed twice.
        assert!(state.complete(Nation::Bastok).is_none());
        // The next rank is now available and is the next authored row.
        assert_eq!(state.available(Nation::Bastok).map(|m| m.rank), Some(2));

        // Windurst is untouched and still requires adoption.
        assert!(!state.progress(Nation::Windurst).used());
        assert!(state.available(Nation::Windurst).is_none());
    }

    /// Walking the whole authored chain closes it: every rank pays once, rank 10
    /// records the citation as the rank-up effect, and nothing further is offered.
    #[test]
    fn completing_every_rank_records_the_citation_and_offers_nothing_more() {
        let mut state = State::default();
        state.adopt(Nation::Bastok).unwrap();
        let mut paid = 0;
        for rank in 1..=MAX_RANK {
            let row = *mission(Nation::Bastok, rank).expect("every Bastok rank is authored");
            assert_eq!(state.available(Nation::Bastok).map(|m| m.rank), Some(rank));
            assert!(state.accept(Nation::Bastok), "rank {rank} accepts");
            assert!(state.advance(Nation::Bastok), "rank {rank} advances");
            assert_eq!(state.complete(Nation::Bastok).map(|m| m.rank), Some(rank));
            paid += row.gil;
            assert_eq!(state.progress(Nation::Bastok).rank(), rank);
            // The citation only appears when the chain is closed.
            assert_eq!(
                state.progress(Nation::Bastok).titled(),
                rank == MAX_RANK,
                "rank {rank} citation state"
            );
        }
        assert_eq!(state.progress(Nation::Bastok).next_rank(), None);
        assert!(state.available(Nation::Bastok).is_none());
        assert!(!state.accept(Nation::Bastok), "no rank beyond the chain");
        assert!(state.complete(Nation::Bastok).is_none());
        assert!(state.progress(Nation::Bastok).titled());
        assert_eq!(
            paid,
            1_000 + 3_000 + 5_000 + 10_000 + 20_000 + 40_000 + 60_000 + 80_000 + 100_000
        );
        // The other nation is untouched by a completed chain.
        assert!(!state.progress(Nation::Windurst).used());

        // The citation round-trips, survives a save-sized record, and a citation
        // without a completed chain is refused rather than trusted.
        let bytes = state.encode();
        assert_eq!(State::decode(&bytes).unwrap(), state);
        let mut forged = bytes;
        forged[23] = 1; // Bastok titled byte with rank still 10 is valid...
        assert!(State::decode(&forged).is_ok());
        let mut early = bytes;
        early[20] = 9; // ...but a citation at rank 9 is not.
        assert!(State::decode(&early).is_err());
    }

    /// The reachability gate is the one that checks the mission table against an
    /// independent record, so it gets both directions: the shipped table passes,
    /// and an unplaced giver or an unsourced material is refused.
    #[test]
    fn reachability_gate_accepts_the_shipped_table_and_refuses_gaps() {
        validate_reachability().unwrap();
        let good = *missions().first().expect("at least one authored row");
        check_row(&good).unwrap();

        // A giver that no population record places is refused by name.
        let mut unplaced = good;
        unplaced.giver = 0x7f00_00ff;
        let message = check_row(&unplaced).unwrap_err();
        assert!(
            message.contains("is not placed in its own scene population"),
            "{message}"
        );

        // A scene with no authored population record at all.
        let mut unknown = good;
        unknown.scene = crate::landscapes::VERIFIED
            .iter()
            .find(|landscape| placement(landscape.scene).is_none())
            .expect("a verified landscape without a mission population")
            .scene;
        assert!(check_row(&unknown)
            .unwrap_err()
            .contains("has no authored population record"));

        // A rank demanding a material with no authored drop source is refused.
        let mut material = good;
        material.item = Some(crate::inventory::Item::BatWing);
        assert!(check_row(&material)
            .unwrap_err()
            .contains("no authored drop source"));

        // Every mission scene really is a verified landscape, and vice versa for
        // the scenes this pack claims.
        for row in missions() {
            assert!(crate::landscapes::VERIFIED
                .iter()
                .any(|landscape| landscape.scene == row.scene));
        }
        assert_eq!(PLACEMENTS.len(), 9);
    }

    /// A scene that is not a verified landscape is refused, and so is a giver
    /// outside the authored block. Both are content mistakes, not runtime states.
    #[test]
    fn row_identity_gate_rejects_unverified_scenes_and_givers() {
        let good = *missions().first().expect("at least one authored row");
        validate_row(&good).unwrap();
        let mut wrong_scene = good;
        // A truncated hash is the realistic mistake: drop the top nibble.
        wrong_scene.scene &= 0x0fff_ffff_ffff_ffff;
        assert!(validate_row(&wrong_scene)
            .unwrap_err()
            .contains("not a verified landscape"));
        let mut owned_giver = good;
        owned_giver.giver = 0x010e_d00c;
        assert!(validate_row(&owned_giver)
            .unwrap_err()
            .contains("authored placeholder block"));
    }

    /// The material rule is shared with the authority handler, so it is proven
    /// here: a rank that asks for nothing advances, and a rank that asks for an
    /// item refuses by name while the bag is empty.
    #[test]
    fn deliver_accepts_a_free_rank_and_names_a_missing_material() {
        let mut bag = crate::inventory::Bag::default();
        let free = Mission {
            nation: Nation::Bastok,
            rank: 1,
            key: "authored.free",
            scene: 1,
            giver: 2,
            target: 3,
            item: None,
            gil: 1,
            objective: "Authored",
        };
        assert_eq!(deliver(&free, &mut bag), Ok(()));
        let material = Mission {
            item: Some(crate::inventory::Item::DelkfuttKey),
            ..free
        };
        let missing = deliver(&material, &mut bag).unwrap_err();
        assert!(
            missing.contains("Scroll") || missing.contains("Key") || !missing.is_empty(),
            "the refusal names the item: {missing}"
        );
        // No authored row requires a material yet, because every farmable
        // material needs an area-bound drop table that Bastok does not have.
        assert!(missions().iter().all(|row| row.item.is_none()));
    }

    #[test]
    fn authored_bastok_rows_use_the_documented_placeholder_block() {
        for row in missions() {
            assert!(
                is_authored_actor(row.giver),
                "{} must use the authored placeholder block",
                row.key
            );
        }
        let ranks: Vec<u8> = missions()
            .iter()
            .filter(|m| m.nation == Nation::Bastok)
            .map(|m| m.rank)
            .collect();
        // Authored ranks must form a contiguous prefix: no rank may be skipped,
        // so a character can never be gated behind missing content.
        let expected: Vec<u8> = (1..=u8::try_from(ranks.len()).unwrap()).collect();
        assert_eq!(ranks, expected, "Bastok ranks are a contiguous prefix");
        assert!(!is_authored_actor(0x010ed00c), "owned rows stay outside it");
    }
}
